# 第30バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）

## 対象と検証環境

- 起点は第29バッチの判定記録 `9f0f467`。対象は指示書 `bc19913`、実装 `01e1021`、push 記録 `1b819b8`（HEAD）。
- `git archive HEAD` を `target/checker30/src` に展開して検証した。
- Cargo ホームは実装者と別の `target/checker30/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は最初から `target/checker30/tmp`（/tank 上、zfs）とした。サービス用は別の `target/checker30/service-tmp`。
- ビルド先は用途ごとに分けた。ビルドは `target/checker30/build`、Clippy は `target/checker30/clippy`、変異は `target/checker30/mutbuild-m{1,2,3,4}`。
- 起点比較には、第29バッチのチェッカーが作った `target/checker29/build` の製品を使った。実装者の作業ツリーのビルド成果物（`target/batch30-check.*`）は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。

参照：[バッチ指示書](BATCH30_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_FLOAT_STRING.md)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第29バッチ判定](REVIEW_BATCH29.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `9f0f467..1b819b8` は3コミット、6ファイル（追加253行・削除30行）。内訳は `docs/BATCH30_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ `audit_float_string_ids`、補助関数 `check_invalid_ids`・`check_id_counts` への整理、`check_edge_selector` の保存行照合を要求ごとに変更）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_FLOAT_STRING.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（対応表2行・検索例の追記）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0行で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で、`strace -f` の計測下に `cargo test --locked --workspace` を実行した（15:42:24–15:49:21 UTC、経過417.64秒、終了コード0）。**207件成功**・失敗0・無視0。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **102**（373.53秒）、office-pdf 12、office-web 11。新規の `plugin_row_audit_numeric_search_matches_floats_and_excludes_numeric_strings` を含む監査10件と、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。既存206件＋新規1件で、自己申告と一致する。開始時の load average は 13.57（8コア、共有マシン）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブと起点比較3回も同じ計測で0回だった。 |
| サービス回帰 | 製品試験・独自プローブ・変異・起点比較の終了後、自分の他の処理を並行させずに単独で実行した（16:00:07–16:11:57 UTC）。`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker30/service-tmp`（`df -PT` で zfs を確認）。第18バッチの venv（`target/batch18/venv/bin/python`）で `tempfile.gettempdir()` を確認し、同じ値だった。`services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行し、`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にはチェッカービルドの製品を使った。結果は1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップは0。unittest 702.893秒、strace 込み経過709.71秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage` も成功した。開始時の load average は 9.06。 |
| 通信（サービス） | 子プロセス込みの `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て（`EINPROGRESS`）。IP の `bind` は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。ループバックと nscd 以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で、展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、第29バッチのチェッカー出力 `target/checker29/registry.json` の3つと全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点（`checker29/build`）と最終の両バイナリに同じ6要求を送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。応答は JSON-RPC の `id` で並べてから比較した。6応答は両版とも計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致した。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、どちらも `1b819b84d377105f25406f04883f070937275e08`。判定開始時と終了時の作業ツリーはクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`bc19913..01e1021`）と、push 記録コミット `1b819b8` の存在とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

新規シナリオ `audit_float_string_ids` の処理は次のとおり。

1. 第28・29バッチと同じ `audit_edge_target`（登録 `Keep` と隔離行 `Saved-A`、人間の正規プレビューでトークン取得）を使う。
2. 文字列以外の10値（`true`・`false`・`1`・`0`・`42`・`42.0`・`1.0`・`0.0`・`-1`・`[true]`）は `check_invalid_ids` で、文字列 `"1"`・`"0"` は人間が `not_found`（`details` は `{"plugin_id": 値}`）として、それぞれ `check_edge_selector` で3主体×（プレビュー・トークン付き確定）を送る。計72要求。要求ごとに次を照合する。
   - 監査1行（`seq` の差分がちょうど1行）
   - 応答コードと `details`
   - `status`・`ok`・`confirmed`
   - `plugin_id` の JSON 直列化（`true`／`1`／`1.0` を入れ子まで区別）
   - `row_ref` キーの省略
   - 引数の SHA-256
   - トークンが本文にないこと
   - 保存行（`source` 列を含む全列と保存型）が不変であること。今回、この照合が3主体×2場面のループの外から**要求ごと**に移された。照合が厳しくなる方向の変更で、既存シナリオ（`audit_non_string_ids` など）も全件成功している。
