//! Reading converted results of existing CI tests (docs/contract.md, "既存 CI の読み方").

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::fields::{FieldError, Obj};
use crate::model::{Case, Followup, Part, Reason};
use crate::policy::{Check, Source};
use crate::record::Record;
use crate::text::value;
use crate::verdict::{SourceVerdicts, Verdict};

pub fn evaluate(record: &Record, source: &Source) -> SourceVerdicts {
    let entries = match read_entries(&record.payload) {
        Ok(e) => e,
        Err(summary) => {
            let v = Verdict::unverified(Reason::Invalid, summary.into(), Followup::Record);
            return SourceVerdicts { verdicts: vec![v; source.checks.len()], warnings: Vec::new() };
        }
    };

    let mut warnings = Vec::new();
    let mut broken_cases = 0;
    let mut verdicts = Vec::new();
    for check in &source.checks {
        let found: Vec<&Map<String, Value>> =
            entries.iter().filter(|(id, _)| *id == check.id).map(|(_, e)| *e).collect();
        verdicts.push(match found.as_slice() {
            [] => Verdict::unverified(Reason::MissingCheck, "記録に該当する検査がない".into(), Followup::Record),
            [one] => {
                let (v, cases_ok) = judge(check, one, &record.tool);
                if !cases_ok {
                    broken_cases += 1;
                }
                v
            }
            many => Verdict::unverified(
                Reason::Duplicate,
                format!("同じ検査の記録が{}件あり採用せず", many.len()),
                Followup::Record,
            ),
        });
    }

    let listed: BTreeSet<&str> = source.checks.iter().map(|c| c.id.as_str()).collect();
    let unlisted = entries.iter().filter(|(id, _)| !listed.contains(id)).count();
    if unlisted > 0 {
        warnings.push(format!("{}: 一覧にない検査記録{}件を判定に加えていません", source.id, unlisted));
    }
    if broken_cases > 0 {
        warnings.push(format!(
            "{}: 個別値（cases）の形式が不正な検査が{}件あり、個別値を表示していません",
            source.id, broken_cases
        ));
    }
    SourceVerdicts { verdicts, warnings }
}

type Entries<'a> = Vec<(&'a str, &'a Map<String, Value>)>;

/// `payload.checks[]` keyed by id. An entry without a readable id could be
/// any check, so it spoils the whole file rather than one row.
fn read_entries(payload: &Value) -> Result<Entries<'_>, &'static str> {
    let p = payload.as_object().ok_or("記録の形式が不正（payload）")?;
    if p.keys().any(|k| k != "checks") {
        return Err("記録の形式が不正（payload に未知のキー）");
    }
    let checks = p.get("checks").and_then(Value::as_array).ok_or("記録の形式が不正（payload.checks）")?;
    checks
        .iter()
        .map(|c| {
            let obj = c.as_object().ok_or("記録の形式が不正（payload.checks[]）")?;
            let id = obj.get("id").and_then(Value::as_str).ok_or("記録の形式が不正（検査IDのない記録）")?;
            Ok((id, obj))
        })
        .collect()
}

struct Counts {
    executed: Option<u64>,
    failed: Option<u64>,
    skipped: Option<u64>,
}

fn subject(check: &Check) -> String {
    format!("{} / {}", check.requirement, check.kind)
}

/// One entry of `payload.checks[]`.
struct Entry {
    status: String,
    counts: Counts,
    /// The readable cases and how many values could not be shown, or `None`
    /// when `cases` is malformed.
    cases: Option<(Vec<Case>, usize)>,
}

fn read_entry(entry: &Map<String, Value>) -> Result<Entry, FieldError> {
    let wrapped = Value::Object(entry.clone());
    let mut o = Obj::new(&wrapped, "")?;
    o.string("id")?;
    let status = o.string("status")?.to_string();
    let counts =
        Counts { executed: o.opt_uint("executed")?, failed: o.opt_uint("failed")?, skipped: o.opt_uint("skipped")? };
    let cases = o.get("cases").map_or(Some((Vec::new(), 0)), read_cases);
    o.deny_unknown()?;
    Ok(Entry { status, counts, cases })
}

/// The verdict for one entry, and whether its `cases` were well formed.
fn judge(check: &Check, entry: &Map<String, Value>, tool: &str) -> (Verdict, bool) {
    let Ok(entry) = read_entry(entry) else {
        return (Verdict::unverified(Reason::Invalid, "検査記録の形式が不正".into(), Followup::Record), true);
    };
    let cases_ok = entry.cases.is_some();
    let mut v = classify(check, &entry.status, &entry.counts, tool);
    let (cases, hidden) = entry.cases.unwrap_or_default();
    if hidden > 0 {
        v.summary.push_str(&format!("。表示できない個別値{hidden}件は null"));
    }
    v.cases = cases;
    v.detail.case_origins = vec![None; v.cases.len()];
    (v, cases_ok)
}

