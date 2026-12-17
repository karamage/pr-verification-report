//! Reading `rubicon gate --format json` output of rubicon 0.2.0 (docs/contract.md,
//! "rubicon 0.2.0 の読み方").
//!
//! Only fixed message formats are interpreted. Anything else is reported as a
//! category ("理由の記録なし", "反例を特定できない"), never quoted, because
//! summaries and findings may carry output of the code under test.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::model::{Case, Followup, Part, Reason};
use crate::policy::{Check, Source};
use crate::record::Record;
use crate::text::{is_ident, parse_int, scan, value};
use crate::verdict::{SourceVerdicts, Verdict};

pub fn evaluate(record: &Record, gate: &str, source: &Source) -> SourceVerdicts {
    let payload = match read_payload(record, gate) {
        Ok(p) => p,
        Err(v) => {
            return SourceVerdicts { verdicts: vec![v; source.checks.len()], warnings: Vec::new() };
        }
    };

    let mut verdicts = Vec::new();
    for check in &source.checks {
        let found: Vec<&Map<String, Value>> = payload
            .entries
            .iter()
            .filter(|e| e.requirement == check.requirement && e.kind == check.kind)
            .map(|e| e.check)
            .collect();
        verdicts.push(match found.as_slice() {
            [] => {
                Verdict::unverified(Reason::MissingCheck, "rubicon の出力に該当する検査がない".into(), Followup::Record)
            }
            [one] => judge(check, one, &payload),
            many => Verdict::unverified(
                Reason::Duplicate,
                format!("同じ検査の記録が{}件あり採用せず", many.len()),
                Followup::Record,
            ),
        });
    }

    let mut warnings = Vec::new();
    let unlisted = payload
        .entries
        .iter()
        .filter(|e| !source.checks.iter().any(|c| c.requirement == e.requirement && c.kind == e.kind))
        .count();
    if unlisted > 0 {
        warnings.push(format!("{}: 一覧にない検査記録{}件を判定に加えていません", source.id, unlisted));
    }
    for (check, v) in source.checks.iter().zip(&verdicts) {
        if v.detail.unresolved > 0 {
            warnings.push(format!(
                "{}: 反例のほかに、反例と特定できない失敗が{}件あります（未確認として扱います）",
                check.id, v.detail.unresolved
            ));
        }
    }
    SourceVerdicts { verdicts, warnings }
}

struct Entry<'a> {
    requirement: &'a str,
    kind: &'a str,
    check: &'a Map<String, Value>,
}

struct Payload<'a> {
    entries: Vec<Entry<'a>>,
    decisions: Option<&'a Vec<Value>>,
}

fn read_payload<'a>(record: &'a Record, gate: &str) -> Result<Payload<'a>, Verdict> {
    let exit = record.exit_code.unwrap_or(-1);
    if exit != 0 && exit != 1 {
        return Err(Verdict::unverified(
            Reason::ExecutionError,
            format!("rubicon が終了コード{exit}で停止し、検査結果がない"),
            Followup::Rerun(vec![Part::Text(format!("rubicon が終了コード{exit}で停止した原因"))]),
        ));
    }
    let broken =
        |what: &str| Verdict::unverified(Reason::Invalid, format!("rubicon の出力が破損（{what}）"), Followup::Record);
    let p = record.payload.as_object().ok_or_else(|| broken("payload"))?;
    if p.get("schema").and_then(Value::as_u64) != Some(1) {
        return Err(Verdict::unverified(
            Reason::Unsupported,
            "未対応の rubicon 出力（schema）".into(),
            Followup::Record,
        ));
    }
    match p.get("gate").and_then(Value::as_str) {
        None => return Err(broken("gate")),
        Some(g) if g != gate => {
            return Err(Verdict::unverified(
                Reason::WrongSource,
                "照合名が一覧と異なる記録のため不採用".into(),
                Followup::Record,
            ))
        }
        Some(_) => {}
    }
    match (exit, p.get("passed").and_then(Value::as_bool)) {
        (0, Some(true)) | (1, Some(false)) => {}
        (_, None) => return Err(broken("passed")),
        _ => return Err(Verdict::unverified(Reason::Invalid, "終了コードと passed が矛盾".into(), Followup::Record)),
    }

    let requirements = p.get("requirements").and_then(Value::as_array).ok_or_else(|| broken("requirements"))?;
    let mut entries = Vec::new();
    for r in requirements {
        let r = r.as_object().ok_or_else(|| broken("requirements"))?;
        let id = r.get("id").and_then(Value::as_str).ok_or_else(|| broken("requirements[].id"))?;
        let checks = r.get("checks").and_then(Value::as_array).ok_or_else(|| broken("requirements[].checks"))?;
        for c in checks {
            let c = c.as_object().ok_or_else(|| broken("requirements[].checks"))?;
            let kind = c.get("kind").and_then(Value::as_str).ok_or_else(|| broken("checks[].kind"))?;
            entries.push(Entry { requirement: id, kind, check: c });
        }
    }
    let decisions = p.get("proof").and_then(|v| v.get("decisions")).and_then(Value::as_array);
    Ok(Payload { entries, decisions })
}

