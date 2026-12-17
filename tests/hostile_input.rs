//! Acceptance test M (docs/acceptance.md) and docs/ci.md: secrets, table separators, HTML and
//! mentions in records never leak or break the report.

mod common;

use common::*;
use serde_json::{json, Value};

const SECRET: &str = "AKIAZZDUMMYSECRET0123";

fn hostile_gate() -> Value {
    let mut g = gate("before-fix", 1);
    let p = &mut g["payload"];
    for req in p["requirements"].as_array_mut().unwrap() {
        req["title"] = json!(format!("{SECRET} <script>alert(1)</script>"));
        for c in req["checks"].as_array_mut().unwrap() {
            c["hint"] = json!(format!("token={SECRET}"));
            c["label"] = json!(format!("| x | {SECRET} |"));
            if c["kind"] == "ruler_diff" {
                c["summary"] = json!(format!("skipped: {SECRET}\n| forged | row |"));
            }
            if c["kind"] == "decision_conform" {
                c["findings"].as_array_mut().unwrap().push(json!({
                    "file": "spec.meta",
                    "message": format!("`mode` row 2: (rows: 1000) expected `sync`, got `{SECRET}` @octocat <img src=x onerror=alert(1)>")
                }));
                c["output"]["stderr"] = json!(format!("Authorization: Bearer {SECRET}"));
                c["output"]["stdout"] = json!(format!("{SECRET}\n|a|b|"));
            }
        }
    }
    p["proof"]["decisions"][0]["doc"] = json!(SECRET);
    g
}

fn hostile_tests() -> Value {
    let mut t = tests(json!([
        {
            "id": "regression", "status": "fail", "executed": 12, "failed": 2, "skipped": 0,
            "cases": [
                {"input": "rows=1|0 <b>bold</b> @octocat `tick`", "expected": "sync\n| injected | row |", "actual": "@channel <img src=x>"},
                {"input": "&#64;team [x](javascript:alert(1))", "expected": "\u{202E}cnys", "actual": null}
            ]
        },
        {"id": "unlisted", "status": "pass", "executed": 1, "failed": 0, "skipped": 0, "note": SECRET}
    ]));
    t["tool"] = json!("csv-regression@1 <b>x</b> @here");
    t
}

/// Text outside code spans.
fn prose(md: &str) -> String {
    let mut out = String::new();
    for line in md.lines() {
        let mut in_code = false;
        let mut fence = 0;
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '`' && (i == 0 || chars[i - 1] != '\\') {
                let mut n = 0;
                while i + n < chars.len() && chars[i + n] == '`' {
                    n += 1;
                }
                if !in_code {
                    in_code = true;
                    fence = n;
                } else if n == fence {
                    in_code = false;
                }
                i += n;
                continue;
            }
            if !in_code {
                out.push(chars[i]);
            }
            i += 1;
        }
        out.push('\n');
    }
    out
}

fn assert_safe_markdown(md: &str) {
    for line in md.lines() {
        if line.starts_with('<') {
            assert!(
                matches!(line, "<details>" | "</details>")
                    || line.starts_with("<summary>")
                    || line.starts_with("<!-- pr-verification-report "),
                "raw HTML line: {line}"
            );
        }
    }
    let text = prose(md);
    for (i, _) in text.match_indices('@') {
        let prev = text[..i].chars().last();
        assert!(
            prev.is_some_and(|c| c.is_ascii_alphanumeric()),
            "a mention could fire near: {}",
            &text[i.saturating_sub(20)..(i + 20).min(text.len())]
        );
    }
    for tag in ["<b>", "<img", "<script", "</b>"] {
        assert!(!text.contains(tag), "unescaped HTML {tag}");
    }
    assert!(!md.contains('\u{202E}'), "bidi override must be removed");
}

#[test]
fn m_secrets_and_markup_in_records_do_not_leak_or_break_tables() {
    let s = Scenario::new("m");
    let mut p = policy5();
    p["sources"][0]["checks"][1]["owner"] = json!("実装担当 @impl-team");
    let mut ctx = context();
    ctx["ai_claims"] = json!({"mode": "ran", SECRET: "ran", "regression": SECRET});
    s.policy(&p).context(&ctx).result("gate", &hostile_gate()).result("tests", &hostile_tests());
    s.result_bytes(SECRET, b"{}");

    let (code, r, md) = s.report();
    let js = s.run("json").stdout;
    assert_eq!(code, 1);
    for (name, out) in [("markdown", &md), ("json", &js)] {
        assert!(!out.contains(SECRET), "{name} leaked the secret:\n{out}");
        assert!(!out.contains("Bearer"), "{name} copied raw output");
    }
    assert_safe_markdown(&md);

    // The real counterexample is still found; the forged one is not.
    let mode = row(&r, "mode");
    assert_eq!(mode["status"], "mismatch");
    assert_eq!(mode["cases"].as_array().unwrap().len(), 1);
    let w = r["warnings"].as_array().unwrap();
    assert!(w.iter().any(|w| w.as_str().unwrap().contains("反例と特定できない失敗が1件")));
    assert!(w.iter().any(|w| w.as_str().unwrap().contains("一覧にない検査IDへの1件")));
    assert!(w.iter().any(|w| w.as_str().unwrap().contains("ran・not_run 以外の値1件")));
    assert!(w.iter().any(|w| w.as_str().unwrap().contains("一覧にないJSONファイルが1件")));
    assert_eq!(row(&r, "diff")["summary"], "省略（理由の記録なし）");

    // Values cleared for display survive, minus line breaks and controls.
    let reg = row(&r, "regression");
    assert_eq!(reg["cases"][0]["expected"], "sync | injected | row |");
    assert_eq!(reg["cases"][1]["expected"], "cnys");
    assert!(md.contains("**実装担当 ＠impl-team**"), "the owner is named without a mention");
}

