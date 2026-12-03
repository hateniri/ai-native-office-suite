# 第47バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-03）

## 対象と検証環境

- 起点は第46バッチの判定記録 `59e626e`。対象は次の3コミット。
  - 指示書 `023bdfa`
  - 結果文書の追記と自己検証 `b24292a`
  - push 記録 `06d083e`（HEAD）
- 本バッチの中身は次の3つ。
  - 結果文書への追記：サービス回帰の再実行規則と、HTTP 読み取り25秒の追加例。
  - サービス区間の新しい駆動と、その組み立てコマンドの新節。
  - 新しい複製・新しいビルド先・新規 venv での直列の再検証。
- 検証の作法は第46バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker47/src` に複製し、`06d083e` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書から次の3つを切り出した。
    - 掲載 `sh` ブロック → `doc-script.sh`。SHA-256 `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124` で、第46バッチ判定の切り出し・実装者の `target/batch47/documented.sh` と全バイト一致。
    - 新節のサービス区間 → `service-section.sh`。
    - 組み立てコマンド → `launch.sh`。`bash -n` で構文エラーなし。
  - 新節の指示どおり、複製のリポジトリルートから組み立てコマンドを無改変で1回実行した。
    - 実行用コピー `src/target/plugin-audit.GjoHGoz5` が作られた。SHA-256 は `6a9f1bfcb0ad79294460dee620c4e6cb1675df21757d99046281658cd35387e2`。
    - これは実装者の `target/batch47/assembled.sh` と全バイト一致し、WORKLOG 記載の SHA-256 とも一致した。
    - `REPEAT_DOC_REPLAY=1` は組み立てコマンドが設定する。即時 EOF 観測は既定オフ。
  - 手順の検証ディレクトリは `target/checker47/src/target/batch40-check.TIebLJ2O`。
    - ビルド先はその下の `target`（`CARGO_TARGET_DIR`）。
    - 起点製品はその下の `baseline-target`（手順に固定された `ccbfad0`）。
- 独立性：
  - Cargo ホームは `target/checker47/cargo`。自分の第46バッチ判定用を複写したもの。
  - 一時領域は手順が作る `product-tmp`・`service-tmp/{plain,bpf}` と、判定用の `venv-tmp`・`own-tmp`。すべて /tank の zfs 上にある。
  - サービス用 venv は、手順の開始前に複製の `target/batch18/venv` へ新規作成した。`TMPDIR=target/checker47/venv-tmp` とし、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定した。
  - 実装者の `target/batch47/` は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0、CPython 3.14.4。
- 重い工程は初回から直列だった。
  - 手順の `timeline` は19組で、各 START は直前の END の後にあり（重複0件）、全工程の終了コードは0。
  - 全体は 03:50:01–05:36:57 UTC。`run-doc.exit` は `rc=0`。
  - 中断・失敗による再実行は0件。
  - venv の作成は手順の前、独自比較・独自の集計関数の確認は手順の外で行った。いずれも軽い工程。
- 本判定の開始は 03:48:28 UTC。

参照：[バッチ指示書](BATCH47_INSTRUCTIONS.md)・[サービス回帰の両方式計測](PLUGIN_AUDIT_SPELLING.md#サービス回帰の両方式計測)・[サービス回帰の初回と再実行](PLUGIN_AUDIT_SPELLING.md#サービス回帰の初回と再実行)・[第46バッチ判定](REVIEW_BATCH46.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `59e626e..06d083e` は3コミット・3ファイルで、追加317行・削除0行。<br>`023bdfa` は `docs/BATCH47_INSTRUCTIONS.md` だけ（34行）。<br>`b24292a` は `docs/PLUGIN_AUDIT_SPELLING.md`（151行追加）と `WORKLOG.md`。<br>`06d083e` は `WORKLOG.md` だけ。WORKLOG は計132行。<br>`crates/`（試験を含む）、`services/`（試験の期限値を含む）、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>削除行は0で、過去の記録は書き換えられていない。既存の掲載 `sh` ブロックも不変。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.TIebLJ2O/target`、03:50:00 UTC）が記録された。<br>`cargo build --locked --workspace` は 03:50:01 UTC 開始（開始時 load average 4.74）、371.20秒、終了コード0。<br>`Compiling` は177行。<br>起点製品も `baseline-target` に新規ビルドした（281.59秒、終了コード0、`Compiling` 176行）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0（97.49秒）で、`warning`／`error` 行は0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` で実行した。`TMPDIR` は `product-tmp`（/tank）。<br>seccomp あり（03:57:54 UTC 開始、開始時 5.68、2,049.02秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（04:32:04 UTC 開始、開始時 6.23、1,745.69秒、終了コード0）：**220件成功**・失敗0・無視0。<br>件数は18個の `test result` 行の合計。<br>監査関連の単独実行（`plugin_row_audit_`）は **23件成功**（292.27秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。<br>名前なし行は方式ごとに別に数えて、両方式とも0行（seccomp あり1,089行、なし831行）。<br>監査関連の単独実行、固定出力、起点比較3回、独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組を、工程ごとのトレースで数えた。`replay/` は 05:11:24–05:13:35 UTC、`replay-check/` は 05:13:36–05:15:26 UTC。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は0で、外部接続は **0回**。<br>各組で、接続元 PID は18個・各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。 |
| 文書再実行の出力 | 両組の出力のうち、実行ごとに生成される状態ファイル（`.office-actors.json`・`.office-plugin-registry.sqlite3`）を除く84個を、パスを正規化して SHA-256 で比較した。次の3つですべて一致した。<br>・自分の今回（`TIebLJ2O`）<br>・実装者の今回（`aNRzt6EK`）<br>・第46バッチ判定（`f4f9QXES`） |
| 新規 venv | `TMPDIR=target/checker47/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` を実行し、終了コード0。<br>wheel を絶対パスで `pip install --no-index --find-links` に渡して導入し、終了コード0。複製内に wheel は0個。<br>`pip check` は「No broken requirements found.」。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致。<br>トレース（`connect`／`bind`／名前なし）は作成 0／1／0、導入 0／1／0。`bind` はいずれも `::1`。 |
| サービス回帰 | 新しい駆動で、手順の全工程（製品・監査・起点比較・文書2組）の終了後に実行した。<br>Python の選択先：各試行の `python.log` で確認した。<br>・`sys.executable` は、複製に新規作成した `target/checker47/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、方式専用の `service-tmp/plain`・`service-tmp/bpf`（/tank の zfs）。<br>seccomp なし・試行1（05:15:27 UTC 開始、開始時 load average 3.95 / 6.34 / 8.16）：**Ran 39 tests、OK**。unittest 608.271秒、strace 込み 612.18秒、終了コード0。<br>seccomp あり・試行1（05:25:41 UTC 開始、開始時 2.94 / 3.94 / 6.02）：**Ran 39 tests、OK**。unittest 675.066秒、strace 込み 676.56秒、終了コード0。<br>両方式とも初回で39件全件成功（失敗・エラー・スキップ0）したので、駆動は再実行を行わなかった（試行2・3のディレクトリなし）。<br>各試行の `result.json` は `tests_ok: true`、`network_ok: true`、`unresolved: 0` だった。 |
| 通信（サービス） | 両方式・各試行で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（戻り値0）。<br>名前なし行は、方式ごとに別に数えて両方式とも0行。<br>unfinished／resumed の分割は両方式とも0。<br>外部接続は **0回**。<br>手順末尾の `awk` 集計（`service-<方式>-1.trace` の記号リンク経由）と、`result.json` と、自分の `awk` の3つが一致した。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` の `content_hash` を直接読んでも一致した。<br>実 stdio の `file_read_meta` でも、手順の比較と独自比較で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも）。レジストリ全60項目のうち `x_implemented` が真のものも34件。<br>`--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に、独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じる同期実装）で同じ2バイナリを3回比較した。3回とも `equal=True`、6応答 **33,478 B**、SHA-256 同一。トレースの `connect`・`bind`・名前なし行は0。 |
| GitHub 反映 | 判定開始時（03:48 UTC）と全工程の終了後（05:38 UTC）のどちらでも、次の3つが `06d083e396f108c57e688e3282968e9096b25a9a` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点ともクリーンだった（本ファイル作成前）。 |

