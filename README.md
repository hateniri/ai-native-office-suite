# AI Native Office Suite (working title)

日本向けAIネイティブオフィススイート。Microsoft Office に依存せず、MCP を境界に人間と AI が同じコアを操作する、完全無料のオープンソースソフトウェア。

仕様と決定は docs/ を参照（要件: docs/REQUIREMENTS.md、形式: docs/FORMAT_SPEC.md、決定台帳: docs/DECISIONS.md）。

共同編集の並行トラックでは、同じ3者の操作列を yrs と Automerge に適用し、収束、転送量、保存サイズと実行時間を比較します。[試作の結果と再実行手順](docs/COLLAB_PROTO_RESULTS.md)

yrs 統合試作では、実際の週報の保存・未保存編集の再開、請求書のセル競合、長期切断後の差分同期、50端末の収束を検証しました。[第14バッチの実測と再実行手順](docs/COLLAB_YRS_INTEGRATION.md)

同じ試作で装飾をまたぐ文字編集、親の移動と子の編集、請求書の列と数式の共同編集を検証しました。3端末で保存バイトと再計算値を照合し、保存できない競合の再現・修復手順も記録しています。[第15バッチの結果](docs/COLLAB_STRUCTURED_EDITING.md)

復活通知は切断中も保持され、別の端末で付けた既読も引き継げます。登録端末の到達状態を確かめてから編集履歴を圧縮し、書き手番号の衝突を検出する隔離試作を追加しました。[第16バッチの実測と再現手順](docs/COLLAB_ROOM_LIFECYCLE.md)

共同編集の試作にループバック配送と、外部エージェントが本文・セルを編集する専用の呼び出し口を加えました。圧縮直前の1世代を開き、当時の正本と全端末の状態を復元できます。[第17バッチの実測と再現手順](docs/COLLAB_TRANSPORT_INJECTION.md)

ライセンス: Apache License 2.0

## 制限事項

ファイルを開くときに次の上限を確認します。上限を超えた場合は、原稿を分けるか画像の解像度を下げてください。

| 対象 | 上限 |
|---|---:|
| 画像1枚の幅×高さ | 50,000,000画素 |
| 1ファイルの全画像の合計 | 400,000,000画素 |
| 表1つの行数 | 20,000行 |
| 表計算1ファイルのセル数 | 400,000セル |
| 1ファイルのスライド数 | 1,000枚 |
| ZIP展開後の manifest.json ／本体／合計 | 1 MiB ／ 64 MiB ／ 256 MiB |
| HTTPリクエスト本文の文書／パック | 8 MiB ／ 512 MiB |

文書・表計算・スライドのパッケージに含まれる画像は、使っていないものも合計に含めます。同じ資産を何回使っても数えるのは1回です。PNG・JPEG・GIF・WebP の寸法をヘッダーから読み取れない場合も開けません。5,000万画素級の写真（例 8,192×6,144画素）や多数の写真を載せた資料は、ファイル容量が小さくても制限で止まることがあります。

セル数は各表の行数×列数に、レイアウトシートに記録されたセル数を足した合計です。1 MiB は1,048,576バイトです。

Desktop版で1万行規模の表を編集すると、1つのセルの変更が画面の計算結果に反映されるまで数秒かかることがあります。試験環境では約4〜7秒かかり、当初の目標（中央値5秒以内）を満たせない場合がありました。

## MCP クライアントから使う

`office-mcp` は指定したディレクトリをワークスペースとして開き、標準入出力で MCP クライアントと通信します。Rust の公式 SDK `rmcp 3.12.0` を使っています。最初にサンプルの作業用コピーと実行ファイルを用意します。

```sh
mkdir -p /tmp/office-mcp-demo
cp tests/fixtures/weekly-report.jmd tests/fixtures/invoice.jsheet tests/fixtures/proposal.jslide /tmp/office-mcp-demo/
cargo build --locked -p office-mcp
```

クライアントの stdio サーバー設定に次のコマンドと引数を登録します。`command` はビルドした実行ファイルの絶対パスに置き換えてください。

```json
{
  "mcpServers": {
    "office": {
      "command": "/absolute/path/to/ai-native-office-suite/target/debug/office-mcp",
      "args": ["--workspace", "/tmp/office-mcp-demo"]
    }
  }
}
```

接続すると `tools/list` に読み取り15件と変更19件が出ます。`office_get_capabilities` は対応機能、上限と接続者の `actor`、`file_list` はワークスペース内の文書を返します。文書は相対 `path` または `document_id` で指定でき、併記時は ID が優先されます。以下はクライアントの `tools/call` に渡す `params` の例です。

```json
{"name":"file_read_meta","arguments":{"path":"weekly-report.jmd"}}
```

`revision` は最初の保存状態で1です。変更するときは読み取った値を `base_revision` に渡します。この例は未編集のサンプルで見出し1件を置換します。

```json
{"name":"doc_replace_text","arguments":{"path":"weekly-report.jmd","find":"次週の作業","replace":"来週の作業","base_revision":1,"idempotency_key":"weekly-heading-1"}}
```

成功すると `replaced_count`、新しい `revision`、`office-inspect` で照合できる `content_hash` が返ります。`revision_conflict` のときは文書を読み直します。応答を受け取れず再送するときは、同じ引数と `idempotency_key` で初回の結果を取得できます。

