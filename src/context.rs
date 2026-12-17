//! What this run is compared against (docs/contract.md, "context.json").

use std::collections::BTreeMap;

use serde_json::Value;

use crate::fields::{err, FieldError, Obj};
use crate::model::Claim;

#[derive(Debug, Clone)]
pub struct Context {
    pub repository: String,
    pub pr: Option<u64>,
    pub sha: String,
    pub run: String,
    pub revision: String,
    /// Raw claims by check id; validated against the policy later, because
    /// an unknown id or value is only a warning.
    pub ai_claims: BTreeMap<String, ClaimValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimValue {
    Valid(Claim),
    Invalid,
}

impl Context {
    pub fn from_value(v: &Value) -> Result<Context, FieldError> {
        let mut o = Obj::new(v, "")?;
        o.schema_v1()?;
        o.get("$schema"); // an editor hint, ignored

        let repository = o.string("repository")?;
        if !is_repository(repository) {
            return Err(err("repository", "owner/repo の形式ではありません"));
        }

        if !o.has("pr") {
            return Err(err("pr", "必須の値がありません（ローカル再現なら null）"));
        }
        let pr = match o.get("pr") {
            None => None,
            Some(v) => match v.as_u64() {
                Some(n) if n > 0 => Some(n),
                _ => return Err(err("pr", "正の整数でも null でもありません")),
            },
        };

        let sha = o.string("sha")?;
        if !is_full_sha(sha) {
            return Err(err("sha", "小文字16進40桁または64桁の完全なSHAではありません"));
        }

        let run = o.string("run")?;
        if !is_run_id(run) {
            return Err(err("run", "英数字と . _ : / + - からなる128文字以内の識別子ではありません"));
        }

        let revision = o.text("revision", 200)?.to_string();

        let mut ai_claims = BTreeMap::new();
        if let Some(claims) = o.get("ai_claims") {
            let map = claims.as_object().ok_or_else(|| err("ai_claims", "オブジェクトではありません"))?;
            for (id, value) in map {
                let claim = match value.as_str() {
                    Some("ran") => ClaimValue::Valid(Claim::Ran),
                    Some("not_run") => ClaimValue::Valid(Claim::NotRun),
                    _ => ClaimValue::Invalid,
                };
                ai_claims.insert(id.clone(), claim);
            }
        }
        o.deny_unknown()?;

        Ok(Context {
            repository: repository.to_string(),
            pr,
            sha: sha.to_string(),
            run: run.to_string(),
            revision,
            ai_claims,
        })
    }
}

pub fn is_full_sha(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_repository(s: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.len() <= 100
            && p != "."
            && p != ".."
            && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    matches!(s.split_once('/'), Some((owner, repo)) if part(owner) && part(repo))
}

fn is_run_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:/+-".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({"schema": 1, "repository": "example/saas", "pr": 42,
               "sha": "0123456789abcdef0123456789abcdef01234567", "run": "42-7-1", "revision": "csv-v1"})
    }

    #[test]
    fn accepts_the_contract_example() {
        let mut v = base();
        v["ai_claims"] = json!({"mode": "ran", "regression": "not_run", "x": "maybe"});
        let c = Context::from_value(&v).unwrap();
        assert_eq!(c.pr, Some(42));
        assert_eq!(c.ai_claims["mode"], ClaimValue::Valid(Claim::Ran));
        assert_eq!(c.ai_claims["x"], ClaimValue::Invalid);
    }

    #[test]
    fn sha_must_be_full_and_lowercase() {
        assert!(is_full_sha("0123456789abcdef0123456789abcdef01234567"));
        assert!(is_full_sha(&"a".repeat(64)));
        assert!(!is_full_sha("0123456"));
        assert!(!is_full_sha("0123456789ABCDEF0123456789abcdef01234567"));
        let mut v = base();
        v["sha"] = json!("0123456");
        assert!(Context::from_value(&v).unwrap_err().to_string().starts_with("sha:"));
    }

    #[test]
    fn pr_is_positive_or_explicit_null() {
        let mut v = base();
        v["pr"] = json!(null);
        assert_eq!(Context::from_value(&v).unwrap().pr, None);
        v["pr"] = json!(0);
        assert!(Context::from_value(&v).is_err());
        v.as_object_mut().unwrap().remove("pr");
        assert!(Context::from_value(&v).is_err());
    }

    #[test]
    fn repository_is_owner_slash_repo() {
        for bad in ["saas", "a/b/c", "a/", "../x", "a b/c"] {
            assert!(!is_repository(bad), "{bad}");
        }
        assert!(is_repository("example/saas.web"));
    }
}