3. 正規解除を行う。
4. 同じ登録簿で `IN (1,0)`・`IN ('1','0')`・`=42` について、型・値別の件数と、`json_type='integer'` 併用の整数限定件数を厳密な集合・辞書で検証し、確認トークンの原文が監査本文全体に0件であることを確かめる。

指示書の作業内容1・2を満たしている。

### 再集計（独自）

結果文書の再実行手順の Python 断片をそのまま使った。チェッカービルドで登録簿 `target/checker30/dbs/ids/` を残し、文書の SQL（`WITH attempts …`）を文書から機械的に切り出して `sqlite3 -readonly` で実行した。

- 出力は12行で、結果文書「数値条件と文字列条件」の表と全行一致した。記録数72、`IN (1,0)` 36、整数限定12、`IN ('1','0')` 12。
- 解除監査は **74件**。内訳は `confirmation_required` 1、`permission_denied` 48、`validation_failed` 20、`not_found` 4、`success` 1。登録1件を含む監査全体は75件だった。これは結果文書と WORKLOG の件数（入口拒否48、人間の引数エラー20、未登録文字列 `not_found` 4、解除監査74、全体75）と一致する。
- 新規シナリオは起点ビルド（`checker29/build`）でも成功した。製品が変わっていないという主張と整合する。

### 独自プローブ（`probe30.py`）

実装者の試験が固定した12値と重ならない入力を選んだ。実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを土台にした。要求は **JSON 文字列を直接書いて** 送り、`1e0` のような数値の綴りがそのままサーバに届くようにした。

- **準備**：登録 `Keep` と隔離行 `Saved-E` を用意し、人間が参照でプレビューして確認トークンを取得した。
- **入力**：14通りの `plugin_id` それぞれについて、3主体×（プレビュー・トークン付き確定）の **84要求**。
  - 浮動小数の綴り違い：`1e0`、`-0.0`、`0.10e1`
  - 他の浮動小数：`2.0`、`-1.0`、`0.5`
  - 大きな整数：`9007199254740993`（倍精度で表せない整数）
  - 配列・オブジェクト：`[1,0]`、`[]`、`{"id":1}`
  - 数値に見える文字列：`"1.0"`、`" 1"`、`"true"`、`"00"`

要求ごとに次の項目を照合した。

- 監査がちょうど1行増えること
- 保存行の全列・保存型が要求の前後で変わらないこと
- 応答コードと `details`（エージェント・サービスは `{}`、人間は `invalid_arguments`、文字列は `not_found` で `{"plugin_id": 値}`）
- `status`、`ok=false`、`confirmed=false`
- `plugin_id` の型と値（bool／int／float を再帰的に区別し、`-0.0` は符号まで照合）
- SQLite の `json_type`
- `row_ref` キーがないこと
- 引数の SHA-256（下の留意1の綴りで計算）
- トークンが本文にないこと

結果は **946項目すべて成功**、通信0回だった。最後に元の行参照とトークンで `Saved-E` を解除できた。同じプローブを起点ビルドで実行しても946項目すべて成功した。

同じ登録簿での実測（正規プレビュー・確定を除く84件）：

| 検索 | 実測 |
|---|---|
| `IN (1,0)`、型・値別 | `real`/1.0 12件（`1e0`・`0.10e1`）、`real`/0.0 6件（`-0.0`）。計18件 |
| `IN (1,0)` ＋ `json_type='integer'` | 0件 |
| `IN ('1','0')` | 0件（`"1.0"`・`" 1"`・`"00"`・`"true"` はどれもヒットしない） |
| `=-1` | `real`/-1.0 6件。整数型を併用すると0件 |
| 型別 | `real` 36、`integer` 6、`array` 12、`object` 6、`text` 24 |
| 状態別（解除監査全体） | `confirmation_required` 1、`permission_denied` 56、`validation_failed` 20、`not_found` 8、`success` 1 |

数値条件は、綴りが違っても値が0・1の浮動小数（`-0.0` を含む）にヒットする。文字列条件 `IN ('1','0')` は完全一致の文字列以外を拾わない。結果文書の「数値条件は浮動小数にも一致し、整数を数えるには `json_type='integer'` を併用する」という一般化は、実装者が試した範囲の外でも成り立っていた。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを、変異ごとに別ディレクトリ `mut-m{1,2,3,4}` へ複製した。`store.rs` の `audit` で `plugin_id` を取り出した直後に1か所だけ変換を挿入し、**変異ごとに別のビルド先**でビルドした（第27バッチ留意3）。

