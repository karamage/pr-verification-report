# Security Policy

## Reporting a vulnerability

Please **do not open a public issue** for security vulnerabilities. Use GitHub's private vulnerability reporting instead: **Security → Report a vulnerability** on this repository.

The following issues are in scope and especially important:

- A way for untrusted `results/*.json` input to **upgrade** an unverified or mismatched check into `verified`, suppress a mismatch, or alter the final exit code without matching `source`, `sha`, `run`, and `revision`
- Markdown, HTML, table-cell, or `@mention` injection into rendered PR comments
- Leakage of raw logs, unrecognized tool messages, secrets, or sensitive values into Markdown output, JSON reports, warnings, or stderr
- Symlink traversal, oversized input memory exhaustion, or parser ambiguity (such as duplicate JSON keys)
- Supply-chain or workflow flaws in [`examples/github-actions/pr-verification.yml`](examples/github-actions/pr-verification.yml) or [`collectors/`](collectors/)

## Supported versions

Security fixes are applied to the latest release on `main`. Pin both the `pr-verification-report` tag/commit and any CI collectors in your workflows.

## Design notes

See the [Security model](README.md#-security-model) in the README, the input/output specification in [`docs/contract.md`](docs/contract.md), and the threat tests in [`tests/hostile_input.rs`](tests/hostile_input.rs) and [`tests/robustness.rs`](tests/robustness.rs).
