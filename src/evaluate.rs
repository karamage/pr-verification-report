//! From the approved list, the context and the records to one report (docs/contract.md, "PR 全体の判定").

use std::path::Path;

use crate::context::{ClaimValue, Context};
use crate::model::{Claim, Counts, Decision, Followup, Next, Part, Reason, Report, Row, SourceView, Status};
use crate::policy::{Policy, SourceType};
use crate::record;
use crate::verdict::{SourceVerdicts, Verdict};
use crate::{ci, rubicon};

/// Build the report. `results` is `None` when the results directory does not
/// exist, which means every record is missing.
pub fn evaluate(policy: &Policy, ctx: &Context, results: Option<&Path>) -> Report {
    let mut warnings = Vec::new();
    let mut rows = Vec::new();
    let mut sources = Vec::new();

    for source in &policy.sources {
        let loaded = record::load(results, source, ctx);
        let (outcome, adopted) = match &loaded {
            Ok(rec) => (
                match &source.kind {
                    SourceType::Rubicon { gate } => rubicon::evaluate(rec, gate, source),
                    SourceType::Ci => ci::evaluate(rec, source),
                },
                Some(rec),
            ),
            Err(rejection) => {
                (SourceVerdicts { verdicts: vec![rejection.clone(); source.checks.len()], warnings: Vec::new() }, None)
            }
        };
        warnings.extend(outcome.warnings);
        sources.push(SourceView {
            id: source.id.clone(),
            rerun: source.rerun.clone(),
            tool: adopted.map(|r| r.tool.clone()),
        });
        for (check, verdict) in source.checks.iter().zip(outcome.verdicts) {
            rows.push(row(source.id.clone(), source.rerun.clone(), check, verdict, adopted));
        }
    }

    warnings.extend(attach_claims(&mut rows, ctx));
    if let Some(dir) = results {
        let n = unlisted_files(dir, policy);
        if n > 0 {
            warnings.push(format!("結果ディレクトリに一覧にないJSONファイルが{n}件あります（読んでいません）"));
        }
    }
    let ran_without_record = rows
        .iter()
        .filter(|r| r.ai_claim == Some(Claim::Ran) && r.status == Status::Unverified && r.actor.is_none())
        .count();
    if ran_without_record > 0 {
        warnings
            .push(format!("AIが実施と申告した検査のうち{ran_without_record}件は、採用できる記録がないため未確認です"));
    }

    let mut counts = Counts::default();
    for r in &rows {
        if r.required {
            counts.required.add(r.status)
        } else {
            counts.optional.add(r.status)
        }
    }
    rows.sort_by_key(group);

    let decision = if counts.required.mismatch + counts.optional.mismatch > 0 {
        Decision::ChangesRequested
    } else if counts.required.unverified > 0 {
        Decision::Hold
    } else {
        Decision::ReadyForReview
    };
    let next = next_action(decision, &rows, &counts);

    Report {
        repository: ctx.repository.clone(),
        pr: ctx.pr,
        sha: ctx.sha.clone(),
        run: ctx.run.clone(),
        revision: ctx.revision.clone(),
        decision,
        next,
        counts,
        checks: rows,
        out_of_scope: policy.out_of_scope.clone(),
        warnings,
        sources,
    }
}

fn row(
    source: String,
    rerun: String,
    check: &crate::policy::Check,
    v: Verdict,
    adopted: Option<&record::Record>,
) -> Row {
    Row {
        id: check.id.clone(),
        requirement: check.requirement.clone(),
        kind: check.kind.clone(),
        required: check.required,
        source,
        owner: check.owner.clone(),
        ai_claim: None,
        actor: adopted.map(|r| r.actor),
        tool: adopted.map(|r| r.tool.clone()),
        status: v.status,
        reason: v.reason,
        cases: v.cases,
        omitted: v.omitted,
        summary: v.summary,
        rerun,
        detail: v.detail,
    }
}

