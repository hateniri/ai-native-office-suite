# 第70バッチ 独立判定（D-013チェッカー）

## 判定

**NG**

判定対象は main の `a50e352d7fbd3d9a08da08531d16543425e73b12`（Record publication of batch 70 schema and Web changes）。範囲は次のとおり。

- 起点：第69バッチ判定記録 `b5b059544e5993392532dd126bb3726fa13ddf82`
- 指示書 `2d1d4a29c73e66246ce9c79c679db53a19c308ce`（docs/BATCH70_INSTRUCTIONS.md のみ）
- 実装 `6ff58597f0855e2c677fe6753fb23fb5775fd6db`（Align schemas and Web rendering with D-039 for batch 70）
- 反映記録 `a50e352d7fbd3d9a08da08531d16543425e73b12`（WORKLOG.md のみ）

判定は [第70バッチ指示書](BATCH70_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。実装者の記録（`target/batch70/` の JSON・ログ、`push-verification.json` を含む）は照合の相手として読んだだけで、判定の根拠にはしていない。

NG の理由は1件（下記「NG の根拠」）。受け入れ条件 (3) の「旧形式のファイルを開いてもデータが往復で壊れない」が JSON 形式（.jslide）で成り立っていない。起点の版で開けた旧形式の `embed` のうち5種類が、本バッチの版では**開けなくなった**。この5種類は、本バッチのコアが旧形式として列挙した形（`sheet` キー、裸の ULID の `source`、`range` の `view`）に当たらない。その中には、現行の FORMAT_SPEC 2.3 が今も許している「`source` = 他ファイルのパス」が含まれる。それ以外の条件（スキーマ、Web の描画、索引・台帳、回帰の件数）は判定側の実測で満たされていた。

結果の要約:

| 受け入れ条件 | 結果 |
|---|---|
| (1) office-file.json が `columns` を拒否し、`embed` はアセット参照の形だけを受理 | 満たす（Python `jsonschema` 4.25.1 で 30ケース×2配置、全件が期待どおり） |
| (2) document-acl.json の `inherit` が `true` 以外を拒否 | 満たす（6ケース全件が期待どおり） |
| (3) Web UI が `columns`・シート範囲ライブ埋め込みを描画せず、旧形式ファイルを開いても往復で壊れない | **満たさない**：描画しない点と、実装者が試験した旧形式の保持は再現できた。一方、起点で開けた旧 .jslide の `embed` 5形が開けない |
| (4) 索引に CUT_LIST.md、行数一致、D-031/D-038 間の空行 | 満たす |
| (5) 回帰（製品257・デスクトップ6×2・サービス39・共同編集79、失敗・無視0、fmt0、clippy0） | 満たす（判定側が全量を再実行） |

## 判定の方法

- **作業環境：** GitHub の main を `target/checker70/repo` に新しくクローンした（HEAD `a50e352`、追跡差分0件）。判定の開始時と終了前に `git ls-remote origin refs/heads/main` を確認し、どちらも `a50e352d7fbd…` で、判定中に main は進んでいない。実装者の作業クローンには触れていない。
- **一時領域：** `TMPDIR=/tank/userdata/codex-tmp`。
- **再実行の条件：** `CARGO_HOME=target/checker62/cargo`、`--locked --offline`、`CARGO_NET_OFFLINE=true`。ビルド出力の流用は無い。出力先は新しく作った `target/checker70/target-{product,collab,desktop,old}`。ログと終了コードは `target/checker70/log/`。
- **比較用の旧版：** 同じクローンから起点 `b5b0595` の worktree（`target/checker70/old-repo`）を作り、`office-inspect` をデバッグビルドした（`target-old/debug/office-inspect`）。
- **デスクトップ：** 判定クローンが外側の作業ツリーの `target/` 下にあり、`crates/office-desktop` の cargo が外側の `Cargo.toml` を workspace と誤認して失敗した（rc=101、`log/desk-failed-in-tree/`。第68・69バッチ判定の留意5と同じ事象）。同じ `a50e352` を作業ツリーの外（`/tank/userdata/codex-tmp/checker70-desktop`）に新しくクローンし、そこでデスクトップの fmt・試験・Clippy を実行した。

## NG の根拠：旧形式の JSON ファイルが開けなくなった

本バッチは `crates/office-core/src/json.rs` で、公開スキーマから読み込み用の検証器を作るように変えた。旧 `embed` を「不透明（原文のまま保持）」として通すのは、次の4形のどれかに当たるときだけである。

- `sheet` キーがある
- `source` が裸の ULID
- `view` が `range` または `range:…`
- `source` が現行のアセットパスで、未知の属性が加わっている

それ以外の `embed` は既知ブロックとして扱われ、`assetEmbedAttrs`（`source` 必須、`assets/<ULID>.<拡張子>` だけ、追加属性なし）で検証される。合わない `embed` があると、ファイル全体が構造検証エラーになって開けない。

判定側で `tests/fixtures/proposal.jslide` に `embed` ブロックを1つ足したファイルを作り（`target/checker70/legacy/`）、起点版と今回の版の `office-inspect` で開いた（`log/legacy-inspect.log`）。

| 追加した `embed` の attrs | 起点 `b5b0595` | 今回 `a50e352` |
|---|---|---|
| `{"source":"other.jmd"}`（他ファイルのパス） | 開ける | **開けない**：`/…/attrs/source: "other.jmd" does not match "^assets/…"` |
| `{"source":"data/集計.jsheet","view":"table"}` | 開ける | **開けない**（同上） |
| `{"source":"https://example.test/a.png"}` | 開ける | **開けない**（同上） |
| `{"caption":"x"}`（`source` なし） | 開ける | **開けない**：`"source" is a required property` |
| attrs なし | 開ける | **開けない**：`"attrs" is a required property` |
| `{"sheet":U,"view":"range:…"}` / `{"source":U,"view":"range:…"}` | 開ける | 開ける（不透明として保持） |
| アセットパス／アセットパス＋`x-plugin:style` | 開ける | 開ける |
| ブロック種別 `columns`／`plugin.keiri.summary` | 開ける | 開ける |

`office-web` も同じ理由で起動しない（`office-web legacy/embed-path-plain.jslide 0` → rc=1、`"other.jmd" does not match …`）。どのアプリでも、このファイルの他の内容を読むことも、保存し直すこともできない。

これを NG とする理由:

1. **受け入れ条件 (3) と指示書の「データを壊さないこと」に反する。** 起点で開けて保存し直せた旧形式のファイルが、本バッチ以降は開けない。ファイルのバイト自体は残るが、利用者から見ると、本バッチの更新で文書が使えなくなる。
2. **現行仕様の範囲内の入力である。** FORMAT_SPEC 2.3 は第69バッチ反映後の今も「embed（attrs: source = 他ファイルのIDまたはパス、view = 表示形式）。アセットの参照に使える」と書いている。2.1 では attrs は必須ではない。実装者も WORKLOG の「要確認」でこの記載に触れているが、そこで扱ったのは公開スキーマの書き方だけである。既存ファイルが開けなくなることには触れていない。
3. **FORMAT_SPEC 1.6・8.3 の読み手の規定に反する。** 1.6 は、知らない要素を保持することを読み手に求める。8.3 は、未知項目を保持して通すことと、壊れた参照はプレースホルダにして「問題あり」として開くことを定める。D-039 で対象外になったのは「シート範囲のライブ埋め込み」であり、それ以外の旧 `embed` は読めなくしてよいことにはならない。
4. **実装者の試験はこの穴を覆っていない。** `legacy-blocks.cjs` と `asset_reference_with_extension_attrs_survives_an_adjacent_edit` が使う旧形式は、いずれも上の4形の範囲内だけである。

なお .jmd では、同じ5形（`{{embed:source=other.jmd}}` など）を開いても、見出しを編集して保存しても、embed 行は元のまま残った（`log/web-save-jmd.log`）。.jmd は本文のブロックを構造検証にかけていないためである。起点の版は `source` を `sheet` に書き換えていたので、.jmd についてはむしろ改善している。不具合は JSON 形式に限られる。

**直し方の案（判定側の提案）：** 読み込み用の検証器は、旧形を列挙するのでなく、「`assetEmbedAttrs` に合わない `embed` はすべて不透明として保持する」と判定する。たとえば `is_opaque_embed` を「attrs がアセット参照のスキーマに合わない」にする。あわせて、上の表の5形を開けることと往復で保持されることを試験に加える。公開スキーマ（正規の書き出しの形）は今の形のままでよい。

## 受け入れ条件ごとの確認

### 1. office-file.json（実物での検証）

`target/checker70/tools/schema_check.py` は、公開された `docs/schemas/office-file.json` と `document-acl.json` を Python `jsonschema` 4.25.1 の `Draft202012Validator`（`FormatChecker` あり、`check_schema` も通過）でそのまま読む。各ケースのブロックを `proposal.jslide` のスライド本文と発表者ノートの2か所に置き、判定した（`log/schema-check.log`、FAILS 0）。

- **受理：** アセットパス `assets/<ULID>.png`、`caption` 付き、`.tar.gz`、paragraph、heading。
- **拒否：** `columns`（attrs あり／なし、quote の子として入れ子にした場合も）。`embed` では次をすべて拒否した。`sheet` のみ、`sheet`＋range、裸の ULID、ULID＋range、アセット＋`view=range`、アセット＋`view=slide`、アセット＋`sheet`、URL、絶対パス、`..`、クエリ付き、末尾改行、小文字の ULID、拡張子なし、attrs なし、attrs が null、caption が数値。callout の子として入れ子にした `embed:sheet` も拒否した。
- **既存の fixture：** JSON 形式の6件（invoice.jsheet、proposal.jslide、forms/ 4件）は今も検証を通る。
- **起点との比較：** 同じスクリプトを起点のスキーマに当てると、`columns`・`embed:sheet`・`inherit=false` を受理した。今回はこれらが拒否に変わったことを確認した。

製品側の試験 `published_block_schema_accepts_only_current_embed_shapes` も成功した（下記5）。

### 2. document-acl.json

`inherit` は `{"const": true}` になった。`true` だけが受理され、`false`、`1`、`"true"`、`null`、欠落はすべて拒否された。製品側の試験 `published_acl_schema_requires_true_inheritance` も成功した。

### 3. Web UI

- **描画分岐：** `app.ts` から `case "columns"` が消えた。`embed` は、`source` がアセットパスで、キーが `source` と `caption` だけのときに限り「埋め込み」として描く。それ以外は `default`（`details`「原文を保持 · 種別」）に送る。`image` の表示名の候補順（`caption`・`alt`・`view`・`source`）は起点と同じだった。
- **配信用 JS：** TypeScript 5.9.3（npm キャッシュからオフラインで導入）で `tsc -p crates/office-web/ui --outDir` を実行した。再生成した `app.js`・`dom.js`・`sheets.js` は、同梱のものと3件ともバイト一致した。
- **ブラウザー試験：** `node --test crates/office-web/tests/legacy-blocks.cjs` を、判定側でビルドした `office-web` と Chrome（`/opt/google/chrome/chrome`）、playwright-core 1.56.1 で実行した。2件成功、失敗0（`log/web-legacy.log`、所要56.8秒）。JMD・JSlide の両方で次を確認した。旧段組み・旧範囲参照・未知ブロックはプレースホルダになり、子の段落や範囲キャプションは描画されない。無編集の保存はバイト一致する。隣を編集した後も、他のブロックは変わらない。シート取得の要求は0件。
- **不足：** 上記「NG の根拠」のとおり、この試験が覆う旧形式の外では .jslide が開けない。

### 4. 索引と台帳

- `wc -l` の実測：REQUIREMENTS 176、FORMAT_SPEC 542、MCP_SPEC 254、WORKFLOW_SPEC 259、AUTH_SPEC 174、SIGNING_SPEC 188、COLLAB_SPEC 118、CUT_LIST 28。いずれも docs/README.md の索引の表記と一致した。CUT_LIST.md はリンク付きで索引に載っている。
- `DECISIONS.md` は起点の 44,953 B から 44,954 B になった。`diff` の結果は「314a315 に空行1行を追加」だけで、文面の変更は無い。D-038 の見出しの直前が空行になった。
- **仕様本文：** FORMAT_SPEC・REQUIREMENTS・AUTH_SPEC・COLLAB_SPEC の起点との差分は0行（範囲外の条件を守っている）。

### 5. 回帰（判定側の再実行、対象 HEAD `a50e352`）

| 対象 | 結果 | 時刻（UTC） |
|---|---|---|
| 製品 `cargo fmt --all --check` | 終了0、出力0 | 17:08:55 |
| 製品 `cargo build --release --workspace --bins` | 終了0 | 〜17:23 |
| 製品 `RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast` | 終了0。20結果行の合計：成功**257**・失敗0・無視0・measured 0・filtered 0。新規3件（`asset_reference_with_extension_attrs_survives_an_adjacent_edit`、`published_acl_schema_requires_true_inheritance`、`published_block_schema_accepts_only_current_embed_shapes`）を含む | 17:23:23–18:02:19 |
| 製品 `cargo test … -- --list` | 終了0、`: test` が257件（実行件数と一致） | 18:02–18:04 |
| 製品 `cargo clippy --workspace --all-targets -D warnings` | 終了0、warning・error 行0 | 18:04–18:06 |
| Web HTTP スモーク `smoke.py` | 終了0 | 18:06–18:12 |
| サービス（判定側でビルドした出荷用 `office-mcp`・`office-inspect`） | `Ran 39 tests in 1008.718s` / `OK`。2本の SHA-256 は試験前後で一致 | 18:12:06–18:31:16 |
| デスクトップ fmt（外部クローン、`cargo fmt --manifest-path`） | 終了0、出力0 | 17:21:03 |
| デスクトップ GUI 有効 test / clippy | 成功**6**・失敗0・無視0 ／ 警告0 | 17:21:03–17:32:00 |
| デスクトップ GUI 無効 test / clippy | 成功**6**・失敗0・無視0 ／ 警告0 | 17:32:00–17:32:43 |
| 共同編集 fmt / test / clippy | 終了0 ／ 10結果行の合計 成功**79**・失敗0・無視0 ／ 警告0 | 17:08:55–17:20:37 |
| Chrome 互換試験（製品件数とは別） | 2成功・失敗0 | 〜17:28:14 |

実装者の記録（製品257、デスクトップ6×2、サービス39、共同編集79、Chrome 2）とすべて一致した。サービスは判定側では TMPDIR を `/tank/userdata/codex-tmp` に置いたまま1回で `OK` になり、実装者の記録にある180秒のタイムアウトは起きなかった。

### 差分の範囲

起点から対象 HEAD までの変更は24ファイル（指示書1件、実装・試験・記録23件）。`git diff --check` は終了0。WORKLOG.md は +137/−0（追記のみ）。`tests/fixtures/` の旧表記は週報の2件だけで、判定側の grep でも ZIP（package/image.jmd）を含めて他に無かった。週報 fixture の新しい SHA-256 `c7a21cc7…d2f435` は、試験に固定された期待値と一致した。他の試験ファイル（inspect、MCP、Web、デスクトップ、サービス）の変更は期待ハッシュの差し替えだけだった。

## 留意（NG 理由とは別に、直すときに併せて検討するとよいこと）

1. **公開スキーマが拡張ブロックと拡張属性を拒否するようになった。** `$defs/block` に `else: false` が入ったため、FORMAT_SPEC 1.7 が認めるプラグイン種別（例 `plugin.keiri.summary`、`x-…`）のブロックが、公開スキーマでは不正になった。起点では受理していた。`assetEmbedAttrs` の `additionalProperties: false` も、`embed` に付けた `x-plugin:…` 属性を拒否する。指示書は「スキーマは既知種別の列挙」と述べているので、それ自体は指示の範囲内と読める。ただ FORMAT_SPEC 8.1（「未知項目で検証を落とさない（1.6 と対）」）・8.3（構造検証で未知項目は保持して通す）と食い違う。実際、コアは公開スキーマをそのまま使えず、読み込み用に書き換えて使っている。WORKLOG の「要確認」は 2.3 の食い違いにしか触れていないので、1.7・8.1・8.3 との関係も要確認として記録し、監督側の判断を仰ぐのがよい。
2. **コアの本番コードを変えている。** `json.rs`・`parse.rs`・`render.rs`・`model/block.rs` の4件。指示書が認める「検証コードの最小限の追随」の範囲と読めるが、JMD の `sheet`→`source` 改名をやめたのは読み書きの意味の変更である。結果は改善（参照が別のキーに化けない）で、理由も WORKLOG にある。
3. **判定クローンの位置。** 作業ツリーの `target/` 下に置くと、デスクトップの cargo が外側の workspace に入って失敗する（rc=101）。第68・69バッチと同じ事象。判定手順では、デスクトップ用のクローンを作業ツリーの外に置くとよい。
4. **比較用の worktree が残っている。** `target/checker70/old-repo`（起点 `b5b0595` の worktree）は判定クローンの `git worktree list` に載る。追跡差分には影響しない。不要になったら `git worktree remove` で片付けてよい。

## 再実行の手順（判定側）

スクリプトとログは `target/checker70/` にある。

- `run.sh`：共通の環境設定とログ記録
- `product.sh`：製品の fmt・build・test・list・clippy、スモーク、サービス
- `collab.sh`：共同編集
- `desktop.sh`：外部クローンでのデスクトップ
- `old-build.sh`：起点版の `office-inspect`
- `tools/schema_check.py`：スキーマの実物検証。`python -I tools/schema_check.py <repo>`
- `tools/legacy_inspect.sh`：旧形式ファイルを新旧の版で開く
- `tools/web_save.py`：JMD を Web で編集・保存する往復
- `legacy/`：判定用の旧形式ファイル
