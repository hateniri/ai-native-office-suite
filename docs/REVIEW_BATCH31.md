# 第31バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）

## 対象と検証環境

- 起点は第30バッチの判定記録 `fa459d5`。対象は指示書 `b3b5358`、実装 `9616948`、push 記録 `be653b6`（HEAD）。
- `git archive HEAD` を `target/checker31/src` に展開して検証した。
- Cargo ホームは実装者と別の `target/checker31/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は最初から `target/checker31/tmp`（/tank 上、zfs）とした。サービス用は別の `target/checker31/service-tmp`。
- ビルド先は用途ごとに分けた。ビルドは `target/checker31/build`、Clippy は `target/checker31/clippy`、変異は `target/checker31/mutbuild-m{4,5,6,7,8}`。
- 起点比較には、第30バッチのチェッカーが作った `target/checker30/build` の製品を使った。実装者の作業ツリーのビルド成果物（`target/batch31-check.*`）は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI は 3.46.1。

参照：[バッチ指示書](BATCH31_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_SPELLING.md)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第30バッチ判定](REVIEW_BATCH30.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `fa459d5..be653b6` は3コミット、7ファイル（追加255行・削除13行）。内訳は `docs/BATCH31_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（補助関数 `check_rejected_audit` の切り出し、新規シナリオ `audit_number_spellings`、既存 `audit_float_string_ids` への `= -1` 集計の追加）、`crates/office-mcp/tests/stdio.py`（JSON 原文を送る `request_json`）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_SPELLING.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（3行）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0行で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で、`strace -f` の計測下に `cargo test --locked --workspace` を実行した（17:11:11–17:22:20 UTC、経過668.87秒、終了コード0）。**208件成功**・失敗0・無視0。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **103**（548.67秒）、office-pdf 12、office-web 11。新規の `plugin_row_audit_preserves_number_spellings_and_hashes_and_counts_negative_ids` を含む監査11件と、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。既存207件＋新規1件で、自己申告と一致する。開始時の load average は 17.36（8コア、共有マシン）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブと起点比較3回も同じ計測で0回だった。 |
| サービス回帰 | 製品試験・独自プローブ・変異・起点比較の終了後、自分の他の処理を並行させずに単独で実行した（17:38:26–17:48:42 UTC）。`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker31/service-tmp`（`df -PT` で zfs を確認）。第18バッチの venv（`target/batch18/venv/bin/python`）で `tempfile.gettempdir()` を確認し、同じ値だった。`services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行し、`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にはチェッカービルドの製品を使った。結果は1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップは0。unittest 611.134秒、strace 込み経過615.78秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage` も成功した。開始時の load average は 13.09。 |
| 通信（サービス） | 子プロセス込みの `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て（`EINPROGRESS`）。IP の `bind` は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。ループバックと nscd 以外の `connect`・`bind` は0行で、外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で、展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、第30バッチのチェッカー出力 `target/checker30/registry.json` の3つと全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点（`checker30/build`）と最終の両バイナリに同じ6要求を送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。応答は JSON-RPC の `id` で並べてから比較した。6応答は両版とも計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致した。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、どちらも `be653b6463a7cc8bdb28b5648162dac7007bffd1`。判定開始時と終了時の作業ツリーはクリーンだった（本ファイル作成前）。WORKLOG の push 記録（`b3b5358..9616948`）と、push 記録コミット `be653b6` の存在とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

新規シナリオ `audit_number_spellings` の処理は次のとおり。

1. 第28〜30バッチと同じ `audit_edge_target`（登録 `Keep` と隔離行 `Saved-A`、人間の正規プレビューでトークン取得）を使う。
2. 7つの綴り（`1e0`・`0.10e1`・`1.0`・`-0.0`・`0.0`・`-1`・`-1.0`）を、`number_args` で JSON 原文のまま組み立て、新設の `Client.request_json` でパイプへ直接書く。第30バッチ判定で挙げた `1e0`・`-0.0`・`0.10e1` を含む。3主体×（プレビュー・トークン付き確定）の **42要求**。要求ごとに `check_rejected_audit` で次を照合する。
   - 監査1行（`seq` の差分を1行のタプルとして取り出す。2行以上・0行は失敗）
   - 応答コードと `details`、`status`・`ok=false`・`confirmed=false`
   - `plugin_id` の JSON 直列化（`-0.0` は `json.dumps` が符号を出すため符号まで区別）
   - `row_ref` キーの省略
   - 引数の SHA-256 を、監査上の綴り（`1e+0` など）で組み立てた引数原文から計算した値と照合
   - トークンが本文にないこと
   - 監査本文を `parse_float=str, parse_int=str` で読み直し、綴りが `1e+0`・`0.10e+1`・`-0.0` などに一致すること
   - 指数表記の2つは、`1.0` に正規化した原文のハッシュと異なること
   - 保存行（全列と保存型）が要求ごとに不変であること
