# 第42バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-02）

## 対象と検証環境

- 起点は第41バッチの判定記録 `3802839`。対象は指示書 `95bb689`、実装 `6c864f2`、push 記録 `dc4513e`（HEAD）。
- 本バッチの中身は、結果文書への2段落の追記（venv 作成時の `TMPDIR` と wheel の絶対パス、`sqlite3` 起動時の nscd 参照の精密化）と、新しい複製・新しいビルド先・新規 venv での再検証である。
- 検証の作法は第41バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker42/src` に複製し、`dc4513e` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書の `## 再実行` の sh ブロック（735〜905行）を切り出した `doc-script.sh` は SHA-256 `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124`。第41バッチ判定の切り出しと `cmp` で全バイト一致し、`bash -n` で構文エラーはなかった。無改変のまま `REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker42/src/target/batch40-check.FCZCEKLu`。ビルド先はその下の `target`（`CARGO_TARGET_DIR`）、起点製品は同 `baseline-target`（手順に固定された `ccbfad0` から展開）。
- 独立性：
  - Cargo ホームは `target/checker42/cargo`。自分の第41バッチ判定用 Cargo ホームを複写したもので、実装者の Cargo ホームは使っていない。手順は `CARGO_NET_OFFLINE=true` で動いた。
  - 一時領域は手順が作る `product-tmp`・`service-tmp` と、判定用の `venv-tmp`・`own-tmp`（すべて /tank の zfs）。
  - サービス用 venv は、今回の追記の文言どおりに複製の `target/batch18/venv` へ新規に作った（`TMPDIR=target/checker42/venv-tmp`、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定）。
  - 実装者の `target/batch42/`（複製・検証ディレクトリ・スクリプト）は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
  - 手順の後に、第39バッチのチェッカーの `compare39.py` と、自分の `awk`・PID 突き合わせ・出力比較で追加照合した。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。
  - venv の作成と `sqlite3` の単独計測は手順の開始前、独自比較は手順の終了後に行った。いずれも軽い工程。
  - 手順の `timeline` は19組で、各 START は直前の END の後（重複0件）、終了コードは全工程0。
  - 全体は 04:28:34–05:53:17 UTC で、中断・失敗による再実行は0件。

