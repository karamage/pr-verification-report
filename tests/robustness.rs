//! Every corruption of a real rubicon record still yields one row per check,
//! consistent counts and no panic. Runs in-process for speed.

mod common;

use std::fs;
use std::path::Path;

use pr_verification_report::context::Context;
use pr_verification_report::evaluate::evaluate;
use pr_verification_report::policy::Policy;
use pr_verification_report::render;
use serde_json::{json, Value};

/// JSON pointers of every node below `root`.
fn pointers(v: &Value, at: String, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                let p = format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
                out.push(p.clone());
                pointers(child, p, out);
            }
        }
        Value::Array(a) => {
            for (i, child) in a.iter().enumerate() {
                let p = format!("{at}/{i}");
                out.push(p.clone());
                pointers(child, p, out);
            }
        }
        _ => {}
    }
}

fn remove(v: &mut Value, pointer: &str) {
    let (parent, last) = pointer.rsplit_once('/').unwrap();
    match v.pointer_mut(parent) {
        Some(Value::Object(m)) => {
            m.remove(&last.replace("~1", "/").replace("~0", "~"));
        }
        Some(Value::Array(a)) => {
            a.remove(last.parse().unwrap());
        }
        _ => {}
    }
}

#[test]
fn corrupted_rubicon_records_never_lose_rows() {
    let policy = Policy::from_value(&common::policy5()).unwrap();
    let ctx = Context::from_value(&common::context()).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("robustness");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("tests.json"), serde_json::to_vec(&common::regression_pass()).unwrap()).unwrap();

    let mut runs = 0;
    for fixture in ["before-fix", "after-fix", "missing-implementation", "all-pass", "protected-files-changed"] {
        let exit = if matches!(fixture, "after-fix" | "all-pass") { 0 } else { 1 };
        let base = common::gate(fixture, exit);
        let mut ptrs = Vec::new();
        pointers(&base, String::new(), &mut ptrs);
        for p in &ptrs {
            let mut variants = Vec::new();
            let mut removed = base.clone();
            remove(&mut removed, p);
            variants.push(removed);
            for replacement in [json!(null), json!("x"), json!(7), json!(-1), json!([]), json!({})] {
                let mut v = base.clone();
                *v.pointer_mut(p).unwrap() = replacement;
                variants.push(v);
            }
            for v in variants {
                fs::write(dir.join("gate.json"), serde_json::to_vec(&v).unwrap()).unwrap();
                let report = evaluate(&policy, &ctx, Some(&dir));
                assert_eq!(report.checks.len(), 5, "{fixture} {p}");
                let c = report.counts;
                assert_eq!(c.required.total() + c.optional.total(), 5, "{fixture} {p}");
                assert_eq!(
                    report.checks.iter().find(|r| r.id == "regression").unwrap().reason,
                    None,
                    "{fixture} {p}: the other source must survive"
                );
                let md = render::markdown(&report);
                let js: Value = serde_json::from_str(&render::json(&report)).unwrap();
                assert_eq!(js["checks"].as_array().unwrap().len(), 5);
                common::assert_consistent(&js, &md);
                runs += 1;
            }
        }
    }
    assert!(runs > 2000, "only {runs} variants");
}

#[test]
fn truncated_records_are_invalid_not_fatal() {
    let policy = Policy::from_value(&common::policy5()).unwrap();
    let ctx = Context::from_value(&common::context()).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("robustness-truncated");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let full = serde_json::to_vec(&common::gate("before-fix", 1)).unwrap();
    for cut in (0..full.len()).step_by(97) {
        fs::write(dir.join("gate.json"), &full[..cut]).unwrap();
        let report = evaluate(&policy, &ctx, Some(&dir));
        assert_eq!(report.checks.len(), 5);
        assert!(report.checks.iter().filter(|r| r.source == "gate").all(|r| r.reason.is_some()));
    }
}