3. 正規解除を行い、`= -1` について整数・浮動小数各6件（整数限定6件）を `check_id_counts` で厳密に検証し、トークン原文が監査本文全体に0件であることを確かめる。
4. 既存 `audit_float_string_ids` にも `= -1`（整数6件のみ）を追加した。

`check_edge_selector` の照合は `check_rejected_audit` に移されたが、照合項目は従来と同じで、既存の監査10件も全件成功している。指示書の作業内容1〜3を満たしている。

### 再集計（独自）

結果文書の再実行手順から Python 断片と2つの SQL を機械的に切り出して使った。断片が参照する `target/debug/office-mcp` には、展開ツリー内にチェッカービルドへのリンクを置いた（SHA-256 一致を確認）。登録簿 `target/checker31/dbs/ids/` に対し `sqlite3 -readonly` で実行した。

- 「負のIDの集計」の SQL は `12|6|6` で、文書と一致した。
- 綴り別の SQL（`entry -> '$.plugin_id'`）は7行で、`-0.0`・`-1`・`-1.0`・`0.0`・`0.10e+1`・`1.0`・`1e+0` が各6件。型も文書のとおり（`-1` だけ `integer`、他は `real`）。
- 拒否監査を綴りとハッシュで分けると、各綴りに3件ずつ2種類のハッシュがあり、うち一方（プレビュー）が文書の表の7値と全て一致した。表の7値は、監査上の綴りから `{"plugin_id":<綴り>}` を組み立てて独自に計算した SHA-256 とも一致し、`1e0`・`0.10e1` を Python 標準の直列化（`1.0`）に戻した値とは一致しない（その値は表の `1.0` 行になる）。
- 解除監査は **44件**（`confirmation_required` 1、`permission_denied` 28、`validation_failed` 14、`success` 1）、登録を含む監査全体は **45件**。結果文書と WORKLOG に一致する。
- 新規シナリオは起点ビルド（`checker30/build`）でも成功した。製品が変わっていないという主張と整合する。
- 文書の `check_tmpdir` を切り出して実行し、`/tank` 上では成功、`TMPDIR=/tmp` では失敗（終了コード1）した。冒頭の `set -eo pipefail` をサブシェルで囲む注意（第30バッチ留意4）は文書と WORKLOG にあり、素の bash で `(set -eo pipefail; false; …)` が外側のシェルを終了させないことも確かめた。

### 独自プローブ（`probe31.py`）

実装者の7つの綴りと重ならない入力を選んだ。実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを土台にし、`request_json` は使わず、要求行全体を自前で JSON 原文として書いた。

- **準備**：登録 `Keep` と隔離行 `Saved-F` を用意し、人間が参照でプレビューして確認トークンを取得した。
- **入力**：11通りの綴り `1E0`、`1e-0`、`10e-1`、`100e-2`、`1.000`、`-0`（整数の負のゼロ）、`0e0`、`-0e0`、`-1e0`、`-10E-1`、`1e400`。
- **送り方**：4通り。プレビュー（コンパクト）、プレビュー（キー前後に空白とタブ）、確定（トークンが先）、確定（`plugin_id` が先、カンマ前後に空白）。3主体×4通り×11入力で **132要求**。

要求ごとに次の項目を照合した。

