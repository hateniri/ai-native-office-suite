# 第82バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第82バッチ（業種別パッケージの取り込み・検証・登録の実装。PACK_SPEC §9・§10）は、検証項目1〜9をすべて満たす。根拠には判定側で測り直した値だけを使った。実装者の WORKLOG と `target/batch82/` の記録は照合のために読んだだけである。

| 検証項目 | 結果 |
|---|---|
| (1) §9 取り込み検証の完全性 | 満たす。判定側の負例55件はすべて HTTP 422 で拒否された。どの負例でも、拒否後の有効版 1.0.0・リビジョン1 は変わらなかった。対象は識別3条件、ZIP 構造・パス、リンク・特殊ファイル・実行ビット・暗号化・未対応圧縮・入れ子、宣言サイズと実バイトの上限 |
| (2) 目録と実体の一対一、SHA-256 | 満たす。同一パスの重複は、同じ SHA・異なる SHA のどちらも拒否された。未記載・欠落・不一致・大文字・末尾改行も同様。第81留意3は解消した |
| (3) 内容検証と実行可能物の拒否 | 満たす。別名の ELF/MZ、スクリプト、マクロ、実行フック、プラグインのロード指示、外部画像の自動取得、`javascript:` リンク、`<script>` は、ハッシュを計算し直しても全体拒否された。第81留意4は解消した。検証を省く登録経路はない |
| (4) §10 登録・更新・取り外し | 満たす。冪等、同版別内容の拒否、新版への一括切り替え、降順への自動切り替えなしを確認した。取り外し後（登録 DB ファイルを消した状態を含む）も、生成文書の再表示・保存・承認・確定 PDF が使えた。取り込み時にファイル・状態 DB は作られない |
| (5) 利用可能化 | 満たす。委任状パッケージは web で取り込むと MCP の一覧に現れた。そこから generate、validate_form、プリセットによる workflow_start（48h/72h）ができた。更新・取り外し後も同じ文書が使えた |
| (6) 文書側入口 | 満たす。office-inspect はマジック判別を維持している（FORMAT_SPEC 1.8）。実例は `.choba-pack` でも `.jmd` でも終了コード1で拒否された。文書 ZIP を `.choba-pack` に改名すると文書として開いた。WORKLOG に理由があり、常設試験で固定されている |
| (7) 未知フィールドの保持 | 満たす。`pack_version` 1.9 と未知の説明値を持つパッケージは受理され、原本と同じバイトで保存された。編集の書き戻しは常設試験で固定されている |
| (8) 回帰 | 満たす。473件すべて成功し、失敗・無視は0。fmt 差分0、clippy 警告0。ワークフローサービスは初回で39件すべて成功し、タイムアウトの再発はなかった |
| (9) WORKLOG と push | 満たす。置き場、文書側入口、回帰の記録がある。判定開始時の三者は `7ff2dde` で一致した |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker82` に新しくクローンした。HEAD は `7ff2dded448fdfe851d160e9224fc06541f70b5a` で、指示の目安と一致する。作業ツリーの差分は0件だった。
  - 祖先関係は `cd78c19`（第81判定 OK）→ `0d26a64`（指示書）→ `7ff2dde`（実装）。
  - 実装コミットは36ファイル、+3,982/−106 行。
- 回帰には判定側のドライバー `target/checker82/step82.sh <段>` を使い、`all82.sh` で全段を順に実行した（追跡外）。第81判定の `step81.sh` から、作業場所だけを変えている。
  - 各段に `timeout` と `stdin=/dev/null` を付けた。
  - `--locked --offline` を付け、`TMPDIR=/tank/userdata/codex-tmp/checker82-tmp` を指定した。
  - ビルド出力は新しいディレクトリに出し、実装側のキャッシュは使っていない。
- 実行期間は 2026-12-09T07:09Z〜08:35:12Z。
- 出荷用バイナリの SHA-256 は次の3件。実装側の `target/batch82/shipping.sha256` と3件ともバイト一致した。全段の終了後に `sha256sum -c` で再照合し、3件とも OK だった。
  - office-mcp：`4f778d21…2947`
  - office-inspect：`29c873cd…7bb8`
  - office-web：`1080d288…0979`
- 判定側の独立プローブは次の3本（追跡外）。結果は同じディレクトリの JSON とテキストにある。
  - `target/checker82/probe/web_probe.py`：出荷用 office-web の HTTP API に対するブラックボックス試験
  - `mcp_probe.py`：web で取り込み、実 MCP で使う E2E。MCP の送受信だけ既存のハーネスを借り、判定条件は判定側で書いた
  - `unknown_probe.py`：未知フィールドと将来の minor を取り込む試験
  - ZIP は判定側の最小 ZIP 書き出し器で作った。ヘッダー・属性・圧縮方式・サイズ欄を自由に書き換えられる。

## 2. §9 取り込み検証（検証項目1〜3）

### 2.1 製品コードの確認

- 入口は `office_core::pack::Registry::import` の1本だけである。office-web の `POST /api/templates/packs/<名>` はこれを呼ぶ。MCP は `Registry::list/get`（参照）だけを使い、取り込みの入口を持たない。このため検証の二重実装はない。
- `Registry::get/list` は、保存された BLOB を参照のたびに `Pack::read` で検証し直す。さらに、登録時の指紋と一致するかを確かめる。
- `archive.rs` の検査は次の4段階。
  1. 拡張子（`.choba-pack` で終わること）と ZIP マジック
  2. 中央ディレクトリの重複名
  3. 各エントリのパス許可リスト、ディレクトリ・暗号化・unix mode（通常ファイル以外と実行ビット）・圧縮方式（stored/Deflate のみ）
  4. ローカルヘッダーと中央ヘッダーの照合、目録外のデータの有無、データ記述子の照合
- サイズは2段階で検査する。
  - 展開前：宣言サイズを、manifest 1 MiB・各収録物 64 MiB・残りの合計予算と比べる。
  - 実読み出し：`take(limit+1)` で読み、上限内に収まり、宣言と一致することを確かめる。
- `content.rs` の内容検査は次のとおり。
  - テキストの収録物（template・ai）が実行形式・アーカイブのシグネチャで始まる場合、または制御文字を含む場合は拒否する。
  - JSON の全階層で、実行・フック・自動取得・プラグインのロードを表すキーとタグ値を拒否する。
  - 外部の画像・埋め込み・`$ref`、`javascript:`・`vbscript:`・`data:` のリンクを拒否する。HTML タグは許可リスト以外を拒否する。
  - 式関数は許可リストで検査する。
  - テンプレートは単体の文書として読み込み、`validate` を通す。拡張子・`format`・`format_version` が `schema_version` と一致しなければ拒否する。

### 2.2 判定側プローブ（出荷用 office-web、HTTP）

まず実例（`55b41f2d…70da8`、3,813バイト）を取り込んだ。結果は 200、1.0.0、リビジョン1。続けて負例55件を順に送った。すべて HTTP 422 で、エラーには該当パス・欄と理由が入っていた。各負例の直後に `GET /api/templates` を取得し、55件すべてで取り込み前の一覧と完全に一致した。ワークスペース内のファイル（文書）のハッシュも全件不変だった。

| 区分 | 負例と返ったパス・理由（抜粋） |
|---|---|
| 識別 | 次の7件。<br>・`x.zip` と大文字の `X.CHOBA-PACK`：拡張子 `.choba-pack` が必要<br>・先頭4バイトを壊したもの、gzip：ZIP マジックがない<br>・kind がない、kind が `choba-packs`：`manifest.json/kind`<br>・`image.jmd` を改名した文書 ZIP：`document.jmd` が許可されていない収録パス |
| ZIP 構造 | 次の11件。<br>・ZIP の重複エントリ：`duplicate ZIP member name`<br>・`/templates/…`、`templates/../…`、`templates\…`、ディレクトリエントリ：許可されていない収録パス<br>・symlink（0120777）、実行ビット（0100755）、FIFO、暗号化フラグ、bzip2（12）、LZMA（14）：通常ファイル・stored/Deflate のみ |
| 入れ子 | 次の3件。<br>・ai に ZIP を入れたもの：UTF-8 ではない<br>・`templates/inner.zip`：許可されていない収録パス<br>・ai に gzip を入れたもの：UTF-8 ではない |
| サイズ（宣言） | 次の5件は、いずれも「宣言サイズが展開上限を超えています」で拒否された。<br>・収録物の宣言が 64 MiB＋1<br>・manifest の宣言が 1 MiB＋1<br>・manifest の実体が 1 MiB 超<br>・ai の実体が約93 MB<br>・各約62 MB の様式5組で合計約310 MB の場合は、5件目の `ai/form-e.txt` で拒否 |
| サイズ（実バイト） | Deflate の宣言を10バイトに偽った収録物：「実際の展開サイズが上限または宣言と一致しません」 |
| 目録 | 次の9件。<br>・同一パス・同一 SHA の二重記載：スキーマの uniqueItems で拒否<br>・同一パス・異なる SHA の二重記載：`ai/delegation.txt: 目録のパスが重複しています`<br>・未記載、欠落、SHA 不一致、SHA の大文字表記、SHA の末尾改行<br>・manifest の JSON キー重複：`manifest.json/kind: duplicate JSON key`<br>・様式の役割の欠落 |
| 実行可能物（ハッシュは計算し直し済み） | 次の13件。<br>・ELF、MZ：単体の UTF-8 テキストが必要<br>・`#!/bin/sh`、`<script>` の AI 指示：自然言語の平文に限る<br>・`fields/…/macros`、`workflows/…/presets/0/on_start`、`checks/…/plugins{load}`、`manifest.json/auto_fetch`：実行・自動取得は収録できない<br>・テンプレートの外部画像：`…/6/content/0` 自動取得できない<br>・`<script>`：動作を含み得る HTML<br>・`javascript:` リンク：`…/href`<br>・未知の rule kind `run_script`：unknown variant<br>・`{"required":true}` を持つ未知の値：未知の必須動作 |
| 内容の照合 | 次の6件。<br>・`.jsheet` に jmd を入れたもの、`schema_version` 1.1：拡張子・文書形式・宣言された文書版が一致しない<br>・未定義の欄 `{{field:未定義}}`：テンプレートと欄の定義が一致しない<br>・graph_version 99、graph_id shell：未対応のグラフまたはグラフ版<br>・欄の型 binary：unknown variant |