| 作業 | 使い方 |
|---|---|
| 文書の構造を読む | `doc_get_outline` で見出し ID を得て、`doc_get` に `"range":{"heading_id":"取得したID"}` を渡します。`format` は `blocks` または `text`。単一の `block_id` や、同じ親の `start_block_id` と `end_block_id` でも取得できます。全文取得の上限は64 KiBです。 |
| ブロックとメタデータを編集する | `doc_insert_block` の `position`、`doc_move_block` の `new_position` に `{"after_block_id":"取得したID"}` などを指定します。`doc_update_block` は指定 ID の内容を差し替え、`doc_update_meta` は指定項目を更新します。 |
| 表と帳票セルを読む | `sheet_list_sheets` でシート名・IDを取得します。`sheet_get_table` は保存値と列式を、`sheet_get_range` は `"range":"A1:A3"` などの範囲内のセルと書式を返します。どちらも `"values":"computed"` で列式や税率別集計の計算値を読めます。表の絞り込みは `"filter":{"品目":"交通費"}`、並べ替えは `"sort":[{"column":"単価","direction":"asc"}]` です。 |
| 表と帳票セルを編集する | `sheet_append_rows` の `rows` は列名または列 ID と値の組。`sheet_update_rows` は `updates` に `{"row_id":"取得したID","cells":{"数量":4}}` を並べます。`sheet_set_cell` はレイアウトシートの `ref` と `value` を受け取ります。一括操作の上限は1,000件です。 |
| スライドを読む・文書内を検索する | `slides_get` はレイアウト、ブロック、発表者ノートを返します。`search_in_document` は3形式で一致したブロック、行・列、セル、スライドの位置を返します。一覧は既定50件、最大200件で、続きは `next_cursor` を同じ条件の `cursor` に渡します。 |
| ブロックや表の行を削除する | `doc_delete_block` と `sheet_delete_rows` は最初に `confirmation_required`、`summary`、`diff`、`confirmation_token` を返します。差分を人に提示し、確認を得たら元の引数にトークンを追加して再送します。有効期間は発行から10分で、同じ OS 利用者は再接続後も確認できます。 |

文書のあるディレクトリの `.office-state.sqlite3` に、保存状態、再送結果、監査記録と復旧用の削除データを保管します。ローカルではプロセスの OS 利用者を記録し、監査の引数欄には件数とハッシュを残します。履歴を引き継ぐときは文書にこのファイルを添えてください。

コア全60件の機械可読定義は `office-mcp --print-registry` で再生成できます。現在公開するコア34件は `x_implemented` が真です。Python 3 がある環境では `cargo test --locked -p office-mcp` で、実際に stdio に接続して確認できます。[ツール定義](docs/schemas/mcp-tools.json)・[MCP 共通規約](docs/MCP_SPEC.md)

### 読み取り専用プラグインを追加する

ワークスペース直下の `.office-plugins/` に、プラグイン1件につき UTF-8 の JSON ファイルを1個置きます。上で作ったワークスペースに見本をインストールするには、リポジトリ直下で次を実行し、MCP クライアントでサーバーを再起動してください。

```sh
mkdir -p /tmp/office-mcp-demo/.office-plugins
cp examples/plugins/document-stats.json /tmp/office-mcp-demo/.office-plugins/
```

`tools/list` に `plugin.document_stats.count_blocks` が加わり、合計35件になります。`office_get_capabilities` の `tools` にはコア34件、`plugins` にはインストールした各プラグインの `plugin_id`、`version`、ツール名の一覧が出ます。次の `tools/call` は週報の子孫を含むブロック数 `block_count: 26` と、読み取った文書の ID・版・ハッシュを返します。

```json
{"name":"plugin.document_stats.count_blocks","arguments":{"path":"weekly-report.jmd"}}
```

自分の名前で追加するには、見本を別の `.json` ファイルにコピーし、`plugin_id` を例えば `team_stats` に、`tools[0].name` を `plugin.team_stats.count_blocks` に変更します。`version` は版を表す文字列、`description` はクライアントで利用者に見せる説明です。名前の各部分には半角英数字・ハイフン・アンダースコアを使います。コアの予約接頭辞（`office_`、`doc_`、`sheet_`、`slides_`、`file_`、`workflow_`、`signing_`、`search_`）は使用できません。変更後に再起動し、新しい完全修飾名で同じ呼び出しを試せます。[見本の全項目](examples/plugins/document-stats.json)

`implementation` にはサーバーに同梱された処理を指定します。現在の `document_block_count` は `.jmd` を対象とし、`read_only` は `true`、`destructive` は `false` です。`inputSchema` と `outputSchema` は必須で、ルートを `type: object` とした Draft 2020-12 のインライン定義を使います。スキーマの参照は使えません。文書は `path` か `document_id` で指定でき、併記時は ID が優先されます。マニフェスト1件の上限は256 KiBです。

起動時に不正な定義が見つかると、そのプラグイン全体を公開から外し、標準エラーに `plugin_rejected` の JSON を1行出します。`manifest`、`plugin_id`、`tool`、`reason`、`message` で該当箇所を特定できます。JSON を読めない場合はファイル名から確認してください。修正は次回起動時に反映されます。

呼び出しには接続者の文書閲覧権限が必要です。成功と失敗はワークスペース直下の `.office-state.sqlite3` の `audit` テーブルに残り、`entry` 内の `actor`、`plugin_actor`、`tool`、`ok`、`status` で追跡できます。監査を書き込めないときは呼び出しが失敗し、標準エラーに `plugin_audit_unavailable` と記録されます。