#[test]
fn m_unknown_keys_holding_secrets_spoil_the_row_silently() {
    let s = Scenario::new("m-keys");
    let mut t = regression_pass();
    t["payload"]["checks"][0][SECRET] = json!(1);
    s.policy(&policy5()).result("gate", &gate("all-pass", 0)).result("tests", &t);
    let (code, r, md) = s.report();
    assert_eq!(code, 3);
    assert_eq!(row(&r, "regression")["reason"], "invalid");
    assert!(!md.contains(SECRET));

    let mut g = gate("all-pass", 0);
    g[SECRET] = json!("x");
    s.result("gate", &g).result("tests", &regression_pass());
    let (_, r, md) = s.report();
    assert_eq!(row(&r, "mode")["reason"], "invalid");
    assert!(!md.contains(SECRET));
}

#[test]
fn m_errors_on_stderr_name_the_place_not_the_value() {
    let s = Scenario::new("m-stderr");
    let mut ctx = context();
    ctx["repository"] = json!(format!("{SECRET} x"));
    s.context(&ctx);
    let out = s.run("markdown");
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("repository"));
    assert!(!out.stderr.contains(SECRET));

    let mut p = policy4();
    p["out_of_scope"] = json!([format!("{SECRET}\nline")]);
    p[SECRET] = json!(true);
    s.policy(&p).context(&context());
    let out = s.run("json");
    assert_eq!(out.code, 2);
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.contains(SECRET), "{}", out.stderr);

    s.policy(&policy4());
    s.write("context.json", &json!(null));
    std::fs::write(s.dir.join("context.json"), format!("{{\"schema\": 1, \"sha\": {SECRET}}}")).unwrap();
    let out = s.run("json");
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("JSONとして読めません"));
    assert!(!out.stderr.contains(SECRET));
}

#[test]
fn rubicon_output_that_could_not_run_is_reported_as_such() {
    let s = Scenario::new("rubicon-exit-2");
    s.result("gate", &gate("exit-2-conflicting-table", 2));
    let (code, r, md) = s.report();
    assert_eq!(code, 3);
    for id in ["table", "mode", "diff", "lock"] {
        assert_eq!(row(&r, id)["reason"], "execution_error");
    }
    assert!(md.contains("rubicon が終了コード2で停止"));
    assert!(!md.contains("conflicting rows"));
}

#[test]
fn protected_file_changes_need_a_person() {
    let s = Scenario::new("ruler-fail");
    s.result("gate", &gate("protected-files-changed", 1));
    let (code, r, md) = s.report();
    assert_eq!(code, 3, "a ruler failure is not an implementation counterexample");
    assert_eq!(row(&r, "diff")["reason"], "needs_review");
    assert_eq!(row(&r, "diff")["summary"], "保護ファイル2件の変更を検出");
    assert_eq!(row(&r, "lock")["summary"], "meta.lock と異なるファイル2件を検出");
    assert_eq!(row(&r, "mode")["summary"], "保護検査の失敗により省略");
    assert_eq!(row(&r, "table")["status"], "verified");
    assert_eq!(r["next"]["owner"], "CI担当", "the cause comes before the skips it caused");
    assert!(md.contains("保護ファイルの変更が承認済みかと、`meta.lock` と検査環境を確認してください"), "{md}");
}

#[test]
fn exit_code_and_passed_must_agree() {
    let s = Scenario::new("exit-mismatch");
    s.result("gate", &gate("after-fix", 1));
    let (code, r, _) = s.report();
    assert_eq!(code, 3);
    assert_eq!(row(&r, "mode")["reason"], "invalid");
    assert_eq!(row(&r, "mode")["summary"], "終了コードと passed が矛盾");
}

#[test]
fn a_counterexample_that_does_not_match_the_table_is_not_trusted() {
    let s = Scenario::new("forged-cx");
    let mut g = gate("before-fix", 1);
    let conform = g["payload"]["requirements"][1]["checks"][1].as_object_mut().unwrap();
    assert_eq!(conform["kind"], "decision_conform");
    // Row 3 expects `queue` for rows=1001; claiming row 2 is a forgery.
    conform["findings"] =
        json!([{"file": "spec.meta", "message": "`mode` row 2: (rows: 1001) expected `sync`, got `queue`"}]);
    s.result("gate", &g);
    let (code, r, _) = s.report();
    assert_eq!(code, 3);
    assert_eq!(row(&r, "mode")["reason"], "needs_review");
}
