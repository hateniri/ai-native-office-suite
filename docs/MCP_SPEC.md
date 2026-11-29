# 別紙2 MCPツール完全スキーマ v0.1

対象: 日本向けAIネイティブオフィススイート
位置づけ: 要件定義書 第8章の詳細化。コア（Rust）が公開するMCPツールの規範。人間のUIも、内部的にはこのツールと同じ操作をコアに対して行う（要件 2.1）。
機械可読な定義: 同フォルダの `schemas/mcp-tools.json`（ツール名、説明、inputSchema、アノテーションの一覧）。本別紙とJSONが食い違う場合は、本別紙の共通規約を優先し、JSONを直す。

---

## 0. 設計原則

1. 単一責務。1ツールは1つの操作だけを行う。複合操作は 5章のバッチツールで組み立てる
2. 人間UIとAIで同じ操作。人間だけができる操作、AIだけができる操作を作らない
3. 読み取りは自由、破壊は確認。読み取りツールは副作用なし。破壊的操作は2段階確認（第2章）を必須とする
4. 競合で上書きしない。変更系はすべてリビジョン指定を必須とし、不一致なら失敗させる（第3章）
5. 結果は構造化して返す。自然文の要約はおまけであり、正本は構造化フィールド（ID、リビジョン、件数、ハッシュ等）
6. 失敗しても文書を壊さない。検証エラー時は変更を一切適用しない（原子性）

## 1. 接続とサーバーの形

- トランスポート: MCP標準の2方式に対応する
  - ローカル: stdio（デスクトップ版、Tauri同梱のコアプロセスと接続）
  - サーバー: Streamable HTTP（Web版・オンプレミス配置）
- サーバーはコア（Rust）のプロセスが持ち、UI用APIと実装を共有する。MCP専用の別実装を作らない
- 認証: ローカルはプロセス所有者＝利用者本人として扱う。サーバー配置ではBearerトークンまたは組織の認証基盤で利用者を特定し、全ツールで `actor`（利用者IDまたはAIエージェントID）が監査ログに残る
- AIエージェントは「代理」として記録する: 監査ログには実行したAIと、承認した人間を分けて残せる形にする（ワークフロー別紙と連携）

## 2. 確認プロトコル（破壊的操作）

破壊的操作（削除、確定、送信、署名依頼、取り消し等。ツール定義の `destructive: true`）は次の2段階で実行する。

1. 第1呼び出し: `confirmation_token` なしで呼ぶ
   - サーバーは変更を適用せず、`status: "confirmation_required"` と次を返す
     - `confirmation_token`: 10分有効。呼び出し者、ツール名、引数のハッシュに束縛される
     - `summary`: 人間が読む変更の要約（対象、件数、取り消し可否）
     - `diff`: 可能な場合は変更前後の差分（削除されるブロックの内容、変わるセルの一覧など）
2. 第2呼び出し: 同じ引数に `confirmation_token` を付けて呼ぶ
   - 引数が第1呼び出しと食い違う場合は失敗する（`confirmation_mismatch`）
   - 承認UIは人間側クライアントが担う。MCPサーバーはトークンの発行と検証だけを行う
- 設定で「この種別の操作は確認を省略する」ポリシーを利用者本人が有効化した場合のみ、第1呼び出しで即時実行できる。その場合も監査ログに「確認省略ポリシーで実行」と残す
- 読み取り専用ツールと、追記のみのツール（行追加、ブロック挿入など復旧可能なもの）は確認不要とする。判定は各ツールの定義に従う

## 3. リビジョンと同時編集

- 各文書は `revision`（1から始まる整数）と `content_hash`（別紙1 第7章）を持つ
- 変更系ツールはすべて `base_revision` を必須入力とする
  - 一致: 適用し、新しい `revision` と `content_hash` を返す
  - 不一致: `revision_conflict` エラー。現在の `revision` と、競合箇所の要約を返す。AIは読み直してから再試行する
- 人間の編集中にAIが変更する場合も同じ規則。人間側UIも内部で同じリビジョン管理を使う
- `idempotency_key` は文字列で、同じキー・同じ引数での再送には初回の結果を返す。`generate_from_template` では必須、その他の変更系では任意。生成時はテンプレートの版が進まないため、キーで二重発行を防ぐ（D-011 追記案）。

## 4. 共通の入出力

