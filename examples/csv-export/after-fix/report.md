**保留 ｜ 必須5件中、確認済み3件・不一致0件・未確認2件**

**CI担当**　Git管理下で保護ファイルの差分と、承認済みの `meta.lock` との一致を確認してください。出力方式の照合は10入力で一致しました。

example/saas PR #42 · 対象 `0123456789abcdef0123456789abcdef01234567` · 検査一覧 `csv-v1` · 実行 `42-7-1`

| 要件・検査 | AIの申告 | 実行記録 | 判定 | 根拠 |
|---|---|---|---|---|
| RULER / ruler_diff | 申告なし | CI · gate | 未確認 | Git管理外のため差分検査を省略 |
| RULER / ruler_lock | 申告なし | CI · gate | 未確認 | meta.lock がないため照合を省略 |
| CSV-001 / formal_proof | 申告なし | CI · gate | 確認済み | 判定表3行を10入力で検査 |
| CSV-001 / decision_conform | 実施 | CI · gate | 確認済み | 10入力で一致。個別の実測値は記録なし |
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

記録は実行 `42-7-1` の各入手先を参照。

<!-- pr-verification-report decision=hold sha=0123456789abcdef0123456789abcdef01234567 run=42-7-1 -->