- 判定側の release 実行で、関連する常設試験もすべて `ok` だった。
  - `import_checks_all_three_identifiers_without_format_fallback`
  - `inventory_requires_each_path_once_even_when_digests_differ`（同一パスについて、同じ SHA・異なる SHA の両方を試す）
  - `only_safe_regular_zip_members_with_consistent_headers_are_accepted`
  - `executable_content_rejects_the_entire_update_including_rehashed_payloads`
  - `fields_rules_and_workflows_validate_references_types_modes_and_versions`
  - `pack::archive::tests::declared_and_actual_lengths_share_per_member_and_cumulative_budgets`
- 検証を省く経路がないことを、次の3点で確認した。
  - 実例の `.choba-pack` とテンプレートの `.jmd` をワークスペースへ手で置いても、`file_list(kind="templates")` は空のままだった。
  - 常設試験 `manual_files_never_register_and_persisted_bytes_pass_the_same_validator` が成功した。この試験は、DB の BLOB を差し替えると参照時に拒否されることも確かめる。
  - office-web・MCP・コアのコードに、警告の承諾や信頼済み発行者で検証を省く分岐はない。

## 3. §10 登録・更新・取り外し（検証項目4）

判定側プローブの実測値を下表に示す（HTTP、同じワークスペース）。

