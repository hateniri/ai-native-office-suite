# 第34バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）

## 対象と検証環境

- 起点は第33バッチの判定記録 `aad5cb4`。対象は指示書 `e06e5c8`、実装 `14e4d7a`、push 記録 `c13222a`（HEAD）。
- `git archive HEAD` を `target/checker34/src` に、`git archive aad5cb4` を `target/checker34/base-src` に展開して検証した。
- Cargo ホームは実装者と別の `target/checker34/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は最初から `target/checker34/tmp`（/tank 上、zfs）とした。サービス用は別の `target/checker34/service-tmp`。
- ビルド先は用途ごとに分けた。
  - 最終製品：`target/checker34/build`（office-mcp の SHA-256 先頭16桁 `71578ca50e3440d8`）
  - 起点製品：`base-src` から自分で再ビルドした `target/checker34/base-build`（`f07d5da3c422f6a9`）
  - Clippy：`target/checker34/clippy`
  - serde_json の確認用：`target/checker34/serde-build`
  - 変異：`target/checker34/mutbuild-{m15,m16,m17,m18}`
- 実装者の作業ツリーのビルド成果物（`target/batch34-check.*`）も、前回チェッカーのビルドも使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite は CLI・Python とも 3.46.1。

参照：[バッチ指示書](BATCH34_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md#第34バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第33バッチ判定](REVIEW_BATCH33.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `aad5cb4..c13222a` は3コミット、7ファイル（追加268行・削除16行）。<br>内訳：`docs/BATCH34_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/compare_stdio.py`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ `audit_wide_integers` と集計関数の切り出し）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_SPELLING.md`、`docs/PLUGIN_ROW_AUDIT.md`、`WORKLOG.md`。<br>`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0行で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で、`strace -f` の計測下に `cargo test --locked --workspace` を実行した（22:50:35–23:01:26 UTC、経過650.61秒、終了コード0）。<br>**211件成功**・失敗0・無視0。<br>内訳：office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **106**（522.48秒）、office-pdf 12、office-web 11。<br>新規の `plugin_row_audit_preserves_wide_integers_that_round_to_the_same_sql_value`、第33バッチの `plugin_row_audit_distinguishes_integer_limits_and_underflow_from_extracted_values`、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。<br>既存210件＋新規1件で、自己申告と一致する。開始時の load average は 9.23（8コア、共有マシン）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。トレース1,342行はすべて SIGCHLD・SIGUSR1・SIGKILL による終了の行だった。<br>最終製品への独自プローブ、起点比較（独自3回・実装者スクリプト1回）、文書の再実行断片も同じ計測で0回（nscd への試行も0回）だった。起点製品へのプローブ、変異の実行、即時 EOF の計測は strace なしで行った。 |
| サービス回帰 | 実施時期：製品試験・独自プローブ・変異・起点比較・SQL 再集計のすべての終了後。自分の他の処理が残っていないこと（`office-mcp`・プローブ・cargo のプロセス0件）を確かめてから、単独で実行した（23:21:00–23:33:05 UTC）。同じマシンでは別プロジェクトの処理が動いており、開始時の load average は 19.04。<br>一時領域：`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker34/service-tmp`（`df -PT` で zfs を確認）。<br>Python：第18バッチの venv（`target/batch18/venv/bin/python`）。`tempfile.gettempdir()` が同じ値を返し、`sys.executable` が venv の python であることを確認した。<br>実行方法：`services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にはチェッカービルドの製品を使った。<br>結果：1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップは0。unittest 720.646秒、strace 込みの経過724.94秒、終了コード0。<br>18秒の締切場面 `test_finalization_deadline_records_the_parent_stage` と `test_signing_deadline_and_late_agreement` も成功した。 |
| 通信（サービス） | 子プロセス込みの `strace` で計測した。<br>・IP の `connect` 22回（`EINPROGRESS` 19回、未完了表示3回）は、すべて `127.0.0.1` 宛て。<br>・`bind` 22回の内訳は、`127.0.0.1` が4回、`::1` が18回。<br>・Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。<br>ループバックと nscd 以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta`（起点・最終の両方）で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。<br>`office-mcp --print-registry` の出力は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>`cmp` で、次の4つと全バイト一致した：展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同ファイル、自分で再ビルドした起点製品の出力、第33バッチのチェッカー出力 `target/checker33/registry.json`。 |
| 起点との応答比較 | 応答を待ってから stdin を閉じる独自スクリプト `compare34.py`（初期化の応答を待ち、残り5要求の ID がそろってから閉じる）で、起点（`base-build`）と最終を3回比較した。3回とも両版の6応答が計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で全バイト一致し、欠けは0回。<br>実装者の `compare_stdio.py` を同じ2バイナリで実行しても、`6 replies, 34 tools, 3 fixture hashes, 33478 bytes` と同じ SHA-256 を出力した（終了コード0）。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、判定の開始時・終了時とも `c13222a037104bf660c86418d61a41d7a96ec3ae`。作業ツリーはクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`aad5cb4..e06e5c8`、`e06e5c8..14e4d7a`）とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

新規シナリオ `audit_wide_integers` は、第33バッチと同じ `check_number_requests` を使う。

**入力**

- 3つ：`-9223372036854775809`（i64 最小−1）、`18446744073709551615`（u64 最大）、`18446744073709551616`（2^64）
- 送信形式2つ（コンパクト／空白・キー順違い）
- 3主体 ×（プレビュー・トークン付き確定）
- 計 **36要求**

**要求ごとの照合**（第33バッチ判定で読んだ内容と同じ）：監査1行、応答コードと `details`、`plugin_id` の JSON 直列化、`row_ref` の省略、引数ハッシュ、トークンの不在、`parse_int=str` で読み直した綴りの一致、保存行の不変。

**集計の照合**

- `check_extracted_number_groups`（第33バッチの集計 SQL を関数に切り出したもの。第33バッチのシナリオの期待値は変わっていない）で、綴り・`json_type`・`typeof(json_extract)`・値の3群各12件。3入力とも `json_type` は `integer`、取り出し値は `real`。
- JSON 整数に限定した `= 18446744073709551616` が24件、そのうち綴り `18446744073709551615` が12件、`18446744073709551616` が12件。

指示書との対応は次のとおり。

- **作業内容1**：2種類の範囲外整数を `plugin_id` として送るケースがあり、監査1行、応答コードと `details`、保存行の不変、原文の綴り、`json_type='integer'` を要求ごと・集計の両方で固定している。運用文書と結果文書の serde_json の節に、3述語がすべて偽で `as_f64` が `Some` を返す点が補記された。ロック済み serde_json の述語の表も記録されている。
- **作業内容2**：u64 最大と 2^64 が同じ real `1.8446744073709552e19` として比較され、整数限定でも24件一致し、綴りで12件ずつに分離できることを固定している。運用文書に「2^64 付近も綴りで絞る」が追記された。
- **作業内容3**：結果文書に「stdinを閉じるタイミング」の節が加わり、起点でも起きること、製品試験とサービスが影響を受けないこと、比較側が応答を待ってから閉じるべきことが記録された。応答を待つ比較スクリプト `compare_stdio.py` が再実行手順に組み込まれた。製品コードは変わっていない。
- **作業内容4**：再実行手順に `wide-ids` 登録簿の作成と起点の再ビルド・比較・serde_json の例が加わり、本判定で機械的に切り出して実行できた。

### serde_json の数値判定（独自確認）

製品ツリーの複製に example を加え、製品と同じ依存解決（`cargo tree` で serde_json の `arbitrary_precision`・`raw_value` 有効を確認）でビルドした（serde_json 1.0.154）。

| 入力 | `is_f64` | `is_i64` | `is_u64` | `as_f64` |
|---|---|---|---|---|
| `-9223372036854775809` | false | false | false | `Some(-9.223372036854776e18)` |
| `18446744073709551615` | false | false | true | `Some(1.8446744073709552e19)` |
| `18446744073709551616` | false | false | false | `Some(1.8446744073709552e19)` |
| `1e+400` | false | false | false | `None` |

結果文書の表と全項目が一致した。あわせて測った `-18446744073709551616`、`18446744073709551617`、`36893488147419103232`（2^65）も3述語すべて偽・`as_f64` は有限の `Some`、`-1e400` は `None`、`1e-400` は `is_f64` 真・`Some(0.0)` だった。直列化（`to_string`）はどれも入力の綴りを保ち、`1e400` だけが `1e+400` になる。

### 再集計（独自）

結果文書の再実行手順から、Python 断片と SQL 9本を機械的に切り出した。断片は製品パスだけをチェッカービルドに置き換えて実行し、4つの登録簿（`dbs/{ids,serialized-ids,range-ids,wide-ids}`）を作った。SQL は `sqlite3 -readonly` で実行した。

**第34バッチ分（`wide-ids`）**

- 型・値の SQL（`printf('%!.17g',...)`）：`-9223372036854775809|integer|real|-9.2233720368547758e+18|12`、`18446744073709551615|integer|real|1.8446744073709552e+19|12`、`18446744073709551616|integer|real|1.8446744073709552e+19|12`。結果文書の表と一致。
- 整数限定の検索 SQL：`24|12|12`。右辺を `18446744073709551615` に変えても `24|12|12` で、文書の記述どおり。

**第31〜33バッチ分**：`12|6|6`、7綴り×6件、`72|12|12`、`-0|integer|0|12`・`1e+400|real|Inf|12`、7群×12件、`36|24|24|12`、`IN (1,0)` の綴り別3行。いずれも文書と第33バッチ判定の値に一致した。

**36要求の監査照合（独自スクリプト `audit36.py`）**

- 全監査 **39件**、解除監査 **38件**（`confirmation_required` 1、`permission_denied` 24、`validation_failed` 12、`success` 1）。文書の「解除監査38件、登録を含む全39件」と一致。
- 拒否36件は3綴り×12件。主体ごとの内訳はどの綴りでも agent・service が `permission_denied` 各4件、human が `validation_failed` 4件。
- ok・confirmed の不成立、`row_ref` の省略、`arguments` が `sha256` だけであることに、例外は0件。
- 引数ハッシュはどの綴りでも2種×6件。プレビュー側の6件は、記録された綴りから独自に計算した `{"plugin_id":<綴り>}` の SHA-256 と一致した。
- 監査本文に `confirmation_token` の文字列は0件。

### 独自プローブ（`probe34.py`）

第33バッチの自分のプローブを土台にし、入力だけを差し替えた。実装者の補助関数は `Harness`・`request`・`view`・`stage`・`declaration` だけを使い、要求は生の JSON 原文で送る。

入力は、実装者の第31〜34バッチの入力とも、第32・33バッチの私の入力とも重ならない8通りにした。2^64・−2^63 の周辺で、整数と実数の綴りが同じ SQL 値に丸められる組を意図的に含めた。

| 送信 | 記録 | `json_type` | `json_extract`（SQL 型） |
|---|---|---|---|
| `-18446744073709551616` | 同じ | `integer` | `-1.8446744073709552e19`（real） |
| `-9223372036854775810` | 同じ | `integer` | `-9.223372036854776e18`（real） |
| `18446744073709551617` | 同じ | `integer` | `1.8446744073709552e19`（real） |
| `36893488147419103232` | 同じ | `integer` | `3.6893488147419103e19`（real） |
| `18446744073709551615.0` | 同じ | `real` | `1.8446744073709552e19`（real） |
| `18446744073709551615e0` | `18446744073709551615e+0` | `real` | `1.8446744073709552e19`（real） |
| `1.8446744073709552e19` | `1.8446744073709552e+19` | `real` | `1.8446744073709552e19`（real） |
| `-1E400` | `-1e+400` | `real` | `-Inf`（real） |

送り方4通り×3主体で **96要求**。要求ごとに監査1行、保存行の全列・型の不変、応答コードと `details`、値の型と符号、記録上の綴り、`json_type`、`json_extract` の SQL 型・値、引数ハッシュ（記録上の綴りから計算）、標準直列化とのハッシュ不一致、トークンの不在を照合した。

結果は **1,299項目すべて成功**、通信は0回（最終製品で計測）。自分で再ビルドした起点製品でも1,299項目すべて成功した。事前に予測した綴り・型・取り出し値は初回の実行ですべて的中した。

集計は次のとおり。

- `= 18446744073709551616`：integer 12件（2^64＋1）と real 36件（実数の綴り3種）。JSON 整数に限定すると12件。右辺を `18446744073709551615` にしても同じ結果。
- `= -9223372036854775808`（i64 最小の整数リテラル）：`-9223372036854775810`（`json_type='integer'`、取り出し値は real −2^63）の12件が一致し、整数限定でも12件（留意2）。
- `= -18446744073709551616`、`= 36893488147419103232`、`= -9e999`（−Inf）：各12件。`IN (1,0)`：0件。
- 綴り別：8群各12件。解除監査：`confirmation_required` 1、`permission_denied` 64、`validation_failed` 32、`success` 1。全体は99件。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに `mut-*` へ複製し、`store.rs` の `audit` で `plugin_id` を取り出した直後に、変換を1か所だけ挿入した（`mkmut.py`）。今回は第34バッチの新入力を狙った4種とした。ビルドは**変異ごとに別のビルド先**で行った（第27バッチ留意3）。

office-mcp の SHA-256（先頭16桁）は次の5つで、すべて異なる：最終 `71578ca50e3440d8`、M15 `ed9b2c3fb813d919`、M16 `98bff31789d73ac8`、M17 `3a563d3885555c0d`、M18 `24c16dac63304bb7`。

「集計だけ」の列は、実装者の試験の複製（`tests-noid/`）で、要求ごとの `plugin_id` 照合（345行）と綴りの照合（516行）だけを外したもの。変異なしの最終ビルドでは、監査14シナリオ、集計だけの4シナリオ、独自プローブがすべて成功した。

| 変異 | 内容 | `audit_wide_integers` | 他の監査13件 | 集計だけ（31／32／33／34） | 独自プローブ |
|---|---|---|---|---|---|
| M15 | 3述語がすべて偽で `as_f64` が `Some` の数値を f64 として記録する | **失敗**（345行、`-9.223372036854776e+18`） | 13件とも成功 | 成功／成功／成功／**失敗**（563行、real 群が出現） | **失敗**（247項目） |
| M16 | u64 最大を隣の 2^64 の綴りで記録する（SQL 値は同じ） | **失敗**（345行） | 13件とも成功 | 成功／成功／成功／**失敗**（563行、2^64 群が24件） | 成功（該当入力なし） |
| M17 | i64 最小より小さい整数を `null` にする | **失敗**（345行） | 13件とも成功 | 成功／成功／成功／**失敗**（563行、`null` 群12件） | **失敗**（148項目） |
| M18 | u64 最大を超える正の整数を u64 最大に飽和させる | **失敗**（345行） | 13件とも成功 | 成功／成功／成功／**失敗**（563行、u64 最大群が24件） | **失敗**（112項目） |

4変異とも新規シナリオだけが検出し、要求ごとの照合を外しても型・綴り別の群の集計で検出できた。M16・M18 は SQL 上の取り出し値が変わらないため、値の比較では見えず、綴りの群でのみ区別される。新規シナリオが綴りを群のキーに含めていることが、この種の変異の検出に効いている。

## 文書の読み取り

**`PLUGIN_ROW_AUDIT.md`**

- 2^64 付近も綴りで絞ること、u64 最大と 2^64 が同じ real を返すこと、整数限定で24件・綴り指定で各12件、i64 最小−1 が元の数字列で `integer` として残ることが追記された。件数は本判定の再集計と一致した。
- serde_json の節に、i64 最小の外と u64 最大の外でも3述語がすべて偽、`as_f64` は `Some`、`1e+400` は `None` なので3述語だけでは範囲や元の整数を判定できないこと、監査と引数ハッシュには直列化した綴りを使うことが補記された。作業内容1を満たす。
- 再実行節の冒頭に、起点製品と比較するときは要求 ID をすべて受け取ってから stdin を閉じることが追記された。

**`PLUGIN_AUDIT_SPELLING.md`**

- 見出しが「第31〜34バッチ」になり、serde_json の4入力の表、`## 第34バッチの実測`（36要求の結果・3行の表・SQL 2本）、`### stdinを閉じるタイミング`、`### 第34バッチの自己検証` が加わった。表・SQL 出力・件数は本判定の再測定と一致した。
- 再実行手順に起点の `git archive` と再ビルド、`compare_stdio.py`、serde_json の example、`wide-ids` 登録簿が加わり、本判定で機械的に切り出して実行できた。
- 文書4本（両文書・指示書・WORKLOG）の相対リンク67件のアンカーとリンク先ファイルはすべて実在した。製品試験の `Client` とサービスの `Office` が、各要求の応答を読んでから次へ進み、終了時にだけ stdin を閉じることもコードで確認した。