- 監査がちょうど1行増えること、保存行の全列・保存型が不変であること
- 応答コードと `details`（エージェント・サービスは `permission_denied`・`{}`、人間は `validation_failed`・`{"reason":"invalid_arguments"}`）、`status`・`ok=false`・`confirmed=false`
- `plugin_id` の型と値（int／float を区別し、負のゼロは符号まで）、SQLite の `json_type`
- 監査上の綴り（事前に予測した値と照合）
- 引数の SHA-256 が「キーを整列したコンパクトな原文に監査上の綴りを入れたもの」と一致し、Python 標準の直列化とは一致しないこと
- `row_ref` の省略、`arguments` が `sha256` だけであること、トークンが本文にないこと

結果は **1,732項目すべて成功**、通信0回だった。最後に元の行参照とトークンで `Saved-F` を解除できた。起点ビルドでも1,732項目すべて成功した。

なお、最初の実行では私の予測のうち `1E0`→`1E+0`、`-10E-1`→`-10E-1` の2つが外れた（25項目失敗）。製品は指数記号を小文字にして `1e+0`・`-10e-1` と記録していた。ハッシュは記録上の綴りで計算されており、他の項目はすべて成功していた。予測を観測値に直し、`1E0` のプレビューのハッシュが結果文書の `1e0` 行（`7e40…0789`）と同じであることを追加で確認して、再実行した結果が上の数値である（留意1）。

観測した記録上の綴りと集計：

| 送信 | 記録 | `json_type` |
|---|---|---|
| `1E0`・`1e-0`・`10e-1`・`100e-2`・`1.000` | `1e+0`・`1e-0`・`10e-1`・`100e-2`・`1.000` | `real`（値 1.0） |
| `-0` | `-0` | `integer`（値 0） |
| `0e0`・`-0e0` | `0e+0`・`-0e+0` | `real`（値 0.0、`-0e+0` は Python で符号付き） |
| `-1e0`・`-10E-1` | `-1e+0`・`-10e-1` | `real`（値 -1.0） |
| `1e400` | `1e+400` | `real`（SQLite の `json_extract` は `Inf`） |

| 検索（拒否監査132件） | 実測 |
|---|---|
| `IN (1,0)`、型・値別 | `real`/1.0 60件、`real`/0.0 24件、`integer`/0 12件 |
| `IN (1,0)` ＋ `json_type='integer'` | 0 が12件（整数の `-0`） |
| `= -1`、型・値別 | `real`/-1.0 24件 |
| `= -1` ＋ `json_type='integer'` | 0件 |
| 綴り別（`entry -> '$.plugin_id'`） | 11綴り各12件 |
| 状態別（解除監査全体） | `confirmation_required` 1、`permission_denied` 88、`validation_failed` 44、`success` 1。登録を含む全体135件 |

キーの順序・空白を変えた送信も、ハッシュはキー整列・コンパクトな直列化に揃っていた。結果文書の「製品がその綴りで直列化した引数オブジェクト全体の UTF-8 バイトから計算する」「確定要求では `confirmation_token`、`plugin_id` の順」は、実装者が試した範囲の外でも成り立っていた。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを変異ごとに別ディレクトリ `mut-m{4,5,6,7,8}` へ複製し、`store.rs` の `audit` で `plugin_id` を取り出した直後に1か所だけ変換を挿入して、**変異ごとに別のビルド先**でビルドした（第27バッチ留意3）。M4 は第30バッチ判定と同じ変換である。

office-mcp の SHA-256（先頭16桁）は次の6つで、すべて異なることを確認してから実行した。

- 最終 `b1a38a9f69e05b1e`
- M4 `4c7c385f9c81a9b5`
- M5 `538d8fd01515f5bc`
- M6 `55d6999501112dc8`
- M7 `0babe24e0a6636bd`
- M8 `d0a887f90071e672`

「集計段だけ」は、実装者の試験の複製から要求ごとの `plugin_id` 照合（`check_rejected_audit` の343行）と綴りの照合（498行）の2行だけを外したもので、引数ハッシュと集計の検証は残している。

