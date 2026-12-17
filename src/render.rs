//! Markdown and JSON v1 (docs/contract.md). Both are rendered from the same `Report`, so
//! decision, counts, row order and exit code cannot disagree.

use std::fmt::Write as _;

use serde::Serialize;

use crate::model::{Case, Claim, Counts, Decision, Part, Report, Row, Status, Tally};
use crate::text::{clean, code, html, md};

/// Counterexamples shown per check in Markdown; the rest are in JSON.
const SHOWN_CASES: usize = 3;
/// Inputs listed in a folded section, which keeps a PR comment well under
/// GitHub's 65,536-character limit; the rest are in JSON.
const FOLDED_CASES: usize = 50;

// ---- JSON -----------------------------------------------------------------

#[derive(Serialize)]
struct JsonReport<'a> {
    schema: u8,
    repository: &'a str,
    pr: Option<u64>,
    sha: &'a str,
    run: &'a str,
    revision: String,
    decision: Decision,
    next: JsonNext,
    counts: Counts,
    checks: Vec<Row>,
    out_of_scope: Vec<String>,
    warnings: &'a [String],
}

#[derive(Serialize)]
struct JsonNext {
    owner: String,
    action: String,
}

pub fn json(r: &Report) -> String {
    let checks = r
        .checks
        .iter()
        .map(|row| {
            let mut row = row.clone();
            for s in [&mut row.requirement, &mut row.kind, &mut row.owner, &mut row.summary, &mut row.rerun] {
                *s = clean(s);
            }
            row.tool = row.tool.as_deref().map(clean);
            row
        })
        .collect();
    let doc = JsonReport {
        schema: 1,
        repository: &r.repository,
        pr: r.pr,
        sha: &r.sha,
        run: &r.run,
        revision: clean(&r.revision),
        decision: r.decision,
        next: JsonNext { owner: clean(&r.next.owner), action: clean(&r.next.action_text()) },
        counts: r.counts,
        checks,
        out_of_scope: r.out_of_scope.iter().map(|s| clean(s)).collect(),
        warnings: &r.warnings,
    };
    let mut out = serde_json::to_string_pretty(&doc).expect("report serializes");
    out.push('\n');
    out
}

// ---- Markdown -------------------------------------------------------------

pub fn markdown(r: &Report) -> String {
    let mut out = String::new();
    let has_optional = r.counts.optional.total() > 0;

    // Verdict and tallies.
    let _ = write!(out, "**{} ｜ {}", r.decision.label(), tally("必須", &r.counts.required));
    if has_optional {
        let _ = write!(out, " ｜ {}", tally("任意", &r.counts.optional));
    }
    out.push_str("**\n\n");

    // Who does what next.
    let _ = write!(out, "**{}**　{}。", md(&r.next.owner), parts(&r.next.action));
    for note in &r.next.notes {
        let _ = write!(out, "{}。", parts(note));
    }
    out.push_str("\n\n");

    // What was checked.
    match r.pr {
        Some(pr) => {
            let _ = write!(out, "{} PR #{pr}", md(&r.repository));
        }
        None => {
            let _ = write!(out, "{}（ローカル再現）", md(&r.repository));
        }
    }
    let _ = writeln!(
        out,
        " · 対象 {} · 検査一覧 {} · 実行 {}\n",
        code(&r.sha, false),
        code(&r.revision, false),
        code(&r.run, false)
    );

    table(&mut out, r, has_optional);
    counterexamples(&mut out, r);
    examples(&mut out, r);

    if !r.warnings.is_empty() {
        out.push_str("**注意**\n\n");
        for w in &r.warnings {
            let _ = writeln!(out, "- {}", md(w));
        }
        out.push('\n');
    }

    if r.out_of_scope.is_empty() {
        out.push_str("**対象外**　一覧に記載なし。\n\n");
    } else {
        let items: Vec<String> = r.out_of_scope.iter().map(|s| md(s)).collect();
        let _ = writeln!(out, "**対象外**　{}。\n", items.join("、"));
    }

    rerun(&mut out, r);
    let _ = writeln!(
        out,
        "<!-- pr-verification-report decision={} sha={} run={} -->",
        decision_key(r.decision),
        r.sha,
        r.run
    );
    out
}

fn decision_key(d: Decision) -> &'static str {
    match d {
        Decision::ChangesRequested => "changes_requested",
        Decision::Hold => "hold",
        Decision::ReadyForReview => "ready_for_review",
    }
}

fn tally(label: &str, t: &Tally) -> String {
    format!("{label}{}件中、確認済み{}件・不一致{}件・未確認{}件", t.total(), t.verified, t.mismatch, t.unverified)
}

fn parts(ps: &[Part]) -> String {
    ps.iter()
        .map(|p| match p {
            Part::Text(t) => md(t),
            Part::Code(c) => code(c, false),
        })
        .collect()
}

fn subject(row: &Row) -> String {
    format!("{} / {}", md(&row.requirement), md(&row.kind))
}

