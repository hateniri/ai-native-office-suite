# 第29バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）

## 対象と検証環境

- 起点は第28バッチの判定記録 `1eb299d`。対象は指示書 `b240aab`、実装 `97b845a`、push 記録 `f615e2f`（HEAD）。
- `git archive HEAD` を `target/checker29/src` に展開して検証した。
- Cargo ホームは実装者と別の `target/checker29/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得し（終了コード0）、以後は `CARGO_NET_OFFLINE=true` で検証した。
- 製品の一時ディレクトリ（`TMPDIR`）は `target/checker29/tmp`（/tank 上）。
- ビルド先は用途ごとに分けた。ビルドは `target/checker29/build`、Clippy は `target/checker29/clippy`、変異は `target/checker29/mutbuild-m{1,2,3}`。
- 起点比較には、第28バッチのチェッカーが作った `target/checker28/build` の製品を使った。実装者の作業ツリーのビルド成果物は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。

参照：[バッチ指示書](BATCH29_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_BOOL_INT.md)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[第28バッチ判定](REVIEW_BATCH28.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `1eb299d..f615e2f` は3コミット、6ファイル（追加221行・削除3行）。内訳は `docs/BATCH29_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ `audit_bool_int_ids`、29行）、`crates/office-mcp/tests/stdio.rs`（試験入口1件）、`docs/PLUGIN_AUDIT_BOOL_INT.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（対応表1行・注意書きの一般化）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0で、製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` 成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で、`strace -f` の計測下に `cargo test --locked --workspace` を実行した（14:09:28–14:18:20 UTC、経過531.93秒、終了コード0）。**206件成功**・失敗0・無視0。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio **101**（445.70秒）、office-pdf 12、office-web 11。新規の `plugin_row_audit_separates_boolean_ids_from_integers_in_numeric_searches` を含む監査9件と、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。既存205件＋新規1件で、自己申告と一致する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブと起点比較3回も同じ計測で0回だった。 |
| サービス回帰 | 第29バッチで固定された手順で実行した。製品試験・独自プローブ・変異の終了後、他の重い処理を並行させずに単独で実行した（14:27:43–14:38:59 UTC）。`TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/checker29/service-tmp` とした（`df -PT` で zfs を確認、Python の `tempfile.gettempdir()` も同じ値）。第18バッチの venv で `services/workflow-langgraph` に対し `python -B -m unittest discover -v -s tests` を実行し、`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にはチェッカービルドの製品を使った。結果は1回目で **Ran 39 tests、OK**（test_composite 15、test_recovery 6、test_workflow 18）。失敗・エラー・スキップは0。unittest 672.207秒、strace 込み経過675.80秒、終了コード0。18秒の締切場面 `test_finalization_deadline_records_the_parent_stage` も成功した。開始時の load average は 6.58（8コア）。 |
| 通信（サービス） | 子プロセス込みの `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て。IP の `bind` は `127.0.0.1` 4回、`::1` 18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。回数は実装者の記録と一致する。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と実 stdio の `file_read_meta` で一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。capabilities に `plugin` を含むキーはない。ワークスペースに作られたのは `.office-state.sqlite3` だけ。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で、展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json`、第28バッチのチェッカー出力 `target/checker28/registry.json` の3つと全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点（`checker28/build`）と最終の両バイナリに同じ6要求を送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。応答は JSON-RPC の `id` で並べてから比較した。6応答は両版とも計 **33,478 B**、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致した。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` は、どちらも `f615e2f7ceb5aa536f61d21a52e845a90a7af972`。判定開始時の作業ツリーはクリーンだった。WORKLOG の push 記録（`b240aab..97b845a`）とも矛盾しない。 |

## 本バッチの中身

### 実装者の試験の読み取り

新規シナリオ `audit_bool_int_ids` の処理は次のとおり。