fn judge(check: &Check, c: &Map<String, Value>, payload: &Payload) -> Verdict {
    let bad =
        |what: &str| Verdict::unverified(Reason::Invalid, format!("検査記録の形式が不正（{what}）"), Followup::Record);
    let Some(status) = c.get("status").and_then(Value::as_str) else {
        return bad("status");
    };
    let summary = c.get("summary").and_then(Value::as_str).unwrap_or("");
    let omitted = match c.get("omitted_findings") {
        None => 0,
        Some(v) => match v.as_u64() {
            Some(n) => n,
            None => return bad("omitted_findings"),
        },
    };
    match status {
        "pass" => pass(check, summary, payload),
        "fail" => {
            let Some(findings) = c.get("findings").and_then(Value::as_array) else {
                return bad("findings");
            };
            let mut messages = Vec::new();
            for f in findings {
                match f.get("message").and_then(Value::as_str) {
                    Some(m) => messages.push(m),
                    None => return bad("findings[].message"),
                }
            }
            fail(check, summary, &messages, omitted, payload)
        }
        "skip" => skip(check, summary),
        "warn" => warn(check, summary),
        _ => Verdict::unverified(Reason::Unsupported, "未知の状態".into(), Followup::Record),
    }
}

fn subject(check: &Check) -> Vec<Part> {
    vec![Part::Text(format!("{} / {}", check.requirement, check.kind))]
}

fn with(mut parts: Vec<Part>, tail: &str) -> Vec<Part> {
    parts.push(Part::Text(tail.to_string()));
    parts
}

fn count_of(summary: &str, patterns: &[&str]) -> Option<u64> {
    patterns.iter().find_map(|p| scan(summary, p)).and_then(|caps| caps.first().and_then(|n| n.parse().ok()))
}

// ---- pass -----------------------------------------------------------------

fn pass(check: &Check, summary: &str, payload: &Payload) -> Verdict {
    match check.kind.as_str() {
        "formal_proof" => Verdict::verified(formal_summary(summary)),
        "ruler_diff" => Verdict::verified("保護ファイルの変更なし".into()),
        "ruler_lock" => Verdict::verified(
            match count_of(summary, &["{} pinned items match meta.lock", "{} pinned item match meta.lock"]) {
                Some(n) => format!("固定した{n}件が meta.lock と一致"),
                None => "meta.lock と一致".into(),
            },
        ),
        "decision_conform" => conform_pass(check, summary, payload),
        _ => Verdict::unverified(Reason::Unsupported, "未対応の検査種別".into(), Followup::Record),
    }
}

