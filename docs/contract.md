# 入出力の契約

`pr-verification-report` 0.1.0 が読むファイルと、出すレポートの取り決め。README の要約より細かい。実装と食い違っていたら、それは不具合として扱う。

## 読み込みの規則

入力はすべて UTF-8 の JSON で、最上位の `schema` は整数 `1` に固定する。重複したキー、型違い、必須値の欠落、契約にないキーは不正として扱う。例外として、`policy.json` と `context.json` の最上位にはエディタ向けの `"$schema"` を書ける（CLI は読まない）。スキーマは [`schemas/`](../schemas) にあるが、最終的な判断は CLI がする。一覧（policy）と基準（context）が不正なら終了コード 2 でレポートを出さず、標準エラーに場所だけを書く。値そのものは書かない。

結果ファイルの不正は、そのファイルや該当する行を未確認にするだけで、ほかの入手先は生きる。

| 入力 | 上限 | 備考 |
|---|---|---|
| `--policy`、`--context` | 各 1 MiB | 引数で渡されたパスはリンクでも読む |
| `results/<source-id>.json` | 各 10 MiB | 直下の通常ファイルだけ読む。シンボリックリンクは追わず、サブディレクトリも探さない |
| 検査の件数 | 一覧全体で 500 件 | 超えたら設定エラー |

結果ディレクトリ自体がなければ、全行が「結果未着」になる。ディレクトリの代わりにファイルが渡されたら終了 2。

## policy.json　承認済みの検査一覧

```json
{
  "schema": 1,
  "revision": "csv-v1",
  "out_of_scope": ["全件数の総当たり", "CSV生成・配信", "処理時間の改善"],
  "sources": [
    {
      "id": "gate",
      "type": "rubicon",
      "gate": "csv-export",
      "rerun": "検証用環境で rubicon gate spec.md --format json",
      "checks": [
        {"id": "table", "requirement": "CSV-001", "kind": "formal_proof", "required": true, "owner": "仕様担当"},
        {"id": "mode", "requirement": "CSV-001", "kind": "decision_conform", "required": true, "owner": "実装担当"}
      ]
    },
    {
      "id": "tests",
      "type": "ci",
      "rerun": "既存CIの csv-regression ジョブを再実行",
      "checks": [
        {"id": "regression", "requirement": "CSV-001", "kind": "unit", "required": true, "owner": "実装担当"}
      ]
    }
  ]
}
```

`revision` は承認した一覧を一意に指す版で、中身を変えたら必ず変える。`context.json` と結果ファイルの `revision` は、これと完全に一致しなければならない。

`sources[].id` と `checks[].id` は `[a-z][a-z0-9_-]{0,63}`。入手先 ID は一覧内で、検査 ID は一覧全体で重複できない。同じ入手先の中で `(requirement, kind)` の組も重複できない。AI と CI の両方に同じ検査を求めたいときは、入手先と検査 ID を分けて2行にする。

`type` は `rubicon` か `ci`。`gate` は rubicon の入手先にだけ書く照合名で、rubicon 出力の `gate` と一致しなければ記録を採用しない。rubicon の `kind` は `formal_proof`、`decision_conform`、`ruler_diff`、`ruler_lock` の4種類に限り、それ以外は設定エラー。CI の `kind` は表示用の自由な名前。

`required` は省略できない。必須が1件もない一覧は設定エラーになる。`required: false` は「省略を許す」という意味で、任意の検査でも不一致が見つかれば差し戻す。参考情報にとどめたい検査は一覧に入れない。

`rerun`、`owner`、`out_of_scope` の各要素は、改行や制御文字を含まない空でない文字列。

## context.json　比較の基準

```json
{
  "schema": 1,
  "repository": "example/saas",
  "pr": 42,
  "sha": "0123456789abcdef0123456789abcdef01234567",
  "run": "42-7-1",
  "revision": "csv-v1",
  "ai_claims": {"mode": "ran", "regression": "not_run"}
}
```

`sha` は CI が検査対象に選んだコミットの完全な SHA で、小文字16進の40桁か64桁。短縮形は設定エラー。PR の先端と一時マージコミットは別物なので、検査と集計で同じものを使う。

`run` は再試行まで区別できる実行の識別子（英数字と `. _ : / + -`、128文字以内）。GitHub Actions なら `${run_id}-${run_attempt}` が使える。

`pr` は正の整数。ローカルで再現するときだけ `null` を書ける。キーの省略はできない。

