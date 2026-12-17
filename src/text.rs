//! Text handling: cleaning values that came from outside, Markdown escaping,
//! and matching the fixed message formats of rubicon.

/// Longest value shown for an input, expected value, actual value or tool.
pub const MAX_VALUE_CHARS: usize = 200;

/// Remove line breaks, control characters and invisible formatting characters
/// (bidirectional overrides, zero-width characters), collapse whitespace and
/// trim both ends.
pub fn clean(s: &str) -> String {
    normalize(s).trim().to_string()
}

/// Like [`clean`], but keeps one space at either end, for joining pieces.
fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        if c.is_whitespace() || matches!(c, '\u{2028}' | '\u{2029}') {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
            continue;
        }
        if c.is_control() || is_invisible(c) {
            continue;
        }
        out.push(c);
        last_space = false;
    }
    out
}

/// Escape for HTML text, such as the `<summary>` of a folded section, where
/// Markdown escapes would show literally.
pub fn html(s: &str) -> String {
    let mut out = String::new();
    for c in clean(s).chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '@' => out.push('＠'),
            _ => out.push(c),
        }
    }
    out
}

fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' |
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' |
        '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}' |
        '\u{FFF9}'..='\u{FFFB}')
}

/// A cleaned value, or `None` when nothing displayable is left or it is too long.
pub fn value(s: &str) -> Option<String> {
    let c = clean(s);
    (!c.is_empty() && c.chars().count() <= MAX_VALUE_CHARS).then_some(c)
}

/// Escape cleaned text for Markdown: inline syntax, tables, HTML, entities and
/// mentions lose their meaning. An `@` that could start a mention becomes a
/// full-width `＠`, so no account or team is notified; one that follows a
/// letter or digit, as in `tool@1` or an e-mail address, cannot and stays.
pub fn md(s: &str) -> String {
    let s = normalize(s);
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '\\' | '`' | '*' | '[' | ']' | '<' | '>' | '|' | '~' | '&' => {
                out.push('\\');
                out.push(c);
            }
            '_' => {
                let prev = i.checked_sub(1).map(|j| chars[j]);
                let next = chars.get(i + 1).copied();
                let inner = prev.is_some_and(|p| p.is_alphanumeric()) && next.is_some_and(|n| n.is_alphanumeric());
                if !inner {
                    out.push('\\');
                }
                out.push('_');
            }
            '@' if !i.checked_sub(1).is_some_and(|j| chars[j].is_ascii_alphanumeric()) => out.push('＠'),
            _ => out.push(c),
        }
    }
    out
}

/// A Markdown code span holding cleaned text. Inside a table a `|` must be
/// written `\|` even in code, which GitHub renders as `|`.
pub fn code(s: &str, in_table: bool) -> String {
    let mut body = clean(s);
    if in_table {
        body = body.replace('|', "\\|");
    }
    if body.is_empty() {
        return md("(空)");
    }
    let longest_run = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest_run + 1);
    let pad = if body.starts_with('`') || body.ends_with('`') { " " } else { "" };
    format!("{fence}{pad}{body}{pad}{fence}")
}

/// Match `s` against a pattern whose `{}` holes capture text. A hole extends
/// to the first occurrence of the literal after it, or to the end of `s` when
/// the pattern ends with that literal. Returns the captures in order.
pub fn scan<'a>(s: &'a str, pattern: &str) -> Option<Vec<&'a str>> {
    let literals: Vec<&str> = pattern.split("{}").collect();
    let mut rest = s.strip_prefix(literals[0])?;
    let mut caps = Vec::new();
    for (i, lit) in literals.iter().enumerate().skip(1) {
        let last = i == literals.len() - 1;
        if last {
            let cap = rest.strip_suffix(lit)?;
            caps.push(cap);
            rest = "";
        } else {
            if lit.is_empty() {
                return None;
            }
            let at = rest.find(lit)?;
            caps.push(&rest[..at]);
            rest = &rest[at + lit.len()..];
        }
    }
    rest.is_empty().then_some(caps)
}

/// An identifier of a meta-lang table, argument or variant: letters, digits
/// and `_`, not starting with a digit.
pub fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// A decimal integer, optionally negative, as printed by meta-lang.
pub fn parse_int(s: &str) -> Option<i64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || (digits.len() > 1 && digits.starts_with('0'))
    {
        return None;
    }
    s.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_strips_controls_and_invisibles() {
        assert_eq!(clean(" a\r\nb\tc\u{1b}[31m "), "a b c[31m");
        assert_eq!(clean("x\u{202E}y\u{200B}z"), "xyz");
        assert_eq!(clean("a\u{2028}b"), "a b");
        assert_eq!(md(" で "), " で ");
        assert_eq!(html("<b>&@x"), "&lt;b&gt;&amp;＠x");
    }

    #[test]
    fn md_neutralises_markup() {
        assert_eq!(md("a|b"), "a\\|b");
        assert_eq!(md("<img src=x onerror=alert(1)>"), "\\<img src=x onerror=alert(1)\\>");
        assert_eq!(md("ping @octocat"), "ping ＠octocat");
        assert_eq!(md("@org/team"), "＠org/team");
        assert_eq!(md("(@x)"), "(＠x)");
        assert_eq!(md("csv-regression@1"), "csv-regression@1");
        assert_eq!(md("`x`"), "\\`x\\`");
        assert_eq!(md("&#64;team"), "\\&#64;team");
        assert_eq!(md("ruler_diff"), "ruler_diff");
        assert_eq!(md("_em_"), "\\_em\\_");
        assert_eq!(md("[a](javascript:x)"), "\\[a\\](javascript:x)");
    }

    #[test]
    fn code_spans_survive_backticks_and_pipes() {
        assert_eq!(code("rows=1000", true), "`rows=1000`");
        assert_eq!(code("a`b", false), "``a`b``");
        assert_eq!(code("`a", false), "`` `a ``");
        assert_eq!(code("a|b", true), "`a\\|b`");
        assert_eq!(code("a|b", false), "`a|b`");
    }

    #[test]
    fn scan_matches_rubicon_messages() {
        let m = "`mode` row 2: (rows: 1000) expected `sync`, got `queue`";
        assert_eq!(
            scan(m, "`{}` row {}: ({}) expected `{}`, got `{}`").unwrap(),
            vec!["mode", "2", "rows: 1000", "sync", "queue"]
        );
        let f = "(rows: 1): implementation failed (exit code 127)";
        assert_eq!(scan(f, "({}): implementation failed ({})").unwrap(), vec!["rows: 1", "exit code 127"]);
        assert!(scan(m, "({}): implementation failed ({})").is_none());
        assert_eq!(
            scan("all 10 synthesized vectors matched `mode`", "all {} synthesized vectors matched `{}`").unwrap(),
            vec!["10", "mode"]
        );
    }

    #[test]
    fn values_are_bounded() {
        assert_eq!(value("  sync "), Some("sync".into()));
        assert_eq!(value("\n"), None);
        assert_eq!(value(&"x".repeat(MAX_VALUE_CHARS + 1)), None);
    }

    #[test]
    fn integers_are_canonical() {
        assert_eq!(parse_int("1000"), Some(1000));
        assert_eq!(parse_int("-3"), Some(-3));
        assert_eq!(parse_int("007"), None);
        assert_eq!(parse_int("1e3"), None);
        assert!(is_ident("mode") && is_ident("件数") && !is_ident("1x") && !is_ident("a-b"));
    }
}
