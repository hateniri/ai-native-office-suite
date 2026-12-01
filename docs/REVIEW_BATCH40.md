# 第40バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-01）

## 対象と検証環境

- 起点は第39バッチの判定記録 `ccbfad0`。対象は指示書 `1c73b9c`、実装 `24b738c`、push 記録 `f884155`（HEAD）。
- 本バッチの主眼は「手順どおりに再現できること」なので、結果文書の再実行手順そのものを検証対象として実行した。
  - 作業リポジトリを `git clone --no-hardlinks` で `target/checker40/src` に複製し、`f884155` をチェックアウトした。手順中の `git archive ccbfad0` がそのまま動くよう、展開ではなく複製にした。
  - 結果文書の `## 再実行` の sh ブロックを機械的に切り出し（`doc-script.sh`、SHA-256 先頭16桁 `217f80eedcc683b9`、`bash -n` で構文エラーなし）、無改変のまま `REPEAT_DOC_REPLAY=1` で実行した。
  - 手順の検証ディレクトリは `target/checker40/src/target/batch40-check.sAtnrxN6`、ビルド先はその下の `target`（`CARGO_TARGET_DIR`）、起点製品は同 `baseline-target`。
- 独立性：
  - Cargo ホームは実装者とも過去のチェッカーとも別の `target/checker40/cargo`。`cargo fetch --locked` で取得し（終了コード0）、手順は `CARGO_NET_OFFLINE=true` で動いた。
  - 一時領域は手順が作る `product-tmp`・`service-tmp`（どちらも /tank の zfs、`check_tmpdir` の出力で確認）。本判定の一時ファイルは `/tmp` に作っていない。
  - 複製に無い第18バッチの venv は、`target/checker40/src/target/batch18` を作業リポジトリの `target/batch18` へのシンボリックリンクにして用意した（下の留意2）。
  - 実装者の `target/batch40-check.bmexOKmY` と `target/batch39-check.i75TzeUD` は、ログ・トレースを読んだだけで、ビルド・製品・スクリプトは使っていない。
  - 手順の終了後に、第39バッチのチェッカーの比較スクリプト `compare39.py`、計数スクリプト `tracecount.sh`、PID 突き合わせの独自スクリプトで追加照合した（すべて軽い工程）。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。
- 重い工程は初回から直列だった。手順の `timeline` は19組で、各 START は直前の END の後（重複0件）、終了コードは全工程0。全体は 21:28:50–22:53:52 UTC、中断・失敗による再実行は0件。

