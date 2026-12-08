# 第72バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第72バッチ（JSlide の明示的な空 `notes_blocks` が Web の編集保存で誤って拒否される問題の解消）は、指示の検証項目1〜5をすべて満たす。判定はすべて判定側の再実行と実測にもとづく。実装者の WORKLOG は照合の相手として読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 明示的な空 notes_blocks の往復（core）と Web 編集保存 | 満たす（判定側の入力8件。コア往復と Web の無編集保存・隣接編集・inspect・再オープンがすべて成功） |
| (2) 実際の喪失では喪失ガードが引き続き止める | 満たす（コアの喪失15例をすべて正しいパスで拒否。Web の 422 では2件ともファイル全バイト一致） |
| (3) 旧 embed 5形など第70R・第71で回復・受理した形式 | 満たす（第71判定の14入力と、旧 embed 5形に空ノートを付けた入力1件） |
| (4) 回帰 399件の全成功、失敗・無視0、fmt 差分0、clippy 警告0 | 満たす（製品 release 266・デスクトップ 6×2・サービス39・共同編集79・Chrome 互換3） |
| (5) 差分範囲7ファイル、不変ファイルのバイト一致、第71要確認への非接触 | 満たす |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker72` に新しくクローンした。HEAD は `dd381da8cc08911e3db63263abf744b87be12b00`（第72反映記録）。判定終了時（2026-12-08 UTC）にも origin/main はこのコミットのままで、`docs/REVIEW_BATCH72.md` はまだなかった。
- 回帰は判定側のドライバー `target/checker72/regress72.sh` で実行した。第71判定のドライバーをこのクローン向けに書き換えたもの。依存キャッシュ（`target/checker62/cargo` など）だけを共有ツリーから借り、`--locked --offline` で実行した。ビルド出力はクローン内に新しく作った `target/build`・`target/desktop`・`target/collab` に出した。TMPDIR は `/tank/userdata/codex-tmp/checker72-tmp` に置いた。
- 判定側の入力生成は `target/checker72/tools/cases72.py`、Web 往復は `web72.py`、コア出力の照合は `cmp72.py` で行った。入力・出力・ログは `target/checker72/` にある（追跡外）。
- コアの喪失ガードを直接調べるプローブ（`checked_json_save` は crate 内の関数）は、`git archive HEAD` で作った別のソース複製（`/tank/userdata/codex-tmp/checker72-probe`）にだけ一時モジュールとして加え、別のビルド出力先で動かした。判定クローンのソースには触れていない（`git status` の差分は0件）。

## 2. 機能の実測（検証項目1〜3）

### 2.1 判定側の入力

`cases72.py` で独自の2枚構成の .jslide を作り、次の10件を用意した。

| 入力 | 内容 | 期待 |
|---|---|---|
| S1 | 1枚目に `notes_blocks: []` | 編集を受理 |
| S2 | 2枚とも `notes_blocks: []`（2枚目には notes 文字列あり） | 編集を受理 |
| S3 | 1枚目は空、2枚目は中身あり（marks 付きの段落と、子を持つ quote） | 編集を受理し、中身のあるノートは原文どおり残る |
| S4 | 修正が対象とする型付き空配列をすべて入れたもの（`meta.tags`・`layouts`・`notes_blocks`・text の `marks`・既知ブロックの `content`・`children`、ノート内 quote の `content`） | 編集を受理 |
| S5 | S1 と同じ値を、先頭空白と CRLF を含む非正規バイト列で書いたもの | 無編集保存で元バイトを維持 |
| S6 | `tests/fixtures/legacy/embeds.jslide`（旧 embed 5形）に `notes_blocks: []` を加えたもの | 編集を受理し、5個の embed は原文どおり |
| S7 | 拡張と未知の空配列（スライドの `x-list: []`、段落の `x-acme:tags: []`、ノートの `x-acme:card`・`plugin.acme.box` が持つ `content`・`children`・`notes_blocks`・`marks` の `[]`） | 編集を受理し、どの空配列も保持 |
| J1 | invoice.jsheet に `meta.tags`・`named_ranges`・レイアウトシートの `merges`・`borders` の `[]` を入れ、表シートに型にない `borders: []` を加えたもの | 編集を受理。型にない `borders` は保持 |
| G1 | S1 の段落に空オブジェクト `attrs: {}` を加えたもの | 422（`/slides/0/blocks/0/items/0/attrs`）、ファイル不変 |
| G2 | invoice.jsheet の数式列に保存値 `999` を置き、`named_ranges: []` を加えたもの | 422（数式列の保存値）、ファイル不変 |

受理を期待する入力の期待値は、原文から型の既定の空配列だけを取り除き、編集した葉だけを置き換えた JSON とした。

### 2.2 office-core（検証項目1）

S1〜S7 と J1 の8件で、すべて期待どおりだった。

- `load → save(SingleText) → load` で、再読み込みしたモデルは元のモデルと一致した。再保存したバイト列も同じで、保存は冪等だった。
- 無編集で保存した JSON は「期待値から編集を戻したもの」と値として一致した。既定の空配列だけが省かれ、ほかの値はすべて残った。
- `edit_file(src, [])` は `None` を返し、書き換えは起きなかった。
- 編集を加えた `edit_file` の出力は、8件とも期待 JSON に一致した。出力の再保存は全バイト一致し、同じ編集をもう一度当てると `None` になった。
- S6 の旧 embed 5個は、`content: []` を持つ L1 形も含めて原文の値のまま残った。S7 の拡張と未知の空配列は、すべてキーごと残った。

### 2.3 office-web（検証項目1・2、出荷用 release、`web72.py`）

10件すべてで、開く・無編集保存（200、全バイト一致）・再オープンが成功した。

- 受理を期待した8件（S1〜S7、J1）は、隣接段落またはセルの編集で 200 を返した。保存後のファイルの JSON は期待値と一致し、office-inspect は終了0、続く無編集保存も 200 でバイト不変だった。S1・S2・S5 の保存結果は同じ SHA-256 になった。
- G1・G2 は 422 を返し、エラー文は期待のパスまたは文言を含んだ。ファイルは全バイト一致のまま変わらなかった。

### 2.4 喪失ガードの維持（検証項目2、コアのプローブ）

S3・S7・J1（S3 には非空の `meta.tags` を持つ版も加えた）を原本にした。まず、無損傷のモデルは4件ともガードを通ることを確かめた（正の対照）。そのうえで、型付きモデルから実際にキーを取り除いた保存候補を `checked_json_save(Some(原本), 候補)` に渡した。次の15例は、すべて「保存すると項目 <パス> が失われます。」で拒否され、パスも正確に一致した。

- 非空のノートに関するもの：`/slides/1/notes_blocks` 全体、その末尾要素 `/slides/1/notes_blocks/1`、`/slides/1/notes_blocks/0/content/0/marks`（["bold"]）、`/slides/1/notes_blocks/1/children`、`/slides/1/notes_blocks/1/children/0/content`
- `/meta/tags`（非空）
- 拡張・未知の値に置いた空配列：`/slides/0/x-list`、`/slides/0/blocks/0/items/1/x-acme:tags`、`x-acme:card` の `content`・`children`・`notes_blocks`・`marks`、`plugin.acme.box` の `content`・`children`
- JSheet の表シートに加えた型にない `/sheets/0/borders`

S3 では1枚目の空ノートが省略を許されても、2枚目の中身のある喪失は隠れなかった。修正は「値がちょうど `[]` で、型付きの既知の所有者の下にある項目」に限られており、同名キーでも未知や拡張のペイロード内にあるものは引き続き保護される。また、`meta` を持たない文書は読み込み段階で拒否されることも確かめた。`omit_default_arrays` が `source["meta"]` を添字で書き込んでも、読み込みに成功した原本に余計なキーが加わることはない。

### 2.5 第70R・第71で回復・受理した形式（検証項目3）

第71判定の Web 往復入力14件（旧 embed 5形×正規・非正規、拡張文書2形×正規・非正規）を、この release の office-web と office-inspect で再実行した。

- 14件すべてで、開く・無編集保存（200、全バイト一致）・編集（200）・office-inspect（終了0）・再オープンが成功した。
- 正規形の7件は、編集後のファイルが「その段落だけを置き換えた全バイト列」と一致した。
- 非正規形の7件は、書き出しで正規形に整形されるためバイト列は変わる（第71判定と同じ挙動）。それでも、編集後の JSON 値は期待値と14件すべて一致した。
- 2.3 の S6（旧 embed 5形と空ノート）も、編集後に5形すべてが原文の値で残った。

## 3. 回帰（検証項目4）

`target/checker72/regress72.sh` で、2026-12-07T23:38Z から 2026-12-08T00:57Z にかけて実行した。全段の終了コードは0。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 266 | 0 | 0 | measured・filtered out は0。`--list` の266件と、実行して成功した試験名が完全に一致。起点からの Rust 差分で `#[test]` は +5/−0 |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests … OK`、skip なし。出荷用3本の SHA-256 は試験の前後で一致 |
| 共同編集 | 79 | 0 | 0 | |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 399 | 0 | 0 | 第71の394件から +5 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力は0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`crates/office-web/tests/smoke.py`、空ノート付きの原稿を含む4原稿）：終了0。