## 文書の承認を依頼する

単独で試す場合は、`office_get_capabilities` が返す `actor.id` を承認者に指定します。複数人で使う場合、サーバーの運用者が利用者ごとにランダムなトークンを発行します。例えば Python の `secrets.token_hex(32)` で生成し、ワークスペース直下の `.office-actors.json` にトークンの SHA-256（小文字16進数64桁）と権限を次の形式で登録します。Unix ではサーバー実行者を所有者にしてモードを `0600` にします。各クライアントは自身のトークンを stdio サーバーの環境変数 `OFFICE_MCP_TOKEN` に渡します。

```json
{
  "<開始者トークンのSHA-256>": {"id":"user:writer","document_access":"edit"},
  "<承認者トークンのSHA-256>": {"id":"user:alice","document_access":"read"},
  "<管理者トークンのSHA-256>": {"id":"user:admin","admin":true}
}
```

`document_access` はワークスペースの文書に対する権限で、既定は `none` です。開始・再提出には `edit` が必要です。承認者には原稿を確認できるよう `read` を指定します。`admin` を持つ人は承認依頼の状態確認と取り消しができます。

開始者が `file_read_meta` で対象の版を確認し、手順ごとに承認者を指定します。順次承認では配列の順に各人の承認待ち一覧に表示されます。複数人で並列承認する手順には `"mode":"parallel"` と `"quorum":"all"`（全員）、`"any"`（1人）、`"majority"`（過半数）のいずれかを指定します。

```json
{"name":"workflow_start","arguments":{"path":"weekly-report.jmd","workflow":"approval","base_revision":1,"params":{"steps":[{"step_id":"review","assignees":["user:alice"]}]}}}
```

承認者は `workflow_list_pending` で自分の依頼を取得し、原稿を確認します。判断時にはその依頼の `workflow_id`、`step_id`、`revision`、`content_hash` を使います。次は承認の例です。

```json
{"name":"workflow_approve","arguments":{"workflow_id":"<依頼のID>","step_id":"review","base_revision":1,"content_hash_seen":"<提示されたcontent_hash>","idempotency_key":"weekly-review-1"}}
```

`workflow_get_status` に依頼の ID を渡すと、状態と判断履歴を取得できます。承認待ちに原稿が変わると `revision_conflict` が返り、新しい版を最初の手順から確認します。全手順が成立すると `approved_hash` に承認済みのハッシュが入ります。

`workflow_reject` には `reason` が必要です。差し戻しは `rejected` で終了します。修正して再審査する場合は `"decision":"request_changes"` を添えます。開始者が原稿を直し、同じ文書と `workflow_id`、`workflow:"approval"`、最新の `base_revision` で `workflow_start` を呼ぶと、元の手順で再提出できます。開始者または管理者が取り消すときは `workflow_cancel` の差分を確認し、返された `confirmation_token` と同じ引数で確定します。承認経過は文書と同じディレクトリの `.office-state.sqlite3` に残ります。

### 承認した版を PDF に確定する

`workflow_start` の `workflow` を `"finalize"` にして、承認者を1人以上指定します。依頼の作成や最後の判断を再送する場合に備え、それぞれに再送キーを指定できます。

```json
{"name":"workflow_start","arguments":{"path":"weekly-report.jmd","workflow":"finalize","base_revision":1,"params":{"steps":[{"step_id":"review","assignees":["user:alice"]}]},"idempotency_key":"weekly-final-1"}}
```

承認者は自分の一覧で原稿の版とハッシュを確認し、`workflow_approve` を呼びます。必要票数がそろうと、サーバーが原稿を開き直してハッシュを照合し、確定 PDF を生成します。途中で原稿が変わると `revision_conflict` が返り、最初の承認者に新しい版が提示されます。修正依頼を受けた場合は開始者が同じ ID と `workflow:"finalize"` で再提出します。

完了時の `result.finalized_id` は確定 ID、`result.path` は PDF のワークスペース相対パスです。`approved_hash` は承認した原稿、`result.pdf_hash` は確定 PDF 全バイトの SHA-256 です。原稿の版・ハッシュ・作成日時・更新日時、指定されていれば原稿の作成者も PDF のメタデータに入ります。正本のバイト列を原稿と同じディレクトリの `.office-state.sqlite3` に保管し、そこから `<確定ID>.pdf` を出力します。保存中に停止しても同じ ID とバイト列で復旧できます。確定後に出力用のコピーを紛失した場合は、最終承認を同じ再送キーで再送すると同じ PDF が復元されます。状態と監査履歴はコピーの有無にかかわらず照会できます。

`請求書` というレイアウトシート、または `登録番号`・`請求合計` の名前付き範囲を持つシートは、承認前に既存の `invoice-jp` で検証します。ほかの名前を使う請求書は `params.rule_set` に `"invoice-jp"` を指定します。不備は `validation_failed` の `details.issues` で確認できます。

確定前に文書コアの構造検査を行い、ID 重複や参照切れなどの箇所を返します。PDF 変換の失敗は履歴と状態の `error` に残ります。`pdf_generation_failed` のときは実行環境を修復し、同じ最終承認を再送できます。

