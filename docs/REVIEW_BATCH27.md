# 第27バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第26バッチ判定記録 `21f63a7`、指示書 `c235fd9`、実装 `c49a7a7`、push 記録 `ea063d7`。`git archive ea063d7` を `target/checker27/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker27/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した（終了コード0）。以後は `CARGO_NET_OFFLINE=true` で検証した。ビルド先は `target/checker27/build`、Clippy は `target/checker27/clippy`。起点比較には第26バッチのチェッカーが `af08a6d`（製品コードは `21f63a7` と同一）からビルドした `target/checker26/build` の製品を使い、実装者の作業ツリーのビルド成果物は使っていない。ツールチェーンは cargo 1.100.0、rustc 1.100.0。[バッチ指示書](BATCH27_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_EDGE_FORMS.md)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第26バッチ判定](REVIEW_BATCH26.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `21f63a7..ea063d7` の差分は6ファイル（追加277行・削除4行）。内訳は `docs/BATCH27_INSTRUCTIONS.md`（新規、指示書）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ3件と共通照合関数、`hashlib` の import）、`crates/office-mcp/tests/stdio.rs`（試験入口3件）、`docs/PLUGIN_AUDIT_EDGE_FORMS.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（対応表に3行追加・2行の文言変更、注記2段落）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `strace -f` の計測下に `cargo test --locked --workspace` を実行。**204件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 99（445.79秒）、office-pdf 12、office-web 11。新規3件（`plugin_row_audit_keeps_numeric_ids_distinct_from_text`、`plugin_row_audit_records_both_selectors_on_preview_and_confirm`、`plugin_row_audit_tracks_a_missing_negative_row_reference`）も成功。既存201件＋新規3件。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブ、起点比較3回も同じ計測で0回。 |
| サービス回帰 | 第18バッチの venv で、展開ツリーの `services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` はチェッカービルドの最終製品。**Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18。失敗・エラー・スキップ0、unittest 計662.775秒、strace 込み経過11分10.51秒）。複合の通しは成果物の組 (1, 1, 2, 1, 13)、PDF 252,693 B、週報ハッシュは固定値と一致。 |
| 通信（サービス） | 子プロセス込みの `strace`。IP の `connect` 22回はすべて `127.0.0.1`。IP の `bind` は `127.0.0.1` 4回・`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回ですべて `ENOENT`。外部接続 **0回**。回数は実装者の記録と一致。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致：週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugin` を含むキーなし。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、起点ビルドの出力の3つと全バイト一致。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点と最終の両バイナリに同じ6要求（initialize、tools/list、office_get_capabilities、file_read_meta×3）を送った。応答は配列位置でなく JSON-RPC の `id` で並べてから比較した（第26バッチ留意3）。6応答は両版とも計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `ea063d749b727de4950076695a1e088eedc08819`。作業ツリーはクリーン。WORKLOG の push 記録（実装 `c49a7a7` の push、`c235fd9..c49a7a7`）とも矛盾しない。 |

## 本バッチの中身

### 製品の読み取り

`plugins/store.rs` の `audit` は、監査の `plugin_id` を応答、`quarantine.plugin_id`、`error.details.plugin_id`、引数の `plugin_id` の順に探す。引数の値は型を変えずにそのまま入る。`row_ref` は応答、`error.details`、引数の順に探し、文字列で、かつ `referenced_rowid` が受け付ける形式のときだけ記録する。`referenced_rowid` は、行番号部分が20文字以下で `i64` として解釈でき、さらに `rowid.to_string()` と一致することを要求する。このため `-5` は正しい形式、`-05`・`-0`・`+5`・`i64` の範囲外は形式不正、`-9223372036854775808` は正しい形式になる。人間の要求は `Unregister`（`plugin_id: Option<String>`）への変換に失敗すると `validation_failed`（`invalid_arguments`）になる。両指定子は変換後の `match` で同じエラーになる。エージェント・サービスは引数を解釈する前に `permission_denied`（`details={}`）で拒否される。以上は対応表の3行の追加、および文言変更と一致する。

### 実装者の試験の読み取りと再集計

`check_edge_selector` は3主体×（プレビュー・トークン付き確定）の6要求について、要求ごとに監査が1行だけ増えることを確認する。照合する項目は、応答コードと `status`、`ok=false`、`confirmed=false`、`plugin_id` の **Python 型と値**（`type(...) is type(audit_id)` で数値と文字列を区別）、`row_ref` キーの有無と値、`arguments` が引数の SHA-256 だけであること、トークンが含まれないこと、形式不正の参照が含まれないこと、保存行の不変。指示書の要求（数値と文字列の型差の表明、両指定子のプレビューと確定、負の行番号が照合で見つからないこと）をすべて満たしている。両指定子の試験の最後では、同じトークンで正規の解除が成功し、トークンが消費されていないことも確かめている。

