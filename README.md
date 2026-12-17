# pr-verification-report

AI が「確認しました」と言った範囲のうち、このコミットで結果を確かめられたのはどこか。残りは誰が引き取るのか。それを PR の先頭の数行で読めるようにする CLI です。

チームが事前に承認した検査一覧を出発点に、CI が実際に残した記録を1件ずつ突き合わせます。記録が届かなかった検査も表から消えません。

[English summary](#english-summary)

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

レビュアーは最初の2行で「差し戻し」「保留」「人のレビューへ」のどれかと、次に誰が何をするかを知ります。反例や個別の記録は、必要なときだけ下を読めば足ります。

## なぜ一覧から数えるのか

「届いた結果のうち全部が成功」は「必要な検査が全部成功」と同じではありません。保護ファイルの検査が Git 管理外で省略された、回帰テストのジョブが時間切れで結果を出さなかった、AI が実施したと言うが記録がない。どれも、結果だけを集計すると分母から静かに消えます。

このツールは、変更の前に合意した一覧の全行について、必ず1行を出します。記録がなければ「結果未着」、別のコミットや再試行の記録なら不採用、実行が途中で止まったなら「実行中断」と書き分けます。AI の申告（実施・未実施）は表示しますが、判定は変えません。

もう一つの前提は、AI を使っていない過去の PR にも同じ一覧をそのまま当てられることです。導入前後で同種の PR を比べられます。

## インストール

Rust 1.74 以降で macOS と Linux に対応しています。依存クレートは `serde` と `serde_json` だけです。

```sh
cargo install --locked --git https://github.com/karamage/pr-verification-report
```

## 3分で試す

リポジトリには rubicon 0.2.0 の実出力と、それを記録形式に包んだ実行例が入っています。rubicon がなくても動きます。

```sh
git clone https://github.com/karamage/pr-verification-report
cd pr-verification-report
cargo run -q -- --policy examples/csv-export/policy.json \
  --context examples/csv-export/before-fix/context.json \
  --results examples/csv-export/before-fix/results
echo "exit: $?"   # 1 = 差し戻し
```

`before-fix` を `after-fix`（終了 3、保留）や `all-pass`（終了 0、人のレビューへ）に替えると、先頭の判定と次の行動が変わります。`--format json` を付けると同じ判定を JSON で出します。

## 入力は3種類

```sh
pr-verification-report --policy policy.json --context context.json \
  --results results/ [--format markdown|json]
```

`policy.json` はテックリードが承認する検査一覧です。要件ごとに検査、必須かどうか、担当、再実行の手順、対象外にした事柄を書きます。

```json
{"id": "mode", "requirement": "CSV-001", "kind": "decision_conform", "required": true, "owner": "実装担当"}
```

`context.json` は今回の比較の基準で、CI が検査対象に選んだ完全な SHA、再試行まで区別できる実行 ID、一覧の版、AI の申告を書きます。

`results/` には入手先ごとに `<source-id>.json` を置きます。中身は検査したジョブが書いた記録で、今は [rubicon](https://github.com/karamage/rubicon) 0.2.0 の `gate --format json` と、既存テストの件数を読めます。収集の参考実装として、rubicon の出力を包む [`collectors/wrap-rubicon.sh`](collectors/wrap-rubicon.sh) と、JUnit XML を変換する [`collectors/junit-to-results.py`](collectors/junit-to-results.py) を同梱しています。

細かい規則は [docs/contract.md](docs/contract.md) にあります。エディタの補完と事前チェックには [`schemas/`](schemas) の JSON Schema が使えます。`policy.json` と `context.json` には `"$schema"` キーを書いても CLI は無視します。

## 判定と終了コード

| 条件 | 先頭 | 終了コード |
|---|---|---|
| 採用できた記録に不一致が1件以上（任意の検査を含む） | 差し戻し | 1 |
| 不一致はないが、必須に未確認が1件以上 | 保留 | 3 |
| 必須がすべて確認済み | 人のレビューへ | 0 |
| 引数・一覧・基準の不正 | レポートなし、標準エラーに短い理由 | 2 |

CI では終了 0 だけを通します。人のレビューへ回った後も、マージと本番反映を決めるのは人です。

不一致として数えるのは、記録から入力・期待値・実測を確かめられたものだけです。rubicon の反例は、判定表に記録された入力と行番号・期待値が一致するときに限って採用します。照合コマンドが起動しなかった（終了コード 127 など）場合は、実測を補わずに「実行失敗」の未確認にします。

## CI に組み込む

GitHub Actions の例が [`examples/github-actions/pr-verification.yml`](examples/github-actions/pr-verification.yml) にあります。検査が失敗しても集計を走らせる、一覧はベースブランチから取る、PR コメントは1つを上書きする、遅れて終わった古い実行で上書きしない、といった運用の理由は [docs/ci.md](docs/ci.md) に書きました。最初は既存のマージ条件を変えずに並行して動かす観察運用から始めるのがおすすめです。

## 安全のために決めていること

CLI は入力ファイルを読んで集計するだけです。検査の実行、AI の呼び出し、ネットワーク通信、PR への投稿、承認、マージは行いません。

生ログ、環境変数、検査の標準出力や標準エラーは、レポートにも警告にもエラーにも転載しません。rubicon の出力からは決まった形式の部分だけを読み、それ以外は分類名だけを出します。外から来た文字列は改行や制御文字を除き、Markdown の表区切り、バッククォート、HTML、メンションを無効にしてから表示します。

結果ファイルはシンボリックリンクを追わず、1件10 MiB までしか読みません。重複したキーを含む JSON は不正として扱います。同じ入力からは常に同じ出力になり、時刻や絶対パスは含みません。

## やらないこと

GUI、複数リポジトリの管理、履歴の分析、特定エージェントの会話ログ解析は対象外です。前回の結果との比較や再試行回数の管理もしません。新しいコミットや再試行では、一式を作り直す前提です。

## 開発

```sh
cargo test                     # 単体・受け入れ試験（rubicon 不要）
cargo clippy --all-targets -- -D warnings
scripts/make-examples.sh       # examples/ の記録とレポートを作り直す（jq、python3）
scripts/check-schemas.py       # examples/ を schemas/ で検証する（jsonschema）
```

受け入れ試験は [tests/acceptance.rs](tests/acceptance.rs) と [tests/hostile_input.rs](tests/hostile_input.rs) にあり、条件と試験の対応は [docs/acceptance.md](docs/acceptance.md) にまとめています。rubicon の出力は [fixtures/rubicon-0.2.0](fixtures/rubicon-0.2.0) に実物を保存しています。

## ライセンス

MIT または Apache-2.0 のいずれかを選べます。

## English summary

`pr-verification-report` reads an approved list of checks, the identity of one CI run (commit SHA, run id, list revision) and the result records that run produced, and prints a Markdown or JSON report for pull-request reviewers. Every check in the list gets a row, including those whose results never arrived, so a check that silently did not run cannot drop out of the count. Records from another commit, attempt or list revision are refused. AI claims ("I ran it") are shown next to the records but never change a verdict.

The decision is one of *changes requested* (exit 1), *hold* (exit 3) and *ready for review* (exit 0); bad input exits 2 without a report. It reads `rubicon gate --format json` output (rubicon 0.2.0) and test counts from existing CI. It never runs checks, calls an AI or touches the network. Report text is in Japanese.