## 本バッチの中身

### 仕様適合（作業内容1〜3）

追記は既存の「サービス回帰の両方式計測」の節（711行）の末尾に2段落、`## 再実行` の冒頭に入口の1文、文書末尾に新節「サービス回帰の初回と再実行」（924行）を加えたもの。既存の行は1行も変わっていない。

- **作業内容1（再実行規則）**：指示書の (a)〜(e) をすべて書いている。
  - (a) 初回は片方が失敗しても、無効 → 有効の順に両方式を実行する。
  - (b) 全件成功しなかった方式だけを、同じ製品・同じ新規 venv・同じ方式専用の /tank 上の `TMPDIR` で、初回の後に最大2回まで単独で再実行できる。
  - (c) 各試行について次を残す。因果関係を特定できないときは、その旨も記録する。
    - 1・5・15分の load average
    - 成功・失敗・エラー・スキップの件数
    - 試験名と例外
    - 終了コード
    - トレースの保存先
  - (d) 受け入れ条件は、両方式それぞれで、いずれか1回が39件全件成功し、全試行で外部接続0回であること。初回と再実行の記録はすべて保持する。外部接続は指示書の「外部接続0回」を全試行に掛けた形で、指示より厳しい側である。
  - (e) 期限値を維持し、見直しは複数バッチの再実行記録がそろってから別途判断する、と書いている。
