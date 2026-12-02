# 第45バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-02）

## 対象と検証環境

- 起点は第44バッチの判定記録 `2f62698`。対象は指示書 `fa988ef`、実装 `69421aa`（結果文書と自己検証）、push 記録 `07b100c`（HEAD）。
- 本バッチの中身は、結果文書への1段落の追記と、新しい複製・新しいビルド先・新規 venv での再検証である。
  - 追記は、第44バッチ実装者の seccomp 無効時のサービストレースにあった名前なし行1行の実例と、サービスでも方式ごとに別計数を続けることを述べる。
- 検証の作法は第44バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker45/src` に複製し、`07b100c` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書の `## 再実行` の sh ブロック（743〜913行）を切り出して `doc-script.sh` とした。
    - SHA-256 は `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124`。
    - 第44バッチ判定の切り出しと `cmp` で全バイト一致し、実装者の `target/batch45/documented.sh` とも一致した。`bash -n` で構文エラーはなかった。
    - 無改変のまま、`REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker45/src/target/batch40-check.HFRBbhiU`。
    - ビルド先はその下の `target`（`CARGO_TARGET_DIR`）。
    - 起点製品はその下の `baseline-target`。手順に固定された `ccbfad0` から展開したもの。
- 独立性：
  - Cargo ホームは `target/checker45/cargo`。自分の第44バッチ判定用 Cargo ホームを複写したもので、実装者の Cargo ホームは使っていない。
  - 一時領域は手順が作る `product-tmp`・`service-tmp` と、判定用の `venv-tmp`・`own-tmp`。すべて /tank の zfs 上にある。
  - サービス用 venv は、結果文書の文言どおりに複製の `target/batch18/venv` へ新規に作った。`TMPDIR=target/checker45/venv-tmp` とし、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定した。
  - 実装者の `target/batch45/`（複製・検証ディレクトリ・スクリプト）は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
  - 手順の後に、第39バッチのチェッカーの `compare39.py` と、自分の `awk`・PID 突き合わせ・出力比較で追加照合した。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。
  - venv の作成は手順の開始前、独自比較は手順の終了後に行った。いずれも軽い工程。
  - 手順の `timeline` は19組で、各 START は直前の END の後にあり（重複0件）、終了コードは全工程0だった。
  - 全体は 17:11:12–18:37:06 UTC で、中断・失敗による再実行は0件。

