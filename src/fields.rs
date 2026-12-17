//! Typed access to JSON objects with a JSON path for error messages.
//!
//! Errors name *where* a value is wrong, never *what* it was: the path is built
//! from the contract's own key names and array indices. An unknown key is
//! named only when it looks like a plain identifier, so that a stray secret
//! used as a key cannot reach stderr.

use std::fmt;

use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub path: String,
    pub problem: &'static str,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(self.problem)
        } else {
            write!(f, "{}: {}", self.path, self.problem)
        }
    }
}

pub fn err(path: impl Into<String>, problem: &'static str) -> FieldError {
    FieldError { path: path.into(), problem }
}

pub fn join(base: &str, key: &str) -> String {
    if base.is_empty() {
        key.to_string()
    } else {
        format!("{base}.{key}")
    }
}

pub fn index(base: &str, i: usize) -> String {
    format!("{base}[{i}]")
}

/// A JSON object whose keys are consumed one by one.
pub struct Obj<'a> {
    map: &'a Map<String, Value>,
    path: String,
    used: Vec<&'static str>,
}

impl<'a> Obj<'a> {
    pub fn new(v: &'a Value, path: &str) -> Result<Self, FieldError> {
        match v {
            Value::Object(map) => Ok(Obj { map, path: path.to_string(), used: Vec::new() }),
            _ => Err(err(path, "オブジェクトではありません")),
        }
    }

    pub fn at(&self, key: &str) -> String {
        join(&self.path, key)
    }

    /// The value, if present and not `null`.
    pub fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.used.push(key);
        self.map.get(key).filter(|v| !v.is_null())
    }

    /// Whether the key is present at all, `null` included.
    pub fn has(&mut self, key: &'static str) -> bool {
        self.used.push(key);
        self.map.contains_key(key)
    }

    pub fn req(&mut self, key: &'static str) -> Result<&'a Value, FieldError> {
        self.get(key).ok_or_else(|| err(self.at(key), "必須の値がありません"))
    }

    pub fn string(&mut self, key: &'static str) -> Result<&'a str, FieldError> {
        let at = self.at(key);
        self.req(key)?.as_str().ok_or_else(|| err(at, "文字列ではありません"))
    }

    /// A non-empty string without control characters, at most `max` characters.
    pub fn text(&mut self, key: &'static str, max: usize) -> Result<&'a str, FieldError> {
        let at = self.at(key);
        let s = self.string(key)?;
        check_text(s, max).map_err(|p| err(at, p))?;
        Ok(s)
    }

    pub fn uint(&mut self, key: &'static str) -> Result<u64, FieldError> {
        let at = self.at(key);
        self.req(key)?.as_u64().ok_or_else(|| err(at, "0以上の整数ではありません"))
    }

    pub fn opt_uint(&mut self, key: &'static str) -> Result<Option<u64>, FieldError> {
        let at = self.at(key);
        match self.get(key) {
            None => Ok(None),
            Some(v) => v.as_u64().map(Some).ok_or_else(|| err(at, "0以上の整数ではありません")),
        }
    }

    pub fn int(&mut self, key: &'static str) -> Result<i64, FieldError> {
        let at = self.at(key);
        self.req(key)?.as_i64().ok_or_else(|| err(at, "整数ではありません"))
    }

    pub fn boolean(&mut self, key: &'static str) -> Result<bool, FieldError> {
        let at = self.at(key);
        self.req(key)?.as_bool().ok_or_else(|| err(at, "真偽値ではありません"))
    }

    pub fn array(&mut self, key: &'static str) -> Result<&'a Vec<Value>, FieldError> {
        let at = self.at(key);
        self.req(key)?.as_array().ok_or_else(|| err(at, "配列ではありません"))
    }

    /// `schema` must be the integer 1.
    pub fn schema_v1(&mut self) -> Result<(), FieldError> {
        let at = self.at("schema");
        match self.req("schema")?.as_u64() {
            Some(1) => Ok(()),
            _ => Err(err(at, "整数 1 ではありません")),
        }
    }

    /// Reject keys that were never asked for.
    pub fn deny_unknown(&self) -> Result<(), FieldError> {
        let mut unknown: Vec<&String> = self.map.keys().filter(|k| !self.used.contains(&k.as_str())).collect();
        unknown.sort();
        match unknown.first() {
            None => Ok(()),
            Some(k) if is_plain_key(k) => Err(err(self.at(k), "未知のキーです")),
            Some(_) => Err(err(self.path.clone(), "未知のキーがあります")),
        }
    }
}

fn is_plain_key(k: &str) -> bool {
    let mut chars = k.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && k.len() <= 32
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Shared rule for display strings in the policy and records.
pub fn check_text(s: &str, max: usize) -> Result<(), &'static str> {
    if s.trim().is_empty() {
        return Err("空の文字列です");
    }
    if s.chars().count() > max {
        return Err("長すぎます");
    }
    if s.chars().any(char::is_control) {
        return Err("改行や制御文字を含みます");
    }
    Ok(())
}

/// `[a-z][a-z0-9_-]{0,63}` (docs/contract.md, "policy.json").
pub fn is_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_lowercase()
        && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_follow_the_contract() {
        assert!(is_id("gate"));
        assert!(is_id("csv-regression_2"));
        assert!(!is_id("Gate"));
        assert!(!is_id("2gate"));
        assert!(!is_id(""));
        assert!(!is_id(&"a".repeat(65)));
        assert!(is_id(&"a".repeat(64)));
    }

    #[test]
    fn unknown_keys_are_named_only_when_plain() {
        let v = json!({"id": "x", "requried": true});
        let mut o = Obj::new(&v, "checks[0]").unwrap();
        o.string("id").unwrap();
        assert_eq!(o.deny_unknown().unwrap_err().path, "checks[0].requried");

        let v = json!({"id": "x", "ghp_SECRET value": true});
        let mut o = Obj::new(&v, "checks[0]").unwrap();
        o.string("id").unwrap();
        let e = o.deny_unknown().unwrap_err();
        assert_eq!(e.path, "checks[0]");
        assert!(!e.to_string().contains("SECRET"));
    }

    #[test]
    fn schema_must_be_integer_one() {
        for bad in [json!({"schema": 2}), json!({"schema": 1.0}), json!({"schema": "1"})] {
            assert!(Obj::new(&bad, "").unwrap().schema_v1().is_err());
        }
        assert!(Obj::new(&json!({"schema": 1}), "").unwrap().schema_v1().is_ok());
    }
}
