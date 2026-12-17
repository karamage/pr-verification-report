//! Command-line contract of §4: required inputs, help, version, exit 2.

mod common;

use common::*;
use serde_json::json;

#[test]
fn help_and_version_need_no_inputs() {
    let help = run(&["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.stdout.contains("--policy") && help.stdout.contains("終了コード"));
    let version = run(&["--version"]);
    assert_eq!(version.code, 0);
    assert_eq!(version.stdout, format!("pr-verification-report {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn missing_arguments_exit_2_with_a_short_reason() {
    for args in [&[][..], &["--policy", "p.json"][..], &["--format", "yaml"][..], &["extra"][..]] {
        let out = run(args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stdout.is_empty());
        assert!(out.stderr.starts_with("pr-verification-report: "), "{}", out.stderr);
    }
}

#[test]
fn unreadable_inputs_exit_2() {
    let s = Scenario::new("cli-inputs");
    let policy = s.dir.join("policy.json");
    let context_path = s.dir.join("context.json");
    let ok = |results: &str| {
        run(&["--policy", policy.to_str().unwrap(), "--context", context_path.to_str().unwrap(), "--results", results])
    };

    // Results given as a file instead of a directory.
    let out = ok(policy.to_str().unwrap());
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--results: ディレクトリではありません"));

    // Policy and context must describe the same list.
    let mut ctx = context();
    ctx["revision"] = json!("csv-v9");
    s.context(&ctx);
    let out = ok(s.results_dir().to_str().unwrap());
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("revision"));

    // Missing policy file, and an oversized one.
    let out = run(&["--policy", "/nonexistent/p.json", "--context", context_path.to_str().unwrap(), "--results", "r"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--policy: ファイルがありません"));
    std::fs::write(&policy, vec![b' '; 1024 * 1024 + 1]).unwrap();
    let out = ok(s.results_dir().to_str().unwrap());
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("1 MiB"));
}

#[test]
fn local_reproduction_without_a_pr_number() {
    let s = Scenario::new("cli-local");
    let mut ctx = context();
    ctx["pr"] = json!(null);
    s.context(&ctx).result("gate", &gate("after-fix", 0));
    let (code, r, md) = s.report();
    assert_eq!(code, 3);
    assert_eq!(r["pr"], serde_json::Value::Null);
    assert!(md.contains("example/saas（ローカル再現）"));
}

#[test]
fn equals_form_and_default_format() {
    let s = Scenario::new("cli-equals");
    s.result("gate", &gate("after-fix", 0));
    let p = format!("--policy={}", s.dir.join("policy.json").display());
    let c = format!("--context={}", s.dir.join("context.json").display());
    let r = format!("--results={}", s.results_dir().display());
    let out = run(&[&p, &c, &r]);
    assert_eq!(out.code, 3);
    assert!(out.stdout.starts_with("**保留"));
}
