# 第43バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-02）

## 対象と検証環境

- 起点は第42バッチの判定記録 `494489f`。対象は指示書 `d22a053`、実装 `e98212f`、push 記録 `dcc6949`（HEAD）。
- 本バッチの中身は、結果文書への2段落の追記と、新しい複製・新しいビルド先・新規 venv での再検証である。
  - 1段落目：seccomp 有効時の製品トレースで名前なし行の数が回ごとに変わること。
  - 2段落目：venv を作るときは常に /tank 上の `TMPDIR` を使うこと。
- 検証の作法は第42バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker43/src` に複製し、`dcc6949` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書の `## 再実行` の sh ブロック（739〜909行）を切り出して `doc-script.sh` とした。
    - SHA-256 は `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124`。
    - 第42バッチ判定の切り出しと `cmp` で全バイト一致し、実装者の `target/batch43/documented.sh` とも一致した。`bash -n` で構文エラーはなかった。
    - 無改変のまま、`REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker43/src/target/batch40-check.w8Rg8o0h`。
    - ビルド先はその下の `target`（`CARGO_TARGET_DIR`）。
    - 起点製品はその下の `baseline-target`。手順に固定された `ccbfad0` から展開したもの。
- 独立性：
  - Cargo ホームは `target/checker43/cargo`。自分の第42バッチ判定用 Cargo ホームを複写したもので、実装者の Cargo ホームは使っていない。手順は `CARGO_NET_OFFLINE=true` で動いた。
  - 一時領域は手順が作る `product-tmp`・`service-tmp` と、判定用の `venv-tmp`・`own-tmp`。すべて /tank の zfs 上にある。
  - サービス用 venv は、今回の追記の文言どおりに複製の `target/batch18/venv` へ新規に作った。`TMPDIR=target/checker43/venv-tmp` とし、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定した。
  - 実装者の `target/batch43/`（複製・検証ディレクトリ・スクリプト）は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
  - 手順の後に、第39バッチのチェッカーの `compare39.py` と、自分の `awk`・PID 突き合わせ・出力比較で追加照合した。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。
  - venv の作成は手順の開始前、独自比較は手順の終了後に行った。いずれも軽い工程。
  - 手順の `timeline` は19組で、各 START は直前の END の後にあり（重複0件）、終了コードは全工程0だった。
  - 全体は 08:18:14–10:09:45 UTC で、中断・失敗による再実行は0件。

