# 第71バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の第71バッチ反映記録 `63f0b2bef68652be96a9b23baa39c553eade857c` まで。範囲は次のとおり。

- 起点：第70R判定記録 `7588dbb0416f9e5861c53fc5e22d8ad7fb560b43`（OK）
- 指示書 `9aad83de3d6bacbb77b4ef7b693597035c02d462`（docs/BATCH71_INSTRUCTIONS.md のみ）
- 実装 `7255286a76e0a74716244b940b96cfaf94715da6`（Align published block and asset extensions with FORMAT_SPEC）
- 反映記録 `63f0b2bef68652be96a9b23baa39c553eade857c`（WORKLOG.md のみ）

判定開始時の origin/main は `bf7b27dfe05442341c227972a909d4dedb7ab3a4` で、`63f0b2b` の後に第70Rの別判定記録（docs/REVIEW_BATCH70R_CLAUDE.md の追加のみ）が1件あった。第71の範囲外で、ほかのファイルには触れていない。

実装者の記録（WORKLOG の実測値、`target/batch71/` の JSON・ログ・スクリプト）は照合の相手として読んだだけで、判定の根拠にはしていない。以下はすべて判定側で用意した入力と、判定側で再実行した実測である。

| 検証項目 | 結果 |
|---|---|
| (1) プラグイン種別・`x-` 種別・`x-` 拡張属性が受理され、拒否すべきものは引き続き拒否される | 満たす（判定側の216件が期待値と全件一致。70R比で受理に変わったのは46件で、すべて拡張を含む入力。受理から拒否への変化は0件） |
| (2) 第70Rで回復した旧 embed 5形が引き続き開け、往復で壊れない | 満たす（office-core の load/save/edit_file と office-web の双方。値が一致し、正規形の入力ではバイト単位でも一致） |
| (3) 拡張を含む文書が読み込み→保存→再読み込みで原文のまま保持される | 満たす（正規形の入力は全バイト一致。正規形でない入力も JSON 値が完全一致し、保存は冪等） |
| (4) 回帰 394件の全成功、失敗・無視0、fmt 差分0、clippy 警告0 | 満たす（製品 release 261・デスクトップ 6×2・サービス39・共同編集79・Chrome 互換3） |
| (5) FORMAT_SPEC・DECISIONS.md・第70R判定記録が起点とバイト一致し、差分が6ファイルに収まる | 満たす |

## 判定の方法

