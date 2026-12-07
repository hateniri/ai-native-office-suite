# 第70Rバッチ 独立判定（D-013チェッカー）— Claude 判定

## 判定

**OK**

第70バッチの NG 根拠（旧 .jslide の embed 5形が開けない）は解消された。指示ファイル `target/batch70r/REVIEW_INSTRUCTIONS.md` の検証項目4件はすべて判定側の実測で満たされた。末尾の留意は判定を変えない。

## 判定対象と方法

- **判定対象：** main の `e94a5c55681d3925f76b279c29225c9430967042`（Record publication of the batch 70R legacy embed fix）。範囲は次の3件。
  - 起点：第70バッチ判定記録（NG）`be60e34`
  - 指示書 `b786ef6`
  - 実装 `2c8539f`（Preserve non-asset embeds in legacy JSlide files）。反映記録は `e94a5c5`
- **作業クローン：** GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker70r` に新規クローンした。判定開始時（2026-12-07T19:56Z）の `git ls-remote`・fetch 後の `origin/main`・作業クローンの HEAD は、どれも `e94a5c5…` で、追跡差分は0件だった。
- **環境：** cargo はすべて `TMPDIR=/tank/userdata/codex-tmp`、`--locked --offline` で実行した。ビルド出力先は判定側専用の `/tank/userdata/codex-tmp/checker70r-claude/`。そこへ判定側が以前の判定で使ったキャッシュを複製して流用した。実装者のビルド出力は使っていない。
- **比較用の旧版：** 同じクローンの worktree として、起点 `b5b0595`（第69バッチ判定 OK）と第70バッチ `a50e352` を作った。それぞれの `office-inspect`・`office-web` を、別々の出力先でデバッグビルドした。
- **実装者の記録の扱い：** `target/batch70r/` の JSON とログは照合の相手として読むだけにとどめた。試験原稿も判定側で独自に生成した（下記）。実装者の資産から借りたのはブラウザー試験の `playwright-core` の置き場所（`NODE_PATH`）だけで、ツールとして使った。

## 検証項目1：旧 embed 5形が開け、往復で壊れない — 満たす

### 判定側の試験原稿

`tests/fixtures/proposal.jslide` を元に、判定側のスクリプト（`tools/make_legacy.py`）で6ファイルを生成した。実装者の `tests/fixtures/legacy/embeds.jslide` は使っていない。

- **個別の5ファイル：** スライド本文の段落の後ろに、embed を1つずつ置いた。
  - `path`：`{"source":"other.jmd"}`
  - `sheet-table`：`{"source":"data/集計.jsheet","view":"table"}`
  - `url`：`{"source":"https://example.test/a.png"}`
  - `caption-only`：`{"caption":"x"}`
  - `no-attrs`：attrs なし
- **`combined`：** 5形を3か所に入れた計15個。置き場所は次のとおり。
  - スライド本文
  - 発表者ノート（`notes_blocks`）。旧キャプションの `content` と、未知の属性 `x-legacy` も付けた
  - callout の子として入れ子
- キーの順は、起点の書き出しと同じ正規順（`id`, `type`, `attrs`）にした。旧版で保存された実ファイルに近い形である。

### 結果（`log/legacy-roundtrip.log`、出荷用 release の `office-inspect`・`office-web` で実測）

| ファイル | 起点 b5b0595 | 第70 a50e352 | 第70R e94a5c5 | 無編集保存 | 隣接段落の編集後 | 再オープン・再保存 | 保存後の inspect |
|---|---|---|---|---|---|---|---|
| path | 開ける | 開けない（`"other.jmd" does not match "^assets/…"`） | 開ける | バイト一致 | 値は一致 | 成功・バイト一致 | 開ける |
| sheet-table | 開ける | 開けない（同上） | 開ける | バイト一致 | 値は一致 | 成功・バイト一致 | 開ける |
| url | 開ける | 開けない（同上） | 開ける | バイト一致 | 値は一致 | 成功・バイト一致 | 開ける |
| caption-only | 開ける | 開けない（`"source" is a required property`） | 開ける | バイト一致 | 値は一致 | 成功・バイト一致 | 開ける |
| no-attrs | 開ける | 開けない（`"attrs" is a required property`） | 開ける | バイト一致 | **バイト一致** | 成功・バイト一致 | 開ける |
| combined（15個） | 開ける | 開けない | 開ける | バイト一致 | 値は一致 | 成功・バイト一致 | 開ける |

- 「値は一致」とは、編集した段落の文字を除き、ファイル全体の JSON の値が入力と一致したことを指す（`log/values.log`）。入れ子の callout、ノート、旧 `content`、未知属性もすべて含む。
- 埋め込みの中の数値表記（`2.50`、`1e3`、`12345678901234567890`、`-0`、`é`）は、隣を編集した後も起点と同じ表記で書き戻された。
- a50e352 は5形をすべて拒否した。判定側の原稿は第70バッチの欠陥を再現できている（負の対照）。
- `office-web` の画面表示は、Chrome 試験で確かめた（下記）。

### 実装の確認（コード読み）

- `crates/office-core/src/json.rs`：`is_opaque_embed` は「attrs が `assetEmbedAttrs` に合わない（attrs が無い場合も含む）」ときに真を返す。
- 読み込み用の構造検証器も同じ規則で組まれている。ブロックの `if` は「既知の種別で、embed でないかアセット embed である」ときだけ真になり、それ以外は `else: true` で不透明として通す。
- デコーダー（`model/block.rs`）と検証器の判定は一致している。
- 不透明ブロックも ID の検査を受け続ける。`only_asset_embeds_require_known_block_content` で確かめられており、不正な ID はエラーになる。
- アセット参照の収集（`package/references.rs`）は `Block::Known` だけを辿る。このため不透明な embed の `source`（例：`../outside.png`）がパスとして解決されることは無い。実装者は従来の「`../outside.png` を読み込みで拒否」する試験を、保持の試験に置き換えた。これは今回の契約どおりで、安全性も後退していない。

### 製品試験とブラウザー試験

- `legacy_slide_embeds_survive_save_and_neighboring_paragraph_edit`、`only_asset_embeds_require_known_block_content`、`reads_each_fixture_with_its_canonical_digest`（`legacy/embeds.jslide` を追加）が成功した。いずれも release の全件実行の中で確認した。
- `node --test crates/office-web/tests/legacy-blocks.cjs` は、判定側の `office-web` と Chrome（`/opt/google/chrome/chrome`）で3件成功、失敗0（`log/browser.log`）だった。
  - 新規の1件：5つの embed が閲覧・編集の両表示で「原文を保持 · embed」になる。無編集保存と隣接編集後の保存はバイト一致する。参照先への通信は0件。
  - 既存の2件：第70バッチで覆っていた4形（旧段組み・範囲参照・未知属性付きアセット等）も引き続き保持される。

## 検証項目2：回帰 — 満たす（判定側の全量再実行、対象 `e94a5c5`）

| 対象 | 結果 | 時刻（UTC） |
|---|---|---|
| 製品 `cargo fmt --all --check` | 終了0、出力0バイト | 20:09:03–20:09:19 |
| 製品 `cargo build --release --workspace --bins` | 終了0 | 20:09:19–20:17:03 |
| 製品 clippy（`--workspace --all-targets -D warnings`） | 終了0、warning・error 0 | 20:17:10–20:23:20 |
| 製品 `RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast` | 成功 **259**・失敗0・無視0・measured 0・filtered 0 | 20:23:20–21:02:51 |
| 製品 `-- --list` | `: test` が259件。第70バッチ判定の一覧（257件）と照合し、欠落0、追加は新規2件だけ | 21:02:51–21:03:25 |
| Web HTTP スモーク | 終了0。3形式とも無編集保存がバイト一致 | 21:03:25–21:04:04 |
| サービス（判定側でビルドした出荷用 `office-mcp`・`office-inspect`） | `Ran 39 tests` / `OK`。3本の SHA-256 は試験前後で一致 | 21:04:04–21:22:54 |
| 共同編集 fmt / test / clippy | 出力0 ／ 成功 **79**・失敗0・無視0 ／ 警告0 | 21:22:56–21:29:35 |
| デスクトップ fmt | 出力0 | 21:29:35 |
| デスクトップ GUI 有効 test / clippy | 成功 **6**・失敗0・無視0 ／ 警告0 | 21:29:36–21:33:15 |
| デスクトップ GUI 無効 test / clippy | 成功 **6**・失敗0・無視0 ／ 警告0 | 21:33:15–21:33:52 |

期待値（製品259・デスクトップ6×2・サービス39・共同編集79、失敗・無視0、fmt 0、clippy 0）とすべて一致した。

## 検証項目3：公開スキーマが第70バッチ時点から不変 — 満たす

- `git diff a50e352 e94a5c5 -- docs/schemas` は0行で、`be60e34` からも差分は無い。
- 判定側で、公開スキーマ `office-file.json` と `document-acl.json` を Python `jsonschema` 4.25.1 の `Draft202012Validator`（FormatChecker 有効、`check_schema` 通過）に直接渡した。13ケースをスライド本文とノートの2配置で調べ、計26件すべてが期待どおりだった（`log/schema.log`、FAILS 0）。
  - **受理：** アセット参照、アセット参照＋caption、paragraph
  - **拒否：** `columns`、embed の `sheet`＋range、他ファイルのパス、`data/集計.jsheet`＋table、URL、caption のみ、attrs なし、`../outside.png`、アセット＋`x-plugin:style`、callout 内の embed:sheet
- `document-acl.json` の `inherit` は `{"const": true}` のままである。
- つまり、正規の書き出し形は厳格なままで、読み込みだけが寛容になった。読み込み側の分離は `json.rs` の内部だけで行われている。

## 検証項目4：差分の範囲 — 満たす

`git diff --name-only be60e34 e94a5c5` の結果は次の7件。

- `docs/BATCH70R_INSTRUCTIONS.md`（指示書）
- `crates/office-core/src/json.rs`（本番コードの唯一の変更。検証器の方針）
- `crates/office-core/tests/codec.rs`、`crates/office-inspect/tests/inspect.rs`、`crates/office-web/tests/legacy-blocks.cjs`（試験）
- `tests/fixtures/legacy/embeds.jslide`（試験原稿）
- `WORKLOG.md`（記録）

公開スキーマ、仕様本文（FORMAT_SPEC・REQUIREMENTS・AUTH_SPEC・COLLAB_SPEC）、`DECISIONS.md` は変わっていない。指示書の「読み込みと書き出しの分離の明記」「仕様本文を変えずに NG 根拠2へ対応した旨」「要確認（プラグイン種別・`x-` 属性とスキーマの食い違い）の残置」は、いずれも WORKLOG の第70R節に書かれている。

## 留意（判定は変えない）

1. **隣を編集すると、不透明 embed のキー順が変わる。**
   - 正規順（`id`, `type`, `attrs`）で書かれた旧 embed は、隣の段落を編集して保存すると、キーがアルファベット順（`attrs`, `id`, `type`）で書き戻される。値はすべて保たれ、無編集保存は全バイト一致する。
   - この挙動は今回の変更が持ち込んだものではない。判定側の実測（`log/keyorder.log`）では次のとおりだった。
     - 起点 b5b0595 でも、未知のブロック（`plugin.keiri.summary`）は同じ並べ替えを受けていた。
     - 第70バッチ a50e352 でも、不透明扱いの4形（`sheet` 等、未知属性付きアセット）は同じだった。
     - 第70Rは、この既存の不透明ブロックの直列化を5形にも適用しただけである。
   - 一方で、5形は起点では既知ブロックとして正規順のまま書き戻されていた。起点で保存された実ファイルでは、第70R以降の最初の隣接編集で、その embed 行に「キー順だけの差分」が出る。
   - 実装者の試験原稿 `legacy/embeds.jslide` は、元からアルファベット順で書かれている。このため実装者の「隣接編集後もバイト一致」という試験と WORKLOG の記述は、この差を検出しない。
   - FORMAT_SPEC 1.6（元の位置・元の内容で復元）は値の面で満たされている。ただし 0.3・4.2 の「決定的な直列化、キー順は定義順」と、不透明ブロックのキー順の関係は仕様に書かれていない。監督側で確認してほしい。
2. **公開スキーマと FORMAT_SPEC の食い違い（第70判定の留意）は WORKLOG の要確認に残されている。** 本判定では扱っていない。
3. **判定中に main が進んだ。** 記録の直前（2026-12-07T21:3xZ）に fetch すると、origin/main は `63f0b2b` だった。間に別の判定者の第70R判定記録 `7588dbb`（`docs/REVIEW_BATCH70R.md`）と、第71バッチの3コミット（公開スキーマの変更を含む）が入っていた。本判定の対象は `e94a5c5` のままで、それ以降のコミットは見ていない。既存の記録を上書きしないよう、本判定は監督側の了承を得て `docs/REVIEW_BATCH70R_CLAUDE.md` として記録した。

## 判定側の記録の所在

`/tank/userdata/codex-tmp/checker70r-claude/` に置いた。

- `log/steps`：各段の開始・終了 UTC と終了コード
- `log/*.log`：各実行の出力
- `log/shipped.sha256`、`log/shipped.after`：出荷用実行ファイルの SHA-256 と、試験後の照合
- `legacy/`：判定側の試験原稿
- `tools/`：判定側のスクリプト（`make_legacy.py`、`roundtrip.py`、`keyorder.py`、`values.py`、`schema.py`）