fn formal_summary(summary: &str) -> String {
    if let Some(c) = scan(summary, "{} rows checked on {} sampled inputs ({} policy); {} test vectors") {
        return format!("判定表{}行を{}入力で検査", c[0], c[1]);
    }
    if let Some(c) = scan(summary, "complete and disjoint: {} rows cover all {} input partitions; {} test vectors") {
        return format!("判定表{}行で全{}区分を網羅（行の重なりなし）", c[0], c[1]);
    }
    if let Some(c) =
        scan(summary, "complete (first match wins): {} rows cover all {} input partitions; {} test vectors")
    {
        return format!("判定表{}行で全{}区分を網羅（上の行が優先）", c[0], c[1]);
    }
    "形式検査に合格".into()
}

fn conform_pass(check: &Check, summary: &str, payload: &Payload) -> Verdict {
    let table = match find_table(check, payload) {
        Ok(t) => t,
        Err(v) => return v,
    };
    if table.vectors.is_empty() {
        return Verdict::unverified(Reason::NoTests, "照合した入力が0件".into(), Followup::Record);
    }
    let caps = scan(summary, "all {} synthesized vectors matched `{}`")
        .or_else(|| scan(summary, "all {} synthesized vector matched `{}`"));
    let Some(caps) = caps else {
        return Verdict::unverified(Reason::Invalid, "照合の要約を読めない".into(), Followup::Record);
    };
    if caps[0].parse::<usize>().ok() != Some(table.vectors.len()) {
        return Verdict::unverified(Reason::Invalid, "一致件数と照合入力の数が食い違う".into(), Followup::Record);
    }
    if caps[1] != table.name {
        return Verdict::unverified(Reason::Invalid, "照合した判定表が記録と食い違う".into(), Followup::Record);
    }
    let n = table.vectors.len();
    let mut v = Verdict::verified(format!("{n}入力で一致。個別の実測値は記録なし"));
    v.cases = table
        .vectors
        .iter()
        .map(|x| Case { input: x.input.clone(), expected: x.expected.clone(), actual: None })
        .collect();
    let hidden = v.cases.iter().filter(|c| c.input.is_none() || c.expected.is_none()).count();
    if hidden > 0 {
        v.summary.push_str(&format!("。表示できない値を含む入力{hidden}件は null"));
    }
    v.detail.representative = Some(table.representative());
    let mut progress = table.title();
    progress.push(Part::Text(format!("の照合は{n}入力で一致しました")));
    v.detail.progress = Some(progress);
    v
}

// ---- fail -----------------------------------------------------------------

fn fail(check: &Check, summary: &str, findings: &[&str], omitted: u64, payload: &Payload) -> Verdict {
    match check.kind.as_str() {
        "formal_proof" => Verdict::unverified(
            Reason::NeedsReview,
            "判定表の検査が不合格（実装の反例ではない）".into(),
            Followup::Confirm(vec![Part::Text("判定表の検査結果".into())]),
        ),
        "ruler_diff" => Verdict::unverified(
            Reason::NeedsReview,
            match count_of(summary, &["{} protected files changed (vs {})", "{} protected file changed (vs {})"]) {
                Some(n) => format!("保護ファイル{n}件の変更を検出"),
                None => "保護ファイルの変更を検出".into(),
            },
            Followup::Confirm(vec![Part::Text("保護ファイルの変更が承認済みか".into())]),
        ),
        "ruler_lock" => Verdict::unverified(
            Reason::NeedsReview,
            lock_failure(summary),
            Followup::Confirm(vec![Part::Code("meta.lock".into()), Part::Text(" と検査環境".into())]),
        ),
        "decision_conform" => conform_fail(check, findings, omitted, payload),
        _ => Verdict::unverified(Reason::Unsupported, "未対応の検査種別".into(), Followup::Record),
    }
}

fn lock_failure(summary: &str) -> String {
    if let Some(n) = count_of(summary, &["{} files drifted from meta.lock", "{} file drifted from meta.lock"]) {
        return format!("meta.lock と異なるファイル{n}件を検出");
    }
    if summary.starts_with("meta.lock is missing;") {
        return "meta.lock がない（この照合名では必須）".into();
    }
    if summary.starts_with("meta.lock is unreadable:") {
        return "meta.lock を読めない".into();
    }
    if summary.starts_with("could not hash protected files:") {
        return "保護ファイルのハッシュを計算できない".into();
    }
    "meta.lock との照合が不合格".into()
}