結果文書の再実行手順でDBを残し、件数を数え直した。解除監査は数値ID 13件、両指定子 8件、負の行番号 13件で、計 **34件**。比較対象の30件の内訳は `permission_denied` 20、`validation_failed` 6、`not_found` 3、`confirmation_mismatch` 1。型別検索は `(integer,42,permission_denied)=4`、`(integer,42,validation_failed)=2`、`(text,'42',permission_denied)=4`、`(text,'42',not_found)=2`。両指定子では `Keep`＋参照が6件、`Saved-A`＋同じ参照が2件。負の行番号では、`plugin_id` が JSON の `null` で `-5:` の参照が残るものが6件、`row_ref` キーが省略されたものが6件。全件の `arguments` は `sha256` だけだった。いずれも `PLUGIN_AUDIT_EDGE_FORMS.md` の表と一致する。新規3試験は起点ビルド（`checker26/build`）でもすべて成功した。製品不変の主張とも整合する。

### 検証力（変異、チェッカーが独自に作成）

`store.rs` の写しを1か所ずつ壊してビルドし、新規3件と第26バッチの `audit_denied_selectors` を実行した。

| 変異 | 内容 | 数値ID | 両指定子 | 負の行番号 | 既存の拒否経路 |
|---|---|---|---|---|---|
| M1 | 引数の `plugin_id` は文字列のときだけ記録する（数値は `null` になる） | **失敗** | 成功 | 成功 | 成功 |
| M2 | 負の行番号を形式不正として扱う | 成功 | 成功 | **失敗** | 成功 |
| M3 | 両指定子のとき、引数の `row_ref` を記録しない | 成功 | **失敗** | 成功 | 成功 |

各変異は、それを狙った新規試験だけが検出した。既存の試験では検出できなかったので、新規3件は検証力を実際に増やしている。なお最初の試行では、3つの写しを同じビルド先でビルドしたため M2・M3 が再ビルドされず、3本とも M1 と同一バイナリになっていた（SHA-256 の先頭が `2bd53e89…` で同じ）。この結果は破棄し、M2・M3 を別々のビルド先で作り直した（SHA-256 の先頭 `284e203a…`／`35bff4c6…`）。上表は作り直した後の結果である。

### 独自プローブ（`probe27.py`）

実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを土台に、独自に書いたプローブを実 stdio のチェッカービルドに接続した。登録 `Keep` に加え、次の3行を直接挿入した：世代列が BLOB の `Saved-B`、**文字列ID `'42'` を持つ隔離行**、**実在する負の rowid `-7`** の行 `Neg-7`。16通りの入力について、3主体×（プレビュー・`Saved-B` の有効トークン付き確定）の **96要求** を送った。要求ごとに監査がちょうど1行増えることと、応答コード、`details`、`status`、`ok`、`confirmed`、`plugin_id` の型と値、`row_ref` の有無と値、`arguments` の SHA-256 を照合した。**752項目すべて成功**し、通信は0回だった。

| 入力 | エージェント・サービス | 人間（プレビュー／確定） | 監査の `plugin_id` | 監査の `row_ref` |
|---|---|---|---|---|
| 数値 `42`（文字列ID `'42'` の行が実在） | `permission_denied` | `validation_failed`／同 | 整数 `42` | 省略 |
| 文字列 `"42"`（同上） | `permission_denied` | `confirmation_required`／`confirmation_mismatch` | 文字列 `"42"` | エージェント・サービスは省略、人間は `'42'` 行の診断参照 |
| 浮動小数 `42.0`・`true`・`[42]`・`{"k":"v"}` | `permission_denied` | `validation_failed`／同 | 送った値と型のまま（`real`・真偽・配列・オブジェクト） | 省略 |
| `"Keep"`＋`Saved-B` の参照 | `permission_denied` | `validation_failed`／同 | `"Keep"` | 引数の参照 |
| 数値 `42`＋`'42'` 行の参照 | `permission_denied` | `validation_failed`／同 | 整数 `42` | 引数の参照 |
| `"Keep"`＋形式不正 `-05:…` | `permission_denied` | `validation_failed`／同 | `"Keep"` | 省略 |
| `-5:`＋64桁（存在しない行） | `permission_denied` | `not_found`／`confirmation_mismatch` | `null` | 引数の参照 |
| `-9223372036854775808:`＋64桁 | `permission_denied` | `not_found`／`confirmation_mismatch` | `null` | 引数の参照 |
| `-05:`・`-0:`・`+5:`・`9223372036854775808:`・`-5:`＋大文字16進 | `permission_denied` | `validation_failed`／同 | `null` | 省略 |

その後の確認結果は次のとおり。