1. 第28バッチと同じ `audit_edge_target`（登録 `Keep` と隔離行 `Saved-A`、人間の正規プレビューでトークン取得）を使う。
2. `true`・`false`・`1`・`0`・`42`・`42.0` の6値について、既存の `check_edge_selector` で3主体×（プレビュー・トークン付き確定）の36要求を送る。要求ごとに次を照合する。
   - 監査1行
   - 応答コードと `details`
   - `status`・`ok`・`confirmed`
   - `plugin_id` の JSON 直列化（`true`／`1`／`1.0` を区別）
   - `row_ref` キーの省略
   - 引数の SHA-256
   - トークンが本文にないこと
   - 保存行が不変であること
3. 正規解除を行う。
4. 同じ登録簿で `IN (1,0)` と `=42` のそれぞれについて、型・値別の件数と、`json_type='integer'` を併用した整数限定の件数を厳密な集合・辞書で検証する。

指示書の作業内容1と、受け入れ条件1にある「同一試験データ上の実測」を満たしている。

### 再集計（独自）

結果文書の再実行手順の Python 断片をそのまま使った。チェッカービルドで登録簿 `target/checker29/dbs/ids/` を残し、文書の2本の SQL を `sqlite3 -readonly` で実行した。`=42` の場合は、`IN (1,0)` を `=42` に置き換えて実行した。

| 値の条件 | 型を限定しない（`json_type`・値・件数） | `json_type='integer'` 併用 |
|---|---|---|
| `IN (1,0)` | `false`/0 が6件、`integer`/0 が6件、`integer`/1 が6件、`true`/1 が6件。計 **24件** | 0 が6件、1 が6件。計 **12件** |
| `=42` | `integer`/42 が6件、`real`/42.0 が6件。計 **12件** | 42 が **6件** |

- 解除監査は **38件**。内訳は `confirmation_required` 1、`permission_denied` 24、`validation_failed` 12、`success` 1。登録1件を含む監査全体は39件だった。
- 主体別では、エージェント・サービスが各型で `permission_denied`、人間（`user:writer`）が `validation_failed` だった。`row_ref` が付くのは `Saved-A` の正規プレビュー・確定の2件だけだった。
- これらは `PLUGIN_AUDIT_BOOL_INT.md` の表、本文の件数、`PLUGIN_ROW_AUDIT.md` の注意書き（24件・12件、`=42` は12件・6件）と一致する。
- 新規シナリオは起点ビルド（`checker28/build`）でも成功した。製品が変わっていないという主張と整合する。

### 独自プローブ（`probe29.py`）

実装者の補助関数のうち `Harness`・`request`・`view`・`stage`・`declaration` だけを土台に、独自のプローブを書いた。

- **準備**：登録 `Keep` と隔離行 `Saved-D` を用意し、人間が参照でプレビューして確認トークンを取得した。
- **入力**：12通りの `plugin_id` それぞれについて、3主体×（プレビュー・トークン付き確定）の **72要求** を実 stdio で送った。
  - 指示書の値：`true`、`false`、整数 `1`、`0`
  - 対照：整数 `42`、浮動小数 `42.0`
  - 追加の値：浮動小数 `1.0`・`0.0`、文字列 `"1"`・`"0"`、配列 `[true]`、整数 `-1`

要求ごとに次の項目を照合した。

- 監査がちょうど1行増えること
- 応答コードと `details`
  - エージェント・サービスは `{}`
  - 人間は `invalid_arguments`、または文字列の場合 `not_found` で `{"plugin_id":"1"}` などになること
- `status`、`ok=false`、`confirmed=false`
- `plugin_id` の値（bool／int／float を再帰的に区別）
- SQLite の `json_type`
- `row_ref` キーがないこと
- 引数の SHA-256
- トークンが本文にないこと

**730項目すべて成功**し、通信は0回だった。72要求の間、保存行の全列と保存型は変わらなかった。その後、最初のトークンで `Saved-D` を解除でき、監査は `confirmed=true` だった。同じプローブを起点ビルドで実行しても、730項目すべて成功した。

同じ登録簿での実測：

