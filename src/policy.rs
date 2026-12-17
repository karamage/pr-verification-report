//! The approved check list (docs/contract.md, "policy.json"). Any defect is a configuration error.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::fields::{check_text, err, index, is_id, FieldError, Obj};

/// Upper bound on checks in one list.
pub const MAX_CHECKS: usize = 500;

/// Check kinds the rubicon 0.2.0 adapter understands.
pub const RUBICON_KINDS: [&str; 4] = ["formal_proof", "decision_conform", "ruler_diff", "ruler_lock"];

#[derive(Debug, Clone)]
pub struct Policy {
    pub revision: String,
    pub out_of_scope: Vec<String>,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceType {
    Rubicon { gate: String },
    Ci,
}

#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub kind: SourceType,
    pub rerun: String,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone)]
pub struct Check {
    pub id: String,
    pub requirement: String,
    pub kind: String,
    pub required: bool,
    pub owner: String,
}

impl Policy {
    pub fn checks(&self) -> impl Iterator<Item = (&Source, &Check)> {
        self.sources.iter().flat_map(|s| s.checks.iter().map(move |c| (s, c)))
    }

    pub fn from_value(v: &Value) -> Result<Policy, FieldError> {
        let mut o = Obj::new(v, "")?;
        o.schema_v1()?;
        o.get("$schema"); // an editor hint, ignored
        let revision = o.text("revision", 200)?.to_string();

        let mut out_of_scope = Vec::new();
        for (i, item) in o.array("out_of_scope")?.iter().enumerate() {
            let at = index("out_of_scope", i);
            let s = item.as_str().ok_or_else(|| err(at.clone(), "文字列ではありません"))?;
            check_text(s, 500).map_err(|p| err(at, p))?;
            out_of_scope.push(s.to_string());
        }

        let raw_sources = o.array("sources")?;
        if raw_sources.is_empty() {
            return Err(err("sources", "入手先が1件もありません"));
        }
        let mut sources = Vec::new();
        let mut source_ids = HashSet::new();
        let mut check_ids = HashSet::new();
        let mut total = 0usize;
        for (i, raw) in raw_sources.iter().enumerate() {
            let source = parse_source(raw, &index("sources", i))?;
            if !source_ids.insert(source.id.clone()) {
                return Err(err(index("sources", i) + ".id", "入手先IDが重複しています"));
            }
            let mut pairs = HashSet::new();
            for (j, c) in source.checks.iter().enumerate() {
                let at = format!("sources[{i}].checks[{j}]");
                if !check_ids.insert(c.id.clone()) {
                    return Err(err(at + ".id", "検査IDが一覧内で重複しています"));
                }
                if !pairs.insert((c.requirement.clone(), c.kind.clone())) {
                    return Err(err(at, "同じ入手先で requirement と kind の組が重複しています"));
                }
            }
            total += source.checks.len();
            if total > MAX_CHECKS {
                return Err(err("sources", "検査が上限の500件を超えています"));
            }
            sources.push(source);
        }
        o.deny_unknown()?;

        let policy = Policy { revision, out_of_scope, sources };
        if !policy.checks().any(|(_, c)| c.required) {
            return Err(err("sources", "必須の検査が1件もありません"));
        }
        Ok(policy)
    }

    /// Check id → (source, check), for claims and warnings.
    pub fn index(&self) -> HashMap<&str, (&Source, &Check)> {
        self.checks().map(|(s, c)| (c.id.as_str(), (s, c))).collect()
    }
}

fn parse_source(v: &Value, at: &str) -> Result<Source, FieldError> {
    let mut o = Obj::new(v, at)?;
    let id = o.string("id")?;
    if !is_id(id) {
        return Err(err(o.at("id"), "[a-z][a-z0-9_-]{0,63} の形式ではありません"));
    }
    let kind = match o.string("type")? {
        "rubicon" => SourceType::Rubicon { gate: o.text("gate", 200)?.to_string() },
        "ci" => {
            if o.has("gate") {
                return Err(err(o.at("gate"), "gate は rubicon の入手先にだけ指定できます"));
            }
            SourceType::Ci
        }
        _ => return Err(err(o.at("type"), "未対応の型です（rubicon か ci）")),
    };
    let rerun = o.text("rerun", 500)?.to_string();
    let raw_checks = o.array("checks")?;
    if raw_checks.is_empty() {
        return Err(err(o.at("checks"), "検査が1件もありません"));
    }
    let mut checks = Vec::new();
    for (j, raw) in raw_checks.iter().enumerate() {
        checks.push(parse_check(raw, &index(&o.at("checks"), j), &kind)?);
    }
    o.deny_unknown()?;
    Ok(Source { id: id.to_string(), kind, rerun, checks })
}