`ai_claims` は省略できる。検査 ID ごとに `ran`（実施）か `not_run`（未実施）を書く。一覧にない ID や、それ以外の値は無視して警告に件数だけ出す。申告は判定を変えない。AI が関わったかどうかをコミット作者や文体から推測することもしない。

## results/&lt;source-id&gt;.json　実行記録

```json
{
  "schema": 1,
  "source": "tests",
  "sha": "0123456789abcdef0123456789abcdef01234567",
  "run": "42-7-1",
  "revision": "csv-v1",
  "actor": "ci",
  "tool": "csv-regression@1",
  "payload": {
    "checks": [
      {"id": "regression", "status": "pass", "executed": 12, "failed": 0, "skipped": 0}
    ]
  }
}
```

記録は、実際に検査したジョブが自分の値で書く。集計の時点で足りない SHA を期待値で埋めてはならない。参考実装は [`collectors/`](../collectors) にある。

`source`、`sha`、`run`、`revision` をこの順に完全一致で照合し、最初に食い違ったものを理由にしてファイル全体を採用しない（`wrong_source`、`wrong_sha`、`wrong_run`、`wrong_revision`）。別の実行で見つかった反例も、今回の差し戻しには使わない。

`actor` は検査を起動した主体で `ai`、`ci`、`human` のどれか。AI が PR を作り、CI が自動で検査したなら `ci`。`tool` はツール名と版。

rubicon の記録は `tool` が `rubicon 0.2.0` で、`exit_code` に実際の終了コードを持ち、`payload` に `rubicon gate <spec> --format json` の標準出力をオブジェクトのまま入れる。rubicon 出力の `base` は対象 SHA として使わない。CI の記録では `exit_code` は省略でき、判定には使わない。

## rubicon 0.2.0 の読み方

終了コード 0 と `passed: true`、終了コード 1 と `passed: false` の組だけを受け付ける。終了コード 2 などで止まった記録は、入手先の全行が `execution_error`。組の矛盾、`payload.schema` が 1 でない、照合名の不一致、`requirements[]` の破損も入手先全体を未確認にする。

各行は `requirements[].id` と `checks[].kind` で1件に特定する。見つからなければ `missing_check`、2件以上なら `duplicate`。`passed` や要件単位の成否を全検査にコピーしない。

| 検査 | 確認済みになる条件 | 不合格のときの扱い |
|---|---|---|
| `formal_proof` | `pass` | 未確認（`needs_review`）。実装の反例にはしない |
| `decision_conform` | `pass`、判定表を1件に特定でき、入力が1件以上、要約の件数と表名が記録と一致 | 下記の反例を確かめられれば不一致。起動失敗は未確認 |
| `ruler_diff` | `pass` | 未確認（`needs_review`）。保護ファイルの変更の承認を確認する |
| `ruler_lock` | `pass` | 未確認（`needs_review`）。`meta.lock` と検査環境を確認する |

実装照合の失敗は `findings[].message` を一件ずつ読む。反例として採用するのは次の形に全文一致し、表名・行番号（`row_index + 1`）・引数・期待値が記録済みの入力と一致し、実測が期待値と異なるものだけ。初版で読めるのは整数引数1個で、表名・引数名・期待値・実測が識別子の場合に限る。

```text
`mode` row 2: (rows: 1000) expected `sync`, got `queue`
```

`(rows: 1): implementation failed (exit code 127)` は照合コマンドの実行失敗で、実測を補わない。反例と実行失敗が混ざっていれば反例で差し戻し、残りを警告に出す。どちらの形でもないものは「反例を特定できない」として人に戻す。`omitted_findings` が正なら、省略された件数を表示する。

`skip` と `warn` は未確認。rubicon が出す既知の理由は次のように表示し、それ以外は「理由の記録なし」とする。元の文言はレポートに転載しない。

| rubicon の要約 | 表示 |
|---|---|
| `skipped: not a git repository; protected files are only checked against meta.lock` | Git管理外のため差分検査を省略 |
| ``no meta.lock; run `meta lock` to pin the spec and protected files`` | meta.lock がないため照合を省略 |
| `skipped: the gate's integrity check (RULER) failed, ...` | 保護検査の失敗により省略 |
| `skipped: static-only mode` | 静的検査のみの実行のため省略 |
| `skipped: --fail-fast after an earlier failure` | 先行する失敗で打ち切り（--fail-fast） |
| `...; allowed by --allow-ruler-changes`（warn） | 保護ファイルの変更を --allow-ruler-changes で許容 |

成功した実装照合では、記録された入力と期待値を `cases` に入れ、`actual` は `null` にする。期待値を実測の欄に写したり、標本の一致から全入力の一致を推定したりはしない。

