# 第76バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第76バッチ（D-041 の反映：空の属性 `{}` を「属性なし」と同じに扱う規則を、全部の既知ブロックへ広げる）は、指示の検証項目1〜7をすべて満たす。根拠は、判定側で入力を作って再実行した実測値。実装者の WORKLOG と `target/batch76/` の記録は照合相手として読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 全既知ブロックの同扱い | 満たす（14種×2表現の28件で、スキーマ受理・読み込み・意味検証・無編集保存のバイト一致・Web 実編集200・保存値一致・再読込がすべて成功。引用内と notes に置いた56件も成功。第75版の同じ28件はスキーマ24・読み込み26・実編集200が15・422が11で、実装者の比較表と一致した。O1 は 422 から 200 に変わり、無編集保存は全バイト一致） |
| (2) 空でない attrs の検証不変 | 満たす（見出しの level 違反8件、attrs の型違反7件、アセット属性9件、種別名7件を含む48件で、第75版と第76版の出力を比べた。差は意図した2件だけで、拒否はすべて同じ位置・文言のまま） |
| (3) 未知ブロックの保持 | 満たす（attrs `{}` を持つ `plugin.`／`x-`／接頭辞なし未知名／旧 `columns`／参照元なし `embed` は、内部の `{}` まで含めて元の値のまま保存された。不透明ブロックの `{}` が同扱いで削られた例はない） |
| (4) 仕様明記 | 満たす（FORMAT_SPEC 2.1 に D-041 による拡張と 8.3 の不透明保持の例外を明記。DECISIONS.md の SHA-256 は `17a7e3ee…a8f71` で、起点とバイト一致） |
| (5) 試験固定 | 満たす（製品 release は276件から283件。第75の一覧からの削除は0件、追加は7件。段落の第73〜第75の試験は残っていて、すべて成功） |
| (6) 回帰 | 満たす（417件すべて成功。失敗・無視は0。fmt 差分0、clippy 警告0） |
| (7) 差分範囲 | 満たす（製品ソースは `edit/structured.rs` と `validation.rs` の2ファイルだけ。スキーマの変更は heading と embed の属性制約だけ） |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker76` に新しくクローンした。HEAD は `08b5f2187bbdbdc71e5f938d56887e18e8ab17bd`（第76の main 反映記録）で、指示の目安と一致した。判定記録を書く前の `ls-remote` でも origin/main はこのコミットのままで、作業ツリーの差分は0件だった。
- 回帰はクローン内の判定側ドライバーで実行した。依存キャッシュ（`target/checker62/cargo`）とツールチェーンは共有ツリーのものを使い、`--locked --offline` を付けた。TMPDIR は `/tank/userdata/codex-tmp/checker76-tmp`。
  - 最初の一括実行 `target/checker76/regress76.sh` は、release バイナリの作成（12:15:42Z、終了0）の直後に進まなくなった。このとき並行して比較ジョブ2件も動いていた。3件とも監督側が該当 PID を終了した。
  - その後は `target/checker76/step76.sh <段>` で段ごとに分けて再実行した。各段には `timeout` と `stdin=/dev/null` を付け、段ごとに終了コードと件数を確かめた。
  - 再実行時の観察として、マシンの負荷平均は約25で、cargo と Python は I/O 待ち（D 状態）が長かった。進まなくなった原因は、ディスク待ちと並行実行の重なりとみられる。再実行では全段が時間内に終わった。
- 第75版との比較には、第75判定の出荷用バイナリ（`ai-native-office-suite-checker75/target/checker75/ship`）と、第75時点の公開スキーマを使った。比較は同じ入力・同じパスで行った。
- 判定側の道具は `target/checker76/tools/` に置いた（追跡外）。入出力は `target/checker76/out/b75`・`out/b76`、ログは `target/checker76/log/` にある。
  - `blocks76.py`：14種×{`attrs:{}`, 省略}×配置{本文直下, 引用内, notes} の判定側入力を作り、スキーマ・読み込み・意味検証・Web 往復・再読込・モデル同値性を検査する。
  - `rej76.py`：拒否・保持の48件を検査する。
  - `normcmp.py`：エラー文中のパス差だけを正規化して比較する。
- 出荷用 release バイナリ3本の SHA-256 は、実装者の記録と一致した（office-mcp `78bd84df…`、office-inspect `ea40c47f…`、office-web `9b27d290…`）。回帰の後も `sha256sum -c` で3本とも OK だった。

## 2. 全既知ブロックの同扱い（検証項目1）

対象は14種：`heading, paragraph, list, list_item, quote, table, table_row, table_cell, image, code, divider, callout, embed, footnote`。この14種は、`BlockKind`（`columns` は `skip_deserializing` で JSON では不透明）と公開スキーマの標準種別 enum と一致する。

判定側の入力は次のように作った。
- 各種別を1ブロックずつ置き、隣に編集用の段落を置いた。
- `list_item` は `list`、`table_row` と `table_cell` は `table` の中に入れた。親には attrs キーを付けていない。
- 実編集は2種類行った。
  - 隣の段落のテキスト変更（全種別）。
  - 対象自身のテキスト変更（heading・paragraph・table_cell）。code と footnote は Web で読み取り専用のため、自身の編集は第75・第76とも両表現で 422 になる。これは属性とは無関係なので対象外とした。
- 期待値は、原本から対象ブロック直下の `attrs:{}` だけを除き、変更したテキストを反映した JSON 全体とした。不透明に読む `embed` では `{}` を残す。

| 28件（本文直下）の検査 | 第75版 | 第76版 |
|---|---:|---:|
| 公開スキーマ受理 | 24 | 28 |
| office-inspect 読み込み成功 | 26 | 28 |
| 意味検証の問題0件 | 26 | 28 |
| 無編集保存200・全バイト一致 | 26 | 28 |
| 隣の段落の実編集200・保存値が期待どおり | 15 | 28 |
| 同 422（`… attrs が失われます。`） | 11 | 0 |
| 自身の実編集200（heading・paragraph・table_cell の6件） | 3 | 6 |
| 編集後の再読込（inspect 終了0・問題0、Web 再起動後のモデル一致） | — | 28 |

- 第75版の不合格は次のとおり。
  - 見出しの2表現：スキーマ拒否、読み込み失敗。
  - `embed` の2表現：スキーマ拒否。
  - 段落・見出し・埋め込みを除く11種の `{}`：実編集が 422。
- 同値性：`GET /api/document` のモデル（`content_hash` を含み、`file_name`・`revision` だけを除外）は、13種で `{}` 版と省略版が完全に一致した。`embed` だけは一致しない。参照元を持たない `embed` は 8.3 に従って不透明に保持され、明示された `{}` が残るためで、FORMAT_SPEC 2.1 の記述どおり。保存後の対象ブロックは、13種で `attrs` キーなし、`embed` の `{}` 版だけ `{}` が残った。
- 同じ検査を引用内と notes に置いた56件でも行い、全件成功した（`out/b76/blocks-quote-notes.out`）。
- 第73判定の Web 往復31件（`web73.py`、入力・期待とも第75判定のまま）を第76版で再実行した。
  - `legacy` 14件と `prev72` 10件は、出力が第75判定と `cmp` で一致した。
  - `web` 7件で変わったのは O1（引用 `attrs:{}`）だけだった。O1 は、第75版では無編集保存200・実編集422・原本保持だった。第76版では無編集保存200・全バイト一致で、実編集は200になった。保存後の JSON は、原本から引用 `01KCHECKER7300000000000015` の `attrs:{}` だけを除き、指定段落のテキストを変えたものと一致した。保存後の inspect も終了0だった。

## 3. 空でない attrs の検証不変（検証項目2）

`rej76.py` の48件を第75版と第76版で実行し、出力を比べた（パスは伏せ字。`out/b75/rej.out`、`out/b76/rej.out`）。46件は出力が一致した。

| 群 | 内容 | 結果（両版で同じ） |
|---|---|---|
| 見出し level | `level` が 0・7・`"1"`・1.5・null・-1、`{"style":…}` のみ、`{"x-acme:k":1}` のみ | スキーマ拒否、読み込み失敗（同じ行・列・JSON Pointer・文言） |
| 見出し正常 | `{"level":1}`、`{"level":6,"style":"h"}` | 受理。実編集200で属性は元のまま |
| attrs の型 | heading・quote・paragraph・list の null・`[]`・`""`・0 | スキーマ拒否、読み込み失敗。embed の null・`[]` は従来どおり不透明に開く |
| 既知の非空属性 | quote `style`、list `ordered`、code `language`、callout `kind`、`{"style":{}}`、`{"x-acme:k":{}}` | 受理。実編集後も属性は元のまま（入れ子の空オブジェクトを含む） |
| アセット属性（D-040 第2項） | 正規・caption・`x-plugin:style` は受理。`style`・`x-`・source なし・不正な source・数値の caption・旧 `view` 形はスキーマで拒否 | 読み込みは寛容に開き、元の値のまま保存 |
| 種別名（D-040 第1項） | `plugin.`・`x-`（`{}`／省略）は読み込みでエラー。`plugin.a`・`x-a` は受理。`chart`・`keiri.summary` はスキーマで拒否し、読み込みでは不透明に保持 | 同じ |

差のあった2件は、どちらも D-041 で意図された変化。

1. `U-embed-empty-child`（`embed` に `attrs:{}` と子）：公開スキーマが受理に変わった。読み込み・実編集・不透明保存は両版で同じ。
2. `U-quote-holds-plugin`（引用 `attrs:{}` の子が `plugin.acme` `attrs:{}`）：実編集は 422 から 200 に変わった。保存では引用直下の `{}` だけが省かれ、子の `plugin.acme` の `attrs:{}` は残った。

さらに、第74判定の行列262件（`run74.py`）と第73判定の行列84件（`matrix73.py`）を第76版で再実行した。
- 262件：第75判定の出力に対し、パス表記を正規化したうえで差異0。ミスマッチ0。
- 84件：同じパスで実行した第75版の出力とバイト一致。ミスマッチ0。

見出しの必須項目の扱いは、意図どおり変わっている。空の attrs と省略形は受理に変わり、空でない attrs の `level` 必須と1〜6の整数制約は変わっていない。指示書の対象（見出しを含む全部の既知ブロックで、`{}` と省略を受理する）に照らすと、この変化は必然である。

## 4. 未知ブロックの保持（検証項目3）

- `attrs:{}` を持つ `plugin.acme`、`x-acme`、`chart`、`columns`、`embed`（子つき）、`embed`（`style:{}`）、および属性省略の `plugin.acme` を試した。その内部には `attrs:{}` の引用と段落、拡張値の中の `{"attrs":{}}` を入れた。両版とも、無編集保存は全バイト一致、隣の段落の実編集は200で、保存結果は原本とテキスト変更以外が一致した（内部の `{}` もすべて残った）。
- 既知ブロックの子にある不透明ブロックの `{}` も残る（3の差分2）。
- 第74判定の .jmd 往復81件（`jmdweb74.py`）は、出力が第75判定とバイト一致した。81件中1件の失敗は、第74以来既知の `plugin. a` を開くときの拒否。
- 第73判定の旧形式14件（第70R の旧 embed 5形を含む）と第72由来10件も、出力が第75判定とバイト一致した（2を参照）。

## 5. 仕様明記（検証項目4）

- FORMAT_SPEC 2.1 の `attrs` の項は、次の内容に改められた。
  - D-040 第3項で段落に定めた規則を、D-041 で全部の既知ブロックに広げたこと。
  - 読み込み・検証・編集の各段階で、`{}` と省略をともに「属性なし」として受理し、正規の JSON では省略すること。
  - 8.3 の不透明保持に該当するブロックでは、明示された `{}` を保存すること。
  
  旧記述の「JSON の段落（`paragraph`）では」という段落限定の書き方は残っていない。2.3 の heading（属性を指定するときだけ `level` が必須）と embed（属性なしの表現は 2.1 に従う）も、実挙動と一致する。
- `docs/DECISIONS.md` の SHA-256 は `17a7e3eeee11435441314532df62a73dc32adfdcc2379ea18e2a5de91d3a8f71` で、起点 `083725d` からの差分は0。D-040 の本文は書き換えられていない。
- `docs/BATCH76_INSTRUCTIONS.md` は、支給原本 `target/batch76/INSTRUCTIONS.md` と `cmp` で一致した。

## 6. 試験固定（検証項目5）

`cargo test --release -- --list` の一覧（283件）を、第75判定の一覧（276件）と比べた。削除は0件、追加は次の7件。

| crate | 試験 | 内容 |
|---|---|---|
| office-core | `empty_attrs_validate_for_every_standard_block_type` | スキーマの enum から14種を取り、省略と `{}` でスキーマ・読み込み・意味検証・正規保存の同値を確認する（embed は不透明保持） |
| office-core | `nonempty_heading_attrs_still_require_a_valid_level` | 空でない見出し属性の拒否と受理 |
| office-core | `edit::structured::tests::empty_attrs_on_an_opaque_source_block_are_protected_even_if_retyped` | 原本の不透明ブロックの `{}` の保護（負例） |
| office-web | `empty_attrs_allow_a_web_edit_and_reopen_for_each_standard_block` | 14種それぞれで HTTP 実編集200、保存、再取得 |
| office-web | `empty_attrs_inside_opaque_blocks_survive_an_adjacent_web_edit` | 不透明ブロック内の `{}` の保持 |
| office-mcp | `empty_attrs_in_document_edits_preserve_legacy_blocks` | `doc_insert_block` で `{}` 付きの引用を挿入し、再起動後に読み戻す |
| office-mcp | `empty_attrs_in_rich_cells_survive_a_second_mcp_edit` | 14種をリッチセルに書いて往復させる |

- 既存試験の変更は、意図した挙動変更に合わせた期待値の反転だけだった。
  - `codec.rs`：embed の `{}` と省略をスキーマ受理に変えた。
  - `package.rs`：引用 `{}` を含む実編集を、失敗から成功に変え、保存値と検証も確認するようにした。
  - `http/tests.rs`：`empty_arrays_do_not_mask_loss_of_other_source_data` から引用の422を除いた。数式列の422と原本保護は残っている。
- 段落の既存試験（第73〜第75）はすべて残っていて成功した：`empty_paragraph_attrs_have_the_same_model_and_canonical_bytes_as_omitted_attrs`、`http::tests::empty_paragraph_attrs_allow_a_web_edit_and_preserve_opaque_empty_objects`、`http::tests::slide_with_explicit_empty_notes_keeps_original_bytes_until_a_paragraph_changes` など。

## 7. 回帰（検証項目6）

2026-12-08T12:08Z〜13:14Z に、`step76.sh` で段ごとに実行した。全段の終了コードは0。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 283 | 0 | 0 | 20個の結果行の合計。measured・filtered out は0。`--list` も283件 |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| 共同編集 | 79 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1455.033s` `OK`。skip なし |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 公開スキーマ（`node --test schema-unicode.test.cjs`） | 1 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 417 | 0 | 0 | 第75の410件から +7 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`smoke.py`）：終了0。

