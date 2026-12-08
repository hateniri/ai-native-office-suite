# 第73バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第73バッチ（D-040: 名前空間境界の確定と段落 attrs 空オブジェクトの受理）は、指示の検証項目1〜6をすべて満たす。判定はすべて判定側の再実行と実測にもとづく。実装者の WORKLOG は照合の相手として読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 種別名の境界 | 満たす（判定側の行列45件のうち期待を定めた27件がすべて一致。.jmd ディレクティブ7件も期待どおり） |
| (2) アセットの名前空間外属性 | 満たす（スキーマでは拒否、読み込みでは開ける。9件で一致し、Web の隣接編集で JSON 値を保持） |
| (3) 段落 attrs `{}` | 満たす（スキーマ受理・読み込み成功、Web 編集は 200。正規化の内容と理由は WORKLOG に明記されている） |
| (4) 退行確認（第70R・第71・第72） | 満たす（旧 embed 5形と拡張文書の14件、第72判定の10件がすべて成功） |
| (5) 回帰 403件の全成功、失敗・無視0、fmt 差分0、clippy 警告0 | 満たす（製品 release 270・デスクトップ 6×2・サービス39・共同編集79・Chrome 互換3） |
| (6) 差分範囲と仕様反映 | 満たす（公開スキーマの変更は `office-file.json` の4行だけ。FORMAT_SPEC 1.7・2.1・2.3・8.1・8.3 は D-040 と一致） |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker73` に新しくクローンした。HEAD は `912aadd832bcdc98fe27418d1914d8f3a2b49233`（第73反映記録）。判定終了時（2026-12-08T04:50Z ごろ）にも origin/main はこのコミットのままだった。
- 回帰は判定側のドライバー `target/checker73/regress73.sh` で実行した。第72判定のドライバーをこのクローン向けに書き換えたもの。依存キャッシュ（`target/checker62/cargo` など）だけを共有ツリーから借り、`--locked --offline` で実行した。ビルド出力はクローン内の `target/build`・`target/desktop`・`target/collab` に出した。TMPDIR は `/tank/userdata/codex-tmp/checker73-tmp`。
- 判定側の入力は `target/checker73/tools/cases73.py` で生成した。スキーマと読み込みの行列は `matrix73.py`（Python jsonschema 4.25.1、Draft 2020-12）と出荷用 office-inspect、Web 往復は `web73.py`（第72判定の `web72.py` に観察用の分岐を加えたもの）で行った。入力・出力・ログは `target/checker73/` にある（追跡外）。判定クローンのソースには触れていない（`git status` の差分は0件）。
- 機能の実測には、回帰ドライバーが作った出荷用 release の3本を使った（SHA-256: office-mcp `724c7f9c…`、office-inspect `e7096ea3…`、office-web `e4241ad6…`）。この3本は回帰の後でも一致した（`sha256sum -c` で3本とも OK）。

## 2. 機能の実測

### 2.1 種別名の境界（検証項目1）

2枚構成の .jslide に、種別名を変えたブロックを本文直下・ノート・引用の子の3か所に置いた（各種別×3配置）。ブロックは `content` と拡張ペイロード `x-payload` を持つ。

| 種別名 | 公開スキーマ | office-inspect | 期待 |
|---|---|---|---|
| `chart`、`keiri.summary`、`acme` | 3配置とも拒否 | 3配置とも開ける | 一致 |
| `plugin.`、`x-` | 3配置とも拒否 | 3配置とも終了1（構造エラー。行・列と JSON パスを表示） | 一致 |
| `plugin.keiri.summary`、`x-acme:badge`、`plugin.a`、`x-a` | 3配置とも受理 | 3配置とも開ける | 一致 |

期待を定めた27件はすべて一致した。読み込みのエラーは `/slides/0/blocks/0/items/2/type`、`/slides/0/notes_blocks/0/type`、`/slides/0/blocks/0/items/2/children/0/type` を正しく指した。

.jmd では、週次報告の見本のフロントマターに本文を付けた7件を office-inspect に通した。

| 本文 | 結果 |
|---|---|
| `::: plugin.` | 終了1。14行1列、`/body`、「extension block type needs a name after its prefix」 |
| 引用内の `> ::: x-` | 終了1。14行3列 |
| `::: callout` の中に入れた `::: x-` | 終了1。15行1列 |
| `::: plugin.keiri.summary`、`::: x-acme:badge`、`::: keiri.summary` | 終了0 |
| コードフェンス内の `::: plugin.` | 終了0（字句として保持） |

### 2.2 アセットの名前空間外属性（検証項目2）

`source: assets/<ULID>.png` のアセット `embed` について、属性を変えて3配置に置いた。

| attrs | 公開スキーマ | office-inspect |
|---|---|---|
| `source` のみ、`caption` 付き、`x-plugin:style` 付き | 受理 | 開ける |
| `style: "wide"`、`style: {w:[1,2], e:{}, n:null}`、`width`＋`style` | 拒否 | 開ける |

期待を定めた18件はすべて一致した。

Web 往復では W5 を使った。本文に `caption` とオブジェクト値の `style`（中に `[]`・`{}`・`null`）、空の `content`・`children` を持つアセットを置き、ノートには `style: "wide"` のアセットを置いた。開く・無編集保存（200、全バイト一致）・隣接段落の編集（200）を行い、編集後のファイルの JSON 値は「段落の文字列だけを置き換えた原文」と完全に一致した。アセット2個は空の配列やオブジェクトを含めて原文のまま残った。office-inspect は終了0、続く無編集保存も 200 でバイト不変、再オープンも成功した。

### 2.3 段落 attrs `{}`（検証項目3）

行列（3配置）では次のようになった。

| 段落の attrs | 公開スキーマ | office-inspect |
|---|---|---|
| `{}`、キーなし、`{style: "body"}` | 受理 | 開ける |
| `null`、`[]`、`""` | 拒否 | 終了1（`…/attrs` を指す型エラー） |

Web 往復（出荷用 office-web）の結果は次のとおり。

| 入力 | 結果 |
|---|---|
| W1: 編集する段落そのものが `attrs: {}` | 編集 200。編集後の JSON は「その段落の `attrs` を省き、文字列を置き換えた原文」と一致 |
| W2: 隣の段落・引用の子の段落・2枚目のノートの段落が `attrs: {}`、スライドの拡張値 `x-acme:data: {attrs:{}, v:[]}` | 編集 200。3個の段落の空 attrs だけが省かれ、拡張値の中の `attrs: {}` と `[]` は保持された |
| W3: W1 を先頭空白・CRLF で書いたもの | 無編集保存は元バイトを保持。編集後は W1 と同じ SHA-256（`f641e81a…`） |
| W4: 段落に `attrs: {style: "lead"}` | 編集 200。属性は保持 |
| W6: `attrs: {}` の段落と、`attrs: {}` を持つ `plugin.keiri.summary`・`x-acme:badge`・`chart`・`keiri.summary` | 編集 200。段落の空 attrs だけが省かれ、4個の拡張・未知ブロックは `attrs: {}` を含めて原文のまま保持 |

どの入力でも、無編集保存は 200 で全バイト一致、編集後の office-inspect は終了0、続く無編集保存も 200 でバイト不変、再オープンも成功した。

第72判定で 422 だった G1（段落 `attrs: {}` と空ノート）は、今回 200 になった。保存結果は、attrs を持たない S1 の保存結果と同じ SHA-256（`ee38e22f…`）になった。

実装は実編集後の書き出しで段落直下の空 `attrs` を省く（正規化）。D-040 (3) はこれを認めており、WORKLOG の「段落の `attrs: {}` と内容ハッシュ」の項に、正規化することとその理由（第72版から `{}` と省略形が同じモデル・同じ正規バイト列であり、承認や署名が参照する内容ハッシュを維持するため）が明記されている。無編集・同値編集では原本のバイト列を保持することも、判定側で確かめた（W1〜W6）。

### 2.4 退行確認（検証項目4）

- **第70R・第71：** 第71判定の Web 往復入力14件（旧 embed 5形と拡張文書2形、それぞれ正規・非正規）を、今回の出荷用バイナリで再実行した。14件すべてで、開く・無編集保存（200、全バイト一致）・段落編集（200）・inspect（終了0）・再保存・再オープンが成功した。編集後の JSON 値は期待値とすべて一致した。
- **第72：** 第72判定の10件（S1〜S7、J1、G2、G1）を再実行し、すべて期待どおりだった。空配列の8件（旧 embed 5形と空ノートの S6、拡張と未知の空配列を持つ S7 を含む）は編集 200 で期待値に一致した。G2（数式列の保存値）は引き続き 422 で、ファイルは全バイト一致のまま変わらなかった。G1 の結果は 2.3 のとおり。
- 拡張と未知ブロックの不透明保持は、2.3 の W6 でも確かめた。

## 3. 回帰（検証項目5）

`target/checker73/regress73.sh` で、2026-12-08T03:30Z から 04:48Z にかけて実行した。全段の終了コードは0。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 270 | 0 | 0 | measured・filtered out は0。`--list` も270件。新規の office-core 3件と office-web 1件は ok |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1287.809s OK`、skip なし。初回で全件成功 |
| 共同編集 | 79 | 0 | 0 | |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 403 | 0 | 0 | 第72の399件から +4 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力は0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`crates/office-web/tests/smoke.py`）：終了0。

