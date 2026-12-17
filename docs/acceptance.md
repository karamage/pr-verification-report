# 受け入れ試験

0.1.0 が満たす条件の一覧。すべて `cargo test` で自動的に確かめ、rubicon がなくても通る。rubicon の出力は [`fixtures/rubicon-0.2.0`](../fixtures/rubicon-0.2.0) に保存した実物を使い、コミット SHA などのメタデータだけ試験用の架空の値を付ける。

使う一覧は2種類ある。A〜D は CSV 出力方式の例の4検査（`table`、`mode`、`diff`、`lock`）で、E 以降はそれに既存の回帰テスト `regression` を足した5検査。どちらも [`examples/csv-export/policy.json`](../examples/csv-export/policy.json) と同じ構成で、明記のない行は有効な確認済みの記録とする。

| ID | 条件 | 期待する結果 | 試験 |
|---|---|---|---|
| A | 修正前の実装。保護検査2件は省略 | 差し戻し・終了 1。確認済み1、不一致1、未確認2。1,000件の期待値と実測が読める | `a_before_fix_is_sent_back_with_the_1000_row_counterexample` |
| B | 修正後の実装。rubicon は終了 0 | 保留・終了 3。確認済み2、未確認2。Git 管理外と `meta.lock` なしを区別する | `b_after_fix_is_held_and_tells_the_two_skips_apart` |
| C | B の保護検査2件を任意にし、新しい版の一覧で再実行 | 人のレビューへ・終了 0。任意2件の理由は残る。古い版の記録は採用しない | `c_optional_protection_checks_do_not_block_review_but_keep_their_reasons`、`c_the_old_record_is_refused_once_the_list_revision_changes` |
| D | 実装ファイルがなく、照合コマンドが終了 127 | 保留・終了 3。実行失敗で、不一致は0件 | `d_a_missing_implementation_is_an_execution_failure_not_a_mismatch` |
| E | 5件すべて実施・一致。AI は回帰テストを未実施と申告 | 人のレビューへ・終了 0。申告と CI の確認済みを並べて示す | `e_claims_and_ci_results_are_shown_side_by_side` |
| F | AI が実施と申告したが `gate.json` がない | 保留・終了 3。必須5件のうち未確認4件。申告で補わない | `f_a_claim_never_stands_in_for_a_missing_record` |
| G | 結果ディレクトリがない、または空 | 保留・終了 3。5行すべて「結果未着」 | `g_no_results_at_all_still_lists_every_check` |
| H | 古い SHA、別の試行、旧版の一覧、別の入手先の記録を1つずつ試す | 保留・終了 3。そのファイルを採用せず、古い反例で差し戻さない | `h_records_of_another_commit_run_revision_or_source_are_refused` |
| I | JSON の破損、未対応の版、重複した検査、必須行の欠落、上限超過、シンボリックリンクを1つずつ試す | 保留・終了 3。影響する行だけ未確認で、別の有効な入手先は残る | `i_broken_records_spoil_only_what_they_touch` |
| J | CI は成功扱いだが、実行0件、一部省略、時間切れ、中断 | どれも保留・終了 3。理由が読み分けられる | `j_ci_success_without_full_execution_is_held_with_distinct_reasons` |
| K | 任意の回帰テストでアサーション不一致、必須の保護検査は未実施 | 差し戻し・終了 1。任意の不一致と必須の未確認を別に数える | `k_an_optional_mismatch_still_sends_back_and_is_counted_apart` |
| L | 必須0件、一覧の ID 重複、基準の SHA が短縮形 | 終了 2。標準出力は空 | `l_bad_configuration_exits_2_with_empty_stdout` |
| M | 記録に機密値のダミー、表の区切り、HTML、メンションを混ぜる | 原文も機密値も両形式と標準エラーに出ず、表が崩れない | `tests/hostile_input.rs` の `m_` で始まる3件 |
| N | 同じ入力を2回処理し、出力形式も切り替える | 同じ形式なら同じ出力。形式の間で判定、件数、順序、終了コードが一致する | `n_output_is_deterministic_and_formats_agree` |

A〜L と N は [`tests/acceptance.rs`](../tests/acceptance.rs) にある。このほか、rubicon が終了 2 で止まった記録、保護ファイルの変更、終了コードと `passed` の矛盾、判定表と合わない反例を [`tests/hostile_input.rs`](../tests/hostile_input.rs) で、引数まわりを [`tests/cli.rs`](../tests/cli.rs) で、実出力の値を約2,000通りに壊しても行が欠けないことを [`tests/robustness.rs`](../tests/robustness.rs) で確かめている。