参照：[バッチ指示書](BATCH45_INSTRUCTIONS.md)・[サービス回帰の両方式計測](PLUGIN_AUDIT_SPELLING.md#サービス回帰の両方式計測)・[第44バッチ判定](REVIEW_BATCH44.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `2f62698..07b100c` は3コミット・3ファイルで、追加143行・削除0行。<br>`fa988ef` は `docs/BATCH45_INSTRUCTIONS.md` だけの単独コミット（27行）。<br>`69421aa` は `docs/PLUGIN_AUDIT_SPELLING.md`（1段落・2行追加）と `WORKLOG.md`（110行）。<br>`07b100c` は `WORKLOG.md` だけ（4行）。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>結果文書・WORKLOG とも削除行は0で、過去の記録は書き換えられていない。手順の sh ブロックも不変。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.HFRBbhiU/target`、17:11:11 UTC）が記録された。<br>`cargo build --locked --workspace` は 17:11:12 UTC 開始、269.62秒、終了コード0。<br>`Compiling` は177行で、ワークスペースの全5クレートを含む。<br>起点製品も `baseline-target` に新規ビルドした（200.94秒、終了コード0、`Compiling` 176行）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0で、`warning`／`error` 行は0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` で実行した。<br>seccomp あり（17:17:32 UTC 開始、開始時 load average 3.35、1,580.69秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（17:43:54 UTC 開始、開始時 2.56、1,385.75秒、終了コード0）：**220件成功**・失敗0・無視0。<br>両回とも1回目で全件成功した。件数は18個の `test result` 行の合計。<br>続く監査関連の単独実行（`plugin_row_audit_`）は23件成功した（171.52秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。<br>名前なし行は両方式とも0行（seccomp あり1,084行、なし833行）。<br>監査関連の単独実行、固定出力、起点比較3回、手順後の独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組を、工程ごとのトレースで数えた。`replay/` は 18:13:49–18:15:45 UTC、`replay-check/` は 18:15:46–18:17:35 UTC。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0で、外部接続は **0回**。<br>各 `sql.trace` で、接続元 PID は18個で各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。 |
| 文書再実行の出力 | 掲載 SQL 18本の出力と数値判定の出力について、パスを正規化して SHA-256 で比較した。次の3つの検証ディレクトリの両組がすべて一致した。<br>・自分の今回（`HFRBbhiU`）<br>・実装者の今回（`YjNftJRV`）<br>・第44バッチ判定（`HJGAgtmg`） |
| 新規 venv | `TMPDIR=target/checker45/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` を実行し、終了コード0。<br>`pip install --no-index --find-links /tank/…/target/batch18/wheels` で導入し、終了コード0。複製内に wheel は存在しなかった。<br>`pip check` は「No broken requirements found.」で終了コード0。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致した。<br>トレースは作成・導入とも `connect` 0、`bind` 1（`::1`）、名前なし0。<br>作業時の `/tmp` は tmpfs 31G のうち 25G 使用（80%）。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：両回とも `check_tmpdir` の出力で確認した。<br>・`sys.executable` は、複製に新規作成した `target/checker45/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、手順の `service-tmp`（/tank の zfs）。<br>seccomp なし（18:17:36 UTC 開始、開始時 load average 2.04）：**Ran 39 tests、OK**。unittest 606.143秒、strace 込み 609.50秒、終了コード0。<br>seccomp あり（18:27:47 UTC 開始、開始時 2.47）：**Ran 39 tests、OK**。unittest 557.166秒、strace 込み 558.55秒、終了コード0。<br>両回とも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップは0。 |
| 通信（サービス） | 両方式で同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回（すべて戻り値0）。<br>それ以外の宛先は0行で、外部接続は **0回**。<br>名前なし行は、方式ごとに別に数えて **両方式とも0行**。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` 出力を直接読んでも一致した。<br>実 stdio の `file_read_meta` でも、手順の比較と独自比較の両方で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。最終・起点とも、手順と独自比較の両方で確認した。レジストリ全60項目のうち `x_implemented` が真のものも34件だった。<br>`--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0だった。<br>手順の後に、独自の `compare39.py` で同じ2バイナリを3回比較した。これは ID 2〜6 がそろってから stdin を閉じる同期実装である。3回とも6応答 **33,478 B** が全バイト一致し、SHA-256 も同じだった。トレースの `connect`・`bind`・名前なし行は0。 |
| GitHub 反映 | 判定開始時（17:10 UTC）と手順終了後（18:38 UTC）のどちらでも、次の3つが `07b100c6367e0f14790bc8e4cdb051374b2e897c` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点ともクリーンだった（本ファイル作成前）。<br>WORKLOG の push 記録（`fa988ef..69421aa`、17:06:27 UTC）とも矛盾しない。 |

## 本バッチの中身

### 仕様適合（作業内容1・2）

追記は「サービス回帰の両方式計測」の節（711行の見出し）の末尾、`## 再実行` の直前に入った1段落で、次の内容を述べている。

- 第44バッチ実装者の seccomp 無効時の `service-plain.trace` の217行目に、PID 1909404 の `???( <unfinished ...>` が1行あった。次の218行目で同じ PID が `SIGKILL` により終了した。
- 実装者の seccomp 有効時は0行、第44バッチ判定では無効・有効ともに0行だった。
- この実例は、seccomp の有無を問わず名前なし行が出得るという説明がサービス回帰にも当てはまることを示す。
- 製品トレースの比較対象は前節の4回に限る。サービスでも、方式ごとに名前なし行を `unnamed` として名前付きの `connect`・`bind` と別に数える。

指示書の要求との対応は次のとおり。

- 作業内容1 (a)(b)(c)：実例の行番号・PID・終了の仕方、同バッチの有効時と判定の両方式が0行であること、既存の説明を裏付けることを、いずれも書いている。
- 作業内容2：製品側の「4回」を増やさないことと、サービスでも別計数を続けることを1文で添えている。
- 追記として書かれ、既存の段落は書き換えられていない。手順の sh ブロックは不変（SHA-256 一致）。
- リンク先の `WORKLOG.md#第44バッチの自己検証`（1871行）と `REVIEW_BATCH44.md#指摘留意判定を変えないもの`（93行）は、いずれも実在する見出しを指している。

### 保存トレース4本の再計数

第44バッチのサービス回帰の保存トレース4本を、自分の `awk`（行頭の名前付き `connect(`・`bind(` と、`???(` で始まる名前なし行を別に数える）で数え直した。

| 保存トレース | seccomp | 名前付き `connect` | 名前付き `bind` | 名前なし行 |
|---|---|---:|---:|---:|
| 第44バッチ実装者 `H6yMHCNe/service-plain.trace` | 無効 | 30 | 22 | **1**（217行目、PID 1909404、`<unfinished ...>`） |
| 第44バッチ実装者 `H6yMHCNe/service-bpf.trace` | 有効 | 30 | 22 | 0 |
| 第44バッチ判定 `HJGAgtmg/service-plain.trace` | 無効 | 30 | 22 | 0 |
| 第44バッチ判定 `HJGAgtmg/service-bpf.trace` | 有効 | 30 | 22 | 0 |

- 217行目は `1909404 ???( <unfinished ...>`、218行目は `1909404 +++ killed by SIGKILL +++` で、追記・指示書・WORKLOG の記述どおりだった。
- 4本の値は、指示書、WORKLOG の表、実装者の `past-services.log` のいずれとも一致した。

### WORKLOG の自己検証数値の照合

実装者の保存ログ（`target/batch45/src/target/batch40-check.YjNftJRV`）を読み、WORKLOG の数値と突き合わせた。すべて一致した。

- **ビルド**：事前不在 15:05:51.405 UTC、324.26秒、終了コード0、`Compiling` 177行。
- **fmt／Clippy**：fmt 出力0 B（0.63秒）、Clippy の `warning`／`error` 行0（116.20秒）。
- **製品**：seccomp あり 220／0／0（1,732.65秒）、なし 220／0／0（1,751.60秒）。どちらも18個の `test result` 行の合計。監査関連23件成功。
- **サービス**：seccomp なし Ran 39・OK（745.991秒、strace 込み 748.70秒）、あり Ran 39・OK（769.031秒、770.93秒）。両方式とも 15／6／18。`sys.executable` は実装者の複製の新規 venv。
- **トレース22本**：自分の `awk` で数え直した。
  - 製品・監査・固定出力・起点比較（`origin45-*` を含む）は、`connect`・`bind`・名前なし行0。
  - 各組の `sql.trace` は36回。接続元 PID は18個・各2回。
  - サービスは両方式とも `connect` 30・`bind` 22・名前なし0。宛先は `127.0.0.1` 22（`EINPROGRESS`）、nscd 8（`ENOENT`）、`bind` は `127.0.0.1` 4・`::1` 18。
  - venv 構築は作成 0／1／0、導入 0／1／0、依存確認 0／0／0。
- **工程**：`timeline` は掲載手順19工程に、指定起点の比較5工程と venv 3工程を加えた27工程。重複0件、全工程が終了コード0。

## 指摘・留意（判定を変えないもの）

1. **応答待ちで分かれた名前付き `connect`。** 実装者の seccomp なしのサービストレースでは、`127.0.0.1` 宛ての `connect` のうち2回（85・86行目）が `<unfinished ...>` で始まり、87・88行目の `<... connect resumed>` で `-1 EINPROGRESS` を返していた。名前付きの開始行で1回と数える手順の規則（結果文書の名前なし行の説明）どおりで、`connect` 30回・`EINPROGRESS` 22回の集計は正しい。名前なし行とは別物である。
2. **今回の負荷は低かった。** 製品・サービスの各開始時の load average は 2.04〜3.35 で、他の処理の `grep` 1コア分（seccomp ありの製品の開始時）と、`python` 101.87%（seccomp ありのサービスの開始時）程度だった。第26バッチ留意2・第38バッチ判定留意1の締切試験は、高負荷時の確認にはなっていない。
3. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker45/` にある。

- `doc-script.sh`：結果文書から切り出した掲載手順。第44バッチ判定の切り出しと全バイト一致する。
- `run-doc.sh`：掲載手順を Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`07b100c` の複製。
  - `src/target/batch40-check.HFRBbhiU/` が手順の検証ディレクトリ（`timeline`、各工程の `.time`・`.load`・`.trace`・ログ）。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較の結果とトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