## 8. 差分の範囲（検証項目7）

`git diff --numstat 083725d 08b5f21` の変更は11ファイル。

| ファイル | 追加／削除 | 内容 |
|---|---:|---|
| `crates/office-core/src/edit/structured.rs` | 25／2 | 正規省略の許可を、段落だけから「原本とモデルで種別が一致し、両方の属性が空の既知ブロック」に広げた。単体試験1件 |
| `crates/office-core/src/validation.rs` | 1／0 | 見出しの level 検査を、空でない attrs だけに適用 |
| `docs/schemas/office-file.json` | 4／10 | heading（`attrs` 必須を外し、`minProperties: 1` のときだけ `level` を必須に）と embed（`attrs` 必須を外し、`minProperties: 1` のときだけ `assetEmbedAttrs` を適用）。構造比較でも、変更は `$defs/block/then/allOf/0`（heading）と `allOf/1`（embed）の中だけ |
| `docs/FORMAT_SPEC.md` | 3／3 | 2.1・2.3 |
| 試験5ファイル | — | 6のとおり |
| `docs/BATCH76_INSTRUCTIONS.md`、`WORKLOG.md` | 45／0、74／0 | 指示書と作業記録 |

これ以外の `crates/*/src`、services、experiments、Cargo の各ファイル、ほかのスキーマ定義には差分がない。挙動の変化は、2・3の比較で見えた意図した差（O1 と同種の `{}` の実編集、見出し・embed の `{}`／省略の受理）だけだった。

