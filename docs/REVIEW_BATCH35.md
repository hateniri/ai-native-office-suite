# 第35バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-01）

## 対象と検証環境

- 起点は第34バッチの判定記録 `71d1256`。対象は指示書 `5ccf970`、実装 `386fc1f`、push 記録 `a8809a7`（HEAD）。
- `git archive a8809a7` を `target/checker35/src` に、`git archive 71d1256` を `target/checker35/base-src` に展開して検証した。
- Cargo ホームは実装者とも前回チェッカーとも別の `target/checker35/cargo`。Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は最初から `target/checker35/tmp`（/tank 上、zfs）とした。サービス用は別の `target/checker35/service-tmp`。本判定の一時ファイルは `/tmp` に作っていない。
- ビルド先は用途ごとに分けた。
  - 最終製品：`target/checker35/build`（office-mcp の SHA-256 先頭16桁 `7d3950f932d23d7d`）
  - 起点製品：`base-src` から自分で再ビルドした `target/checker35/base-build`（`43a2236f9fda385e`、office-mcp と office-inspect）
  - Clippy：`target/checker35/clippy`
  - 変異：`target/checker35/mutbuild-{m19,m20,m21,m22}`
- 実装者の `target/batch35-check.*` も、前回までのチェッカーのビルドも使っていない（レジストリの比較対象として第34バッチのチェッカー出力 `target/checker34/registry.json` を読んだだけ）。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite は CLI・Python とも 3.46.1。

