**差し戻し ｜ 必須5件中、確認済み1件・不一致2件・未確認2件**

**実装担当**　CSV-001 で `rows=1000` の期待値は `sync`、実測は `queue` です。実装か判定表を直し、同じ判定表で再実行してください。不一致はほかに1件あります。必須の未確認も2件あります。

example/saas PR #42 · 対象 `89abcdef0123456789abcdef0123456789abcdef` · 検査一覧 `csv-v1` · 実行 `41-3-1`

| 要件・検査 | AIの申告 | 実行記録 | 判定 | 根拠 |
|---|---|---|---|---|
| CSV-001 / decision_conform | 実施 | CI · gate | **不一致** | 10入力中1件で不一致 |
| CSV-001 / unit | 申告なし | CI · tests | **不一致** | 12件中1件でアサーション不一致（csv-regression@1） |
| RULER / ruler_diff | 申告なし | CI · gate | 未確認 | Git管理外のため差分検査を省略 |
| RULER / ruler_lock | 申告なし | CI · gate | 未確認 | meta.lock がないため照合を省略 |
| CSV-001 / formal_proof | 申告なし | CI · gate | 確認済み | 判定表3行を10入力で検査 |

**反例**

- CSV-001 / decision_conform　入力 `rows=1000`、期待値 `sync`、実測 `queue`（判定表 `mode` の2行目）

**対象外**　全件数の総当たり、CSV生成・配信、処理時間の改善。

**再実行**

- `gate`　検証用環境で rubicon gate spec.md --format json（rubicon 0.2.0）
- `tests`　既存CIの csv-regression ジョブを再実行（csv-regression@1）

記録は実行 `41-3-1` の各入手先を参照。

<!-- pr-verification-report decision=changes_requested sha=89abcdef0123456789abcdef0123456789abcdef run=41-3-1 -->