## 4. 差分の範囲と不変ファイル（検証項目5）

- `git diff --stat 2eb3344 dd381da` の変更は、次の7ファイルだけだった：`crates/office-core/src/edit/structured.rs`、`crates/office-core/tests/package.rs`、`crates/office-core/tests/structured_edit.rs`、`crates/office-web/src/http/tests.rs`、`crates/office-web/tests/smoke.py`、`docs/BATCH72_INSTRUCTIONS.md`、`WORKLOG.md`。製品コードの差分は `structured.rs` だけ。
- `docs/FORMAT_SPEC.md`、`docs/DECISIONS.md`、`docs/schemas/` の全ファイル、`docs/REVIEW_BATCH71.md` は、起点 `2eb3344` と差分0（バイト一致）だった。種別判定（`json.rs`）とモデル定義にも差分はない。
- 第71で要確認に残した名前空間の境界（接頭辞のない種別名、接頭辞だけの名前、アセットの非名前空間属性 `style`）には触れていない。差分に該当するコードはなく、S7 の `plugin.acme.box`・`x-acme:card` の扱いも従来どおり不透明な保持だった。
- 既存の試験2件（`packaged_json_edits_check_explicit_source_members_before_replacing_the_file` と `json_edits_refuse_ambiguous_targets_and_source_data_the_writer_would_erase`）は、期待値が「空の `borders` で拒否」から変わった。これは仕様変更（空配列の受理）にともなう更新である。どちらも別の実際の喪失（ZIP 内原本の `attrs: {}`、数式列の保存値）による拒否の検査を残しており、ガードの試験は弱まっていない。

## 5. 留意（判定には影響しない）

- **空オブジェクトの扱いは未対応：** 空オブジェクト `attrs: {}` は、意味的には空でも、依然として 422 で拒否される（G1、ファイルは不変）。本バッチの範囲は空配列で、実装者もこれを喪失ガードの対照例として扱っている。空配列と同じ扱いにするかは監督側の判断事項。
- **JMD は Web で再測定していない：** JMD（フロントマターの `tags: []` など）の Web 編集は、判定側では実測しなかった。JMD は `checked_json_save` を通らない独自の保存検査で、本バッチの製品差分にも含まれない（`omit_default_arrays` では `unreachable!`）。
- **省略の判定は型ごとの列挙：** 空配列の省略は、型ごとに列挙したキーだけが対象である。今後、型に任意の配列項目を追加するときは、`omit_default_arrays` も合わせて更新しないと同じ誤検知が再発する。
