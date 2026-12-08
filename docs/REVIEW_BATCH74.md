# 第74バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第74バッチ（決定台帳への D-040 追記、接頭辞後の実体判定、読み込みエラー文言の統一）は、指示の検証項目1〜6をすべて満たす。根拠はすべて判定側で入力を作り、再実行して得た実測値。実装者の WORKLOG と `target/batch74/` の記録は照合の相手として読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 決定台帳 | 満たす（D-040 を既存書式で追記。内容3項は指示書の転記と文字単位で一致。FORMAT_SPEC の参照4か所と矛盾なし） |
| (2) 接頭辞後の実体判定 | 満たす（JSON 102件・.jmd 160件の計262件が期待どおり。指定の不正4例は3経路×3配置で拒否、正しい4例は受理。Rust の読み込みは全1,112,064スカラー値で Unicode 17.0 の L/N と差異0） |
| (3) エラー文言 | 満たす（スキーマ断片なしの平文。行・列・JSON Pointer は値の位置を正確に指す。対象外の18件は第73版とバイト一致） |
| (4) 退行確認 | 満たす（第70R・第71・第72・第73の Web 往復31件が第73判定の出力と SHA-256 まで一致。第73の行列84件も一致。引用 `attrs: {}` は引き続き 422） |
| (5) 回帰 | 満たす（407件成功、失敗・無視0。fmt 差分0、clippy 警告0） |
| (6) 差分範囲 | 満たす（9ファイル。製品コードは office-core の3ファイルだけ） |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker74` に新しくクローンした。HEAD は `e584ab0621e03070a08433d7c8c77ed0316435ad`（第74反映記録）。回帰終了後（2026-12-08T07:50Z ごろ）の fetch でも origin/main はこのコミットのままだった。
- 回帰は判定側のドライバー `target/checker74/regress74.sh`（第73判定のドライバーをこのクローン向けに書き換えたもの）で実行した。依存キャッシュ（`target/checker62/cargo` など）だけを共有ツリーから借り、`--locked --offline` で実行した。ビルド出力はクローン内の `target/build`・`target/desktop`・`target/collab`。TMPDIR は `/tank/userdata/codex-tmp/checker74-tmp`。
- 判定側の入力は `target/checker74/tools/cases74.py` で生成した。行列は `run74.py`（Python 3.14.4、jsonschema 4.25.1、Draft 2020-12）と出荷用 office-inspect、.jmd の保持確認は `jmdweb74.py`（出荷用 office-web）、Unicode の全数照合は `uni74.cjs`（Node、Unicode 17.0）と `unirust/`（office-core に依存する判定側の Rust 小プログラム）で行った。入力・出力・ログは `target/checker74/` にある（追跡外）。判定クローンのソースには、本記録以外は触れていない（回帰後の `git status` 差分0件）。
- 出荷用 release の3本（SHA-256: office-mcp `0c88a8f4…`、office-inspect `0d7eba7d…`、office-web `bcdd2741…`）は、実装者の `regression-summary.json` の値と一致した。回帰の後も `sha256sum -c` で3本とも OK。

## 2. 決定台帳（検証項目1）

- `docs/DECISIONS.md` の末尾に `## D-040 名前空間の境界と空の属性の扱い` が追加された。日付・決定者・内容（番号付き3項）・進め方の並びは、直前の D-039 と同じ書式。
- 見出し、日付 `2026-12-08`、決定者の文言、内容3項を指示書（対象1）とスクリプトで照合し、すべて文字単位で一致した。進め方は「第73バッチで仕様本文と公開スキーマ・実装へ反映した。D-013 の独立判定は OK（docs/REVIEW_BATCH73.md）」で、実施済みであることが追える。
- FORMAT_SPEC の `D-040` は4か所（1.7、2.1 の `attrs`、8.1 のアセット属性、8.3 の読み込み）。どれも D-040 の (1)〜(3) のいずれかに対応し、矛盾はない。1.7 の新しい文言（接頭辞の後に文字か数字が1つ以上）は D-040 (1) の「接頭辞だけの名前は不正」を狭める方向の具体化で、D-040 と衝突しない（台帳に載っていない点は5の留意1）。
- リポジトリの `docs/BATCH74_INSTRUCTIONS.md` は、支給原本 `target/batch74/INSTRUCTIONS.md` と `cmp` で一致した。