### 4.1 文書の指定
すべてのツールは文書を次のどちらかで指定する（併記時は id を優先）。
```json
{ "document_id": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6", "path": "任意。ワークスペース内の相対パス" }
```

### 4.2 成功時の共通返却
```json
{
  "ok": true,
  "document_id": "01J9…",
  "revision": 12,
  "content_hash": "sha256:…"
}
```
各ツール固有の返却はこれに追加される。

### 4.3 エラー形式（全ツール共通）
```json
{
  "ok": false,
  "error": {
    "code": "revision_conflict",
    "message": "文書は他の操作で更新されています",
    "retryable": true,
    "details": { "current_revision": 13 }
  }
}
```
主なエラーコード:
| code | 意味 | retryable |
|---|---|---|
| not_found | 文書・要素が存在しない | false |
| revision_conflict | リビジョン不一致 | true（読み直し後） |
| validation_failed | スキーマ・意味検証の失敗。detailsに位置と理由の一覧 | false |
| confirmation_required | 確認トークンが必要（第2章の第1応答でも使う） | true |
| confirmation_mismatch | トークンと引数が一致しない | false |
| permission_denied | 権限がない | false |
| unsupported | 形式の版や機能が未対応 | false |
| formula_error | 計算時のエラー（対象セルを details に列挙） | false |
| rate_limited | 短時間の過剰呼び出し | true |
| pdf_generation_failed | 確定 PDF の変換に失敗。承認済みの状態と試行履歴を保存する | true（実行環境を修復して再送） |

### 4.4 ページングと上限
- 一覧系は `limit`（既定50、最大200）と `cursor` でページングする
- 全文取得はサイズ上限を設ける。大きな文書は `doc_get_outline` → 範囲指定取得の順を正規の手順とする
- セル・行の一括操作は1回あたり最大1,000件。超える場合は分割を要求するエラーを返す

### 4.5 監査ログ
変更系ツールの実行ごとに、次を監査ログへ記録する（要件 6.6 / 10章）。
- 日時、actor（人間／AIエージェントの別とID）、ツール名、文書ID
- 変更前後の revision と content_hash
- 引数の要約（本文そのものは記録しない。大きな値は件数とハッシュで代表させる）
- 確認の有無と、確認した人間のID（第2章）

---

## 5. バッチ操作

### office_apply_operations
AIが一連の操作を1回の呼び出しで原子的に適用するためのツール。
- 入力: `document_id`, `base_revision`, `operations`（配列。各要素は `{ "tool": "doc_insert_block", "args": {…} }` の形で、対象文書内への変更系ツールのみ指定可）
- すべて成功すれば一括適用し、revision は1つだけ進む。1つでも失敗すれば何も適用しない
- 確認が必要な操作を含むバッチは、バッチ全体を1つの確認対象として第2章の手順を踏む
- 読み取りツール、ワークフロー、署名、エクスポートはバッチに入れられない

---

## 6. ツール一覧（分野別）

表記: 「読」= 読み取り専用、「書」= 変更（復旧可能、確認不要）、「破」= 破壊的操作（確認必須）。
入力の必須項目だけを挙げる。共通項目（document_id、変更系の base_revision 等）は第4章に従い省略している箇所がある。完全なJSON Schemaは `schemas/mcp-tools.json` を正とする。

### 6.1 基盤・ファイル
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| office_get_capabilities | 読 | なし | formats, tool一覧の版, limits | サーバーの対応形式・版・上限を返す。AIは作業前にこれを確認する |
| file_list | 読 | path（任意） | entries（名前、形式、更新日時、ID） | ワークスペース内の一覧 |
| file_read_meta | 読 | document_id | meta（別紙1 1.4）, revision, hash | 本文を読まずにメタデータだけ取得 |
| file_create | 書 | kind（doc/sheet/slides）, title, template_id（任意） | document_id, revision | 空文書またはテンプレートから作成 |
| file_duplicate | 書 | document_id, new_title（任意） | new_document_id | 複製。IDは振り直す |
| file_delete | 破 | document_id | なし | 削除ではなくゴミ箱への移動として実装し、完全削除は別操作とする |
| file_move / file_rename | 書 | document_id, new_path / new_title | revision | 配置と題名の変更。IDは不変 |
| import_file | 書 | source（アップロード済みファイル参照）, target_kind | document_id, conversion_report | docx / xlsx / pptx / csv / md の取り込み。変換で失われた要素は報告書に列挙する（完全互換は目指さない） |

