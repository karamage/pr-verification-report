//! Acceptance tests A–N of docs/acceptance.md, on recorded rubicon 0.2.0 output. rubicon is
//! not needed to run them.

mod common;

use std::fs;

use common::*;
use serde_json::{json, Value};

fn reason(report: &Value, id: &str) -> String {
    row(report, id)["reason"].as_str().unwrap_or("null").to_string()
}

#[test]
fn a_before_fix_is_sent_back_with_the_1000_row_counterexample() {
    let s = Scenario::new("a");
    s.result("gate", &gate("before-fix", 1));
    let (code, r, md) = s.report();

    assert_eq!(code, 1);
    assert_eq!(r["decision"], "changes_requested");
    assert_eq!(counts(&r, "required"), (1, 1, 2));
    let mode = row(&r, "mode");
    assert_eq!(mode["status"], "mismatch");
    assert_eq!(mode["reason"], "counterexample");
    assert_eq!(mode["cases"], json!([{"input": "rows=1000", "expected": "sync", "actual": "queue"}]));
    assert_eq!(r["next"]["owner"], "実装担当");

    assert!(md.starts_with("**差し戻し ｜ 必須4件中、確認済み1件・不一致1件・未確認2件**"), "{md}");
    assert!(md.contains("CSV-001 で `rows=1000` の期待値は `sync`、実測は `queue` です"));
    assert!(md.contains("必須の未確認も2件あります"));
    assert!(md.contains("入力 `rows=1000`、期待値 `sync`、実測 `queue`（判定表 `mode` の2行目）"));
}

#[test]
fn b_after_fix_is_held_and_tells_the_two_skips_apart() {
    let s = Scenario::new("b");
    s.result("gate", &gate("after-fix", 0));
    let (code, r, md) = s.report();

    assert_eq!(code, 3);
    assert_eq!(r["decision"], "hold");
    assert_eq!(counts(&r, "required"), (2, 0, 2));
    assert_eq!(row(&r, "diff")["summary"], "Git管理外のため差分検査を省略");
    assert_eq!(row(&r, "lock")["summary"], "meta.lock がないため照合を省略");
    assert_eq!(row(&r, "mode")["summary"], "10入力で一致。個別の実測値は記録なし");
    assert!(row(&r, "mode")["cases"].as_array().unwrap().iter().all(|c| c["actual"].is_null()));

    // The same header as the after-fix example in the README.
    assert!(md.starts_with("**保留 ｜ 必須4件中、確認済み2件・不一致0件・未確認2件**\n\n**CI担当**　Git管理下で保護ファイルの差分と、承認済みの `meta.lock` との一致を確認してください。出力方式の照合は10入力で一致しました。"), "{md}");
    assert!(md.contains("**照合例**　入力 `rows=1000`、期待値 `sync`。この入力を含む10件の一致を記録。個別の実測値は保存されていません。"));
    assert!(md.contains("**再実行**　検証用環境で rubicon gate spec.md --format json（rubicon 0.2.0）。記録は実行 `42-7-1` の `gate` を参照。"));
}

#[test]
fn c_optional_protection_checks_do_not_block_review_but_keep_their_reasons() {
    let s = Scenario::new("c");
    let mut p = policy4();
    p["revision"] = json!("csv-v2");
    for c in p["sources"][0]["checks"].as_array_mut().unwrap().iter_mut().skip(2) {
        c["required"] = json!(false);
    }
    let mut ctx = context();
    ctx["revision"] = json!("csv-v2");
    let mut g = gate("after-fix", 0);
    g["revision"] = json!("csv-v2");
    s.policy(&p).context(&ctx).result("gate", &g);
    let (code, r, md) = s.report();

    assert_eq!(code, 0);
    assert_eq!(r["decision"], "ready_for_review");
    assert_eq!(counts(&r, "required"), (2, 0, 0));
    assert_eq!(counts(&r, "optional"), (0, 0, 2));
    assert_eq!(reason(&r, "diff"), "skipped");
    assert_eq!(reason(&r, "lock"), "skipped");
    assert_eq!(r["next"]["owner"], "レビュアー");
    assert!(md.contains("任意2件中、確認済み0件・不一致0件・未確認2件"));
    assert!(md.contains("| 区分 |") && md.contains("| 任意 |"));
}