確定処理は krilla で検索可能な PDF/A-2b を生成します。`OFFICE_PDFA_SRGB_ICC` が未設定なら、サーバーは実行ファイルに同梱した sRGB v4 を使います。設定した場合、MCP は起動時と確定時に、指定先が通常ファイルで同梱プロファイルと全バイト一致することを確認します。起動時の検査に失敗すると理由を標準エラーに出して終了します。空文字列を指定した場合（`OFFICE_PDFA_SRGB_ICC=`）も起動を中止します。起動後の差し替えで確定に失敗した場合は、指定先を修正し、同じ承認キーで再試行できます。[同梱プロファイルと照合値](crates/office-pdf/assets/README.md)

## 確定 PDF に L1 簡易サインを依頼する

L1 は社内の受領確認などに使う、署名者本人の合意記録です。契約書向けの暗号署名・タイムスタンプを必要とする場合は、L2 の提供が必要です。対応水準は `office_get_capabilities.signing_levels` で取得できます。

1. 依頼者が `signing_prepare` の `document_id` に、直前の `finalize` の `result.finalized_id` を渡します。変更系の `base_revision` は確定時の原稿版です。下記は順次2名の例です。並行依頼は `mode` を `parallel` にします。

   ```json
   {"name":"signing_prepare","arguments":{"document_id":"<確定PDFのID>","base_revision":1,"signers":[{"actor":"user:alice","name":"山田"},{"actor":"user:bob","name":"鈴木"}],"mode":"sequential","level_default":"L1","message":"週報の内容をご確認ください。","idempotency_key":"weekly-sign-1"}}
   ```

2. 依頼者が `signing_request` に `signing_id` と `base_revision` を渡し、返った宛先を確認して、同じ引数に `confirmation_token` を添えて送信します。トークンは10分有効です。`sent_to` はアプリ内通知の宛先です。明示的な再通知は `resend:true` で同じ確認を通します。
3. 通知を受けた署名者が自分の接続から `signing_get_status` に `include_pdf:true` を渡し、`pdf.data` の base64 を復号して文書を表示します。`consent` が合意文とその版です。表示だけを記録する場合は `signing_sign` に `response:"viewed"` を渡します。合意時は下記のように、表示したハッシュと合意文の版を添えられます。辞退は `response:"decline"` と任意の `reason` を使います。

   ```json
   {"name":"signing_sign","arguments":{"signing_id":"<署名依頼のID>","base_revision":1,"response":"agree","document_hash_seen":"sha256:<表示したPDFのハッシュ>","consent_version":"l1-ja-v1","idempotency_key":"alice-weekly-agreement-1"}}
   ```

4. 全員が合意すると `completed` になります。L1 の最終 PDF は確定 PDF と同じバイト列です。`signing_verify` に `signing_id` を渡すと、現在の PDF・署名前後のハッシュ・証跡連鎖の照合結果と署名者ごとの確認手段を返します。`signing_get_status` の `include_reports:true` で証跡レポートの JSON と PDF を取得できます。依頼の取り消しは依頼者が `signing_cancel` に理由を渡し、二段階で確認します。

`workflow_start` から始める場合は `workflow:"signing"` と確定 PDF の `document_id` を指定し、署名者・順序・期限を `params` に入れます。返った `signing_id` で送信に進みます。どちらの入口でも同じエンベロープと `workflow_id` ができ、署名者の進捗と結果を両方の照会から追えます。証跡とレポートはワークスペース直下の `.office-signing.sqlite3` に保存します。[署名仕様](docs/SIGNING_SPEC.md)・[本人による応答ツールの追記案](docs/DECISIONS.md)

## 帳票をテンプレートから作る

サンプルは税込金額を扱う請求書と送付状です。MCP のワークスペースにコピーします。

```sh
cp tests/fixtures/forms/invoice-template.jsheet tests/fixtures/forms/letter-template.jmd /tmp/office-mcp-demo/
```

`file_read_meta` でテンプレートの `revision` を読み、`generate_from_template` の `base_revision` に渡します。`template_id` は文書 ID または相対パスです。**生成には `idempotency_key`（1〜256文字）が必須です。** 1回の発行につき1つのキーを決め、再送には同じキーと引数を使います。次は未編集のテンプレートに4行を差し込む `tools/call` の例です。

```json
{
  "name": "generate_from_template",
  "arguments": {
    "template_id": "invoice-template.jsheet",
    "base_revision": 1,
    "title": "十一月ご請求書",
    "idempotency_key": "invoice-nov-001",
    "data": {
      "fields": {
        "発行者名": "青葉文具株式会社", "登録番号": "T1234567890123",
        "受領者名": "みどり商店", "取引年月日": "2026-11-29", "端数処理": "切り捨て"
      },
      "tables": {
        "明細": {
          "mode": "replace",
          "rows": [
            {"品目": "封筒", "数量": 1, "単価": 109, "税率区分": "10%"},
            {"品目": "便箋", "数量": 1, "単価": 109, "税率区分": "10%"},
            {"品目": "りんご", "数量": 1, "単価": 100, "税率区分": "8%（軽減）"},
            {"品目": "お茶", "数量": 1, "単価": 95, "税率区分": "8%（軽減）"}
          ]
        }
      }
    }
  }
}
```

