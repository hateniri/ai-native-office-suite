# 第41バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-02）

## 対象と検証環境

- 起点は第40バッチの判定記録 `a96ed2c`。対象は指示書 `3a6c9f6`、実装 `6758747`、push 記録 `49c45f5`（HEAD）。
- 本バッチの中身は、結果文書への2段落の追記（サービス用 venv の前提、`sqlite3` 起動時の nscd 参照）と、新しい検証ディレクトリでの再検証である。第40バッチ判定と同じく、結果文書の再実行手順そのものを検証対象として実行した。
  - 作業リポジトリを `git clone --no-local` で `target/checker41/src` に複製し、`49c45f5` をチェックアウトした（`git status` 0行）。
  - 結果文書の `## 再実行` の sh ブロック（731〜901行）を切り出した `doc-script.sh` は SHA-256 `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124` で、第40バッチ判定の切り出しと `cmp` で全バイト一致した（`bash -n` で構文エラーなし）。無改変のまま `REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker41/src/target/batch40-check.lCJ0ls5I`（`mktemp` の接頭辞は手順のまま）、ビルド先はその下の `target`（`CARGO_TARGET_DIR`）、起点製品は同 `baseline-target`（手順に固定された `ccbfad0` から展開）。
- 独立性：
  - Cargo ホームは `target/checker41/cargo`。第40バッチ判定で自分が `cargo fetch --locked` したもの（`target/checker40/cargo`）を複写した。実装者の Cargo ホームは使っていない。手順は `CARGO_NET_OFFLINE=true` で動いた。
  - 一時領域は手順が作る `product-tmp`・`service-tmp`（どちらも /tank の zfs、`check_tmpdir` の出力で確認）と、判定用の `target/checker41/venv-tmp`・`own-tmp`。`/tmp` は使っていない。
  - **サービス用 venv は、今回追記された記述に従い、複製の `target/batch18/venv` に新しく作った**（第40バッチ判定のシンボリックリンクとは異なる経路。下の「本バッチの中身」）。
  - 実装者の `target/batch40-check.NxNic1Mm` と `target/batch41-driver/` は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv・スクリプトは使っていない。
  - 手順の終了後に、第39バッチのチェッカーの比較スクリプト `compare39.py` と、自分の `awk`・PID 突き合わせ・出力比較で追加照合した（すべて軽い工程）。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。手順の `timeline` は19組で、各 START は直前の END の後（重複0件）、終了コードは全工程0。全体は 01:01:04–02:29:55 UTC、中断・失敗による再実行は0件。venv の作成と `sqlite3` の単独計測は手順の開始前、独自比較は手順の終了後に行った。