enum Exit {
    Code(i64),
    Timeout,
    Other,
}

fn conform_fail(check: &Check, findings: &[&str], omitted: u64, payload: &Payload) -> Verdict {
    let table = find_table(check, payload).ok();
    if findings.is_empty() && omitted == 0 {
        return Verdict::unverified(
            Reason::NeedsReview,
            "失敗の内容が記録されていない".into(),
            Followup::Confirm(with(subject(check), " の失敗内容")),
        );
    }

    let mut counterexamples: Vec<(Case, Vec<Part>)> = Vec::new();
    let mut exits = Vec::new();
    let mut unknown = 0u64;
    for m in findings {
        if let Some(cx) = table.as_ref().and_then(|t| counterexample(m, t)) {
            counterexamples.push(cx);
        } else if let Some(caps) = scan(m, "({}): implementation failed ({})") {
            exits.push(classify_exit(caps[1]));
        } else {
            unknown += 1;
        }
    }
    let total = table.as_ref().map(|t| t.vectors.len() as u64);
    let failed = findings.len() as u64 + omitted;
    let scope = |k: u64| match total {
        Some(t) if t == k => format!("{t}入力すべて"),
        Some(t) => format!("{t}入力中{k}件"),
        None => format!("{k}件"),
    };
    let omitted_note = if omitted > 0 { format!("。記録上の省略{omitted}件") } else { String::new() };

    if !counterexamples.is_empty() {
        let k = counterexamples.len() as u64;
        let others = exits.len() as u64 + unknown;
        let mut summary = format!("{}で不一致", scope(k));
        if others > 0 {
            summary.push_str(&format!("。ほか{others}件は反例を特定できず未確認"));
        }
        summary.push_str(&omitted_note);
        let mut v = Verdict::mismatch(Reason::Counterexample, summary);
        v.omitted = omitted;
        v.detail.failed_of = total.map(|t| (failed, t));
        v.detail.unresolved = others;
        for (case, origin) in counterexamples {
            v.cases.push(case);
            v.detail.case_origins.push(Some(origin));
        }
        return v;
    }

    if unknown == 0 && !exits.is_empty() {
        let k = exits.len() as u64;
        let all_timeouts = exits.iter().all(|e| matches!(e, Exit::Timeout));
        let codes: Vec<i64> =
            exits.iter().filter_map(|e| if let Exit::Code(c) = e { Some(*c) } else { None }).collect();
        let same_code = (codes.len() == exits.len() && codes.windows(2).all(|w| w[0] == w[1])).then(|| codes[0]);
        let (reason, cause, phrase) = if all_timeouts {
            (Reason::Timeout, "時間切れ".to_string(), "照合コマンドが時間切れになった原因")
        } else {
            match same_code {
                Some(127) => {
                    (Reason::ExecutionError, "実行失敗（終了コード127）".into(), "照合コマンドと実装ファイルの配置")
                }
                Some(126) => (Reason::ExecutionError, "実行失敗（終了コード126）".into(), "照合コマンドの実行権限"),
                Some(c) => (Reason::ExecutionError, format!("実行失敗（終了コード{c}）"), "照合コマンドが失敗した原因"),
                None => (Reason::ExecutionError, "実行失敗".into(), "照合コマンドが失敗した原因"),
            }
        };
        let mut v = Verdict::unverified(
            reason,
            format!("照合コマンドが{}で{}。業務上の不一致は未検出{}", scope(k), cause, omitted_note),
            Followup::Rerun(vec![Part::Text(phrase.into())]),
        );
        v.omitted = omitted;
        v.detail.failed_of = total.map(|t| (failed, t));
        return v;
    }

    let mut v = Verdict::unverified(
        Reason::NeedsReview,
        format!("反例を特定できない失敗が{}件{}", unknown + exits.len() as u64, omitted_note),
        Followup::Confirm(with(subject(check), " の失敗内容")),
    );
    v.omitted = omitted;
    v
}