- 96要求の間、保存行の全列と型は変わらなかった。
- 監査本文全体を検索した。発行済みトークン（`Saved-B` のもの、`"42"` プレビューで新たに出たもの）と、形式不正の参照5種（JSON 文字列として検索）は、いずれも0件だった。
- 結果文書の SQL と同じ `json_extract(...) IN (42,'42')` で型別に集計すると、`integer` 12、`text` 6、`real` 6（`42.0`）になった。`-5:` 参照の検索は6件。
- 拒否を重ねた後でも、最初のトークンで `Saved-B` を解除できた（`plugin_id="Saved-B"`、`status="unregistered"`）。
- 実在する負の rowid の行は、隔離診断に `-7:…` の参照で表示された。人間はその参照でプレビューと確定を行い、解除できた。監査は `row_ref="-7:…"`、`plugin_id="Neg-7"`、`confirmed=true`。解除行は削除されず、`manifest` が NULL になる既存の挙動どおりだった。文書の「`-5` は照合に進む」という記載を、照合が成功する側からも確認した。
- 起点ビルドでも同じ752項目がすべて成功した。変異 M1・M2・M3 ではそれぞれ失敗した（M1 37項目、M3 12項目、M2 は `Neg-7` の解除で停止）。

プローブ初版の失敗6項目は、すべてプローブ側の期待値の誤りだったので修正した。内容は3つ：エージェントの入口拒否で診断参照が残ると誤って期待した。`-9223…` の正当な参照に含まれる `9223…` を部分文字列として誤検出した。解除で行が削除されると誤って期待した。修正後の版で上記の結果を得た。

## 文書の読み取り

- `PLUGIN_ROW_AUDIT.md`　対応表に3行を追加した：数値 `42`、両指定子（プレビュー・トークン付き確定）、存在しない `-5:`。文字列 `plugin_id` の2行は「文字列」と明示し、例 `"42"` を添えた。指示書が求めた太字の運用注意「監査の `plugin_id` は文字列とは限らず、集計時は型を確認すること」と、`json_type` の返り値（`integer`／`text`／`null`）が書かれている。`row_ref` の行番号の規則（符号付き64ビットの標準十進表記、`-5` は照合、`-05` は形式不正）と、トークン・形式不正の参照が本文に残らず `arguments` は SHA-256 だけである旨も記載されている。いずれも実測と一致する。リンク先の `PLUGIN_AUDIT_EDGE_FORMS.md#監査の検索`・`#解除要求と監査` は実在する見出しである。
- `PLUGIN_AUDIT_EDGE_FORMS.md`　要求30件と準備・確定4件の内訳、型別SQL、検索表、回帰と固定出力、再実行手順、継続事項がそろっている。数値は本判定の再測と一致する（サービスの所要秒数だけが実行ごとに異なる。実装者721.584秒、本判定662.775秒）。再実行手順の Python 断片は、本判定でもそのまま動いた。
- `WORKLOG.md`　第27バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。引き継ぎは指示書の列挙をすべて含む：TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3。独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **数値以外の非文字列ID**（既存挙動）　監査の `plugin_id` には、要求者が送った値が型も含めてそのまま入る。浮動小数 `42.0`、`true`、配列、オブジェクトも同様である。対応表の行は数値 `42` だけだが、太字の注意「文字列とは限らず、型を確認すること」がこれらも包含しているので、記載漏れとはしない。ただし結果文書の SQL `IN (42,'42')` は `42.0` も拾い、`real` の群として現れる。集計で整数だけを数えるときは `json_type='integer'` で絞る必要がある。文書で例示を増やすなら候補になる。
2. **要求者が送った値の記録**　オブジェクトや任意の文字列を `plugin_id` に入れると、監査にそのまま残る。秘密は、確認トークンも形式不正の参照も残らない。これは要求者自身の入力の記録であり、システムが発行した秘密の漏れではない。第26バッチまでの文字列IDと同じ性質である。
3. **チェッカー向けの注意（ビルド先の共有）**　同じパッケージの写しを複数、同じ `CARGO_TARGET_DIR` でビルドすると、再ビルドされずに前の成果物が残ることがあった。変異は別々のビルド先で作り、バイナリのハッシュが異なることを確かめてから使うべきである。
4. 第26バッチ留意2（締切場面の最小上限5秒）は、本判定の全件試験でも発生しなかった。引き継ぎは WORKLOG に記載済み。
5. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker27/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe27.py` | `c8142cf59bcbb762bbb28550b28e6d3952956e9c5ef83095ca8c4c41c7c2325e` | 16入力×6要求の監査照合、型別検索、秘密検索、負の rowid の実解除 |
| `probe/compare27.py` | `4b345373c0ecd055322fb4d87f9f75c9736e18b9e4e9bf35f805d1cc05f43910` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較 |
| `m1.diff` | `298e1e2e38293545e7626f69771c8a0d0bb42db2c8becf43f270c056ad9047b2` | 変異 M1 |
| `m2.diff` | `9e41d87d4e8ab202d65c06500dade7141c1229d4439047a93305cc4fc76eed2d` | 変異 M2 |
| `m3.diff` | `db12e78c0df5f03647cf97b3ed5755d38df75f7d8fc0b0dbea29fc8b14ccfa4c` | 変異 M3 |

ログは `test.log`・`product.trace`・`service.log`・`service.trace`・`service.time`・`probe27.log`・`probe27.trace`・`compare{1,2,3}.trace`・`m{1,2,3}-*.log`・`probe27-m{1,2,3}.log`。