参照：[バッチ指示書](BATCH42_INSTRUCTIONS.md)・[venv の前提](PLUGIN_AUDIT_SPELLING.md#再実行)・[SQLite の通信](PLUGIN_AUDIT_SPELLING.md#文書再実行1回の通信)・[第41バッチ判定](REVIEW_BATCH41.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `3802839..dc4513e` は3コミット、3ファイルで、追加128行・削除0行。<br>`95bb689` は `docs/BATCH42_INSTRUCTIONS.md` だけの単独コミット（25行）。<br>`6c864f2` は `docs/PLUGIN_AUDIT_SPELLING.md`（2段落・4行追加）と `WORKLOG.md`。<br>`dc4513e` は `WORKLOG.md` だけ。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>結果文書・WORKLOG とも削除行0で、過去の記録や第41バッチの追記は書き換えられていない。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.FCZCEKLu/target`、04:28:34 UTC）が記録された。<br>`cargo build --locked --workspace` は 04:28:35 UTC 開始、192.89秒、終了コード0。<br>`Compiling` は177行で、ワークスペースの全5クレートを含む。<br>試験内部の Cargo の成果物 `http_stdio` も同じビルド先の `debug/examples/` にできた。複製の `target/` には `batch18` と検証ディレクトリしかなく、`debug` は作られなかった。<br>起点製品も `baseline-target` に新規ビルドした（216.72秒、終了コード0）。<br>実装者の記録（事前不在 02:55:57、196.88秒、`Compiling` 177行）も保存ログと一致した。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・`warning`／`error` 行0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`。<br>seccomp あり（04:33:06 UTC 開始、開始時 load average 2.25、1,566.81秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（04:59:14 UTC 開始、開始時 3.69、1,303.62秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功した。件数は18個の `test result` 行の合計。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功（145.19秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両方式とも **0回**。<br>名前なし行も両方式で0（seccomp あり1,082行、なし833行）。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も、`connect`・`bind`・名前なし行は0。<br>実装者の seccomp ありの計測には `<detached ...>` が1行あった。第41バッチ判定の留意4のとおり、この行数は回ごとに揺れる。 |
| 文書再実行の工程別通信 | 手順どおりの2組（`replay/` 05:28:05–05:31:43 頃、`replay-check/` 05:31:45–05:33:33 頃 UTC）を、工程ごとのトレースで数えた。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0、外部接続は **0回**。<br>各 `sql.trace` で、接続元 PID は18個・各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。<br>実装者の記録（各組36回、合計72回、工程別の内訳）と一致した。 |
| 文書再実行の出力 | serde_json の数値判定4行は両組とも結果文書の表と一致した。<br>掲載 SQL 18本の出力は、登録簿のパスを正規化すると、自分の今回・実装者の今回・第41バッチ判定の3者で組ごとに SHA-256 が一致した。 |
| 新規 venv | 下の「本バッチの中身」を参照。追記の文言どおりの経路で作成・導入・`pip check` が成功した。導入された46配布物の `pip freeze` は共有の `target/batch18/venv` と完全一致した。外部接続は0回。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：両回とも `check_tmpdir` の出力で確認した。`sys.executable` は複製に新規作成した `target/checker42/src/target/batch18/venv/bin/python`、`tempfile.gettempdir()` は手順の `service-tmp`（/tank の zfs）だった。<br>seccomp なし（05:33:34 UTC 開始、開始時 load average 5.36）：**Ran 39 tests、OK**。unittest 645.815秒、strace 込み649.28秒、終了コード0。<br>seccomp あり（05:44:25 UTC 開始、開始時 2.84）：**Ran 39 tests、OK**。unittest 531.131秒、strace 込み532.46秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップ0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行、名前なし行は0、外部接続は **0回**。<br>実装者の記録（両方式とも30・22・0、宛先と戻り値）と一致した。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に最終製品の `office-inspect` 出力を直接読んでも一致した。<br>実 stdio の `file_read_meta` でも、手順の比較と独自比較の両方で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。最終・起点とも、手順と独自比較の両方で確認した。<br>`--print-registry` の出力は最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0だった。<br>手順の後に独自の `compare39.py` で同じ2バイナリを3回比較した。これは ID 2〜6 がそろってから stdin を閉じる同期実装で、3回とも6応答 **33,478 B** が全バイト一致し、SHA-256 も同じだった。トレースの `connect`・`bind`・名前なし行は0。<br>`ccbfad0` から HEAD までコード差分は0行なので、実装者が追加した `3802839` 起点の比較とも同じ内容を確かめたことになる。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main`、`origin/main`、ローカル `HEAD` は、判定開始時（04:27:33 UTC）・手順終了後（05:54 UTC）とも `dc4513ea64601937be1a05de0cd8d0d919edb02d` で一致した。<br>作業ツリーは両時点とも `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`95bb689..6c864f2`、04:26:02 UTC の一致確認）とも矛盾しない。 |

## 本バッチの中身

### venv 前提の補足（作業内容1）

追記は、第41バッチで書いた前提の段落の直後の1段落で、次の2点を述べている。

- `/tmp` の容量割当のため ensurepip が `Disk quota exceeded` で失敗し得るので、/tank 上の一時ディレクトリを `TMPDIR` にする。
- wheel は追跡対象外で新しい複製にないため、作業リポジトリ側の `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで渡す。

手順の sh ブロックは変わっていない（全バイト一致）。

この文言どおりに作業した結果は次のとおり。

- **venv の作成**：`TMPDIR=target/checker42/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` は終了コード0。トレースは `connect` 0、`bind` 1（`::1`、ポート0、戻り値0）、名前なし0。
- **wheel の導入**：`pip install --no-index --find-links /tank/…/target/batch18/wheels -r services/workflow-langgraph/requirements.txt` は終了コード0。トレースは `connect` 0、`bind` 1（`::1`）、名前なし0。
- **依存の確認**：`pip check` は「No broken requirements found.」で終了コード0。`pip freeze` は46行で、共有 venv と全行一致した。
- **サービス回帰**：この venv で両方式とも39件成功した（上表）。
- **複製の wheel**：複製内に `target/batch18/wheels` は存在しなかった。絶対パスの指定が必要という記述は正しい。

`/tmp` のままでの失敗は、今回は再現しなかった。`TMPDIR` を外した `python3 -m venv` は終了コード0で成功した（`/tmp` は tmpfs 31G 中 25G 使用）。第41バッチ判定では同じ操作が `Disk quota exceeded` で失敗しているので、失敗するかどうかは `/tmp` の使用状況で変わる。追記の「失敗し得る」という書き方はこの実測と矛盾しない。

### nscd 記述の精密化（作業内容2）

追記は「文書再実行1回の通信」の節の1段落で、第41バッチ判定の単独計測に基づいて次の4点を述べている。第41バッチの追記を誤りとは書いておらず、指示書の求めのとおり精密化として追記している。

- `.sqliterc` のパスはパスワードデータベースのホームから決まる。
- `HOME` を変更しても未設定にしても、変更先の `.sqliterc` の有無にかかわらず、nscd への接続は2回のまま。
- `-init FILE` を指定すると、パスワードデータベースの参照も nscd への接続も起きない（0回）。
- 通常起動の2回は `/etc/nsswitch.conf` を開く前に起き、`passwd: files systemd` はその後の検索順を指定する。

これを今回、別の DB（`target/checker42/sq/`）に対して単独の `strace -e trace=connect,openat` で測り直した。

| 条件 | nscd 宛て `connect` | 記録の順序 | 探した初期化ファイル |
|---|---:|---|---|
| 既定 | 2（`ENOENT`） | nscd×2 → `/etc/nsswitch.conf` → `/etc/passwd` → `.sqliterc` | `/home/shota/.sqliterc` |
| `HOME=target/checker42/sq` | 2（`ENOENT`） | 同上 | `/home/shota/.sqliterc` |
| `HOME` 未設定 | 2（`ENOENT`） | 同上 | `/home/shota/.sqliterc` |
| 変更先 `HOME` に空の `.sqliterc` を置く | 2（`ENOENT`） | 同上 | `/home/shota/.sqliterc` |
| `-init /dev/null` | **0** | `/dev/null` のみ | `/dev/null` |
| `-init sq/init.sql`（実ファイル） | **0** | `sq/init.sql` のみ | `sq/init.sql` |

- パスワードデータベースのホーム（`getent passwd` の第6欄）は `/home/shota` で、`HOME` を変えても探す場所はそこだった。
- `-init` は `/dev/null` だけでなく実ファイルでも参照が0回で、追記の「`-init FILE`」という一般化と矛盾しない。
- 検証機の `/etc/nsswitch.conf` は `passwd: files systemd`、`/var/run/nscd` は存在せず、`nscd` は inactive だった。
- 4点とも実測と一致した。

### 実装者の自己検証の読み取り

- **実行環境**：実装者は `target/batch42/src`（`95bb689` の複製に今回の結果文書を上書き）で手順を実行した。
  - 複製直後の記録 `clone-before.log` では、`target`・`target/batch18/venv`・`target/batch18/wheels` がいずれも事前に存在せず、追跡対象の wheel は0件、作業リポジトリ側の wheel は46件だった。
  - 製品・試験コードは `95bb689` と HEAD で同一なので、検証の対象としての違いはない。
- **トレース**：保存トレース19本を自分の `awk` で数え直した。
  - 製品・監査・起点比較（`origin42-*` を含む）は、`connect`・`bind` 0。名前なし行は seccomp ありの製品だけ1行。
  - 各組の `sql.trace` は36回、サービスは両方式で30回・22回・0行。
  - いずれも WORKLOG の表と一致した。
- **試験結果**：製品は両方式で220件成功・失敗0・無視0、サービスは両方式で39件 OK。`sys.executable` は複製の新規 venv だった。
- **`run.sh` の構成**：掲載手順（`documented.sh`、全バイト一致）に、次の3つの追加を挟んだもの。
  - `3802839` 起点の比較5工程。
  - `sqlite3` の単独計測2工程（既定、`-init /dev/null`）。
  - venv の作成・導入・`pip check` の3工程。`TMPDIR` を /tank に置き、`--no-index --find-links` に絶対パスを渡し、導入記録の全 wheel の SHA-256 を元ファイルと照合している。
- **記録の分け方**：追加工程は WORKLOG で手順外として識別でき、単独計測の通信が SQL の集計（36回）に混ざっていないことも明記されている。

## 指摘・留意（判定を変えないもの）

1. **`/tmp` での venv 作成の失敗は今回は再現しなかった。** 第41バッチ判定では失敗し、今回は成功した。`/tmp`（tmpfs）の使用状況に左右されるため、追記の「失敗し得る」で正しい。手順としては、常に /tank 上の `TMPDIR` を使う運用が安全である。
2. **共有マシンの外部負荷。**
   - seccomp なしのサービス回帰の開始時は load average 5.36 / 8.31 / 6.09で、1秒標本の最大は他の処理の `tesseract` 72.9%。seccomp なしの製品回帰の開始時も3.69で、`genba-viewer` 52.34%が動いていた。
   - それでも、どちらも1回目で全件成功した。第26バッチ留意2・第38バッチ判定留意1の締切試験は、今回の負荷では失敗しなかった。
3. **seccomp ありの製品トレースの名前なし行は、今回は0行だった。** 実装者は1行、第41バッチ判定は2行だった。手順の `awk` は別に数えており、seccomp なしは毎回0行なので、記録方法として問題はない。
4. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。製品コード・試験コードには判定作業でも手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker42/` にある。

- `doc-script.sh`：結果文書から切り出した掲載手順（第41バッチ判定の切り出しと全バイト一致）。
- `run-doc.sh`：掲載手順を Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`dc4513e` の複製。
  - `src/target/batch40-check.FCZCEKLu/` が手順の検証ディレクトリ（`timeline`、各工程の `.time`・`.load`・`.trace`・ログ）。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `sq/`：`sqlite3` 単独計測のトレース6条件（`default`、`home-other`、`home-unset`、`home-with-rc`、`init-devnull`、`init-file`）。
- `own-compare1..3.trace`：手順後の `compare39.py` による独自比較のトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