### 6.2 文書（.jmd）
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| doc_get_outline | 読 | document_id | 見出し木構造（ID、レベル、題名） | 長文の把握はまずこれを使う |
| doc_get | 読 | document_id, range（任意: block_id範囲または見出しID） | blocks（第2章モデル）, または format=text で .jmd 本文 | 範囲指定なしは上限あり |
| doc_insert_block | 書 | document_id, position（after_block_id 等）, block | new_block_id, revision | ブロックを1つ挿入 |
| doc_update_block | 書 | document_id, block_id, block（差し替え内容） | revision | ブロック単位の書き換え。テキストの部分修正もこの単位で行う |
| doc_replace_text | 書 | document_id, find, replace, scope（任意） | replaced_count, revision | 単純な文字列置換。意味構造を壊す置換は validation_failed |
| doc_move_block | 書 | document_id, block_id, new_position | revision | 並べ替え |
| doc_delete_block | 破 | document_id, block_id | revision | ブロック削除。diff に削除内容を含めて確認させる |
| doc_update_meta | 書 | document_id, meta（部分） | revision | title / description / ai_notes 等の更新 |
| doc_set_theme | 書 | document_id, theme | revision | テーマと書字方向（縦書き等）の変更 |

### 6.3 表計算（.jsheet）
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| sheet_list_sheets | 読 | document_id | sheets（ID、名前、kind） | シート一覧 |
| sheet_get_table | 読 | document_id, sheet（名前またはID）, filter / sort / limit（任意） | columns定義, rows | tableシートの読み取り。式列は計算値を含めて返す（`values: "computed"` 指定時） |
| sheet_get_range | 読 | document_id, sheet, range | cells（値と書式の要約） | layoutシート向けの範囲取得 |
| sheet_add_sheet | 書 | document_id, kind, name, columns（table時） | sheet_id, revision | シート追加 |
| sheet_append_rows | 書 | document_id, sheet, rows（列名→値の配列） | appended_count, row_ids, revision | 行の追加。型検証を必ず通す |
| sheet_update_rows | 書 | document_id, sheet, updates（row_id と変更セルの組） | updated_count, revision | 行単位の更新 |
| sheet_delete_rows | 破 | document_id, sheet, row_ids | revision | 行削除 |
| sheet_add_column | 書 | document_id, sheet, column定義 | column_id, revision | 列追加。formula列もここで定義 |
| sheet_rename_column | 書 | document_id, sheet, column_id, new_name | revision, formulas_rewritten | 列名変更は参照式を連動書き換えし、書き換え件数を返す |
| sheet_delete_column | 破 | document_id, sheet, column_id | revision | 列削除。参照式がある場合は validation_failed で止め、先に式の解消を促す |
| sheet_set_formula | 書 | document_id, sheet, target（列またはセル）, formula | revision | 式の設定。構文検証を通してから保存 |
| sheet_evaluate | 読 | document_id, targets（名前付き範囲・列・セルの配列） | values, errors | 計算結果だけを取得する。ファイルは変更しない |
| sheet_set_cell | 書 | document_id, sheet, ref, value | revision | layoutシートのセル設定 |
| sheet_merge_cells | 書 | document_id, sheet, range | revision | セル結合。解除は sheet_unmerge_cells |
| sheet_apply_border | 書 | document_id, sheet, range, preset | revision | 罫線プリセット適用（outer-thick-inner-thin 等、別紙1 4.4） |
| sheet_set_named_range | 書 | document_id, name, target または value | revision | 名前付き範囲・名前付き値の定義 |

### 6.4 プレゼンテーション（.jslide）
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| slides_get | 読 | document_id, slide_ids（任意） | slides（レイアウト、ブロック、ノート） | 全枚または指定枚 |
| slides_add_slide | 書 | document_id, layout, position（任意）, title（任意） | slide_id, revision | スライド追加 |
| slides_update_slide | 書 | document_id, slide_id, blocks / title | revision | 内容の更新 |
| slides_set_notes | 書 | document_id, slide_id, notes | revision | 発表者ノートの更新（ノートは独立ツールとして分ける。AIの原稿作成支援の主対象のため） |
| slides_move_slide | 書 | document_id, slide_id, new_index | revision | 並べ替え |
| slides_delete_slide | 破 | document_id, slide_id | revision | スライド削除 |