**`WORKLOG.md`**

第34バッチの節に、指示書の単独 push、自己検証、引き継ぎ、GitHub 反映がそろっている。引き継ぎには指示書が列挙した従来分（TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3）がすべて含まれる。製品・サービスの一時領域、Python の選択先、単独実行も記載されている。独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **即時 EOF で途切れるのは `initialize` だけとは限らない**　自分の再ビルドで、6要求を書いて stdin を即座に閉じる計測（`eofcount.py`）を行った。
   - 起点：直列30回中1回が `initialize` だけ。4並行×6回では24回中2回が `initialize` だけ、1回が3応答（ID 1〜3）で終了。
   - 最終：直列30回中1回が `initialize` だけ、1回が4応答（ID 1〜4）で終了。4並行×6回では24回中6回が `initialize` だけ。
   - 終了コードはすべて0。起点でも起きるので本バッチの変更によるものではなく、製品試験・サービス・新しい比較手順は影響を受けない。
   - 文書は「`initialize` の応答だけで終了し得る」と書くが、途中まで応答して終わる場合もある。結論（要求 ID がそろうまで閉じない）は変わらないため、次に文書を触る際に「一部の応答だけで」と補うのが望ましい。起点の直列30回の頻度は実装者の記録（0回）と異なるが、文書は頻度を合否条件に使わないと明記しており、矛盾しない。