office-mcp の SHA-256（先頭16桁）は次の5つで、すべて異なることを確認してから実行した。

- 最終 `90b937bfa781e27a`
- M1 `e1468f60d2f20b42`
- M2 `7e414e9c5863761e`
- M3 `f2e6e817c5d001ec`
- M4 `94776bd4e8c7b07e`

| 変異 | 内容 | 新規 `audit_float_string_ids` | 既存の監査9件（bool_int・combined・denied・empty・negative・non_string・numeric・readable・unreadable） | 集計段だけ（要求ごとの `plugin_id` 照合を外した複製） | 独自プローブ |
|---|---|---|---|---|---|
| M1 | 浮動小数 `0.0`／`1.0` を整数として記録する | **失敗**（`plugin_id` 照合、`1`） | 9件とも成功 | **失敗**（`IN (1,0)` に `integer` 12件） | **失敗**（51項目） |
| M2 | 文字列 `"1"`／`"0"` を整数として記録する | **失敗**（`plugin_id` 照合、`1`） | 9件とも成功 | **失敗**（`IN (1,0)` に `integer` 12件） | 成功（対象の入力なし） |
| M3 | 要素1個の配列を要素そのものとして記録する | **失敗**（`plugin_id` 照合、`true`） | 9件とも成功 | **失敗**（`IN (1,0)` に `true` 12件） | 成功（対象の入力なし） |
| M4 | 整数 `-1` を `null` として記録する | **失敗**（`plugin_id` 照合、`null`） | 9件とも成功 | 成功（検出せず） | 成功（対象の入力なし） |

4変異とも、既存の試験では検出できず、新規シナリオだけが検出した（失敗箇所はいずれも `check_edge_selector` の `plugin_id` 照合、356行）。新規試験は検証力を実際に増やしている。後段の SQL 集計の検証も、M1〜M3 は単独で検出できる。M4 は、`-1` がどの検索条件にも入らないため集計段では検出されず、要求ごとの照合だけが捕まえる（留意2）。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**
  - 対応表で、文字列の例に `"1"`・`"0"`、整数の行に `-1`、浮動小数の例に `0.0`・`1.0`・`42.0`、配列の例に `[true]` が加わった。
  - 太字の一般化した注意（真偽値は `1`・`0` として返る、`42.0` は `42` に一致する、整数限定は `json_type='integer'` を併用）は変わっていない。追記した検索例（36件、浮動小数各6件、文字列各0件、整数限定12件、`IN ('1','0')` で文字列各6件）は、この注意と矛盾しない。第29バッチ・第28バッチの例も残されている。
  - リンク先の `PLUGIN_AUDIT_FLOAT_STRING.md#数値条件と文字列条件`・`PLUGIN_AUDIT_BOOL_INT.md#数値条件とjson型`・`PLUGIN_AUDIT_ID_TYPES.md#整数42を数える` は実在する見出しである。
- **`PLUGIN_AUDIT_FLOAT_STRING.md`**　次の内容がそろっている。
  - 主体別の応答と件数の表（24・24・20・4）
  - 74件・75件の内訳
  - 型・値別の検索表と、それを再現する SQL（本判定で全行一致）
  - 回帰と固定出力
  - 再実行手順。製品用とサービス用の `TMPDIR` を /tank 上に別々に作り、製品のビルド・試験・プローブを製品用 `TMPDIR` で始める。`check_tmpdir` で Python の選択先が `TMPDIR` かつ /tank 配下であることを検査する。本判定で関数を文書から切り出して実行し、/tank 上では成功し、`TMPDIR=/tmp` では失敗（終了コード1）することを確認した。
  - サービスは製品試験・プローブの後に単独で実行する手順

  指示書の作業内容3・4を満たしている。リンク先のファイルはすべて実在する。手順が使う `rg`・`sqlite3`・`strace` も、このマシンに入っている。
- **`WORKLOG.md`**　第30バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。
  - 引き継ぎには、指示書が列挙した従来分がすべて含まれる：TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3。
  - 製品・サービスの一時領域と単独実行の手順、Python の選択先も記載されている。
  - 独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **数値の綴りは監査に残り、引数の SHA-256 もその綴りで計算される**　`office-core` が serde_json の `arbitrary_precision` を有効にしており、ワークスペース全体で数値の綴りが保たれる。`1e0` は監査本文に `1e+0`、`0.10e1` は `0.10e+1` として残り、`arguments.sha256` は `{"plugin_id":1e+0}` の SHA-256（`7e40…0789`）に一致した。`1.0` に正規化した綴りのハッシュとは一致しない。SQLite の `json_type` は `real`、`json_extract` は 1.0 で、検索結果は綴りに左右されない。第30バッチ以前からの製品挙動で、起点ビルドも同じである。ただし、監査のハッシュを外部で標準的な JSON 直列化から再計算して照合する運用では、指数表記の入力が一致しない。後続で文書に一言加える価値がある。