## 9. 留意（判定には影響しない）

1. **MCP の `doc_insert_block` による .jmd 新規生成：** JSON から新しい .jmd 構文を生成すると、見出し・リスト・コードが `attrs:{}`・省略のどちらでも `validation_failed` になる。この件は指示どおり対象外とする。第75と成否が一致する既知の未決論点で、WORKLOG の要確認に残っている。
2. **level のない見出しの解釈：** D-041 によって、属性なしの JSON 見出しが受理されるようになった。この見出しを何レベルとして扱うかは、仕様に書かれていない。コード上の扱いは次のとおりで、揃っていない。
   - Web 表示（`app.ts`）と PDF（`office-pdf/src/document.rs`）はレベル1として扱う。
   - `operations::heading_level` は `None` を返すため、MCP の見出しアウトライン（`office-mcp/src/read.rs`）では見出しとして数えられない。
   - .jmd への書き出しは `invalid heading level` で失敗する（留意1と同じ根）。
   
   既定のレベルを仕様で決めるかどうかは、監督側の判断事項。
3. **`embed` の `{}` は正規化されない：** 参照元を持たない `embed` は不透明に保持されるため、`{}` と省略は両方とも受理されるが、モデルと保存形は一致しない（`{}` が残る）。FORMAT_SPEC 2.1 の例外規定どおりで、指示書の「同扱い」（受理され、422 にならない）は満たしている。ただし、他の13種と違って `content_hash` も分かれる点には注意が要る。
4. **D-041 の台帳収録：** 公開台帳 `docs/DECISIONS.md` は D-040 までで、D-041 の本文はない。台帳への収録は監督側の確認事項（指示どおり NG の根拠にはしない）。
5. **一括回帰の停止：** 1の作業条件に書いたとおり、最初の一括実行は並行ジョブと重なって進まなくなり、監督側が終了した。製品の不具合を示すものではなく、段ごとの再実行では全段が成功した。今後の判定でも、段ごとに分けて実行し、`timeout` を付けることを勧める。
