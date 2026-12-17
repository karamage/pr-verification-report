**人のレビューへ ｜ 必須5件中、確認済み5件・不一致0件・未確認0件**

**レビュアー**　対象外の項目と変更の意図を確認してください。

example/saas PR #42 · 対象 `fedcba9876543210fedcba9876543210fedcba98` · 検査一覧 `csv-v1` · 実行 `43-1-1`

| 要件・検査 | AIの申告 | 実行記録 | 判定 | 根拠 |
|---|---|---|---|---|
| CSV-001 / formal_proof | 申告なし | CI · gate | 確認済み | 判定表3行を10入力で検査 |
| CSV-001 / decision_conform | 実施 | CI · gate | 確認済み | 10入力で一致。個別の実測値は記録なし |
| RULER / ruler_diff | 申告なし | CI · gate | 確認済み | 保護ファイルの変更なし |
| RULER / ruler_lock | 申告なし | CI · gate | 確認済み | 固定した2件が meta.lock と一致 |
| CSV-001 / unit | 未実施 | CI · tests | 確認済み | 12件実行・すべて成功 |

**照合例**　入力 `rows=1000`、期待値 `sync`。この入力を含む10件の一致を記録。個別の実測値は保存されていません。

<details>
<summary>照合した10入力（CSV-001 / decision_conform）</summary>

| 入力 | 期待値 | 実測 |
|---|---|---|
| `rows=1` | `sync` | 記録なし |
| `rows=2` | `sync` | 記録なし |
| `rows=998` | `sync` | 記録なし |
| `rows=999` | `sync` | 記録なし |
| `rows=1000` | `sync` | 記録なし |
| `rows=1001` | `queue` | 記録なし |
| `rows=1002` | `queue` | 記録なし |
| `rows=50000` | `queue` | 記録なし |
| `rows=99999` | `queue` | 記録なし |
| `rows=100000` | `queue` | 記録なし |

</details>

**対象外**　全件数の総当たり、CSV生成・配信、処理時間の改善。

**再実行**

- `gate`　検証用環境で rubicon gate spec.md --format json（rubicon 0.2.0）
- `tests`　既存CIの csv-regression ジョブを再実行（csv-regression@1）

記録は実行 `43-1-1` の各入手先を参照。

<!-- pr-verification-report decision=ready_for_review sha=fedcba9876543210fedcba9876543210fedcba98 run=43-1-1 -->