生成物はテンプレートと同じディレクトリの `<新しい文書ID>.jsheet` または `.jmd` です。応答には新しい `document_id`、`path`、`revision`（1）、`content_hash` が含まれます。再接続後も同じ再送キーと引数で初回の結果を取得できます。キーの省略・空文字は `validation_failed` で、新規文書は0件です。別の帳票を発行するときは新しいキーを使います。

**テンプレートの作り方**

- .jmd は本文に `{{field:宛名}}` のような差込欄を置きます。送付状の例では `data.fields` に `{"件名":"文具のご請求","宛名":"みどり商店","金額":413}` を渡します。
- .jsheet は layout セルに同じ差込欄を置きます。欄がセル全体を占める場合は元の JSON 型を使い、文章の途中では文字列にします。差込値には文字列・数値・真偽値を指定できます。式から差込値を使うときは、そのセルを参照します。
- `data.tables` は表名またはシート ID をキーとし、`replace` は明細全体を差し替え、`append` は既存行に追記します。各行には入力可能な全列を列名または列 ID で指定し、空欄には `null` を渡します。計算列の保存値はコアが `null` にします。必須の差込値が欠けた場合や、表の行で列の型と入力値が違う場合は、位置付きの `validation_failed` が返ります。
- layout の `data.fields` は文字列・数値・真偽値を受け付け、日付や登録番号などの帳票上の書式は生成後の `validate_form` が検査します。例えば取引年月日を数値 `20261129` で渡すと生成は成功し、検証で `transaction_date.invalid` が返ります。

**生成した請求書を検証する**

```json
{"name":"validate_form","arguments":{"document_id":"生成結果の文書ID","rule_set":"invoice-jp"}}
```

`issues` の各項目に `code`、`location`、`message` があり、全項目を満たすと空配列になります。`totals` は税率ごとの税込対価 `gross` と消費税額 `tax`、`total` は対象外を含む請求合計です。上例の結果は10%が218円・税19円、軽減8%が195円・税14円、請求合計413円です。

