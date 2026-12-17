# Contributing

Thanks for helping make pull-request verification clearer and harder to silently bypass.

## Development setup

Requires Rust **1.74+** (MSRV). All tests run offline without `rubicon` installed:

```sh
cargo test --locked                                # unit, acceptance, hostile-input & robustness tests
cargo clippy --all-targets --locked -- -D warnings
cargo fmt --check
```

If you change report formatting, example fixtures, or schemas, regenerate and validate the committed examples:

```sh
scripts/make-examples.sh       # requires jq and python3
scripts/check-schemas.py       # requires python jsonschema>=3.2,<5
```

`tests/examples.rs` fails if `examples/` drifts from the current binary output.

## Design invariants

Please keep these constraints intact when proposing changes:

- **Minimal dependencies and Rust 1.74 MSRV.** Keep runtime dependencies restricted to `serde` and `serde_json`.
- **Offline, deterministic, zero-LLM.** Never execute external checks, call an LLM, touch the network, or emit timestamps / machine-specific paths in output.
- **Policy-first accounting.** Every declared check in `policy.json` must remain represented in both Markdown and JSON v1 outputs. Never silently drop missing, skipped, stale, or malformed records.
- **No raw log or secret leakage.** Never copy raw tool stdout/stderr, environment variables, or arbitrary unrecognized messages into reports, warnings, or stderr.
- **Contract and tests move together.** Update [`docs/contract.md`](docs/contract.md), [`schemas/`](schemas/), and [`tests/acceptance.rs`](tests/acceptance.rs) / [`tests/hostile_input.rs`](tests/hostile_input.rs) alongside behavior changes.

## Opening a pull request

1. Describe the concrete failure mode or workflow gap you are addressing.
2. Add acceptance tests (and hostile-input tests if parsing untrusted evidence).
3. Ensure `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, and `scripts/check-schemas.py` all pass.