## 3. 機能の実測

### 3.1 接頭辞後の実体判定（検証項目2）

1枚構成の .jslide に、種別名を変えたブロック（`content` と拡張ペイロード `x-payload` を持つ）を、本文直下・ノート・引用の子の3か所に置いた。33種×3配置の99件に、拡張ペイロード内の子の3件を加えた102件。

| 種別名 | 公開スキーマ | office-inspect |
|---|---|---|
| 指定の不正4例 `plugin..`、`x--`、`plugin. `、`x-:` | 3配置とも拒否 | 3配置とも終了1 |
| 第73の不正2例 `plugin.`、`x-` | 3配置とも拒否 | 3配置とも終了1 |
| 判定側の追加の不正10例（`plugin.\t`、`x-`＋全角空白、`x-_`、`plugin.-`、`x-💼`、`plugin.`＋U+0345、`x-`＋U+200B、`plugin.・`、`x-。`、`plugin.`＋U+0301） | 3配置とも拒否 | 3配置とも終了1 |
| 指定の正しい4例 `plugin.keiri.summary`、`x-acme:badge`、`plugin.a`、`x-a` | 3配置とも受理 | 3配置とも開ける |
| 判定側の追加の正しい11例（`x-١`、`plugin.Ⅷ`、`x-²`、`plugin.ｱ`、`x-𠮷`、`plugin.__1`、`x-:.a`、`plugin. a`、`x-ー`、`plugin.々`、`x-ǅ`） | 3配置とも受理 | 3配置とも開ける |
| 接頭辞なし `chart`、`keiri.summary` | 3配置とも拒否 | 3配置とも開ける（不透明保持） |
| 受理される拡張ブロックの子に `x--`・`plugin.`（2件） | 受理 | 開ける（ペイロードは検査しない） |
| `chart` の子に `plugin.` | 拒否 | 開ける |

102件すべてが期待どおりだった（スキーマ・読み込みとも拒否48件、ともに受理47件、スキーマ拒否・読み込み可7件）。

.jmd では、フロントマターと前置き段落の後に、32種の名前を5つの形で置いた160件を office-inspect に通した。

| 形 | 不正な名前 | 正しい名前 |
|---|---|---|
| 本文直下 `::: 名前` | 16件とも終了1（14行1列、`/body`） | 16件とも終了0 |
| 引用内 `> ::: 名前` | 16件とも終了1（14行3列） | 16件とも終了0 |
| `::: callout` の中 | 16件とも終了1（15行1列） | 16件とも終了0 |
| コードフェンス内 | 32件とも終了0 | |
| 未知ディレクティブ `::: plugin.owner` の原文内 | 32件とも終了0 | |

.jmd では空白で名前が区切られるため、`plugin. `（末尾空白）、`x-`＋全角空白、`plugin. a` はディレクティブ名が `plugin.` か `x-` になり、拒否される。JSON で受理される `plugin. a` が .jmd では拒否されるのはこのためで、判定側の期待もこれに合わせた（5の留意4）。