`invoice-jp` は「登録番号」「発行者名」「受領者名」「取引年月日」「端数処理」と、適用した区分の「10%税込対価」「10%消費税額」「8%税込対価」「8%消費税額」を名前付き項目から読みます。名前は `named_ranges` の `value` または layout の単一セルを指す `target` に対応させます。登録番号は半角 T と数字13桁を検査します。明細の「税率区分」「金額」で再集計し、軽減対象の明示、記載額、および指定がある場合の「請求合計」を照合します。[請求書テンプレート](tests/fixtures/forms/invoice-template.jsheet)・[項目対応表](WORKLOG.md#invoice-jp-の項目対応)

消費税額は、請求書1枚につき税率ごとの税込合計に 10/110 または 8/108 を掛け、1回だけ円単位へ丸めます。サンプルの税額セルは「端数処理」の値に応じて `ROUNDDOWN`、`ROUNDUP`、`ROUND` を選びます。丸め方式が空欄なら検証結果の `tax` は `null` です。[国税庁「消費税額等の端数処理」](https://www.nta.go.jp/taxes/shiraberu/zeimokubetsu/shohi/keigenzeiritsu/pdf/0023011-048_01.pdf)

`sheet_get_table` と `sheet_get_range` は `"values":"computed"` で計算値を返します。例として `SUMIF(明細.税率区分,"10%",明細.金額)` は10%対象の金額合計、`COUNTIF(明細.税率区分,"8%（軽減）")` は軽減対象の行数です。`office-pdf` は同じ評価器で明細と帳票セルの値を印刷します。次のコマンドは生成結果の `path` を使います。

```sh
cargo run --locked -p office-pdf -- "/tmp/office-mcp-demo/<生成結果のpath>" /tmp/invoice.pdf
```

## 通常の PDF に書き出す

`office-pdf <入力ファイル> <出力.pdf>` は文書を読み取り、検索・コピーできる日本語テキストを持つ配布・印刷用の PDF を作ります。単体テキストと、同じ拡張子の ZIP パッケージを開けます。成功すると出力先とページ数を表示します。入力の拡張子と形式を照合し、指定した PDF は全ページの生成が完了した時点で置き換えます。

3形式とも既定の krilla 経路で出力します。日本語の字体と色プロファイルは実行ファイルに含まれます。回帰試験で生成物を読み戻す場合は Python 3 と Poppler の `pdftotext`（Debian・Ubuntu の `poppler-utils`）を用意します。

```sh
cargo run --locked -p office-pdf -- tests/fixtures/weekly-report.jmd weekly-report.pdf
cargo run --locked -p office-pdf -- tests/fixtures/invoice.jsheet invoice.pdf
cargo run --locked -p office-pdf -- tests/fixtures/proposal.jslide proposal.pdf
```

- **文書**は既定で A4 縦を使い、原稿の `page.size` と `page.orientation` を反映します。見出し・段落・リスト・表を組み、ルビは親文字の上に、幅が足りない場合は直後の括弧内に描きます。画像・埋め込みは代替テキストやキャプションで示します。縦書き指定の原稿には横書きで出力した旨を表示します。
- **表**はシートごとに新しいページから始まります。明細は列と行、帳票は定義済みセルの A1 形式の位置と内容を表にします。計算列は列見出しに式を掲げ、各行と帳票セルに計算結果を表示します。未知関数は「未評価」と式を、評価に失敗したセルは理由を表示します。
- **スライド**は原稿の縦横比で1枚につき1ページです。タイトル・本文・表を配布対象とし、発表者ノートは省きます。`hidden: true` のスライドも原稿順に含み、「非表示」と表示します。

通常版の文書情報には原稿のタイトル、形式（件名）、作成ツール `office-pdf` が入ります。`gothic` と `mincho` は同梱の Noto Sans と Noto Serif の日本語字体 に対応し、使用した字形を埋め込みます。明細と帳票が A4 縦各1ページに収まる請求書には、既存の2ページの請求書レイアウトを使います。[同梱資産と許諾](crates/office-pdf/assets/README.md)

### 保存用 PDF/A と承認後の確定

`--archive` は3形式とも、原稿 ID・正規化原稿の SHA-256・原稿の日時を持つ PDF/A-2b を作ります。人間の承認を経た MCP の確定版には、承認済みの版・ハッシュと確定 ID・日時も記録します。業務検査を通る請求書の例は [invoice-valid.jsheet](tests/fixtures/forms/invoice-valid.jsheet) を参照してください。

```sh
cargo run --locked -p office-pdf -- --archive tests/fixtures/weekly-report.jmd report-archive.pdf
cargo run --locked -p office-pdf -- --archive tests/fixtures/invoice.jsheet invoice-archive.pdf
```

経路を明示する場合は CLI の `--backend krilla`、MCP の `OFFICE_PDF_BACKEND=krilla` を指定します。以前の設定にある `legacy` はエラーになるため、指定を外すか `krilla` に変更してください。

## デスクトップで文書・表・スライドを編集する

`crates/office-desktop` は Tauri 2 のデスクトップアプリです。ブラウザー版と同じ編集画面と保存処理を使い、OS のファイル選択で原稿を開きます。GUI のプラットフォーム依存と Cargo の機能統合を CLI・サーバーから切り離すため、ルートのワークスペースから除外し、専用のロックファイルを使っています。デスクトップをビルド・試験するにはマニフェストを明示します。[第62バッチのビルド手順と前提パッケージ](WORKLOG.md#再現手順)

```sh
# Ubuntu の GUI ビルドに必要なパッケージ
sudo apt-get install build-essential pkg-config libdbus-1-dev libgtk-3-dev libwebkit2gtk-4.1-dev
app=crates/office-desktop/Cargo.toml
cargo build --locked --manifest-path "$app"
cargo test --locked --manifest-path "$app"
# GUI ライブラリのない環境でコマンド層を試験する
cargo test --locked --manifest-path "$app" --no-default-features
```

デスクトップ版の入口には、現在のフォルダーのJK文章・JK表計算・JKプレゼン・JK契約書が並びます。配布物にはPDF書き出し用の `office-pdf` と共通のフォントを同梱しています。3OSのインストールと操作は[デスクトップ現地確認](docs/DESKTOP_CHECK.md)、日本語変換の確認は[日本語入力の手順](docs/IME_CHECK.md)を参照してください。

## ブラウザーで文書・表・スライドを編集する

### 入口から始める

フォルダーを指定すると、JK文章・JK表計算・JKプレゼン・JK契約書の4つが並ぶ入口が開きます。文書のないフォルダーには、サンプルを1点ずつ作ります。

```sh
cargo build --locked --release -p office-web -p office-pdf
target/release/office-web --folder ~/帳場 3000
```

- 入口では、フォルダーの直下にある文書を道具ごとに一覧します。記名押印欄のある文書は契約書に入ります。
- 「新しい…を作る」は、サンプルと同じ内容の文書に新しい名前を付けて作ります。
- 文書の「ファイル」から、別名での保存と PDF の書き出しができます。PDF には `office-web` と同じ場所の `office-pdf` を使います。
- 保存していない変更があるまま一覧へ戻ると、破棄してよいかを確認します。

他の端末から使うときは、HTTPS の中継（リバースプロキシー）を前に置き、ブラウザーで開くアドレスを `--origin https://名前:ポート` で指定します。本体は常に `127.0.0.1` で待ち受け、指定した名前以外からの操作を拒否します。**ログインの仕組みはないため、開ける人を中継側で限ってください。**

```sh
office-web --folder ~/帳場 --origin https://my-pc.example.ts.net:18107 18107
```

### 1つのファイルを開く

`office-web` にファイルを指定すると、その1ファイルを開きます。拡張子と内容が一致する `.jmd`・`.jsheet`・`.jslide` に対応し、単体テキストと ZIP パッケージのどちらも元の形式で保存します。週報はコピーを作って起動できます。

```sh
cp tests/fixtures/weekly-report.jmd /tmp/weekly-report.jmd
cargo run --locked -p office-web -- /tmp/weekly-report.jmd 3000
```

起動時に端末に表示される `http://127.0.0.1:3000/` をブラウザーで開きます。ポートを省略すると3000、`0` を指定すると空いているポートを使います。終了は端末で Ctrl+C です。

### 文書（.jmd）

1. 「閲覧」で見出し、段落、リスト、表を読みます。「目次」から見出しに移れます。縦書き指定の文書は横書きで表示し、設定を保存します。
2. 「編集」で見出し・段落・リスト項目の入力欄が開きます。ルビの親文字と読み、リンクの表示名、書式のある文字列は個別に直せます。閲覧に切り替えると、保存前の内容も確認できます。
3. 「保存」または Ctrl+S（macOS は ⌘+S）で同じファイルに反映し、画面に内容の SHA-256 を表示します。変更がなければ入力ファイルのバイト列を維持します。変更時はコアが正規形で書き戻すため、手書きの記号やフロントマターの書式・コメントは正規化の対象になります。

未知のディレクティブは「原文を保持」から確認できます。表のセルも書き換えられます。参照・埋め込みは閲覧用です。保存して再度開いたときに構造や未知の値が失われる編集はエラーになります。他のタブやツールが先にファイルを更新した場合は、入力欄の変更を控えてからページを再読み込みしてください。

### 契約書（.jmd）

記名押印欄のある文書は契約書として扱い、末尾に当事者ごとの欄を表示します。欄の書き方は [FORMAT_SPEC 3.4](docs/FORMAT_SPEC.md) にあります。「署名」を選ぶと、次の順に進みます。

1. 署名者の氏名と順番を確かめ、「この順番で署名を始める」を選びます。
2. 番の来た署名者が内容への合意を選び、「記名押印する」を選ぶと、その人の欄に印が付きます。
3. 全員が終わると完了です。途中で契約書の内容が変わると、それまでの記録は無効になり、最初からやり直します。

**この画面は流れを確かめるためのものです。** 本人確認、相手への送付、法的な電子署名は行いません。記録は文書と同じフォルダーの `.signing/` に置き、契約書のファイルと PDF には入りません。

### 表（.jsheet）

見積書のサンプルを作って開きます。指定したファイルが既にあれば、上書きせずにそのファイルを開きます。

```sh
cargo run --locked -p office-web -- --sample /tmp/見積書サンプル.jsheet 3000
```

手元の表は `office-web -- <ファイル.jsheet>` で開きます。デスクトップ版では「ファイル」の「開く」、または入口のJK表計算から表を選べます。

開くと列見出し（A、B、C…）と行番号のある格子が表示され、そのまま入力できます。シートは下のタブで切り替えます。「明細」の数量や単価を書き換えると、金額と、上に並ぶ小計・消費税額・見積合計が計算し直されます。計算は画面の入力に対して行い、ファイルは「保存」または Ctrl+S（macOS は ⌘+S）まで変わりません。

| 操作 | キー・マウス |
|---|---|
| 選択を動かす | クリック、矢印、Tab／Shift+Tab、Enter／Shift+Enter、Home／End、PageUp／PageDown。Ctrl を付けた矢印・Home・End は端まで |
| 入力する | そのまま入力（置き換え）、F2 またはダブルクリック（続きから）、上の数式バー |
| 確定・取り消し | Enter で下、Tab で右へ進む。Esc で取り消す。セル内の改行は Alt+Enter |
| 消す | Delete または Backspace |
| 格子から出る | 入力していないときの Esc（シートのタブへ移る） |

- 表のシートの数式は列ごとに設定されています（例 `= 数量 * 単価`）。計算列のセルを選ぶと、数式バーに列の式が出ます。画面から列の式は変更できません。
- 帳票のシートでは、`=` で始めるとセルの数式になります（例 `= SUM(明細.金額)`）。定義済みの範囲内なら、空いているセルにも入力できます。数字を文字として残すときは `'` を先頭に付けます。
- 計算できないセルには「0で割っています」などの理由を表示します。選ぶと、数式バーの下に説明と原因のセルが出ます。計算に使うセルが空のときの結果は「—」です。
- 全角の数字や `¥120,000` は数値として読みます。表の金額は最小単位の整数で入力します。書式付きの文章など構造のあるセルと、未知の列型は読み取り専用で、保存時もそのまま保持します。

### スライド（.jslide）

```sh
cp tests/fixtures/proposal.jslide /tmp/proposal.jslide
cargo run --locked -p office-web -- /tmp/proposal.jslide 3000
```

「スライド一覧」から各ページへ移り、タイトルと役割ごとのブロックを読みます。「発表者ノート」を開くと説明用の文章も確認できます。「編集」ではタイトル、本文の文字列、ルビ、ノートを個別に変更できます。「閲覧」で下書きを確認し、「保存」または Ctrl+S（macOS は ⌘+S）で書き戻します。

全形式とも、保存後に内容の SHA-256 が表示されます。変更のない保存では元のバイト列を維持します。競合やデータを保持できない編集では、理由を表示し、画面に入力内容を残します。

### 実装と動作確認

`GET /api/document` はファイル名、`format`、ヘッダー、元バイト列の `revision`、正規形の `content_hash` と、形式に応じて `blocks`・`sheets`・`slides` を返します。`sheets` の `display` は計算と書式を反映した表示文字列、`figures` は名前付きの帳票セルです。フォルダーを開いたときは、一覧が `GET /api/library`、新規作成が `POST /api/library`、各文書の API が `/files/<ファイル名>/api/` の下にあります。`POST /api/evaluate` は同じ `base_revision` と `edits` を受け取り、ファイルに書かずに計算結果を返します。保存できない編集は `rejected` に理由が入ります。`POST /api/document` は `base_revision` と `edits` を受け取り、保存後の同じ形式の応答を返します。本文はブロック ULID とインライン位置、表のセルはシート・行・列の ULID、帳票セルはシート ULID とセル参照で指定します。数値は API 上で `{"kind":"number","value":"3.25"}` のように渡し、JSON ファイルには数値として保存します。保存先はサーバー起動時に確定します。[コアの編集操作](crates/office-core/src/edit/structured.rs)・[ファイルの読み書き](crates/office-web/src/document.rs)

UI の HTML・CSS・JavaScript は実行ファイルに同梱され、Cargo のビルドだけで使えます。画面の動作を変更するときは TypeScript を編集し、`tsc -p crates/office-web/ui` で同梱の JavaScript を更新します。[画面と保存操作](crates/office-web/ui/app.ts)・[シートの表示と操作](crates/office-web/ui/sheets.ts)・[セルの移動と入力の読み取り](crates/office-web/ui/grid.ts)・[入口](crates/office-web/ui/home.ts)・[署名の流れ](crates/office-web/ui/signing.ts)

```sh
cargo test --locked --workspace
python3 crates/office-web/tests/smoke.py
```

2つ目は Python 3 と curl を使い、3形式それぞれの一時コピーでサーバーの起動、画面・API の取得、未編集保存のバイト一致、1か所の編集、office-inspect のハッシュ照合を行います。ループバックの待受を制限した環境では `python3 crates/office-web/tests/smoke.py --stdio` で、同じ HTTP リクエストを標準入出力から検証できます。

## 第1バッチの読み書きコア

`office-core` はバイト列から形式を判別し、文書を編集可能な Rust のモデルに読み込みます。単体テキストと Package 内の主ファイルには UTF-8、NFC、LF を使い、末尾に改行を1つ置きます。`content_hash` はこの正規化テキストの SHA-256 です。

| 拡張子 | 内容 | サンプル |
|---|---|---|
| .jmd | YAML フロントマターと Markdown 本文。ルビ、ブロック属性、ディレクティブを含む週次報告 | [週次報告書](tests/fixtures/weekly-report.jmd) |
| .jsheet | 列型付きの明細表と帳票レイアウト。式は文字列、式列の保存値は null | [請求書](tests/fixtures/invoice.jsheet) |
| .jslide | レイアウト、役割ごとのブロック、発表者ノートを持つスライド | [導入提案](tests/fixtures/proposal.jslide) |

### コードをたどる順番

1. [コアの入口](crates/office-core/src/lib.rs) に `load`、`save`、`content_hash`、`migrate` が集まっています。ZIP の場合はマニフェストとハッシュを照合し、主ファイルを単体テキストと同じ読み込み処理に渡します。
2. [共有モデル](crates/office-core/src/model/mod.rs) の `Document` から各形式の型に進めます。JSON の既知フィールドは構造体の宣言順で出力し、未定義のフィールドは同じオブジェクトの `extra` に保持します。
3. [Markdown の変換](crates/office-core/src/markdown/mod.rs) はフロントマターと本文を分けます。本文の入力は comrak の AST からブロックへ変換し、出力はブロックをたどって組み立てます。
4. [意味検査](crates/office-core/src/validation.rs) はモデルを読んで `Issue` を返します。たとえば列の型を追加する場合はここのセル検査と [読み書きテスト](crates/office-core/tests/codec.rs) を対にして変更します。

### ビルドと検証

Rust の stable ツールチェーンと rustfmt、Clippy を使います。リポジトリのルートで実行してください。

```sh
rustup component add rustfmt clippy
cargo build --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

```sh
cargo run --locked -p office-inspect -- tests/fixtures/weekly-report.jmd
cargo run --locked -p office-inspect -- tests/fixtures/invoice.jsheet
cargo run --locked -p office-inspect -- tests/fixtures/proposal.jslide
```

CLI は形式、題名、文書 ID、内容ハッシュと件数を表示します。構文・構造エラーでは行と列を標準エラーに出し、失敗終了します。ID 重複やセルの不整合は、ファイルを開いた上で問題箇所を表示します。

### ライブラリから使う

```rust
use office_core::{load, save, validate, content_hash};

fn rename(input: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut doc = load(input)?;
    for issue in validate(&doc) {
        eprintln!("{} {} {}", issue.code, issue.location, issue.message);
    }
    doc.meta_mut().title = "十一月の報告".into();
    let _digest = content_hash(&doc)?;
    Ok(save(&doc, doc.save_mode())?)
}
```

ZIP は先頭のマジックで判別します。`manifest.json` の `format`、`format_version`、`main` と `files` を読みます。`files` は主ファイル・アセット・派生物について `path` と SHA-256 の16進表記 `sha256` を持つ配列です。主ファイルは `document.jmd`、`sheet.jsheet`、`slides.jslide` のいずれかです。

`save(&doc, SaveMode::Package)` は主ファイルに加え、`doc.package_mut().files` に登録された `assets/<ULID>.<拡張子>` と `meta/` 配下のファイルをパス順に格納します。画像を含む原稿の例は [色見本](tests/fixtures/package/image.jmd) です。Package 内の画像・添付参照が欠けている場合、`validate` は `missing_asset` と参照の位置を返します。単体テキストに保存すると、アセットへの参照パスが本文に残ります。画像を利用する場合は同じ相対パスに実体を配置してください。

JSON の構造検証には同梱の [JSON Schema 2020-12](docs/schemas/office-file.json) を使います。形式 0.x と 1.x を読み、保存時は 1.0 に揃えます。JMD の手書き文書には初回読み込みで再現可能なブロック ID を割り当てます。保存後は表のセルや箇条書き内部の段落も同じ ID で再編集できます。仕様の補足と実測結果は [作業記録](WORKLOG.md) にあります。
