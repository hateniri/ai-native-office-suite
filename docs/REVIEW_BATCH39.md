# 第39バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-01）

## 対象と検証環境

- 起点は第38バッチの判定記録 `790666b`。対象は指示書 `dfa65b7`、実装 `16ee673`、push 記録 `decb32c`（HEAD）。
- `git archive decb32c` を `target/checker39/src` に、`git archive 790666b` を `target/checker39/base-src` に展開して検証した。`diff -r` の差分は `WORKLOG.md`、`plugin_row_stdio.py`、`stdio.rs`、両文書、指示書だけで、製品コードは同一だった。
- Cargo ホームは実装者とも過去のチェッカーとも別の `target/checker39/cargo`。`cargo fetch --locked` で取得し（終了コード0、起点と Cargo.lock は同一）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の `TMPDIR` は最初から `target/checker39/tmp`、サービス用は別の `target/checker39/service-tmp`（どちらも `df -PT` で /tank の zfs）。本判定の一時ファイルは `/tmp` に作っていない。
- ビルド先は用途ごとに分けた。
  - 最終製品：`target/checker39/build`（office-mcp の SHA-256 先頭16桁 `0023a07a1799871a`）
  - 起点製品：`base-src` から自分で再ビルドした `target/checker39/base-build`（`77671c96cc9a1405`。製品コードは同一で、差はデバッグ情報に入るソースのパスによる）
  - Clippy：`target/checker39/clippy`
  - 変異：`target/checker39/mutbuild-{m35,m36,m37}`
- 実装者の `target/batch39-check.*` のビルド・製品・スクリプトは使っていない。自己申告の確認のために、同ディレクトリの保存ログ（`timeline`、`product-*.log`、`interrupted-plain/`、`service-*.log`、各トレース）を読んだだけである。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite は CLI 3.46.1。
- 重い工程は初回から直列に実行した。順序は、ビルド・書式・起点ビルド・Clippy（17:35:28–17:38:28 UTC）→ 製品回帰 seccomp あり → 同なし → 固定出力・起点比較・独自プローブ・実装者シナリオ（18:29:16–18:31:49）→ 変異（18:31:49–18:46:52）→ 文書の再実行（18:47:13–18:49:03）→ サービス回帰 seccomp なし → 同あり（18:49:49–19:14:57）である。各工程は前の工程の終了を待って開始した。