/// Claims never change a verdict; unknown ids and values are counted.
fn attach_claims(rows: &mut [Row], ctx: &Context) -> Vec<String> {
    let mut unknown = 0;
    let mut invalid = 0;
    for (id, claim) in &ctx.ai_claims {
        match rows.iter_mut().find(|r| &r.id == id) {
            None => unknown += 1,
            Some(row) => match claim {
                ClaimValue::Valid(c) => row.ai_claim = Some(*c),
                ClaimValue::Invalid => invalid += 1,
            },
        }
    }
    let mut w = Vec::new();
    if unknown > 0 {
        w.push(format!("AIの申告のうち、一覧にない検査IDへの{unknown}件を無視しました"));
    }
    if invalid > 0 {
        w.push(format!("AIの申告のうち、ran・not_run 以外の値{invalid}件を無視しました"));
    }
    w
}

fn unlisted_files(dir: &Path, policy: &Policy) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.strip_suffix(".json").is_some_and(|stem| !policy.sources.iter().any(|s| s.id == stem)))
        .count()
}

/// Display order (docs/contract.md, "JSON v1 の出力"): mismatch, required unverified, optional unverified,
/// verified. The sort is stable, so declaration order holds within a group.
fn group(r: &Row) -> u8 {
    match (r.status, r.required) {
        (Status::Mismatch, _) => 0,
        (Status::Unverified, true) => 1,
        (Status::Unverified, false) => 2,
        (Status::Verified, _) => 3,
    }
}

// ---- next action ----------------------------------------------------------

fn next_action(decision: Decision, rows: &[Row], counts: &Counts) -> Next {
    if decision == Decision::ReadyForReview {
        let mut notes = Vec::new();
        if counts.optional.unverified > 0 {
            notes.push(vec![Part::Text(format!(
                "任意の未確認{}件は理由とともに表に残しています",
                counts.optional.unverified
            ))]);
        }
        return Next {
            owner: "レビュアー".into(),
            action: vec![Part::Text("対象外の項目と変更の意図を確認してください".into())],
            notes,
        };
    }

    // The row that decides who acts first. Within the first group of the
    // table, a cause outranks its consequences: a protected-file change that
    // needs approval comes before the checks rubicon skipped because of it.
    let top = rows.iter().filter(|r| group(r) == group(&rows[0])).min_by_key(|r| urgency(r)).unwrap_or(&rows[0]);
    let peers: Vec<&Row> = rows
        .iter()
        .filter(|r| {
            group(r) == group(top) && r.owner == top.owner && same_kind(&r.detail.followup, &top.detail.followup)
        })
        .collect();

    let mut sources: Vec<&str> = Vec::new();
    for r in &peers {
        if !sources.contains(&r.source.as_str()) {
            sources.push(&r.source);
        }
    }
    let mut action = match &top.detail.followup {
        Followup::Fix => fix_sentence(top),
        Followup::Record => {
            let mut parts = join(sources.iter().map(|s| vec![Part::Code(s.to_string())]).collect(), "と");
            parts.push(Part::Text(" の記録を確認し、再実行してください".into()));
            parts
        }
        Followup::Confirm(_) | Followup::Rerun(_) => {
            let mut phrases: Vec<Vec<Part>> = Vec::new();
            for r in &peers {
                if let Followup::Confirm(p) | Followup::Rerun(p) = &r.detail.followup {
                    if !phrases.contains(p) {
                        phrases.push(p.clone());
                    }
                }
            }
            let mut parts = join(phrases, "と、");
            parts.push(Part::Text(match top.detail.followup {
                Followup::Confirm(_) => "を確認してください".into(),
                _ => "を確認し、再実行してください".into(),
            }));
            parts
        }
        Followup::None => vec![Part::Text("表の内容を確認してください".into())],
    };

    let mut notes = Vec::new();
    if decision == Decision::ChangesRequested {
        let other_mismatch = counts.required.mismatch + counts.optional.mismatch - 1;
        if other_mismatch > 0 {
            action.push(Part::Text(format!("。不一致はほかに{other_mismatch}件あります")));
        }
        if counts.required.unverified > 0 {
            action.push(Part::Text(format!("。必須の未確認も{}件あります", counts.required.unverified)));
        }
    } else {
        // Rows the action already settles: its peers, and for a broken or
        // missing record every row of the same source, whoever owns it.
        let covered = rows
            .iter()
            .filter(|r| group(r) == group(top))
            .filter(|r| {
                peers.iter().any(|p| std::ptr::eq(*p, *r))
                    || (top.detail.followup == Followup::Record
                        && r.detail.followup == Followup::Record
                        && sources.contains(&r.source.as_str()))
            })
            .count();
        let rest = counts.required.unverified.saturating_sub(covered);
        if rest > 0 {
            notes.push(vec![Part::Text(format!("必須の未確認はほかに{rest}件あります"))]);
        }
        for r in rows.iter().filter(|r| r.status == Status::Verified) {
            if let Some(p) = &r.detail.progress {
                notes.push(p.clone());
            }
        }
    }
    Next { owner: top.owner.clone(), action, notes }
}