| 変異 | 内容 | 新規 `audit_number_spellings` | `audit_float_string_ids` | 他の監査9件 | 集計段だけ（新規／float_string） | 独自プローブ |
|---|---|---|---|---|---|---|
| M4 | 整数 `-1` を `null` として記録する | **失敗**（343行、`plugin_id` 照合） | **失敗**（343行） | 9件とも成功 | **失敗**／**失敗**（`= -1` が `{real -1.0 6}`／空集合） | 成功（整数 `-1` の入力なし） |
| M5 | 浮動小数の `plugin_id` を f64 に読み直して記録する（綴りの正規化） | **失敗**（498行、`('1e0','1.0')`） | 成功 | 9件とも成功 | 成功／成功（検出せず） | **失敗**（217項目） |
| M6 | 引数ハッシュを、浮動小数の `plugin_id` を正規化した引数で計算する | **失敗**（345行、ハッシュ照合） | 成功 | 9件とも成功 | **失敗**／成功 | **失敗**（222項目） |
| M7 | 浮動小数のゼロを `0.0` として記録する（負のゼロの符号を落とす） | **失敗**（343行、`-0.0` が `0.0`） | 成功 | 9件とも成功 | 成功／成功（検出せず） | **失敗**（61項目） |
| M8 | 整数値の負の浮動小数を整数として記録する（`-1.0`→`-1`） | **失敗**（343行） | 成功 | 9件とも成功 | **失敗**／成功（`= -1` が `{integer -1 12}`） | **失敗**（99項目） |

5変異とも、既存の監査試験では検出できず（M4 は第31バッチで `-1` を追加した `audit_float_string_ids` を除く）、新規シナリオが検出した。第30バッチ留意2の M4 は、今回追加した `= -1` 集計により、要求ごとの照合を外しても新規・既存の両シナリオで検出されるようになった。M8 も集計段だけで検出される。M5・M7 は値が変わらない変換のため集計段では検出されず、要求ごとの綴り・符号の照合だけが捕まえる（留意2）。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**
  - 検索例の先頭に、`= -1` が整数・浮動小数各6件、`json_type` 併用で各6件という第31バッチの例が加わった。太字の一般化した注意（真偽値、`42.0` と `42`、整数限定の `json_type` 併用）は変わっておらず、矛盾しない。第28〜30バッチの例も残されている。
  - 数値の綴りが監査に残り、`arguments.sha256` は製品がその綴りで直列化した引数全体から計算されるため、外部で標準の直列化に戻すとハッシュが変わる、という段落が加わった（第30バッチ留意1）。
  - リンク先の `PLUGIN_AUDIT_SPELLING.md#負のidの集計`・`#数値の綴りと引数ハッシュ` は実在する見出しである。
- **`PLUGIN_AUDIT_SPELLING.md`**　次の内容がそろっている。
  - 7綴りの記録上の綴り・型・プレビューハッシュの表（本判定で7値とも独自計算と一致）と、ハッシュ対象のバイト列の説明
  - 主体別の応答と件数（14・14・14）、44件・45件の内訳
  - `-1` の型別集計 SQL と綴り別 SQL（本判定で両方とも出力が一致）
  - 第30バッチの M4 を使った自己検証の記録（集計段だけでも検出）。本判定の M4 の結果と一致する。
  - 回帰と固定出力、再実行手順。手順全体を丸括弧のサブシェルで囲み、対話シェルへ貼る場合の注意を本文に置いている（第30バッチ留意4）。
  指示書の作業内容4を満たしている。リンク先のファイルはすべて実在する。
- **`WORKLOG.md`**　第31バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。
  - 引き継ぎには、指示書が列挙した従来分がすべて含まれる：TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3。
  - 製品・サービスの一時領域と単独実行の手順、Python の選択先も記載されている。
  - 独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **「綴りが残る」は製品の直列化後の綴り**　`1E0` は `1e+0`、`-10E-1` は `-10e-1` と、指数記号が小文字になって記録される。このため `1E0` と `1e0` は監査上の綴りも引数ハッシュも同一になる。キーの順序と空白も整列・コンパクト化される。結果文書の「製品がその綴りで直列化した引数オブジェクト全体」という説明は正確だが、「送った綴りがそのまま残る」と読まれないよう、指数記号の小文字化と符号の補完をまとめて一言添えると誤解がない。実装者の試験した7綴りに大文字の `E` は含まれず、文書の記述に誤りはない。
