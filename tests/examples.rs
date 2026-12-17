//! The reports committed under examples/ are what the binary prints today.
//! After an intended change, run `scripts/make-examples.sh` and review the diff.

mod common;

use std::fs;
use std::path::Path;

#[test]
fn committed_example_reports_are_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/csv-export");
    let policy = root.join("policy.json");
    let mut seen = 0;
    for (name, expected_code) in [("before-fix", 1), ("after-fix", 3), ("all-pass", 0)] {
        let dir = root.join(name);
        for (format, file) in [("markdown", "report.md"), ("json", "report.json")] {
            let out = common::run(&[
                "--policy",
                policy.to_str().unwrap(),
                "--context",
                dir.join("context.json").to_str().unwrap(),
                "--results",
                dir.join("results").to_str().unwrap(),
                "--format",
                format,
            ]);
            assert_eq!(out.code, expected_code, "{name}");
            let committed = fs::read_to_string(dir.join(file)).unwrap();
            assert!(
                out.stdout == committed,
                "examples/csv-export/{name}/{file} is stale; run scripts/make-examples.sh"
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 6);
}