- **作業環境：** GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker71` に新しくクローンした（HEAD `bf7b27d`。`63f0b2b` を祖先に含むことを `git merge-base --is-ancestor` で確認。追跡差分0件）。
- **一時領域：** `TMPDIR=/tank/userdata/codex-tmp/checker71-tmp`。
- **再実行の条件：** オフラインの依存キャッシュ（`CARGO_HOME=<共有ツリー>/target/checker62/cargo`、デスクトップは `target/batch62/cargo-home` とネイティブライブラリ）だけを借り、`--locked --offline` で実行した。ビルド出力はクローン内に新しく作った `target/build`・`target/desktop`・`target/collab` で、実装者のビルド出力は使っていない。
- **比較用の旧版：** 判定クローンから `7588dbb`（第70Rの起点）の worktree を作り、office-inspect をデバッグビルドして比較した（判定後に worktree を削除）。
- 判定ドライバー・試験入力・結果は `target/checker71/`（判定クローンの target 配下、追跡外）にある。`regress71.sh` が回帰、`tools-and-cases/` に入力生成（`cases.py`・`mkrt.py`）、スキーマ判定（`check.py`）、Web 往復（`web71.py`）、往復プローブ（`checker71_probe.rs`）と各結果がある。

## 1. 公開スキーマの受理・拒否（検証項目1）

`cases.py` で、判定側の最小の .jslide を元にブロック35種を作った。それぞれを本文 `blocks[].items[]` とノート `notes_blocks[]` に置き、さらに「直下」「quote の子」「quote > list の孫」の3通りに入れて、35×2×3＝210件とした。これに文書レベルの6件を加えた216件である。`jsonschema` 4.25.1（Draft 2020-12、FormatChecker と `rfc3339-validator` を有効化）で、現行スキーマと起点 `7588dbb` のスキーマを両方検査した。両スキーマともメタスキーマ検査を通った。

| 区分 | 判定側のケース（各6配置） | 現行 | 70R |
|---|---|---|---|
| プラグイン種別 | `plugin.keiri.summary`（最小、および attrs 配列・content オブジェクト・children 文字列・未知項目付き）、`plugin.acme.charts.v2` | 受理 | 拒否 |
| `x-` 種別 | `x-future`、`x-acme:badge`（独自 attrs・content） | 受理 | 拒否 |
| アセット embed の `x-` 属性 | `x-invoice:tax_category`（オブジェクト）、`caption` に加えて `x-plugin:style: null`・`x-b: []` | 受理 | 拒否 |
| 既存で受理していたもの | 拡張なしのアセット embed、x- 項目付きの paragraph・inline、`level` と `x-anchor` を持つ heading | 受理 | 受理 |
| 拡張併記でも拒否すべきもの | プラグイン・x- 種別の id 欠落・不正 id、type 欠落・数値・null。x- 属性付き embed で source 欠落・数値・`../`・絶対パス、caption が数値、非名前空間 `style`・旧 `view` の併記、attrs 欠落、content がオブジェクト、名前が `x-` だけの属性。x- 付き heading で level の欠落・文字列。x- 付き paragraph で不正 inline・子の不正 id | 拒否 | 拒否 |
| 境界（実装者が要確認に記録した項目） | `plugin.`・`x-`（接頭辞のみ）、`chart`、`keiri.summary` | 拒否 | 拒否 |
| 文書レベル | ルート・meta・slide・配置枠への x- 項目（4件。各文書にプラグインブロックを1つ含む） | 受理 | 拒否※ |
| 文書レベルの拒否 | 不正な format・版・id、title の欠落・数値、不正な日時、slide の notes 欠落、size.width が文字列 | 拒否 | 拒否 |

※ 文書レベルの4件が70Rで拒否されたのは、同梱したプラグインブロックのためである。プラグインブロックを外した文書で確かめると、ルート・meta・slide・配置枠の x- 項目は70Rでも現行でも受理された（8.1 の追加プロパティ許可は従来から満たしていた）。

結果は216件中 受理64・拒否152で、**期待値との不一致は0件**。70Rからの変化は拒否→受理の46件だけ（拡張ブロック・拡張属性の42件と、上記の文書レベル4件）。受理→拒否は0件で、必須・型・アセット相対パス・旧 view の拒否はそのまま維持された。

### 読み込み（出荷用 office-inspect）との整合

同じ216件を、判定側でビルドした release の office-inspect と、`7588dbb` の office-inspect に通した。

- 公開スキーマで受理した64件は、現行の読み込みでも64件すべて開けた（受理なのに読めないものは0件）。
- 公開スキーマで拒否した152件のうち74件は、読み込みでも構造エラーになった（id・type の不正、既知ブロックの必須・型、ルートと meta の不正）。
- 残る78件は、公開形では拒否しつつ読み込みでは元のまま保持する互換経路である（x- 付きでも正規でないアセット embed、非名前空間の属性、境界の種別名）。FORMAT_SPEC 1.6 の未知要素保持と、第70Rで確定した旧 embed の読み込み互換に沿う。
- 70R から読み込み結果が変わったのは1区分6件だけだった。「正規のアセットと x- 属性に、オブジェクト型の content を併記」したもので、開けた状態から構造エラーに変わった。スキーマと同じ拒否にそろえた結果で、WORKLOG の記述とも合う。ほかの210件は70Rと同じ終了コードだった。

## 2. 往復保持（検証項目2・3）

`mkrt.py` で次の入力を作った。

- **拡張文書：** quote の子に独自ペイロードの `plugin.keiri.summary`（未知キー、ネストした配列と null、日本語キーを含む）を置いた。ほかに、x- 属性と明示的に空の `content: []`・`children: []` を持つアセット embed、`x-acme:note` 付きの paragraph を入れた。ノートには `x-acme:badge`・`x-future` と、x- 属性を先頭に置いたアセット embed を入れた。meta・ルート・slide・配置枠にも x- 項目を付けた。キーをソートした版としない版の2形。
- **旧 embed 5形：** `{"source":"other.jmd"}`（content: []）、`{"source":"data/集計.jsheet","view":"table"}`、`{"source":"https://example.test/a.png"}`、`{"caption":"説明のみ"}`、attrs なし。1形ずつ別のファイルにした。
- 上記7ファイルそれぞれに、正規の書き出し形（キー順と整形が書き出し器の正規順）の版も作った。計14ファイル。

それぞれ隣の段落を「隣接段落」から「編集済み段落」に変えた。

**office-core（一時的なプローブ試験で load/save/edit_file を直接呼んだ。プローブは製品回帰がすべて終わった後に追加し、実行後に削除した）：** 14件とも、保存が冪等（保存→再読み込み→保存のバイトが一致）で、保存結果は原文と JSON 値が完全に一致した。正規形の7件は、無編集の保存が原文と全バイト一致し、編集後は該当段落の文字列だけが変わった全バイト列と一致した。編集後の再読み込みと再保存も安定した。

**office-web（出荷用 release、`web71.py`）：** 正規形の7件（拡張文書2形と旧 embed 5形）で、開く・空保存（バイト不変）・隣接段落の編集（その段落だけを置換した全バイト列と一致）・保存後の office-inspect（終了0）・再オープンのすべてに成功した。正規形でない入力も、編集後の JSON 値は期待値と一致した。

**留意（判定に影響しない観察）：**

- 往復の保持単位は JSON 値である。正規形でない入力を編集して保存すると、正規のキー順に書き直される。未知ブロック・拡張属性のオブジェクトは、キー名順になる。値・位置・null・空配列はすべて保たれる。FORMAT_SPEC 9.1 の決定的直列化と1.6 の「元の内容で復元」に沿っており、無編集の保存では元のバイトを維持する。
- 判定側で最初に作った旧 embed のファイルには、スライドに明示的な `"notes_blocks": []` があった。これを Web で編集保存すると、「保存すると項目 /slides/0/notes_blocks が失われます。」の 422 で保存が拒否された（ファイルは不変）。これは空配列の省略に対する既存の安全装置で、第71の差分（json.rs の embed 判定のみ）とは無関係である。データは失われていない。この項目を外したファイルで上記の判定を行った。

## 3. 回帰の再実行（検証項目4）

判定側のドライバー `target/checker71/regress71.sh` で、2026-12-07 UTC の 21:39–22:41 に実行した。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 261 | 0 | 0 | measured・filtered out 0。`--list` の261件と実行成功名が完全に一致。新規の `published_extensions_preserve_block_and_asset_constraints`・`extension_blocks_and_asset_attributes_round_trip_verbatim` を含む。起点からの Rust 差分で `#[test]` の増減は +2/−0 |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests … OK`（skip・expected failure なし）。出荷用バイナリ3本の SHA-256 は試験前後で一致 |
| 共同編集 | 79 | 0 | 0 | |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo 0 |
| 合計 | 394 | 0 | 0 | |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0・出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効と無効、共同編集の4構成とも、終了0・警告0件。
- HTTP スモーク（`crates/office-web/tests/smoke.py`）：終了0。