| 操作 | 結果 |
|---|---|
| 同じ原本を2回取り込む | 2回とも 200 で、応答は同一。一覧は1件 |
| 同じ内容を Deflate で再圧縮して取り込む | 200、リビジョン1のまま、一覧1件（内容が同一なので冪等） |
| 1.0.0 で本文だけ変えたもの、1.0.0 に未知の欄だけ足したもの | どちらも 422 `manifest.json/version: 同じ配布版に異なる内容は登録できません`。一覧は不変 |
| 1.0.1 を取り込む | 200、リビジョン2。一覧は `[(1.0.1, 2)]` の1件で、旧版は残らない |
| 1.0.1 の後に 1.0.0 を取り込む | 422 `旧版へは自動的に切り替えません`。一覧は1.0.1のまま |
| 1.0.10 を取り込み、その後に 1.0.9 を取り込む | 1.0.10 は 200（リビジョン3）、1.0.9 は 422。版は成分ごとの数値順で比べている |
| 取り外し（DELETE） | 200、一覧は空 |
| 取り外し後に、1.0.1 の別内容を取り込む | 422。同版別内容の拒否は取り外し後も続く |
| 取り外し後に 1.0.0 を明示して取り込む | 200、リビジョン4。自動切り替えではなく、利用者が明示した取り込みである |

- 取り込みの前後で、ワークスペースのファイル一覧は変わらなかった。追加されたのは `.office-packs.sqlite3`（mode 0600）だけで、`.office-state.sqlite3` は作られない。つまり、マスタ・文書・実行状態は作成されない。
- 一括切り替えは、版の比較・同版の照合・有効版の差し替えを同じ IMMEDIATE トランザクションで行う作りになっている（`registry.rs`）。常設試験 `registry_serializes_racing_versions_and_never_exposes_mixed_components` が成功した。

## 4. 利用可能化の実測（検証項目5）

