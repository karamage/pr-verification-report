<div align="center">

<img src="site/favicon.svg" alt="pr-verification-report logo" width="84">

# pr-verification-report

**Verify what CI actually checked on every pull request — never lose a skipped or missing check.**

When an AI coding agent says *"I verified this"*, see in the **first two lines** of a PR comment what CI actually proved on **this exact commit**, what failed with a counterexample, and **who owns the rest**.

[![CI](https://github.com/karamage/pr-verification-report/actions/workflows/ci.yml/badge.svg)](https://github.com/karamage/pr-verification-report/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/karamage/pr-verification-report)](https://github.com/karamage/pr-verification-report/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
![Rust 1.74+](https://img.shields.io/badge/rust-1.74%2B-dea584)
![Dependencies: 2](https://img.shields.io/badge/dependencies-2%20(serde)-brightgreen)
![Zero LLM calls](https://img.shields.io/badge/LLM%20calls-0%20(deterministic)-34d399)

[Quick start](#-quick-start) · [How it works](#-how-it-works) · [GitHub Actions](#-github-actions) · [Security model](#-security-model) · [Docs](https://karamage.github.io/pr-verification-report/) · [日本語](README.ja.md)

</div>

---

<p align="center"><img src="docs/demo.gif" alt="pr-verification-report demo showing Changes Requested (exit 1), Hold (exit 3), and Ready for Review (exit 0)" width="880"></p>
<p align="center"><sub>Built from real runs in <a href="examples/csv-export"><code>examples/csv-export</code></a>: <code>before-fix</code> (exit 1, counterexample on <code>rows=1000</code>), <code>after-fix</code> (exit 3, 2 required checks silently skipped), and <code>all-pass</code> (exit 0, ready for human review).</sub></p>

## Why

*"All reported checks passed"* is **not** the same as *"all required checks passed"*.

On fast-moving and AI-assisted pull requests, gaps vanish quietly whenever you only aggregate whatever results happened to show up:

- A protected-file check was skipped because the job ran outside git metadata.
- A regression test suite timed out, got cancelled, or ran 0 tests while still returning green.
- A coding agent claimed *"I ran the checks"* in the PR description, but no CI record exists for this commit.
- A stale result from an earlier commit SHA or retry leaked into the summary.

`pr-verification-report` flips the accounting. It starts from a **pre-approved policy list** (`policy.json`) and reconciles every required and optional check one by one against the evidence CI actually produced for **this exact commit SHA, run attempt, and policy revision**. Missing, skipped, stale, or broken records stay visible in the denominator instead of disappearing.

## ✨ Features

- **Policy-first accounting (nothing drops out of the denominator).** Every check in `policy.json` gets a row in the report. Missing results become `missing_source` / `missing_check`; timeouts, cancellations, skipped tests, and 0-test runs are surfaced distinctly instead of counted as green.
- **Exact commit, run, and revision binding.** Records are verified against the exact full commit SHA (40 or 64 hex chars), retry-aware `run` ID (`run_id-run_attempt`), `revision`, and `source`. Stale records from older commits or retries are refused—and old counterexamples never trigger false rejections.
- **AI claims shown, never trusted as proof.** Display what an AI agent claimed (`ran` / `not_run`) right next to CI's actual execution record, while guaranteeing that claims never change a verdict. Works identically on pre-AI pull requests so you can compare before and after adoption.
- **Counterexample-backed mismatches.** Only confirmed mismatches count as *Changes Requested*: verified assertion failures (`failed > 0`) or `rubicon` counterexamples whose table, row, input, and expected value match the recorded decision table. Command launch failures (e.g., exit code 127) are classified as `execution_error` (*Hold*), not fabricated mismatches.
- **Readable in the first two lines.** Reviewers see the decision (*Changes Requested*, *Hold*, or *Ready for Review*), exact counts, and the single next owner + action right at the top of the PR comment. Details, counterexamples, and rerun commands sit below.
- **Deterministic Markdown & JSON v1.** Same inputs always produce byte-identical output with no timestamps or host paths. Built in Rust (MSRV 1.74) with only two dependencies (`serde`, `serde_json`), zero network access, and zero LLM calls.

## 📋 Example PR comment

Here is the actual comment produced for `examples/csv-export/after-fix` ([full report](examples/csv-export/after-fix/report.md)):

> **保留 ｜ 必須5件中、確認済み3件・不一致0件・未確認2件** *(Hold — 5 required: 3 verified, 0 mismatch, 2 unverified)*
>
> **CI担当**　Git管理下で保護ファイルの差分と、承認済みの `meta.lock` との一致を確認してください。出力方式の照合は10入力で一致しました。
>
> example/saas PR #42 · 対象 `0123456789abcdef0123456789abcdef01234567` · 検査一覧 `csv-v1` · 実行 `42-7-1`
>
> | 要件・検査 | AIの申告 | 実行記録 | 判定 | 根拠 |
> |---|---|---|---|---|
> | RULER / ruler_diff | 申告なし | CI · gate | 未確認 | Git管理外のため差分検査を省略 |
> | RULER / ruler_lock | 申告なし | CI · gate | 未確認 | meta.lock がないため照合を省略 |
> | CSV-001 / formal_proof | 申告なし | CI · gate | 確認済み | 判定表3行を10入力で検査 |
> | CSV-001 / decision_conform | 実施 | CI · gate | 確認済み | 10入力で一致。個別の実測値は記録なし |
> | CSV-001 / unit | 未実施 | CI · tests | 確認済み | 12件実行・すべて成功 |
>
> **照合例**　入力 `rows=1000`、期待値 `sync`。この入力を含む10件の一致を記録。個別の実測値は保存されていません。
>
> **対象外**　全件数の総当たり、CSV生成・配信、処理時間の改善。

Against the buggy code before the fix ([`before-fix/report.md`](examples/csv-export/before-fix/report.md)), the top two lines immediately switch to **Changes Requested** with the exact counterexample:

> **差し戻し ｜ 必須5件中、確認済み1件・不一致2件・未確認2件** *(Changes Requested — 5 required: 1 verified, 2 mismatch, 2 unverified)*
>
> **実装担当**　CSV-001 で `rows=1000` の期待値は `sync`、実測は `queue` です。実装か判定表を直し、同じ判定表で再実行してください。不一致はほかに1件あります。必須の未確認も2件あります。

> **Note on report language:** In `0.1.0`, human-readable Markdown prose and `summary` strings are emitted in Japanese, while `--format json` provides language-neutral machine keys (`decision`, `status`, `reason`, `counts`, `cases`) for automated gates and dashboards.

## 🚀 Quick start

### Install

Requires Rust 1.74+ (macOS and Linux). Prebuilt binaries are also available on [GitHub Releases](https://github.com/karamage/pr-verification-report/releases).

```sh
cargo install --locked --git https://github.com/karamage/pr-verification-report
```

### Try it in 3 minutes

The repository bundles real [`rubicon`](https://github.com/karamage/rubicon) 0.2.0 fixtures and wrapped CI records in [`examples/csv-export`](examples/csv-export). No `rubicon` installation is required to try it:

```sh
git clone https://github.com/karamage/pr-verification-report
cd pr-verification-report

cargo run -q -- \
  --policy examples/csv-export/policy.json \
  --context examples/csv-export/before-fix/context.json \
  --results examples/csv-export/before-fix/results
echo "exit: $?"   # 1 = changes_requested
```

Swap `before-fix` for `after-fix` (exit `3` = `hold`) or `all-pass` (exit `0` = `ready_for_review`), or add `--format json` for the deterministic JSON v1 report.

## 🔍 How it works

```mermaid
flowchart LR
    P["policy.json<br/>(approved list from base branch)"] --> CLI["pr-verification-report<br/>(offline Rust CLI)"]
    C["context.json<br/>(PR, exact SHA, run ID, AI claims)"] --> CLI
    R["results/*.json<br/>(rubicon gate + CI JUnit counts)"] --> CLI
    CLI -->|"exit 1"| CR["Changes Requested<br/>(confirmed mismatch / counterexample)"]
    CLI -->|"exit 3"| H["Hold<br/>(required check missing, skipped, stale)"]
    CLI -->|"exit 0"| OK["Ready for Review<br/>(all required checks verified)"]
```

### Three inputs

```sh
pr-verification-report \
  --policy policy.json \
  --context context.json \
  --results results/ \
  [--format markdown|json]
```

| Input | Purpose | Schema |
|---|---|---|
| `policy.json` | Tech-lead-approved check list: requirements, check kinds, `required` flag, `owner`, `rerun` command, `out_of_scope` items, and list `revision`. | [`schemas/policy.schema.json`](schemas/policy.schema.json) |
| `context.json` | Run identity to reconcile against: repository, PR number (or `null` locally), full commit `sha`, retry-aware `run` ID, expected `revision`, and optional `ai_claims`. | [`schemas/context.schema.json`](schemas/context.schema.json) |
| `results/<source-id>.json` | One record file per evidence source written by the job that ran the check. Supports [`rubicon`](https://github.com/karamage/rubicon) 0.2.0 (`gate --format json`) and existing CI test counts. | [`schemas/result.schema.json`](schemas/result.schema.json) |

Reference collectors are included out of the box:
- [`collectors/wrap-rubicon.sh`](collectors/wrap-rubicon.sh) — wraps `rubicon gate --format json` output with `sha`, `run`, `revision`, and `exit_code`.
- [`collectors/junit-to-results.py`](collectors/junit-to-results.py) — converts JUnit XML test reports into `results/<source-id>.json` counts without leaking raw failure messages.

`"policy.json"` and `"context.json"` accept an optional top-level `"$schema"` key for editor autocompletion and preflight validation (ignored by the CLI). Full specification: [`docs/contract.md`](docs/contract.md) (Japanese) and [`schemas/report.schema.json`](schemas/report.schema.json).

### Decisions & exit codes

Evaluated strictly from top to bottom:

| Condition | JSON `decision` | Exit code |
|---|---|---:|
| Invalid CLI arguments, `policy.json`, or `context.json` | *(no report; short error on stderr)* | `2` |
| ≥ 1 accepted mismatch (including optional checks) | `changes_requested` | `1` |
| 0 mismatches, ≥ 1 required check unverified | `hold` | `3` |
| All required checks verified | `ready_for_review` | `0` |

In CI, only exit `0` passes the merge gate. Passing exit `0` hands the PR to a human reviewer—humans still decide whether to merge and deploy.

## 🤖 GitHub Actions

A complete, production-ready workflow lives in [`examples/github-actions/pr-verification.yml`](examples/github-actions/pr-verification.yml) (adapt the 3 lines marked `ADAPT`). Key design choices explained in [`docs/ci.md`](docs/ci.md):

1. **Read `policy.json` from the base branch** (`git show origin/${{ github.base_ref }}:...`) so a PR cannot weaken its own required check list.
2. **Always run the collector & reporter** (`continue-on-error: true` on checks + `if: always()` on reporting) so failing or crashed jobs still produce a full accounting.
3. **One sticky PR comment, guarded against races.** Every Markdown report ends with `<!-- pr-verification-report decision=... sha=... run=... -->`. Before updating the comment, the workflow re-checks `head.sha` so a slower earlier run never overwrites a newer commit's verdict.
4. **Roll out in observation mode first.** Run in parallel with `exit 0` for a couple of weeks, validate against known buggy/skipped/passing PRs, then enforce the exit code as a required status check.

## 🔒 Security model

A CI verification gate is itself a target, so `pr-verification-report` treats all result files as untrusted:

- **Pure offline aggregator.** The CLI never executes checks, calls an LLM, touches the network, posts to GitHub, approves, or merges PRs.
- **No secret or raw-log leakage.** Raw logs, environment variables, stdout, and stderr are never copied into reports, warnings, or errors. Unknown `rubicon` messages collapse to fixed category labels; `junit-to-results.py` extracts counts only.
- **Hostile-output sanitization.** External strings are stripped of newlines, control chars, bidirectional overrides, and zero-width characters; Markdown table pipes, backticks, HTML, entities, and `@mentions` are neutralized before rendering.
- **Strict parser & filesystem bounds.** Rejects duplicate JSON keys and unknown fields, never follows symlinks inside `results/`, caps each result file at `10 MiB` (`policy`/`context` at `1 MiB`), and caps total checks at `500`.
- **Reproducible & minimal supply chain.** Only 2 crates (`serde`, `serde_json`), deterministic output across runs, verified by [`tests/hostile_input.rs`](tests/hostile_input.rs) and ~2,000 mutation cases in [`tests/robustness.rs`](tests/robustness.rs).

Found a security issue? See [SECURITY.md](SECURITY.md).

## ❓ FAQ

<details><summary><b>How is this different from GitHub's built-in required status checks?</b></summary>

GitHub status checks tell you whether a job exited 0 or non-zero. They don't tell a reviewer that a required sub-check was silently skipped, that a test runner exited 0 with 0 tests executed, that an AI agent's claim disagrees with CI, or which owner should act next with an exact counterexample. `pr-verification-report` reconciles every declared check against evidence bound to the exact commit SHA and run attempt, and turns the whole verification state into a single required check plus a 2-line PR summary.
</details>

<details><summary><b>Does pr-verification-report call an LLM or require API keys?</b></summary>

No. It makes zero LLM calls and zero network requests. It is a fully offline, deterministic Rust CLI that reads JSON files and writes Markdown or JSON.
</details>

<details><summary><b>Can I use it without rubicon?</b></summary>

Yes. Any `policy.json` source with `"type": "ci"` reads standard test-count records (`executed`, `failed`, `skipped`, plus optional safe `cases`). You can feed JUnit XML via [`collectors/junit-to-results.py`](collectors/junit-to-results.py) or emit [`schemas/result.schema.json`](schemas/result.schema.json) from any CI runner.
</details>

<details><summary><b>Why display AI claims if they don't change the verdict?</b></summary>

Visibility without trust. Reviewers can immediately spot when an agent claimed `ran` while CI recorded `mismatch` or `missing_source`—or when CI verified a check the agent marked `not_run`—without ever letting self-reported text weaken the merge gate.
</details>

<details><summary><b>How does it pair with pr-risk-score and rubicon?</b></summary>

They cover three complementary stages of AI-assisted PR governance:
- [**rubicon**](https://github.com/karamage/rubicon) formally proves Markdown specs/decision tables and runs deterministic quality gates.
- [**pr-verification-report**](https://github.com/karamage/pr-verification-report) reconciles `rubicon` + existing CI records against an approved policy so reviewers see verified evidence vs. gaps in 2 lines.
- [**pr-risk-score**](https://github.com/karamage/pr-risk-score) risk-scores PR diffs 0–100 to route low-risk PRs to AI review and high-risk PRs to human reviewers.
</details>

<details><summary><b>What is intentionally out of scope?</b></summary>

Web UIs, multi-repo orchestration, historical trend dashboards, parsing agent chat transcripts, diffing against previous runs, and retry-count state management. Every commit and retry builds a fresh, self-contained reconciliation.
</details>

## 🛠️ Development

```sh
cargo test                     # unit, acceptance, hostile-input & robustness tests (no rubicon needed)
cargo clippy --all-targets -- -D warnings
scripts/make-examples.sh       # regenerate examples/ records and reports (requires jq, python3)
scripts/check-schemas.py       # validate examples/ against schemas/ (requires python jsonschema)
```

Acceptance criteria live in [`tests/acceptance.rs`](tests/acceptance.rs) and [`tests/hostile_input.rs`](tests/hostile_input.rs) (mapped in [`docs/acceptance.md`](docs/acceptance.md)), backed by real `rubicon 0.2.0` outputs in [`fixtures/rubicon-0.2.0`](fixtures/rubicon-0.2.0). Contributions are welcome—see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

<div align="center"><sub>If this makes your PR reviews clearer and safer, a ⭐ helps others find it.</sub></div>