2. **i64 最小の側でも同じ丸めが起きる**　`json_extract(...) = -9223372036854775808` は、`json_type='integer'` を併用しても、`-9223372036854775810`（および文書の表にある `-9223372036854775809`）のように real −2^63 に丸められる整数に一致した。i64 最小そのものは SQL の `integer` として取り出されるが、数値の等価検索では i64 最小の外側の整数と混ざる。運用文書の「綴りで絞る」注意は 2^63 と 2^64 の付近を挙げているので、負の側（i64 最小付近）にも当てはまることを後続で補うのが望ましい。
3. **2^64 付近の実数の綴りも同じ値になる**　`18446744073709551615.0`、`18446744073709551615e+0`、`1.8446744073709552e+19` は `json_type='real'` で、`= 18446744073709551616` に36件一致した。`json_type='integer'` を併用すると除外される。運用文書の検索条件どおりの挙動で、補足にとどめる。
4. **展開ツリー内の `target/`**　製品試験の一部が `--target-dir` なしで `cargo run`／`cargo build` を呼ぶため、`src/target`（412 MB）が作られた。従来からの挙動である。
5. **共有マシンの負荷**　判定中の load average は 2〜23 だった（8コア）。サービス回帰の開始時は 19.04 で、別プロジェクトの処理が並行していた。それでも、製品の締切場面とサービスの18秒締切場面は、いずれも1回目で成功した。本判定の一時ファイルは `/tmp` に作っていない。
6. 本判定では作業上の失敗・やり直しはなかった。

