# 第44バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-02）

## 対象と検証環境

- 起点は第43バッチの判定記録 `9aa2cc7`。対象は指示書 `5e54fac`、実装 `69d2245`、push 記録 `fe0b43e`（HEAD）。
- 本バッチの中身は、結果文書への1段落の追記と、新しい複製・新しいビルド先・新規 venv での再検証である。
  - 追記は、seccomp 有効時の名前なし行の4回分の記録（2・1・0・2）と、seccomp 無効時も0行とは限らないこと（第37バッチ判定の反例）を述べる。
- 検証の作法は第43バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker44/src` に複製し、`fe0b43e` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書の `## 再実行` の sh ブロック（741〜911行）を切り出して `doc-script.sh` とした。
    - SHA-256 は `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124`。
    - 第43バッチ判定の切り出しと `cmp` で全バイト一致し、実装者の `target/batch44/documented.sh` とも一致した。`bash -n` で構文エラーはなかった。
    - 無改変のまま、`REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker44/src/target/batch40-check.HJGAgtmg`。
    - ビルド先はその下の `target`（`CARGO_TARGET_DIR`）。
    - 起点製品はその下の `baseline-target`。手順に固定された `ccbfad0` から展開したもの。
- 独立性：
  - Cargo ホームは `target/checker44/cargo`。自分の第43バッチ判定用 Cargo ホームを複写したもので、実装者の Cargo ホームは使っていない。
  - 一時領域は手順が作る `product-tmp`・`service-tmp` と、判定用の `venv-tmp`・`own-tmp`。すべて /tank の zfs 上にある。
  - サービス用 venv は、結果文書の文言どおりに複製の `target/batch18/venv` へ新規に作った。`TMPDIR=target/checker44/venv-tmp` とし、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定した。
  - 実装者の `target/batch44/`（複製・検証ディレクトリ・スクリプト）は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
  - 手順の後に、第39バッチのチェッカーの `compare39.py` と、自分の `awk`・PID 突き合わせ・出力比較で追加照合した。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。
  - venv の作成は手順の開始前、独自比較は手順の終了後に行った。いずれも軽い工程。
  - 手順の `timeline` は19組で、各 START は直前の END の後にあり（重複0件）、終了コードは全工程0だった。
  - 全体は 12:41:20–14:42:52 UTC で、中断・失敗による再実行は0件。

