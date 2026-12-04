# 第52バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `ee28b34420cc5b174ededea6fb857cede459ea5b` を判定した。この範囲には、指示書 `f6231c6`、実装 `1bf6828`、反映記録 `ee28b34` が含まれる。起点は第51バッチ判定記録 `0cc9b65`。

判定は [第52バッチ指示書](BATCH52_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で掲載手順を無改変のまま初回から直列に実行し、受け入れ条件をすべて実測した。実装者の保存ログ・トレースも、自作の集計で数え直した。NGに当たる事項は見つからなかった。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker52/` に置いた（依頼は `target/checker52/INSTRUCTION.md`）。
  - 複製は `git clone --no-local` で作った `src` で、HEADは `ee28b34` に固定し、未追跡ファイルを含む作業ツリーは0行だった。
  - Cargoホームは `target/checker51/cargo` を `target/checker52/cargo` に複写した。
- **一時領域：**
  - すべてのコマンドで `CARGO_HOME`、`CLAUDE_CODE_TMPDIR=target/checker52/claude-tmp`、`TMPDIR=target/checker52/own-tmp` を設定した。いずれも `/tank`（zfs）上で、確認結果は `temp-filesystems.txt` にある。
  - `/tmp/claude-1000` には一切手を触れていない（留意1）。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を、行範囲で抜き出した。
  - 4本とも第51バッチ判定時とバイト一致した。今回の文書追記は1185行以降だけで、抜き出し範囲には及ばない。
- **駆動：** `run-doc.sh` は、Cargoホームを指定し、関係する環境変数を外したうえで、`launch48.sh` を複製のルートで起動するだけのもの。
- **集計の保存先：** すべて `target/checker52/out/*.txt` などに保存した。
- **実装者の作業場所：** `target/batch52/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

## 本バッチの中身

`0cc9b65..ee28b34` は3コミット・3ファイル。差分は追加192行・削除0行で、`git diff --check` は空だった。

| コミット | ファイル | 追加 | 削除 |
|---|---|---:|---:|
| `f6231c6` | `docs/BATCH52_INSTRUCTIONS.md` | 22 | 0 |
| `1bf6828`（実装） | `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 18 | 0 |
| `ee28b34` | `WORKLOG.md` | 152 | 0 |

- **変更のないもの：** `crates/`、`services/`（`requirements.txt` の固定値と期限値を含む）、`tests/`、`Cargo.*`、`docs/schemas`。指示書作業5の範囲どおり。
- **作業1（中断調査項目の手順化）：** 新節「第52バッチ以降の中断調査項目」に3項目が表で入っている。外部終了の根拠、容量・書き込みエラー（`df -PT`・`df -Pi`）、子プロセスの残存である。
  - 「該当記録なし」「残存なし」と「確認不能」の書き分け、事実と未確定点の区別、中断分の保存と再実行の記録も明記されている。
  - 中断がなかった旨はWORKLOGに記録されている。
- **作業2（自己検証の対象の固定）：** 実装 `1bf6828` のpushと三者照合（00:46:02 UTC）の後、GitHubから新しい複製を作り、その完全ハッシュをチェックアウトしていた。
  - 判定側でも `target/batch52/src` のHEADが `1bf6828…`、porcelainが0行であることを確かめた。
  - `source-verification.json` には、7ファイルについて、コミットのblobと実ファイルのSHA-256の一致が記録されている。
- **作業3（チェッカーの起動準備）：** Cargoホームの複写と、`CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を `/tank` 上に設定してからセッションを起動する旨が、新節に記されている。
- **作業4（留意の引き継ぎ）：** 次の点が文書とWORKLOGに引き継がれている。
  - 再実行経路は未観測であること。
  - 負荷標本と期限の余裕の区別（40・12・18・25秒）。
  - ローカルwheelが根拠であること。
  - 変異試験はpipハッシュの範囲に限ること。

## 受け入れ条件の実測

### 判定側の実行

ディレクトリは `target/checker52/src/target/batch40-check.UJLa3hev` で、`run-doc.exit` は `rc=0` だった。

| 項目 | 実測 |
|---|---|
| 工程 | `timeline` は掲載22工程で、開始・終了22組。すべて終了コード0で、時刻順に並び、重なりはない。<br>実行期間は 03:32:54〜05:43:17 UTC。 |
| 組み立て | 組み立て前のコピー数は `before=0`。<br>生成された `plugin-audit.gN0wXUGx` のSHA-256は `c744aff4…` で、掲載コマンドの生成物の従来値と同じ。 |
| 全体ビルド | 事前不在：`absent …/batch40-check.UJLa3hev/target`（03:32:53 UTC）。<br>`cargo build --locked --workspace` は211.39秒・終了コード0、`Compiling` は177行。<br>掲載起点 `ccbfad0` のビルド：314.26秒・終了コード0、176行。 |
| 書式・警告 | `cargo fmt --check` の出力は0 B。<br>Clippy（`-D warnings`）は84.19秒・終了コード0で、`warning`／`error` 行は0。 |
| 製品回帰 | seccompあり：開始時 load 4.73、2,213.55秒、**220件成功**・失敗0・無視0。<br>seccompなし：開始時 8.24、2,088.89秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査プローブは開始時 8.15、452.19秒で **23件成功**。 |
| 製品の通信 | 子プロセスを含む名前付き `connect`・`bind` は、両方式・監査とも各0回。<br>名前なし行は、seccompありで2行、なしで0行。<br>ありの2行は、897行目（PID 3381584）と1016行目（PID 3422293）の `???( <unfinished ...>`。どちらも同じPIDの次の記録は `+++ killed by SIGKILL +++`（899行目・1018行目）で、SIGKILL型。 |
| 固定3原稿 | `office-inspect` と実stdioの双方で、`weekly-report.jmd` `18cc841c…`、`invoice.jsheet` `9ab5073e…`、`proposal.jslide` `bf2d0818…`。<br>掲載起点の出力も同じ値。 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a7…`。<br>`docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との実stdio比較 | 掲載起点 `ccbfad0` との3試行は、いずれも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。トレースは connect／bind 0。 |
| 指定起点 `0cc9b65` との比較（判定側の独自追加） | 掲載手順の外で、`0cc9b65` を `git archive` で別ビルドした（76.64秒・終了コード0、177行）。<br>これと今回の `office-mcp` とを、`compare_stdio.py` で3回比較した（6応答すべての受信後にstdinを閉じる）。<br>3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。<br>strace の connect／bind は各0。記録は `o52.txt`。 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成13個・SQL 18本がすべて終了コード0。<br>SQLの接続元PIDは、両組とも `SIGCHLD` を受けたSQLiteの子18個と一致した。<br>決定的な出力84ファイルのダイジェストは `8209279b` で、第50・51バッチ判定と同一。 |
| 文書の通信 | 数値判定・登録簿作成の各トレースは 0／0／0。<br>SQLは各組36回、合計72回で、すべて `AF_UNIX /var/run/nscd/socket` の `-1 ENOENT`。 |
| venv | `inputs.log` に事前不在を記録（05:14:38 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成3.71秒、導入16.47秒、`pip check` 0.43秒で、いずれも終了コード0。<br>`pip check` の結果は `No broken requirements found.`。<br>導入は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。 |
| サービス回帰 | 名前付き通信の内訳は、両方式とも同じ（下記）。名前なし行は0、`result.json` は `network_ok: true`。 |
| 外部接続 | `AF_UNIX` は全トレース合計88行（サービス8＋8、文書36＋36）。生トレースで全行を確かめ、すべてnscdへの `ENOENT` で、nscd以外は0。<br>IPの宛先は、`127.0.0.1` が52行、`::1` が38行だけ。<br>製品・サービス・文書とも外部接続は0回。 |

サービス回帰の両方式は次のとおり。

| 方式 | 開始時 load | 所要 | 結果 |
|---|---:|---:|---|
| seccomp無効・初回 | 8.23 | 874.19秒 | **39件成功**・失敗／エラー／スキップ0 |
| seccomp有効・初回 | 14.98 | 817.77秒 | **39件成功**・失敗／エラー／スキップ0 |

- どちらも初回で成功し、再実行は0回。
- `sys.executable` は複製内の新規venv、`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）だった。
- 名前付き通信は、方式ごとに次のとおり。

| 呼び出し | 宛先 | 戻り値 | 回数 |
|---|---|---|---:|
| `connect` | `127.0.0.1` | `EINPROGRESS` | 22 |
| `connect` | nscd | `ENOENT` | 8 |
| `bind` | `127.0.0.1` | `0` | 4 |
| `bind` | `::1` | `0` | 18 |

- 無効方式では、`connect` の分割が1回あった。PID 3700155 の86行目が `<unfinished ...>` で、88行目の `<... connect resumed>` が `-1 EINPROGRESS` を返した。開始行で1回と数えており、30回に含まれる。

### wheel 46件の三者照合と否定試験

自作の `req_hash.py` で、`requirements.txt` の固定46件を `target/batch18/wheels` の元ファイル全体から再計算した。

| 照合 | 結果 |
|---|---|
| requirements の固定46件と元wheelからの再計算値 | 46件中 **一致46**・不一致0。未使用のwheelなし。 |
| 判定側の `install.json` | 46件すべてで、期待値・再計算値・pipの値の三者と、版・URLが一致。 |
| 実装者の `install.json` | 同じく46件すべてで三者が一致。 |
| 判定側の `wheel_sha.py` | 照合46・一致46・不一致0。ファイル名一覧のダイジェストは `43c92aa98cd80537` で、従来と同一。 |

否定試験は `hash-enforce.sh`・`hash-enforce.txt` に記録した。新規の作業用venvで、オフラインの `pip install --dry-run` を3通り実行した。

| 入力 | 結果 |
|---|---|
| 提出どおりのファイル（対照） | 終了コード0で、46件を解決した。 |
| `langgraph` のハッシュを1文字だけ変えたもの | 終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。 |
| `idna` の `--hash` を外したもの | 終了コード1、`Hashes are required in --require-hashes mode`。 |

### 実装者の記録の数え直し

対象は `target/batch52/src/target/batch40-check.vg0IRyXy` で、読むだけにとどめた。判定側の `verify.sh` で数え直した結果は `verify-impl.txt` に保存した。

- **工程と区間：**
  - `timeline` は30組で、すべて終了コード0、時刻順で重なりはない。内訳は掲載22、指定起点比較5、pip 3。
  - 追加区間は `run.sh` の78–108行で、`origin52-fragment.sh` と一致した。
  - この区間を除いた全文のSHA-256は `c744aff4…` で、掲載コマンドの生成物 `plugin-audit.o8ejWHMH`（`before=0`）と一致した。
  - `driver.exit`・`pip-cases.exit`・`launcher.exit`・`exit` はすべて0。
- **ビルド・書式・製品回帰：**
  - ビルドは192.50秒、`Compiling` 177行。fmtの出力は0 B、Clippyの警告は0。
  - 製品回帰は両方式とも220／0／0で、名前なし行は0。監査プローブは23。
- **サービス回帰：** 両方式とも初回で39件成功、再実行0、connect 30・bind 22、名前なし0。開始時の load は無効9.81、有効7.37。
- **通信と出力：**
  - `AF_UNIX` は88行で、すべてnscd。
  - SQLのPIDは両組とも18個で一致した。
  - レジストリ、固定3原稿、比較の6応答・33,478バイトはいずれも一致。指定起点 `0cc9b65` との比較3回も一致した。
- **pip試験：** pipの3試行のトレースは、どれも connect 0・bind 1・名前なし0で、WORKLOGの表と一致した。
- **WORKLOGとの照合：** 各数値は保存記録と一致した。
- **push記録：** `push-verification.json` に、実装 `1bf6828` と反映記録 `ee28b34` のそれぞれについて三者一致・porcelain空・`push_rc` 0が記録されている。

### 最終HEADの三者一致

| 時点 | HEAD・`origin/main`・`ls-remote` | 作業ツリー |
|---|---|---|
| 判定開始時（2026-12-04 03:32:26 UTC） | `ee28b34420cc5b174ededea6fb857cede459ea5b` で一致 | porcelain 0行 |

本ファイルのコミット後の三者一致は、完了報告に記す。

## 指摘・留意（判定を変えないもの）

1. **判定側の一時領域。**
   本判定セッションは依頼より前から続いていたため、Claude Code本体の一時ディレクトリは `/tmp/claude-1000` のままだった。その割当（EDQUOT）が尽きていたため、本判定のBashはすべて「出力が失われた」という形で終了コード1を返し、背景タスクも1を返した。
   コマンド自体は実行されていた。判定側では、すべての標準出力・標準エラーと終了コードを `target/checker52/` 配下のファイルに書き、それを読み取って確認した。駆動の `run-doc.exit` は `rc=0` で、掲載22工程もすべて0。
   新節の起動準備（設定済みのシェルから新しいセッションを起動する）は、このセッションでは満たせなかった。その分、全コマンドの環境変数でこれを代替した。`/tmp/claude-1000` は削除していない。
2. **失敗した方式だけを再実行する経路は、今回も実地では未観測。**
   判定側のサービス有効方式は開始時 load 14.98 で、初回で成功した。これは一時点の標本で、期限の余裕は測っていない。高負荷時の締切は引き続き後続の確認事項とする。
3. **製品の名前なし行は、実行ごとに件数が揺れる。**
   判定側の製品seccompありは2行（いずれもSIGKILL型）で、実装者の同方式は0行だった。名前付きの通信は0回のままで、外部接続の判定には影響しない。
4. **固定値の根拠はローカルのwheel集合。**
   配布元の公表値との照合はしていない。文書とWORKLOGにもその旨が明記されている。
5. **変異試験は、pipハッシュの否定試験2件（と対照1件）だけ。**
   製品・サービスのコードに変更はないため、それ以外の変異試験は行っていない。

## 保存物（`target/checker52/`）

| 区分 | ファイル |
|---|---|
| 依頼 | `INSTRUCTION.md` |
| 開始時・準備・確認の各段の出力 | `out/01-start.txt`〜`out/08-split.txt`、`temp-filesystems.txt`、`build-absent.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.log`、`run-doc.start`、`run-doc.exit`、`run-doc.outer.log` |
| 数え直し | `verify-own.txt`（判定側の実行）、`verify-impl.txt`（実装者の実行） |
| wheel照合 | `req_hash.py`、`wheel_sha.py` |
| 否定試験 | `hash-enforce.sh`・`hash-enforce.txt`、`neg/` |
| 再実行出力のダイジェスト | `replay-hash.sh`、`*.list` |
| 指定起点との独自比較 | `o52.txt`、`o52/` |