### 6.5 帳票・生成
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| generate_from_template | 書 | template_id, data（差込データ）, title, idempotency_key | document_id, revision | テンプレート（.jmd / .jsheet）へデータを差し込んで新規文書を生成。キーが欠けた要求は validation_failed。同じキーでの再送には同じ文書 ID を返す。 |
| validate_form | 読 | document_id, rule_set（例: invoice-jp） | issues（不足項目、形式不正の一覧） | インボイス等の必須項目検証。文書は変更しない |

### 6.6 エクスポート・確定PDF
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| export_file | 読 | document_id, format（pdf / csv / md / png / docx / xlsx / pptx） | file参照, hash | 通常の書き出し。docx等は「実用レベル」の変換であり、変換報告を添える |
| pdf_finalize | 破 | document_id | finalized_id, pdf_hash, finalized_at | 確定PDFの生成（PDF/A、フォント埋め込み、メタデータ、ハッシュ）。元文書の revision と hash をPDF側に記録し、以後その版が「確定版」として固定される。取り消しはできない（訂正は新版の確定で行う） |
| pdf_verify | 読 | finalized_id またはPDFファイル参照 | valid, details（ハッシュ一致、署名の有無等） | 改ざん検出の検証 |

### 6.7 ワークフロー・承認（状態管理は別紙3 LangGraph設計に従う）
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| workflow_start | 書 | document_id, workflow（approval / finalize / signing / approval_to_signing）, params（承認者列など） | workflow_id, status | 開始。以後は workflow_id で追う |
| workflow_get_status | 読 | workflow_id | status, current_step, history | 状態と履歴 |
| workflow_list_pending | 読 | actor（任意） | pending（一覧） | 自分が承認すべきものの列挙 |
| workflow_approve | 書 | workflow_id, comment（任意） | status | 承認。承認者は actor から特定し、なりすましはできない |
| workflow_reject | 書 | workflow_id, reason | status | 差し戻し。理由必須 |
| workflow_cancel | 破 | workflow_id | status | 複合は開始者だけが取り消し可。承認・確定は管理者も可 |

第10バッチの `workflow_start` は `workflow="approval"` と `workflow="finalize"` を受け付け、状態の `graph_id` に記録する。開始時に `params.steps` で承認者と順序、任意で `params.deadline` に全体期限を指定する。変更系の共通引数 `base_revision` は文書の版を指す。承認・差し戻しでは提示された `step_id` と `content_hash_seen` も指定できる。判断者は stdio 接続に結び付いた本人に限る。

