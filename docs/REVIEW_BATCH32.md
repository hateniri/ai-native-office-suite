# 第32バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）

## 対象と検証環境

- 起点は第31バッチの判定記録 `73caffd`。対象は指示書 `89c1b80`、実装 `c2422f1`、push 記録 `4aa7308`（HEAD）。
- `git archive HEAD` を `target/checker32/src` に展開して検証した。
- Cargo ホームは実装者と別の `target/checker32/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は最初から `target/checker32/tmp`（/tank 上、zfs）とした。サービス用は別の `target/checker32/service-tmp`。
- ビルド先は用途ごとに分けた。ビルドは `target/checker32/build`、Clippy は `target/checker32/clippy`、変異は `target/checker32/mutbuild-{m5,m7,m9,m10,m10b,m10c}`。
- 起点比較には、第31バッチのチェッカーが作った `target/checker31/build` の製品（SHA-256 先頭16桁 `b1a38a9f69e05b1e`）を使った。実装者の作業ツリーのビルド成果物（`target/batch32-check.*`）は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI は 3.46.1。

参照：[バッチ指示書](BATCH32_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第32バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第31バッチ判定](REVIEW_BATCH31.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `73caffd..4aa7308` は3コミット、6ファイル（追加189行・削除22行）。内訳は `docs/BATCH32_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（`check_number_requests` への切り出し、空白・キー順違いの送信形式 `spaced_number_args`、綴り別集計 `check_spelling_counts`、新規シナリオ `audit_serialized_numbers`）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_SPELLING.md`、`docs/PLUGIN_ROW_AUDIT.md`、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0行で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で、`strace -f` の計測下に `cargo test --locked --workspace` を実行した（18:50:56–19:01:43 UTC、経過646.96秒、終了コード0）。**209件成功**・失敗0・無視0。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **104**（534.17秒）、office-pdf 12、office-web 11。新規の `plugin_row_audit_groups_serialized_exponents_and_distinguishes_negative_zero` を含む監査12件と、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。既存208件＋新規1件で、自己申告と一致する。開始時の load average は 15.68（8コア、共有マシン。判定開始時点は 44.41）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**（トレースの残りは SIGCHLD・SIGUSR1・SIGKILL による終了の行だけ）。独自プローブと起点比較3回も同じ計測で0回だった。 |
| サービス回帰 | 製品試験・独自プローブ・変異・起点比較のすべての終了後、自分の他の処理が残っていないことを確かめてから単独で実行した（19:23:17–19:34:25 UTC）。`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker32/service-tmp`（`df -PT` で zfs を確認）。第18バッチの venv（`target/batch18/venv/bin/python`）で `tempfile.gettempdir()` を確認し、同じ値だった。`services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行し、`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にはチェッカービルドの製品を使った。結果は1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップは0。unittest 661.529秒、strace 込み経過667.47秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage` も成功した。開始時の load average は 11.74。 |
| 通信（サービス） | 子プロセス込みの `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て（`EINPROGRESS`）。`bind` 22回は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。ループバックと nscd 以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で、展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、第31バッチのチェッカー出力 `target/checker31/registry.json` の3つと全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点（`checker31/build`）と最終の両バイナリに同じ6要求を送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。応答は JSON-RPC の `id` で並べてから比較した。6応答は両版とも計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致した。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、どちらも `4aa73089a3d72ae3a6f08d2be37e9d64dfb64a95`。判定開始時と終了時の作業ツリーはクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`89c1b80..c2422f1`）と、push 記録コミット `4aa7308` の存在とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

第31バッチの `audit_number_spellings` の本体を `check_number_requests(h, cases, wire_formats)` に切り出し、新規シナリオ `audit_serialized_numbers` と共用している。

1. 新規シナリオの入力は7つ（`1E0`・`1e0`・`1.0`・`-0`・`-0.0`・`0.0`・`1e400`）。送信形式は2つある。`number_args` はコンパクトで、確定時はトークンが先。`spaced_number_args` は空白とタブを入れ、確定時は `plugin_id` が先。7入力×3主体×（プレビュー・トークン付き確定）×2形式で **84要求**。
2. 要求ごとに `check_rejected_audit` で次を照合する。
   - 監査1行
   - 応答コードと `details`
   - `plugin_id` の JSON 直列化
   - `row_ref` の省略
   - 引数ハッシュ。期待値はキー整列・コンパクトな `number_args(stored, …)` から計算するので、空白形式の送信でもコンパクト形のハッシュになることを要求する。
   - トークンが本文にないこと
   
   さらに、`parse_float=str, parse_int=str` で読み直した綴りの一致と、保存行の不変を照合する。`1e400` は Python で `inf` になるため、正規化ハッシュとの不一致照合だけを外している（`math.isfinite`）。
3. 集計の照合は2段ある。
   - `check_spelling_counts`：`entry -> '$.plugin_id'` と `json_type` の組で数える。6群、`1e+0` 24件・`-0`（integer）12件・`1e+400` 12件など。
   - `check_id_counts("IN (1,0)")`：integer 0 が12件、real 0.0 が24件、real 1.0 が36件。整数限定は {0: 12}。
   
   加えて、`-0` と `1e+400` の `json_extract` 値が `0` と `inf` であることを固定する。
4. 第31バッチの `audit_number_spellings` にも同じ綴り別集計（7群各6件）が加わった。`= -1` の集計は `check_number_requests` の外に移ったが、内容は同じである。

指示書の作業内容2・3を満たしている。

### 再集計（独自）

結果文書の再実行手順から、Python 断片と4つの SQL を機械的に切り出して使った。断片は、製品パスだけをチェッカービルドに置き換えて実行し、新しい登録簿 `target/checker32/dbs/{ids,serialized-ids}/` を作った。SQL は `sqlite3 -readonly` で実行した。

- 第31バッチ分（`ids`）
  - 負のIDの SQL は `12|6|6`。
  - 綴り別 SQL は7群各6件。
- 第32バッチ分（`serialized-ids`）
  - 綴り別 SQL は6群で、`-0|integer|12`、`-0.0|real|12`、`0.0|real|12`、`1.0|real|12`、`1e+0|real|24`、`1e+400|real|12`。
  - 数値条件 SQL は `72|12|12`。
  - `-0`／`1e+400` の SQL は `-0|integer|0|12` と `1e+400|real|Inf|12`。
  
  いずれも結果文書と一致した。
- 解除監査は **86件**（`confirmation_required` 1、`permission_denied` 56、`validation_failed` 28、`success` 1）。全監査は **87件**。文書・WORKLOG と一致した。
- 拒否監査を綴りとハッシュで分けると、`1e+0` は24件が2種類のハッシュ（各12件）に分かれた。プレビュー側は `7e40…0789` で、`1E0` と `1e0` が同一である。`-0` のプレビューは `4a3881df…c5b9`、`1e+400` は `83d4a1f6…ced2b4` だった。どちらも `{"plugin_id":<記録上の綴り>}` から独自に計算した SHA-256 と一致し、文書の値とも一致する。
- Python の SQLite 取得値で、`-0.0` は符号付き（copysign −1）、`0.0` と整数 `-0` は正だった。文書の「`-0.0` の符号はPythonのSQLite取得値でも確認」と一致する。

### 独自プローブ（`probe32.py`）

第31バッチの自分のプローブを土台にした。実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを使い、要求行全体を自前で JSON 原文として書いている。入力は、実装者の第31・32バッチの入力（`1E0`・`1e0`・`0.10e1`・`1.0`・`-0`・`-0.0`・`0.0`・`-1`・`-1.0`・`1e400`）と重ならない10通りを選んだ。

- `1E+0`、`1.0E0`
- `-0E0`、`-0e-0`
- `0`（正の整数ゼロ）
- `-1e400`、`2E400`
- `1e-400`（アンダーフロー）
- `-9223372036854775808`（i64 最小）、`9223372036854775808`（2^63）

送り方は4通りで、プレビュー（コンパクト）、プレビュー（空白・タブ）、確定（トークンが先）、確定（`plugin_id` が先、カンマ前後に空白）。3主体×4通り×10入力で **120要求**。

要求ごとに次の項目を照合した。

- 監査がちょうど1行増えること、保存行の全列・保存型が不変であること
- 応答コードと `details`、`status`・`ok=false`・`confirmed=false`
- `plugin_id` の型と値（int／float を区別し、ゼロは符号まで）と、SQLite の `json_type`
- 記録上の綴り（事前予測と照合）
- 引数ハッシュ：キー整列・コンパクトな原文に記録上の綴りを入れたものと一致し、Python 標準の直列化とは一致しないこと
- `row_ref` の省略、`arguments` が `sha256` だけであること、トークンが本文にないこと
- `1E+0` のプレビューのハッシュが結果文書の `7e40…0789` と同じであること
- `±Inf`（`-1e400`・`2E400`）と負のゼロ（`-0E0`・`-0e-0`）について、SQLite の `json_extract` の値と符号

結果は **1,590項目すべて成功**、通信0回だった。起点ビルド（`checker31/build`）でも1,590項目すべて成功した。最後に元の行参照とトークンで隔離行を解除できた。

最初の実行では、私の予測のうち `9223372036854775808` の `json_type` だけが外れた（`real` と予測し、実測は `integer`。13項目失敗）。予測を観測値に直して再実行した結果が上の数値である（留意3）。

| 送信 | 記録 | `json_type` | `json_extract` |
|---|---|---|---|
| `1E+0`・`1.0E0` | `1e+0`・`1.0e+0` | `real` | 1.0 |
| `-0E0`・`-0e-0` | `-0e+0`・`-0e-0` | `real` | -0.0 |
| `0` | `0` | `integer` | 0 |
| `-1e400`・`2E400` | `-1e+400`・`2e+400` | `real` | `-Inf`・`Inf` |
| `1e-400` | `1e-400` | `real` | 0.0 |
| `-9223372036854775808` | 同じ | `integer` | 同じ整数 |
| `9223372036854775808` | 同じ | `integer` | `9.22337203685478e+18`（real） |

集計は次のとおりだった。

- `IN (1,0)` は integer 0 が12件、real 0 が36件（`-0E0`・`-0e-0`・`1e-400`）、real 1.0 が24件。整数限定は `0` の12件だけ。
- 綴り別は10群各12件。`1E+0` は実装者の `1E0`・`1e0` と同じ `1e+0` に集計される。
- 解除監査全体は `confirmation_required` 1、`permission_denied` 80、`validation_failed` 40、`success` 1。登録を含む全体は123件。

文書の「指数記号は小文字の `e` になり、省略された指数の符号は `+` で補われる」「キーを整列し、空白を除いて直列化した全体から計算する」は、実装者が試した範囲の外（`1E+0`、`1.0E0`、`-0E0`、`2E400`、`-0e-0` のように明示された負の指数）でも成り立っていた。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに別ディレクトリ `mut-*` へ複製した。`store.rs` の `audit` で `plugin_id` を取り出した直後に1か所だけ変換を挿入し（`mkmut.py`）、**変異ごとに別のビルド先**でビルドした（第27バッチ留意3）。M5・M7 は第31バッチ判定と同じ意図の変換を今回あらためて書いたもので、M5 は有限でない値を変えないよう `as_f64` の結果が無い場合に元の値を返す。M9・M10c は今回の新規入力（`-0`、`1e400`）に向けて追加した。

office-mcp の SHA-256（先頭16桁）は次の7つで、すべて異なることを確認してから実行した。

- 最終 `57073e46f1e94c33`
- M5 `52927d7ce099c4d2`
- M7 `e11808828fa461e7`
- M9 `7d177272f91b0417`
- M10 `c4c5987ffc490d14`
- M10b `e9f5286a4a605d43`
- M10c `1474c0c7e7711d2e`

表の「集計だけ」は、実装者の試験の複製（`tests-noid/`）を使った列である。要求ごとの `plugin_id` 照合（`check_rejected_audit` の345行）と綴りの照合（516行）の2行だけを外し、引数ハッシュ・保存行・集計の検証は残している。変異なしの最終ビルドでは、この複製の両シナリオが成功することを確認した。

| 変異 | 内容 | `audit_number_spellings` | `audit_serialized_numbers` | 他の監査10件 | 集計だけ（31／32シナリオ） | 独自プローブ |
|---|---|---|---|---|---|---|
| M5 | 浮動小数の `plugin_id` を f64 に読み直して記録する（綴りの正規化） | **失敗**（516行、`('1e0','1.0')`） | **失敗**（516行、`('1E0','1.0')`） | 10件とも成功 | **失敗**／**失敗**（いずれも `check_spelling_counts`。31側は `1.0` が18件、32側は `1.0` が36件で `1e+0` 群が消失） | **失敗**（122項目） |
| M7 | 浮動小数のゼロを `0.0` として記録する（`-0.0` の符号落ち） | **失敗**（345行） | **失敗**（345行） | 10件とも成功 | **失敗**／**失敗**（`check_spelling_counts`。`0.0` が12件／24件で `-0.0` 群が消失） | **失敗**（122項目） |
| M9 | 整数ゼロを `0` として記録する（整数 `-0` の符号落ち） | 成功（入力なし） | **失敗**（516行、`('-0','0')`） | 10件とも成功 | 成功／**失敗**（`check_spelling_counts`。`-0` 群が `0` 群に） | 成功（整数 `-0` の入力なし） |
| M10 | `is_f64` かつ `as_f64` が無い値を `null` にする | 成功 | 成功 | 10件とも成功 | 成功／成功 | 成功 |
| M10b | `is_f64` かつ非有限の値を `null` にする | 成功 | 成功 | 10件とも成功 | 成功／成功 | 成功 |
| M10c | i64・u64・有限 f64 のいずれでもない数値（`1e+400`）を `null` にする | 成功（入力なし） | **失敗**（345行、`plugin_id` が `None`） | 10件とも成功 | 成功／**失敗**（`check_spelling_counts`。`null` 群12件が出現し `1e+400` 群が消失） | **失敗**（`null` の綴りでハッシュ照合の組み立てが例外終了） |

M10・M10b は、どの試験でも検出されない等価変異だった。原因は、依存の serde_json 1.0.154 が `arbitrary_precision` で `is_f64` を「小数点か指数を含み、かつ f64 として有限」と定義していることである（`number.rs` 121–123行）。このため `1e+400` には `is_f64` が偽となり、変換が働かない。M10 は製品の振る舞いを変えないので、試験の弱さを示すものではない。M10c で非有限値を実際に変えると、新規シナリオは要求ごとの照合でも綴り別集計でも検出した（留意1）。

指示書の作業内容2で求めた「M5・M7 が綴り別集計でも検出できること」は、実装者の記録（第31バッチの M5・M7 バイナリで集計単独を確認）とは独立に、新たに書いてビルドした変異で再現した。第31・32の両シナリオで、要求ごとの照合を外しても `check_spelling_counts` が検出した。第31バッチ判定の留意2（集計段は値の変わらない変換を捉えない）は解消している。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**
  - 第31バッチの段落は「監査本文に残るのは、製品がJSONに直列化した後の綴りである」と書き直された。指数記号の小文字化、指数符号の補完、`1E0` と `1e0` が同じ `1e+0` になること、キー整列・空白除去後の直列化からハッシュを計算することが明記されている。「送った綴りがそのまま残る」とは読めない表現で、第31バッチ判定の留意1と作業内容1を満たす。本判定のプローブ（`1E+0`、`1.0E0`、`-0E0`、`2E400`）とも矛盾しない。
  - `-0` と `1e400` の段落が加わった。記載の件数（整数限定の `IN (1,0)` に12件、`1e+400` が12件）、型、`Inf`、保存行の不変、M5・M7 を集計だけで検出したことは、本判定の再集計・変異の結果と一致する。
  - リンク先の `PLUGIN_AUDIT_SPELLING.md#第32バッチの実測`・`#綴り別の集計と変異` は実在する見出しである。
