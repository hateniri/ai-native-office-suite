# 第36バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-01）

## 対象と検証環境

- 起点は第35バッチの判定記録 `28251ce`。対象は指示書 `3501d46`、実装 `343df8a`、push 記録 `51dddac`（HEAD）。
- `git archive 51dddac` を `target/checker36/src` に、`git archive 28251ce` を `target/checker36/base-src` に展開して検証した。`diff -r` の差分は `WORKLOG.md`、`plugin_row_stdio.py`、`stdio.rs`、両文書、指示書だけで、製品コードは同一だった。
- Cargo ホームは実装者とも過去のチェッカーとも別の `target/checker36/cargo`。`cargo fetch --locked` で取得し（終了コード0、起点と Cargo.lock は同一）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の `TMPDIR` は最初から `target/checker36/tmp`、サービス用は別の `target/checker36/service-tmp`（どちらも `df -PT` で /tank の zfs）。本判定の一時ファイルは `/tmp` に作っていない。
- ビルド先は用途ごとに分けた。
  - 最終製品：`target/checker36/build`（office-mcp の SHA-256 先頭16桁 `1dc11b72700fd21c`）
  - 起点製品：`base-src` から自分で再ビルドした `target/checker36/base-build`（`192ff5ea7aaa590f`。製品コードは同一で、差はデバッグ情報に入るソースのパスによる）
  - Clippy：`target/checker36/clippy`
  - 変異：`target/checker36/mutbuild-{m23,m24,m25,m26}`
- 実装者の `target/batch36-check.*` も、前回までのチェッカーのビルドも使っていない（レジストリ比較で第35バッチのチェッカー出力 `target/checker35/registry.json` を読んだだけ）。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite は CLI 3.46.1。