`workflow_reject` に `decision="request_changes"` と理由を渡すと、開始者の修正を待つ。開始者が同じ文書、同じ `workflow_id`、最新の版で `workflow_start` を再度呼ぶと、開始時の手順を使って再審査する。再提出では `params` を省略する。`workflow_cancel` には第4章の二段階確認を適用する。状態と履歴は再接続後も同じ ID で取得できる。[操作例](../README.md#文書の承認を依頼する)

第10バッチの `finalize` は1人以上の承認者を要する。原稿の検証、承認、承認後の版とハッシュの再照合、確定 PDF の生成、通知イベント、完了の順に進む。帳票の種類を明示するには `params.rule_set="invoice-jp"` を使う。承認による代替確認は `pdf_finalize` の監査に `confirmation_method="workflow_approval"`、最後の人間の承認者、承認ハッシュとともに記録する。完了応答の `result` には `outcome="finalized"`、`finalized_id`、`pdf_hash`、`finalized_at`、元の文書 ID・版・ハッシュと PDF のパスが入る。再送と再起動は同じ確定 ID を使用する。

製品の `workflow="approval_to_signing"` は1つの親 ID で承認、確定、L1 署名を順に進める。開始時に `params.steps` と `params.signers` を渡す。署名の `mode`、`level_default`、`expires_at`、`message`、`fields` は `signing_prepare` と同じ形式を使う。署名者と署名オプションをまとめて `params.signing` に指定してもよい。確定 ID は親が発行する。署名の期限には全体期限と署名期限の早い方を用いる。

`workflow_get_status` の `current_stage` は `approval`、`finalize`、`signing` のいずれか。`result` には、承認された原稿の `approved_hash`、その版から生成した PDF の `finalized_id` と `pdf_hash`、署名の `signing_id` が順に加わる。署名を準備する直前にも原稿を照合する。署名者が合意する `document_hash` は確定 PDF の `pdf_hash` と一致する。署名段では開始者が `pending.signing_id` で `signing_request` の二段階確認を行い、指名された各人が `signing_sign` で応答する。完了時の `result.final_hash` は同じ PDF のハッシュとなる。停止時の `stopped` には段、コード、実行者、理由を記録する。再承認では新しい版の票がそろうまで `result.approved_hash` を取り下げ、以前の票は履歴に残す。

### 6.8 契約・電子サイン
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| signing_prepare | 書 | document_id（確定済みPDFを対象とする）, signers（順序つき） | signing_id, status | 署名フローの準備。対象は pdf_finalize 済みのものに限る |
| signing_request | 破 | signing_id | status, sent_to | 署名依頼の送信。外部送信を伴うため確認必須 |
| signing_get_status | 読 | signing_id | signers の状態, audit_log要約 | 進捗と監査情報 |
| signing_cancel | 破 | signing_id, reason | status | 依頼の取り消し |
| signing_verify | 読 | signing_id または finalized_id | valid, details | 署名とタイムスタンプの検証 |

### 6.9 検索
| ツール | 種別 | 必須入力 | 主な返却 | 説明 |
|---|---|---|---|---|
| search_documents | 読 | query, scope（任意）, limit（任意） | hits（文書ID、題名、該当箇所の要約、revision） | ワークスペース横断の簡易検索（要件 6.8） |
| search_in_document | 読 | document_id, query | hits（block_id / セル参照の一覧） | 文書内検索 |

## 7. リソースとプロンプト（ツール以外のMCP機能）

- リソース: 文書を `office://documents/{document_id}` として読み取り公開する。AIがツール呼び出しなしで文脈として読む経路を用意する（内容は doc_get と同一、revision を含む）
- プロンプトテンプレート: サーバーは定型の作業指示（議事録の整形、敬語調整、請求書の起票など）をMCPプロンプトとして公開できる。ただし実行はツール経由であり、プロンプト自体は指示文の配布に留める

## 8. プラグインによるツール追加

- 命名: `plugin.<plugin_id>.<tool_name>` の形を必須とする。コアの名前空間（office_ / doc_ / sheet_ / slides_ / file_ / workflow_ / signing_ / search_）はプラグインが使えない
- プラグインのツールも本別紙の共通規約（エラー形式、確認プロトコル、監査）に従うことを、プラグインの受け入れ条件とする。従わないツールはサーバーが公開を拒否する
- プラグインのツールは capabilities に別枠で列挙され、AIがコア機能と混同しないようにする

## 9. 実装上の注意（Rustコア）

- ツール定義は単一の定義表（コード内レジストリ）から生成し、MCPの tools/list 応答と `schemas/mcp-tools.json` の両方をそこから出す。二重管理をしない
- 各ツールの実装は、UI用内部APIの薄いラッパとする。新規の業務ロジックをMCP側に書かない
- 検証は2段: JSON Schemaによる入力検証 → コアの意味検証。AIの入力ミスは validation_failed として位置情報つきで返し、AIが自己修正できるようにする

## 10. 本別紙で決め残した事項（要確認一覧）
1. ワークスペースの範囲と権限モデル（誰の文書に、どこまでアクセスできるか）は、認証・権限の別紙で決める。本別紙は「権限がある前提」の振る舞いのみ規定
2. 署名の方式（簡易サインと電子署名の実装方式、タイムスタンプ局の選定）は契約サインの詳細別紙で決める。本別紙はツールの形のみ規定
3. ワークフローの状態遷移そのものは別紙3（LangGraph状態設計）で決める。本別紙の workflow 系ツールはその外形のみ規定
4. 同時編集で人間とAIが同じブロックを触った場合のマージ方針は、共同編集の別紙と合わせて決める。本別紙のリビジョン規則は「競合させず失敗させる」が既定

---
改訂履歴
- v0.1 2026-11-28: 初版。共通規約（確認プロトコル、リビジョン、エラー、監査、バッチ）、分野別ツール一覧、リソース／プロンプト、プラグイン規約、実装注意を規定