`mcp_probe.py` で、出荷用の office-web と office-mcp を同じワークスペースに対して動かした。

1. web で実例を取り込むと、200・1.0.0・リビジョン1になった。ワークスペースのファイル一覧は不変だった。
2. MCP の `file_list(kind="templates")` は、web の `GET /api/templates` と完全に一致した。`template_id` は `pack:01KBY400000000000000000000/delegation`、欄は4つ、プリセットは `review`。
3. `validate_form(rule_set="pack")` の結果は次のとおり。
   - 4欄を明示した場合：ok、issues・warnings ともに0
   - 日付 `2026-13-40` の場合：`validation_failed`、`/data/fields/日付`
4. `generate_from_template`（base_revision 1）で新しい文書ができた。中身は次の3点を満たした。
   - 4つの値がすべて入っている
   - `{{field:` が残っていない
   - 固定文「私は、次の事項を委任します。」がある
5. `workflow_start`（preset `review`、principal は alice）で承認が始まった。担当者は `[user:alice]`、graph_version は `"1"`。開始時刻からの期限は、手順が48時間、全体が72時間だった。
6. web で 1.0.1 を取り込むと、リビジョン2になった。生成済み文書のバイト列とワークフローの状態は、取り込み前と完全に一致した。古いリビジョンで生成しようとすると `revision_conflict` になった。
7. web で取り外すと、web と MCP の一覧がともに空になった。さらに `.office-packs.sqlite3` 自体を削除した。その状態で次を確かめた。
   - 新規生成は `validation_failed`（パッケージが登録されていない）
   - `doc_get` で再表示できた
   - `validate_form(document_id)` は ok で、生成時の4欄を返した
   - ワークフローの状態は不変
   - alice の承認が成功し、approved_hash は生成文書の content_hash と一致した
   - finalize で確定 PDF ができた（`%PDF-`、pdf_hash 一致）
   - `doc_update_meta` で保存でき、リビジョン2になった
   - office-inspect で開くと終了コード0
- web 画面での取り込み・表示・取り外しは、ブラウザー試験 `imports the published delegation template, displays its source and removes it` で確かめた。判定側の実ブラウザー実行で `ok` だった。
- 実装側の常設試験 `registered_delegation_survives_updates_removal_and_review`（pack_stdio.py）も、判定側の release 実行で成功した。

## 5. 文書側入口（検証項目6）

判定側でビルドした出荷用 office-inspect の結果は次のとおり。

| 入力 | 結果 |
|---|---|
| 実例 `a.choba-pack` | 終了コード1、`(manifest.json): missing field 'format'` |
| 実例を `b.jmd` に改名 | 終了コード1（同じ理由） |
| 文書 ZIP `image.jmd` を `c.choba-pack` に改名 | 終了コード0、`format: jmd` |

- この挙動は FORMAT_SPEC 1.8 のマジック判別と整合する。PACK_SPEC §2 の表（パッケージを文書として開くと拒否される）とも一致する。
- 取り込みの入口は、これとは独立に3条件をすべて確かめる（2.2の識別の行）。
- WORKLOG の「第81チェッカーの留意2〜4」の第1項に判断と理由がある。常設試験 `document_open_uses_magic_and_document_manifest_even_with_pack_extension` は成功した。第81留意2は解消した。

## 6. 未知フィールドの保持（検証項目7）

- `unknown_probe.py` で次のパッケージを作り、web で取り込んだ。
  - `pack_version` を `1.9` にした
  - manifest に未知の `homepage_note`（入れ子・配列あり）を加えた
  - workflows に未知の `x_display:{color, order:[3,1,2]}` とプリセットの `note` を加えた
  - ハッシュは計算し直した
- 結果は 200 で受理された。DB に保存された BLOB は、送った原本とバイト一致した。読み戻すと `pack_version` は `1.9`、`x_display` は `{'color':'blue','order':[3,1,2]}` のままだった。
- 編集した収録物だけハッシュを計算し直し、他の収録物は元バイトのまま書き戻すことを、常設試験で確認した。
  - `future_minor_and_unknown_values_round_trip_without_reserializing_other_members`：pack_version 1.27、未知値と配列順、編集時の他収録物のバイト一致
  - `original_document_major_is_checked_before_migration_and_pack_text_edits_preserve_others`
  - どちらも成功した。
- `edit_json` は `/pack_version` の書き換えを拒否する。オブジェクトや配列を丸ごと置き換えることも拒否する。どちらもコードで確かめた。

## 7. 回帰（検証項目8）