fn classify_exit(desc: &str) -> Exit {
    if let Some(c) = desc.strip_prefix("exit code ").and_then(parse_int) {
        Exit::Code(c)
    } else if desc.starts_with("timed out after ") {
        Exit::Timeout
    } else {
        Exit::Other
    }
}

/// `` `mode` row 2: (rows: 1000) expected `sync`, got `queue` ``, checked
/// against the recorded vectors: same table, row, argument and expectation,
/// and an actual result that differs from it.
fn counterexample(message: &str, table: &Table) -> Option<(Case, Vec<Part>)> {
    let caps = scan(message, "`{}` row {}: ({}) expected `{}`, got `{}`")?;
    let (name, row, args, expected, actual) = (caps[0], caps[1], caps[2], caps[3], caps[4]);
    if name != table.name || !is_ident(expected) || !is_ident(actual) || expected == actual {
        return None;
    }
    let row: u64 = parse_int(row).filter(|r| *r >= 1)?.try_into().ok()?;
    let (arg, n) = args.split_once(": ")?;
    let n = parse_int(n)?;
    if !is_ident(arg) {
        return None;
    }
    let vector = table.vectors.iter().find(|v| {
        v.row + 1 == row
            && v.expected.as_deref() == Some(expected)
            && matches!(v.args.as_slice(), [(a, val)] if a == arg && val.as_i64() == Some(n))
    })?;
    Some((
        Case { input: vector.input.clone(), expected: Some(expected.to_string()), actual: Some(actual.to_string()) },
        vec![Part::Text("判定表 ".into()), Part::Code(table.name.clone()), Part::Text(format!(" の{row}行目"))],
    ))
}

// ---- skip and warn --------------------------------------------------------

fn skip(check: &Check, summary: &str) -> Verdict {
    let confirm = |parts: Vec<Part>| Followup::Confirm(parts);
    let (text, followup) = if summary
        == "skipped: not a git repository; protected files are only checked against meta.lock"
    {
        ("Git管理外のため差分検査を省略".to_string(), confirm(vec![Part::Text("Git管理下で保護ファイルの差分".into())]))
    } else if summary.starts_with("skipped: ")
        && summary.ends_with("; protected files are only checked against meta.lock")
    {
        (
            "Gitの差分を取得できず差分検査を省略".to_string(),
            confirm(vec![Part::Text("Git管理下で保護ファイルの差分".into())]),
        )
    } else if summary == "no meta.lock; run `meta lock` to pin the spec and protected files" {
        (
            "meta.lock がないため照合を省略".to_string(),
            confirm(vec![
                Part::Text("承認済みの ".into()),
                Part::Code("meta.lock".into()),
                Part::Text(" との一致".into()),
            ]),
        )
    } else if summary == "skipped: the gate's integrity check (RULER) failed, so results could not be trusted" {
        ("保護検査の失敗により省略".to_string(), confirm(vec![Part::Text("保護検査が失敗した原因".into())]))
    } else if summary == "skipped: static-only mode" {
        ("静的検査のみの実行のため省略".to_string(), Followup::Rerun(with(subject(check), " を省略した実行設定")))
    } else if summary == "skipped: --fail-fast after an earlier failure" {
        (
            "先行する失敗で打ち切り（--fail-fast）".to_string(),
            Followup::Rerun(with(subject(check), " を打ち切った先行の失敗")),
        )
    } else {
        ("省略（理由の記録なし）".to_string(), confirm(with(subject(check), " が省略された理由")))
    };
    Verdict::unverified(Reason::Skipped, text, followup)
}

