# 第69バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の `d2cbffc9525fdbf36dbc10e35343704117f6d805`（第69バッチの反映記録コミット）。範囲は次のとおり。

- 起点：第68バッチ判定記録 `88e986e30727b2943849d996d10a54af96920d7a`
- 指示書 `1b59dee0b9360c9e0c7c4e61b232c5136b26cfd1`（docs/BATCH69_INSTRUCTIONS.md のみ）
- 仕様反映 `d28b677ce76bc8e28be16a2dc5118de46a0b17de`（Apply the five D-039 specification cuts for batch 69）
- 反映記録 `d2cbffc9525fdbf36dbc10e35343704117f6d805`（WORKLOG.md のみ）

3コミットは起点から一直線に並ぶ（`git rev-list --parents` で確認）。判定開始時の `git ls-remote origin refs/heads/main` は `d2cbffc` で、判定中に main は進んでいない。

判定は [第69バッチ指示書](BATCH69_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。正本との照合には、監督側正本の写し `target/batch69/DECISIONS_D038_D039.md` と `target/batch69/CUT_LIST.md` を入力として使った。実装者のその他の記録（`target/batch69/` の JSON・ログ）は照合の相手として読んだだけで、判定の根拠にはしていない。

結果の要約:

- **正本の収録：** `docs/CUT_LIST.md` は正本の写しとバイト単位で一致した。`docs/DECISIONS.md` は、起点の同ファイルに正本の D-038・D-039 をそのまま連結したものとバイト単位で一致した。
- **5件の本文反映：** 段組み、シート範囲のライブ埋め込み、フォーム作成、フォルダ権限の継承の遮断、Git 上の CRDT マージツールの5件が、FORMAT_SPEC・REQUIREMENTS・AUTH_SPEC・COLLAB_SPEC で「作らない」と読める形に書き換わっていた。旧定義の残存は0件。新しい参照先（FORMAT 1.8・2.3・3.4、COLLAB 第7章、表「計測結果」）はすべて実在し、dangling は無かった。共同編集の CRDT 採用（二層構造）は変わっていない。
- **差分の範囲：** 起点から対象 HEAD までに変わったのは、許可された8ファイルだけだった。本番コード・試験コード・manifest・ロックファイル・字体ファイルの差分は0件。WORKLOG.md は追記のみ（削除行0）。
- **回帰：** 実装者の記録（製品 release 254件、デスクトップ6件×2構成、サービス39件、共同編集79件、失敗・無視0、fmt差分0、clippy警告0）は、ログの再集計と一致した。判定側では fmt 3件と共同編集の試験・Clippy を再実行し、記録と同じ結果を得た（下記4）。コード差分が0件なので、それ以外の試験は再実行していない。

判定を変えない留意を末尾に挙げる。

## 判定の方法

- **作業環境：** GitHub の main を `target/checker69/repo` に新しくクローンした。HEAD は `d2cbffc`、追跡差分0件の状態から始めた。実装者の作業クローン（`target/batch69/main`）には触れていない。
- **一時領域：** `TMPDIR=/tank/userdata/codex-tmp`。
- **再実行の条件：** `CARGO_HOME=target/checker62/cargo`、`--locked --offline`。共同編集の出力先は新しい `target/checker69/collab`（ビルド出力の流用なし）。ログと終了コードは `target/checker69/log/`。

## 受け入れ条件ごとの確認

### 1. D-038・D-039 の収録と CUT_LIST の一致

~~~bash
src=target/batch69            # 監督側正本の写し
cmp "$src/CUT_LIST.md" docs/CUT_LIST.md
git show 88e986e:docs/DECISIONS.md | cat - "$src/DECISIONS_D038_D039.md" | cmp - docs/DECISIONS.md
cmp "$src/INSTRUCTIONS.md" docs/BATCH69_INSTRUCTIONS.md
~~~

| 照合 | 結果 | SHA-256 |
|---|---|---|
| CUT_LIST.md（正本の写し vs 収録版） | 一致（差分0） | `2d5aa8946d798bb1215f41f7bc434bbfd1c3ef08a8ae22179f161efd3836acba`（両方） |
| DECISIONS.md（起点＋正本 D-038/D-039 vs 収録版） | 一致（差分0） | 正本断片 `7beb90b0e6c98e15c23f5d5f42a79abb1a444c367ba4eee6bac7f3df215a5d0b` |
| 指示書（監督側の写し vs docs/BATCH69_INSTRUCTIONS.md） | 一致 | — |

- 台帳の見出しは D-031 の次に D-038、D-039 が並ぶ。D-032〜D-037 は未収録のままで、これは指示書の範囲外として扱った（留意1）。
- 正本断片の末尾は改行1つで、収録版の末尾と一致した。

### 2. D-039 の5件の本文反映と相互参照

起点 `88e986e` の4本文に対して、旧定義の文言を grep で確認した。対象 HEAD では、旧定義の文言はどれも見つからなかった（実装者の検索パターンに加え、判定側では `columns|段組|embed|埋め込|フォーム|継承|遮断|マージ` で4本文と docs/ 全体を広く検索し、ヒットを1件ずつ文脈で読んだ）。

| 対象 | 起点の記述 | 対象 HEAD の記述 | 残存語の文脈 |
|---|---|---|---|
| 段組み | FORMAT 3.3 `::: columns`（段組み、childrenを列に割る） | 「段組みのディレクティブは設けない。横並びは2列の表（3.4）かレイアウト側で表す（D-039）」 | FORMAT 内の `columns` は残り2件とも .jsheet の列定義（4.3 の `"columns"`、4.4 の `grid.columns`）。MCP_SPEC・COLLAB_STRUCTURED_EDITING の `columns` も表計算の列。段組みの意味では使われていない |
| シート範囲のライブ埋め込み | FORMAT 2.3 embed「シートの一部を文書に埋め込む等」、3.3-7 `{{embed:sheet=… view=range:…}}`「値は参照であり複写ではない」、3.4「.jsheet を embed」、3.6 の例、4.6「.jmd の差込欄から参照」 | 2.3：embed はアセット参照用、シート範囲のライブ埋め込みは扱わず3.4に従って複写。3.3-7：同梱アセットの相対パス参照（1.8）とシート値の生成時複写。3.4：生成時に本文・パイプ表へ複写し、元シートを更新しても変わらない。3.6：例をパイプ表＋caption に置換。4.5・4.6：生成時に名前を解決し値を複写 | `embed:sheet` `view=range` は0件。残る「埋め込み」は PDF のフォント・メタデータ・署名材料の埋め込みで別物。アセット参照（1.8 の `assets/<ULID>.<拡張子>`）とは区別されている |
| フォーム作成 | REQUIREMENTS 6.8「フォーム作成（データを表計算へ連携）」 | 「フォーム作成と回答収集は本体の対象外とする。入力は表計算への直接入力と MCP で受ける（D-039）」 | 他の「フォーム」は「プラットフォーム」の語の一部のみ |
| フォルダ権限の継承の遮断 | AUTH 4.1「取り消し方向の上書き（継承の遮断）は、所有者と管理者だけが行え…」 | 「継承した付与と直接付与の和集合だけで決める。deny なし」「継承の遮断は認めない（D-039）。`inherit` は `true`。見せない文書は付与が及ばないフォルダに置く」 | 4.1 見出し「階層と継承」と改訂履歴の「継承」は継承そのもの（存続）を指す |
| Git 上の CRDT マージツール | COLLAB 第1章の表「Git のマージに委ねる：補助として採用」、第7章（CRDT を2つ構築、祖先、ブロックID対応付け、マージ報告書） | 第1章：「Git の行マージ：競合箇所を明示し利用者が解消（第7章）」。第7章：行マージ＋競合マーカーで両方の変更を示し利用者が解消。「CRDT で統合するマージツールは作らない（D-039）」。改訂履歴に「（D-039 で廃止）」 | 第2〜6章の「マージ」は CRDT 編集層の文字単位マージで、D-039 の対象外 |

- **CRDT 採用（二層構造）が不変であること：** COLLAB_SPEC の差分は第1章表の1行、第7章、改訂履歴の3か所だけだった。第0章の採用方針、第2〜6章、第8〜10章は無変更。
- **参照先の実在：** FORMAT 1.8（パッケージ方式・`assets/`）、2.3、3.4（表）、COLLAB 第7章の見出しは実在した。3.6 の `{{ref:table:計測結果}}` に対し、同じ例の中に `{caption="計測結果"}` の表が1件ある。REQUIREMENTS の別紙6紹介も「行マージと競合箇所の明示」に更新されていた。
- **D-039 本文の節番号：** D-039 は FORMAT 2.3・3.3、REQUIREMENTS 6.8、AUTH 4.1、COLLAB 第7章を指す。いずれも対象 HEAD に実在し、該当の「作らない」記述がある。

### 3. 差分の範囲（コード差分0）

~~~bash
base=88e986e30727b2943849d996d10a54af96920d7a
allowed=(WORKLOG.md docs/{BATCH69_INSTRUCTIONS,FORMAT_SPEC,REQUIREMENTS,AUTH_SPEC,COLLAB_SPEC,DECISIONS,CUT_LIST}.md)
outside=(.); for f in "${allowed[@]}"; do outside+=(":(exclude)$f"); done
git diff --exit-code --stat $base HEAD -- "${outside[@]}"   # 終了0、出力0
git diff --check $base HEAD                                  # 終了0
git diff --name-only $base HEAD | grep -cE '\.(rs|py|ts|js|toml|lock|otf|ttf|json)$'   # 0
~~~

- 変更ファイル：M WORKLOG.md、M docs/AUTH_SPEC.md、A docs/BATCH69_INSTRUCTIONS.md、M docs/COLLAB_SPEC.md、A docs/CUT_LIST.md、M docs/DECISIONS.md、M docs/FORMAT_SPEC.md、M docs/REQUIREMENTS.md の8件（+238/−19）。
- コミットごとの内訳：`1b59dee` は指示書1件、`d28b677` は7件、`d2cbffc` は WORKLOG.md 1件。
- WORKLOG.md の削除行は0（追記のみ）。

### 4. 回帰の維持

**実装者の記録との照合：** `target/batch69/log/*.rc` は15件すべて0。ログの `test result:` 行を判定側で再集計した結果は次のとおりで、`regression-summary.json` と WORKLOG の表に一致した。

| 対象 | ログ再集計（成功/失敗/無視） | 記録 |
|---|---|---|
| 製品 release（20バイナリ） | 254 / 0 / 0 | 254 / 0 / 0 |
| デスクトップ GUI 有効 | 6 / 0 / 0 | 6 / 0 / 0 |
| デスクトップ GUI 無効 | 6 / 0 / 0 | 6 / 0 / 0 |
| サービス | `Ran 39 tests in 1055.251s` / `OK` | 39 / 0 / 0 |
| 共同編集 | 79 / 0 / 0 | 79 / 0 / 0 |
| Clippy（製品・デスクトップ2構成・共同編集） | 各ログの `warning` 行 0 | 0 |

**判定側の再実行（対象 HEAD `d2cbffc` の判定クローン）：**

| 対象 | 結果 |
|---|---|
| 製品 `cargo fmt --all --check` | 終了0、出力0 B |
| デスクトップ fmt | 終了0、出力0 B（`rustfmt --check --edition 2024` を追跡中の `crates/office-desktop/**/*.rs` 4本に直接適用。`cargo fmt --manifest-path` は判定クローンが外側の作業ツリーの workspace に入るため実行できない。留意5） |
| 共同編集 `cargo fmt --check` | 終了0、出力0 B |
| 共同編集 `cargo test --locked --offline` | 終了0。10結果行の合計 成功79・失敗0・無視0・measured 0・filtered out 0（2026-12-07 15:10:31Z–15:15:59Z、新規出力先でビルドから実行） |
| 共同編集 `cargo clippy --all-targets -D warnings` | 終了0、`warning`・`error` 行0（〜15:20:05Z） |

製品 release・デスクトップ・サービスの試験と製品 Clippy は再実行していない。理由は、起点からのコード・試験・manifest・ロックファイルの差分が0件（上記3）であり、第68バッチ判定で判定側が `041e9f9` に対して全量を再実行し、同じ件数を得ているため。`041e9f9..d2cbffc` の差分も WORKLOG.md と docs/ 配下だけで、コードは同一である。

## 留意（判定は変えない）

1. **D-032〜D-037 が台帳に未収録。** D-038 は D-033・D-035・D-036・D-037 を、CUT_LIST は D-033・D-035・D-036・D-037 を参照するが、リポジトリの `docs/DECISIONS.md` には D-031 の次に D-038 が来る。指示書は D-032〜D-037 を範囲外としており、本バッチの不備ではない。別バッチでの収録が必要。
2. **D-031 と D-038 の間に空行が無い。** 起点のファイル末尾（改行1つ）に正本断片（見出しで始まる）を指示どおりそのまま連結した結果。Markdown の表示は崩れない（見出しとして解釈される）。次に台帳を触るときに空行を入れるとよい。
3. **スキーマに旧仕様が残る。** `docs/schemas/office-file.json` のブロック種別の列挙に `columns` が残り、`embed` の attrs も制約されていない。`docs/schemas/document-acl.json` の `inherit` は `boolean` のままで、AUTH 4.1 の「`inherit` は `true` とする」を型で強制していない。本バッチの許可ファイル外なので変更しないのが正しい。未知種別は保持する設計（FORMAT 1.6）なので矛盾は実害にならないが、スキーマ追随のバッチを別に立てるとよい。WORKLOG もこの点を明記している。
4. **実装側の旧仕様の名残。** `crates/office-web/ui/app.ts` は `columns` と `embed` ブロックを描画する分岐を持つ。`tests/fixtures/` にも旧表記がある（WORKLOG 記載）。コード差分0が本バッチの条件なので残っているのは正しいが、仕様と実装を合わせる作業が後続で要る。
5. **判定クローンの位置とデスクトップ fmt。** 判定クローンを作業ツリーの `target/` 下に置いたため、`crates/office-desktop` の `cargo fmt` が外側の `Cargo.toml` を workspace と誤認して失敗した（第68バッチ判定でも同じ事象）。`rustfmt` を直接当てて確認した。
6. **docs/README.md の索引。** `CUT_LIST.md` が索引に載っておらず、COLLAB_SPEC.md の行数表記（120行、現在118行）も古い。本バッチの許可ファイル外。

## push の確認

判定記録コミット（本ファイルの追加のみ）を main へ push した後の三者一致（`git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定クローンの HEAD）は、`target/checker69/push-verification.txt` に時刻 UTC とともに記録する。判定記録コミット自身のハッシュはこのファイルには書けないため、`git log -1 -- docs/REVIEW_BATCH69.md` で確認できる。