## 独自プローブ・作業ファイル

すべて `target/checker34/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe34.py` | `2ef824ba11c492db8d6ae41d134bd5f11508b828f143f859f8722005937c34d9` | 8入力×4送り方×3主体の監査照合と、等価検索・綴り別・状態別の件数 |
| `probe/audit36.py` | `7f1c98baba69a6320cd0107d8defa99f1447522e235326dcd6bf016e40370343` | 文書手順で作った `wide-ids` の36要求について、監査照合とハッシュの独自計算（第33バッチの `audit84.py` と同一内容） |
| `probe/compare34.py` | `3abdd56732accfd7d12f469f27720e3342a419e5b8e9c305043f566d5325b23e` | 応答を待ってから stdin を閉じる、起点と最終の実 stdio 6応答の全バイト比較 |
| `probe/eofcount.py` | `6496348c87d3ba5068769691fe5fc266fb71f8dcdc494a531218577d40a9a85c` | stdin を即座に閉じた場合の応答数の計測（留意1） |
| `serde-src/crates/office-mcp/examples/checker_flags.rs` | `097b5868d49f599d710ace22bae2d949bc35e5bfa939be77407524a674dbbad0` | 製品と同じ依存解決での serde_json 数値述語の確認 |
| `doc_ids.py` | `5c6a024e56cd78036c12883b138a87fce48391410a10980e9e85bd3646509e9f` | 結果文書の再実行断片（製品パスだけ置換） |
| `mkmut.py` | `24a3fb3894b3c710c6d7fb08568cc021acbd9b2e218c14f278ef93172f8459b9` | 変異ツリーの生成 |
| `m15.diff` | `d55fcf9089ce0202daa02fcf23281dd4f992c33c11e3d29ecacd46996daa06fb` | 変異 M15 |
| `m16.diff` | `0bb26bed1d2cee78e5d98ed5765cbcc127d38ab9cef04217c1513ffdfc3e09b6` | 変異 M16 |
| `m17.diff` | `7dd00bd2a14de063d9ed791cfcb6ee91c07997f6025c996e1f7e22b48bb13aa3` | 変異 M17 |
| `m18.diff` | `b5116b531e5af92fd52982fc6347dfe0ceb21bcca25d106e9680f430297a5b9c` | 変異 M18 |
| `mutrun.sh` | `f10902a9b5bad4c6047f7fbce0c79f9368dc60e34b14bdee4ed6e6cfa0b33323` | 変異ごとに監査14シナリオ、集計だけの4シナリオ、独自プローブを実行 |

ログと DB は次のとおり。

- **製品・ビルド**：`fetch.log`・`build.log`・`base-build.log`・`clippy.log`・`fmt.out`・`product.sh`・`test.log`・`test.start`・`test.time`・`test.exit`・`product.trace`・`registry.json`
- **独自プローブ・比較**：`probe34.log`・`probe34-base.log`・`probe34.trace`・`keep/`・`compare{1,2,3}.log`・`compare{1,2,3}.trace`・`compare-impl.trace`・`eof-serial.log`・`eof-parallel.log`
- **serde_json**：`serde-check.out`
- **再集計**：`dbs/{ids,serialized-ids,range-ids,wide-ids}/`、文書から切り出した `doc{1..9}.sql`、右辺を替えた `doc9b.sql`、`sql-all.log`、`docids.trace`
- **変異**：`m{15,16,17,18}.build.log`、`mutbuild.status`、`{final,m15,m16,m17,m18}.summary`、`<変異>-<シナリオ>.log`、`noid-<変異>-<シナリオ>.log`、`probe34-<変異>.log`、`tests-noid/`
- **サービス**：`service.sh`・`service.start`・`service.log`・`service.trace`・`service.time`・`service.exit`
