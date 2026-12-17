//! One result file per source, and whether it may be used (docs/contract.md, "results").

use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::fields::{check_text, FieldError, Obj};
use crate::input::{read_file, ReadError, RESULT_LIMIT};
use crate::json;
use crate::model::{Actor, Followup, Reason};
use crate::policy::{Source, SourceType};
use crate::verdict::Verdict;

/// The only rubicon version whose output this build reads.
pub const RUBICON_TOOL: &str = "rubicon 0.2.0";

/// A record that matched this run and may be read.
#[derive(Debug)]
pub struct Record {
    pub actor: Actor,
    pub tool: String,
    pub exit_code: Option<i64>,
    pub payload: Value,
}

/// A record that cannot be used: every check of the source gets this verdict.
pub type Rejection = Verdict;

pub fn load(dir: Option<&Path>, source: &Source, ctx: &Context) -> Result<Record, Rejection> {
    let Some(dir) = dir else {
        return Err(missing());
    };
    let bytes = read_file(&dir.join(format!("{}.json", source.id)), RESULT_LIMIT, false).map_err(|e| match e {
        ReadError::Missing => missing(),
        ReadError::Symlink => invalid("シンボリックリンクのため不採用".into()),
        ReadError::NotRegular => invalid("通常のファイルでないため不採用".into()),
        ReadError::TooLarge => invalid("上限の10 MiBを超えるため不採用".into()),
        ReadError::Unreadable => invalid("ファイルを読み込めないため不採用".into()),
    })?;
    let value = json::parse(&bytes).map_err(|e| invalid(format!("記録が破損（{e}）")))?;
    adopt(&value, source, ctx)
}

fn adopt(value: &Value, source: &Source, ctx: &Context) -> Result<Record, Rejection> {
    let broken = |e: FieldError| invalid(format!("記録の形式が不正（{e}）"));
    let mut o = Obj::new(value, "").map_err(broken)?;
    if o.schema_v1().is_err() {
        return Err(reject(Reason::Unsupported, "未対応の記録形式（schema）", Followup::Record));
    }

    // Identity first, in the documented order, so that a stale record is reported
    // as stale even when its other fields are also off.
    let id_source = o.string("source").map_err(broken)?;
    if id_source != source.id {
        return Err(reject(Reason::WrongSource, "別の入手先の記録のため不採用", Followup::Record));
    }
    if o.string("sha").map_err(broken)? != ctx.sha {
        return Err(reject(Reason::WrongSha, "対象と異なるコミットの記録のため不採用", Followup::Record));
    }
    if o.string("run").map_err(broken)? != ctx.run {
        return Err(reject(Reason::WrongRun, "別の実行・試行の記録のため不採用", Followup::Record));
    }
    if o.string("revision").map_err(broken)? != ctx.revision {
        return Err(reject(Reason::WrongRevision, "別の版の一覧で採取した記録のため不採用", Followup::Record));
    }

    let actor = Actor::parse(o.string("actor").map_err(broken)?)
        .ok_or_else(|| invalid("記録の形式が不正（actor は ai・ci・human のいずれか）".into()))?;
    let tool = o.string("tool").map_err(broken)?;
    check_text(tool, 200).map_err(|_| invalid("記録の形式が不正（tool）".into()))?;
    let exit_code = match source.kind {
        SourceType::Rubicon { .. } => Some(o.int("exit_code").map_err(broken)?),
        SourceType::Ci => match o.get("exit_code") {
            None => None,
            Some(v) => Some(v.as_i64().ok_or_else(|| invalid("記録の形式が不正（exit_code）".into()))?),
        },
    };
    let payload = o.req("payload").map_err(broken)?;
    if !payload.is_object() {
        return Err(invalid("記録の形式が不正（payload がオブジェクトでない）".into()));
    }
    if o.deny_unknown().is_err() {
        return Err(invalid("記録の形式が不正（未知のキー）".into()));
    }
    if matches!(source.kind, SourceType::Rubicon { .. }) && tool != RUBICON_TOOL {
        return Err(reject(Reason::Unsupported, "未対応の rubicon の版（0.2.0 のみ対応）", Followup::Record));
    }
    Ok(Record { actor, tool: tool.to_string(), exit_code, payload: payload.clone() })
}

fn missing() -> Rejection {
    reject(Reason::MissingSource, "結果未着", Followup::Record)
}

fn invalid(summary: String) -> Rejection {
    Verdict::unverified(Reason::Invalid, summary, Followup::Record)
}

fn reject(reason: Reason, summary: &str, followup: Followup) -> Rejection {
    Verdict::unverified(reason, summary.to_string(), followup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Check;
    use serde_json::json;

    fn source() -> Source {
        Source {
            id: "tests".into(),
            kind: SourceType::Ci,
            rerun: "r".into(),
            checks: vec![Check {
                id: "t".into(),
                requirement: "R".into(),
                kind: "unit".into(),
                required: true,
                owner: "o".into(),
            }],
        }
    }

    fn ctx() -> Context {
        Context {
            repository: "a/b".into(),
            pr: Some(1),
            sha: "0".repeat(40),
            run: "1".into(),
            revision: "v1".into(),
            ai_claims: Default::default(),
        }
    }

    fn record() -> Value {
        json!({"schema": 1, "source": "tests", "sha": "0".repeat(40), "run": "1", "revision": "v1",
               "actor": "ci", "tool": "t@1", "payload": {"checks": []}})
    }

    fn reason(v: Value) -> Reason {
        adopt(&v, &source(), &ctx()).unwrap_err().reason.unwrap()
    }

    #[test]
    fn adopts_a_matching_record() {
        let r = adopt(&record(), &source(), &ctx()).unwrap();
        assert_eq!(r.actor, Actor::Ci);
        assert_eq!(r.exit_code, None);
    }

    #[test]
    fn identity_is_checked_in_contract_order() {
        let mut v = record();
        v["sha"] = json!("1".repeat(40));
        v["run"] = json!("2");
        assert_eq!(reason(v.clone()), Reason::WrongSha);
        v["source"] = json!("gate");
        assert_eq!(reason(v), Reason::WrongSource);

        let mut v = record();
        v["revision"] = json!("v0");
        assert_eq!(reason(v), Reason::WrongRevision);
        let mut v = record();
        v["run"] = json!("1-2");
        assert_eq!(reason(v), Reason::WrongRun);
    }

    #[test]
    fn rejects_unsupported_and_malformed_records() {
        let mut v = record();
        v["schema"] = json!(2);
        assert_eq!(reason(v), Reason::Unsupported);
        let mut v = record();
        v["actor"] = json!("bot");
        assert_eq!(reason(v), Reason::Invalid);
        let mut v = record();
        v["log"] = json!("SECRET");
        let r = adopt(&v, &source(), &ctx()).unwrap_err();
        assert_eq!(r.reason, Some(Reason::Invalid));
        assert!(!r.summary.contains("SECRET") && !r.summary.contains("log"));
    }

    #[test]
    fn missing_directory_means_missing_source() {
        let r = load(None, &source(), &ctx()).unwrap_err();
        assert_eq!(r.reason, Some(Reason::MissingSource));
        assert_eq!(r.summary, "結果未着");
    }
}