#[test]
fn c_the_old_record_is_refused_once_the_list_revision_changes() {
    let s = Scenario::new("c-stale");
    let mut p = policy4();
    p["revision"] = json!("csv-v2");
    let mut ctx = context();
    ctx["revision"] = json!("csv-v2");
    s.policy(&p).context(&ctx).result("gate", &gate("after-fix", 0));
    let (code, r, _) = s.report();
    assert_eq!(code, 3);
    assert_eq!(reason(&r, "mode"), "wrong_revision");
}

#[test]
fn d_a_missing_implementation_is_an_execution_failure_not_a_mismatch() {
    let s = Scenario::new("d");
    s.result("gate", &gate("missing-implementation", 1));
    let (code, r, md) = s.report();

    assert_eq!(code, 3);
    assert_eq!(r["decision"], "hold");
    assert_eq!(counts(&r, "required"), (1, 0, 3));
    let mode = row(&r, "mode");
    assert_eq!(mode["reason"], "execution_error");
    assert_eq!(mode["cases"], json!([]));
    assert_eq!(mode["summary"], "照合コマンドが10入力すべてで実行失敗（終了コード127）。業務上の不一致は未検出");
    assert_eq!(r["next"]["owner"], "実装担当");
    assert!(md.contains("照合コマンドと実装ファイルの配置を確認し、再実行してください"));
    assert!(!md.contains("実測 `"), "no actual value is invented for a run that failed to start");
    assert!(!md.contains("**反例**"));
}

#[test]
fn e_claims_and_ci_results_are_shown_side_by_side() {
    let s = Scenario::new("e");
    let mut ctx = context();
    ctx["ai_claims"] = json!({"mode": "ran", "regression": "not_run"});
    s.policy(&policy5()).context(&ctx).result("gate", &gate("all-pass", 0)).result("tests", &regression_pass());
    let (code, r, md) = s.report();

    assert_eq!(code, 0);
    assert_eq!(counts(&r, "required"), (5, 0, 0));
    let reg = row(&r, "regression");
    assert_eq!(reg["ai_claim"], "not_run");
    assert_eq!(reg["actor"], "ci");
    assert_eq!(reg["status"], "verified");
    assert!(md.contains("| CSV-001 / unit | 未実施 | CI · tests | 確認済み | 12件実行・すべて成功 |"));
}

#[test]
fn f_a_claim_never_stands_in_for_a_missing_record() {
    let s = Scenario::new("f");
    let mut ctx = context();
    ctx["ai_claims"] = json!({"mode": "ran", "table": "ran"});
    s.policy(&policy5()).context(&ctx).result("tests", &regression_pass());
    let (code, r, md) = s.report();

    assert_eq!(code, 3);
    assert_eq!(counts(&r, "required"), (1, 0, 4));
    let mode = row(&r, "mode");
    assert_eq!(mode["ai_claim"], "ran");
    assert_eq!(mode["actor"], Value::Null);
    assert_eq!(mode["reason"], "missing_source");
    assert!(md.contains("結果未着。AIの実施申告を裏付ける記録なし"));
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap().contains("AIが実施と申告した検査のうち2件")));
}

#[test]
fn json_report_when_only_the_test_record_arrived() {
    let s = Scenario::new("7-2");
    s.policy(&policy5()).result("tests", &regression_pass());
    let (code, r, _) = s.report();
    assert_eq!(code, 3);
    assert_eq!(r["next"], json!({"owner": "仕様担当", "action": "gate の記録を確認し、再実行してください"}));
    let md = s.run("markdown").stdout;
    assert!(
        md.contains("**仕様担当**　`gate` の記録を確認し、再実行してください。\n"),
        "one rerun settles all four gate rows, so nothing else is pending:\n{md}"
    );
    assert_eq!(r["counts"]["required"], json!({"verified": 1, "mismatch": 0, "unverified": 4}));
    let first = &r["checks"][0];
    assert_eq!(
        *first,
        json!({
            "id": "table", "requirement": "CSV-001", "kind": "formal_proof", "required": true,
            "source": "gate", "owner": "仕様担当", "ai_claim": null, "actor": null, "tool": null,
            "status": "unverified", "reason": "missing_source", "cases": [], "omitted": 0,
            "summary": "結果未着", "rerun": "検証用環境で rubicon gate spec.md --format json"
        })
    );
    assert_eq!(r["warnings"], json!([]));
}