| 構成 | 第81 | 第82 成功 | 失敗 | 無視 |
|---|---:|---:|---:|---:|
| 製品 release | 320 | 337 | 0 | 0 |
| デスクトップ GUI 有効 | 6 | 6 | 0 | 0 |
| デスクトップ GUI 無効 | 6 | 6 | 0 | 0 |
| 共同編集 | 79 | 79 | 0 | 0 |
| ワークフローサービス | 39 | 39 | 0 | 0 |
| ブラウザー（Chrome 互換） | 3 | 4 | 0 | 0 |
| 公開スキーマ・決定台帳 | 2 | 2 | 0 | 0 |
| **合計** | **455** | **473** | **0** | **0** |

- 製品 release（`RUST_TEST_THREADS=2 cargo test --release --locked --offline --workspace --no-fail-fast`）は 07:17:51〜07:53:44Z に実行し、終了コード0。
  - `-- --list` の337件と成功した試験名を多重集合で比べ、完全に一致した。
  - 第81判定の試験名320件はすべて含まれる。追加は17件で、内訳は次のとおり。
    - `pack_import.rs`：14件
    - `pack::archive` の単体試験：1件
    - `inspect.rs`：1件
    - `stdio.rs` の `registered_delegation_survives_updates_removal_and_review`：1件
  - ブラウザーは1件増えた（`imports the published delegation template…`）。追加は合計18件。
- デスクトップ（GUI 有効・無効）と共同編集の試験名の集合は、第81判定と同じだった。
- fmt は3構成とも出力0バイト。clippy は4構成とも `--all-targets -- -D warnings` で終了コード0、警告0件。
- HTTP スモークは4文書とも再保存に成功した（別枠）。
- ワークフローサービスは 08:13:41〜08:35:12Z に実行した。結果は `Ran 39 tests in 1232.474s`・`OK`。skip はなく、試験名の集合は第81と一致した。
  - 実行中の 08:23:56 の load average（1・5・15分）は 69.55 / 70.13 / 72.56（8コア）。終了直後は 69.16 / 69.92 / 71.92。
  - 第81留意1のバリア待ちタイムアウトは再発しなかった。再実行は不要だった。

## 8. WORKLOG と push（検証項目9）

- WORKLOG の第82バッチ節に次の内容がある。
  - 保存場所 `.office-packs.sqlite3` の判断理由：既存の `.office-state.sqlite3`・プラグイン登録庫と同じ、ワークスペースごとの隠し SQLite。文書ディレクトリへ展開すると、未検証・旧版を直接選べてしまう。原本 ZIP を BLOB で1件保存し、一括で読み出す。
  - 文書側入口の判断と理由
  - 第81留意2〜4への対応
  - 最終回帰の表（473件、失敗・無視0）
  - 「D-013 独立判定は監督側の手配待ち」の明記
- 判定開始時（クローン直後）と本書の作成直前の2回、`git ls-remote origin main`・`origin/main`・HEAD を確かめた。2回とも三者が `7ff2dded448fdfe851d160e9224fc06541f70b5a` で一致した。
- 本判定の記録は、判定側のクローンからコミットして origin/main に push する。push 後の三者一致は判定側で確認する。

## 留意（判定範囲外・NG の根拠にしない）

1. **AI 指示の判定は先頭の1行だけを見る**。`content::instructions` は、空行とコメントを除いた最初の1行がソース風かどうかで判定する。このため、1行目が自然言語で2行目以降にスクリプトがある指示文は受理される。
   - AI 指示は本体が実行しないデータであり（§8）、実行可能物の流入にはならない。
   - この論点は WORKLOG の要確認2件目（指示文にソース例が混在する場合の判定文法）に含まれる。監督側の判断を待つ対象であり、NG の根拠にはしない。
2. **一覧は壊れた1件の巻き添えになる**。`Registry::list` は、保存された原本の1件でも再検証に失敗すると、一覧全体をエラーにする（常設試験で `list().is_err()` を固定している）。fail-closed なので安全側だが、複数のパッケージを登録していると、1件の破損で全様式が一覧から消える。破損した1件だけを除外して報告する方式を検討する余地がある。
3. **取り外しは未登録の ID でも成功する**。`DELETE /api/templates/packs/<未登録のID>` は 200 `{}` を返す。UI は一覧から選んで操作するので実害はない。ただ、API の利用者は誤った ID に気づけない。
4. 第81留意1（ワークフローサービスの負荷依存タイムアウト）は、今回の load 約70では再発しなかった。第81判定時（約82）や実装側の実行時（約117）より負荷が低いため、解消したとまでは言えない。
