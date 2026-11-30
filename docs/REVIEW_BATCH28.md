# 第28バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第27バッチの判定記録 `1608ed6` と反映確認 `973419f`。指示書 `718278f`、実装 `a3456d7`、push 記録 `e1a30f4`（HEAD）を対象とした。`git archive HEAD` を `target/checker28/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker28/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した（終了コード0）。以後は `CARGO_NET_OFFLINE=true` で検証した。ビルド先は `target/checker28/build`、Clippy は `target/checker28/clippy`、変異は `target/checker28/mutbuild-m{1,2,3}` で、すべて別のディレクトリにした。起点比較には第27バッチのチェッカーが作った `target/checker27/build` の製品を使い、実装者の作業ツリーのビルド成果物は使っていない。ツールチェーンは cargo 1.100.0、rustc 1.100.0。[バッチ指示書](BATCH28_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_ID_TYPES.md)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第27バッチ判定](REVIEW_BATCH27.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `973419f..e1a30f4` は3コミット、6ファイル（追加208行・削除3行）。内訳は `docs/BATCH28_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ `audit_non_string_ids` と、`check_edge_selector` の `plugin_id` 照合を JSON 直列化での比較に変更）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_ID_TYPES.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（対応表1行・注記の改稿）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `strace -f` の計測下に `cargo test --locked --workspace` を実行。**205件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **100**（388.97秒）、office-pdf 12、office-web 11。新規 `plugin_row_audit_preserves_json_id_types_and_counts_integers_separately` と、既存の監査8件、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功。既存204件＋新規1件で自己申告と一致。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブと起点比較3回も同じ計測で0回。 |
| サービス回帰 | 第18バッチの venv で `services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` はチェッカービルドの最終製品。3回実行し、3回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18。失敗・エラー・スキップ0、unittest 647.951秒、strace 込み経過10分51.92秒）。複合の通しの成果物の組は (1, 1, 2, 1, 13)、PDF 252,693 B、週報ハッシュは固定値と一致。1回目と2回目は環境要因で落ちた（留意1）。 |
| 通信（サービス） | 子プロセス込みの `strace`（3回目）。IP の `connect` 22回はすべて `127.0.0.1`。IP の `bind` は `127.0.0.1` 4回・`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。1回目・2回目の trace でもループバック以外の IP 接続は0回。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致：週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、第27バッチのチェッカービルドの出力の3つと全バイト一致。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点（`checker27/build`）と最終の両バイナリに同じ6要求（initialize、tools/list、office_get_capabilities、file_read_meta×3）を送った。応答は JSON-RPC の `id` で並べてから比較した（第26バッチ留意3）。6応答は両版とも計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `e1a30f45312bb7f192099650f5ee41dfd7f75885`。判定開始時の作業ツリーはクリーン。WORKLOG の push 記録（`718278f..a3456d7`）とも矛盾しない。 |

## 本バッチの中身

### 製品の読み取り

`plugins/store.rs` の `audit` は変わっていない。監査の `plugin_id` は応答、`quarantine.plugin_id`、`error.details.plugin_id`、引数の `plugin_id` の順に探し、引数の値を型を変えずに `json!` へ入れる。serde_json の `Value` は `42.0` を f64、`true` を Bool として保持するので、浮動小数・真偽値・配列・オブジェクトがそのまま本文に残る。`row_ref` は文字列で、かつ `referenced_rowid` が受け付ける形式のときだけ記録されるので、ID だけを指定した要求では `row_ref` キーが付かない。エージェント・サービスは引数を解釈する前に `permission_denied`（`details={}`）、人間は `Unregister`（`plugin_id: Option<String>`）への変換に失敗して `validation_failed`（`invalid_arguments`）になる。対応表に追加された1行の記載と一致する。

### 実装者の試験の読み取りと再集計

`check_edge_selector` の `plugin_id` 照合は、Python の型比較から `json.dumps(..., sort_keys=True)` の文字列比較に変わった。`True` と `1`、`1` と `1.0` は直列化で別の文字列（`true`／`1`／`1.0`）になるため、配列やオブジェクトの内部でも型が区別される。従来の数値と文字列の区別（`42` と `"42"`）も保たれる。新規シナリオは、追加4型と整数 `42` の5値、未登録の文字列 `"42"`、形式不正の `row_ref` について、それぞれ3主体×2場面の6要求を送る。その後、型別の `IN` 集計、整数限定の集計、本文検索4種を検証し、最後に同じトークンで正規の解除が成功することを確かめる。追加4型の24要求は、指示書の受け入れ条件（エージェント・サービスは `permission_denied`、人間は `validation_failed`、型と値の保持、`row_ref` キーの省略、引数ダイジェスト）をすべて照合している。

結果文書の再実行手順の Python 断片をそのまま使い、チェッカービルドで DB を残して数え直した。

- 解除監査は **44件**（監査全体は登録1件を含めて45件）。内訳は `permission_denied` 28、`validation_failed` 12、`not_found` 2、`confirmation_required` 1、`success` 1。
- 型と値ごとの件数は、`real`／`42.0`、`true`、`array`／`[42,"array-note-28"]`、`object`／`{"note":"object-note-28","values":[true,1,1.0]}`、`integer`／`42`、`text`／`"42"`、`null` が各6件、`text`／`"Saved-A"` が2件。`row_ref` があるのは `Saved-A` の2件だけである。
- `IN (42,'42')` は `integer` 6、`real` 6、`text` 6 の計18件。`json_type='integer'` と値42の条件では6件。
- 本文検索は、`array-note-28` が6件、`object-note-28` が6件、`28:invalid-audit-reference` が0件。解除監査44件の `arguments` のキーは、すべて `sha256` だけだった。

いずれも `PLUGIN_AUDIT_ID_TYPES.md` の表と一致する。新規シナリオは起点ビルド（`checker27/build`）でも成功した。これは製品が変わっていないという主張と整合する。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに別ディレクトリ `mut-m{1,2,3}` へ複製した。`store.rs` の `audit` で引数の `plugin_id` を取り出す1か所だけを変え、**変異ごとに別のビルド先**でビルドした（第27バッチ留意3）。バイナリの SHA-256 は、最終 `7dde1792…`、M1 `7c77e364…`、M2 `16528ae8…`、M3 `27b9e178…` で、4つすべて異なることを確認してから実行した。

| 変異 | 内容 | 新規 `audit_non_string_ids` | 既存の監査4件（数値ID・拒否経路・両指定子・負の行番号） | 独自プローブ |
|---|---|---|---|---|
| M1 | 整数値の浮動小数を整数として記録する（`42.0`→`42`） | **失敗**（`plugin_id` 照合） | 4件とも成功 | **失敗**（14項目） |
| M2 | 配列・オブジェクトを `null` として記録する | **失敗**（`plugin_id` 照合） | 4件とも成功 | **失敗**（49項目） |
| M3 | 真偽値を文字列 `"true"` として記録する | **失敗**（`plugin_id` 照合） | 4件とも成功 | **失敗**（24項目） |

3変異とも、既存の試験では検出できず、新規シナリオだけが検出した。新規試験は検証力を実際に増やしている。

### 独自プローブ（`probe28.py`）

実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを土台に、独自のプローブを書いた。登録 `Keep` と隔離行 `Saved-C` を用意し、人間が参照でプレビューして確認トークンを取得した。次の11通りの入力について、3主体×（プレビュー・トークン付き確定）の **66要求** を実 stdio で送った。

- 指示書の追加4型：`42.0`、`true`、配列 `[42,"chk28-arr-marker",42.0,false]`、オブジェクト `{"z":…,"a":[true,1,1.0],"n":null,"tag":"chk28-obj-marker"}`
- 対照：整数 `42`、文字列 `"42"`
- 追加の型：`false`、空配列、空オブジェクト、`-42.5`
- 形式不正の `row_ref`

要求ごとに次の項目を照合した。

- 監査がちょうど1行増えること
- 応答コードと `details`（エージェント・サービスは `{}`、人間は `invalid_arguments` または `{"plugin_id":"42"}`）
- `status`、`ok=false`、`confirmed=false`
- `plugin_id` の値（bool／int／float を再帰的に区別して比較）
- SQLite の `json_type`（`real`／`true`／`array`／`object`／`integer`／`text`／`false`／`null`）
- `row_ref` キーがないこと
- 引数の SHA-256
- トークンと形式不正の参照の原文が本文にないこと

**670項目すべて成功**し、通信は0回だった。

| 検索（同じ登録簿） | 実測 |
|---|---|
| `json_extract(entry,'$.plugin_id') IN (42,'42')` を `json_type` 別に集計 | `integer` 6、`real` 6（`42.0`）、`text` 6、計 **18件** |
| `json_type(entry,'$.plugin_id')='integer' AND json_extract(entry,'$.plugin_id')=42` | **6件** |
| `json_extract(entry,'$.plugin_id')=42`（型条件なし） | 12件（`integer`＋`real`） |
| 本文の `instr`：配列・オブジェクトの識別用文字列 | 各 **6件** |
| 本文の `instr`：発行済み確認トークン・形式不正の参照 | 各 **0件** |

66要求の間、保存行の全列と保存型は変わらなかった。その後、最初のトークンで `Saved-C` を解除でき（`status="unregistered"`）、監査は `confirmed=true` だった。同じプローブを起点ビルドで実行しても670項目すべて成功した。

## 文書の読み取り

- `PLUGIN_ROW_AUDIT.md`　対応表に、浮動小数・真偽値・配列・オブジェクトの行が1行追加されている。応答（`permission_denied`／`validation_failed`）、`json_type` の値（`real`・`true`・`array`・`object`）、参照キーの省略が書かれている。太字の注意には、`IN (42,'42')` の型別件数（各6件、計18件）と、整数限定の条件・件数（6件）が追記されている。要求者が ID 欄に入れた文字列は配列・オブジェクトの内側でも検索でき、各6件ヒットする。確認トークンと形式不正の参照の原文は、本文全体で各0件である。これらの記載は、いずれも本判定の再測と一致する。リンク先の `PLUGIN_AUDIT_ID_TYPES.md#整数42を数える`・`#監査本文に残る値` は実在する見出しである。
- `PLUGIN_AUDIT_ID_TYPES.md`　主体別の応答と監査の表、44件の内訳、2本の SQL と実測値、本文検索の表、回帰と固定出力、再実行手順がそろっている。数値は本判定の再測と一致する。サービスの所要秒数だけは実行ごとに異なる（実装者605.008秒、本判定647.951秒）。再実行手順の Python 断片は、本判定でもそのまま動いた。
- `WORKLOG.md`　第28バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。引き継ぎには、指示書が求める第26バッチ留意2・3、第27バッチ留意3と、従来分（TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3）が含まれる。独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **サービス回帰の環境起因の失敗**　サービス39件は3回実行し、3回目で全件成功した。
   - 1回目は `test_finalization_deadline_records_the_parent_stage` だけがエラーになった。`crash_worker.py` が状態を読んだ時点で `pending` が `None` だった。締切を18秒後に置く試験で、準備の途中に締切が過ぎたとみられる。この時間帯、チェッカー自身の変異シナリオが並行して走っていた。マシンも共有で、8コアに対し load average は13前後だった。この試験を単独で3回実行すると、3回とも成功した（各約21.3秒）。失敗は締切前の段階で起きており、誤った合格にはならない側である。ただし第26バッチ留意2（5秒上限）とは別に、**この締切場面には18秒の予算があり、高負荷では落ち得る**。
   - 2回目は複合試験4件が、LangGraph のチェックポイント用 SQLite で `disk I/O error` になった。一時ディレクトリの `/tmp` は、他のセッションと共有する 31 GB の tmpfs で、使用率は79%だった。一時的な容量不足が原因とみられる（失敗時の空き容量は確認していない）。
   - 3回目は `TMPDIR` を `/tank` 上の `target/checker28/tmp` に変えて実行し、39件とも成功した。

   製品コードとサービスは本バッチで変わっておらず、起点の判定でも39件成功している。そのため、本バッチの欠陥ではないと判断した。後続のチェッカーには、サービス回帰を他の重い処理と並行させず、`TMPDIR` を共有 tmpfs の外に置くことを勧める。