fn classify(check: &Check, status: &str, c: &Counts, tool: &str) -> Verdict {
    let invalid = |s: &str| Verdict::unverified(Reason::Invalid, s.to_string(), Followup::Record);
    let rerun = |reason: Reason, summary: String, cause: &str| {
        Verdict::unverified(reason, summary, Followup::Rerun(vec![Part::Text(format!("{}{cause}", subject(check)))]))
    };
    if let (Some(e), Some(f)) = (c.executed, c.failed) {
        if f > e {
            return invalid("件数が矛盾（失敗が実行より多い）");
        }
    }
    match status {
        "pass" => {
            let (Some(executed), Some(failed), Some(skipped)) = (c.executed, c.failed, c.skipped) else {
                return invalid("成功とあるが件数が不明");
            };
            if failed > 0 {
                return invalid("成功とあるが失敗件数がある");
            }
            if executed == 0 {
                return rerun(Reason::NoTests, "成功とあるが実行0件".into(), " でテストが実行されなかった理由");
            }
            if skipped > 0 {
                return rerun(
                    Reason::Skipped,
                    format!("一部省略（{executed}件実行・{skipped}件省略）"),
                    " で省略されたテスト",
                );
            }
            Verdict::verified(format!("{executed}件実行・すべて成功"))
        }
        "fail" => {
            let (Some(executed), Some(failed)) = (c.executed, c.failed) else {
                return invalid("失敗とあるが件数が不明");
            };
            if failed == 0 {
                return invalid("失敗とあるが不一致が0件");
            }
            let mut summary = format!("{executed}件中{failed}件でアサーション不一致");
            if let Some(s) = c.skipped.filter(|s| *s > 0) {
                summary.push_str(&format!("・{s}件省略"));
            }
            if let Some(job) = value(tool) {
                summary.push_str(&format!("（{job}）"));
            }
            let mut v = Verdict::mismatch(Reason::AssertionFailed, summary);
            v.detail.failed_of = Some((failed, executed));
            v
        }
        "skip" => rerun(Reason::Skipped, "省略".into(), " が省略された理由"),
        "cancelled" => rerun(Reason::Cancelled, "実行中断".into(), " が中断した理由"),
        "timeout" => rerun(Reason::Timeout, "時間切れ".into(), " が時間切れになった原因"),
        "error" => rerun(Reason::ExecutionError, "実行失敗".into(), " の実行失敗の原因"),
        _ => Verdict::unverified(Reason::Unsupported, "未知の状態".into(), Followup::Record),
    }
}

/// `[{"input": .., "expected": .., "actual": ..}]`; each value a string or
/// `null`. Returns the cases and how many values were too long or blank to
/// show, or `None` when malformed.
fn read_cases(v: &Value) -> Option<(Vec<Case>, usize)> {
    let mut out = Vec::new();
    let mut hidden = 0;
    for item in v.as_array()? {
        let obj = item.as_object()?;
        if obj.keys().any(|k| !matches!(k.as_str(), "input" | "expected" | "actual")) {
            return None;
        }
        let mut field = |k: &str| -> Option<Option<String>> {
            match obj.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(Value::String(s)) => {
                    let shown = value(s);
                    hidden += usize::from(shown.is_none());
                    Some(shown)
                }
                Some(_) => None,
            }
        };
        let case = Case { input: field("input")?, expected: field("expected")?, actual: field("actual")? };
        out.push(case);
    }
    Some((out, hidden))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check() -> Check {
        Check {
            id: "regression".into(),
            requirement: "CSV-001".into(),
            kind: "unit".into(),
            required: true,
            owner: "o".into(),
        }
    }

    fn judge_json(v: Value) -> Verdict {
        judge(&check(), v.as_object().unwrap(), "csv-regression@1").0
    }

    #[test]
    fn pass_needs_tests_and_no_skips() {
        let v = judge_json(json!({"id":"regression","status":"pass","executed":12,"failed":0,"skipped":0}));
        assert_eq!(v.reason, None);
        assert_eq!(v.summary, "12件実行・すべて成功");
        let v = judge_json(json!({"id":"regression","status":"pass","executed":0,"failed":0,"skipped":0}));
        assert_eq!(v.reason, Some(Reason::NoTests));
        let v = judge_json(json!({"id":"regression","status":"pass","executed":10,"failed":0,"skipped":2}));
        assert_eq!(v.reason, Some(Reason::Skipped));
        let v = judge_json(json!({"id":"regression","status":"pass","executed":10}));
        assert_eq!(v.reason, Some(Reason::Invalid));
    }

    #[test]
    fn fail_is_a_mismatch_only_with_failures() {
        let v = judge_json(json!({"id":"regression","status":"fail","executed":12,"failed":1,"skipped":0,
            "cases":[{"input":"rows=1000","expected":"sync","actual":"queue"}]}));
        assert_eq!(v.reason, Some(Reason::AssertionFailed));
        assert_eq!(v.cases[0].actual.as_deref(), Some("queue"));
        let v = judge_json(json!({"id":"regression","status":"fail","executed":12,"failed":0}));
        assert_eq!(v.reason, Some(Reason::Invalid));
        let v = judge_json(json!({"id":"regression","status":"fail","executed":1,"failed":2}));
        assert_eq!(v.reason, Some(Reason::Invalid));
    }

    #[test]
    fn interrupted_runs_are_told_apart() {
        for (status, reason) in [
            ("skip", Reason::Skipped),
            ("cancelled", Reason::Cancelled),
            ("timeout", Reason::Timeout),
            ("error", Reason::ExecutionError),
            ("flaky", Reason::Unsupported),
        ] {
            assert_eq!(judge_json(json!({"id":"regression","status":status})).reason, Some(reason), "{status}");
        }
    }

    #[test]
    fn values_too_long_to_show_become_null_with_a_note() {
        let long = "x".repeat(500);
        let v = judge_json(json!({"id":"regression","status":"fail","executed":1,"failed":1,
            "cases":[{"input":"rows=1","expected":long,"actual":"q"}]}));
        assert_eq!(v.cases[0].expected, None);
        assert!(v.summary.ends_with("。表示できない個別値1件は null"), "{}", v.summary);
    }

    #[test]
    fn malformed_cases_are_dropped_not_fatal() {
        let (v, ok) = judge(
            &check(),
            json!({"id":"regression","status":"fail","executed":1,"failed":1,"cases":[{"input":1}]})
                .as_object()
                .unwrap(),
            "t",
        );
        assert!(!ok);
        assert_eq!(v.reason, Some(Reason::AssertionFailed));
        assert!(v.cases.is_empty());
    }
}