参照：[バッチ指示書](BATCH41_INSTRUCTIONS.md)・[結果文書の追記](PLUGIN_AUDIT_SPELLING.md#文書再実行1回の通信)・[再実行手順](PLUGIN_AUDIT_SPELLING.md#再実行)・[第40バッチ判定](REVIEW_BATCH40.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `a96ed2c..49c45f5` は3コミット、3ファイル、追加109行・削除0行。<br>`3a6c9f6` は `docs/BATCH41_INSTRUCTIONS.md` だけの単独コミット（25行）。<br>`6758747` は `docs/PLUGIN_AUDIT_SPELLING.md`（4行追加）と `WORKLOG.md`。`49c45f5` は `WORKLOG.md` だけ。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock` の差分は0行で、手順の比較起点 `ccbfad0` から HEAD までもコード差分0行。<br>結果文書・WORKLOG とも削除行0で、過去の記録は書き換えられていない。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先の事前不在（`absent …/batch40-check.lCJ0ls5I/target`、01:01:04 UTC）が記録された。<br>`cargo build --locked --workspace` は 01:01:05–01:04:24 UTC、199.48秒、終了コード0。`Compiling` は177行で、全5クレート（office-core、office-pdf、office-web、office-mcp、office-inspect）を含む。試験内部の Cargo の成果物 `http_stdio` も同じビルド先の `debug/examples/` にでき、複製の `target/` に `debug` は作られなかった。<br>起点製品も `baseline-target` に新規ビルドした（206.57秒、終了コード0）。<br>実装者の記録（事前不在 23:25:48、189.82秒、`Compiling` 177行）も保存ログと一致した。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・`warning` 行0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`。<br>seccomp あり（01:05:47–01:28:15 UTC、開始時 load average 3.13、1,347.68秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（01:28:16–01:52:15 UTC、開始時 1.85、1,439.16秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功（18個の `test result` 行の合計）。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功（235.87秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両方式とも **0回**。<br>名前なし行は seccomp ありで2行（1,084行中）、なしで0行（835行中）。<br>2行は `???( <detached ...>` と `???( <unfinished ...>` で、後者の PID は直後に `+++ killed by SIGKILL +++` で終わった。第35〜38バッチで記録済みの、強制終了したタスク由来の名前なし行と同じ形で、手順の `awk` は `unnamed=2` として別に数えている。seccomp なしの計測で `connect`・`bind`・名前なし行がすべて0なので、通信0回の判定は変わらない。<br>実装者の今回の計測は両方式とも名前なし行0で、この行の数は回ごとに揺れる。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組（`replay/` 02:00:21–02:03:47、`replay-check/` 02:03:48–02:07:11 UTC）を、工程ごとのトレースで数えた。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0、外部接続 **0回**。<br>各 `sql.trace` で、接続元 PID は18個・各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。<br>実装者の記録（各組36回、合計72回、工程別の内訳）と一致した。 |
| 文書再実行の出力 | serde_json の数値判定4行は両組とも結果文書の表と一致した。<br>掲載 SQL 18本の出力（各84行）は、登録簿のパスを除いて、1組目と2組目、第40バッチ判定のチェッカー出力、実装者の今回の出力の4者で全行一致した（パスを正規化した SHA-256 が組ごとに一致）。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：両回とも `check_tmpdir` が、`sys.executable` は複製に新しく作った `target/checker41/src/target/batch18/venv/bin/python`、`tempfile.gettempdir()` は手順の `service-tmp`（/tank の zfs）を返した。<br>seccomp なし（02:07:12–02:18:58 UTC、開始時 load average 4.87）：**Ran 39 tests、OK**。unittest 692.898秒、strace 込み705.67秒、終了コード0。<br>seccomp あり（02:18:59–02:29:54 UTC、開始時 4.20）：**Ran 39 tests、OK**。unittest 653.959秒、strace 込み655.38秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップ0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行、名前なし行0、外部接続 **0回**。<br>実装者の記録（両方式とも30・22・0、宛先と戻り値）と一致し、新しく作った venv でも共有の venv と同じ内訳だった。 |
| 固定3ハッシュ | 手順の `fixed` 工程が最終・起点の両方の `office-inspect` で照合し、終了コード0。手順後に最終製品の `office-inspect` 出力を直接読んでも一致した。実 stdio の `file_read_meta` でも、手順の比較と独自比較の両方で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも、手順と独自比較の両方）。<br>`--print-registry` の出力は最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じる同期実装）で同じ2バイナリを3回比較し、3回とも6応答 **33,478 B** が全バイト一致、同じ SHA-256 だった（トレースの `connect`・`bind`・名前なし行は0）。<br>実装者が追加した `a96ed2c` 起点との比較は再現していない。`ccbfad0` から HEAD までコード差分が0行なので、`ccbfad0` 起点の比較で同じ内容を確かめたことになる。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main`、`origin/main`、ローカル `HEAD` は、判定の開始時（00:59 UTC）・手順終了後（02:31 UTC）とも `49c45f5030cd7c3a9b8c6cf39387bf5e69789863`。<br>作業ツリーは両時点とも `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`3a6c9f6..6758747`、00:56:19 UTC の一致確認）とも矛盾しない。 |

## 本バッチの中身

### サービス用 venv の前提（作業内容1）

追記は `## 再実行` の冒頭1段落で、`target/batch18/venv` が前提であること、新しい複製ではそのパスに venv を作ってローカル wheel から固定依存を入れること、準備済みの環境があればシンボリックリンクでもよいことを述べ、サービスの試験環境の文書 [WORKFLOW_LANGGRAPH_COMPOSITE.md の再実行](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行) を参照している。手順の sh ブロックは変わっていない（上記の全バイト一致）。

記述の正しさを、シンボリックリンクではない新規作成の経路で確かめた。

- `/usr/bin/python3 -m venv target/checker41/src/target/batch18/venv` は、そのままでは ensurepip の段で失敗した。原因は `/usr/share/python-wheels/pip-25.1.1-py3-none-any.whl` を `/tmp` へ複写する際の `Disk quota exceeded`（errno 122）で、第18バッチの作業履歴にある「一時領域へのインストールは容量割当で失敗」と同じ現象だった。
- `TMPDIR` を /tank 上（`target/checker41/venv-tmp`）にすると作成に成功した。続けて `pip install --no-index --find-links target/batch18/wheels -r services/workflow-langgraph/requirements.txt` と `pip check` が成功した（「No broken requirements found.」）。
- 導入した46配布物の `pip freeze` は、共有の `target/batch18/venv` と完全一致した。
- 導入中の `strace -f -e trace=connect,bind` は `connect` 0回、`bind` 1回（`::1` ポート0、戻り値0）で、外部接続は0回だった。
- この venv で、手順のサービス回帰が両方式とも39件成功した（上表）。

記述は実際に機能する。ただし、一時領域とwheelの置き場所という2つの前提が書かれていない（留意1）。

### nscd 参照の原因（作業内容2）

追記は「文書再実行1回の通信」の節の1段落で、第40バッチ判定の単独 `strace` に基づいて、`sqlite3` が `~/.sqliterc` を探すためにパスワードデータベースを参照し、その際に1起動2回の nscd 宛て `connect` が起きることを述べている。`HOME` や `.sqliterc` の扱い、nscd の稼働状況によって回数・戻り値が変わり得ることも明記されている。第40バッチ判定留意3への対応として、指示書の求めを満たしている。

主張そのものを、別のファイル（`target/checker41/sq/`）に対する単独 `strace -e trace=connect,openat` で確かめた。

| 条件 | nscd 宛て `connect` | `/etc/nsswitch.conf`・`/etc/passwd` | 探した `.sqliterc` |
|---|---:|---|---|
| 既定 | 2（`ENOENT`） | 各1回 | `/home/shota/.sqliterc` |
| `HOME=target/checker41/sq` | 2（`ENOENT`） | 各1回 | `/home/shota/.sqliterc` |
| `HOME` 未設定 | 2（`ENOENT`） | 各1回 | `/home/shota/.sqliterc` |
| `HOME` 側に空の `.sqliterc` を置く | 2（`ENOENT`） | 各1回 | `/home/shota/.sqliterc` |
| `-init /dev/null` | **0** | なし | なし |

- 1起動2回、パスワードデータベースの参照が原因、という追記の説明は再現した。検証機の `/etc/nsswitch.conf` は `passwd: files systemd`、`/var/run/nscd` は存在せず、`nscd` サービスは inactive だった。
- 探す `.sqliterc` のパスは、`HOME` ではなくパスワードデータベースのホームから決まっていた。SQLite CLI 3.46.1 は `getpwuid` の結果を優先し、`HOME` を参照するのはその参照が失敗したときだけと読める。
- この検証機では、`HOME` の変更や `.sqliterc` の有無で回数は変わらず、`-init` で初期化ファイルを明示した場合だけ参照自体が起きなかった（留意2）。
- nscd 宛ての2回は、`/etc/nsswitch.conf` を開くより前に記録されている。glibc が `passwd:` 行を読む前に nscd を試すためで、括弧書きの `passwd: files systemd` が決めるのは、その後の参照先（`/etc/passwd`）のほうである（留意2）。

### 実装者の自己検証の読み取り

- 実装者は作業リポジトリ上の `target/batch40-check.NxNic1Mm` で手順を実行していた。保存トレース19本を自分の `awk` で数え直すと、製品・監査・起点比較（`origin41-*` を含む）の各トレースは `connect`・`bind`・名前なし行0、各組の `sql.trace` は36回、サービスは両方式30回・22回・0行で、WORKLOG の表と一致した。
- 製品ログの `test result` 行の合計は両方式とも220件成功・失敗0・無視0。サービスログも両方式で39件と、3つの「crash after core commit」「post-approval edit」「HTTP restart」の各シナリオの完了行が残っていた。
- `target/batch41-driver/documented.sh` は掲載手順と全バイト一致し、`run.sh` は掲載手順に `a96ed2c` 起点の比較（`origin41-*` の5工程）を挟んだだけだった。WORKLOG はこの追加を手順外の工程として識別できる形で記録しており、指示書の「手順書のとおりに実行した結果」と混ざっていない。
- 実装者の実行は作業リポジトリ上で、共有の venv をそのまま使っていた。そのため、追記した「新しい複製では venv を作る」経路は実装者の自己検証では通っていない。本判定で通したので、この点は判定を変えない。

## 指摘・留意（判定を変えないもの）

1. **venv の作り方の前提が2つ書かれていない。**
   - 検証機の `/tmp` は容量割当のため、`python3 -m venv` の ensurepip が `Disk quota exceeded` で失敗する。`TMPDIR` を /tank 上に置けば成功した。
   - 参照先の WORKFLOW_LANGGRAPH_COMPOSITE.md は wheel の置き場所を `/path/to/wheels` とし、今回の環境では `target/batch18/wheels` を再利用したと書いている。新しい複製にはこのディレクトリもない（追跡対象外）ので、作業リポジトリ側の絶対パスを指す必要がある。
   - 次に手順の節へ触れる機会があれば、「`TMPDIR` を /tank 上にしてから venv を作る」「wheel は作業リポジトリの `target/batch18/wheels`」を一言ずつ添えるとよい。
2. **nscd の環境依存の書き方は、実測に合わせて精密にできる。**
   - 追記は `HOME` や `.sqliterc` の扱いで回数が変わり得るとしている。この検証機の SQLite CLI 3.46.1 では、`HOME` の変更や `HOME` 側の `.sqliterc` の有無では回数は変わらなかった（2回のまま）。参照自体がなくなったのは `-init FILE` を渡したときだけだった。
   - 括弧書きの `passwd: files systemd` は参照後の検索順を決める設定で、nscd 宛ての2回はそれを読む前に起きている。
   - 指示書が求めた「変わり得る」という書き方の範囲内で、誤りではない。今後この節を改めるなら、「`-init` で初期化ファイルを明示すると0回」「`HOME` では変わらない（パスワードデータベースのホームを使う）」と書けば、他の環境で数が違ったときにも読み解きやすい。
3. **共有マシンの外部負荷は今回もあった。**
   - 手順開始時は load average 5.77で、別プロジェクトの `cargo check`（wasm 対象）とその `rustc` が CPU 100% 前後を使っていた。これは全体ビルドの `.load` 標本の最大（`rustc` 100.94%）にも出ている。
   - サービス開始時は seccomp なしで 4.87（標本の最大は `python3` 15.89%）、ありで 4.20（`python` 28.30%）。この時点で本判定のビルド・製品試験・比較はすべて終わっていた。
   - 両方式とも1回目で39件成功しており、第26バッチ留意2・第38バッチ判定留意1の締切試験は、今回の負荷では失敗しなかった。
4. **seccomp ありの製品トレースの名前なし行は回ごとに揺れる。** 本判定では2行、実装者の今回は0行だった。手順の `awk` は別に数えており、seccomp なしの計測は両者とも0行なので、記録の方法として問題はない。
5. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker41/` にある。

- `doc-script.sh`：結果文書の `## 再実行` から切り出した掲載手順（第40バッチ判定と全バイト一致）。`run-doc.sh` はそれを Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。`run-doc.log`・`run-doc.start`・`run-doc.exit`（`rc=0`）に記録した。
- `src/`：`49c45f5` の複製。`src/target/batch40-check.lCJ0ls5I/` が手順の検証ディレクトリ（`timeline`、各工程の `.time`・`.load`・`.trace`・ログ）。`src/target/batch18/venv` が新しく作った venv。
- `venv.log`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `sq/`：`sqlite3` 単独計測のトレース（`default`・`home-other`・`home-unset`・`init-devnull`・`home-with-rc`）。
- `own-compare1..3.trace`：手順後の `compare39.py` による独自比較のトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
