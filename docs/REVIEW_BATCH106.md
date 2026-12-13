# 第106バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**（実質の留意2件。どちらも受け入れ条件を妨げない。文言のみの留意0件）

- 対象: main の `ca166fba0405f1ff2c2670807b49f990778e0ff7`（第106バッチ実装）。起点は第105独立判定 OK の記録 `0c4388892c0ff2821823c23d78734e98450488e7`
- 物差し: `target/batch106/REVIEW_INSTRUCTIONS.md` の検証項目1〜5、WORKLOG 第106節、`target/batch106/INSTRUCTIONS.md` の受け入れ条件
- 実装は別セッション（office-claude）が行った。数字は判定側の新規クローン・別の出力先でビルドした実行ファイルで測り直し、実装側の記録は読み取りと照合に使った。
- **確認していない範囲**: デスクトップ版の実際の窓での操作、Windows 実機、Chrome 以外のブラウザー、実際の日本語入力ソフト、読み上げソフト。WORKLOG 第106節7にも未確認と書かれている。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 使用者ワークフロー | **満たす** | 画面61項目の試験で不一致0。実装側の撮影手順を判定側の実行ファイルで流し、6枚の PNG と `shots.json` がすべてバイト一致 |
| 2. 評価値の配線 | **満たす**（留意1・2） | 37式（コア確定30関数を含む）が手計算と一致。エラーは理由と起きたセルつきで出て、0や空白にならない。MCP の文言も妥当 |
| 3. 形式の往復 | **満たす** | 編集した値以外は保持。各層の未知キー・未知の種類のシート・未知の列も残る。セル結合・マクロの追加なし |
| 4. 回帰 | **満たす** | 515件成功・失敗0・無視0、第105の497件に対し追加18・欠落0。fmt 3構成で0 B、clippy 6構成で警告0、HTTP スモーク4文書通過、20段すべて終了0 |
| 5. 保管品・過去節 | **満たす** | 3,780件の SHA-256 が判定側・実装側の前後計4回で同じ。WORKLOG の過去節 1,208,560 B が起点とバイト一致 |

## 1. 起点・差分

- クローン: `/tank/userdata/codex-tmp/batch106-review`（GitHub main から新規作成）。`ls-remote`・`origin/main`・`HEAD` は `ca166fb…`。起点からのコミットは1つ、32ファイル（+3,283/−511）、`git diff --check` は指摘なし。
- 共有ツリーでは Git コマンドを実行していない。生成物・キャッシュはすべて `/tank` の下。
- 同梱の JS 5本（app・dom・grid・sheets・templates）は、TypeScript から作り直したものとバイト一致した。
- WORKLOG の先頭 1,208,560 B は `13d49fd8ddb0e979e12c3bb259695a0a7d8b159eec23dc71d16dfd15bd9540e2` で、起点の WORKLOG と一致する。

## 2. 使用者ワークフロー

`target/batch106/shot.cjs` を判定側の実行ファイルで流した。6枚を目視し、実際の画面であることと、WORKLOG の数値と合うことを確かめた。

| 場面 | 小計 | 消費税額 | 見積合計 |
|---|---:|---:|---:|
| 開いた直後 | 574,880 | 56,822 | 631,702 |
| 数量・単価を書き換えた後（保存して開き直した後も同じ） | 814,880 | 80,822 | 895,702 |

これとは別に判定側で試験を書き、61項目すべてが期待どおりだった。主な内容:

- 格子・列見出し・行番号・選択の強調、クリック・矢印・Tab・Enter の移動、60列×200行での追随
- 数式バーの表示・編集・Esc、数量と単価の即時再計算、16セルの連続書き換え、「未評価」0件
- 保存して開き直した後の値・数式・評価結果の一致。エラーのある表も、保存後に理由つきで表示される
- 評価の応答を600ミリ秒遅らせた間の入力・Ctrl+S・シートの切り替えで、入力が失われず古い結果も残らない
- 外部でファイルが変わった場合は「再計算できていません」と出し、上書きしない。サーバーが止まった場合も古い数値を正しい結果として見せない

## 3. 評価値の配線

| 確認したこと | 結果 |
|---|---|
| 四則・SUM などの関数・日本語の列名参照 | 37式が手計算と一致 |
| 0除算・参照先なし・未対応関数・書式違いなど | すべてエラー表示。「ゼロでは除算できません。（明細 F2）」のように理由とセルが出る。列の式のエラーは合計まで伝わる |
| 範囲外のセルへの書き込み | 拒否 |
| 再計算だけの操作 | ファイルを書かない |
| 規模（負荷13〜15の中での1回の値） | 2,000行 0.51秒、10,000行 2.06秒 |

**文言の変更（「未評価です」→「対応していません」）は MCP でも妥当。** 機械が読むコードは `unsupported` のままで、文言は「関数 PLUGIN には対応していません。」となる。評価を後で行うと誤解させる旧文言より正確。0除算のコード `div_by_zero` と、TEXT 関数が受け付ける書式は変わっていない。

**書式の追加は既存の書式を壊していない。** `#,##0 円`・`¥#,##0`・`0.00%`・General・文字列を確かめた。円の列の既定の桁区切りは、明示した書式があればそちらが優先され、ドルの列には付かない。既定の表示は端数を丸めるが、保存値と計算値は変わらない（`docs/FORMAT_SPEC.md` に記載あり）。

## 4. 形式の往復