2. **集計段は値の変わらない変換を捉えない**　M5（綴りの正規化）と M7（負のゼロの符号落ち）は、新規シナリオの要求ごとの照合でだけ検出され、`json_extract` による値の集計では検出されない。結果文書の綴り別 SQL（`entry -> '$.plugin_id'`）は試験の中では照合されていない。現状でも要求ごとの照合が検出するため、検証力に不足はない。
3. **整数の負のゼロと巨大な指数**　`-0` は監査に `-0` と残り、`json_type` は `integer`、値は 0 で、整数限定の `IN (1,0)` に数えられる。`1e400` は `1e+400` と残り、SQLite の `json_extract` は `Inf` を返す。どちらも拒否されて保存行は変わらない。第31バッチ以前からの製品挙動で、起点ビルドも同じである。
4. **展開ツリー内の `target/`**　製品試験の一部（`stdio.py`・`forms_stdio.py`・office-web の試験）が `--target-dir` なしで `cargo run`／`cargo build` を呼ぶため、`src/target`（412 MB）が作られた。第29・30バッチのチェッカーの展開ツリーでも同じ大きさで、従来からの挙動である。結果文書の再実行手順はリポジトリ直下の `target/debug` を前提にしており、手順の正しさには影響しない。
5. **共有マシンの負荷**　製品試験の開始時の load average は 17.36、サービス回帰の開始時は 13.09（8コア）で、他のセッションも動いていた。その中でも、製品の締切場面（第26バッチ留意2）と、サービスの18秒締切場面はいずれも1回目で成功した。共有 `/tmp`（tmpfs 31 GB）の使用率は72%で、本判定の製品・サービスの一時ファイルは `/tmp` に作られていない（`/tmp` 直下の `office-mcp*` は0件）。
6. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker31/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe31.py` | `7c795cbf0ca6c01f02fa99cd73186a5979959e9d2d237b42920dcea4b4715dc9` | 11綴り×4送り方×3主体の監査照合（生の JSON 原文で送信）、綴り・ハッシュ・型の照合、`IN (1,0)`／`= -1` の型別・整数限定集計、綴り別・状態別件数、正規解除 |
| `probe/compare31.py` | `3668c099bee14aa6ff1bfc42e51e897f287b2b5787feab0e9563287f87dd3345` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較 |
| `m4.diff` | `f319ad52e94acb86cb893e347c07fee5578306c6d62a3d33fbd98d3570bd4c27` | 変異 M4 |
| `m5.diff` | `9ccabc5edcfb42badb6b1771ac44b451489ce0339b151e7eaa1905df989604e9` | 変異 M5 |
| `m6.diff` | `a571845018cd06aa6f2eceff4a2dde4f4003ec047c076b6782941f5b7abefea9` | 変異 M6 |
| `m7.diff` | `c408507141854f1af37e8a1686bf1fb7cdcfafade832caad00f35528ed5e7b97` | 変異 M7 |
| `m8.diff` | `ca6fc6cc118bb17d83b090e41aa86679d73095f51fe5bbbc2f50bf13258d1744` | 変異 M8 |

ログと DB は次のとおり。

- **製品・ビルド**：`fetch.log`・`build.log`・`clippy.log`・`fmt.out`・`product.sh`・`test.log`・`test.start`・`test.time`・`test.exit`・`product.trace`・`registry.json`
- **独自プローブ・比較**：`probe31.log`・`probe31-base.log`・`probe31.trace`・`compare{1,2,3}.log`・`compare{1,2,3}.trace`、新規シナリオの起点ビルド実行 `scen-base.log`
- **再集計**：`dbs/ids/`、文書から切り出した `doc_ids.py`・`doc1.sql`・`doc2.sql`・`check_tmpdir.sh`
- **DB**：プローブの `keep/.office-plugin-registry.sqlite3`
- **変異**：`mutrun.sh`、`m{4,5,6,7,8}.build.log`・`m{4,5,6,7,8}.summary`、`m{4,5,6,7,8}-<シナリオ>.log`、`probe31-m{4,5,6,7,8}.log`、集計段だけの検証 `tests-noid/`・`noid-m{4,5,6,7,8}-<シナリオ>.log`
- **サービス**：`service.sh`・`service.start`・`service.log`・`service.trace`・`service.time`・`service.exit`