#[test]
fn g_no_results_at_all_still_lists_every_check() {
    for (name, remove_dir) in [("g-missing", true), ("g-empty", false)] {
        let s = Scenario::new(name);
        s.policy(&policy5());
        if remove_dir {
            fs::remove_dir_all(s.results_dir()).unwrap();
        }
        let (code, r, _) = s.report();
        assert_eq!(code, 3, "{name}");
        assert_eq!(r["checks"].as_array().unwrap().len(), 5);
        assert!(r["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["reason"] == "missing_source" && c["summary"] == "結果未着"));
    }
}

#[test]
fn h_records_of_another_commit_run_revision_or_source_are_refused() {
    let cases: [(&str, &str, Value, &str); 4] = [
        ("h-sha", "sha", json!(OLD_SHA), "wrong_sha"),
        ("h-run", "run", json!("42-7-2"), "wrong_run"),
        ("h-revision", "revision", json!("csv-v0"), "wrong_revision"),
        ("h-source", "source", json!("tests"), "wrong_source"),
    ];
    for (name, key, value, expected) in cases {
        let s = Scenario::new(name);
        let mut g = gate("before-fix", 1); // carries a real counterexample
        g[key] = value;
        s.policy(&policy5()).result("gate", &g).result("tests", &regression_pass());
        let (code, r, md) = s.report();
        assert_eq!(code, 3, "{name}: an old counterexample must not send the PR back");
        assert_eq!(counts(&r, "required"), (1, 0, 4), "{name}");
        for id in ["table", "mode", "diff", "lock"] {
            assert_eq!(reason(&r, id), expected, "{name}/{id}");
            assert_eq!(row(&r, id)["actor"], Value::Null);
        }
        assert_eq!(row(&r, "regression")["status"], "verified");
        assert!(!md.contains("queue"), "{name}");
    }
}

#[test]
fn i_broken_records_spoil_only_what_they_touch() {
    let symlink_target = Scenario::new("i-link-target");
    symlink_target.result("gate", &gate("all-pass", 0));

    let mut schema2 = gate("all-pass", 0);
    schema2["schema"] = json!(2);
    let mut newer = gate("all-pass", 0);
    newer["tool"] = json!("rubicon 0.3.0");
    let mut big = gate("all-pass", 0);
    big["payload"]["padding"] = json!("x".repeat(10 * 1024 * 1024));

    let gate_cases: Vec<(&str, Option<Vec<u8>>, &str)> = vec![
        ("i-broken", Some(b"{\"schema\": 1, \"source\": \"gate\",".to_vec()), "invalid"),
        ("i-dupkey", Some(br#"{"schema":1,"source":"gate","source":"gate"}"#.to_vec()), "invalid"),
        ("i-schema", Some(serde_json::to_vec(&schema2).unwrap()), "unsupported"),
        ("i-version", Some(serde_json::to_vec(&newer).unwrap()), "unsupported"),
        ("i-limit", Some(serde_json::to_vec(&big).unwrap()), "invalid"),
        ("i-link", None, "invalid"),
    ];
    for (name, bytes, expected) in gate_cases {
        let s = Scenario::new(name);
        s.policy(&policy5()).result("tests", &regression_pass());
        match bytes {
            Some(b) => {
                s.result_bytes("gate", &b);
            }
            None => {
                #[cfg(unix)]
                std::os::unix::fs::symlink(
                    symlink_target.results_dir().join("gate.json"),
                    s.results_dir().join("gate.json"),
                )
                .unwrap();
            }
        }
        let (code, r, _) = s.report();
        assert_eq!(code, 3, "{name}");
        for id in ["table", "mode", "diff", "lock"] {
            assert_eq!(reason(&r, id), expected, "{name}/{id}");
        }
        assert_eq!(row(&r, "regression")["status"], "verified", "{name}: the valid source must survive");
    }

    // Duplicate and missing check entries spoil one row; the gate stays valid.
    let entry = json!({"id": "regression", "status": "pass", "executed": 12, "failed": 0, "skipped": 0});
    for (name, checks, expected) in
        [("i-duplicate", json!([entry, entry]), "duplicate"), ("i-missing-row", json!([]), "missing_check")]
    {
        let s = Scenario::new(name);
        s.policy(&policy5()).result("gate", &gate("all-pass", 0)).result("tests", &tests(checks));
        let (code, r, _) = s.report();
        assert_eq!(code, 3, "{name}");
        assert_eq!(counts(&r, "required"), (4, 0, 1), "{name}");
        assert_eq!(reason(&r, "regression"), expected, "{name}");
    }
}

#[test]
fn j_ci_success_without_full_execution_is_held_with_distinct_reasons() {
    let cases = [
        ("j-zero", json!({"id": "regression", "status": "pass", "executed": 0, "failed": 0, "skipped": 0}), "no_tests"),
        (
            "j-partial",
            json!({"id": "regression", "status": "pass", "executed": 10, "failed": 0, "skipped": 2}),
            "skipped",
        ),
        ("j-timeout", json!({"id": "regression", "status": "timeout"}), "timeout"),
        ("j-cancelled", json!({"id": "regression", "status": "cancelled"}), "cancelled"),
        ("j-unknown-count", json!({"id": "regression", "status": "pass"}), "invalid"),
    ];
    let mut summaries = Vec::new();
    for (name, entry, expected) in cases {
        let s = Scenario::new(name);
        s.policy(&policy5()).result("gate", &gate("all-pass", 0)).result("tests", &tests(json!([entry])));
        let (code, r, _) = s.report();
        assert_eq!(code, 3, "{name}");
        assert_eq!(reason(&r, "regression"), expected, "{name}");
        summaries.push(row(&r, "regression")["summary"].as_str().unwrap().to_string());
    }
    summaries.dedup();
    assert_eq!(summaries.len(), 5, "reasons must read differently: {summaries:?}");
}

#[test]
fn k_an_optional_mismatch_still_sends_back_and_is_counted_apart() {
    let s = Scenario::new("k");
    let mut p = policy5();
    p["sources"][1]["checks"][0]["required"] = json!(false);
    let failing = tests(json!([{
        "id": "regression", "status": "fail", "executed": 12, "failed": 1, "skipped": 0,
        "cases": [{"input": "rows=1000", "expected": "sync", "actual": "queue"}]
    }]));
    s.policy(&p).result("gate", &gate("after-fix", 0)).result("tests", &failing);
    let (code, r, md) = s.report();

    assert_eq!(code, 1);
    assert_eq!(r["decision"], "changes_requested");
    assert_eq!(counts(&r, "required"), (2, 0, 2));
    assert_eq!(counts(&r, "optional"), (0, 1, 0));
    assert_eq!(reason(&r, "regression"), "assertion_failed");
    assert_eq!(r["checks"][0]["id"], "regression", "mismatches come first");
    assert!(md.starts_with("**差し戻し ｜ 必須4件中、確認済み2件・不一致0件・未確認2件 ｜ 任意1件中、確認済み0件・不一致1件・未確認0件**"), "{md}");
    assert!(md.contains("必須の未確認も2件あります"));
}

#[test]
fn l_bad_configuration_exits_2_with_empty_stdout() {
    let mut no_required = policy4();
    for c in no_required["sources"][0]["checks"].as_array_mut().unwrap() {
        c["required"] = json!(false);
    }
    let mut dup_id = policy4();
    dup_id["sources"][0]["checks"][1]["id"] = json!("table");
    let mut short_sha = context();
    short_sha["sha"] = json!("0123456");

    for (name, policy, ctx, needle) in [
        ("l-no-required", no_required, context(), "必須の検査が1件もありません"),
        ("l-dup-id", dup_id, context(), "検査IDが一覧内で重複"),
        ("l-short-sha", policy4(), short_sha, "完全なSHA"),
    ] {
        let s = Scenario::new(name);
        s.policy(&policy).context(&ctx).result("gate", &gate("after-fix", 0));
        for format in ["markdown", "json"] {
            let out = s.run(format);
            assert_eq!(out.code, 2, "{name}");
            assert!(out.stdout.is_empty(), "{name}: stdout must be empty");
            assert!(out.stderr.contains(needle), "{name}: {}", out.stderr);
            assert_eq!(out.stderr.lines().count(), 1, "short reason only");
        }
    }
}

#[test]
fn n_output_is_deterministic_and_formats_agree() {
    let s = Scenario::new("n");
    let mut ctx = context();
    ctx["ai_claims"] = json!({"mode": "ran", "ghost": "ran"});
    s.policy(&policy5()).context(&ctx).result("gate", &gate("before-fix", 1)).result("tests", &regression_pass());
    let first_md = s.run("markdown");
    let second_md = s.run("markdown");
    let first_js = s.run("json");
    let second_js = s.run("json");
    assert_eq!(first_md.stdout, second_md.stdout);
    assert_eq!(first_js.stdout, second_js.stdout);
    assert_eq!(first_md.code, first_js.code);
    let r = first_js.json();
    assert_consistent(&r, &first_md.stdout);
    let dir = s.dir.to_str().unwrap();
    assert!(!first_md.stdout.contains(dir) && !first_js.stdout.contains(dir), "no absolute paths");
}