fn urgency(r: &Row) -> u8 {
    match r.reason {
        Some(Reason::NeedsReview) => 0,
        Some(
            Reason::MissingSource
            | Reason::MissingCheck
            | Reason::Duplicate
            | Reason::Invalid
            | Reason::Unsupported
            | Reason::WrongSource
            | Reason::WrongSha
            | Reason::WrongRun
            | Reason::WrongRevision,
        ) => 1,
        Some(Reason::ExecutionError | Reason::Timeout | Reason::Cancelled | Reason::NoTests) => 2,
        _ => 3,
    }
}

fn same_kind(a: &Followup, b: &Followup) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

fn join(items: Vec<Vec<Part>>, sep: &str) -> Vec<Part> {
    let mut out = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(Part::Text(sep.into()));
        }
        out.extend(item);
    }
    out
}

/// "CSV-001 で `rows=1000` の期待値は `sync`、実測は `queue` です。…"
fn fix_sentence(r: &Row) -> Vec<Part> {
    let mut parts = Vec::new();
    let first = r.cases.first();
    let label = if r.reason == Some(Reason::Counterexample) {
        r.requirement.clone()
    } else {
        format!("{} / {}", r.requirement, r.kind)
    };
    match first {
        Some(case) if case.input.is_some() && case.expected.is_some() => {
            parts.push(Part::Text(format!("{label} で ")));
            parts.push(Part::Code(case.input.clone().unwrap_or_default()));
            parts.push(Part::Text(" の期待値は ".into()));
            parts.push(Part::Code(case.expected.clone().unwrap_or_default()));
            match &case.actual {
                Some(a) => {
                    parts.push(Part::Text("、実測は ".into()));
                    parts.push(Part::Code(a.clone()));
                    parts.push(Part::Text(" です".into()));
                }
                None => parts.push(Part::Text(" ですが、一致しませんでした（実測の記録なし）".into())),
            }
            if r.cases.len() > 1 {
                parts.push(Part::Text(format!("（ほか{}件）", r.cases.len() - 1)));
            }
        }
        _ => match r.detail.failed_of {
            Some((failed, total)) => {
                parts.push(Part::Text(format!("{label} で{total}件中{failed}件が不一致です")));
            }
            None => parts.push(Part::Text(format!("{label} で不一致が見つかりました"))),
        },
    }
    parts.push(Part::Text(if r.reason == Some(Reason::Counterexample) {
        "。実装か判定表を直し、同じ判定表で再実行してください".into()
    } else {
        "。実装と期待値を確認し、同じテストを再実行してください".into()
    }));
    parts
}