fn warn(check: &Check, summary: &str) -> Verdict {
    let (text, followup) = if summary.ends_with("; allowed by --allow-ruler-changes") {
        (
            "保護ファイルの変更を --allow-ruler-changes で許容".to_string(),
            Followup::Confirm(vec![Part::Text("保護ファイルの変更が承認済みか".into())]),
        )
    } else if summary.ends_with("; the check is vacuous") || summary.ends_with("; check is vacuous") {
        ("検査対象がなく空振り".to_string(), Followup::Confirm(with(subject(check), " の検査対象")))
    } else {
        ("警告（理由の記録なし）".to_string(), Followup::Confirm(with(subject(check), " の警告内容")))
    };
    Verdict::unverified(Reason::Warning, text, followup)
}

// ---- decision tables ------------------------------------------------------

struct Vector {
    row: u64,
    args: Vec<(String, Value)>,
    input: Option<String>,
    expected: Option<String>,
}

struct Table {
    name: String,
    doc: Option<String>,
    vectors: Vec<Vector>,
}

impl Table {
    /// The input shown first: one from the row with the fewest inputs, which
    /// is usually a boundary such as `rows=1000`.
    fn representative(&self) -> usize {
        let mut per_row: BTreeMap<u64, (usize, usize)> = BTreeMap::new();
        for (i, v) in self.vectors.iter().enumerate() {
            per_row.entry(v.row).or_insert((0, i)).0 += 1;
        }
        per_row.values().min_by_key(|(n, first)| (*n, *first)).map_or(0, |(_, first)| *first)
    }

    /// "出力方式" when the table is documented, otherwise "判定表 `mode`".
    fn title(&self) -> Vec<Part> {
        match &self.doc {
            Some(doc) => vec![Part::Text(doc.clone())],
            None => vec![Part::Text("判定表 ".into()), Part::Code(self.name.clone()), Part::Text(" ".into())],
        }
    }
}

fn find_table(check: &Check, payload: &Payload) -> Result<Table, Verdict> {
    let no_table = || Verdict::unverified(Reason::Invalid, "判定表の記録がない".into(), Followup::Record);
    let decisions = payload.decisions.ok_or_else(no_table)?;
    let found: Vec<&Value> = decisions
        .iter()
        .filter(|d| d.get("req_id").and_then(Value::as_str) == Some(check.requirement.as_str()))
        .collect();
    let d = match found.as_slice() {
        [] => return Err(no_table()),
        [one] => *one,
        _ => {
            return Err(Verdict::unverified(
                Reason::NeedsReview,
                "判定表を1件に特定できない".into(),
                Followup::Confirm(with(subject(check), " の判定表")),
            ))
        }
    };
    let broken = || Verdict::unverified(Reason::Invalid, "判定表の記録が破損".into(), Followup::Record);
    let name = d.get("name").and_then(Value::as_str).filter(|n| is_ident(n)).ok_or_else(broken)?;
    let doc = d.get("doc").and_then(Value::as_str).and_then(value).filter(|s| s.chars().count() <= 40);
    let mut vectors = Vec::new();
    for v in d.get("vectors").and_then(Value::as_array).ok_or_else(broken)? {
        let row = v.get("row_index").and_then(Value::as_u64).ok_or_else(broken)?;
        let mut args = Vec::new();
        for a in v.get("args").and_then(Value::as_array).ok_or_else(broken)? {
            match a.as_array().map(Vec::as_slice) {
                Some([Value::String(k), val]) => args.push((k.clone(), val.clone())),
                _ => return Err(broken()),
            }
        }
        let expected = v.get("expected").ok_or_else(broken)?;
        let expected = match expected.get("variant").and_then(Value::as_str) {
            Some(variant) => value(variant),
            None => scalar(expected),
        };
        let input = args
            .iter()
            .map(|(k, val)| scalar(val).map(|s| format!("{k}={s}")))
            .collect::<Option<Vec<_>>>()
            .and_then(|parts| value(&parts.join(", ")));
        vectors.push(Vector { row, args, input, expected });
    }
    Ok(Table { name: name.to_string(), doc, vectors })
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => value(s),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => None,
        other => value(&other.to_string()),
    }
}