## 4. 差分の範囲と不変ファイル（検証項目5）

- `git diff --stat 7588dbb 63f0b2b` は次の6ファイルだった：docs/BATCH71_INSTRUCTIONS.md（指示書）、docs/schemas/office-file.json（公開スキーマ）、crates/office-core/src/json.rs（JSON 検証・デコード判定）、crates/office-core/tests/codec.rs（試験コード）、tests/fixtures/extensions.jslide（試験原稿）、WORKLOG.md。主張どおりである。
- `7588dbb` と `63f0b2b`・HEAD の間で、docs/FORMAT_SPEC.md（blob `60454a77…`）、docs/DECISIONS.md（blob `e6b26e3f…`）、docs/REVIEW_BATCH70R.md（blob `cff04070…`）の blob が一致した（＝バイト一致）。
- スキーマの変更は2点だけだった。`$defs/block` の `else` を `false` から「type が `^(?:plugin\.|x-).` に合う」へ変更したこと、`assetEmbedAttrs` に `patternProperties: {"^x-.": true}` を追加したこと（`additionalProperties: false` は維持）。json.rs は、デコード時のコア単独アセットの識別に `patternProperties` を外した定義を使う変更だけである。そのため x- 属性付きのアセットはブロック全体を保持して往復し、明示的な空の content・children も落ちない。読み込み時の構造検証には、公開の `assetEmbedAttrs` がそのまま効く。
- 試験原稿 `tests/fixtures/extensions.jslide` の SHA-256 は `58f1cf4a…70d7` で、WORKLOG の値と一致した。

## 実装者の主張との照合

- 「公開スキーマの確認330件が全て期待値に一致し、受理への変化45件」：判定側では入力が異なるため件数は直接比べていない。判定側の216件で不一致0、変化は拒否→受理だけ（46件）で、傾向は一致した。
- WORKLOG の「要確認」（`keiri.summary`・`chart` のような接頭辞のない種別名、接頭辞だけの名前、アセットの非名前空間属性を公開形でどう扱うか）は、現行の挙動が記録どおり（公開では拒否、読み込みでは保持）であることを確かめた。これは仕様本文の未規定箇所で、DECISIONS.md を変えずに監督側の判断へ回した扱いは、指示書の第5項に沿う。判定は OK のまま、監督側の決定を待つ項目として残る。
