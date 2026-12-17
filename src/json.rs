//! Strict JSON reading.
//!
//! `serde_json::Value` silently keeps the last of two duplicate keys, and the
//! messages of `serde_json::Error` quote the offending input. Both are wrong for
//! this tool: a duplicate key is a malformed record, and no error or warning
//! may repeat input text (docs/contract.md, "読み込みの規則"). This module parses with a visitor that
//! rejects duplicate keys and reports failures as a line and column only.

use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// Why a document could not be parsed. Never contains input text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Not valid UTF-8.
    Encoding,
    /// Syntax error, duplicate key, or nesting too deep, at a 1-based position.
    Syntax { line: usize, column: usize, duplicate_key: bool },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Encoding => f.write_str("UTF-8として読めません"),
            ParseError::Syntax { line, column, duplicate_key: true } => {
                write!(f, "重複したキーがあります（{line}行{column}列付近）")
            }
            ParseError::Syntax { line, column, .. } => {
                write!(f, "JSONとして読めません（{line}行{column}列付近）")
            }
        }
    }
}

const DUPLICATE_MARKER: &str = "\u{0}duplicate-key";

/// Parse one UTF-8 JSON document, rejecting duplicate object keys.
pub fn parse(bytes: &[u8]) -> Result<Value, ParseError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ParseError::Encoding)?;
    let mut de = serde_json::Deserializer::from_str(text);
    let value = StrictSeed.deserialize(&mut de).map_err(syntax)?;
    de.end().map_err(syntax)?;
    Ok(value)
}

fn syntax(e: serde_json::Error) -> ParseError {
    ParseError::Syntax {
        line: e.line(),
        column: e.column(),
        duplicate_key: e.to_string().starts_with(DUPLICATE_MARKER),
    }
}

struct StrictSeed;

impl<'de> DeserializeSeed<'de> for StrictSeed {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(Number::from_f64(v).map_or(Value::Null, Value::Number))
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }
    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(v) = seq.next_element_seed(StrictSeed)? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if out.contains_key(&key) {
                return Err(de::Error::custom(DUPLICATE_MARKER));
            }
            let v = map.next_value_seed(StrictSeed)?;
            out.insert(key, v);
        }
        Ok(Value::Object(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_documents() {
        let v = parse(br#"{"a":[1,{"b":null}],"c":"x"}"#).unwrap();
        assert_eq!(v["a"][0], 1);
    }

    #[test]
    fn rejects_duplicate_keys_at_any_depth() {
        let e = parse(b"{\"a\":{\"b\":1,\n\"b\":2}}").unwrap_err();
        assert!(matches!(e, ParseError::Syntax { line: 2, duplicate_key: true, .. }));
        assert!(e.to_string().contains("重複"));
    }

    #[test]
    fn error_never_quotes_input() {
        let e = parse(br#"{"secret": SECRET_TOKEN_123}"#).unwrap_err();
        assert!(!e.to_string().contains("SECRET"));
    }

    #[test]
    fn rejects_trailing_data_and_bad_utf8() {
        assert!(parse(b"{} {}").is_err());
        assert_eq!(parse(&[0x7b, 0xff, 0x7d]).unwrap_err(), ParseError::Encoding);
    }
}