- **`PLUGIN_AUDIT_SPELLING.md`**
  - 冒頭を直列化後の綴りの説明に改め、`## 第32バッチの実測` を追加した。そこには6綴りの表、ハッシュ3値、84要求の内訳、86件・87件、綴り別集計と変異、自己検証、再実行手順（`ids` と `serialized-ids` の2つの登録簿）がある。本判定で表・ハッシュ・件数・SQL 出力はすべて一致した。
  - 変異の記録では、使ったバイナリが第31バッチのチェッカーのもの（先頭16桁 `b1a38a9f…`・`538d8fd0…`・`0babe24e…`）であることを、リンク付きで明示している。
  - 作業内容4を満たしている。
- **`WORKLOG.md`**　第32バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。
  - 引き継ぎには、指示書が列挙した従来分がすべて含まれる：TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3。
  - 製品・サービスの一時領域、単独実行、Python の選択先も記載されている。
  - 独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **非有限の数値は serde_json 上で `f64` ではない**　`arbitrary_precision` の下では、`1e+400` は `is_f64`・`is_i64`・`is_u64` のいずれも偽である。監査は値を変えずに原文の綴りで記録するため、現状の製品挙動は正しい。ただし、今後 `plugin_id` などを `is_f64()`／`as_f64()` で分岐する変更を入れると、`1e400` 系の入力が想定外の分岐に入る。変異を設計する際も、`is_f64` を条件にした変換は非有限値に対して等価変異になる（本判定の M10・M10b）。現在の試験は、実際に値を変える変異（M10c）を検出できる。