- **作業内容2（駆動の整備）**：サービス区間の新しい駆動と、それを掲載 `sh` に差し込む組み立てコマンドを新節として追加した。既存の掲載 `sh` の本文と工程の意味は変えていない。
  - 組み立ては、元の `for mode in plain bpf` から末尾集計の直前までを新しい区間に置き換える。末尾の集計2本は残し、最後に `exit "$service_status"` を返す。
  - 本判定の組み立て結果は、実装者のものと全バイト一致した。
  - `bash -n` の結果は WORKLOG に記録されている。本判定でも、組み立てコマンドと実行用コピーの両方で、構文エラーなく実行された。
  - 試行別ディレクトリ `service-attempts/<方式>/<試行番号>/` に、`python.log`・`tests.load`・`tests.log`・`tests.time`・`exit`・`network.trace`・`result.json`・`status`・`summary.stderr` が残ることを、自分の実行で確認した。
- **作業内容3（追加例）**：`test_loopback_kill_restart_approve_and_reject` を名指しして、次を記録している。
  - HTTP 読み取り25秒の `TimeoutError: timed out`
  - 開始時 load average 11.17
  - 単独再実行で39件成功したこと
  - 子の到達待ち40秒・署名期限12秒・親期限18秒に加える観測例であること
  - 高負荷時に確実に通るとは書いていない。高負荷時の締切・応答期限は「後続の確認事項」としている。リンク先 `REVIEW_BATCH46.md#指摘留意判定を変えないもの` は実在する見出し（116行）を指す。

### 新しい集計関数の独立確認

駆動の合否は `summarize_service` の判定で決まる。そこで、掲載の関数をそのまま取り出し、過去の実データと手を加えた入力で動かした（`target/checker47/own-control/`）。

| 入力 | 結果 |
|---|---|
| 第46バッチ判定の無効初回（HTTP 25秒でエラー1） | `ran 39`・`passed 38`・`errors 1`、`tests_ok` 偽、`network_ok` 真（`connect` 28） |
| 第46バッチ実装者の有効初回（エラー2） | `passed 37`・`errors 2`、`tests_ok` 偽、例外の詳細2件 |
| 第46バッチ判定の有効再実行（成功、分割 `connect` 2組・名前なし1行） | `tests_ok` 真・`network_ok` 真、`unresolved 0`、`unnamed 1` |
| 集約行より前で途切れたログ（終了コード137） | `ran null`、`tests_ok` 偽 |
| 成功ログ＋外部 IPv4 への `connect` 1行 | `external 1`、`network_ok` 偽 |
| 成功ログ＋外部 IPv6 への分割 `connect` | `external 1`、`network_ok` 偽 |
| 成功ログ＋再開行のない `<unfinished ...>` | `unresolved 1`、`network_ok` 偽 |

いずれも規則どおりの判定だった。実装者の制御試験5通り（`target/batch47/control.log`）の試行順と最終終了コードも、規則と一致していた。5通りは、回復・上限到達・スキップ・外部 IP・初回成功。

### 実装者の自己検証の読み取り

実装者の保存ログ（`target/batch47/src/target/batch40-check.aNRzt6EK` と `target/batch47/`）を読み、WORKLOG の数値と突き合わせた。すべて一致した。