fn table(out: &mut String, r: &Report, has_optional: bool) {
    if has_optional {
        out.push_str("| 要件・検査 | 区分 | AIの申告 | 実行記録 | 判定 | 根拠 |\n|---|---|---|---|---|---|\n");
    } else {
        out.push_str("| 要件・検査 | AIの申告 | 実行記録 | 判定 | 根拠 |\n|---|---|---|---|---|\n");
    }
    for row in &r.checks {
        let actor = row.actor.map_or("記録なし", |a| a.label());
        let status = match row.status {
            Status::Mismatch => format!("**{}**", row.status.label()),
            s => s.label().to_string(),
        };
        let mut basis = md(&row.summary);
        if row.ai_claim == Some(Claim::Ran) && row.status == Status::Unverified && row.actor.is_none() {
            basis.push_str("。AIの実施申告を裏付ける記録なし");
        }
        let _ = write!(out, "| {} | ", subject(row));
        if has_optional {
            let _ = write!(out, "{} | ", if row.required { "必須" } else { "任意" });
        }
        let _ = writeln!(
            out,
            "{} | {} · {} | {} | {} |",
            Claim::label(row.ai_claim),
            actor,
            md(&row.source),
            status,
            basis
        );
    }
    out.push('\n');
}

fn case_text(case: &Case, with_actual: bool) -> String {
    let v = |x: &Option<String>| x.as_deref().map_or_else(|| "記録なし".to_string(), |s| code(s, false));
    let mut s = format!("入力 {}、期待値 {}", v(&case.input), v(&case.expected));
    if with_actual {
        let _ = write!(s, "、実測 {}", v(&case.actual));
    }
    s
}

fn counterexamples(out: &mut String, r: &Report) {
    let rows: Vec<&Row> = r.checks.iter().filter(|row| row.status == Status::Mismatch).collect();
    if rows.iter().all(|row| row.cases.is_empty() && row.omitted == 0) {
        return;
    }
    out.push_str("**反例**\n\n");
    for row in rows {
        for (i, case) in row.cases.iter().take(SHOWN_CASES).enumerate() {
            let _ = write!(out, "- {}　{}", subject(row), case_text(case, true));
            if let Some(Some(origin)) = row.detail.case_origins.get(i) {
                let _ = write!(out, "（{}）", parts(origin));
            }
            out.push('\n');
        }
        if row.cases.len() > SHOWN_CASES {
            let _ = writeln!(
                out,
                "- {}　ほか{}件は JSON レポートの {} を参照",
                subject(row),
                row.cases.len() - SHOWN_CASES,
                code(&format!("checks[id={}].cases", row.id), false)
            );
        }
        if row.omitted > 0 {
            let _ = writeln!(
                out,
                "- {}　記録上の省略{}件は入手先 {} の元の記録を参照",
                subject(row),
                row.omitted,
                code(&row.source, false)
            );
        }
    }
    out.push('\n');
}

fn examples(out: &mut String, r: &Report) {
    let rows: Vec<&Row> =
        r.checks.iter().filter(|row| row.status == Status::Verified && !row.cases.is_empty()).collect();
    let many = rows.len() > 1;
    for row in rows {
        let i = row.detail.representative.unwrap_or(0).min(row.cases.len() - 1);
        let case = &row.cases[i];
        let n = row.cases.len();
        let recorded_actual = row.cases.iter().any(|c| c.actual.is_some());
        out.push_str("**照合例**　");
        if many {
            let _ = write!(out, "{}：", subject(row));
        }
        out.push_str(&case_text(case, recorded_actual));
        if recorded_actual {
            let _ = writeln!(out, "。この入力を含む{n}件を記録。\n");
        } else if n == 1 {
            out.push_str("。1件の一致を記録。個別の実測値は保存されていません。\n\n");
        } else {
            let _ = writeln!(out, "。この入力を含む{n}件の一致を記録。個別の実測値は保存されていません。\n");
        }
        if n > 1 {
            let _ = writeln!(
                out,
                "<details>\n<summary>照合した{n}入力（{} / {}）</summary>\n",
                html(&row.requirement),
                html(&row.kind)
            );
            out.push_str("| 入力 | 期待値 | 実測 |\n|---|---|---|\n");
            for c in row.cases.iter().take(FOLDED_CASES) {
                let v = |x: &Option<String>| x.as_deref().map_or_else(|| "記録なし".to_string(), |s| code(s, true));
                let _ = writeln!(out, "| {} | {} | {} |", v(&c.input), v(&c.expected), v(&c.actual));
            }
            if n > FOLDED_CASES {
                let _ = writeln!(
                    out,
                    "\nほか{}件は JSON レポートの {} を参照。",
                    n - FOLDED_CASES,
                    code(&format!("checks[id={}].cases", row.id), false)
                );
            }
            out.push_str("\n</details>\n\n");
        }
    }
}

fn rerun(out: &mut String, r: &Report) {
    let line = |s: &crate::model::SourceView| {
        let mut l = md(&s.rerun);
        if let Some(tool) = &s.tool {
            let _ = write!(l, "（{}）", md(tool));
        }
        l
    };
    match r.sources.as_slice() {
        [one] => {
            let _ = writeln!(
                out,
                "**再実行**　{}。記録は実行 {} の {} を参照。\n",
                line(one),
                code(&r.run, false),
                code(&one.id, false)
            );
        }
        many => {
            out.push_str("**再実行**\n\n");
            for s in many {
                let _ = writeln!(out, "- {}　{}", code(&s.id, false), line(s));
            }
            let _ = writeln!(out, "\n記録は実行 {} の各入手先を参照。\n", code(&r.run, false));
        }
    }
}