2. **変異の出どころ**　実装者の変異確認は、第31バッチのチェッカーがビルドした M5・M7 のバイナリを再利用したものである。ハッシュは文書に記録されており、ビルド先も分かれているため、第27バッチ留意3には反しない。本判定では変異を新たに書き直し、別のビルド先で作って同じ結論を得た。
3. **i64 を超える整数**　`9223372036854775808`（2^63）は監査に原文で残る。SQLite では `json_type` が `integer` なのに、`json_extract` は `9.22337203685478e+18` の real を返す。そのため、運用文書の「`json_type='integer'` を併用した整数限定の検索」では、i64 の範囲外の整数が real の値として比較される。`1e-400` は real の 0.0 になり、`IN (1,0)` に数えられる。どちらも綴り別集計では別の群として区別できる。今回の指示の範囲外で、文書の誤りでもない。運用文書へ追記するかどうかは後続での検討事項とする。
4. **展開ツリー内の `target/`**　製品試験の一部が `--target-dir` なしで `cargo run`／`cargo build` を呼ぶため、`src/target`（412 MB）が作られた。第29〜31バッチと同じで、従来からの挙動である。
5. **共有マシンの負荷**　判定開始時の load average は 44.41 で、製品試験の開始時は 15.68、サービス回帰の開始時は 11.74（8コア）だった。製品の締切場面とサービスの18秒締切場面は、いずれも1回目で成功した。共有 `/tmp`（tmpfs 31 GB）の使用率は76%で、本判定の一時ファイルは `/tmp` に作られていない（`/tmp` 直下の `office-mcp*` は0件）。
6. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker32/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe32.py` | `ca5a855e720e2a269c0a2f67f9ab790c56130d641a8df745826fcd9f8358b22c` | 10入力×4送り方×3主体の監査照合（生の JSON 原文で送信）、綴り・ハッシュ・型・`±Inf`・ゼロの符号、`IN (1,0)`・綴り別・状態別の件数、正規解除 |
| `probe/compare32.py` | `3668c099bee14aa6ff1bfc42e51e897f287b2b5787feab0e9563287f87dd3345` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較（第31バッチの `compare31.py` と同一内容） |
| `mkmut.py` | `98ffa1d3ec76b571a163e8e209ce958633c32fe6053d7e1ef179c430530237ea` | 変異ツリーの生成 |
| `m5.diff` | `2091bbe377d23059951b617211bb39ccbf87b691a59039568230251702d9bcfa` | 変異 M5 |
| `m7.diff` | `005ec43b040b570900bcdc80839d9f13202f8403bca36de480b593f824dfa6b4` | 変異 M7 |
| `m9.diff` | `9aabdf87f84ad4659443145550f586228c2d4c07419caf15b35695c4dd1a3100` | 変異 M9 |
| `m10.diff` | `417825a1028677de219866d4680b0dcb834b341b164756c267c0624a2b84e90e` | 変異 M10（等価） |
| `m10b.diff` | `cdf6d86a34278aa846740dfc341ae4cf539aacbfb7fd7e7ee4742165132f8e35` | 変異 M10b（等価） |
| `m10c.diff` | `7ba1ad57bf9a012afc704740f29cb70db14e51ed49f914b664522eb4ba963ba5` | 変異 M10c |
| `mutrun.sh` | `7512a56d49313e8c60af502c7330558404f74f25c3238381285c38ef2930eca7` | 変異ごとの監査12シナリオ・集計だけの2シナリオ・独自プローブの実行 |
| `doc_ids.py` | `f6d48816c3b5dfe84fbca5497dcd8f737bd00a246b9217a1cc9a26206c2b9116` | 結果文書の再実行断片（製品パスだけ置換） |

ログと DB は次のとおり。

- **製品・ビルド**：`fetch.log`・`build.log`・`clippy.log`・`fmt.out`・`product.sh`・`test.log`・`test.start`・`test.time`・`test.exit`・`product.trace`・`registry.json`
- **独自プローブ・比較**：`probe32.log`・`probe32-base.log`・`probe32.trace`・`compare{1,2,3}.log`・`compare{1,2,3}.trace`
- **再集計**：`dbs/ids/`・`dbs/serialized-ids/`、文書から切り出した `doc{1,2,3,4}.sql`
- **DB**：プローブの `keep/.office-plugin-registry.sqlite3`
- **変異**：`m{5,7,9,10,10b,10c}.build.log`、`m{5,7,9,10,10b,10c}.summary`、`<変異>-<シナリオ>.log`、`probe32-<変異>.log`、集計だけの検証 `tests-noid/`・`noid-<変異または final>-<シナリオ>.log`
- **サービス**：`service.sh`・`service.start`・`service.log`・`service.trace`・`service.time`・`service.exit`
