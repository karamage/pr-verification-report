# Changelog

## 0.1.0（2026-12-17）

最初の版。

- 承認済みの検査一覧（`policy.json`）、比較の基準（`context.json`）、入手先ごとの実行記録（`results/<source-id>.json`）を読み、Markdown か JSON v1 のレポートを1件出す
- rubicon 0.2.0 の `gate --format json` を読む。判定表の反例は、記録された入力と行番号・期待値が一致するものだけを採用する
- 既存 CI のテスト件数を読む。実行0件、一部省略、時間切れ、中断、実行失敗を区別する
- 終了コードは 0（人のレビューへ）、1（差し戻し）、3（保留）、2（入力エラー）
- 収集の参考実装 `collectors/wrap-rubicon.sh`、`collectors/junit-to-results.py` と GitHub Actions の接続例