fn parse_check(v: &Value, at: &str, source: &SourceType) -> Result<Check, FieldError> {
    let mut o = Obj::new(v, at)?;
    let id = o.string("id")?;
    if !is_id(id) {
        return Err(err(o.at("id"), "[a-z][a-z0-9_-]{0,63} の形式ではありません"));
    }
    let requirement = o.text("requirement", 100)?.to_string();
    let kind = o.text("kind", 64)?.to_string();
    if matches!(source, SourceType::Rubicon { .. }) && !RUBICON_KINDS.contains(&kind.as_str()) {
        return Err(err(o.at("kind"), "rubicon 0.2.0 で未対応の検査種別です"));
    }
    let required = o.boolean("required")?;
    let owner = o.text("owner", 100)?.to_string();
    o.deny_unknown()?;
    Ok(Check { id: id.to_string(), requirement, kind, required, owner })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({
            "schema": 1, "revision": "v1", "out_of_scope": [],
            "sources": [{"id": "gate", "type": "rubicon", "gate": "g", "rerun": "r",
                "checks": [{"id": "a", "requirement": "R", "kind": "ruler_diff", "required": true, "owner": "o"}]}]
        })
    }

    fn problem(v: Value) -> String {
        Policy::from_value(&v).unwrap_err().to_string()
    }

    #[test]
    fn accepts_a_minimal_list() {
        let p = Policy::from_value(&base()).unwrap();
        assert_eq!(p.sources[0].kind, SourceType::Rubicon { gate: "g".into() });
    }

    #[test]
    fn tolerates_an_editor_schema_hint_only() {
        let mut v = base();
        v["$schema"] = json!("../schemas/policy.schema.json");
        assert!(Policy::from_value(&v).is_ok());
        v["$comment"] = json!("x");
        assert!(problem(v).contains("未知のキー"));
    }

    #[test]
    fn rejects_list_without_required_checks() {
        let mut v = base();
        v["sources"][0]["checks"][0]["required"] = json!(false);
        assert!(problem(v).contains("必須の検査が1件もありません"));
    }

    #[test]
    fn required_flag_cannot_be_omitted() {
        let mut v = base();
        v["sources"][0]["checks"][0].as_object_mut().unwrap().remove("required");
        assert_eq!(problem(v), "sources[0].checks[0].required: 必須の値がありません");
    }

    #[test]
    fn rejects_duplicates_and_unsupported_kinds() {
        let mut v = base();
        let c = v["sources"][0]["checks"][0].clone();
        v["sources"][0]["checks"].as_array_mut().unwrap().push(c);
        assert!(problem(v).contains("検査IDが一覧内で重複"));

        let mut v = base();
        let mut c = v["sources"][0]["checks"][0].clone();
        c["id"] = json!("b");
        v["sources"][0]["checks"].as_array_mut().unwrap().push(c);
        assert!(problem(v).contains("requirement と kind の組が重複"));

        let mut v = base();
        v["sources"][0]["checks"][0]["kind"] = json!("unit");
        assert!(problem(v).contains("未対応の検査種別"));

        let mut v = base();
        v["sources"][0]["type"] = json!("junit");
        assert!(problem(v).contains("未対応の型"));
    }

    #[test]
    fn gate_belongs_to_rubicon_only() {
        let mut v = base();
        v["sources"][0]["type"] = json!("ci");
        assert!(problem(v).contains("gate は rubicon"));
    }

    #[test]
    fn enforces_the_check_limit() {
        let mut v = base();
        let checks: Vec<Value> = (0..=MAX_CHECKS)
            .map(|i| json!({"id": format!("c{i}"), "requirement": format!("R{i}"), "kind": "unit", "required": true, "owner": "o"}))
            .collect();
        v["sources"] = json!([{"id": "t", "type": "ci", "rerun": "r", "checks": checks}]);
        assert!(problem(v).contains("上限"));
    }
}