- **ビルド**：事前不在 01:25:49.848 UTC、371.97秒、`Compiling` 177行。fmt 0 B、Clippy の警告0。
- **製品**：seccomp あり 220／0／0、なし 220／0／0。いずれも18個の `test result` 行の合計。監査関連23件成功。製品トレースの名前なし行は両方式とも0。
- **サービス**：両方式とも試行1で39件 OK、再実行0回。
  - 開始時負荷は、無効 8.20 / 12.33 / 14.05、有効 11.84 / 8.56 / 11.08。
  - `result.json` は両方式とも `tests_ok`・`network_ok` が真。
  - `connect` 30・`bind` 22・名前なし0・分割0。宛先の内訳も WORKLOG の表どおり。
  - `sys.executable` は実装者の複製の新規 venv、`TMPDIR` は方式別。
- **トレース21本**：自分の `awk` で数え直した。
  - 製品・監査・固定出力・掲載起点と指定起点 `59e626e` の比較は、すべて0／0／0。
  - 各組の `sql.trace` は36回。
- **固定・比較**：`fixed`・`origin47-fixed` の3ハッシュとレジストリが一致した。比較6本（掲載起点3・指定起点3）は、すべて 33,478 B・同じ SHA-256。
- **工程**：`timeline` は START／END 各27行で重複0件、全工程が終了コード0。最終終了コード（`target/batch47/exit`）は0。
- 本判定で独立に再計算していない点が1つある。WORKLOG の「pip の導入記録にある全 wheel の `file://` パスと SHA-256 を元ファイルと照合した」は、実装者の記録を読んだだけである。本判定の venv では、`pip freeze` の全行一致と `pip check` で代えた。

## 指摘・留意（判定を変えないもの）

1. **今回は再実行の経路が実地では通っていない。**
   - 実装者・判定とも、両方式が初回で39件成功した。
   - 開始時の1分 load average は、実装者が 8.20・11.84、判定が 3.95・2.94 だった。判定の全工程の開始時負荷は 2.94〜11.43。
   - 再実行の分岐は、実装者の制御試験5通りと、本判定の集計関数の確認（前節）でしか通していない。
   - 新しい駆動が実サービスの失敗のあとに方式別の再実行を行う動きは、後続バッチで実際に失敗が起きたときに、記録と合わせて確かめる必要がある。
   - 第26バッチ留意2・第38バッチ判定留意1・第46バッチ判定留意1・2の高負荷時の締切・応答期限は、引き続き後続の確認事項である。本バッチでも高負荷時の確認は取れていない。
2. **集計関数が「外部接続」とみなす範囲。**
   - `AF_INET`／`AF_INET6` のループバック以外への `connect` を外部とする。
   - `AF_UNIX` は宛先を記録するだけで、外部には数えない。名前なし行も合否に使わない（別計数のみ）。
   - これは従来の規則（名前なし行は別計数、nscd の `ENOENT` は外部ではない）と整合する。ただし、`AF_UNIX` で別のローカルサービスに接続した場合も合格になる点は、宛先の一覧（`destinations`）で人が確かめる必要がある。今回の宛先は nscd だけだった。
3. **venv を作る位置が、実装者と本判定で異なる。**
   - 実装者は、自分の実行全文 `run.sh` の中で、文書2組目の後に作成した。
   - 本判定は、新節の「上記の手順で `target/batch18/venv` を新規作成する」に従い、組み立てコマンドの前に作成した。
   - どちらもサービス回帰の前で、新規作成・絶対パスの wheel・/tank の `TMPDIR` という条件は満たしている。
4. **組み立てコマンドは実行用コピーを複製の `target/` に残す**（`plugin-audit.XXXXXXXX`）。Git 管理外で作業ツリーのクリーンさには影響しないが、同じ複製で繰り返すとコピーが増える。
5. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。本ファイルは指示に従い、コミット・push していない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker47/` にある。

- `doc-script.sh`・`service-section.sh`・`launch.sh`：結果文書から切り出した掲載 `sh`、新しいサービス区間、組み立てコマンド。
- `run-doc.sh`：Cargo ホームを指定して `launch.sh` を複製のリポジトリルートで起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`06d083e` の複製。
  - `src/target/batch40-check.TIebLJ2O/` が手順の検証ディレクトリ。`timeline`、各工程の記録、`service-attempts/` がある。
  - `src/target/plugin-audit.GjoHGoz5` が組み立てられた実行用コピー。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と依存導入の記録。
- `own-control/`：集計関数の独立確認に使った入力と `result.json`。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較。
- 文書再実行の出力比較には、第46バッチ判定の `target/checker46/replay-hash.sh` を使った。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
