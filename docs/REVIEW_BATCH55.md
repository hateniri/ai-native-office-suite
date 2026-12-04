# 第55バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `0bfa15f78e4548883bb6bbf5e7ac76628e0daaef` を判定した。この範囲には、指示書 `2e8d5d0768e05667da754c3eacbbceb6c6a44352`、実装 `3c982e0e3bffe26542656dd22224fbf9b697af8f`、反映記録 `0bfa15f` が含まれる。起点は第54バッチ判定記録 `a90441f3bd1e3e503c096b6c86260bdc98bd4e56`。

判定は [第55バッチ指示書](BATCH55_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で掲載手順を無改変のまま初回から直列に実行し、受け入れ条件をすべて実測した。判定側の実行は1回で完走し、中断はなかった。実装者の保存ログ・トレースも、自作の集計で数え直した。NGに当たる事項は見つからなかった。判定を変えない留意点は末尾に記す。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker55/` に置いた（依頼は `target/checker55/INSTRUCTION.md`）。
  - 開始時（2026-12-04 19:38:31 UTC）に、作業リポジトリのHEAD・`origin/main`・`ls-remote` が `0bfa15f…` で一致し、porcelainは0行だった（`out/01-start.txt`）。
  - 判定に使った複製は `src` で、`git clone --no-local` で作った。HEADは `0bfa15f` に固定し（19:38:54 UTC）、未追跡ファイルを含めてporcelainは0行、`target` はなかった（`out/02-clone.txt`）。実行後（21:39:44 UTC）もHEADは同じで、porcelainは0行だった（`out/15-end.txt`）。
- **一時領域：**
  - セッションの環境変数 `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` は、起動時からそれぞれ `target/checker55/{cargo,claude-tmp,own-tmp}` を指していた。3パスとも `realpath -e` で実在し、`df -PT` で `/tank`（zfs）上にあった。`temp-filesystems.txt` の3パスと一致し、全コマンドがこの設定で動いた。
  - この3パス以外の一時領域には、参照・一覧・存在確認を含めて一切触れていない。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を、行範囲で抜き出した（`doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`）。
  - 4本とも第54バッチ判定時の抜き出しとバイト一致した。HEADの結果文書は、指定起点の144,060バイトを先頭にそのまま含んでいる。コードフェンスは指定起点と同じ48行で、新節にはフェンスがない。そのため、組み立て処理の正規表現が拾う対象は変わらない。
- **駆動：**
  - `run-doc.sh` は、3変数を設定し、`CARGO_TARGET_DIR` などの関係変数を外したうえで、掲載の起動コマンド（`launch48.sh`）を複製のルートで起動する。TERM・HUPを受けたら時刻を記録するトラップと、開始時の `df -PT`・`df -Pi` の記録を加えた。
  - 起動時には `BASH_ENV=fmt-observe55.sh` を与えた。このフックは `$0` が `target/plugin-audit.*` のときだけ有効になり、自分の `BASH_ENV` を外す。fmt工程の `record` 内の5点の時刻を、DEBUGトラップで実行ディレクトリの外の `target/checker55/fmt-observation/boundaries.tsv` に書く。`test ! -s "$run_dir/fmt.log"` に達したところでトラップを解除する。
  - **起動前の確認：** 掲載の `record` 関数をそのまま使った模擬駆動を `own-tmp` に置いて試した（`out/hooktest/`）。5点が記録され、`timeline` はSTART／END行だけで、模擬駆動のSHA-256は実行前後で同じだった。名前が一致しない別名のスクリプトでは、フックは何も書かなかった。保存先 `fmt-observation/` に `boundaries.tsv` がないことも起動前に確かめた。
  - **バイト列の不変：** 生成された `plugin-audit.AKDKDC7m`（`before=0`、完了後のコピー数1）のSHA-256は `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98`。フックなしで組み立て直したもの、実装者の `assembled.sh` とも全バイト一致した（`out/11-driver-noobs.txt`）。`timeline` はSTART／END行の44行だけで、それ以外の行は0。
- **実装者の作業場所：** `target/batch55/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

## 本バッチの中身

`a90441f..0bfa15f` は3コミット・3ファイル。差分は追加225行・削除0行で、`git diff --check` は空だった。

| コミット | ファイル | 追加 | 削除 |
|---|---|---:|---:|
| `2e8d5d0` | `docs/BATCH55_INSTRUCTIONS.md` | 25 | 0 |
| `3c982e0`（実装） | `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 16 | 0 |
| `0bfa15f` | `WORKLOG.md` | 184 | 0 |

- **変更のないもの：** `crates/`、`services/`（`requirements.txt` の固定値と期限値を含む）、`tests/`、`Cargo.*`、`docs/schemas` の差分は0件。指示書の変更範囲どおり。
- **既存部分の保持：** 結果文書（144,060バイト）と `WORKLOG.md`（583,788バイト）は、どちらも指定起点の内容を先頭にバイト一致で含む。追記だけである。
- **内部リンク：** 追記部分のリンク17本のうち、内部リンク16本はすべて実在するファイルと見出しを指していた（`links.py`・`out/09-links.txt`）。外部リンクは実装コミットへのGitHubリンク1本だけ。
- **留意1（中断と再実行の区別）：** 新節「第55バッチ以降の中断記録とfmt観測の保存先」に、次のことが書かれている。
  - 第54バッチ判定の1回目（13:59:27 UTC開始、14:00:34 UTCにSIGTERM）と、2回目（14:01:25 UTC開始、22工程完走、実測に採用）の区別。
  - 外部終了・容量と書き込みエラー・子の残存を項目ごとに調べ、証拠がなければ「未確認」とすること。
  - 両試行の時刻・場所・工程数と、採用した試行を併記すること。

  第54バッチ判定文書の記載と一致した。WORKLOGには「今回の直列再検証は中断なし」と明記されている。実装者の `driver.exit`・`pip-cases.exit`・`launcher.exit`・`exit` はすべて0で、`launcher.log` にTERM・HUPの受信記録はなかった。
- **留意2（fmt観測）：** 新節は、観測値を実行ディレクトリの外に書き、`timeline`・`timeline.raw` はSTART／END行だけとする手順を定めている。引用値は判定側の `span.py`（ナノ秒の整数計算）で数え直した結果と一致した（`out/04-hist54.txt`）。
  - 第53バッチ実装側：差4.983688719秒（工程区間9.873688719秒、実測4.89秒）
  - 第54バッチ実装側：0.019197721秒
  - 第54バッチ判定側：0.024983783秒

  約5秒差の原因は「未特定」と明記されている。
- **留意3（名前なし行）：** 新節とWORKLOGは第54バッチの値を、実装側有効方式1行（284行目、PID 1468834、`???( <detached ...>`、後続なし）、実装側無効方式・判定側両方式0行と引用している。判定側の `unnamed.py` で第54バッチの生トレース4本を数え直した結果と一致した。名前付き `connect`・`bind` は4試行とも0。
- **留意4・5（再実行と期限、wheelと変異試験）：** 次の点が新節とWORKLOGの引き継ぎに入っている。引用値（第54バッチ判定側の開始時負荷14.74・15.99、unittest 934.630秒・867.951秒）は、生記録から数え直した値と一致した。
  - 再実行経路は未観測で、確認は第47バッチの制御試験に限られること。
  - 負荷標本と期限の余裕（40・12・18・25秒）を区別すること。
  - 固定値の根拠はローカルのwheelで、配布元の公表値とは未照合であること。
  - 変異試験は、pipの否定試験2件と、別に記録する対照1件であること。
- **留意6（一時領域）：** 監督側への申し送りが新節に書かれている。今回の依頼文と `temp-filesystems.txt` は、その手順どおりだった。
- **自己検証の対象：** `source-verification.json` の7ファイルについて、`git show 3c982e0:<path>` から再計算したSHA-256とバイト数が、全件一致した。HEAD `3c982e0…`、ツリー `29667e54…`、index・worktreeの差分0も記録されている。

## 受け入れ条件の実測

### 判定側の実行

ディレクトリは `target/checker55/src/target/batch40-check.BhGmGE8m`。`run-doc.exit` は `rc=0`、実行期間は 19:40:15〜21:32:22 UTC。この実行に中断はなく、TERM・HUPの受信記録もない。終了後に駆動のプロセスグループ（PGID 3476610）に属するプロセスは0だった。

実行中は、別の作業（`chrome` など）でホストの負荷が高かった。各工程の開始時の1分負荷は12.24〜18.37だった。

| 項目 | 実測 |
|---|---|
| 工程 | `timeline` は掲載22工程で、開始・終了22組。すべて終了コード0で、時刻順に並び、重なりはない。 |
| 組み立て | 組み立て前の複製に `target` はなかった。`plugin-audit.AKDKDC7m.before` は `before=0`で、完了後のコピーは1個。 |
| 全体ビルド | 事前不在：`absent …/batch40-check.BhGmGE8m/target`（19:40:15.801 UTC）。<br>`cargo build --locked --workspace` は399.91秒・終了コード0、`Compiling` は177行。<br>掲載起点 `ccbfad0` のビルド：319.15秒・終了コード0、176行。 |
| 書式・警告 | `cargo fmt --check` の出力は0 B。<br>Clippy（`--all-targets -D warnings`）は152.68秒・終了コード0で、`warning`／`error` 行は0。 |
| 製品回帰 | seccompあり：開始時 load 16.59、1,906.03秒、**220件成功**・失敗0・無視0。<br>seccompなし：開始時 14.09、1,737.51秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査プローブは開始時 12.24、218.34秒で **23件成功**。 |
| 固定3原稿 | `office-inspect` と実stdioの双方で、次の値だった。<br>`weekly-report.jmd`：`18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>`invoice.jsheet`：`9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>`proposal.jslide`：`bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`<br>掲載起点の出力も同じ値。 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>今回・掲載起点の双方が `docs/schemas/mcp-tools.json` と全バイト一致した。 |
| 掲載起点 `ccbfad0` との実stdio比較 | 3試行とも6応答・33,478バイトで全バイト一致（`cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。トレースは connect／bind／名前なし 0。<br>`compare_stdio.py` は、6応答をすべて受信してから `stdin.close()` する（65行目）。 |
| 指定起点 `a90441f` との比較 | 掲載手順の終了後、直列で実施した（`o55.sh`・`o55.txt`、21:32:41〜21:38:40 UTC）。<br>`git archive a90441f` を別のビルド先でビルド：320.70秒・終了コード0、176行。<br>レジストリは88,499バイトで、schemaと一致。固定3原稿のハッシュも3件とも一致した。<br>今回の `office-mcp` との実stdio比較は、3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。<br>固定出力・比較のトレース4本は connect／bind／名前なし 0。 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成13個・SQL 18本がすべて終了コード0。数値判定4行は従来どおりで、両組で同一。<br>SQLの接続元PIDは、両組とも `SIGCHLD` を受けたSQLiteの子18個と一致した。 |
| 文書出力の決定性 | 出力136ファイルのうち84ファイルが、次の4実行でバイト一致した（`replaycmp.py`・`out/14-replay.txt`）。<br>第55の判定側・実装側、第54の判定側・実装側。<br>一致しない52ファイルは、各登録簿の `.office-plugin-registry.sqlite3` と `.office-actors.json`（各26）だけで、従来と同じ。 |
| 文書の通信 | 数値判定・登録簿作成の各トレースは 0／0／0。<br>SQLは各組36回で、すべて `AF_UNIX /var/run/nscd/socket` の `-1 ENOENT`。 |
| venv | `inputs.log` に事前不在を記録（21:04:53.559 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成5.88秒、導入15.54秒、`pip check` 0.70秒で、いずれも終了コード0。<br>`pip check` の結果は `No broken requirements found.`。各ログに警告行は0。<br>導入は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。<br>venv構築のトレースは、作成 0／1／0、導入 0／1／0、確認 0／0／0。bindはどちらも `::1`。 |

### fmtの工程区間と記録処理（判定側の同一試行）

`timeline` の値は `START fmt 19:46:58.321168585`、`END fmt 0 19:46:59.816101716` UTC。工程区間は **1.494933131秒**、`fmt.time` は **1.47秒**（終了コード0）で、差は **0.024933131秒**。`fmt.log` は0バイト。5点の観測時刻と工程区間の端点は、記録順に並んでいた（`out/12-fmt.txt`）。

| 区間 | 全区間（秒） | 工程区間に含む分（秒） |
|---|---:|---:|
| 開始行の記録（`printf 'START …'` 直前〜`rc=0` 直前） | 0.021245 | 0.009300415 |
| 記録後〜`/usr/bin/time` の直前 | 0.000247 | 0.000247 |
| `/usr/bin/time` の直前〜終了行の記録直前（実測1.47秒を引いた残り） | 1.476861（0.006861） | 0.006861 |
| 終了行の記録（`printf 'END …'` 直前〜`(( rc ))` 直前） | 0.011544 | 0.008524716 |

- 工程区間に含む4項の和は0.024933131秒で、差と一致した。開始記録の冒頭0.011944585秒と終了記録の末尾0.003019284秒は工程区間の外にある。
- 第53バッチ実装側の約5秒差は、第55バッチの実装側（0.018842104秒）でも判定側（0.024933131秒）でも再現しなかった。その原因は引き続き未特定である。
- 観測値は `timeline` に書き足していない。生の `timeline`（`timeline.raw` を兼ねる）と `fmt.time` の両値、観測ファイル `fmt-observation/boundaries.tsv` を、そのまま残した。

### 製品の名前なし行（判定側の `unnamed.py` による方式・試行別の集計）

| 方式・試行 | 生トレース | 行数 | 名前付き `connect`／`bind` | 名前なし | SIGKILL型 | その他 | 後続なし |
|---|---|---:|---:|---:|---:|---:|---:|
| seccomp有効・初回 | `product-bpf.trace` | 1,091 | 0／0 | 0 | 0 | 0 | 0 |
| seccomp無効・初回 | `product-plain.trace` | 843 | 0／0 | 0 | 0 | 0 | 0 |
| 監査プローブ | `focused.trace` | 91 | 0／0 | 0 | 0 | 0 | 0 |

判定側の試行には、名前なし行が1行もなかった（0件）。固定出力と比較のトレース（掲載起点・指定起点の計8本）も0件。子プロセスを含めて、名前付きの通信は0回。

### サービス回帰

| 方式・試行 | 開始時 load（1・5・15分） | strace込み | unittest | 結果 |
|---|---|---:|---:|---|
| seccomp無効・初回 | 15.83／14.05／13.37 | 803.88秒 | 800.855秒 | **39件成功**・失敗／エラー／スキップ0 |
| seccomp有効・初回 | 14.48／13.59／13.70 | 815.95秒 | 813.588秒 | **39件成功**・失敗／エラー／スキップ0 |

- どちらも初回で成功し、再実行は0回。全試行は上の2件だけである。
- `sys.executable` は複製内の新規venv（`target/checker55/src/target/batch18/venv/bin/python`）だった。`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）。
- `result.json` は両方式とも `network_ok: true`・`external: 0`・`unresolved: 0`。名前なし行は0だった。
- 名前付き通信は、方式ごとに次のとおり。
  - 無効方式には、分割された `connect` が1件あった。PID 3853172 の85→87行目で、`127.0.0.1` への `-1 EINPROGRESS`。開始行で1回と数えている。
  - 有効方式の分割は0件。

| 呼び出し | 宛先 | 戻り値 | 回数（各方式） |
|---|---|---|---:|
| `connect` | `127.0.0.1` | `EINPROGRESS` | 22 |
| `connect` | `/var/run/nscd/socket` | `ENOENT` | 8 |
| `bind` | `127.0.0.1` | `0` | 4 |
| `bind` | `::1` | `0` | 18 |

### 外部接続

- 判定側の掲載22工程の全トレース18本で、`AF_UNIX` は88行（サービス8＋8、文書36＋36）。`unixcheck.py` で生トレースの全行を確かめ、すべて `connect(…sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` だった。nscd以外の宛先は0で、人手で特定すべき宛先はなかった。
- IPの宛先は、`127.0.0.1` が52行、`::1` が38行だけ。指定起点との比較のトレース4本は、connect／bind／名前なしとも0。
- 製品・サービス・文書とも、外部接続は0回。

### wheel 46件の三者照合と否定試験

自作の `req_hash.py` で、`requirements.txt` の固定46件を `target/batch18/wheels` の元ファイル全体から再計算した（`wheel-check.txt`・`wheel-check-impl.txt`）。

| 照合 | 結果 |
|---|---|
| requirements の固定46件と元wheelからの再計算値 | 46件中 **一致46**・不一致0。未使用のwheelなし。`--require-hashes` あり。 |
| 判定側の `install.json` | 46件すべてで、期待値・再計算値・pipの値の三者と、版・URLが一致。 |
| 実装者の `install.json` | 同じく46件すべてで三者が一致。 |
| 判定側の `wheel_sha.py` | 判定側・実装者側とも、照合46・一致46・不一致0。ファイル名一覧のダイジェストは `43c92aa98cd80537` で、従来と同一。 |

否定試験は `hash-enforce.sh`・`hash-enforce.txt` に記録した。新規の作業用venv（`neg/`、/tank）で、オフラインの `pip install --dry-run` を3通り実行した。

| 入力 | 結果 |
|---|---|
| 提出どおりのファイル（対照） | 差分0行。終了コード0で、46件を解決した。 |
| `langgraph` のハッシュを1文字だけ変えたもの | 終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。 |
| `idna` の `--hash` を外したもの | 終了コード1、`Hashes are required in --require-hashes mode`。 |

否定試験2件は、どちらも意図した理由で拒否された。

### 実装者の記録の数え直し

対象は `target/batch55/src/target/batch40-check.JQrI6FCa` で、読むだけにとどめた。判定側の `verify.sh`・`unnamed.py`・`stagetable.py`・`unixcheck.py` で数え直した結果は、`verify-impl.txt` と `out/05`〜`08` に保存した。

- **工程と区間：**
  - `timeline.raw` は30組で、すべて終了コード0、時刻順で重なりはない。内訳は掲載22、指定起点比較5、pip 3。
  - WORKLOGの工程表の30行（開始・終了・工程区間・コマンド実測・終了コード・load・CPU最上位プロセス）は、生の `timeline`・`*.time`・`*.load` から再計算した値と全行一致した。
  - `timeline` と `timeline.raw` は60行で全バイト一致し、START／END以外の行は0。`timeline.driver.raw`（54行）はその先頭部分と一致した。`timeline-with-load.txt` から取り出したイベント列も `timeline` と全バイト一致した。
  - 追加区間は `run.sh` の78–108行で、`origin55-fragment.sh` と一致した。
  - この区間を除いた全文のSHA-256は `c744aff4…` で、掲載コマンドの生成物 `plugin-audit.lbwpknk6`（`before=0`）・`assembled.sh` と一致した。観測あり・なしの駆動 `run.sh`・`driver-without-observer.sh` は、ともに `481541f0…` だった。
- **fmtの計時：**
  - `fmt-observation/boundaries.tsv` の5点と `timeline` の端点から再計算した。工程区間は0.778842104秒、実測は0.76秒、差は0.018842104秒。
  - 内訳は、開始記録の区間内分0.005775852、受け渡し0.000336、計時残り0.005042、終了記録の区間内分0.007688252で、WORKLOGの表と一致した。観測値は `timeline` に書き足されていない。
- **ビルド・書式・製品回帰：**
  - ビルドは298.07秒、`Compiling` 177行（掲載起点176行）。fmtの出力は0 B、Clippyの警告は0。
  - 製品回帰は両方式とも220／0／0、監査プローブは23。
  - 名前なし行は、有効方式が2行だった。453行目のPID 2959314と、593行目のPID 2980044で、どちらも `???( <detached ...>`。同じPIDの後続記録はなく、「後続なし」に当たる。無効方式は0行。WORKLOGの表・`product-unnamed.json` と一致した。
  - 監査プローブの `focused.trace` には1行あった（留意2）。固定出力・比較の8本は0行。
- **サービス回帰：**
  - 両方式とも初回で39件成功し、再実行は0回。
  - connect 30・bind 22（宛先と戻り値は判定側と同じ内訳）、名前なし0、分割0。
  - 開始時の load は無効14.28、有効15.18。unittestは748.202秒・742.982秒。
- **通信と出力：**
  - `AF_UNIX` は、pip試験を含む全25本のトレースで88行で、すべてnscdの `ENOENT`。`unix-destinations.tsv` の88件と、ファイル・行番号・PIDで一致した。
  - `::1` は41行（掲載38、pip試験3）。pip試験の各トレースは connect 0・bind 1・名前なし0。
  - SQLのPIDは両組とも18個で一致した。
  - レジストリ、固定3原稿、比較の6応答・33,478バイトはいずれも一致した。指定起点 `a90441f` との比較3回も一致した。
- **pip試験：** `pip-hash/{original,flipped,missing}` の終了コードは0／1／1で、拒否理由は判定側と同じ。正規ファイルの報告46件は、配布名・版・URL・ハッシュが `install.json` と一致した。
- **wheel：** `install.json` の三者照合は46／46（上表）。
- **push記録：** `push-verification.json` に、実装 `3c982e0` と反映記録 `0bfa15f` のそれぞれについて、三者一致・porcelain空・`push_rc` 0が記録されている（17:05:43 UTC と 19:36:08 UTC）。判定開始時に、判定側でも `0bfa15f` の三者一致を確認した。

## 指摘・留意（判定を変えないもの）

1. **判定側の実行は中断なしの1回。**
   `run-doc.sh` は `setsid` で起動した。呼び出し側のシェルがプロセスグループの先頭だったため、`setsid` はforkして即座に戻った。その直後の `cat run-doc.exit` が失敗し、セッションの背景タスクとしては終了コード1で返った（19:40:35 UTC、`out/03-launch-note.txt`）。駆動（PID・PGID 3476610）はそのまま動き続け、`rc=0` で完走した。項目ごとの確認結果は次のとおり。
   - **外部終了：** TERM・HUPの受信記録はない。
   - **容量・書き込みエラー：** なし。開始・終了時とも `/tank` の使用率は6%、inodeは1%。
   - **子プロセスの残存：** なし。終了後にPGID 3476610のプロセスは0。

   報告の数字は、すべてこの1回の実行によるものである。
2. **実装側の監査プローブの名前なし1行は、分類が本文にない。**
   `focused.trace` の1行目に、PID 3233606 の `???( <detached ...>` がある。同じPIDの後続記録はなく、分類は「後続なし」になる。WORKLOGは「監査プローブと両起点の固定出力・実stdio比較では…名前なし行は計1行」と件数だけを書いており、件数は正しい。ただし、行番号・PID・型は方式・試行別の表と `product-unnamed.json` に含まれていない。名前付きの通信は0回で、外部接続の判定には影響しない。次回から、監査プローブも方式・試行別の表に含めるとよい。
3. **製品の名前なし行は、実行ごとに件数が揺れる。**
   今回の値は、実装側の有効方式が2行（いずれも `<detached ...>`・後続なし）、監査プローブが1行（後続なし）。判定側は全試行で0行だった。第54バッチは実装側の有効方式1行、判定側0行。名前付きの通信は全試行で0回で、新節のとおり観測値として扱った。
4. **失敗した方式だけを再実行する経路は、今回も実地では未観測。**
   判定側の実行も、ホストの別作業で高負荷だった。サービス開始時の1分負荷は無効15.83・有効14.48。両方式とも初回で39件成功した。unittestは800.855秒・813.588秒で、実装側（748.202秒・742.982秒）より約7〜10%長かった。これも一時点の標本である。子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒の高負荷時の余裕は、引き続き後続の確認事項とする。
5. **固定値の根拠はローカルのwheel集合。**
   配布元の公表値との照合はしていない。製品・サービスのコードに変更はないため、変異試験はpipハッシュの否定試験2件（と対照1件）だけとした。それ以外の変異試験は行っていない。文書とWORKLOGにもその旨が明記されている。

## 保存物（`target/checker55/`）

| 区分 | ファイル |
|---|---|
| 依頼・一時領域の確認 | `INSTRUCTION.md`、`temp-filesystems.txt` |
| 開始時・準備・確認の各段の出力 | `out/01-start.txt`〜`out/15-end.txt`、`out/worklog55.md` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.log`、`run-doc.start`、`run-doc.exit`、`launch48.sh`・`doc-script.sh`・`service-section.sh`・`venv-section.sh`（抜き出し） |
| fmt観測 | `fmt-observe55.sh`、`fmt-observation/boundaries.tsv`、`out/hooktest/`、`out/12-fmt.txt`、`span.py` |
| 数え直し | `verify.sh`、`unnamed.py`、`stagetable.py`、`unixcheck.py`、`links.py`、`replaycmp.py`、`verify-own.txt`（判定側の実行）、`verify-impl.txt`（実装者の実行） |
| 指定起点との比較 | `o55.sh`、`o55.txt`、`o55/` |
| wheel照合 | `req_hash.py`、`wheel_sha.py`、`wheel-check.txt`、`wheel-check-impl.txt` |
| 否定試験 | `hash-enforce.sh`・`hash-enforce.txt`、`neg/` |