2. **集計段の検証は `-1` の変化を捉えない**　変異 M4（`-1` を `null` として記録）は、新規シナリオの要求ごとの照合では検出されたが、後段の SQL 集計だけでは検出されない。`-1` を数える条件がないためで、現状の試験の検証力に不足はない。
3. **製品試験の再実行（チェッカー側の経緯）**　本判定の最初の製品試験（15:39開始）の途中で、背景タスクの完了通知が実際の状態と食い違い、私は実行が外部から止められたと誤認した。そのまま2本目を起動して2本が並行したため、両方を止めた。部分ログは `aborted1/`・`aborted2/` に退避してあり、止める前に出ていた結果に失敗はない。その後、1本だけを 15:42:24 から最後まで実行し直した。上の表の製品試験の値はこの1本のものである。並行していた時間帯は、サービス回帰とは重なっていない。
4. **再実行手順の冒頭の `set -eo pipefail`**　対話シェルに貼り付けると、途中のコマンド（例：`cmp` の不一致）が失敗した時点でシェル自体が終了する。スクリプトとして保存して実行するか、サブシェルで囲む旨を添えると扱いやすい。手順の正しさには影響しない。
5. **共有マシンの負荷**　製品試験の開始時の load average は 13.57、サービス回帰の開始時は 9.06（8コア）で、他のセッションも動いていた。その中でも、製品の締切場面（第26バッチ留意2）は最後まで通した1本で、サービスの18秒締切場面は1回目で、それぞれ成功した。共有 `/tmp`（tmpfs 31 GB）の使用率は71%で、本判定の製品・サービスの一時ファイルは `/tmp` に作られていない（`/tmp` 直下の `office-mcp*` は0件）。
6. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker30/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe30.py` | `41c334170ce39c61fbe3b530dc194c5749f5e8598c8fe3a16bfa23ffcab108c4` | 14入力×6要求の監査照合（生の JSON 綴りで送信）、`IN (1,0)`／`IN ('1','0')`／`=-1` の型別・整数限定集計、状態別件数、正規解除 |
| `probe/compare30.py` | `cb68e9be4df2a8137024d255cbb05f774138647193f82a1afd5e40d158b3efca` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較 |
| `m1.diff` | `4cb2db7fe69441f719a494ea340fd4618fed7fc6af92dd0a954f099bb5e87fe8` | 変異 M1 |
| `m2.diff` | `ab4a9872c1aa7aa52342e9569dbae46a9c6636534e0c5cd5b9dbec906fbbb1b2` | 変異 M2 |
| `m3.diff` | `6ff48d417023044919e5441cb584686d3c69b50094ed17c4121af9f5001b4494` | 変異 M3 |
| `m4.diff` | `bc1c531b922e0663a5fdbe370feb11fd84a7c0fd6b1192c4ec3288fdacb6b251` | 変異 M4 |

ログと DB は次のとおり。

- **製品・ビルド**：`fetch.log`・`build.log`・`clippy.log`・`fmt.out`・`product.sh`・`test.log`・`test.start`・`test.time`・`test.exit`・`product.trace`・`registry.json`（中断分は `aborted1/`・`aborted2/`）
- **独自プローブ・比較**：`probe30.log`・`probe30-base.log`・`probe30.trace`・`compare{1,2,3}.log`・`compare{1,2,3}.trace`
- **再集計**：`dbs/ids/`、文書から切り出した `doc.sql`・`check_tmpdir.sh`
- **DB**：プローブの `keep/.office-plugin-registry.sqlite3`
- **変異**：`m{1,2,3,4}.build.log`、`m{1,2,3,4}-<シナリオ>.log`、`probe30-m{1,2,3,4}.log`、集計段だけの検証 `tests-noid/`・`noid-{build,m1,m2,m3,m4}.log`
- **サービス**：`service.sh`・`service.start`・`service.log`・`service.trace`・`service.time`・`service.exit`