参照：[バッチ指示書](BATCH35_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第35バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第34バッチ判定](REVIEW_BATCH34.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `71d1256..a8809a7` は3コミット、8ファイル（追加264行・削除19行）。<br>内訳：`docs/BATCH35_INSTRUCTIONS.md`（新規、`5ccf970` 単独）、`crates/office-mcp/tests/compare_stdio.py`（`prepare_session`・`encode_message` の切り出し）、`crates/office-mcp/tests/observe_stdio_eof.py`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ2件と `check_exact_number_lookups`）、`crates/office-mcp/tests/stdio.rs`（試験入口2件）、`docs/PLUGIN_AUDIT_SPELLING.md`、`docs/PLUGIN_ROW_AUDIT.md`、`WORKLOG.md`。<br>`crates/*/src`、各 `Cargo.toml`／`Cargo.lock`、`tests/`（fixtures）、`docs/schemas`、`services/` の差分は0行で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。起点の再ビルドも成功。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `cargo test --locked --workspace` を2回実行した。<br>1回目（`strace -f --seccomp-bpf`、00:42:19–00:54:38 UTC、738.90秒、終了コード0）：**213件成功**・失敗0・無視0。<br>内訳：office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **108**（622.34秒）、office-pdf 12、office-web 11。<br>2回目（通常の `strace -f`、01:07:32–01:18:57 UTC、685.20秒、終了コード0）：同じく213件成功・失敗0・無視0（実 stdio 108件、607.91秒）。<br>新規の `plugin_row_audit_integer_search_at_i64_min_matches_rounded_neighbors`、`plugin_row_audit_numeric_search_at_two_to_the_64th_separates_real_spellings`、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` は両回とも成功。`plugin_row_audit_` の試験は16件。既存211件＋新規2件で、自己申告と一致する。開始時の load average は 12.86 と 10.58（8コア、共有マシン）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は両回とも **0回**。1回目のトレース1,363行は SIGCHLD・SIGUSR1・SIGKILL の行と、`--seccomp-bpf` 時に強制終了したタスクで出る名前なしの `???( <detached ...>` 3行だった。この3行を排除するため seccomp なしで2回目を取り、791行すべてがシグナル・終了の行で `???` は0行だった。<br>独自プローブ、起点比較（独自3回・実装者スクリプト1回）、即時 EOF の観測（実装者スクリプト）、文書の再実行断片も `strace -f` 下で0回。 |
| サービス回帰 | 実施時期：製品試験2回・独自プローブ・変異・起点比較・SQL 再集計のすべての終了後。開始時点で自分の `office-mcp`・cargo・プローブのプロセスが0件であることを確かめ、単独で実行した（01:19:06–01:29:49 UTC、開始時 load average 9.14）。<br>一時領域：`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker35/service-tmp`（`df -PT` で zfs）。<br>Python：第18バッチの venv。`tempfile.gettempdir()` が上記と同じ値、`sys.executable` が `/tank/userdata/projects/ai-native-office-suite/target/batch18/venv/bin/python` を返すことを確認した。<br>実行方法：展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests`。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` はチェッカービルドの製品。<br>結果：1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップ0。unittest 638.133秒、strace 込みの経過642.05秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage`、`test_signing_deadline_and_late_agreement` も成功。 |
| 通信（サービス） | 子プロセス込みの `strace -f` で計測した。IP の `connect` 22回（すべて `EINPROGRESS`）はすべて `127.0.0.1` 宛て。`bind` 22回は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。ループバックと nscd 以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect`（最終・起点とも）と、実 stdio の `file_read_meta`（最終・起点とも）で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**（最終・起点とも）。`office_get_capabilities` の結果に `plugin` を含むキーはない。<br>`office-mcp --print-registry` の出力は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>`cmp` で、展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同ファイル、自分で再ビルドした起点製品の出力、第34バッチのチェッカー出力と全バイト一致した。 |
| 起点との応答比較 | 独自スクリプト `compare35.py`（`initialize` の応答を待ってから通知と残り5要求を送り、ID 1〜6 がすべてそろってから stdin を閉じ、閉じた後の追加出力が0 B・終了コード0であることも確認）で、起点（`base-build`）と最終を3回比較した。3回とも両版の6応答が計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で全バイト一致、欠けは0回。<br>実装者の `compare_stdio.py` を同じ2バイナリで実行しても `6 replies, 34 tools, 3 fixture hashes, 33478 bytes` と同じ SHA-256 を出力した（終了コード0）。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、判定の開始時・終了時とも `a8809a7f08f73cc3f163468e45b22f6a4db28927`。作業ツリーは `git status --porcelain=v1 --untracked-files=all` が0行でクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`71d1256..5ccf970`、`5ccf970..386fc1f`）とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

- `audit_i64_min_search`：`-9223372036854775808`、`-9223372036854775809`、`-9223372036854775810` を2送信形式×3主体×（プレビュー・トークン付き確定）で計36要求。要求ごとの照合は既存の `check_number_requests`（監査1行、応答コードと `details`、記録上の綴り、引数ハッシュ、トークン不在、保存行不変）。集計は `check_id_counts` で `= -9223372036854775808` に integer 36件（整数限定でも36件）、新設の `check_exact_number_lookups` で綴り指定ごとに `json_type`・`typeof(json_extract)`・値・件数（`integer/integer/-2^63/12`、`integer/real/-2^63/12`×2）を固定している。
- `audit_u64_real_search`：`18446744073709551615`、`18446744073709551616`、`18446744073709551615.0`、`18446744073709551615e0`（記録 `e+0`）、`1.8446744073709552e19`（記録 `e+19`）の5入力60要求。`= 18446744073709551616` で integer 24件・real 36件、整数限定で24件、綴り指定で5群各12件を固定している。
- 指示書の作業内容2（`-…809` と可能なら `-…810`）・作業内容3（3種の実数綴り、整数限定で除外、綴り指定で分離）をいずれも満たす。

### 独自プローブ（`probe35.py`）

実装者のヘルパーは `Harness`・`request`・`view`・`stage`・`declaration` だけを使い、要求は生の JSON 原文で送り、監査の照合と SQL は独自に書いた。入力は実装者の第31〜35バッチの入力とも第34バッチのチェッカーの入力とも重ならない10通りで、比較の対照として「一致しない隣」も入れた。

| 送信 | 記録（予測どおり） | `json_type` | `json_extract` |
|---|---|---|---|
| `-9223372036854775811` | 同じ | integer | real −2^63 |
| `-9223372036854776000` | 同じ | integer | real −2^63 |
| `-9223372036854775808.0` | 同じ | real | real −2^63 |
| `-9.223372036854775808E18` | `-9.223372036854775808e+18` | real | real −2^63 |
| `-9223372036854775807`（対照） | 同じ | integer | integer i64最小+1 |
| `18446744073709552000` | 同じ | integer | real 2^64 |
| `18446744073709551616.5` | 同じ | real | real 2^64 |
| `1.8446744073709551616E+19` | `1.8446744073709551616e+19` | real | real 2^64 |
| `184467440737095516160e-1` | 同じ | real | real 2^64 |
| `18446744073709549568`（対照、2^64−2048） | 同じ | integer | real 1.844674407370955e19 |

送り方は、キー整列・空白なしの形と、`plugin_id` 先頭でタブ・空白を挟む形の2通り（要求は改行区切りなので改行は入れない）。3主体×2段×2形式で **120要求**。要求ごとに応答コードと `details`、監査1行、file・tool・主体・状態・ok/confirmed、記録の綴り（`parse_int/parse_float=str`）、`row_ref` 不在、引数ハッシュ（記録上の綴りの整列済み形から独自計算）、送信綴りとのハッシュ不一致、トークン不在、`json_type`、`typeof`／値とPython型、保存行の全列・型の不変を照合した。

結果は最終製品で **2,048項目すべて成功**（通信0回）、自分で再ビルドした起点製品でも2,048項目すべて成功した。予測はすべて初回で的中した。集計は次のとおり。

- `= -9223372036854775808`：4群各12件の計48件（integer 2群・real 2群）。整数限定で24件。i64最小+1 の対照は一致しない。→ 負の側でも、整数限定の数値検索に丸められた範囲外整数が混ざり、綴り指定で分離できる（作業内容2の一般化を確認）。
- `= 18446744073709551616`：4群各12件の計48件（integer 1群・real 3群）。整数限定で12件。2^64−2048 の対照は一致しない。→ 実数の綴りは整数限定で除外される（作業内容3の一般化を確認）。
- 綴り指定：10群とも各12件。全監査123件（登録・プレビュー・正規解除の3件を含む）。解除監査は `confirmation_required` 1、`permission_denied` 80、`validation_failed` 40、`success` 1。

実装者の新規2シナリオも、自分で再ビルドした起点製品に対して単独で実行し、両方とも成功した（自己申告「起点製品でも同じ96要求と検索結果」と一致）。

### 文書の再実行（独自）

結果文書の再実行手順から Python 断片を機械的に切り出し、製品パスだけをチェッカービルドに置き換えて実行した（終了コード0、通信0回）。6登録簿（`dbs/{ids,serialized-ids,range-ids,wide-ids,i64-min,u64-real}`）ができた。文書中の SQL ブロックは **11本**（自己申告「SQL全11本」と一致）。

- 第35バッチの下限側 SQL を `i64-min` に `sqlite3 -readonly` で実行：`-9223372036854775808|integer|integer|12`、`-9223372036854775809|integer|real|12`、`-9223372036854775810|integer|real|12`。表と一致。`AND spelling='…'` を加えると各綴りの1行（12件）だけになった。
- 上限側 SQL を `u64-real` に実行：5行、いずれも `real`・`1.8446744073709552e+19`・12件。JSON 整数の列は整数2群が12、実数3群が0。表（数値一致60、うち整数24）と一致。綴り指定で各1行に分かれた。
- 全監査は下限側39件（`confirmation_required` 1、`permission_denied` 24、`validation_failed` 12、`success` 2）、上限側63件（同 1／40／20／2）で、文書の「全監査39件・63件」と一致。

### 即時 EOF の文言補正（作業内容1）

- 運用文書の再実行節は「一部の応答だけを返して正常終了し得る。`initialize` だけの場合も、さらにいくつかの要求に応答した時点で終了する場合もある。件数や頻度は合否条件に使わない」に補正され、要求 ID がそろうまで stdin を閉じない結論は維持された。結果文書の「stdinを閉じるタイミング」も同様に補正され、第34バッチ判定の3応答・4応答の観測が引用された。
- 独自の `eof35.py`（6要求をまとめて書き即座に閉じる。strace なし）で、直列30回・4並行×6組を測った。起点：直列は30回とも6応答、並行は24回中 6応答20・1応答（ID 1）3・5応答（ID 1,2,3,4,6、ID 5欠け）1。最終：直列30回・並行24回すべて6応答。終了コードはすべて0。
- 実装者の `observe_stdio_eof.py` を strace 下（製品試験と並行、高負荷）で実行すると、起点は直列で3応答1回、並行で1応答15・2応答1・3応答2・4応答1、最終は並行で1応答16・4応答（ID 1,2,3,6）1を示した。途中まで・飛び飛びの応答で終わる場合があり、補正後の文言と整合する。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに `mut-*` へ複製し、`store.rs` の `audit` で `plugin_id` を取り出した直後に変換を1か所だけ挿入した（`mkmut.py`）。ビルドは変異ごとに別のビルド先で行った（第27バッチ留意3）。office-mcp の SHA-256（先頭16桁）は最終 `7d3950f932d23d7d`、M19 `629427d82aa69f6e`、M20 `8cc5b597a02e9fd2`、M21 `165f2526040a44d0`、M22 `fe0871b30f932bf0` ですべて異なる。

「集計だけ」は実装者の試験の複製（`tests-noid/`）から、要求ごとの監査ID照合（`check_rejected_audit` の `plugin_id` 比較）と綴りの照合（`check_number_requests` の `entry["plugin_id"] == stored`）の2行を外したもの。変異なしの最終ビルドでは、下記の全シナリオ・集計だけの2シナリオ・独自プローブがすべて成功した。

| 変異 | 内容 | i64_min_search | u64_real_search | 既存4件（wide／limits／serialized／spellings） | 集計だけ（i64／u64） | 独自プローブ |
|---|---|---|---|---|---|---|
| M19 | i64最小より小さい整数を i64最小に飽和（SQL値は同じ −2^63） | **失敗** | 成功 | **失敗**／成功／成功／成功 | **失敗**（綴り `-…809` の群が消え、`-…808` が36件）／成功 | **失敗**（50項目） |
| M20 | 2^63以上の実数綴りを JSON 整数 2^64 として記録 | 成功 | **失敗** | 成功／**失敗**／成功／成功 | 成功／**失敗**（integer 60件） | **失敗**（75項目） |
| M21 | 絶対値1e18以上の実数綴りを f64 経由で再直列化（値・型は同じ） | 成功 | **失敗** | 成功／**失敗**／成功／成功 | 成功／**失敗**（綴り `…615.0` が0件） | **失敗**（63項目） |
| M22 | 指数表記で1.8e19以上の実数だけを f64 経由で再直列化 | 成功 | **失敗** | 成功／成功／成功／成功 | 成功／**失敗**（綴り `…615e+0` が0件） | **失敗**（26項目） |

M19 は数値条件の件数（36件）が変わらず、新設の綴り指定の検索でだけ集計上検出される。M22 は既存シナリオでは検出されず、新規 `audit_u64_real_search` だけが検出した。新規試験が綴りを固定していることに検出力がある。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**：「i64最小付近も綴りで絞る」（整数限定でも `-…809`・`-…810` が一致、計36件、綴り指定で12件）と、2^64の実数の綴り（数値一致60件のうち実数36件、整数限定で24件、各綴り12件）が追記された。再実行節の即時 EOF の文言も補正された。件数は本判定の再集計と一致した。
- **`PLUGIN_AUDIT_SPELLING.md`**：見出しが「第31〜35バッチ」になり、`## 第35バッチの実測`（下限側・上限側の表と SQL、即時 EOF の分布表）と自己検証が加わった。再実行手順に `71d1256` の再ビルド（office-inspect を含む）、`observe_stdio_eof.py`、`i64-min`・`u64-real` 登録簿の作成が加わり、本判定で機械的に切り出して実行できた（作業内容4）。
- 文書4本（両文書・指示書・WORKLOG）の相対リンク217件のリンク先ファイルとアンカーはすべて実在した（独自 `links.py`）。
- **`WORKLOG.md`**：第35バッチの節に、指示書の単独 push、自己検証、引き継ぎ、GitHub 反映がそろっている。引き継ぎには指示書が列挙した従来分（TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3）がすべて含まれる。製品・サービスの一時領域、Python の選択先、単独実行も記載されている。独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **即時 EOF の分布表は「今回は欠けない」と読まれ得る**　結果文書の表では今回の製品が54回すべて6応答だが、製品コードは起点と同一であり、本判定で実装者の `observe_stdio_eof.py` を高負荷下で実行すると最終製品でも並行24回中16回が `initialize` だけ、1回が ID 1,2,3,6 で終わった。文書は頻度を合否条件にしないと明記しており矛盾ではないが、次に文書を触る際は「今回と起点の差は製品の差ではなく、負荷による揺らぎ」と補うのが望ましい。
2. **`strace --seccomp-bpf` の名前なし行**　再実行手順は `--seccomp-bpf` を使うが、本判定の1回目では強制終了したタスクの `???( <detached ...>` が3行出た。`connect`・`bind` の0回という結論は seccomp なしの2回目で確認できたが、手順の結果を機械的に `rg` だけで判定する場合は、この行の扱い（あるいは seccomp なしでの計測）を明記するとよい。
3. **展開ツリー内の `target/`**　製品試験の一部が `--target-dir` なしで cargo を呼ぶため、`src/target`（412 MB）が作られた。従来からの挙動である。
4. **作業上のやり直し**　独自プローブの初版は、緩い送信形式に改行を入れたため改行区切りの JSON-RPC として不正になり（`-32600 Invalid request`）、タブ・空白に直して再実行した。製品の不具合ではない。
5. **共有マシンの負荷**　判定中の load average は 3〜17（8コア）。製品の締切場面とサービスの18秒締切場面は、いずれも1回目で成功した。

## 独自プローブ・作業ファイル

すべて `target/checker35/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe35.py` | `fa07513ff5c86c6c01f4e9b656c8f2b2e27bbfa0387089a1b6b4e015ff21877b` | 10入力×2送り方×3主体×2段の監査照合と、i64最小・2^64の数値検索・整数限定・綴り指定の件数 |
| `probe/compare35.py` | `599a4820e8a9751244d10ea28f9b5a95db19fae501e3e29487f31febd6781eb5` | 全応答を受け取ってから stdin を閉じる、起点と最終の実 stdio 6応答の全バイト比較 |
| `probe/eof35.py` | `474b4e0f3ad0a364b53fa90b604468be26f84772cc72573d4c77ba868495f279` | stdin を即座に閉じた場合の応答 ID の分布 |
| `probe/links.py` | `f57d8ca94c70410ed54f445a1aa89af476d5b91262a52b8d21247e3bddc1e654` | 文書の相対リンクとアンカーの実在確認 |
| `doc_ids.py` | `85cf441f4fe5925187a1410ae7c7a69fb7e7cc1c3b1ba97f348ea541ccb7331e` | 結果文書の再実行断片（製品パスだけ置換） |
| `mkmut.py` | `af878f9ed356789dbe75b2cc3d9fb4c3060eb39f478b80dc5f0fc8e3737d238d` | 変異ツリーの生成 |
| `m19.diff`〜`m22.diff` | `44761fed…`・`fa549397…`・`b99a6b67…`・`b0012810…` | 変異 M19〜M22 |
| `product.sh`・`product2.sh`・`service.sh` | `a6b06fc2…`・`70a86595…`・`fac3ef43…` | Clippy と製品試験（seccomp あり／なし）、サービス単独実行 |

ログと DB：`fetch.log`・`build.log`・`base-build.log`・`clippy.log`・`fmt.out`・`test{,2}.{log,start,time,exit}`・`product{,2}.trace`・`registry.json`・`base-registry.json`・`probe35*.log`・`probe35.trace`・`keep/probe35.sqlite3`・`compare{1,2,3}.{log,trace}`・`impl-compare.trace`・`impl-eof.{jsonl,trace}`・`eof35.jsonl`・`dbs/`・`doc{1..11}.sql`・`docids.trace`・`base-audit_*.log`・`m{19..22}.build.log`・`<変異>-<シナリオ>.log`・`noid-<変異>-<シナリオ>.log`・`tests-noid/`・`service.{start,log,trace,time,exit}`・`lsremote.start`。