## 既存 CI の読み方

`payload.checks[]` の各要素は `id`、`status` と、件数 `executed`（実行したテスト数）、`failed`（そのうちアサーション不一致の数）、`skipped`（実行しなかった数）。件数は 0 以上の整数。ID のない要素が1つでもあれば、どの行のものか分からないのでファイル全体を不正とする。

| `status` | 条件 | 判定 |
|---|---|---|
| `pass` | `executed > 0`、`failed == 0`、`skipped == 0` | 確認済み |
| `pass` | 実行0件 / 一部省略 / 件数不明 / 失敗件数あり | 未確認（`no_tests` / `skipped` / `invalid` / `invalid`） |
| `fail` | `failed > 0` かつ `failed <= executed` | 不一致（`assertion_failed`） |
| `skip`、`cancelled`、`timeout`、`error` | 件数は省略可 | 未確認（`skipped`、`cancelled`、`timeout`、`execution_error`） |
| その他 | | 未確認（`unsupported`） |

ジョブの終了コードだけからアサーション不一致を推測しない。収集側は、公開してよいと決めたテストデータに限って `cases` に `{"input": "rows=1000", "expected": "sync", "actual": "queue"}` の配列を足せる。値は文字列か `null`。形が崩れた `cases` は表示せず、警告を出す。

## PR 全体の判定

上から最初に当てはまる行を選ぶ。

| 条件 | 先頭 | `decision` | 終了コード |
|---|---|---|---|
| 引数・一覧・基準の不正 | レポートなし | なし | 2 |
| 採用できた不一致が1件以上（任意を含む） | 差し戻し | `changes_requested` | 1 |
| 不一致がなく、必須に未確認が1件以上 | 保留 | `hold` | 3 |
| 必須がすべて確認済み | 人のレビューへ | `ready_for_review` | 0 |

次の行動の担当は一覧の `owner` から取る。表の先頭の区分の中では、原因が結果より先に来る。保護ファイルの変更（`needs_review`）、記録の欠落・破損・版違い、実行の失敗、省略の順。同じ担当で同じ種類の行は1文にまとめる。終了 0 ではレビュアーに対象外と変更の意図の確認を頼む。マージや本番反映を決めるのは人のまま。

## JSON v1 の出力

最上位のキーは `schema`、`repository`、`pr`、`sha`、`run`、`revision`、`decision`、`next`（`owner`、`action`）、`counts`（`required` と `optional`、それぞれ `verified`、`mismatch`、`unverified`）、`checks`、`out_of_scope`、`warnings`。

`checks` の各行は必ず同じキーを持つ。

| キー | 中身 |
|---|---|
| `id`、`requirement`、`kind`、`required`、`source`、`owner`、`rerun` | 一覧から |
| `ai_claim` | `ran`、`not_run`、`null` |
| `actor`、`tool` | 採用できた記録から。記録がなければ `null` |
| `status` | `verified`、`mismatch`、`unverified` |
| `reason` | 確認済みなら `null`。下の一覧のどれか |
| `cases` | `{input, expected, actual}` の配列。表示できない値は `null` |
| `omitted` | 元の記録で省略された件数 |
| `summary` | 日本語の短い根拠 |

`reason` は不一致なら `counterexample` か `assertion_failed`。未確認なら `missing_source`、`missing_check`、`duplicate`、`invalid`、`unsupported`、`wrong_source`、`wrong_sha`、`wrong_run`、`wrong_revision`、`skipped`、`cancelled`、`timeout`、`execution_error`、`no_tests`、`warning`、`needs_review`。

行の順は Markdown の表と同じで、不一致、必須の未確認、任意の未確認、確認済みの順。同じ区分の中では一覧の宣言順を保つ。

## Markdown の出力

全体判定と内訳、次の行動、対象、検査表、反例、照合例、注意、対象外、再実行の順に並ぶ。反例は検査ごとに3件まで、照合した入力の折りたたみ表は50件までで、残りは JSON を参照させる。最後の行の HTML コメント `<!-- pr-verification-report decision=... sha=... run=... -->` は、PR コメントを上書きするときの目印に使える。

外から来た文字列は、改行・制御文字・双方向制御文字・ゼロ幅文字を除き、Markdown の記号、表の区切り、HTML、実体参照を無効にする。メンションになりうる `@` は全角の `＠` に変える。`tool@1` のように英数字の直後にある `@` はメンションにならないので残す。

同じ入力からは常に同じ出力になる。現在時刻やマシンの絶対パスは含めない。