## 4. 差分の範囲と仕様反映（検証項目6）

- `git diff --stat 617930b 912aadd` の変更は13ファイル。製品コードは office-core の5ファイル（`edit/structured.rs`、`json.rs`（コメントのみ）、`markdown/mod.rs`、`markdown/parse.rs`、`model/block.rs`）。ほかは試験（`tests/codec.rs`、`tests/package.rs`、`office-web/src/http/tests.rs`）と文書（`FORMAT_SPEC.md`、`docs/README.md`、`BATCH73_INSTRUCTIONS.md`、`WORKLOG.md`）、公開スキーマ `docs/schemas/office-file.json`。
- 公開スキーマの変更は `$defs.block.properties.type` に `not: {enum: ["plugin.", "x-"]}` を加えた4行だけ。ほかのスキーマ（`mcp-tools.json`、`workflow-state.json`、`document-acl.json`、`agent-scope.json`、`signing-envelope.json`）と、office-mcp・office-pdf・desktop・services・experiments・Cargo の各ファイルには差分がない。
- 製品コードの変更は D-040 の3点に閉じている。(1) Serde のブロックデコードと .jmd のディレクティブ解析で接頭辞だけの名前を拒否する。(3) 保存前の欠落検査で、原本とモデルの両方が段落で、原本の attrs がちょうど `{}` の場合だけ省略形にそろえて比較する。(2) はスキーマ・ローダーとも第71版のままで要件を満たしていた（2.2 の実測で確認）。
- 既存試験の期待値の変更は2件。`packaged_json_edits_…` と `empty_arrays_do_not_mask_loss_…` で、段落 `attrs: {}` の拒否例を引用ブロックの `attrs: {}` に置き換えた。仕様変更（段落 `{}` の受理）にともなう更新で、欠落ガードの対照例は残っている。判定側の O1（引用ブロックに `attrs: {}`）でも、編集は 422（`/slides/0/blocks/0/items/2/attrs`）でファイルは全バイト一致だった。
- FORMAT_SPEC の反映は D-040 と一致している。
  - 1.7：接頭辞なしは標準専用、`keiri.summary` も `chart` と同じ扱い、`plugin.`・`x-` 単独は不正で .jmd にも適用。
  - 2.1：段落の `{}` と省略は同じ「属性なし」で、正規の書き出しでは省く。
  - 8.1：アセット attrs の追加は `x-` 付きに限り、`style` は拒否。
  - 8.3：読み込みでは名前空間外属性や接頭辞なしの未知種別を不透明保持し、接頭辞だけの名前はエラー。
