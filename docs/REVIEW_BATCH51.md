# 第51バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `5c1f56d879f809159de9b28dbd03be7ecd3d95f1` を判定した。この範囲には、指示書 `3a13474`、実装 `23341e9`、反映記録 `5c1f56d` が含まれる。起点は第50バッチ判定記録 `17e0472`。

判定は [第51バッチ指示書](BATCH51_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で掲載手順を無改変のまま初回から直列に実行し、受け入れ条件をすべて実測した。サービス依存46件に付けたSHA-256は、元のwheelファイルから独立に再計算して照合した。実装者の保存ログ・トレースも、自作の集計で数え直した。NGに当たる事項は見つからなかった。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker51/` に置いた。
  - 複製は `git clone --no-local` で作った `src` で、HEADは `5c1f56d` に固定し、作業ツリーは差分0行だった。
  - Cargoホームは第50バッチ判定用の `target/checker50/cargo` を複写した。`Cargo.lock` は起点から不変。
- **一時領域：**
  - `CLAUDE_CODE_TMPDIR=target/checker51/claude-tmp`、`TMPDIR=target/checker51/own-tmp` を使った。両方とも `/tank`（zfs）上にあることを `temp-filesystems.txt` で確認した。
  - 集計の出力はすべて `target/checker51/*.txt` に保存した。
  - `/tmp/claude-1000` には一切手を触れていない。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を、行範囲で抜き出した。
  - 4本とも第50バッチ判定時とバイト一致した（SHA-256先頭は `217f80ee`、`6786e7f6`、`6db6a4a4`、`20e31b2f`）。
  - 今回の文書の追記は1161行以降だけで、抜き出し範囲には及ばない。
- **駆動：** `run-doc.sh` は、Cargoホームを指定し、関係する環境変数を外したうえで、`launch48.sh` を複製のルートで起動するだけのもの。
- **実装者の作業場所：** `target/batch51/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

## 本バッチの中身

`17e0472..5c1f56d` は3コミット・4ファイル。差分は追加236行・削除46行で、`git diff --check` は空だった。

| ファイル | 追加 | 削除 |
|---|---:|---:|
| `WORKLOG.md` | 143 | 0 |
| `docs/BATCH51_INSTRUCTIONS.md` | 22 | 0 |
| `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 22 | 0 |
| `services/workflow-langgraph/requirements.txt` | 49 | 46 |

- **requirements.txt：**
  - 先頭に注記1行と `--require-hashes` を加えた。
  - 46項目それぞれに `--hash=sha256:…` を1本ずつ付けた。
  - 綴り、版、順序は元のまま。
- **変更のないもの：** `crates/`、`tests/`、`docs/schemas`、`Cargo.*` と、サービスのコード・期限値。
- **過去の記録：** 削除0行で、すべて保存されている。

## 受け入れ条件の実測

### 判定側の実行

ディレクトリは `target/checker51/src/target/batch40-check.XVnqBml2` で、`run-doc.exit` は `rc=0` だった。

| 項目 | 実測 |
|---|---|
| 工程 | `timeline` は掲載22工程で、開始・終了22組。すべて終了コード0で、時刻順に並び、重なりはない。<br>実行期間は 22:49:41〜00:23:20 UTC。 |
| 組み立て | 組み立て前のコピー数は `before=0`。<br>生成された `plugin-audit.7Pt6gLpz` のSHA-256は `c744aff4…` で、実装者の追加区間を除いた全文と一致した。 |
| 全体ビルド | 事前不在：`absent …/batch40-check.XVnqBml2/target`（22:49:39 UTC）。<br>`cargo build --locked --workspace` は229.67秒・終了コード0、`Compiling` は177行。<br>掲載起点ビルド：324.04秒・終了コード0、176行。 |
| 書式・警告 | `cargo fmt --check` の出力は0 B。<br>Clippy（`-D warnings`）は106.00秒・終了コード0で、`warning`／`error` 行は0。 |
| 製品回帰 | seccompあり：開始時 load 8.36、1,619.33秒、**220件成功**・失敗0・無視0。<br>seccompなし：開始時 5.36、1,592.17秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査プローブは **23件成功**。 |
| 製品の通信 | 子プロセスを含む名前付き `connect`・`bind` は、両方式・監査とも各0回。<br>名前なし行は、seccompありで1行（612行目、PID 1782605、`???( <detached ...>`）、なしで0行。 |
| 固定3原稿 | `office-inspect` と実stdioの双方で、`weekly-report.jmd` `18cc841c…`、`invoice.jsheet` `9ab5073e…`、`proposal.jslide` `bf2d0818…`。<br>掲載起点 `ccbfad0` の出力も同じ値。 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a7…`。<br>`docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との実stdio比較 | 掲載起点 `ccbfad0` との3試行は、いずれも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。トレースは connect／bind 0。 |
| 指定起点 `17e0472` との比較（判定側の独自追加） | 掲載手順の外で、`17e0472` を `git archive` で別ビルドした（85.25秒・終了コード0、177行）。<br>これと今回の `office-mcp` とを、`compare_stdio.py` で3回比較した（6応答すべての受信後にstdinを閉じる）。<br>3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。<br>strace の connect／bind は各0。記録は `o51.txt`。 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成13個・SQL 18本がすべて終了コード0。<br>SQLの接続元PIDは、両組とも `SIGCHLD` を受けたSQLiteの子18個と一致した。<br>決定的な出力84ファイルのダイジェストは `8209279b` で、第50バッチ判定と同一。<br>差があるのは、実行ごとに変わる `.office-actors.json`・`.office-plugin-registry.sqlite3` の各26件だけ。 |
| 文書の通信 | 数値判定・登録簿作成の各トレースは 0／0／0。<br>SQLは各組36回、合計72回で、すべて `AF_UNIX /var/run/nscd/socket` の `-1 ENOENT`。 |
| venv | `inputs.log` に事前不在を記録（00:01:38 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成3.46秒、導入10.15秒、`pip check` 0.53秒で、いずれも終了コード0。<br>`pip check` の結果は `No broken requirements found.`。<br>`install.json` は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。 |
| サービス回帰 | 名前付き通信の内訳は、両方式とも同じ（下記）。名前なし行は0、`result.json` は `network_ok: true`。 |
| 外部接続 | `AF_UNIX` は全トレース合計88行（サービス8＋8、文書36＋36）。すべてnscdへの `ENOENT` で、nscd以外は0。<br>IPの宛先は、`127.0.0.1` が52行、`::1` が38行だけ。<br>製品・サービス・文書とも外部接続は0回。 |

サービス回帰の両方式は次のとおり。

| 方式 | 開始時 load | 所要 | 結果 |
|---|---:|---:|---|
| seccomp無効・初回 | 2.25 | 638.18秒 | **39件成功**・失敗／エラー／スキップ0 |
| seccomp有効・初回 | 8.54 | 642.95秒 | **39件成功**・失敗／エラー／スキップ0 |

- どちらも初回で成功し、再実行は0回。
- `sys.executable` は複製内の新規venv、`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）だった。
- 名前付き通信は、方式ごとに次のとおり。分割は0。

| 呼び出し | 宛先 | 戻り値 | 回数 |
|---|---|---|---:|
| `connect` | `127.0.0.1` | `EINPROGRESS` | 22 |
| `connect` | nscd | `ENOENT` | 8 |
| `bind` | `127.0.0.1` | `0` | 4 |
| `bind` | `::1` | `0` | 18 |

### wheel SHA-256 固定（46件）の独立再計算

判定用に `req_hash.py` を自作した。処理は次のとおり。

- `requirements.txt` の全項目を `名前==版 --hash=sha256:<64桁>` として解析する。
- `target/batch18/wheels` の各ファイル名から配布名・版を正規化して対応付け、1対1であることを確かめる。
- 元ファイル全体のSHA-256を1 MiB単位で再計算し、期待値と比べる。
- さらに各 `install.json` の名前・版・URL・pipのハッシュと照合する。

| 照合 | 結果 |
|---|---|
| requirements の固定46件と元wheelからの再計算値 | 46件中 **一致46**・不一致0。未使用のwheelなし（46ファイルが過不足なく対応）。 |
| 判定側の `install.json`（`batch40-check.XVnqBml2`） | 46件すべてで、期待値・再計算値・pipの値の三者と、版・URLが一致。 |
| 実装者の `install.json`（`batch40-check.B9XI14dC`） | 同じく46件すべてで三者が一致。 |
| 第50バッチ判定側の `install.json` | 同じく46件すべてで三者が一致。 |
| 前回の照合スクリプト `wheel_sha.py`（判定側） | 照合46・一致46・不一致0。ファイル名一覧のダイジェストは `43c92aa98cd80537` で、第50バッチと同一。 |

ハッシュ必須モードが実際に効いているかを、判定側で否定試験として確かめた（`hash-enforce.sh`・`hash-enforce.txt`）。新規の作業用venvで `pip install --dry-run --no-index --find-links …` を3通り実行した。

| 入力 | 結果 |
|---|---|
| 提出どおりのファイル | 終了コード0で、46件を解決した。 |
| `langgraph` のハッシュを1文字だけ変えたもの | 終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。 |
| `idna` の `--hash` を外したもの | 終了コード1、`Hashes are required in --require-hashes mode`。 |

### 実装者の記録の数え直し

対象は `target/batch51/src/target/batch40-check.B9XI14dC` で、読むだけにとどめた。判定側の `verify.sh` で数え直した結果は `verify-impl.txt` に保存した。

- **工程と区間：**
  - `timeline` は27組で、すべて終了コード0、重なりはない（掲載22、追加5）。
  - 追加区間は `run.sh` の78–108行で、`origin51-fragment.sh` と一致した。
  - この区間を除いた全文のSHA-256は `c744aff4…` で、掲載コマンドの生成物と一致した（`before=0`）。
- **ビルド・書式・製品回帰：**
  - ビルドは189.46秒、`Compiling` 177行。fmtの出力は0 B、Clippyの警告は0。
  - 製品回帰は両方式とも220／0／0、監査プローブは23。
  - seccompありの名前なし行は1行（1016行目、PID 1216073、`???( <unfinished ...>`）。同じPIDの次の記録は1017行目の `SIGKILL` で、WORKLOGの記述どおり。
- **サービス回帰：** 両方式とも初回で39件成功、再実行0、connect 30・bind 22、名前なし0。開始時の load は無効11.49、有効9.08。
- **通信と出力：**
  - `AF_UNIX` は88行で、すべてnscd。
  - SQLのPIDは両組とも18個で一致した。
  - レジストリ、固定3原稿、比較の6応答・33,478バイトはいずれも一致。指定起点 `17e0472` との比較3回も一致した。
- **push記録：** `push-verification.json` に、実装 `23341e9` と反映記録 `5c1f56d` のそれぞれについて三者一致・porcelain空・`push_rc` 0が記録されている。

WORKLOGの第50バッチに関する数値は、次のとおり保存記録と一致した。

- 中断記録：開始18・終了17、最後の開始は `replay/registries`、最後の書き込みは16:40:49.708 UTC、セッションの終了コードは143、駆動側の終了記録はなし。保存先は `target/batch50/interrupted/session.json`・`run.out`。
- 第50バッチ判定側のサービス生トレース：21行目の名前付き `bind(::1)`、22行目の名前なし行、25行目の `SIGKILL`、26行目の親が受けた `CLD_KILLED`。照合先は `target/checker50/unnamed.txt`。

### 最終HEADの三者一致

| 時点 | HEAD・`origin/main`・`ls-remote` | 作業ツリー |
|---|---|---|
| 判定開始時（2026-12-03 22:47:45 UTC） | `5c1f56d879f809159de9b28dbd03be7ecd3d95f1` で一致 | porcelain 0行 |
| 判定終了後（2026-12-04 00:27:43 UTC） | `git fetch` の後も同じ値で一致 | 作業リポジトリ0行、判定用複製0行 |

本ファイルは、指示に従いコミットもpushもしていない。そのため、本ファイルを書いた後の作業リポジトリには未追跡ファイルが1件ある。

## 指摘・留意（判定を変えないもの）

1. **中断原因の調査範囲が記録されていない。**
   指示書の作業2は、外部終了のログ・シグナル、出力先の容量や書き込みエラー、子プロセスの残存を「分かる範囲で」調べるよう求めている。WORKLOGと `history.log` には、時刻・工程・終了コードの数え直しと「原因未特定」の結論はある。一方、これらの項目を見たかどうかと、その結果は書かれていない。
   判定側の確認では、保存された `interrupted/run.out` の末尾は `START replay/registries` で、エラー文はなかった。現在、該当実行の残存プロセスもない。当時の空き容量は事後には復元できない。
   観測事実と未確定の点は区別されているので判定は変えないが、次回の中断時には、確認した項目を「なし」も含めて残すこと。
2. **実装者の自己検証は、未コミットのスナップショット上で行われた。**
   実装者は、複製内の detached HEAD `67a717d`（未push）で自己検証を行った。`requirements.txt` は `23341e9` とバイト一致し、結果文書の差は抜き出し範囲外の文言だけだった。判定側は最終HEADで再実行しており、結論は変わらない。
3. **判定側の初回起動は中断した。**
   最初の起動では、空のCargoホームのため、オフラインの依存解決でビルドが終了コード101になった（0.2秒）。この初回は `aborted-src`・`aborted-run-doc.*` に保存した。Cargoホームを第50バッチ判定用から複写し、新しい複製で全体をやり直した。
   また、本セッションのClaude Code本体は判定依頼より前に起動していたため、背景タスクの出力ファイルは引き続き `/tmp/claude-1000` 配下にあった。今回は書き込み失敗は起きていない。実測と集計はすべて `/tank` 上の保存物に基づく。
4. **失敗した方式だけを再実行する経路は、今回も実地では未観測。**
   実装者・判定側とも、両方式が初回で成功した。判定側の製品seccompありの開始時 load は8.36、サービス有効は8.54だった。実装者のサービス無効は11.49で開始して成功した。どれも開始時一時点の標本で、期限の余裕は測っていない。高負荷時の締切は引き続き後続の確認事項とする。
5. **固定値の根拠はローカルのwheel集合。**
   固定したハッシュは `target/batch18/wheels` から計算したもので、配布元（PyPI等）の公表値との来歴照合はしていない。文書にもその旨が明記されている。
6. **変異試験は、pipハッシュの否定試験3通りだけ。**
   製品・サービスのコードに変更はないため、それ以外の変異試験は行っていない。

## 保存物（`target/checker51/`）

| 区分 | ファイル |
|---|---|
| 開始・終了時の状態 | `start.txt`、`end-check.txt`、`temp-filesystems.txt` |
| 環境の準備 | `setup.txt`、`setup2.txt`、`build-absent.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.log`、`run-doc.start`、`run-doc.exit` |
| 中断した初回の記録 | `aborted-*` |
| 数え直し | `verify-own.txt`（判定側の実行）、`verify-impl.txt`（実装者の実行）、`impl-tree.txt` |
| wheel照合 | `req_hash.py`・`req-hash.txt`、`wheel_sha.py`・`own-extra*.txt` |
| 否定試験 | `hash-enforce.sh`・`hash-enforce.txt`、`neg/` |
| 再実行出力のダイジェスト | `replay-hash.sh`、`*.list`、`replay-digest.txt` |
| 指定起点との独自比較 | `o51.txt`、`o51/` |
