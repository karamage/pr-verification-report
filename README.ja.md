<div align="center">

<img src="site/favicon.svg" alt="pr-verification-report ロゴ" width="84">

# pr-verification-report

**CI が本当に確かめた範囲を、PR の先頭 2 行で読む。**

AI が「確認しました」と言った範囲のうち、このコミットで結果を確かめられたのはどこか。残りは誰が引き取るのか。承認済みの検査一覧と CI の実行記録を 1 件ずつ突き合わせ、未着や省略を分母から消さずに報告する Rust CLI です。

[![CI](https://github.com/karamage/pr-verification-report/actions/workflows/ci.yml/badge.svg)](https://github.com/karamage/pr-verification-report/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/karamage/pr-verification-report)](https://github.com/karamage/pr-verification-report/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
![Rust 1.74+](https://img.shields.io/badge/rust-1.74%2B-dea584)
![依存クレート: 2](https://img.shields.io/badge/dependencies-2%20(serde)-brightgreen)
![AI不使用・決定論的](https://img.shields.io/badge/LLM%20calls-0%20(deterministic)-34d399)

[English](README.md) · [出力の例](#出力の例) · [3分で試す](#3分で試す) · [CI に組み込む](#ci-に組み込む) · [契約仕様](docs/contract.md) · [ドキュメント](https://karamage.github.io/pr-verification-report/ja/)

</div>

---

<p align="center"><img src="docs/demo.gif" alt="pr-verification-report の動作例（差し戻し・保留・人のレビューへ）" width="880"></p>
<p align="center"><sub><a href="examples/csv-export"><code>examples/csv-export</code></a> の実出力に基づく動作例です。<code>before-fix</code>（終了 1・差し戻し）、<code>after-fix</code>（終了 3・保留）、<code>all-pass</code>（終了 0・人のレビューへ）の 3 段階を示しています。</sub></p>

## なぜ一覧から数えるのか

「届いた結果のうち全部が成功」は「必要な検査が全部成功」と同じではありません。保護ファイルの検査が Git 管理外で省略された、回帰テストのジョブが時間切れで結果を出さなかった、AI が実施したと言うが記録がない。どれも、結果だけを集計すると分母から静かに消えます。

このツールは、変更の前に合意した検査一覧（`policy.json`）の全行について、必ず 1 行を出します。記録がなければ「結果未着」、別のコミットや再試行の記録なら不採用、実行が途中で止まったなら「実行中断」と書き分けます。AI の申告（実施・未実施）は並べて表示しますが、判定は変えません。

AI を使っていない過去の PR にも同じ一覧をそのまま当てられるため、導入前後で同種の PR を比べられます。

## 特徴

- **一覧起点の突き合わせ**: 承認済みの全検査を必ず表に出します。省略・時間切れ・中断・実行 0 件のテストが「成功」に紛れ込みません。
- **コミット SHA・実行 ID・版の一致を厳密に照合**: 40 桁または 64 桁の完全な SHA、再試行まで区別する `run`、一覧の `revision` が一致しない記録は採用しません。古い反例で誤って差し戻すこともありません。
- **AI の申告と実行記録を並べて表示**: AI が「実施」と申告しても、CI の記録がなければ未確認のままです。申告は判定に影響しません。
- **根拠のある反例だけを不一致にする**: 入力・期待値・実測が判定表と一致する反例や、アサーション失敗件数が明示されたテストだけを「差し戻し」にします。コマンド起動失敗（終了 127 など）は実測を補わず「実行失敗（保留）」に分けます。
- **先頭 2 行で次の行動が分かる**: レビュアーは冒頭だけで「差し戻し」「保留」「人のレビューへ」のどれかと、次に誰が何をするかを把握できます。
- **完全オフライン・決定論的**: Rust 1.74 以降で動作し、依存クレートは `serde` と `serde_json` の 2 つだけです。ネットワーク通信も AI 呼び出しも行わず、同じ入力から常に同じ Markdown / JSON v1 を出します。

## 出力の例

修正後の CSV 出力を検査した PR に付くコメントです（[`examples/csv-export/after-fix`](examples/csv-export/after-fix/report.md) の抜粋）。

> **保留 ｜ 必須5件中、確認済み3件・不一致0件・未確認2件**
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

同じ一覧で修正前のコードを検査すると、先頭はこう変わります（[全文](examples/csv-export/before-fix/report.md)）。

> **差し戻し ｜ 必須5件中、確認済み1件・不一致2件・未確認2件**
>
> **実装担当**　CSV-001 で `rows=1000` の期待値は `sync`、実測は `queue` です。実装か判定表を直し、同じ判定表で再実行してください。不一致はほかに1件あります。必須の未確認も2件あります。

レビュアーは最初の 2 行で判定と次の担当を知り、反例や個別の記録は必要なときだけ下を読めば足ります。

## インストール

Rust 1.74 以降で macOS と Linux に対応しています。ビルド済みバイナリは [GitHub Releases](https://github.com/karamage/pr-verification-report/releases) からも取得できます。

```sh
cargo install --locked --git https://github.com/karamage/pr-verification-report
```

## 3分で試す

リポジトリには [rubicon](https://github.com/karamage/rubicon) 0.2.0 の実出力と、それを記録形式に包んだ実行例が入っています。rubicon がなくても動きます。

```sh
git clone https://github.com/karamage/pr-verification-report
cd pr-verification-report
cargo run -q -- --policy examples/csv-export/policy.json \
  --context examples/csv-export/before-fix/context.json \
  --results examples/csv-export/before-fix/results
echo "exit: $?"   # 1 = 差し戻し
```

`before-fix` を `after-fix`（終了 3、保留）や `all-pass`（終了 0、人のレビューへ）に替えると、先頭の判定と次の行動が変わります。`--format json` を付けると同じ判定を JSON v1 で出します。

## 仕組みと 3 種類の入力

```mermaid
flowchart LR
    P["policy.json<br/>承認済みの検査一覧（baseブランチ）"] --> CLI["pr-verification-report<br/>オフライン Rust CLI"]
    C["context.json<br/>対象SHA・実行ID・AI申告"] --> CLI
    R["results/*.json<br/>rubicon gate / 既存CI記録"] --> CLI
    CLI -->|"終了 1"| CR["差し戻し<br/>反例・不一致あり"]
    CLI -->|"終了 3"| H["保留<br/>必須検査に未着・省略・旧SHAあり"]
    CLI -->|"終了 0"| OK["人のレビューへ<br/>必須検査をすべて確認済み"]
```

```sh
pr-verification-report --policy policy.json --context context.json \
  --results results/ [--format markdown|json]
```

- **`policy.json`**: テックリードが承認する検査一覧です。要件ごとの検査、必須かどうか、担当、再実行手順、対象外にした事柄を書きます（[`schemas/policy.schema.json`](schemas/policy.schema.json)）。
- **`context.json`**: 今回の比較の基準です。CI が検査対象に選んだ完全な SHA、再試行まで区別できる実行 ID、一覧の版、AI の申告を書きます（[`schemas/context.schema.json`](schemas/context.schema.json)）。
- **`results/<source-id>.json`**: 検査を実行したジョブが書いた記録を入手先ごとに置きます。今は [rubicon](https://github.com/karamage/rubicon) 0.2.0 の `gate --format json` と、既存テストの件数を読めます（[`schemas/result.schema.json`](schemas/result.schema.json)）。

```json
{"id": "mode", "requirement": "CSV-001", "kind": "decision_conform", "required": true, "owner": "実装担当"}
```

収集の参考実装として、rubicon の出力を包む [`collectors/wrap-rubicon.sh`](collectors/wrap-rubicon.sh) と、JUnit XML を変換する [`collectors/junit-to-results.py`](collectors/junit-to-results.py) を同梱しています。

細かい規則は [`docs/contract.md`](docs/contract.md) にあります。エディタの補完と事前チェックには [`schemas/`](schemas) の JSON Schema が使えます。`policy.json` と `context.json` には `"$schema"` キーを書いても CLI は無視します。

## 判定と終了コード

| 条件 | 先頭 | JSON `decision` | 終了コード |
|---|---|---|---:|
| 引数・一覧・基準の不正 | レポートなし（標準エラーに短い理由） | なし | 2 |
| 採用できた記録に不一致が 1 件以上（任意を含む） | 差し戻し | `changes_requested` | 1 |
| 不一致はないが、必須に未確認が 1 件以上 | 保留 | `hold` | 3 |
| 必須がすべて確認済み | 人のレビューへ | `ready_for_review` | 0 |

CI では終了 0 だけを通します。人のレビューへ回った後も、マージと本番反映を決めるのは人です。

不一致として数えるのは、記録から入力・期待値・実測を確かめられたものだけです。rubicon の反例は、判定表に記録された入力と行番号・期待値が一致するときに限って採用します。照合コマンドが起動しなかった（終了コード 127 など）場合は、実測を補わずに「実行失敗」の未確認にします。

## CI に組み込む

GitHub Actions の接続例が [`examples/github-actions/pr-verification.yml`](examples/github-actions/pr-verification.yml) にあります。検査が失敗しても集計を走らせる、一覧はベースブランチから取る、PR コメントは 1 つを上書きする、遅れて終わった古い実行で上書きしない、といった運用の理由は [`docs/ci.md`](docs/ci.md) にまとめました。最初は既存のマージ条件を変えずに並行して動かす観察運用から始めるのが安全です。

## 安全のために決めていること

CLI は入力ファイルを読んで集計するだけです。検査の実行、AI の呼び出し、ネットワーク通信、PR への投稿、承認、マージは行いません。

- **生ログや秘密情報を転載しない**: 生ログ、環境変数、検査の標準出力や標準エラーは、レポートにも警告にもエラーにも出ません。rubicon の出力からは決まった形式の部分だけを読み、それ以外は分類名だけを出します。
- **敵対的な出力を無害化する**: 外から来た文字列は改行や制御文字、双方向制御文字、ゼロ幅文字を除き、Markdown の表区切り、バッククォート、HTML、メンションを無効にしてから表示します。
- **厳格な読み込み制限**: 結果ファイルはシンボリックリンクを追わず、1 件 10 MiB までしか読みません。重複したキーを含む JSON は不正として扱います。同じ入力からは常に同じ出力になり、時刻や絶対パスは含みません。

脆弱性の報告手順は [SECURITY.md](SECURITY.md) を参照してください。

## よくある質問

<details><summary><b>GitHub の必須ステータスチェックと何が違いますか？</b></summary>

ステータスチェックが示すのはジョブ単位の成否だけです。必須の検査が途中で省略された、テストが 0 件実行のまま終了 0 で通った、AI の申告と CI の結果が食い違っている、といった事実は表に出ません。`pr-verification-report` は承認済み一覧の全行を正確な SHA と実行 ID で突き合わせ、1 つの必須チェックと先頭 2 行の要約にまとめます。
</details>

<details><summary><b>rubicon がなくても使えますか？</b></summary>

使えます。`policy.json` の入手先を `"type": "ci"` にすれば、既存のテスト件数（`executed` / `failed` / `skipped`）だけで運用できます。JUnit XML から変換する [`collectors/junit-to-results.py`](collectors/junit-to-results.py) も同梱しています。
</details>

<details><summary><b>AI の申告が判定を変えないのに表示する理由は何ですか？</b></summary>

申告を信用せず、齟齬だけを可視化するためです。AI が「実施」と書いたのに CI 記録が「結果未着」や「不一致」であれば、レビュアーはすぐ気づけます。一方で、自己申告だけでマージ条件を緩めることはできません。
</details>

<details><summary><b>pr-risk-score や rubicon とはどう使い分けますか？</b></summary>

AI 時代の PR 運用でそれぞれ別の役割を受け持ちます。
- [**rubicon**](https://github.com/karamage/rubicon): Markdown 仕様書や判定表を形式的に検証し、決定論的な品質ゲートを実行します。
- [**pr-verification-report**](https://github.com/karamage/pr-verification-report): rubicon や既存 CI の実行記録を承認済み一覧と突き合わせ、確認済みの範囲と残作業を PR の先頭 2 行にまとめます。
- [**pr-risk-score**](https://github.com/karamage/pr-risk-score): PR の差分を 0〜100 点で採点し、人がレビューすべき高リスクな PR だけを選別します。
</details>

## やらないこと

GUI、複数リポジトリの管理、履歴の分析、特定エージェントの会話ログ解析は対象外です。前回の結果との比較や再試行回数の管理もしません。新しいコミットや再試行では、一式を作り直す前提です。

## 開発

```sh
cargo test                     # 単体・受け入れ試験（rubicon 不要）
cargo clippy --all-targets -- -D warnings
scripts/make-examples.sh       # examples/ の記録とレポートを作り直す（jq、python3）
scripts/check-schemas.py       # examples/ を schemas/ で検証する（jsonschema）
```

受け入れ試験は [`tests/acceptance.rs`](tests/acceptance.rs) と [`tests/hostile_input.rs`](tests/hostile_input.rs) にあり、条件と試験の対応は [`docs/acceptance.md`](docs/acceptance.md) にまとめています。rubicon の出力は [`fixtures/rubicon-0.2.0`](fixtures/rubicon-0.2.0) に実物を保存しています。開発への参加は [CONTRIBUTING.md](CONTRIBUTING.md) をご覧ください。

## ライセンス

[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) のいずれかを選べます。