参照：[バッチ指示書](BATCH40_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第40バッチの自己検証)・[再実行手順](PLUGIN_AUDIT_SPELLING.md#再実行)・[第39バッチ判定](REVIEW_BATCH39.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `ccbfad0..f884155` は3コミット、3ファイル（追加235行・削除48行）。<br>`1c73b9c` は `docs/BATCH40_INSTRUCTIONS.md` だけの単独コミット（30行。監督側が作成した内容と全バイト一致）。<br>`24b738c` は `docs/PLUGIN_AUDIT_SPELLING.md`・`WORKLOG.md`。`f884155` は `WORKLOG.md` だけ（4行）。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.lock`、`docs/schemas` の差分は0行。<br>`WORKLOG.md` の削除行は0。結果文書の変更は、題名の1行と、656行目以降（第40バッチの節と再実行手順）だけで、第39バッチ以前の記録は書き換えられていない。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先の事前不在（`absent …/batch40-check.sAtnrxN6/target`、21:28:50 UTC）が記録された。<br>`cargo build --locked --workspace` は 21:28:51–21:32:01 UTC、189.70秒、終了コード0。`Compiling` は177行で、ワークスペースの全5クレート（office-core、office-pdf、office-web、office-mcp、office-inspect）を含む。<br>試験内部から `--target-dir` なしで呼ばれる Cargo の成果物 `http_stdio` も `$CARGO_TARGET_DIR/debug/examples/` にでき、複製の `target/` に `debug` は作られなかった。<br>起点製品も `ccbfad0` の展開から `baseline-target` に新規にビルドした（207.62秒、終了コード0）。<br>実装者の記録（事前不在 19:55:54、216.87秒、`Compiling` 177行、5クレート）も保存ログと一致した。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・`warning`／`error` 行0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`。<br>seccomp あり（21:33:21–21:57:09 UTC、開始時 load average 3.72、1,427.67秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（21:57:10–22:20:40 UTC、開始時 3.38、1,410.04秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 115、office-pdf 12、office-web 11。<br>本バッチは試験の追加がないので、既存220件＋新規0件。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功（192.12秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両方式とも **0回**、名前なし行も0（seccomp あり1,083行、なし834行）。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も `connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組（`replay/` 22:28:00–22:29:58、`replay-check/` 22:29:59–22:32:12 UTC）を、工程ごとのトレースで数えた。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0、外部接続 **0回**。2組の合計は **72回**。<br>各 `sql.trace` で、接続元 PID は18個・各2回。親が受け取った `SIGCHLD` の子 PID 18個と集合として一致した。<br>`sqlite3` を1回だけ単独で `strace` すると、nscd 宛て `connect` 2回の後に `/etc/passwd`、`~/.sqliterc` を開いた。1起動2回×18起動＝36回の説明と一致する。<br>以上は実装者の記録（各組36回、2組72回、工程別の内訳）と一致し、手順どおりの実行で再現できた。 |
| 文書再実行の出力 | serde_json の数値判定4行は両組とも結果文書の表と一致した。<br>掲載 SQL 18本の出力は、登録簿のパスを除き、1組目と2組目で全行一致し、第39バッチ判定のチェッカー出力（`target/checker39/doc-sql.out`）とも全行一致した。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>一時領域：両回とも `check_tmpdir` が、`sys.executable` は venv の python、`tempfile.gettempdir()` は手順の `service-tmp`（/tank の zfs）を返した。<br>seccomp なし（22:32:14–22:43:51 UTC）：**Ran 39 tests、OK**。unittest 694.212秒、strace 込み697.52秒、終了コード0。<br>seccomp あり（22:43:52–22:53:52 UTC）：**Ran 39 tests、OK**。unittest 597.277秒、strace 込み599.23秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップ0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行、名前なし行0で、外部接続は **0回**。seccomp ありでは `connect(... <unfinished ...>` と `<... connect resumed>` の組が1つあり、開始行で1回と数えた（宛先 `127.0.0.1`）。<br>実装者の記録（両方式とも30・22・0）と一致する。 |
| 固定3ハッシュ | 手順の `fixed` 工程が `office-inspect`（最終・起点）で照合し、終了コード0。手順後にチェッカーが同じ2バイナリの `office-inspect` 出力を直接読んでも一致した。実 stdio の `file_read_meta` でも、比較スクリプト内で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも）。`office_get_capabilities` に `plugin` を含むキーはない。<br>`--print-registry` の出力は最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>`cmp` で、複製の `docs/schemas/mcp-tools.json`、作業ツリーの同ファイル、第39バッチのチェッカー出力と全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3`（実装者の `compare_stdio.py`）は3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じ、閉じた後の追加出力0 B と終了コード0も確認する同期実装）で同じ2バイナリを3回比較し、3回とも両版の6応答 **33,478 B** が全バイト一致、同じ SHA-256 だった。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main`、`origin/main`、ローカル `HEAD` は、判定の開始時（21:28:11 UTC）・終了時（22:55:34 UTC）とも `f8841554416091362d54b26babafbd55a34720e7`。<br>作業ツリーは両時点とも `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`1c73b9c..24b738c`、21:25:56 UTC の一致確認）とも矛盾しない。 |

## 本バッチの中身

### 第39バッチの108回の補足（作業内容1）

実装者の保存トレース `target/batch39-check.i75TzeUD/replay.trace` を独自に集計した。

- `connect` は108回で、54個の PID が各2回、すべて `AF_UNIX /var/run/nscd/socket` 宛ての `-1 ENOENT`。`bind`・名前なし行は0。
- `SIGCHLD` の `si_pid` から親を引くと、PID 926272 の子18個で36回、PID 917476 の子36個で72回だった。結果文書の補足表と一致する。
- 保存された `replay.py` を読むと、926272 は掲載 SQL 18本を回す子の Python、917476 は `replay.py` 本体だった。本体は SQL 10〜16・18 の各結果行について、綴りを1種類に限定した `sqlite3` を起動している。
- その行数は、第39バッチ判定の出力で 3＋5＋4＋4＋4＋5＋7＋4＝36行。36起動×2回＝72回で、補足の説明は妥当である。
- 第39バッチ判定の実測（登録簿の作成0回、SQL 18本で36回）との差72回が手順外の追加検索の分である、という結論も裏付けられた。
- 補足は新しい節として追記され、第39バッチの自己検証の本文とWORKLOGの記録は書き換えられていない。指示書の「過去の記録は書き換えず、訂正・補足として追記」どおりである。

### 再実行手順の改訂（作業内容1〜3）

- 登録簿の作成・SQL 実行・数値判定がそれぞれ `record "$pass/…" strace -f …` の下に入り、`replay/`・`replay-check/` に工程別のトレースを残す。末尾の2つの `awk` は `"$run_dir"/replay*/*.trace` も対象に含む。本判定の実行で、末尾の出力に両組の `sql.trace` の36行ずつが宛先・戻り値付きで並ぶことを確認した。
- 手順外の照合（第39バッチの36検索）は今回の手順には含まれず、自己検証でも行っていない。文書・WORKLOG の回数は手順の出力だけから数えた値で、本判定の手順どおりの実行と一致した。
- `CARGO_TARGET_DIR="$run_dir/target"` を export し、以降の製品・`--print-registry`・`office-inspect`・起点比較・登録簿作成・サービスの `OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` は、すべて `$bin_dir`（同ビルド先）または `$base_bin_dir` を使う形に書き換えられた。旧手順にあった作業リポジトリの `target/debug` への参照は残っていない（残る `debug` は手順内で新規にビルドする `$run_dir/baseline-target/debug` だけ）。
- ビルド前の `test ! -e "$CARGO_TARGET_DIR"`、`Compiling` 行の計数（0なら失敗）、`fmt.log` が空であることの検査が手順に組み込まれた。
- `record` が工程ごとに `timeline`（開始・終了・終了コード）、`.time`、`.load`（`/proc/loadavg` と `pidstat -u` の1秒標本）を残す。第39バッチ判定の留意3（開始時の負荷と稼働プロセスの記録）にも対応している。
- 即時 EOF 観測は `OBSERVE_STDIO_EOF=1` のときだけ走る既定オフのオプションのまま（留意4）。

### 実装者の自己検証の読み取り

実装者の `target/batch40-check.bmexOKmY` のログ・トレースを読み、WORKLOG・結果文書の記述と照合した。

- `timeline` は19組で、WORKLOG の工程表の時刻と一致し、重複0、終了コードは全工程0。
- `build-target.before` の事前不在の記録、`build.time` の 216.87秒・終了コード0、`build.log` の `Compiling` 177行と5クレートは、記述どおりだった。
- 製品両方式の `test result` 合計は各220・0・0。トレースは `connect`・`bind`・名前なし行が各0。
- `replay*/` の6トレースは、`flags` 0、`registries` 0、`sql` 36（両組とも nscd 宛て `ENOENT`）。
- サービス両方式のトレースは `connect` 30・`bind` 22・名前なし0で、ログは Ran 39・OK。
- 15本のトレース（最上位9本と `replay*/` の6本）という記述とも合う。

## 指摘・留意（判定を変えないもの）

1. **サービス開始時の外部負荷**　本判定の手順の `.load` 標本では、本判定の工程以外の重いプロセスがサービス開始時に動いていた。
   - seccomp なしの開始時（load average 9.25）：`tippecanoe` が98.10% CPU。
   - seccomp ありの開始時（8.12）：別プロジェクトの `rustc` 4本が各約91〜95% CPU。この時点で本判定の手順は Cargo を動かしていない。

   どちらのサービス回帰も1回目で39件成功した。手順の負荷標本は、この種の外部負荷を記録する用途に有効だった。高負荷時の締切試験の扱い（第26バッチ留意2、第38バッチ判定留意1）は引き続き引き継ぐ。
2. **手順の前提：第18バッチの venv**　再実行手順はサービスの Python に `$repo_dir/target/batch18/venv/bin/python` を使う。新しい複製ではこれが存在しないため、本判定はシンボリックリンクで用意した。作業リポジトリで実行する限り問題はない。venv の作り方は [サービスの試験環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行) にある。ただし手順の節自体には前提として書かれていないので、次に触る際に一言添えるとよい。
3. **nscd 宛ての回数の原因**　結果文書は「nscd の稼働状況や名前解決の設定によって、試行回数や戻り値は変わり得る」と環境依存を明記している。本判定の単独 `strace` では、2回の試行は `sqlite3` が `~/.sqliterc` を探す際のパスワードデータベース参照（`/etc/nsswitch.conf` の `passwd: files systemd`）に伴うものだった。`HOME` や `.sqliterc` の扱い、nscd の稼働によって回数は変わり得る。文書に原因を一言添えると、他の環境で回数が違ったときに読み解きやすい。
4. **変異・独自プローブは実施していない**　本バッチは製品コード・試験コードの変更がなく、手順と文書だけの改訂である。そのため第39バッチで行った監査の変異と独自プローブは再実施せず、手順そのものの再現性と受け入れ条件の実測に検証を集中した。
5. **手順の実行物の扱い**　本判定が実行した手順は実装者が書いた手順そのものである。手順に含まれる照合（`compare_stdio.py`、`fixed` 工程）とは別に、チェッカー独自の比較スクリプト・計数・PID 突き合わせ・`cmp` で主要な値を重ねて確認した。

## 独自スクリプト・作業ファイル

すべて `target/checker40/` 配下にあり、Git 管理外である。

| ファイル | SHA-256（先頭16桁） | 用途 |
|---|---|---|
| `doc-script.sh` | `217f80eedcc683b9` | 結果文書から無改変で切り出した再実行手順 |
| `run-doc.sh` | `97d1b81c64658650` | 独自の Cargo ホームと `REPEAT_DOC_REPLAY=1` で手順を実行するラッパー |
| `../checker39/probe/compare39.py` | `44a2eaf2abcd1447` | 全応答を受け取ってから stdin を閉じる、起点と最終の実 stdio 6応答の全バイト比較 |
| `../checker39/probe/tracecount.sh` | `80a7c67610ba0b1e` | トレースの `connect`・`bind`・名前なし行・resumed 行の計数 |
| `../checker39/probe/links39.py` | `fa82af5a8989cb16` | 文書の相対リンクとアンカーの実在確認（指示書・結果文書・WORKLOG の321件、欠け0） |

主なログは次のとおり。

- 開始時の記録と取得：`lsremote.start`・`fetch.log`
- 手順の実行：`run-doc.{start,log,exit}`、`src/target/batch40-check.sAtnrxN6/` の `timeline`、`build-target.before`、各工程の `.log`・`.time`・`.load`・`.trace`、`replay/`・`replay-check/`、`{current,baseline}-registry.json`
- 手順後の独自照合：`own.start`・`own-compare{1,2,3}.trace`・`sqlite-one.trace`
- 起点・最終の office-mcp の SHA-256 先頭16桁：起点 `ffe5ee886c3d9bab`、最終 `e34fdf72f03a8561`