2. **真偽値と整数の一致**　SQLite の `json_extract` は、JSON の `true`／`false` を整数 `1`／`0` として返す。このため、`json_extract(entry,'$.plugin_id') IN (1,0)` のような数値条件は真偽値の監査にもヒットする（プローブの DB で `true` 6件・`false` 6件）。文書の対象値42では起きないので、記載の誤りではない。ただ、「整数を数えるときは `json_type='integer'` を併用する」という注意は、`42.0` だけでなく真偽値にも効く。文書で一般化して書くなら候補になる。
3. **要求者の入力の記録**（第27バッチ留意2の継続）　ID 欄に入れた任意の文字列や構造は、監査本文にそのまま残る。文書は「ID欄に記入する内容は監査に保存される前提で扱う」と明記しており、システムが発行した秘密（確認トークン）や形式不正の参照の原文は残らない。指摘ではなく、運用上の注意として記録する。
4. 第26バッチ留意2（締切場面の最小上限5秒）は、本判定の製品全件試験では発生しなかった。第27バッチ留意3に従い、変異は別々のビルド先で作り、ハッシュの差を確認した。
5. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker28/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe28.py` | `e2fbf8e28ed7a451baf20a3c94358e1bcfbe3ee8f3b3537ca12cfa89a720a9fe` | 11入力×6要求の監査照合、型別検索、本文検索、正規解除 |
| `probe/compare28.py` | `515ab7a1bd3055202336b828dddf966c7803e59673527f5e1820e5b9e32ae81a` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較 |
| `m1.diff` | `3b0e7e3fb00965b02dc2b2bbec8a49283b15e99b30e12073f1073c057e8e0ba4` | 変異 M1 |
| `m2.diff` | `c75d79a3a509ed0c964db09d33c519b0062403044a8735cbf94da1f379d7e9bb` | 変異 M2 |
| `m3.diff` | `09074522542064ea719c5164f37ce07f4691132a0df1d73ef8ee225fb4b61bb3` | 変異 M3 |

ログは次のとおり。

- 製品・ビルド：`build.log`・`clippy.log`・`fmt.out`・`test.log`・`product.trace`・`registry.json`
- 独自プローブ・比較：`probe28.log`・`probe28.trace`・`compare{1,2,3}.trace`、プローブの DB `keep/probe28.sqlite3`、再実行手順の DB `dbs/ids/`
- 変異：`m{1,2,3}-*.log`・`probe28-m{1,2,3}.log`
- サービス：`service{,2,3}.log`・`service{,2,3}.trace`・`service{,2,3}.time`・`service-deadline-solo{1,2,3}.log`
