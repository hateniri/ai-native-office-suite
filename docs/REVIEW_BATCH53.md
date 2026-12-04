# 第53バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `ff7eff4950cee530e481f80457476061ad8cf3d5` を判定した。この範囲には、指示書 `3c84d09`、実装 `c5bf092`、反映記録 `ff7eff4` が含まれる。起点は第52バッチ判定記録 `a3cda7b`。

判定は [第53バッチ指示書](BATCH53_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で掲載手順を無改変のまま初回から直列に実行し、受け入れ条件をすべて実測した。実装者の保存ログ・トレースも、自作の集計で数え直した。NGに当たる事項は見つからなかった。判定側の手順上の逸脱が1件あり、留意1に記す。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker53/` に置いた（依頼は `target/checker53/INSTRUCTION.md`）。
  - 複製は `git clone --no-local` で作った `src` で、HEADは `ff7eff4` に固定し、未追跡ファイルを含む作業ツリーは0行だった。
  - 開始時（2026-12-04 08:48:10 UTC）に、作業リポジトリのHEAD・`origin/main`・`ls-remote` が `ff7eff4…` で一致し、porcelainは0行だった。
- **一時領域：**
  - 監督側が `target/checker52/cargo` を `target/checker53/cargo` に複写し、3変数を設定したシェルから、本判定セッションを新規に起動した。
  - `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` の実パスは、それぞれ `target/checker53/{cargo,claude-tmp,own-tmp}` で、いずれも `/tank`（zfs）上だった（`temp-filesystems.txt`、`out/01-start.txt`）。
  - 背景タスクの出力も `target/checker53/claude-tmp` に書かれた。第52バッチのような出力喪失（EDQUOT）は起きなかった。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を、行範囲で抜き出した。
  - 4本とも第52バッチ判定時とバイト一致した。今回の文書追記は1204行以降だけで、抜き出し範囲には及ばない。
- **駆動：**
  - `run-doc.sh` は、3変数を設定し、`CARGO_TARGET_DIR` などの関係変数を外したうえで、`launch48.sh` を複製のルートで起動するだけのもの。
  - 製品・サービス・venvの `TMPDIR` は、掲載手順自身が `$run_dir` 配下（/tank）に設定する。
- **実装者の作業場所：** `target/batch53/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

## 本バッチの中身

`a3cda7b..ff7eff4` は3コミット・3ファイル。差分は追加229行・削除0行で、`git diff --check` は空だった。

| コミット | ファイル | 追加 | 削除 |
|---|---|---:|---:|
| `3c84d09` | `docs/BATCH53_INSTRUCTIONS.md` | 24 | 0 |
| `c5bf092`（実装） | `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 36 | 0 |
| `ff7eff4` | `WORKLOG.md` | 169 | 0 |

- **変更のないもの：** `crates/`、`services/`（`requirements.txt` の固定値と期限値を含む）、`tests/`、`Cargo.*`、`docs/schemas`。指示書の変更範囲どおり。
- **新節と追記の内部リンク：** 追記部分の内部リンクはすべて、実在するファイルと見出しを指していた。
- **作業1（チェッカーの一時領域）：** 新節「第53バッチ以降のチェッカー起動と製品の名前なし行」に、次の3段の手順が書かれている。
  1. 前回のCargoホームの複写と3変数の設定。
  2. 実パスと `df -PT` による `/tank` 確認の記録。
  3. そのシェルからの新規セッション起動。

  `/tmp/claude-1000` を「参照・削除・移動を含めて」触れないことも明記されている。今回の判定は、この手順で準備された環境で行った。
- **作業2（製品の名前なし行）：** 方式・試行別の集計、行番号・PID・原文の記録、別PIDを飛ばした同PIDの次の記録による分類が規定されている。分類はSIGKILL型・その他・後続なしの3つで、`<detached ...>` は区別する。0件の試行も明記し、件数を合否値にしないことも書かれている。
  - 文書が引用する第52バッチ判定側の `product-bpf.trace` を、判定側の `unnamed.py` で数え直した。897行目（PID 3381584）→899行目、1016行目（PID 3422293）→1018行目で、いずれもSIGKILL型だった。
  - 同バッチの実装側は両方式0行、判定側の無効方式も0行だった（`out/03-hist52.txt`、`out/04-impl52.txt`）。
- **作業3・4（サービス再実行・期限、wheel・変異試験）：** 次の点が、新節とWORKLOGの引き継ぎに入っている。
  - 再実行経路は未観測であること。
  - 負荷標本と期限の余裕の区別（40・12・18・25秒）。
  - ローカルwheelが固定値の根拠で、配布元の公表値とは未照合であること。
  - 変異試験はpipの否定試験2件と対照1件であること。
- **作業5（中断）：** WORKLOGに「今回の直列再検証は中断なし」と明記されている。
- **自己検証の対象：** `source-verification.json` の7ファイルのSHA-256は、判定側が `git show c5bf092:<path>` から再計算した値と全件一致した。HEAD `c5bf092…`、index・worktreeの差分0、porcelain空も記録されている。

## 受け入れ条件の実測

### 判定側の実行

ディレクトリは `target/checker53/src/target/batch40-check.tiEXXcvD`。`run-doc.exit` は `rc=0`、実行期間は 08:49:21〜11:00:06 UTC。途中の中断はなく、終了後に実行ディレクトリに属するプロセスは残っていなかった。

| 項目 | 実測 |
|---|---|
| 工程 | `timeline` は掲載22工程で、開始・終了22組。すべて終了コード0で、時刻順に並び、重なりはない。 |
| 組み立て | 組み立て前の複製に `target` はなかった。コピー数は `before=0`。<br>生成された `plugin-audit.G6TnZdWD` のSHA-256は `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98` で、従来値と同じ。 |
| 全体ビルド | 事前不在：`absent …/batch40-check.tiEXXcvD/target`（08:49:21 UTC）。<br>`cargo build --locked --workspace` は340.02秒・終了コード0、`Compiling` は177行。<br>掲載起点 `ccbfad0` のビルド：230.03秒・終了コード0、176行。 |
| 書式・警告 | `cargo fmt --check` の出力は0 B。<br>Clippy（`--all-targets -D warnings`）は238.95秒・終了コード0で、`warning`／`error` 行は0。 |
| 製品回帰 | seccompあり：開始時 load 30.17、1,981.87秒、**220件成功**・失敗0・無視0。<br>seccompなし：開始時 9.27、2,267.44秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査プローブは開始時 15.50、441.98秒で **23件成功**。 |
| 固定3原稿 | `office-inspect` と実stdioの双方で、次の値だった。<br>`weekly-report.jmd`：`18cc841c…`<br>`invoice.jsheet`：`9ab5073e…`<br>`proposal.jslide`：`bf2d0818…`<br>掲載起点の出力も同じ値。 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a7…`。<br>今回・掲載起点の双方が `docs/schemas/mcp-tools.json` と全バイト一致した。 |
| 掲載起点 `ccbfad0` との実stdio比較 | 3試行とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。トレースは connect／bind／名前なし 0。<br>`compare_stdio.py` は、初期化と5要求の全応答を受信してから `stdin.close()` する。 |
| 指定起点 `a3cda7b` との比較（判定側の追加） | 掲載手順の終了後、直列で実施した（`o53.sh`・`o53.txt`、11:00:50〜11:07:41 UTC）。<br>`git archive a3cda7b` を別のビルド先でビルド：365.84秒・終了コード0、176行。<br>レジストリは88,499バイトで、schemaと一致。固定3原稿のハッシュも3件とも一致した。<br>今回の `office-mcp` との実stdio比較は、3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。<br>固定出力・比較のトレースは connect／bind／名前なし 0。 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成13個・SQL 18本がすべて終了コード0。数値判定4行は従来どおり。<br>SQLの接続元PIDは、両組とも `SIGCHLD` を受けたSQLiteの子18個と一致した。 |
| 文書出力の決定性 | 出力136ファイルのうち84ファイルが、次の4実行でバイト一致した。<br>第51・第52判定側、第53の実装側、第53の判定側。<br>一致しない52ファイルは、各登録簿の `.office-plugin-registry.sqlite3` と `.office-actors.json`（各26）だけで、従来と同じ（`out/08-replay.txt`）。 |
| 文書の通信 | 数値判定・登録簿作成の各トレースは 0／0／0。<br>SQLは各組36回で、すべて `AF_UNIX /var/run/nscd/socket` の `-1 ENOENT`。 |
| venv | `inputs.log` に事前不在を記録（10:32:23 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成4.27秒、導入16.39秒、`pip check` 0.46秒で、いずれも終了コード0。<br>`pip check` の結果は `No broken requirements found.`。<br>導入は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。<br>venv構築のトレースは、作成 0／1／0、導入 0／1／0、確認 0／0／0。bindはどちらも `::1`。 |

### 製品の名前なし行（判定側の `unnamed.py` による方式・試行別の集計）

| 方式・試行 | 生トレース | 行数 | 名前付き `connect`／`bind` | 名前なし | SIGKILL型 | その他 | 後続なし |
|---|---|---:|---:|---:|---:|---:|---:|
| seccomp有効・初回 | `product-bpf.trace` | 1,084 | 0／0 | 1 | 1 | 0 | 0 |
| seccomp無効・初回 | `product-plain.trace` | 833 | 0／0 | 0 | 0 | 0 | 0 |
| 監査プローブ | `focused.trace` | 91 | 0／0 | 0 | 0 | 0 | 0 |

有効方式の1行は1017行目で、原文は `814707 ???( <unfinished ...>`（PID 814707）。同じPIDの次の記録は、1018行目の `814707 +++ killed by SIGKILL +++` で、SIGKILL型に当たる。名前付きの通信は0回。

### サービス回帰

| 方式・試行 | 開始時 load（1・5・15分） | strace込み | unittest | 結果 |
|---|---|---:|---:|---|
| seccomp無効・初回 | 8.46／8.39／9.46 | 820.34秒 | 817.999秒 | **39件成功**・失敗／エラー／スキップ0 |
| seccomp有効・初回 | 7.99／7.96／8.48 | 813.83秒 | 810.527秒 | **39件成功**・失敗／エラー／スキップ0 |

- どちらも初回で成功し、再実行は0回。
- `sys.executable` は複製内の新規venv（`target/checker53/src/target/batch18/venv/bin/python`）だった。`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）。
- `result.json` は両方式とも `network_ok: true`・`external: 0`・`unresolved: 0`。
- 名前付き通信は、方式ごとに次のとおり。名前なし行は0で、分割された `connect` も両方式0。

| 呼び出し | 宛先 | 戻り値 | 回数（各方式） |
|---|---|---|---:|
| `connect` | `127.0.0.1` | `EINPROGRESS` | 22 |
| `connect` | `/var/run/nscd/socket` | `ENOENT` | 8 |
| `bind` | `127.0.0.1` | `0` | 4 |
| `bind` | `::1` | `0` | 18 |

### 外部接続

- 判定側の全トレースで `AF_UNIX` は88行（サービス8＋8、文書36＋36）。生トレースで全行を確かめ、すべて `connect(…sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` だった。nscd以外の宛先は0。
- IPの宛先は、`127.0.0.1` が52行、`::1` が38行だけ。
- 製品・サービス・文書とも、外部接続は0回。

### wheel 46件の三者照合と否定試験

自作の `req_hash.py` で、`requirements.txt` の固定46件を `target/batch18/wheels` の元ファイル全体から再計算した（`wheel-check.txt`）。

| 照合 | 結果 |
|---|---|
| requirements の固定46件と元wheelからの再計算値 | 46件中 **一致46**・不一致0。未使用のwheelなし。`--require-hashes` あり。 |
| 判定側の `install.json` | 46件すべてで、期待値・再計算値・pipの値の三者と、版・URLが一致。 |
| 実装者の `install.json` | 同じく46件すべてで三者が一致。 |
| 判定側の `wheel_sha.py` | 照合46・一致46・不一致0。ファイル名一覧のダイジェストは `43c92aa98cd80537` で、従来と同一。 |

否定試験は `hash-enforce.sh`・`hash-enforce.txt` に記録した。新規の作業用venv（`neg/`、/tank）で、オフラインの `pip install --dry-run` を3通り実行した。

| 入力 | 結果 |
|---|---|
| 提出どおりのファイル（対照） | 差分0行。終了コード0で、46件を解決した。 |
| `langgraph` のハッシュを1文字だけ変えたもの | 終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。 |
| `idna` の `--hash` を外したもの | 終了コード1、`Hashes are required in --require-hashes mode`。 |

### 実装者の記録の数え直し

対象は `target/batch53/src/target/batch40-check.wklqxCJ3` で、読むだけにとどめた。判定側の `verify.sh` と `unnamed.py` で数え直した結果は、`verify-impl.txt` と `out/05-impl.txt`・`out/06-impl2.txt` に保存した。

- **工程と区間：**
  - `timeline` は30組で、すべて終了コード0、時刻順で重なりはない。内訳は掲載22、指定起点比較5、pip 3。
  - `timeline` には負荷標本が後から挿入されていた。START／END行は、元の `timeline.raw` の60行と完全に一致した。
  - 追加区間は `run.sh` の78–108行で、`origin53-fragment.sh` と一致した。
  - この区間を除いた全文のSHA-256は `c744aff4…` で、掲載コマンドの生成物 `plugin-audit.SaRf3VUt`（`before=0`）・`assembled.sh` と一致した。
  - `driver.exit`・`pip-cases.exit`・`launcher.exit`・`exit` はすべて0。
- **ビルド・書式・製品回帰：**
  - ビルドは374.08秒、`Compiling` 177行（掲載起点176行）。fmtの出力は0 B、Clippyの警告は0。
  - 製品回帰は両方式とも220／0／0、監査プローブは23。
  - 名前なし行は、有効・無効・監査とも0行で、型別の内訳もすべて0。WORKLOGの表と一致した。
- **サービス回帰：**
  - 両方式とも初回で39件成功、再実行0、connect 30・bind 22、名前なし0。開始時の load は無効7.47、有効5.64。
  - 無効方式の分割 `connect` 2件を確かめた。PID 483066 は207→209行目、PID 483067 は208→210行目で、いずれも `-1 EINPROGRESS`。WORKLOGの記述どおり。
- **通信と出力：**
  - `AF_UNIX` は、pip試験を含む全25本のトレースで88行で、すべてnscdの `ENOENT`。
  - SQLのPIDは両組とも18個で一致した。
  - レジストリ、固定3原稿、比較の6応答・33,478バイトはいずれも一致した。指定起点 `a3cda7b` との比較3回も一致した。
- **wheelとpip試験：**
  - `wheel-hashes.json`、`sha256sum-check.log`（46件 `OK`）がある。
  - pipの3試行は、それぞれ終了コード0／1／1。各トレースは connect 0・bind 1（`::1`）・名前なし0で、WORKLOGの表と一致した。
- **push記録：** `push-verification.json` に、実装 `c5bf092` と反映記録 `ff7eff4` のそれぞれについて、三者一致・porcelain空・`push_rc` 0が記録されている（06:06:27 UTC と 08:36:15 UTC）。
- **その他：**
  - `target/batch53/runner.sock` は実装者側の補助ソケットで、どの生トレースにも現れない。製品・サービス・文書の通信ではない。

## 指摘・留意（判定を変えないもの）

1. **判定側の手順上の逸脱：`/tmp/claude-1000` を参照した。**
   最後の事実収集コマンドに、`ls /tmp/claude-1000 >/dev/null 2>&1` を含めてしまった（11:10 UTC頃、出力は破棄）。依頼と新節は「参照・削除・移動を含めて手を触れない」としており、読み取りだけとはいえ参照に当たる。
   - 書き込み・削除・移動は行っていない。判定の実測値には関係しない。
   - 同じ1回の呼び出し以外に、`/tmp/claude-1000` への参照はない。
   - それ以外の作業は、すべて `target/checker53/` 配下の一時領域で行った。
2. **製品の名前なし行は、実行ごとに件数が揺れる。**
   判定側の有効方式は1行（SIGKILL型）で、実装側は0行だった。第52バッチの判定側は2行（同型）。名前付きの通信は全試行で0回で、外部接続の判定には影響しない。新節のとおり、観測値として扱った。
3. **失敗した方式だけを再実行する経路は、今回も実地では未観測。**
   判定側・実装側とも、サービス両方式が初回で成功した。判定側の製品seccompあり開始時の1分負荷は30.17と高めだったが、サービス開始時は7.99〜8.46だった。これは一時点の標本で、子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒の高負荷時の余裕は、引き続き後続の確認事項とする。
4. **実装者のfmt工程の時間差。**
   工程区間9.874秒に対し、`/usr/bin/time` の実測は4.89秒で、約5秒の差がある。生の `timeline.raw`・`run.out` も同じ時刻で、WORKLOGにも両値が並記されている。原因は特定されていないが、記録としては正確である。
5. **固定値の根拠はローカルのwheel集合。**
   配布元の公表値との照合はしていない。変異試験はpipハッシュの否定試験2件（と対照1件）だけで、製品・サービスのコードに変更はないため、それ以外の変異試験は行っていない。文書とWORKLOGにもその旨が明記されている。

## 保存物（`target/checker53/`）

| 区分 | ファイル |
|---|---|
| 依頼・一時領域の確認 | `INSTRUCTION.md`、`temp-filesystems.txt` |
| 開始時・準備・確認の各段の出力 | `out/01-start.txt`〜`out/09-timeline.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.log`、`run-doc.start`、`run-doc.exit`、`run-doc.outer.log`、`launch48.sh`・`doc-script.sh`・`service-section.sh`・`venv-section.sh`（抜き出し） |
| 数え直し | `verify.sh`、`unnamed.py`、`verify-own.txt`（判定側の実行）、`verify-impl.txt`（実装者の実行） |
| 指定起点との独自比較 | `o53.sh`、`o53.txt`、`o53/` |
| wheel照合 | `req_hash.py`、`wheel_sha.py`、`wheel-check.txt` |
| 否定試験 | `hash-enforce.sh`・`hash-enforce.txt`、`neg/` |
| 再実行出力のダイジェスト | `replay-hash.sh`、`*.list` |