参照：[バッチ指示書](BATCH39_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第39バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第38バッチ判定](REVIEW_BATCH38.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `790666b..decb32c` は3コミット、6ファイル（追加195行・削除42行）。<br>`dfa65b7` は `docs/BATCH39_INSTRUCTIONS.md` だけの単独コミット（23行）。<br>`16ee673` は `plugin_row_stdio.py`（シナリオ1件、17行）、`stdio.rs`（試験入口1件、5行）、`docs/PLUGIN_AUDIT_SPELLING.md`、`docs/PLUGIN_ROW_AUDIT.md`、`WORKLOG.md`。`decb32c` は `WORKLOG.md` だけ（4行）。<br>`crates/*/src`、各 `Cargo.toml`／`Cargo.lock`、`tests/`（fixtures）、`docs/schemas`、`services/` の差分は0行。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（新規のビルド先で全体をビルド、終了コード0）。起点の再ビルドも成功。 |
| 製品試験 | `RUST_TEST_THREADS=1` で `cargo test --locked --workspace --target-dir target/checker39/build` を実行した。<br>seccomp あり（`strace -f --seccomp-bpf`、17:38:34–18:02:51 UTC、開始時 load average 8.30、1,456.12秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（`strace -f`、18:02:51–18:28:57 UTC、1,566.65秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功し、再実行は不要だった。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **115**、office-pdf 12、office-web 11。<br>新規の `plugin_row_audit_preserves_leading_zeros_in_exponents` と、締切試験 `composite_expires_parent_and_envelope_together`、`finalize_rechecks_external_changes_and_deadline_at_publication`、`workflow_terminals_and_supported_graphs` は両回で成功した。`plugin_row_audit_` の試験は23件。既存219件＋新規1件で、自己申告と一致する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両方式とも **0回**、名前なし行も両方式で0（seccomp あり1,382行、なし818行）。<br>独自プローブ（最終・起点）、起点比較（独自3回・実装者スクリプト1回）、実装者の新規シナリオ（最終・起点）、文書の登録簿の作り直し、変異の全実行もすべて seccomp なしの `strace -f` 下で `connect`・`bind` 0回、名前なし行0。<br>文書の SQL 18本の実行（`sqlite3` CLI）では `connect` 36回がすべて `/var/run/nscd/socket` 宛て（`ENOENT`）で、IP の接続・`bind`・名前なし行は0。 |
| サービス回帰 | 実施時期：製品試験・独自プローブ・変異・起点比較・文書の再実行のすべての終了後。開始時に本判定の `office-mcp`・cargo・rustc・プローブのプロセスが0件であることを確かめ、単独で実行した。<br>一時領域：`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker39/service-tmp`（zfs）。<br>Python：第18バッチの venv。`tempfile.gettempdir()` が上記と同じ値、`sys.executable` が `/tank/userdata/projects/ai-native-office-suite/target/batch18/venv/bin/python` を返すことを両回の開始時に確認した。<br>実行方法：展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests`。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` はチェッカーがビルドした製品。<br>seccomp なし（18:49:49–19:03:42 UTC、開始時 load average 7.77）：**Ran 39 tests、OK**。unittest 828.198秒、strace 込み831.79秒、終了コード0。<br>seccomp あり（19:03:42–19:14:57 UTC、開始時 load average 17.98）：**Ran 39 tests、OK**。unittest 672.538秒、strace 込み674.94秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップ0。 |
| 通信（サービス） | 子プロセス込みで両方式を計測し、両方式で同じ内訳だった。<br>名前付き `connect` 30回：IP は22回で、すべて `127.0.0.1` 宛て（`EINPROGRESS`）。Unix ソケットは `/var/run/nscd/socket` への8回で、すべて `ENOENT`。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回。<br>それ以外の宛先は0行、名前なし行0で、外部接続は **0回**。回数・宛先は実装者の記録（両方式とも 30・22・0）と一致する。 |
| 固定3ハッシュ | チェッカーがビルドした `office-inspect`（最終・起点とも）と、実 stdio の `file_read_meta`（最終・起点とも、独自比較スクリプト内で照合）で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも）。`office_get_capabilities` の結果に `plugin` を含むキーはない。<br>`office-mcp --print-registry` の出力は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>`cmp` で、展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同ファイル、自分で再ビルドした起点製品の出力、第38バッチのチェッカー出力と全バイト一致した。 |
| 起点との応答比較 | 独自スクリプト `compare39.py`（`select` で1バイトずつ読む同期実装）で、起点（`base-build`）と最終を3回比較した。`initialize` の応答を待ってから通知と残り5要求を送り、ID 2〜6 がすべてそろってから stdin を閉じる。閉じた後の追加出力0 B・終了コード0も確認した。<br>3回とも両版の6応答が計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で全バイト一致し、欠けは0回。<br>実装者の `compare_stdio.py` を同じ2バイナリで実行しても `6 replies, 34 tools, 3 fixture hashes, 33478 bytes` と同じ SHA-256 を出力した（終了コード0）。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、判定の開始時（17:35:17 UTC）・終了時（19:15:26 UTC）とも `decb32ccc6aa303229f7bce86ac891cd4b1a2d95`。作業ツリーは両時点とも `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`dfa65b7..16ee673`）とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り（作業内容1）

- `audit_exponent_leading_zero`：仮数 `9.223372036854775806` と `-9.223372036854775807` に `e+018`・`E+018`・`E018`・`e+18` を付けた8入力を、2送信形式（`number_args`・`spaced_number_args`）×3主体×（プレビュー・トークン付き確定）で計96要求送る。
- 要求ごとの照合は既存の `check_number_requests` で行う。対象は監査 ID の値と記録上の綴り、記録上の綴りから計算した引数ハッシュ、保存行、トークン不在。期待する記録上の綴りは、前3入力が `e+018`、最後の入力が `e+18`。指示書 (a) を固定している。
- 集計は次のとおり。
  - `check_exact_number_lookups` で `e+018` 綴りが36件、`e+18` 綴りが12件で、各群の JSON 型・SQL 型・値も照合する（指示書 (b)）。
  - `check_id_counts` で `= 9223372036854775808`・`= -9223372036854775808` がそれぞれ real 48件だけで、整数限定0件（指示書 (c)）。
- 新規シナリオを、自分で再ビルドした起点製品と最終製品でそれぞれ単独に実行し、両方とも成功した（自己申告「起点・今回とも全監査99行」と整合。登録簿の全監査は99行で、`confirmation_required` 1、`permission_denied` 64、`validation_failed` 32、`success` 1）。

### 独自プローブ（`probe39.py`）

構成は第38バッチのチェッカーと同じである。実装者のヘルパーは `Harness`・`session`・`request_json`・`request`・`view`・`stage`・`declaration` だけを使い、要求は生の JSON 原文で送った。記録上の綴りの予測、引数ハッシュ、監査の照合、SQL は独自に書いた。入力は指数部の先頭0に焦点を当てた14通りで、実装者の第31〜39バッチの入力とも、チェッカー16〜38の入力とも重ならない（作業ツリーと過去プローブを `grep` で確認した）。

| 送信 | 記録（予測どおり） | `json_type` | `json_extract` |
|---|---|---|---|
| `9.2233720368547758E0018` | `9.2233720368547758e+0018` | real | real 2^63 |
| `9.2233720368547758e+00000000018` | 同じ（先頭0が9個） | real | real 2^63 |
| `92233720368547758070e-0001` | 同じ（負の指数の先頭0） | real | real 2^63 |
| `922337203685477580.7E001` | `922337203685477580.7e+001` | real | real 2^63 |
| `9223372036854775807e00`（i64最大） | `9223372036854775807e+00` | real | real 2^63 |
| `9223372036854775807e+000`（i64最大） | 同じ | real | real 2^63 |
| `-9223372036854775808E-00`（i64最小） | `-9223372036854775808e-00` | real | real −2^63 |
| `-0.9223372036854775808e019` | `-0.9223372036854775808e+019` | real | real −2^63 |
| `-92233720368547758080E-001` | `-92233720368547758080e-001` | real | real −2^63 |
| `-9.223372036854775808e+0018` | 同じ | real | real −2^63 |
| `4.2E001`（対照） | `4.2e+001` | real | real 42.0 |
| `42e00`（対照） | `42e+00` | real | real 42.0 |
| `1E0400`（非有限） | `1e+0400` | real | real `Inf` |
| `-0E-0` | `-0e-0` | real | real −0.0 |

送り方は次の2通りで、どちらも実装者・過去チェッカーの形式と異なる。

- `plugin_id` を先に置き、コロン・カンマの前後に空白を入れる形。
- キー名の途中を `plugin_id`・`confirmation_token` とエスケープし、トークンを先に置く形。

3主体×2段×2形式で **168要求**。要求ごとに次を照合した。

- 応答コードと `details`、監査1行、file・tool・主体・状態・ok/confirmed。
- 記録の綴り（`parse_int/parse_float=str`）と `row_ref` 不在。
- 引数ハッシュ（記録上の綴りの整列済み形から独自に計算）。綴りが変わる場合は、送信綴りから計算したハッシュとの不一致。
- トークン不在、`json_type`・`typeof`・値と Python 型、保存行の全列・型の不変。

結果は最終製品で **2,186項目すべて成功**（通信0回）、自分で再ビルドした起点製品でも2,186項目すべて成功した。綴り・型・値の予測はすべて的中した。集計は次のとおり。

- 指数の先頭0は、正負の指数、指数0（`e+00`・`e+000`・`e-00`・`e-0`）、先頭0が9個の場合も含め、すべて保持された。先頭0を除いた綴り（例 `9.2233720368547758e+18`、`9223372036854775807e+0`、`-9223372036854775808e-0`）での完全一致検索は、13通り（重複を除いて11綴り）すべて **0件**。
- 指数記号の小文字化と正符号の補完は先頭0の有無によらず行われ、負符号（`e-0001`、`e-00`）はそのまま残る。送信したままの綴り（正規化で変わる10通り）での完全一致検索は各0件。
- `= 9223372036854775808` は最大側の6群が各12件で計72件、すべて real。整数限定 **0件**。`= 9223372036854775807` は **0件**。
- `= -9223372036854775808` は最小側の4群が各12件で計48件、すべて real。整数限定 **0件**。
- 対照の `= 42` は `4.2e+001`・`42e+00` の各12件だけ（整数限定0件）。
- 綴り指定では14群とも各12件で、各1群だけが返った。real の異なる綴りは14種類。`-0e-0` の `json_extract` は −0.0 だった。
- 全監査は171件で、解除監査は `confirmation_required` 1、`permission_denied` 112、`validation_failed` 56、`success` 1。トークン原文は0件。

### 文書の再実行（独自）

結果文書の再実行手順（`bash -n` で構文エラーなし）から Python 断片を機械的に切り出し、製品パスだけをチェッカーのビルドに置き換えて実行した（終了コード0、通信0回）。

- 新規の `exponent-leading-zero` を含む13登録簿ができた。
- 手順の SQL 実行断片（`registries` と `zip(..., strict=True)`）をそのまま実行し、文書中の SQL **18本**（自己申告「SQL全18本」と一致）を掲載順に `sqlite3 -readonly` で実行した。エラー出力は0 B。
- 第1〜17本は第38バッチのチェッカーが切り出したものと全バイト同一で、本判定の登録簿での出力は第38バッチのチェッカーの登録簿での出力と17本とも全行一致した。
- 第18本（先頭0）を `exponent-leading-zero` に実行すると、4行が結果文書の表と全列一致した（`e+018` 36件、`e+18` 12件、2^63・−2^63 への振り分け）。`WHERE` に `AND spelling='…'` を加えると、4綴りすべてで該当の1行だけになった。
- 同登録簿の全監査は99行、JSON 整数で ±境界に一致する行は0件。
- serde_json の数値判定の例（`audit_number_flags`）を起点の複製で実行し、出力4行が文書の表と一致した。

### 先頭0の文書記述（作業内容1）

- `PLUGIN_ROW_AUDIT.md`・`PLUGIN_AUDIT_SPELLING.md` の冒頭の正規化規則に「指数部の先頭0は保持される」が加わった。
- `PLUGIN_ROW_AUDIT.md` には、先頭0まで指定して検索すると同じ数値の要求を分けられるという段落（36件・12件、各48件）が加わった。`PLUGIN_AUDIT_SPELLING.md` には `### 指数部の先頭0` の表と SQL が加わった。
- 件数は本判定の再集計と一致した。独自プローブの結果（負の指数・指数0・多数の先頭0でも保持）は、この規則の記述と矛盾しない。

### 再実行手順の計測方式と直列化（作業内容2・3）

- 手順書のサービス回帰は `for mode in plain bpf` で seccomp なし・ありの順に単独実行する形に戻った。方式ごとに別トレースへ記録し、名前付き `connect`・`bind` と、`???(` で始まる名前なし行を別々に出力する。指示書の「名前付き connect・bind を両方式で数え、名前なし行は別に数える」どおりである。
- 本判定でも両方式でサービスを計測し、内訳が同一（30・22・0）であることを確認した。
- 手順書の冒頭に「初回から直列に、製品回帰2回、監査プローブ、起点との比較、文書の登録簿作成とSQL、サービス回帰2回の順」が明記された。`CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` が設定され、即時 EOF 観測は `OBSERVE_STDIO_EOF=1` のときだけ文書再実行の後・サービスの前に走るオプションになった。
- 実装者の `timeline` を読んだ。15:05:43 のビルドから 16:54:14 のサービス（seccomp あり）終了まで、各工程の START は直前の END の後で、重複は0件だった。順序は次のとおり。
  1. build → fmt → clippy
  2. product-bpf → product-plain（143で中断）→ product-plain 再実行
  3. focused → baseline-build → compat → replay
  4. service-plain → service-bpf
- 中断した seccomp なしの初回は、`interrupted-plain/product-plain.log` に `... ok` 132行、Cargo 集計なし（試験結果の行は82件分）で、トレースは `connect`・`bind` 0・名前なし1行だった。記述と一致する。再実行の `product-plain.log` は220件成功・トレース0・0・0。
- 実装者のサービスのログとトレースは、両方式とも Ran 39・OK（670.495秒・591.087秒）、`connect` 30・`bind` 22・名前なし0で、結果文書の表と一致した。
- WORKLOG の引き継ぎに、第38バッチ判定留意1を第26バッチ留意2の延長として、「高負荷時には、製品の30秒先の親期限やサービスの18秒の締切を含む既存試験が、投票や確定の準備中に期限を迎え得る」と明記された（作業内容3の後段）。従来分の引き継ぎ（第20・22・26・27・28バッチの留意、本人判断待ちの項目）も維持されている。
- 文書4本（両文書・指示書・WORKLOG）の相対リンク336件のリンク先ファイルとアンカーは、すべて実在した（`links39.py`）。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに `mut-*` へ複製し、`store.rs` の `audit` で `plugin_id` を取り出した直後に変換を1か所だけ挿入した（`mkmut39.py`）。第35〜38バッチの M19〜M34 とは別の変異である。どれも監査の `plugin_id` の綴りだけを変え、JSON 型・SQL の数値・引数ハッシュは変えない。

ビルドは変異ごとに別のビルド先で行った（第27バッチ留意3）。office-mcp の SHA-256（先頭16桁）は、最終 `0023a07a1799871a`、M35 `70cfad6c8aaf3d5c`、M36 `64823aa27a526467`、M37 `1578d80243c260de` ですべて異なる。

「集計だけ」は、実装者の試験の複製（`src/crates/office-mcp/tests-noid/`、展開ツリー内のみ）から、要求ごとの監査 ID 照合（`check_rejected_audit` の `plugin_id` 比較）と綴りの照合の2行を外したもの。変異なしの最終ビルドでは、下記の全シナリオ（13件）、集計だけの新規シナリオ、独自プローブがすべて成功した。

| 変異 | 内容 | 新規 leading_zero | 既存12件で検出したもの | 集計だけ | 独自プローブ |
|---|---|---|---|---|---|
| M35 | すべての数値の指数から先頭0を除く（`e+018`→`e+18`） | **失敗** | **なし** | **失敗**（`e+018` が0件） | **失敗**（186項目） |
| M36 | M35 を負の数値だけに適用 | **失敗** | **なし** | **失敗**（`-…e+018` が0件） | **失敗**（57項目） |
| M37 | ±2^63 の実数で2桁の指数に先頭0を足す（`e+18`→`e+018`） | **失敗** | exponent_normalization、i64_max_real、i64_min_real | **失敗**（`e+018` が48件） | **失敗**（30項目） |

M35・M36（先頭0が失われ、別綴りが1群にまとまる）は、既存12シナリオでは検出されず、新規シナリオと独自プローブだけが検出した。新規試験が先頭0の保持を固定していることに検出力がある。M36 では負側だけが崩れ、新規シナリオは負の仮数の綴りで失敗した。M37 は既存シナリオでも検出された。変異の全実行も通信0回だった。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**：上記の規則の一文と段落が加わった。段落の入力一覧には `E018`（符号なし・大文字）も含まれ、結果文書側に、前3入力が `e+018` の群に入る（先頭0を保ったまま正符号を補う）ことが書かれている。実装者の試験の要求ごとの照合でも `E018` の記録は `e+018` だった。
- **`PLUGIN_AUDIT_SPELLING.md`**：見出しが「第31〜39バッチ」になり、`## 第39バッチの実測`（先頭0の表と SQL）と自己検証（製品の両方式の表、固定出力、文書再実行、サービスの両方式の表）が加わった。再実行手順は上記のとおり更新され、本判定で機械的に切り出して実行できた。
- **`WORKLOG.md`**：第39バッチの節は自己検証・引き継ぎ・GitHub 反映の形で、D-013 の独立判定を先取りしていない。記載の時刻・件数・計測値は、実装者の保存ログ（`timeline`、各ログとトレース）と一致した。

## 指摘・留意（判定を変えないもの）

1. **文書再実行の通信の数え方**　手順書では、登録簿の作成（`python3 -B -`）と SQL 実行（`sqlite3` CLI）が `strace` の外で実行される。このため、末尾の `awk` の集計には文書再実行の通信が入らない。WORKLOG・結果文書の「`connect` 108回はすべて nscd 宛て」は、手順書の外で測った値になる。本判定は両方を個別に `strace -f` 下で実行し、登録簿の作成は0回、SQL 18本は nscd 宛て36回（`ENOENT`）だった。外部接続0回の結論は変わらないが、手順書のとおりに再実行しても108回は再現できない。次に手順を触る際は、この工程にもトレースを付けるか、回数の出所を一言添えるとよい。
2. **実装者のビルド工程は差分なしの再ビルド**　実装者の `timeline` の build は5.08秒で、既存の `target/debug` に対する差分なしの確認だった。製品コードは起点と同一なので問題はない。本判定は新しいビルド先で全体をビルドして成功を確認した。
3. **サービス（seccomp あり）の実行中の外部負荷**　本判定のサービス2回目の開始時（load average 17.98）に、別プロジェクトの cargo 試験一式が同じマシンで動いていた。本判定のプロセスではなく、39件は1回目で成功した。製品回帰とサービス（seccomp なし）の開始時には、本判定以外の重い工程は見られなかった。高負荷時の締切試験については、第38バッチ判定留意1の引き継ぎ（WORKLOG に明記済み）を維持する。
4. **即時 EOF 観測は再実施していない**　手順書で既定オフのオプションになったため、本判定では `observe_stdio_eof.py` を実行していない。全応答を受け取ってから stdin を閉じる比較を、独自に3回、実装者スクリプトで1回行い、すべて一致した。
5. **展開ツリー内の作業物**　製品試験の一部が `--target-dir` なしで cargo を呼ぶため、`src/target` が作られた（従来からの挙動）。集計だけの試験複製は `src/crates/office-mcp/tests-noid` に置いた（展開ツリー内のみ、Git 管理外）。

## 独自プローブ・作業ファイル

すべて `target/checker39/` 配下にあり、Git 管理外である。

| ファイル | SHA-256（先頭16桁） | 用途 |
|---|---|---|
| `probe/probe39.py` | `b2747ab0046ccd6b` | 指数の先頭0を含む14入力×2送り方×3主体×2段の監査照合と、±2^63・42 の数値検索・整数限定・綴り指定・送信綴り検索・先頭0を除いた綴りの検索の件数 |
| `probe/compare39.py` | `44a2eaf2abcd1447` | 全応答を受け取ってから stdin を閉じる、起点と最終の実 stdio 6応答の全バイト比較（固定3ハッシュ・34ツール・`plugin` キー不在も照合） |
| `probe/links39.py` | `fa82af5a8989cb16` | 文書の相対リンクとアンカーの実在確認 |
| `probe/tracecount.sh` | `80a7c67610ba0b1e` | トレースの `connect`・`bind`・名前なし行の計数 |
| `probe/mkmut39.py` | `5f09df0dbdb9bd6b` | 変異ツリーの生成 |
| `probe/mutrun39.sh`・`probe/mutall.sh` | `a37a2ba11f0b686e`・`68d4c5f8db4c0bc1` | 変異ごとのシナリオ13件・集計だけ1件・独自プローブの実行、変異のビルド |
| `m35.diff`〜`m37.diff` | `2a8df1897c38275c`・`f5f7554d76ebc76b`・`15cd357a598e4e25` | 変異 M35〜M37 |
| `build.sh`・`product.sh`・`service.sh` | `3de6fc62d0ac3b87`・`7a53b155c53fb6d1`・`9d74a62d1a172789` | ビルド・fmt・起点ビルド・Clippy、製品試験（seccomp あり／なし）、サービス単独実行（なし／あり） |
| `doc-script.sh`・`doc_ids.py`・`doc_sqlrun.py` | `b896fae0ce892200`・`5f3cc683f60edd1a`・`1349c6d3c4003d8e` | 結果文書から切り出した再実行手順、登録簿の作成、SQL 18本の実行 |

ログと DB は次のとおり。

- 取得・ビルド・書式：`lsremote.start`・`fetch.log`・`build.{start,log,exit}`・`base-build.log`・`clippy.log`・`fmt.out`
- 製品試験：`test-{bpf,plain}.{log,start,time,exit}`・`product-{bpf,plain}.trace`
- レジストリと起点比較：`{build,base-build}-registry.json`・`inspect-hashes.txt`・`compare{1,2,3}.{log,trace}`・`impl-compare.trace`
- プローブと新規シナリオ：`probe39-{build,base-build}.{log,trace}`・`keep/probe39-*.sqlite3`・`impl-*-leading.{log,trace}`
- 文書の再実行：`doc.start`・`docids.{log,trace}`・`docsql.trace`・`doc-sql.out`・`dbs/`・`doc{1..18}.sql`・`flags-src/`
- 変異：`m{35..37}.build.log`・`mut-builds.txt`・`mut-hashes.txt`・`mut-*.{out,trace}`・`mut-logs/`
- サービス：`service-{plain,bpf}.{start,log,trace,time,exit}`