コードフェンスと未知ディレクティブの原文の保持は、出荷用 office-web で確かめた。フェンス32件・未知ディレクティブ32件・受理された本文直下16件の計80件で、開く、無編集保存（200、全バイト一致）、前置き段落の編集（200）を行った。編集後に読み直したブロック列は「段落の文字列だけを置き換えた編集前のブロック列」と一致し、ファイルには元の `::: 名前` 行が残った。office-inspect は80件とも終了0。編集後の保存では、既存の正規化（フロントマターの引用符、ブロック ID の付与、`~~~` から ```` ``` ```` への置き換え）が起きる。第74の変更とは無関係の既存動作。

Unicode の全数照合は次のとおり。

| 照合 | 対象 | 差異 |
|---|---|---|
| 公開スキーマの正規表現（Node の `u` フラグ）と `[\p{L}\p{N}]`（Unicode 17.0） | 全1,112,064スカラー値。`x-`＋文字、`plugin.`＋文字、`x-:`＋文字＋`.` | 0 |
| office-core の Serde デコード（実装の検査関数を通る）と同じ L/N 表 | 全1,112,064スカラー値。同じ3形 | 0（受理147,596） |
| 公開スキーマ（Python `re`）と `unicodedata`（Unicode 16.0） | 全スカラー値 | 4,657。すべて Unicode 16.0 で未割り当て（Cn）の符号位置で、17.0 で追加された文字に当たる |

### 3.2 エラー文言（検証項目3）

- JSON 読み込みで拒否した48件のメッセージは、すべて `extension block type needs a name after its prefix (at least one letter or number)` だった。`{"enum"`、`"pattern"`、`is not allowed` は1件も含まれない。.jmd 側も同じ文言で、「接頭辞の後に名前が要る」ことが伝わる。
- 位置は種別名の値を指す。本文直下は `line 36, column 23 (/slides/0/blocks/0/items/1/type)`、ノートは `line 41, column 19 (/slides/0/notes_blocks/0/type)`、引用の子は `line 40, column 27 (/slides/0/blocks/0/items/1/children/0/type)`。各列は、原文の `"type": ` の直後（値の開始位置）と一致した。改行を CRLF にし、名前を `"x-:"` と書いた入力でも、`line 36, column 23` と正しい JSON Pointer を指した。
- 対象外のエラーは、第73判定の出荷用 office-inspect（SHA-256 `e7096ea3…`）と第74版に同じ19件を通して比べた。数値・null の `type`、配列の `attrs`、不正な ID、`type`・`id` の欠落、段落 `content` の型、引用 `children` の型、`format_version` の型（JSON とフロントマター）と、開ける入力（問題のない対照、空文字の `type`、`Plugin.`、`plugin`、数値 `source` の旧 embed、.jmd の未閉じ・余分な `:::`・空の属性値）の計18件は、終了コードと出力がバイト単位で一致した。違ったのは「ID の欠落」と「`plugin..`」の2つのエラーを同じブロックに持つ1件だけ。第73版は ID の欠落を、第74版は種別名のエラーを先に報告した。第73では `plugin..` が正しい名前だったためで、文言の変更ではない。

### 3.3 退行確認（検証項目4）

- 第73判定の Web 往復入力31件（`legacy` 14件＝旧 embed 5形と拡張文書2形の正規・非正規、`prev72` 10件、`web` 7件＝W1〜W6 と O1）を、第73判定のスクリプト `web73.py` のまま第74の出荷用バイナリで再実行した。31件とも PASS し、出力は第73判定のログと、保存後の SHA-256 まで含めて一致した。
  - 接頭辞なしの未知種別と拡張ブロックの不透明保持（W6）、アセットの名前空間外属性（W5）、段落 `attrs: {}` の受理と省略（W1〜W3）、第70R の旧 embed 5形、第72の G2（数式列の保存値の欠落を 422 で拒否）は、すべて第73と同じ結果だった。
  - O1（引用に `attrs: {}`）は、引き続き編集が 422（`保存すると項目 /slides/0/blocks/0/items/2/attrs が失われます。`）で、ファイルは全バイト一致のまま。本バッチの対象外として維持されている。WORKLOG の要確認にもこの旨が明記されている。
- 第73判定の行列84件（種別名45、アセット属性21、段落属性18）を、第73の期待値のまま第74の公開スキーマと出荷用 office-inspect で再実行した。期待を定めた件はすべて一致した（不一致0）。第73で観察扱いだった12件（`plugin..`、`x--`、`plugin. `、`x-:` の各3配置）が、受理から拒否に変わった。これは本バッチの意図どおり。`Plugin.foo`・`plugin`・アセット属性 `x-` 単独は第73と同じ結果だった。

## 4. 回帰（検証項目5）

`target/checker74/regress74.sh` で 2026-12-08T06:18Z から 07:50Z にかけて実行した。全段の終了コードは0。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 274 | 0 | 0 | measured・filtered out は0。`--list` も274件。第73判定の一覧との差は新規4件の追加だけで、消えた試験はない |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1375.111s OK`、skip なし。初回で全件成功 |
| 共同編集 | 79 | 0 | 0 | |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 407 | 0 | 0 | 第73の403件から +4 |

- 新規4件（`schema_and_json_decode_require_a_letter_or_number_after_the_extension_prefix`、`json_extension_name_errors_locate_the_type_value_in_the_original_source`、`unrelated_json_block_errors_keep_their_diagnostics`、`jmd_extension_directives_require_a_letter_or_number_in_the_name_token`）はすべて ok。`tests/codec.rs` は追加だけで、既存試験の削除・変更はない。
- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力は0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`crates/office-web/tests/smoke.py`）：終了0。

## 5. 差分の範囲（検証項目6）

`git diff --numstat 16a9740 e584ab0` の変更は9ファイル。

| ファイル | 追加／削除 | 内容 |
|---|---:|---|
| `crates/office-core/src/json.rs` | 32／4 | 種別名検査をスキーマの `type` 項目から作る検証器に一本化。`check_structure` で、この `not` 制約の違反だけを平文に置き換える |
| `crates/office-core/src/model/block.rs` | 1／8 | 固定2値の `check_type_name` を削除し、共用の検査を呼ぶ |
| `crates/office-core/src/markdown/parse.rs` | 1／1 | .jmd のディレクティブも共用の検査を呼ぶ |
| `crates/office-core/tests/codec.rs` | 118／0 | 新規試験4件 |
| `docs/schemas/office-file.json` | 4／2 | `type.not` を `enum` から Unicode 17.0 の L/N を展開した `pattern` に置き換え。`else` の `^(?:plugin\.|x-).` を `^(?:plugin\.|x-)` に変更（後続の要件は `not` 側が担うため。改行だけの後続も `not` で拒否されることを実測） |
| `docs/DECISIONS.md` | 9／0 | D-040 |
| `docs/FORMAT_SPEC.md` | 3／3 | 1.7 の2行と 8.3 の1行 |
| `docs/BATCH74_INSTRUCTIONS.md`、`WORKLOG.md` | 51／0、83／0 | 指示書と作業記録 |

公開スキーマのほかの部分、ほかのスキーマ（`mcp-tools.json` など）、office-mcp・office-web・office-pdf・desktop・services・experiments・Cargo の各ファイルには差分がない。エラー文言の置き換えは、`ValidationErrorKind::Not` で、その対象が種別名の `not` 制約と等しい場合に限られる（3.2 の対象外18件の一致で確認）。種別名を検査する場所はこの3経路だけで、ほかのクレートに別の検査経路はない。

## 6. 留意（判定には影響しない）

1. **文字・数字の要件の正本：** 「後続に文字か数字が1つ以上」は、FORMAT_SPEC 1.7・8.3 と BATCH74 指示書にはあるが、決定台帳の D-040 (1) は「接頭辞だけの名前（後続なし）」までしか書いていない。仕様とは矛盾しないものの、監督側の解釈として確定した要件の正本が、第73の時と同じく指示書だけになっている。台帳に追記するか（D-040 の補足か新しい決定として）は監督側の判断になる。
2. **Unicode の版：** 公開スキーマは Unicode 17.0 の L/N を文字範囲として固定している（`$comment` に明記）。FORMAT_SPEC 1.7 は版を書いていない。将来の版で追加される文字だけを後続に持つ名前は、スキーマを更新するまでスキーマと読み込みの両方で拒否される。Python の Unicode 16.0 との差4,657件は、すべてこの種の文字だった。
3. **正規表現の方言：** 公開スキーマの `pattern` は補助面の範囲をそのまま含むため、ECMAScript の `u` フラグなしでは `SyntaxError`（範囲の順序が不正）になる。`u` フラグありの Node、Python `re`、Rust の実装では全数で正しく動いた。`u` フラグなしでスキーマを読む検証器（Ajv の `unicodeRegExp: false` など）は、このスキーマを読み込めない。
4. **空白を含む名前：** `plugin. a`、`x-`＋全角空白＋`a` のように、空白の後に文字がある名前は JSON（スキーマ・読み込み）では受理されるが、.jmd のディレクティブ名にはできない（空白で区切られ `plugin.` として拒否される）。現状は JSON から .jmd へ変換する経路がないため、実害はない。
5. **空オブジェクトの扱いは段落だけ：** 第73判定の留意を引き継ぐ。引用など段落以外の既知ブロックの `attrs: {}` は、実編集時に 422 になる（O1）。本バッチの対象外として、WORKLOG の要確認に Shota の判断待ちと記録されている。