- 何も編集せずに保存するとバイト不変。1セルを編集しても、他の値、各層の未知キー、未知の種類のシート、未知の列が残る。`12345678901234567890.1230` のような長い数値も桁を失わない。
- 試験中、未知の列の値が一部の行で欠けたファイルの保存が拒否される例があった。第105の実行ファイルでも同じで、今回の退行ではない（ファイルは変わらない安全側の動き）。
- 差分にセル結合・マクロの追加はない（`colSpan` は描画を省いた行の空きを埋める用途だけ）。

## 5. 回帰

2026-12-13T16:30:47Z〜19:11:42Z。20段すべて終了0。各段の開始時の負荷は 11.16〜16.00 で、16を超えた間は待った。

| 区分 | 成功 | 失敗 | 無視 | 第105との試験名の差 |
|---|---:|---:|---:|---|
| 製品（release） | 367 | 0 | 0 | 追加7・欠落0 |
| デスクトップ GUI 有効 | 7 | 0 | 0 | 追加1・欠落0 |
| デスクトップ GUI 無効 | 7 | 0 | 0 | 追加1・欠落0 |
| 共同編集 | 79 | 0 | 0 | 0 |
| Python サービス | 39 | 0 | 0 | 0 |
| ブラウザー | 5 | 0 | 0 | 0 |
| スキーマ JS | 2 | 0 | 0 | 0 |
| 表の格子（新設） | 9 | 0 | 0 | 追加9 |
| 合計 | 515 | 0 | 0 | 追加18・欠落0 |

fmt は3構成とも出力0 B。clippy は製品・デスクトップ GUI 有効/無効・共同編集・Windows GNU の製品/デスクトップの6構成とも警告0。HTTP スモークは4文書とも通過。段取りは実装側のスクリプトを読んだうえで出力先とソースだけを変えて使い、キャッシュは第105判定のものを複製した。件数・区分・追加名は実装側の `regression-summary.json` と、製品の試験名の一覧は `product-coverage.json` と一致した。

追加された試験:

- 製品 `structured_edit`: `an_empty_layout_position_is_created_only_inside_the_grid_and_only_with_a_value`、`display_formats_group_digits_keep_a_unit_and_leave_other_values_alone`
- 製品 `office_web`（`http::tests::`）: `calculation_errors_carry_a_reason_and_the_cell_where_they_started`、`pending_edits_are_calculated_without_writing_then_saved_with_the_same_results`、`refused_edits_stale_files_and_other_formats_never_evaluate_or_write`、`rich_cells_show_their_text_and_stay_protected`、`the_sample_estimate_has_its_own_id_and_every_formula_is_calculated`
- デスクトップ（有効・無効の両方）: `sample_is_created_evaluated_and_saved_only_for_the_current_selection`
- 表の格子:
  - `a long sheet draws only nearby rows, follows the selection and keeps unknown data`
  - `choices, kana conversion, pasted text and the reading mode keep the grid consistent`
  - `edits recalculate at once, survive saving and reopen with the same formulas and values`
  - `grid addresses, edges and tab order`
  - `refused and failed calculations never hide behind an old result`
  - `the desktop entry opens the sample and evaluates through its commands`
  - `the sample estimate opens as a calculated grid and the selection moves by mouse and keyboard`
  - `typed input follows the column type and keeps every digit`
  - `wrong input stays open with its reason and calculation errors explain themselves`

## 6. 保管品

第92・第100〜第105の保管品と記録、計3,780件を回帰の前後に採った。実装側の `stored-before.txt`・`stored-after.txt` を含む4つがバイト一致した（`5c34f040da9e35476464e8d303d23e27129d63f2d4e060aec51acd63ce89daf0`）。回帰の出力とキャッシュの中は、実装側と同じく対象外。

## 留意

1. **実質（コアの既存仕様、今回の退行ではない）: セル範囲と大小比較の式は使えない。** `SUM(B10:B12)` や `B14 > 1` は「参照先なし」になる。SUM は列の参照、比較は `=` だけに対応している。
   - NG にしなかった理由: 理由つきのエラーになり、誤った値は出ない。今回の条件は既存の評価値を画面へ配線することで、サンプルと受け入れ手順はこの式を使わない。
   - 画面で数式を直接書けるようになったため、他の表計算に慣れた人が最初に当たりやすい。WORKLOG の「未解消」には書かれていない。次の機能を選ぶときの候補とし、対応の要否は監督側の判断とする。
2. **実質（表示だけ、限られた書式）: 集合外の書式の一部で、記号がそのまま単位として出る。** 1,500 に対し `#,##0"円"` は `1,500"円"`、`#,##0,` は `1,500,` となる。従来は書式を適用せず素の値を出していた。保存値と計算値は変わらず、同梱のサンプルはこれらの書式を使っていない。このためだけの新バッチは不要と考える。

## 記録の場所

- `/tank/userdata/codex-tmp/checker106-ui/`（`api.py`・`ui.cjs`・`iso.py`、最終測定 `*-final.log`、再現した画面 `shots/`）
- `/tank/userdata/codex-tmp/checker106-out/`（回帰、保管品の前後の値、時刻と負荷 `chain.log`、集計 `count.json`）。測定に使った office-web は `bf2a2784a57f7cffa3acbba84ba2a514861cce8e0bb3ebc4948c10c428c621cc`（実装側の `7bb59adc…` とは異なる。ビルド場所が違う別ビルド）