参照：[バッチ指示書](BATCH36_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第36バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第35バッチ判定](REVIEW_BATCH35.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `28251ce..51dddac` は3コミット、6ファイル（追加218行・削除19行）。<br>`3501d46` は `docs/BATCH36_INSTRUCTIONS.md` だけの単独コミット。<br>`343df8a` は `plugin_row_stdio.py`（シナリオ2件）、`stdio.rs`（試験入口2件）、`docs/PLUGIN_AUDIT_SPELLING.md`、`docs/PLUGIN_ROW_AUDIT.md`、`WORKLOG.md`。`51dddac` は `WORKLOG.md` だけ。<br>`crates/*/src`、各 `Cargo.toml`／`Cargo.lock`、`tests/`（fixtures）、`docs/schemas`、`services/` の差分は0行。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。起点の再ビルドも成功。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `cargo test --locked --workspace` を2回実行した。<br>1回目（`strace -f --seccomp-bpf`、02:42:16–02:51:53 UTC、576.86秒、終了コード0）：**215件成功**・失敗0・無視0。<br>内訳：office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **110**（490.95秒）、office-pdf 12、office-web 11。<br>2回目（seccomp なしの `strace -f`、02:52:10–03:00:58 UTC、527.81秒、終了コード0）：同じく215件成功・失敗0・無視0（実 stdio 110件、466.73秒）。<br>新規の `plugin_row_audit_keeps_i64_max_separate_from_rounded_integers_above_it`、`plugin_row_audit_separates_integer_and_real_spellings_at_negative_two_to_the_64th` と締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` は両回とも成功。`plugin_row_audit_` の試験は18件（`stdio.rs` の定義数とも一致）。既存213件＋新規2件で自己申告と一致する。開始時の load average は 15.32 と 8.48（8コア、共有マシン）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両回とも **0回**。<br>1回目（seccomp あり）のトレース1,375行の内訳は SIGCHLD 1,057、SIGUSR1 199、SIGKILL による終了116、名前なし行3（`???( <detached ...>` 2行、`???( <unfinished ...>` 1行。後者の PID は直後に SIGKILL で終了）。<br>2回目（seccomp なし）の803行は SIGCHLD 677、SIGUSR1 15、SIGKILL による終了111で、名前なし行は0。<br>独自プローブ（最終・起点）、起点比較（独自3回・実装者スクリプト1回）、実装者の新規2シナリオ（最終・起点）、即時 EOF 観測、文書の再実行断片もすべて seccomp なしの `strace -f` 下で `connect`・`bind` 0回。 |
| サービス回帰 | 実施時期：製品試験2回・独自プローブ・変異・起点比較・SQL 再集計・即時 EOF 観測のすべての終了後。開始前に `office-mcp`・cargo・rustc・プローブのプロセスが0件であることを確かめ、単独で実行した（03:15:18–03:25:51 UTC、開始時 load average 3.79）。<br>一時領域：`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker36/service-tmp`（zfs）。<br>Python：第18バッチの venv。`tempfile.gettempdir()` が上記と同じ値、`sys.executable` が `/tank/userdata/projects/ai-native-office-suite/target/batch18/venv/bin/python` を返すことを確認した。<br>実行方法：展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests`。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` はチェッカービルドの製品。<br>結果：1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップ0。unittest 628.881秒、strace 込み632.42秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage`、`test_signing_deadline_and_late_agreement` も成功。 |
| 通信（サービス） | 子プロセス込みの `strace -f`（seccomp なし）で計測した。IP の `connect` 22回（すべて `EINPROGRESS`）はすべて `127.0.0.1` 宛て。`bind` 22回は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。それ以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect`（最終・起点とも）と、実 stdio の `file_read_meta`（最終・起点とも、独自比較スクリプト内で照合）で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも）。`office_get_capabilities` の結果に `plugin` を含むキーはない。<br>`office-mcp --print-registry` の出力は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>`cmp` で、展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同ファイル、自分で再ビルドした起点製品の出力、第35バッチのチェッカー出力と全バイト一致した。 |
| 起点との応答比較 | 独自スクリプト `compare36.py`（`select` で1バイトずつ読む同期実装。`initialize` の応答を待ってから通知と残り5要求を送り、ID 2〜6 がすべてそろってから stdin を閉じ、閉じた後の追加出力0 B・終了コード0を確認）で、起点（`base-build`）と最終を3回比較した。3回とも両版の6応答が計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で全バイト一致、欠けは0回。<br>実装者の `compare_stdio.py` を同じ2バイナリで実行しても `6 replies, 34 tools, 3 fixture hashes, 33478 bytes` と同じ SHA-256 を出力した（終了コード0）。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、判定の開始時（02:37:09 UTC）・終了時（03:26:08 UTC）とも `51dddac7099104f1176540c3b8b4502422af3813`。作業ツリーは両時点とも `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`28251ce..3501d46`、`3501d46..343df8a`）とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

- `audit_i64_max_search`：`9223372036854775807`、`9223372036854775808`、`9223372036854775809`、`9223372036854775808.0` を2送信形式×3主体×（プレビュー・トークン付き確定）で計48要求。要求ごとの照合は既存の `check_number_requests`。集計は `= 9223372036854775808` で integer（2^63に丸め）24件・real 12件、整数限定で24件、`= 9223372036854775807` は integer 12件だけ、綴り指定で4群各12件。指示書の作業内容3（9223372036854775808 と可能なら …809、整数限定でも丸めで一致、綴りで分離）を満たす。
- `audit_negative_two_to_64_search`：`-18446744073709551616`、`-18446744073709551615`、`-18446744073709551616.0`、`-1.8446744073709552e19`（記録 `e+19`）の48要求。`= -18446744073709551616` で integer 24件・real 24件、整数限定で24件、綴り指定で4群各12件。指示書の作業内容4（境界値とその実数綴り、数値一致、整数限定で実数群を除外、綴りで分離）を満たす。
- 両シナリオを、自分で再ビルドした起点製品と最終製品に対してそれぞれ単独で実行し、4回とも成功した（自己申告「起点製品でも同じ結果」と一致）。

### 独自プローブ（`probe36.py`）

実装者のヘルパーは `Harness`・`session`・`request`・`view`・`stage`・`declaration` だけを使い、要求は生の JSON 原文で送り、記録上の綴りの予測（指数記号の小文字化と指数符号の補完）、引数ハッシュ、監査の照合と SQL は独自に書いた。入力は実装者の第31〜36バッチの入力とも過去チェッカーの入力とも重ならない13通りで、一致しない対照を3つ含む。

| 送信 | 記録（予測どおり） | `json_type` | `json_extract` |
|---|---|---|---|
| `9223372036854775806`（対照） | 同じ | integer | integer i64最大−1 |
| `9223372036854774784`（対照、2^63−1024） | 同じ | integer | integer |
| `9223372036854775810` | 同じ | integer | real 2^63 |
| `9223372036854776000` | 同じ | integer | real 2^63 |
| `9223372036854775807.0` | 同じ | real | real 2^63 |
| `9.223372036854775807E18` | `9.223372036854775807e+18` | real | real 2^63 |
| `-18446744073709551617` | 同じ | integer | real −2^64 |
| `-18446744073709552000` | 同じ | integer | real −2^64 |
| `-18446744073709551616.5` | 同じ | real | real −2^64 |
| `-1.8446744073709551616E+19` | `-1.8446744073709551616e+19` | real | real −2^64 |
| `-184467440737095516160e-1` | 同じ | real | real −2^64 |
| `-18446744073709551616e0` | `-18446744073709551616e+0` | real | real −2^64 |
| `-18446744073709549568`（対照、−(2^64−2048)） | 同じ | integer | real −1.844674407370955e19 |

送り方は、`plugin_id` を先頭に置く詰めた形と、トークンを先に置き空白・タブを挟んで `plugin_id` を最後に置く形の2通り（実装者の2形式とも異なる）。3主体×2段×2形式で **156要求**。要求ごとに応答コードと `details`、監査1行、file・tool・主体・状態・ok/confirmed、記録の綴り（`parse_int/parse_float=str`）、`row_ref` 不在、引数ハッシュ（記録上の綴りの整列済み形から独自計算）、綴りが変わる場合は送信綴りとのハッシュ不一致、トークン不在、`json_type`・`typeof`・値と Python 型、保存行の全列・型の不変を照合した。

結果は最終製品で **1,931項目すべて成功**（通信0回）、自分で再ビルドした起点製品でも1,931項目すべて成功した。予測はすべて初回で的中した。集計は次のとおり。

- `= 9223372036854775808`：4群各12件の計48件（integer 2群・real 2群）。整数限定で24件。
- `= 9223372036854775807`：**0件**。i64最大値を実数で綴った `9223372036854775807.0` は SQL の実数 2^63 になり、整数の i64最大値とは等しくならない（下記の留意2）。対照 `= 9223372036854775806` は12件。
- `= -18446744073709551616`：6群各12件の計72件（integer 2群・real 4群）。整数限定で24件。−(2^64−2048) の対照は一致しない。→ 実装者の4綴りを超えて、負側でも丸め・実数綴りの一般化を確認した。
- 綴り指定：13群とも各12件で、各1群だけが返る。全監査159件（登録・プレビュー・正規解除の3件を含む）。解除監査は `confirmation_required` 1、`permission_denied` 104、`validation_failed` 52、`success` 1。トークン原文は0件。

### 文書の再実行（独自）

結果文書の再実行手順から Python 断片を機械的に切り出し、製品パスだけをチェッカービルドに置き換えて実行した（終了コード0、通信0回）。8登録簿（`dbs/{ids,serialized-ids,range-ids,wide-ids,i64-min,u64-real,i64-max,minus-two64}`）ができた。文書中の SQL ブロックは **13本**（自己申告「SQL全13本」と一致）で、すべて対応する登録簿に `sqlite3 -readonly` で実行した。

- 第36バッチの上限側 SQL を `i64-max` に実行：`9223372036854775807|integer|integer|0|0|12`、`…808|integer|real|12|12|0`、`…808.0|real|real|12|0|0`、`…809|integer|real|12|12|0`。表と一致。
- 負側 SQL を `minus-two64` に実行：4行とも `real`・`-1.8446744073709552e+19`・12件。JSON 整数の列は整数2群が12、実数2群が0。表と一致。
- 両 SQL の `WHERE` に `AND spelling='…'` を加えると、8綴りすべてで該当の1行（12件）だけになった。
- 各登録簿の全監査は51件（`confirmation_required` 1、`permission_denied` 32、`validation_failed` 16、`success` 1）で、文書の「計51件」と一致。
- 第31〜35バッチの11本もエラーなく出力が得られた。うち第35バッチの2本（`i64-min`・`u64-real`）は第35バッチ判定の再集計と同じ値だった。残り9本は出力が空でないことと型・件数の概形を確認しただけで、各節の表との逐一の突き合わせは行っていない（製品コードは起点と同一）。

### 即時 EOF の文言補正（作業内容1）

- 結果文書の分布表の直後に「両製品は同じ製品コード、54回すべて6応答と起点の分布の違いは共有マシンの負荷とスケジューリングによる揺らぎ、独立判定では今回の製品でも並行24回中16回が `initialize` のみ、1回が ID 1・2・3・6」と追記された。運用文書にも同旨の段落が加わった。頻度を合否条件にしないこと、全要求 ID がそろうまで stdin を閉じない結論は維持されている。
- 実装者の `observe_stdio_eof.py` を本判定で実行すると（開始時 load average 24.41、strace 下）、起点・最終とも直列30回・並行24回のすべてが6応答・終了コード0だった。実装者の今回の観測（今回製品の直列2回・並行4回が `initialize` だけ）とも第35バッチ判定とも分布が違い、揺らぎであるという補正後の記述と整合する。

### strace 手順の明記（作業内容2）

- 結果文書の再実行節に、`--seccomp-bpf` で名前なし行 `???( <detached ...>` が出得ること、計数から除くこと、seccomp なしでも製品全件を測って個別に集計することが明記された。運用文書にも同旨が加わった。手順は `focused`・`product-bpf`・`product-plain`・`compare`・`eof`・`service` の各トレースを awk で `connect`・`bind`・名前なしに分けて数える形に更新された。
- 本判定の1回目では `<detached ...>` に加えて `???( <unfinished ...>` も seccomp あり側に出た（下記の留意1）。手順の awk は `???(` で始まる行をすべて「名前なし」として別に数えるため、集計上は問題ない。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに `mut-*` へ複製し、`store.rs` の `audit` で `plugin_id` を取り出した直後に変換を1か所だけ挿入した（`mkmut36.py`、第35バッチの M19〜M22 とは別の変異）。ビルドは変異ごとに別のビルド先で行った（第27バッチ留意3）。office-mcp の SHA-256（先頭16桁）は最終 `1dc11b72700fd21c`、M23 `6a957dbc4e4294ef`、M24 `e4b9425bdcd8ec48`、M25 `7ee16b910b22c115`、M26 `c162be5f13df133f` ですべて異なる。

「集計だけ」は実装者の試験の複製（`tests-noid/`）から、要求ごとの監査 ID 照合と綴りの照合の2行を外したもの。変異なしの最終ビルドでは、下記の全シナリオ・集計だけの2シナリオ・独自プローブがすべて成功した。

| 変異 | 内容 | i64_max_search | negative_two_to_64 | 既存6件（i64_min／u64_real／limits／wide／serialized／spellings） | 集計だけ（i64max／−2^64） | 独自プローブ |
|---|---|---|---|---|---|---|
| M23 | i64最大を超える u64 整数を i64最大に飽和 | **失敗** | 成功 | 成功／**失敗**／**失敗**／**失敗**／成功／成功 | **失敗**（2^63一致が real 12件だけ）／成功 | **失敗**（53項目） |
| M24 | −1.8e19 以下の範囲外整数を f64 の実数として記録（SQL値は同じ） | 成功 | **失敗** | すべて成功 | 成功／**失敗**（−2^64一致が real 48件） | **失敗**（77項目） |
| M25 | i64最大を超える u64 整数を f64 経由の整数で再綴り（型・SQL値は同じ） | **失敗** | 成功 | 成功／**失敗**／**失敗**／**失敗**／成功／成功 | **失敗**（綴り `…808` が24件）／成功 | **失敗**（27項目） |
| M26 | −1.8e19 以下の範囲外整数を f64 経由の整数で再綴り（型・SQL値は同じ） | 成功 | **失敗** | すべて成功 | 成功／**失敗**（綴り `-…616` が24件） | **失敗**（27項目） |

M24・M26 は既存の監査シナリオでは検出されず、新規の `audit_negative_two_to_64_search` だけが検出した。M26 は JSON 型も SQL 値も変えないため、数値条件や整数限定の件数では検出できず、新設の綴り指定の検索でだけ集計上検出される。新規試験が負側の綴りを固定していることに検出力がある。M23・M25 は新規の i64最大シナリオでも既存の2^63・2^64系シナリオでも検出された。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**：2^63 の項目が i64最大値との対比に書き換えられ（`=9223372036854775808` は36件、整数限定は第33バッチと同じ24件、i64最大値の12件は外れる、綴り指定で12件）、−2^64 の項目（48件、整数限定24件、指数表記は `e+19` の綴りで検索）が追加された。即時 EOF の揺らぎと strace の名前なし行の段落も加わった。件数は本判定の再集計と一致した。
- **`PLUGIN_AUDIT_SPELLING.md`**：見出しが「第31〜36バッチ」になり、`## 第36バッチの実測`（両境界の表と SQL）と自己検証が加わった。再実行手順に `28251ce` の再ビルドと起点のレジストリ・`office-inspect` の比較、seccomp あり・なしの2計測、`i64-max`・`minus-two64` 登録簿の作成が加わり、本判定で機械的に切り出して実行できた（作業内容5）。第33バッチの 2^63 の観測（整数限定24件）とも矛盾しない。
- 文書4本（両文書・指示書・WORKLOG）の相対リンク247件のリンク先ファイルとアンカーはすべて実在した（独自 `links36.py`）。
- **`WORKLOG.md`**：第36バッチの節に、指示書の単独 push、自己検証、引き継ぎ、GitHub 反映がそろっている。引き継ぎには指示書が列挙した従来分（TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3）がすべて含まれる。製品・サービスの一時領域、Python の選択先、単独実行も記載されている。独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **seccomp ありの名前なし行は `<detached ...>` だけではない**　本判定の1回目（seccomp あり）では `???( <detached ...>` 2行に加え `???( <unfinished ...>` が1行出た（同じ PID は直後に SIGKILL で終了）。実装者の計測では `<unfinished ...>` は seccomp なし側に出ている。手順の awk は `???(` で始まる行をすべて名前なしとして別に数えるので集計結果は正しいが、本文の説明は `<detached ...>` だけを挙げている。次に触る際は「`???(` で始まる名前なし行（`<detached ...>`、`<unfinished ...>` など）」と一般化するのが望ましい。
2. **i64最大値の実数綴りは2^63の群に入る**　独自プローブで、`9223372036854775807.0` と `9.223372036854775807E18` はどちらも SQL の実数 2^63 として取り出され、`= 9223372036854775807` には一致せず `= 9223372036854775808` に一致した。運用文書の「i64最大値を指定した12件はこの36件から外れる」は整数の綴りについては正しいが、実数で綴られた i64最大値を探す運用者は数値条件では見つけられない。綴り指定で探せることは文書の結論と同じだが、運用文書に一言補うとよい。
3. **i64最大シナリオの新規性は主に i64最大値の対照**　`9223372036854775808`、`…809`、`…808.0` は第33バッチの `range-ids` 登録簿にもすでに含まれており（本判定の再実行でも同じ12件ずつ）、今回の新規分は i64最大値そのものとの分離と、別登録簿での整数限定24件の再確認である。指示書の要求（…808 と …809）は満たしており問題ではない。変異 M23・M25 は既存シナリオでも検出された。
4. **即時 EOF の分布はさらに揺れた**　本判定では高負荷開始（load average 24.41）にもかかわらず両製品とも108セッションすべてが6応答だった。補正後の「頻度は合否条件にしない」の記述と整合する。
5. **文書の再実行での nscd 接続**　実装者の文書再実行では `/var/run/nscd/socket` への接続試行58回が記録されているが、本判定の同じ断片（`doc_ids.py`）では `connect`・`bind` とも0回だった。環境差（名前解決の呼び出し有無）によるもので、外部接続0回の結論は変わらない。
6. **展開ツリー内の `target/`**　製品試験の一部が `--target-dir` なしで cargo を呼ぶため、`src/target`（412 MB）が作られた。従来からの挙動である。集計だけの試験複製は、試験の `ROOT` 解決（`parents[3]`）が展開ツリーを指すよう `src/crates/office-mcp/tests-noid` に置いた（展開ツリー内のみ、Git 管理外）。
7. **共有マシンの負荷**　判定中の load average は 3〜24（8コア）。製品の締切場面とサービスの18秒締切場面は、いずれも1回目で成功した。

## 独自プローブ・作業ファイル

すべて `target/checker36/` 配下にあり、Git 管理外である。

| ファイル | SHA-256（先頭16桁） | 用途 |
|---|---|---|
| `probe/probe36.py` | `7a85635b8cbf4a22` | 13入力×2送り方×3主体×2段の監査照合と、2^63・i64最大・−2^64 の数値検索・整数限定・綴り指定の件数 |
| `probe/compare36.py` | `4b7b36f08da38b24` | 全応答を受け取ってから stdin を閉じる、起点と最終の実 stdio 6応答の全バイト比較（固定3ハッシュ・34ツール・`plugin` キー不在も照合） |
| `probe/links36.py` | `068c81d7669ff4ea` | 文書の相対リンクとアンカーの実在確認 |
| `probe/tracecount.sh` | `80a7c67610ba0b1e` | トレースの `connect`・`bind`・名前なし行の計数 |
| `probe/mkmut36.py` | `d1b1ef88eafbac5b` | 変異ツリーの生成 |
| `probe/mutrun.sh` | `5bf89d26c66e5343` | 変異ごとのシナリオ・集計だけ・独自プローブの実行 |
| `m23.diff`〜`m26.diff` | `321aa7fb…`・`0368d511…`・`9b2f4c56…`・`916bee5a…` | 変異 M23〜M26 |
| `build.sh`・`product.sh`・`service.sh` | `f35066047f25160d`・`84398c0029a4f8ef`・`1f3095f76a7e93de` | ビルド・fmt・起点ビルド・Clippy、製品試験（seccomp あり／なし）、サービス単独実行 |

ログと DB：`lsremote.start`・`fetch.log`・`build.{log,exit}`・`base-build.log`・`clippy.log`・`fmt.out`・`test-{bpf,plain}.{log,start,time,exit}`・`product-{bpf,plain}.trace`・`{build,base-build}-registry.json`・`probe36-{build,base-build}.{log,trace}`・`keep/probe36-*.sqlite3`・`compare{1,2,3}.{log,trace}`・`impl-*.trace`・`impl-*-audit_*.log`・`impl-eof.{jsonl,trace}`・`doc_ids.py`・`docids.trace`・`dbs/`・`doc{1..13}.sql`・`m{23..26}.build.log`・`mut-*.out`・`mut-logs/`・`service.{start,log,trace,time,exit}`。