- `docs/README.md` のスキーマ索引に `office-file.json` の行が加わり、FORMAT_SPEC の行数（547行）は実ファイルと一致した。

## 5. 留意（判定には影響しない）

- **D-040 が決定台帳にない：** `docs/DECISIONS.md` には D-039 までしかない（origin/main・共有ツリーとも）。FORMAT_SPEC は D-040 を4か所で参照しているが、内容の正本は現状 `docs/BATCH73_INSTRUCTIONS.md` の転記だけ。台帳への追記は監督側の作業と考える。
- **接頭辞の後が記号や空白だけの名前：** `plugin..`、`x--`、`plugin. `（末尾が空白）、`x-:` は、公開スキーマで受理され、読み込みでも開ける（各3配置で観察）。D-040 が名指しで禁じたのは接頭辞だけの2値なので抵触はしない。ただ、「実体のある名前」を文字種まで絞るかどうかは未決である。同じく、アセット属性 `x-` 単独はスキーマで拒否されるが、読み込みでは不透明保持で開ける（D-040 (2) の二層方針どおり）。
- **読み込みエラーの文言：** JSON の接頭辞だけの種別名は、エラーが `{"enum":["plugin.","x-"]} is not allowed …` のようにスキーマ断片のまま出る。.jmd 側の「extension block type needs a name after its prefix」と表現がそろっていない。位置は正確。
- **空オブジェクトの扱いは段落だけ：** 引用など段落以外の既知ブロックの `attrs: {}` は、引き続き実編集時に欠落ガードで 422 になる（O1）。D-040 の範囲どおりだが、利用者から見ると段落とそれ以外で挙動が分かれる。