参照：[バッチ指示書](BATCH43_INSTRUCTIONS.md)・[名前なし行の変動](PLUGIN_AUDIT_SPELLING.md#新しいビルド先と製品回帰)・[venv の前提](PLUGIN_AUDIT_SPELLING.md#再実行)・[第42バッチ判定](REVIEW_BATCH42.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `494489f..dcc6949` は3コミット・3ファイルで、追加135行・削除0行。<br>`d22a053` は `docs/BATCH43_INSTRUCTIONS.md` だけの単独コミット（25行）。<br>`e98212f` は `docs/PLUGIN_AUDIT_SPELLING.md`（2段落・4行追加）と `WORKLOG.md`。<br>`dcc6949` は `WORKLOG.md` だけ。<br>次の範囲の差分は0行：`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas`。<br>結果文書・WORKLOG とも削除行は0で、過去の記録は書き換えられていない。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.w8Rg8o0h/target`、08:18:13 UTC）が記録された。<br>`cargo build --locked --workspace` は 08:18:14 UTC 開始、194.91秒、終了コード0。<br>`Compiling` は177行で、ワークスペースの全5クレートを含む。<br>起点製品も `baseline-target` に新規ビルドした（287.86秒、終了コード0、`Compiling` 176行）。<br>実装者の記録（187.58秒、`Compiling` 177行）とも整合する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0で、`warning`／`error` 行は0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` で実行した。<br>seccomp あり（08:22:48 UTC 開始、開始時 load average 2.70、1,723.52秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（08:51:33 UTC 開始、開始時 2.20、2,268.10秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功した。件数は18個の `test result` 行の合計。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功した（235.25秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。<br>名前なし行は、seccomp ありで **2行**（トレース1,088行中）、seccomp なしで0行（834行中）。<br>2行の内訳は `1043446 ???( <unfinished ...>` と `1043445 ???( <detached ...>` が各1行で、手順の `awk` が `unnamed` として別に数えている。名前付き呼び出しの集計には入っていない。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組を、工程ごとのトレースで数えた。`replay/` は 09:38:56–09:41:37 UTC、`replay-check/` は 09:41:38–09:44:21 UTC。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0で、外部接続は **0回**。<br>各 `sql.trace` で、接続元 PID は18個で各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。<br>実装者の記録（各組36回）と一致した。 |
| 文書再実行の出力 | 掲載 SQL 18本の出力と数値判定の出力について、パスを正規化して比較した。次の4つがすべて一致した。<br>・自分の `replay/` と `replay-check/`<br>・実装者の今回（`batch40-check.UcXdTUpB`）<br>・第42バッチ判定（`batch40-check.FCZCEKLu`）<br>登録簿ファイル（`.sqlite3`・`.office-actors.json`）自体は2組の間でバイト一致しない。これは作成のたびに変わる内容を含むためで、掲載手順も SQL の出力で照合している。 |
| 新規 venv | 下の「本バッチの中身」を参照。追記の文言どおりの経路で作成・導入・`pip check` が成功した。<br>導入された46配布物の `pip freeze` は、共有の `target/batch18/venv` と完全一致した。外部接続は0回。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：両回とも `check_tmpdir` の出力で確認した。<br>・`sys.executable` は、複製に新規作成した `target/checker43/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、手順の `service-tmp`（/tank の zfs）。<br>seccomp なし（09:44:22 UTC 開始、開始時 load average 6.31）：**Ran 39 tests、OK**。unittest 826.089秒、strace 込み 833.85秒、終了コード0。<br>seccomp あり（09:58:17 UTC 開始、開始時 9.87）：**Ran 39 tests、OK**。unittest 684.689秒、strace 込み 688.14秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップは0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行、名前なし行は0、外部接続は **0回**。<br>実装者の記録（両方式とも30・22・0）と一致した。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` 出力を直接読んでも一致した。<br>実 stdio の `file_read_meta` でも、手順の比較と独自比較の両方で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。最終・起点とも、手順と独自比較の両方で確認した。レジストリ全60項目のうち `x_implemented` が真のものも34件だった。<br>`--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0だった。<br>手順の後に、独自の `compare39.py` で同じ2バイナリを3回比較した。これは ID 2〜6 がそろってから stdin を閉じる同期実装である。3回とも6応答 **33,478 B** が全バイト一致し、SHA-256 も同じだった。トレースの `connect`・`bind`・名前なし行は0。 |
| GitHub 反映 | 次の3つは、判定開始時（08:17:24 UTC）と手順終了後（10:10 UTC 頃）のどちらでも `dcc6949be9e3eea02157857bf983001be2096366` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点ともクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`d22a053..e98212f`、08:06:54 UTC）とも矛盾しない。 |

## 本バッチの中身

### venv 作成時の `TMPDIR` の常用（作業内容1）

追記は「再実行」の前提部分にある、第42バッチで追加した venv の段落の直後に入った1段落で、次の3点を述べている。

- この検証機で venv を新規作成するときは、失敗が再現するかどうかにかかわらず、毎回 /tank 上の一時ディレクトリの絶対パスを `TMPDIR` に設定する。
- `/tmp` のままの作成は、第41バッチ判定で失敗し、第42バッチ判定で成功した。
- `/tmp` は tmpfs で、作成の成否はその時点の使用状況に左右される。

この3点は、第41・42バッチ判定の記録（各判定の留意1）と一致する。

この文言どおりに作業した結果は次のとおり。

- **venv の作成**：`TMPDIR=target/checker43/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` を実行し、終了コード0。トレースは `connect` 0、`bind` 1（`::1`、戻り値0）、名前なし0。
- **wheel の導入**：`pip install --no-index --find-links /tank/…/target/batch18/wheels` で実行し、終了コード0。46配布物が導入された。トレースは `connect` 0、`bind` 1（`::1`）、名前なし0。
- **依存の確認**：`pip check` は「No broken requirements found.」で終了コード0。`pip freeze` は46行で、共有 venv と全行一致した。
- **サービス回帰**：この venv で、両方式とも39件成功した（上表）。
- **作業時の `/tmp`**：tmpfs 31G のうち 25G を使用中（80%）だった。

今回は `/tmp` での作成を試していない。追記の方針は、再現するかどうかを問わず常に /tank を使うことなので、試す必要はない。

### seccomp 有効時の名前なし行の変動（作業内容2）

追記は「新しいビルド先と製品回帰」の節の結果の段落の直後に入った1段落で、次の内容を述べている。

- seccomp 有効時の製品トレースの名前なし行の数は、実行ごとに変わる。
  - 第41バッチ判定：2行（`<detached ...>` と `<unfinished ...>` が各1行）
  - 第42バッチ実装者：1行（`<detached ...>`）
  - 第42バッチ判定：0行
- 同じ3回の seccomp 無効時は、毎回0行だった。
- 現行の手順どおり、`???(` で始まる行を `unnamed` として、名前付き `connect`・`bind` とは別に数える。

照合の結果は次のとおり。

- **過去3回の保存トレースの数え直し**：3回の検証ディレクトリ（`lCJ0ls5I`、`xfuuHSFm`、`FCZCEKLu`）の製品トレース6本を、自分の `awk` で数え直した。結果は追記の数値・内訳とすべて一致し、`connect`・`bind` はいずれも0だった。

  | 実行 | seccomp あり：名前なし行 | seccomp なし：名前なし行 |
  |---|---|---|
  | 第41バッチ判定 | 2（`detached` 1、`unfinished` 1） | 0 |
  | 第42バッチ実装者 | 1（`detached`） | 0 |
  | 第42バッチ判定 | 0 | 0 |

- **指示書の前提の誤りと、追記での訂正**：指示書は、これら3回の行を「いずれも detached 行」とまとめていた。実際には、第41バッチ判定の2行のうち1行は `<unfinished ...>` である。追記は実測どおりに内訳を書いており、正しく訂正している。実装者は WORKLOG でもこの食い違いを明記している。
- **「seccomp 無効時は0行」の範囲**：追記はこれを「同じ3回」に限定している。この限定は必要で、かつ正しい。
  - 第37バッチ判定では、seccomp 無効時にも `???( <unfinished ...>` が2行あった（[第37バッチ判定の留意1](REVIEW_BATCH37.md#指摘留意判定を変えないもの)）。
  - 結果文書の既存の段落（732行）も、seccomp の有無にかかわらず名前なし行が出得ると書いている。
  - したがって「無効時は常に0行」とは一般化できず、追記はその一般化をしていない。
- **今回の実測**：seccomp ありの製品トレースに名前なし行が2行（`unfinished` 1、`detached` 1）、seccomp なしは0行だった。追記の「回ごとに変動する」と矛盾せず、記録方法（別計数）でも名前付き呼び出しは0回と確定できる。
  - 2行は、同じ試験プロセス群の SIGCHLD の直後に連続して記録されていた（PID 1043445・1043446）。タスク終了とトレース処理の競合という既存の説明と整合する。

### 実装者の自己検証の読み取り

- **実行環境**：実装者は `target/batch43/src`（`d22a053` の複製に今回の結果文書を上書きしたもの）で手順を実行した。製品・試験コードは `d22a053` と HEAD で同一なので、検証の対象としての違いはない。
- **トレース**：保存トレースを自分の `awk` で数え直した。結果はいずれも WORKLOG の表と一致した。
  - 製品は両方式とも `connect`・`bind`・名前なし行が0。
  - サービスは両方式とも30回・22回・0行。
  - 各組の `sql.trace` は36回。
  - 起点比較の追加工程（`origin43-*`）は0。
- **試験結果**：製品は両方式で220件成功・失敗0・無視0。サービスは両方式で39件 OK（plain 726.456秒、bpf 546.163秒）。
- **工程の順序**：venv の作成は文書再実行の後、サービス回帰の前に行われた。27工程で重複0件。
- **負荷の記録**：plain のサービス回帰の開始時は load average 3.22 で、`blender` 681% が動いていた。`494489f` のビルド付近では 8.73 まで上がっていた。指示書の引き継ぎ（共有マシンの外部負荷の記録）に沿っている。

## 指摘・留意（判定を変えないもの）

1. **指示書の前提が不正確だった。** 作業内容2で、過去3回の名前なし行を「いずれも detached」としていたが、第41バッチ判定には `<unfinished ...>` が1行含まれていた。実装者は実測に基づいて訂正しており、成果物（結果文書）は正確である。以後の指示書でトレースの内訳を引くときは、保存トレースから数え直した値を使うのが安全である。
2. **seccomp 有効時の名前なし行は、今回は2行だった。** 内訳は `unfinished` 1、`detached` 1。これで記録のある4回の値は 2・1・0・2 となり、変動するという追記の記述を補強する。seccomp 無効時は今回も0行だったが、第37バッチ判定の例があるため、無効時も0行とは限らない。手順の別計数を続けることで足りる。
3. **共有マシンの外部負荷。**
   - seccomp なしのサービス回帰の開始時は、load average 6.31 / 5.55 / 7.08。1秒標本の最大は他の処理の `grep` 100%、次いで `java` 8.49%だった。
   - seccomp ありの開始時は 9.87 / 6.83 / 6.41。`chrome-headless` 205.22%、`grep` 93.04%、`dockerd` 79.13%、`kcompactd0` 35.65%が動いていた。
   - それでも両方式とも1回目で全件成功した。第26バッチ留意2・第38バッチ判定留意1の締切試験は、今回の負荷では失敗しなかった。
4. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker43/` にある。

- `doc-script.sh`：結果文書から切り出した掲載手順。第42バッチ判定の切り出しと全バイト一致する。
- `run-doc.sh`：掲載手順を Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`dcc6949` の複製。
  - `src/target/batch40-check.w8Rg8o0h/` が手順の検証ディレクトリ（`timeline`、各工程の `.time`・`.load`・`.trace`・ログ）。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較の結果とトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