| 検索 | 実測 |
|---|---|
| `IN (1,0)`、型・値別 | `false`/0 6、`integer`/0 6、`integer`/1 6、`real`/0.0 6、`real`/1.0 6、`true`/1 6、計36件 |
| `IN (1,0)` ＋ `json_type='integer'` | 0 が6件、1 が6件 |
| `=42`、型・値別 | `integer`/42 6、`real`/42.0 6 |
| `=42` ＋ `json_type='integer'` | 42 が6件 |
| `json_type IN ('true','false')` | `true` 6、`false` 6 |

数値条件は、真偽値に加えて整数値の浮動小数 `1.0`・`0.0` にもヒットする。一方、文字列 `"1"`・`"0"` にはヒットしなかった。整数を数えるには `json_type='integer'` の併用が要るという、文書の一般化した注意を裏付ける結果である。

### 検証力（変異、チェッカーが独自に作成）

展開ツリーを、変異ごとに別ディレクトリ `mut-m{1,2,3}` へ複製した。`store.rs` の `audit` で引数の `plugin_id` を取り出した直後に1か所だけ変換を挿入し、**変異ごとに別のビルド先**でビルドした（第27バッチ留意3）。

office-mcp の SHA-256 は次の4つで、すべて異なることを確認してから実行した。

- 最終 `b8c3c57c…`
- M1 `193ecd09…`
- M2 `c30d9732…`
- M3 `bc2ec878…`

| 変異 | 内容 | 新規 `audit_bool_int_ids` | 既存の監査8件（readable・unreadable・denied・numeric・non_string・combined・negative・empty） | 独自プローブ |
|---|---|---|---|---|
| M1 | `false` を整数 `0` として記録する | **失敗**（`plugin_id` 照合、`0`） | 8件とも成功 | **失敗**（15項目、`IN (1,0)` 集計・真偽値集計を含む） |
| M2 | 整数 `1`／`0` を `true`／`false` として記録する | **失敗**（`plugin_id` 照合、`true`） | 8件とも成功 | **失敗**（27項目、整数限定が空） |
| M3 | 整数 `0` を `null` として記録する | **失敗**（`plugin_id` 照合、`null`） | 8件とも成功 | **失敗**（14項目） |

3変異とも、既存の試験では検出できず、新規シナリオだけが検出した。新規試験は検証力を実際に増やしている。新規シナリオでは要求ごとの照合が先に失敗するため、後段の SQL 集計の検証まで進まない。ただし独自プローブでは、3変異とも SQL 集計（`IN (1,0)` の型別・整数限定）の差でも検出できることを確認した。

## 文書の読み取り

- **`PLUGIN_ROW_AUDIT.md`**
  - 対応表は、整数 `0`・`1`・`42` の行と、浮動小数・真偽値 `true`・`false`・配列・オブジェクトの行に整理された。
  - 太字の注意は一般化された。真偽値が `1`・`0` として返ること、`42.0` が `42` に一致すること、整数限定には `json_type='integer'` を併用することが書かれている。
  - 実測（24件→12件、12件→6件）と第28バッチの18件→6件を併記しており、本判定の再測と一致する。
  - リンク先の `PLUGIN_AUDIT_BOOL_INT.md#数値条件とjson型` と `PLUGIN_AUDIT_ID_TYPES.md#整数42を数える` は実在する見出しである。
- **`PLUGIN_AUDIT_BOOL_INT.md`**　次の内容がそろっている。
  - 主体別の応答と監査件数の表
  - 38件・39件の内訳
  - 2本の SQL と実測値
  - 回帰と固定出力
  - 再実行手順
  - サービス単独実行の手順（`TMPDIR` を /tank 上に置く、`df -PT` と `tempfile.gettempdir()` で確認）

  18秒の締切予算（`test_composite.py` の `timedelta(seconds=18)`）と、第26バッチ留意2の5秒（`finalize_stdio.py` の `max(5, 4 * warm_entry)`）は、別の場面として区別して記載されている。どちらもソースの該当箇所と一致する。再実行手順の Python 断片は、本判定でもそのまま動いた。サービスの所要秒数だけは実行ごとに異なる（実装者は unittest 811.751秒、本判定は672.207秒）。