参照：[バッチ指示書](BATCH44_INSTRUCTIONS.md)・[名前なし行の記録](PLUGIN_AUDIT_SPELLING.md#新しいビルド先と製品回帰)・[第43バッチ判定](REVIEW_BATCH43.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `9aa2cc7..fe0b43e` は3コミット・3ファイルで、追加144行・削除0行。<br>`5e54fac` は `docs/BATCH44_INSTRUCTIONS.md` だけの単独コミット（26行）。<br>`69d2245` は `docs/PLUGIN_AUDIT_SPELLING.md`（1段落・2行追加）と `WORKLOG.md`（112行）。<br>`fe0b43e` は `WORKLOG.md` だけ（4行）。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>結果文書・WORKLOG とも削除行は0で、過去の記録は書き換えられていない。手順の sh ブロックも不変。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.HJGAgtmg/target`、12:41:19 UTC）が記録された。<br>`cargo build --locked --workspace` は 12:41:20 UTC 開始、308.22秒、終了コード0。<br>`Compiling` は177行で、ワークスペースの全5クレートを含む。<br>起点製品も `baseline-target` に新規ビルドした（332.65秒、終了コード0、`Compiling` 176行）。<br>実装者の記録（266.53秒、`Compiling` 177行）とも整合する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0で、`warning`／`error` 行は0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` で実行した。<br>seccomp あり（12:48:21 UTC 開始、開始時 load average 4.17、2,419.49秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（13:28:41 UTC 開始、開始時 13.71、1,957.55秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功した。件数は18個の `test result` 行の合計。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功した（170.82秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。<br>名前なし行は両方式とも0行（seccomp あり1,082行、なし834行）。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組を、工程ごとのトレースで数えた。`replay/` は 14:10:54–14:14:03 UTC、`replay-check/` は 14:14:05–14:16:51 UTC。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0で、外部接続は **0回**。<br>各 `sql.trace` で、接続元 PID は18個で各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。<br>実装者の記録（各組36回）と一致した。 |
| 文書再実行の出力 | 掲載 SQL 18本の出力と数値判定の出力について、パスを正規化して SHA-256 で比較した。次の3つの検証ディレクトリの両組がすべて一致した。<br>・自分の今回（`HJGAgtmg`）<br>・実装者の今回（`H6yMHCNe`）<br>・第43バッチ判定（`w8Rg8o0h`） |
| 新規 venv | `TMPDIR=target/checker44/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` を実行し、終了コード0。<br>`pip install --no-index --find-links /tank/…/target/batch18/wheels` で導入し、終了コード0。複製内に wheel は存在しなかった。<br>`pip check` は「No broken requirements found.」で終了コード0。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致した。<br>トレースは作成・導入とも `connect` 0、`bind` 1（`::1`）、名前なし0。<br>作業時の `/tmp` は tmpfs 31G のうち 25G 使用（80%）。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：両回とも `check_tmpdir` の出力で確認した。<br>・`sys.executable` は、複製に新規作成した `target/checker44/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、手順の `service-tmp`（/tank の zfs）。<br>seccomp なし（14:16:53 UTC 開始、開始時 load average 19.09）：**Ran 39 tests、OK**。unittest 853.495秒、strace 込み 858.22秒、終了コード0。<br>seccomp あり（14:31:12 UTC 開始、開始時 2.88）：**Ran 39 tests、OK**。unittest 697.239秒、strace 込み 699.19秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップは0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行、名前なし行は0、外部接続は **0回**。<br>実装者の記録（両方式とも30・22、名前なしは plain 1・bpf 0）と、名前付き呼び出しの数・宛先が一致した。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` 出力を直接読んでも一致した。<br>実 stdio の `file_read_meta` でも、手順の比較と独自比較の両方で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。最終・起点とも、手順と独自比較の両方で確認した。レジストリ全60項目のうち `x_implemented` が真のものも34件だった。<br>`--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0だった。<br>手順の後に、独自の `compare39.py` で同じ2バイナリを3回比較した。これは ID 2〜6 がそろってから stdin を閉じる同期実装である。3回とも6応答 **33,478 B** が全バイト一致し、SHA-256 も同じだった。トレースの `connect`・`bind`・名前なし行は0。 |
| GitHub 反映 | 判定開始時（12:39 UTC 頃）と手順終了後（14:44 UTC）のどちらでも、次の3つが `fe0b43e1f98772ef7d60397d8dd7fe05d6a32caa` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点ともクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`5e54fac..69d2245`、12:36:09 UTC）とも矛盾しない。 |

## 本バッチの中身

### 名前なし行の4回分の記録と seccomp 無効時の反例（作業内容1・2）

追記は「新しいビルド先と製品回帰」の節にある、第43バッチで追加した名前なし行の段落の直後に入った1段落で、次の内容を述べている。

- 第43バッチ判定の seccomp 有効時の名前なし行は2行（`<unfinished ...>` と `<detached ...>` が各1行）。
- 4回の記録は順に2・1・0・2行で、件数が実行ごとに変わり得ることを改めて確認した。
- seccomp 無効時はこの4回とも0行だったが、第37バッチ判定では無効時にも `<unfinished ...>` が2行あった。
- どちらの方式でも、名前なし行を `unnamed` として名前付き `connect`・`bind` と別に数えればよい。

指示書の (a)(b) と作業内容2の3点（反例の明記、「同じ3回」の記述を範囲の事実として残すこと、現行方式で足りるとの一言）をすべて満たしている。既存の段落は書き換えられていない。

照合の結果は次のとおり。

- **保存トレースの数え直し**：自分の `awk` で、各回の製品トレースを数え直した。結果は追記の数値・内訳とすべて一致した。

  | 実行 | seccomp あり：名前なし行 | seccomp なし：名前なし行 | `connect`／`bind` |
  |---|---|---|---|
  | 第41バッチ判定（`lCJ0ls5I`） | 2（`detached` 1、`unfinished` 1） | 0 | 0／0 |
  | 第42バッチ実装者（`xfuuHSFm`） | 1（`detached`） | 0 | 0／0 |
  | 第42バッチ判定（`FCZCEKLu`） | 0 | 0 | 0／0 |
  | 第43バッチ判定（`w8Rg8o0h`） | 2（`unfinished` 1、`detached` 1） | 0 | 0／0 |
  | 第37バッチ判定（`target/checker37`） | 1（`detached`） | **2（`unfinished` 2）** | 0／0 |

- **第37バッチの反例**：seccomp なしのトレースの288行目（PID 1700860）と636行目（PID 1734190）が `???( <unfinished ...>` で、それぞれ290行目・640行目で同じ PID が `killed by SIGKILL` で終わっていた。追記と REVIEW_BATCH37.md の実測欄の記述（「名前なし行2（どちらも `???( <unfinished ...>`）」）に一致する。
- **リンク先**：`REVIEW_BATCH43.md#指摘留意判定を変えないもの` と `REVIEW_BATCH37.md#受け入れ条件の実測` は、いずれも実在する見出しを指している。
- **今回の実行との整合**：今回は製品トレースの名前なし行が両方式とも0行だった。件数が回ごとに変わるという追記と矛盾しない。名前付きの `connect`・`bind` は別計数で0回と確定している。

### 実装者の自己検証の読み取り

- **実行環境**：実装者は `target/batch44/src`（`5e54fac` の複製に今回の結果文書を上書きしたもの）で手順を実行した。製品・試験コードは `5e54fac` と HEAD で同一なので、検証の対象としての違いはない。
- **トレース**：保存トレース22本を自分の `awk` で数え直した。結果はいずれも WORKLOG の表と一致した。
  - 製品は両方式とも `connect`・`bind`・名前なし行が0。
  - 指定起点 `9aa2cc7` の比較（`origin44-*`）と venv 構築3工程も、`connect` 0。`bind` は venv の作成・導入で各1（`::1`）。
  - 各組の `sql.trace` は36回。
  - サービスは両方式とも30回・22回。名前なし行は plain に1行（217行目、PID 1909404 の `???( <unfinished ...>`、次の行で同じ PID が `killed by SIGKILL`）、bpf に0行。
- **過去分の数え直し**：`past-products.log` の10本の記録（ファイル名・行番号・該当行）は、自分の数え直しと一致した。
- **試験結果**：製品は両方式で220件成功・失敗0・無視0。サービスは両方式で39件 OK。`sys.executable` は複製の新規 venv だった。
- **工程の順序**：27工程（掲載手順19、指定起点の比較5、venv 3）で重複0件。各工程の開始時の負荷標本が `timeline` に収録されている。

## 指摘・留意（判定を変えないもの）

1. **サービストレースにも名前なし行が出ることがある。** 実装者の seccomp なしのサービス回帰に `<unfinished ...>` が1行あった（直後に SIGKILL で終了）。今回の追記は製品トレースについての段落なので、記述の誤りではない。結果文書の既存の説明（732行付近、方式を問わず名前なし行が出得る）でも覆われており、手順の別計数で足りる。
2. **4回の比較対象の範囲。** 追記の「4回」は、指示書が定めた判定・実装者の4回である。第43・44バッチの実装者の実行と今回の判定は、いずれも製品トレースの名前なし行が両方式とも0行で、この4回には含まれていない。記述は範囲を明示しているので誤りではない。今後さらに回数を足す必要はなく、別計数を続けることで足りる。
3. **共有マシンの外部負荷。**
   - seccomp なしの製品回帰の開始時は load average 13.71 / 11.00 / 8.82 で、`containerd` 96.55%、`grep` 91.38% が動いていた。
   - seccomp なしのサービス回帰の開始時は 19.09 / 15.03 / 10.42 で、`chrome-headless` 211.50%・206.19%、`tesseract` 157.52% が動いていた。
   - ほぼ全工程の開始時に、他の処理の `grep` が1コアを使い切っていた（実装者の標本でも同じ）。
   - それでも全工程が1回目で成功した。第26バッチ留意2・第38バッチ判定留意1の締切試験は、今回の負荷では失敗しなかった。
4. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker44/` にある。

- `doc-script.sh`：結果文書から切り出した掲載手順。第43バッチ判定の切り出しと全バイト一致する。
- `run-doc.sh`：掲載手順を Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`fe0b43e` の複製。
  - `src/target/batch40-check.HJGAgtmg/` が手順の検証ディレクトリ（`timeline`、各工程の `.time`・`.load`・`.trace`・ログ）。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較の結果とトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
