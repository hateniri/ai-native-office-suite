# 第56バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `6307182a975ce971f559c8be543457c87775a022` を判定した。この範囲には、指示書 `522e972fef3799b48fa68492f97ba4c03f8a1aa0`、実装 `0b94edac9ef9a51f8f9ccbb3ca91d749b971f9be`、反映記録 `6307182` が含まれる。起点は第55バッチ判定記録 `2a4df4e0cf2213a5401dad329b3e9d3ce93344ff`。

判定は [第56バッチ指示書](BATCH56_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で掲載手順を無改変のまま初回から直列に実行し、受け入れ条件をすべて実測した。判定側の1回目の試行は、判定側の環境不備（`cargo` がPATHになかった）のため最初の工程で終了コード127となった。この試行を保存し、新しい複製と検証先で再実行した。2回目の試行は中断なく完走し、報告の数字はすべてこの2回目によるものである。実装者の保存ログ・トレースも、自作の集計で数え直した。NGに当たる事項は見つからなかった。判定を変えない留意点は末尾に記す。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker56/` に置いた（依頼は `target/checker56/INSTRUCTION.md`）。
  - 開始時（2026-12-05 00:49:38 UTC）に、作業リポジトリのHEAD・`origin/main`・`ls-remote` が `6307182…` で一致し、porcelainは0行だった（`out/01-start.txt`）。
  - 採用した試行の複製は `src` で、`git clone --no-local` で作った。HEADは `6307182` に固定し（00:51:20 UTC）、ツリーは `f7b6fc89…`。`git diff`・`git diff --cached` は差分0、未追跡ファイルを含めてporcelainは0行で、`target` はなかった（`out/02b-clone.txt`）。実行後（02:53:36 UTC）もHEADは同じで、porcelainは0行だった（`out/19-end.txt`）。
- **一時領域：**
  - セッションの環境変数 `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` は、起動時からそれぞれ `target/checker56/{cargo,claude-tmp,own-tmp}` を指していた。3パスとも `realpath -e` で実在し、`df -PT` で `/tank`（zfs）上にあった。`temp-filesystems.txt` の3パスと一致し、全コマンドがこの設定で動いた。
  - この3パス以外の一時領域には、参照・一覧・存在確認を含めて一切触れていない。前回判定の作業場所 `target/checker55/` も参照していない。第55バッチ判定側の値は、[第55バッチ判定](REVIEW_BATCH55.md) の記載と照合した。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を、行範囲で抜き出した（`doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`）。
  - HEADの結果文書（156,032バイト）は、指定起点の149,946バイトを先頭にそのまま含んでいる。コードフェンスは指定起点と同じ48行で、新節にはフェンスがない。そのため、組み立て処理の正規表現が拾う対象は変わらない。
- **駆動：**
  - `run-doc.sh` は、3変数を設定し、`CARGO_TARGET_DIR` などの関係変数を外したうえで、掲載の起動コマンド（`launch48.sh`）を複製のルートで起動する。次の記録を加えた。
    - 自身のPID・PGID・SID と開始時刻（`run-doc.start`）
    - TERM・HUPを受けたら時刻を `run-doc.log` に書くトラップ
    - 開始・終了時の `df -PT`・`df -Pi`
    - 終了コード・終了時刻と、終了時の同じPGIDのプロセス表（`run-doc.exit`）
  - 起動時には `BASH_ENV=fmt-observe56.sh` を与えた。このフックは `$0` が `target/plugin-audit.*` のときだけ有効になり、自分の `BASH_ENV` を外す。DEBUGトラップで、fmt工程の `record` 内の5点の時刻を実行ディレクトリの外の `target/checker56/fmt-observation/boundaries.tsv` に書く。5点は、`printf 'START …'`・`rc=0`・`/usr/bin/time`・`printf 'END …'`・`(( rc ))` の各直前である。`test ! -s "$run_dir/fmt.log"` に達したところでトラップを解除する。
  - **起動前の確認：** 掲載の `record` 関数をそのまま使った模擬駆動を試した（`out/hooktest/`）。5点が記録され、`timeline` はSTART／END行だけで、模擬駆動のSHA-256は実行前後で同じだった。名前が一致しない別名のスクリプトでは、フックは何も書かなかった。保存先に `boundaries.tsv` がないことも、起動前に確かめた。
  - **バイト列の不変：** 生成された `plugin-audit.XQEWdcUz`（`before=0`、完了後のコピー数1）のSHA-256は `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98`。実装者の `assembled.sh`・`plugin-audit.rm9GITIu` とも一致した。`timeline` はSTART／END行の44行だけで、それ以外の行は0。
- **実装者の作業場所：** `target/batch56/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

### 起動と終了の記録（留意1への対応）

| 試行 | 起動方式と呼び出し側の即時戻り値 | 駆動本体 | 本体の終了コード |
|---|---|---|---|
| 1回目（`attempt1/`） | Claude CodeのBashツールの背景実行で `setsid -w bash run-doc.sh`。即時戻り値はタスクID `bpmf6hhui`（終了コードなし、00:50:57 UTC） | PID・PGID・SID 583031、00:50:55開始 | `rc=127`（00:50:56 UTC）。`setsid -w` の戻り値も127。build工程で `/usr/bin/time: cannot run cargo` |
| 2回目（採用） | 同じ方式。即時戻り値はタスクID `bt8d20d5l`（終了コードなし、00:51:27 UTC） | PID・PGID・SID 585359、00:51:24開始 | `rc=0`（02:46:40 UTC）。`setsid -w` の戻り値も0 |

`setsid -w` は駆動の終了を待って、その終了コードを返す。そのため、呼び出し側の即時戻り値（タスクIDだけ）と、駆動本体の終了コード（`run-doc.exit` と `setsid -w` の戻り値）は別々に記録されている。

- **1回目の原因：** このセッションのPATHに `~/.cargo/bin` が含まれていなかった。`run-doc.sh` にPATHの追加だけを足し、新しい複製（`git clone --no-local`）と新しい検証先で2回目を起動した。1回目の複製・検証先（`batch40-check.sysL8Z7H`、`build` 1工程だけ、`before=0`）・ログは `target/checker56/attempt1/` にそのまま保存した。調べた結果は次のとおり（`out/04-attempt1.txt`）。
  - **外部終了：** なし。TERM・HUPの受信記録は0行。
  - **容量・書き込みエラー：** なし。`/tank` は6%・inode 1%で、該当するログ行は0。
  - **子プロセスの残存：** なし。PGID 583031 のプロセスは0件。
- **2回目の項目別確認：**
  - **外部終了：** なし。`run-doc.log` にTERM・HUPの受信記録はない。
  - **容量・書き込みエラー：** なし。開始時・終了時とも `/tank` の使用率は6%、inodeは1%。`run-doc.log` と全工程ログに、容量・クォータ・I/O・書き込みエラーの行は0。
  - **子プロセスの残存：** なし。終了時の `run-doc.exit` に載っているのは、ラッパー自身と、その記録用の `ps`・`tr`・サブシェルだけだった。02:46:49 UTC と 02:53:36 UTC の再確認でも、PGID 585359 のプロセスは0件。
  - 22工程すべてについて、開始・終了の対があることを確認した。
- 指定起点の比較（`o56.sh`）と pip の試験（`pipneg.sh`）は、駆動の終了後に直列で実行し、どちらも終了コード0だった。

## 本バッチの中身

`2a4df4e..6307182` は3コミット・3ファイル。差分は追加239行・削除0行で、`git diff --check` は空だった。

| コミット | ファイル | 追加 | 削除 |
|---|---|---:|---:|
| `522e972` | `docs/BATCH56_INSTRUCTIONS.md` | 25 | 0 |
| `0b94eda`（実装） | `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 20 | 0 |
| `6307182` | `WORKLOG.md` | 194 | 0 |

- **変更のないもの：** `crates/`、`services/`（`requirements.txt` の固定値と期限値を含む）、`tests/`、`Cargo.*`、`docs/schemas` の差分は0件。指示書の変更範囲どおり。
- **既存部分の保持：** 結果文書（156,032バイト）は指定起点の149,946バイトを、`WORKLOG.md`（641,617バイト）は指定起点の611,709バイトを、それぞれ先頭にバイト一致で含む。追記だけである。
- **内部リンク：** 追記部分のリンク16本を確かめた（`tools/links.py`・`out/11-links.txt`）。内部リンク15本は、すべて実在するファイルと見出しを指していた。外部リンクは、実装コミットへのGitHubリンク1本だけ。
- **留意1（起動と終了コードの区別）：** 新節「第56バッチ以降の起動記録と監査プローブの名前なし行」は、次のことを定めている。
  - 呼び出し側の起動方式・時刻・即時戻り値と、駆動側のPID・PGID・開始と終了の時刻・終了コードを、別々に保存すること。
  - 外部終了・容量と書き込みエラー・子の残存の3項目を、証拠ごとに記録すること。採取できなかったものは「未確認」とすること。
  - 中断時は元の試行を保存し、両試行を併記すること。

  第55バッチの記述（PID・PGID 3476610、`rc=0`、背景タスクの終了コード1）は、[第55バッチ判定](REVIEW_BATCH55.md) の留意1と一致した。

  実装者の記録も、この区別に沿っていた。
  - 起動側（tmux、PID・PGID 4178162）の即時戻り値は0。
  - `run.sh`（PID 4178181・PGID 4178175）の `driver.exit` は0。`launch.sh` の `wait` が回収した値も0。
  - `lifecycle/signals.tsv` は0行で、`launcher.log` にTERM・HUPはない。
  - `completion.json` の記録：開始・終了時の使用率6%・inode 1%、書き込みと `fsync` は成功、971標本・1,465組。終了後2回の残存は0件、読み取り不能も0件。
- **留意2・3（監査プローブを含む名前なし行）：** 新節とWORKLOGは、製品回帰の両方式と監査プローブを同じ表に載せている。実装者の `product-unnamed.json` も、`bpf`・`plain`・`focused` の3試行を、件数・型別内訳（0件を含む）とともに収録している。
  - 第55バッチ実装側の生トレースを判定側の `tracecount.py` で数え直した（`out/10-impl55-traces.txt`）。新節の引用（`product-bpf.trace` の453行目 PID 2959314・593行目 PID 2980044、`focused.trace` の1行目 PID 3233606、いずれも `???( <detached ...>`・後続なし。無効方式は0行。名前付き `connect`・`bind` は0）と一致した。
- **留意4・5（サービスとwheel）：** 新節は次の点を引き継いでいる。
  - 失敗方式だけの再実行は実地では未観測で、確認は第47バッチの制御試験に限られること。
  - 開始時の負荷標本と、期限（40・12・18・25秒）の余裕を区別すること。
  - 固定値の根拠は手元のwheelで、配布元の公表値とは未照合であること。
  - 変異試験は、pipの否定試験2件と、別に記録する対照1件であること。

  引用値（第55バッチ判定側の15.83・14.48、800.855秒・813.588秒）は、第55バッチ判定の記載と一致した。
- **留意6（一時領域）：** 監督側への申し送りが新節に書かれている。今回の依頼文と `temp-filesystems.txt` は、その手順どおりだった。
- **自己検証の対象：** `source-verification.json` の7ファイルについて、`git show 0b94eda:<path>` から再計算したSHA-256とバイト数が全件一致した。HEAD `0b94edac…`、ツリー `460a12ea…`、index・worktreeの差分0も記録されている。

## 受け入れ条件の実測

### 判定側の実行（2回目の試行）

ディレクトリは `target/checker56/src/target/batch40-check.Eweq02d4`。実行期間は 00:51:24〜02:46:40 UTC で、`run-doc.exit` は `rc=0`。

実行中は、別の作業（`chrome` など）でホストの負荷が高かった。各工程の開始時の1分負荷は10.77〜18.67だった。

| 項目 | 実測 |
|---|---|
| 工程 | `timeline` は掲載22工程で、開始・終了22組。すべて終了コード0で（`.time` の終了コードとも一致）、時刻順に並び、重なりはない。 |
| 組み立て | 組み立て前の複製に `target` はなかった。`plugin-audit.XQEWdcUz.before` は `before=0` で、完了後のコピーは1個。 |
| 全体ビルド | 事前不在：`absent …/batch40-check.Eweq02d4/target`（00:51:24.967 UTC）。<br>`cargo build --locked --workspace` は359.82秒・終了コード0、`Compiling` は177行。<br>掲載起点 `ccbfad0` のビルド：307.18秒・終了コード0、176行。 |
| 書式・警告 | `cargo fmt --check` の出力は0 B。<br>Clippy（`--all-targets -D warnings`）は126.91秒・終了コード0で、`warning`／`error` 行は0。 |
| 製品回帰 | seccompあり：開始時 load 14.09、1,835.89秒、**220件成功**・失敗0・無視0。<br>seccompなし：開始時 14.59、2,069.51秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査プローブは開始時 12.82、198.61秒で **23件成功**。 |
| 固定3原稿 | `office-inspect` と実stdioの双方で、次の値だった。<br>`weekly-report.jmd`：`18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>`invoice.jsheet`：`9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>`proposal.jslide`：`bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`<br>掲載起点の出力も同じ値。 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>今回・掲載起点の双方が `docs/schemas/mcp-tools.json` と全バイト一致した。 |
| 掲載起点 `ccbfad0` との実stdio比較 | 3試行とも6応答・34ツール・33,478バイトで全バイト一致（`cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。トレースは connect／bind／名前なしとも0。<br>`compare_stdio.py` は、6応答をすべて受信してから `stdin.close()` する（65行目）。 |
| 指定起点 `2a4df4e` との比較 | 掲載手順の終了後、直列で実施した（`o56.sh`・`out/12-o56.txt`、02:46:55〜02:53:18 UTC）。<br>`git archive 2a4df4e` を別のビルド先でビルド：343.41秒・終了コード0、176行。<br>レジストリは88,499バイトで、schemaと一致。固定3原稿のハッシュも3件とも一致した。<br>今回の `office-mcp` との実stdio比較は、3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。<br>固定出力・比較のトレース4本は、connect／bind／名前なしとも0。 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成13個・SQL 18本がすべて終了コード0。数値判定4行は従来どおりで、両組で同一。<br>SQLの接続元PIDは両組とも18個で、各2回・計36回。`SIGCHLD` を受けたSQLiteの子18個と対応した。 |
| 文書出力の決定性 | 登録簿の出力65パスのうち39パスが、次の6組でバイト一致した（`tools/replaycmp.py`・`out/17-replay.txt`）。<br>第56の判定側・実装側、第55の実装側の、それぞれ2組。<br>一致しない26パスは、各登録簿の `.office-plugin-registry.sqlite3` と `.office-actors.json`（各13）だけで、従来と同じ。<br>数値判定とSQL出力（登録簿パスを正規化）は、6組すべてで同一だった。 |
| 文書の通信 | 数値判定・登録簿作成の各トレースは 0／0／0。<br>SQLは各組36回で、すべて `AF_UNIX /var/run/nscd/socket` の `-1 ENOENT`。 |
| venv | `inputs.log` に事前不在を記録（02:19:05.954 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成5.62秒、導入12.33秒、`pip check` 0.63秒で、いずれも終了コード0。<br>`pip check` の結果は `No broken requirements found.`。各ログに警告行は0。<br>導入は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。 |

### fmtの工程区間と記録処理（判定側の同一試行）

`timeline` の値は `START fmt 00:57:27.297969555`、`END fmt 0 00:57:28.263172056` UTC。工程区間は **0.965202501秒**、`fmt.time` は **0.93秒**（終了コード0）で、差は **0.035202501秒**。`fmt.log` は0バイト。

5点の観測時刻と工程区間の端点は、記録順に並んでいた。計算は `tools/span.py` で、ナノ秒の整数で行った（`out/18-fmt.txt`）。

| 区間 | 全区間（秒） | 工程区間に含む分（秒） |
|---|---:|---:|
| 開始行の記録（`printf 'START …'` 直前〜`rc=0` 直前） | 0.015473 | 0.004023445 |
| 記録後〜`/usr/bin/time` の直前 | 0.000197 | 0.000197 |
| `/usr/bin/time` の直前〜終了行の記録直前（実測0.93秒を引いた残り） | 0.947610（0.017610） | 0.017610 |
| 終了行の記録（`printf 'END …'` 直前〜`(( rc ))` 直前） | 0.020356 | 0.013372056 |

- 工程区間に含む4項の和は0.035202501秒で、差と一致した。開始記録の冒頭0.011449555秒と終了記録の末尾0.006983944秒は、工程区間の外にある。
- 第53バッチ実装側の約5秒差は、今回も再現しなかった。
- 観測値は `timeline` に書き足していない。`timeline` は `timeline.raw` を兼ね、START／END行だけである。観測ファイルは `fmt-observation/boundaries.tsv`。

### 製品と監査プローブの名前なし行（判定側の `tracecount.py` による方式・試行別の集計）

名前付き `connect`・`bind` は開始行で数え、分割は同じPIDの再開行と結んだ。名前なし行は、別PIDの行を飛ばして、同じPIDの最初の記録で分類した。

| 対象・方式・試行 | 生トレース | 行数 | 名前付き `connect`／`bind` | 名前なし | SIGKILL型 | その他 | 後続なし |
|---|---|---:|---:|---:|---:|---:|---:|
| 製品回帰・seccomp有効・初回 | `product-bpf.trace` | 1,092 | 0／0 | 0 | 0 | 0 | 0 |
| 製品回帰・seccomp無効・初回 | `product-plain.trace` | 838 | 0／0 | 0 | 0 | 0 | 0 |
| 監査プローブ・seccomp有効・初回 | `focused.trace` | 91 | 0／0 | 0 | 0 | 0 | 0 |

判定側の製品・監査プローブの3試行には、名前なし行が1行もなかった（0件）。固定出力と比較のトレースも0件である（掲載起点4本、指定起点4本）。子プロセスを含めて、名前付きの通信は0回。

### サービス回帰

| 方式・試行 | 開始時 load（1・5・15分） | strace込み | unittest | 結果 |
|---|---|---:|---:|---|
| seccomp無効・初回 | 13.13／14.49／17.86 | 817.03秒 | 814.196秒 | **39件成功**・失敗／エラー／スキップ0 |
| seccomp有効・初回 | 16.98／17.15／17.69 | 810.49秒 | 806.581秒 | **39件成功**・失敗／エラー／スキップ0 |

- どちらも初回で成功し、再実行は0回。全試行は上の2件だけである（`service-attempts/{plain,bpf}/` はどちらも `1` だけ）。
- `sys.executable` は複製内の新規venv（`target/checker56/src/target/batch18/venv/bin/python`）だった。`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）。
- `result.json` は両方式とも `network_ok: true`・`external: 0`・`unresolved: 0`。分割された `connect` は0件。
- 名前なし行は、無効方式に1行あった。`network.trace` の217行目、PID 1027478 の `???( <unfinished ...>` で、直後の218行目が同じPIDの `+++ killed by SIGKILL +++` だった。分類はSIGKILL型で、`result.json` の `unnamed: 1` と一致する。有効方式は0行。

| 呼び出し | 宛先 | 戻り値 | 回数（各方式） |
|---|---|---|---:|
| `connect` | `127.0.0.1` | `EINPROGRESS` | 22 |
| `connect` | `/var/run/nscd/socket` | `ENOENT` | 8 |
| `bind` | `127.0.0.1` | `0` | 4 |
| `bind` | `::1` | `0` | 18 |

### 外部接続

- 判定側の掲載22工程の全トレース18本を確かめた。`AF_UNIX` を含む生の行は88行で、その内訳はサービス8＋8、文書36＋36。`tracecount.py` が解釈した宛先88件と、行単位で一致した。すべて `connect(…sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` で、nscd以外の宛先は0。人手で特定すべき宛先はなかった。
- IPの宛先は、`127.0.0.1` が52行、`::1` が38行だけだった。`::1` にはvenvの作成・導入の `bind` 各1を含む。
- 指定起点との比較のトレース4本と、pip試験のトレース3本（各 `bind ::1` 1件だけ）にも、外部宛先はない。
- 製品・サービス・文書とも、外部接続は0回。

### wheel 46件の三者照合と否定試験

自作の `tools/wheelcheck.py` で照合した（`out/16-wheel-own.txt`・`out/09-wheel-impl.txt`）。`requirements.txt` の固定46件の期待値を、`target/batch18/wheels` の元ファイル全体から再計算したSHA-256と、`install.json` に記録されたpipの値と突き合わせた。

| 照合 | 結果 |
|---|---|
| requirements の固定46件と元wheelからの再計算値 | 46件中 **一致46**。wheelは46個で、未使用のwheelなし。`--require-hashes` あり。 |
| 判定側の `install.json` | 46件すべてで、期待値・再計算値・pipの値の三者と、版・URLが一致。 |
| 実装者の `install.json` と `pip-hash/original/report.json` | 同じく46件すべてで三者が一致。 |

否定試験は `pipneg.sh`・`out/13-pipneg.txt` に記録した。新規の作業用venv（`neg/`、/tank）で、オフラインの `pip install --dry-run --ignore-installed` を3通り実行した。

| 入力 | 結果 |
|---|---|
| 提出どおりのファイル（対照） | 差分0行。終了コード0で、46件を解決した。 |
| `langgraph` のハッシュを1文字だけ変えたもの（`312f…`→`412f…`） | 終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。 |
| `idna` の `--hash` を外したもの | 終了コード1、`Hashes are required in --require-hashes mode`。 |

否定試験2件は、どちらも意図した理由で拒否された。各試行のトレースは connect 0・bind 1（`::1`）・名前なし0だった。

### 実装者の記録の数え直し

対象は `target/batch56/src/target/batch40-check.xsjqZuT4` で、読むだけにとどめた。

- **工程と区間（`tools/stagetable.py`・`out/06-impl-stages.txt`）：**
  - `timeline` は30組で、すべて終了コード0、時刻順で重なりはない。内訳は掲載22、指定起点比較5、pip 3。
  - WORKLOGの工程表30行（開始・終了・工程区間・コマンド実測・終了コード・load・CPU最上位プロセス）は、生の `timeline`・`*.time`・`*.load` から再計算した値と全行一致した。
  - `timeline` と `timeline.raw` は60行で全バイト一致し、START／END以外の行は0。`timeline.driver.raw`（54行）は、その先頭部分と一致した。
- **駆動：**
  - 追加区間は `run.sh` の78–108行で、`origin56-fragment.sh` と一致した。
  - この区間を除いた全文のSHA-256は `c744aff4…` で、`assembled.sh`・`plugin-audit.rm9GITIu`（`before=0`）、判定側の生成物と一致した。
  - `run.sh` と `driver-without-observer.sh` は、ともに `98d7fd38…` で、観測の前後で変わっていない。
- **fmtの計時：**
  - `fmt-observation/boundaries.tsv` の5点と `timeline` の端点から再計算した。工程区間は0.914431092秒、実測は0.90秒、差は0.014431092秒。
  - 内訳は、開始記録の区間内分0.003759775、受け渡し0.000241、計時残り0.003579、終了記録の区間内分0.006851317。区間外は0.011839225・0.002843683。いずれもWORKLOGの表と一致した。
- **ビルド・書式・製品回帰：**
  - 製品回帰は両方式とも220／0／0（`test result` 18行の合計）、監査プローブは23。
  - 生トレース25本を `tracecount.py` で数え直した（`out/05-impl-traces.txt`）。製品両方式・監査プローブ・固定出力・比較・文書・サービス・venv・pip試験の全本で、名前なし行は0。製品・監査プローブ・比較の名前付き `connect`・`bind` も0で、`product-unnamed.json` の3試行と一致した。
- **サービス回帰：**
  - 両方式とも初回で39件成功し、再実行は0回。
  - connect 30・bind 22（宛先と戻り値は判定側と同じ内訳）、名前なし0、分割0。
  - 開始時の load は無効23.48、有効13.98。unittestは943.124秒・717.308秒。
- **通信と出力：**
  - `AF_UNIX` は25本のトレースで88件、すべてnscdの `ENOENT`。`unix-destinations.tsv` の88件と一致した。
  - SQLの接続元PIDは、両組とも18個で各2回。
- **pip試験：**
  - `pip-hash/{original,flipped,missing}` の終了コードは0／1／1で、拒否理由は判定側と同じ。
  - 実装者の `install.json` と、正規ファイルの報告の三者照合は、いずれも46／46。
- **push記録：** `push-verification.json` に、実装 `0b94eda`（22:05:48 UTC）と反映記録 `6307182`（00:45:46 UTC）のそれぞれについて、三者一致・porcelain空・`push_rc` 0が記録されている。判定開始時に、判定側でも `6307182` の三者一致を確認した。

## 指摘・留意（判定を変えないもの）

1. **判定側の1回目の試行は、判定側の環境不備で失敗した。**
   1回目は、セッションのPATHに `~/.cargo/bin` がなかったため、build工程で `cargo` を起動できなかった（終了コード127、00:50:56 UTC）。製品や手順の問題ではない。
   - 1回目の試行は `attempt1/` にそのまま保存した。外部終了・容量と書き込みエラー・子の残存は、いずれもなかった。
   - PATHだけを足し、新しい複製と検証先で再実行した。報告の数字は、すべて2回目（00:51:24開始、22工程完走）による。
   - 今後の判定依頼では、設定済みシェルのPATHにツールチェーンが含まれることも、起動前に確かめるとよい。
2. **製品以外のトレースには、名前なし行が出た。**
   判定側のサービス無効方式に、名前なし行が1行あった（217行目、PID 1027478、SIGKILL型）。また、venv作成の `create.trace` に3行あった（18行目 PID 973714 と19行目 PID 973712 が `<unfinished ...>`、20行目 PID 973711 が `<detached ...>`。いずれも後続なし）。
   - どちらも製品回帰・監査プローブの対象外で、名前付きの通信と宛先の確認には影響しない。外部接続の判定も変わらない。
   - 製品と監査プローブの名前なし行は、判定側・実装側とも0件だった。第55バッチの実装側（有効方式2行、監査プローブ1行）とは異なり、件数は新節のとおり実行ごとの観測値である。
3. **失敗した方式だけを再実行する経路は、今回も実地では未観測。**
   サービス開始時の1分負荷は、判定側で無効13.13・有効16.98、実装側で23.48・13.98だった。どちらも初回で39件成功している。いずれも一時点の標本である。子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒の高負荷時の余裕は、引き続き後続の確認事項とする。
4. **固定値の根拠はローカルのwheel集合。**
   配布元の公表値との照合はしていない。変異試験は、pipハッシュの否定試験2件（と対照1件）だけである。

## 保存物（`target/checker56/`）

| 区分 | ファイル |
|---|---|
| 依頼・一時領域の確認 | `INSTRUCTION.md`、`temp-filesystems.txt`、`out/01-start.txt` |
| 複製と起動 | `out/02-clone.txt`（1回目）、`out/02b-clone.txt`（採用）、`out/03b-launch-caller.txt`、`out/19-end.txt` |
| 1回目の試行（不採用） | `attempt1/`（`run-doc.*`・`launch-caller.txt`・`src/`）、`out/04-attempt1.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.start`、`run-doc.log`、`run-doc.exit`、`launch48.sh`・`doc-script.sh`・`service-section.sh`・`venv-section.sh`（抜き出し）、`out/14-own.txt`、`out/15-own-traces.txt`、`out/own-traces.json` |
| fmt観測 | `fmt-observe56.sh`、`fmt-observation/boundaries.tsv`、`out/hooktest/`、`tools/span.py`、`out/18-fmt.txt` |
| 指定起点との比較 | `o56.sh`、`o56/`、`out/12-o56.txt` |
| wheel照合と否定試験 | `tools/wheelcheck.py`、`out/16-wheel-own.txt`、`out/09-wheel-impl.txt`、`pipneg.sh`、`neg/`、`out/13-pipneg.txt` |
| 数え直し | `tools/tracecount.py`、`tools/stagetable.py`、`tools/replaycmp.py`、`tools/sqlpids.py`、`tools/links.py`、`out/05`〜`11`、`out/17-replay.txt` |