- **`WORKLOG.md`**　第29バッチの節（自己検証・引き継ぎ・GitHub 反映）がある。
  - 引き継ぎには、指示書が列挙した従来分がすべて含まれる：TSA・L2、D-011・D-014・D-015、L1、動的コードロード、CRDT、PostgresSaver、N2・N3、第20バッチ留意3件、第22バッチ留意3、第26バッチ留意2・3、第27バッチ留意3、第28バッチ留意3。
  - サービス単独実行の手順も記載されている。
  - 製品試験の初回終了コード143と、共有 `/tmp` のクォータ超過の経緯も正直に記録されている。
  - 独立判定の結果を先取りした記述はない。

## 指摘・留意（判定を変えないもの）

1. **浮動小数 `1.0`・`0.0` も `IN (1,0)` にヒットする**　独自プローブで各6件を確認した。文書の注意は「`42.0` も `42` に一致する」と一般化して書いており、正しい条件（`json_type='integer'` 併用）で除外される。そのため記載の誤りではない。追記するなら、例として `1.0`・`0.0` を挙げる程度で足りる。文字列 `"1"`・`"0"` は `IN (1,0)` にヒットしなかった。
2. **サービス回帰の手順**　固定された手順（単独実行、`TMPDIR` は /tank 上）で、1回目で39件全件成功した。第28バッチで観測した環境起因の失敗は再発していない。製品試験は、サービス回帰とは別の時間帯に実行した。ただしその間、マシン全体の load average は 9〜11 だった（共有マシン、8コア）。製品の締切場面（第26バッチ留意2）も成功した。
3. **製品試験の一時ディレクトリ**　実装者は、共有 `/tmp` での製品試験のクォータ超過（OSエラー122）を記録している。本判定では、最初から製品用 `TMPDIR` も /tank 上に置いた。判定開始時点で、`/tmp`（tmpfs 31 GB）の使用率は80%だった。後続のチェッカーにも、製品試験の `TMPDIR` を /tank 上に置くことを勧める。
4. **要求者の入力の記録**（第28バッチ留意3の継続）　本バッチの入力はスカラー値だけで、新たな懸念はない。
5. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker29/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe29.py` | `ce59c9d6c5bd1cf68bd56ebc7f8663f8fe69c3509b700354763ed00e8594f755` | 12入力×6要求の監査照合、`IN (1,0)`／`=42` の型別・整数限定集計、真偽値集計、正規解除 |
| `probe/compare29.py` | `5d901fb0085bbe9fffb2ffb2c02d429c627a487b21f2f9d01ff35e877d0ae47e` | 起点と最終の実 stdio 6応答を `id` 順で全バイト比較 |
| `m1.diff` | `c0fe331fd6dd4b1ec2357d86abf69fabe61f4ff7c729f66b54fe02572e1df579` | 変異 M1 |
| `m2.diff` | `654f54dd5dde3477780b7a842baf5d3ae5737de3d7cc7c613be674b380643cc2` | 変異 M2 |
| `m3.diff` | `dfbc18ff982802becaaccba2e4cdb0eb15b865aca377c20107534cb9323b4167` | 変異 M3 |

ログと DB は次のとおり。

- **製品・ビルド**：`fetch.log`・`build.log`・`clippy.log`・`fmt.out`・`test.log`・`test.time`・`product.trace`・`registry.json`
- **独自プローブ・比較**：`probe29.log`・`probe29-base.log`・`probe29.trace`・`compare{1,2,3}.log`・`compare{1,2,3}.trace`
- **DB**：プローブの `keep/probe29.sqlite3`、再実行手順の `dbs/ids/`
- **変異**：`m{1,2,3}.build.log`、`m{1,2,3}-<シナリオ>.log`、`probe29-m{1,2,3}.log`
- **サービス**：`service.log`・`service.trace`・`service.time`
