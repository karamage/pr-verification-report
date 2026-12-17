//! Scenario builder for end-to-end tests: writes inputs to a fresh directory
//! and runs the real binary on them.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

pub const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
pub const OLD_SHA: &str = "fedcba9876543210fedcba9876543210fedcba98";
pub const RUN: &str = "42-7-1";
pub const REVISION: &str = "csv-v1";

pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("stdout is not JSON ({e}):\n{}", self.stdout))
    }
}

pub struct Scenario {
    pub dir: PathBuf,
}

impl Scenario {
    /// A fresh directory with the four-check list (A–D in docs/acceptance.md) and the
    /// context of docs/contract.md.
    pub fn new(name: &str) -> Scenario {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scenarios").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("results")).unwrap();
        let s = Scenario { dir };
        s.policy(&policy4());
        s.context(&context());
        s
    }

    pub fn policy(&self, v: &Value) -> &Self {
        self.write("policy.json", v)
    }

    pub fn context(&self, v: &Value) -> &Self {
        self.write("context.json", v)
    }

    pub fn result(&self, source: &str, v: &Value) -> &Self {
        self.write(&format!("results/{source}.json"), v)
    }

    pub fn result_bytes(&self, source: &str, bytes: &[u8]) -> &Self {
        fs::write(self.dir.join("results").join(format!("{source}.json")), bytes).unwrap();
        self
    }

    pub fn write(&self, rel: &str, v: &Value) -> &Self {
        fs::write(self.dir.join(rel), serde_json::to_vec_pretty(v).unwrap()).unwrap();
        self
    }

    pub fn results_dir(&self) -> PathBuf {
        self.dir.join("results")
    }

    pub fn run(&self, format: &str) -> Output {
        run(&[
            "--policy",
            self.dir.join("policy.json").to_str().unwrap(),
            "--context",
            self.dir.join("context.json").to_str().unwrap(),
            "--results",
            self.results_dir().to_str().unwrap(),
            "--format",
            format,
        ])
    }

    /// Run both formats, check they agree, and return the JSON report.
    pub fn report(&self) -> (i32, Value, String) {
        let md = self.run("markdown");
        let js = self.run("json");
        assert_eq!(md.code, js.code, "exit codes differ between formats");
        assert!(md.stderr.is_empty() && js.stderr.is_empty(), "stderr: {}{}", md.stderr, js.stderr);
        let report = js.json();
        assert_consistent(&report, &md.stdout);
        (js.code, report, md.stdout)
    }
}

pub fn run(args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_pr-verification-report")).args(args).output().unwrap();
    Output {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rubicon-0.2.0").join(format!("{name}.json"));
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// `results/gate.json` around a recorded rubicon output.
pub fn gate(name: &str, exit_code: i64) -> Value {
    json!({
        "schema": 1, "source": "gate", "sha": SHA, "run": RUN, "revision": REVISION,
        "actor": "ci", "tool": "rubicon 0.2.0", "exit_code": exit_code, "payload": fixture(name)
    })
}

/// `results/tests.json` with the given `payload.checks`.
pub fn tests(checks: Value) -> Value {
    json!({
        "schema": 1, "source": "tests", "sha": SHA, "run": RUN, "revision": REVISION,
        "actor": "ci", "tool": "csv-regression@1", "payload": {"checks": checks}
    })
}

pub fn regression_pass() -> Value {
    tests(json!([{"id": "regression", "status": "pass", "executed": 12, "failed": 0, "skipped": 0}]))
}

pub fn gate_source() -> Value {
    json!({
        "id": "gate", "type": "rubicon", "gate": "csv-export",
        "rerun": "検証用環境で rubicon gate spec.md --format json",
        "checks": [
            {"id": "table", "requirement": "CSV-001", "kind": "formal_proof", "required": true, "owner": "仕様担当"},
            {"id": "mode", "requirement": "CSV-001", "kind": "decision_conform", "required": true, "owner": "実装担当"},
            {"id": "diff", "requirement": "RULER", "kind": "ruler_diff", "required": true, "owner": "CI担当"},
            {"id": "lock", "requirement": "RULER", "kind": "ruler_lock", "required": true, "owner": "CI担当"}
        ]
    })
}

/// The four checks used by A–D.
pub fn policy4() -> Value {
    json!({
        "schema": 1, "revision": REVISION,
        "out_of_scope": ["全件数の総当たり", "CSV生成・配信", "処理時間の改善"],
        "sources": [gate_source()]
    })
}

/// The five checks used from E on, as in examples/csv-export/policy.json.
pub fn policy5() -> Value {
    let mut p = policy4();
    p["sources"].as_array_mut().unwrap().push(json!({
        "id": "tests", "type": "ci", "rerun": "既存CIの csv-regression ジョブを再実行",
        "checks": [{"id": "regression", "requirement": "CSV-001", "kind": "unit", "required": true, "owner": "実装担当"}]
    }));
    p
}

pub fn context() -> Value {
    json!({"schema": 1, "repository": "example/saas", "pr": 42, "sha": SHA, "run": RUN, "revision": REVISION})
}

pub fn row<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["checks"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("no row {id}"))
}

pub fn counts(report: &Value, group: &str) -> (u64, u64, u64) {
    let c = &report["counts"][group];
    (c["verified"].as_u64().unwrap(), c["mismatch"].as_u64().unwrap(), c["unverified"].as_u64().unwrap())
}

/// Every Markdown table line has as many cells as its header, and the JSON
/// rows appear in the Markdown table in the same order (acceptance test N).
pub fn assert_consistent(report: &Value, markdown: &str) {
    let mut header_cells = None;
    let mut subjects = Vec::new();
    let mut in_main_table = false;
    for line in markdown.lines() {
        if !line.starts_with('|') {
            if header_cells.is_some() {
                in_main_table = false;
            }
            continue;
        }
        let cells = split_cells(line);
        if line.starts_with("| 要件・検査 |") {
            header_cells = Some(cells.len());
            in_main_table = true;
            continue;
        }
        if line.starts_with("| 入力 |") {
            continue;
        }
        if in_main_table && !line.starts_with("|---") {
            assert_eq!(Some(cells.len()), header_cells, "table row has a stray cell: {line}");
            subjects.push(cells[0].clone());
        }
    }
    let expected: Vec<String> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| format!("{} / {}", r["requirement"].as_str().unwrap(), r["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(subjects.len(), expected.len(), "Markdown must show every check:\n{markdown}");
    for (md, js) in subjects.iter().zip(&expected) {
        assert_eq!(unescape(md), *js, "row order differs between formats");
    }
    // Total per group matches the number of rows.
    let required = report["checks"].as_array().unwrap().iter().filter(|r| r["required"] == true).count() as u64;
    let (v, m, u) = counts(report, "required");
    assert_eq!(v + m + u, required);
}

/// Split a Markdown table row on unescaped pipes.
pub fn split_cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for c in inner.chars() {
        if escaped {
            cur.push(c);
            escaped = false;
        } else if c == '\\' {
            cur.push(c);
            escaped = true;
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    out
}
