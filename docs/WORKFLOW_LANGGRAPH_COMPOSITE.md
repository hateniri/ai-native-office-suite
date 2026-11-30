# 第20バッチ　LangGraph サービスの承認・確定・L1 署名

ローカルサービスの `approval_to_signing` で、固定週報の承認から確定 PDF への2人の L1 署名まで完了した。親の `workflow_id` は全段で共通で、`result` に `approved_hash`、`finalized_id`、`signing_id` が順に加わる。署名の最終ハッシュは、取り出した PDF バイト列から独立に計算した SHA-256 と一致した。[指示書](BATCH20_INSTRUCTIONS.md)・[別紙3のワークフロー仕様](WORKFLOW_SPEC.md)

## 状態と MCP 境界

| 親の段 | 処理と保存する成果 |
|---|---|
| `approval` | 第18バッチの入力検証・承認者別の interrupt・票の集約を使う。必要数の本人票を受けると、提示した原稿の正規化ハッシュを `result.approved_hash` として同期保存する。 |
| `finalize` | 既存ノードが MCP から原稿 ID、版、正規化ハッシュを再取得する。開始者が製品の子ワークフローを作り、最後の承認者の資格で同じ版に対して `workflow_approve` を実行する。親が確定を受領すると、`finalized_id`、`pdf_hash`、原稿の ID と版を保存する。 |
| `signing` | 別の LangGraph ノードが製品の子と `signing_get_status` の照合を経て `signing_id` を保存する。送信・署名は製品の `signing_request`・`signing_sign`、取り消しは `signing_cancel` を呼ぶ。完了時に `signing_verify` で証跡と最終ハッシュを検証する。 |

確定と署名準備の間にも原稿が編集され得る。独立した `file_read_meta` と `signing_prepare` の2呼び出しでは、この間の編集を検出できない。このため複合の場合は、確定用の子に第19バッチの製品 `approval_to_signing` を選び、開始時に固定した署名者・順序・期限を渡す。製品は原稿と確定版を照合し、書き込みロックの下で署名依頼の下書きを作る。製品が一度の応答で両方の ID を返しても、親は確定と署名準備を別々のチェックポイントに記録する。[製品の照合処理](../crates/office-mcp/src/workflow/composite.rs)・[サービスのグラフ](../services/workflow-langgraph/workflow_service/graph.py)

`approved_hash` は原稿の SingleText 正規化バイト列に対応する。確定 PDF には原稿 ID、承認ハッシュ、確定 ID が埋め込まれ、その PDF のバイト列に対する `pdf_hash` が署名の `document_hash` と完了時の `final_hash` になる。下書き作成後の原稿編集は、署名者に提示される PDF に影響しない。

## 呼び出しと再開

サービスを起動する前に、ローカルの製品ワークスペースに編集可能な開始者と参加者を登録し、開始者の資格を `OFFICE_MCP_TOKEN` に設定する。各 HTTP 要求はその操作をする本人の `Authorization: Bearer <MCP token>` を使う。起動例は `services/workflow-langgraph` ディレクトリで実行する。

```sh
.venv/bin/python -m workflow_service --office-mcp ../../target/debug/office-mcp \
  --workspace /path/to/workspace --state-dir /path/to/service-state --port 8765
```

開始者が `POST http://127.0.0.1:8765/workflows` に送る JSON の例を示す。例の人間と週報は試験で使う合成アカウントと固定原稿である。

```json
{
  "graph_id": "approval_to_signing",
  "path": "weekly-report.jmd",
  "steps": [{"assignees": ["user:alice"]}],
  "signing": {"mode": "sequential", "signers": [{"actor": "user:bob"}, {"actor": "user:chi"}]},
  "idempotency_key": "weekly-start-01"
}
```

| API | 要求・応答 |
|---|---|
| `POST /workflows/<id>/resume` | 最新の `pending.step_id`、`round`、`content_hash` をそれぞれ `step_id`、`round`、`content_hash_seen` に渡す。承認者は `decision` に `approve`、`reject`、`request_changes` のいずれかを指定し、却下・修正依頼には `comment` で理由を添える。開始者の `resubmit` で次ラウンドに進む。 |
| 同じ `/resume` の署名段 | 下書きでは開始者が `send` を送り、HTTP 409 の `confirmation_required` に含まれる差分を確認して、同じ引数とキーに `confirmation_token` を追加して再送する。各署名者は提示された PDF ハッシュと `viewed`、`agree`、または理由付きの `decline` を送る。順序・権限・証跡は製品が管理する。 |
| `POST /workflows/<id>/cancel` | 開始者が任意の `reason` とキーを添えてプレビューを取得し、トークンを追加して再送する。承認・確定中の確認はサービスが原稿の版、親の状態、開始者、理由に結び付けて保存する。署名段では製品が既署名者を含む差分を作る。確認後に署名が進んだ場合は再確認を求める。 |
| `GET /workflows/<id>`、`GET /workflows/<id>/history` | 参加者が親の状態・追記専用の監査を取得する。署名待ちでは製品の証跡を読み、直接 MCP から行われた判断や期限切れも親に反映する。停止時の `stopped` は段・コード・判断主体・理由を持つ。 |
| `POST /workflows/<id>/recover` | 同じ状態ディレクトリで再起動し、保存したノードから実行する。製品に最後の承認をまだ渡していない場合は、その承認者の資格で実行する。製品が先に処理を終えていた場合は、保存済みの成果を読み戻す。 |

開始・各判断には操作ごとの `idempotency_key` を指定できる。同じ開始要求の再送は同じ親の現在状態を返す。同じ本人の票や署名の再送は元の判断として処理する。異なる引数に同じキーを使うとエラーになる。サービス側の開始と票は `checkpoints.sqlite3`、署名操作は製品の既存の冪等記録で復元する。サービスには署名用の状態機械を持たず、鍵・Bearer 資格・確認トークンをグラフや監査に渡さない。

## 実測と受け入れ条件

2026-11-30 UTC の全サービス試験は39件（既存24件、新規15件）が609.987秒で成功し、失敗・エラー・スキップは0件。サービスと全子プロセスを `strace` で計測したところ、IP の `connect` は22回すべて `127.0.0.1` 宛てだった。HTTP サーバーの bind は4回すべて `127.0.0.1`。依存ライブラリの IPv6 利用可否の確認による `::1` への bind は18回で、ループバック外への接続は0回だった。

通しの実測例では親 `01M8MZ35EXSKVCP1J88MFECSHV` に週報の承認ハッシュ `sha256:18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、確定 ID `01M8MZ3CGZQ47ZNNQZYJS21RKV`、署名 ID `01M8MZ3DA60S5S3QCJVRY39A68` を保存した。確定 PDF と署名の最終ハッシュはいずれも `sha256:731a0e2b2758efef4ebbfe23c8553f9b376402dddbb4209fd5ad2ada0b429673` だった。ID と確定日時は実行ごとに生成されるため、再実行時はその実行内でハッシュを照合する。

すべてのケースで実 LangGraph、同期保存の SqliteSaver、stdio の実 `office-mcp`、固定フィクスチャと合成人物を使用した。製品が応答した直後や票を集約する直前には、サービスプロセスを強制終了した。確定から署名準備までの境界は試験用 SQLite トリガーで止めた。開始 ID の予約直後と取り消し確認の受理直後は、サービスの次処理で例外を発生させ、同じ状態ディレクトリから開き直した。[複合試験](../services/workflow-langgraph/tests/test_composite.py)

| 条件 | 観測結果 |
|---|---|
| (a) 通し | 3人中2人の並列多数決の後、開始者が送信を確認し、2人が並列の L1 署名を完了。サービスの保存履歴に3成果が0→1→2→3件と順に現れた。PDF 252,693 B、署名2件、完了レポートは JSON と PDF の一式で封印1件、署名証跡13件。 |
| (b) 却下・修正依頼 | 修正依頼「契約期限を明記」が理由・判断者とともに承認段に残る。開始者の再提出後、第2ラウンドで理由付き却下。両ラウンドを通して製品の子、PDF、エンベロープは0件。 |
| (c) 原稿変更 | 承認直後に停止して原稿を編集。旧版の成果物は0件で、再承認後のハッシュは `75a05fed…b5ce94`。別の試験では PDF 確定後・署名準備前に原稿を編集して元の内容に戻した。正規化ハッシュが同じでも版1→3を検出し、親は `failed / revision_conflict`、確定 ID を保持し、エンベロープ0件。 |
| (d) 辞退 | 1人目の合意後、2人目が製品 MCP から「支払条件の再確認」を理由に辞退。親は `rejected`、署名は `declined`、`stopped` に署名段・辞退者・理由が一致。署名1件、完了レポート0件。 |
| (e) 期限 | 全体期限より早い署名期限で親・署名とも `expired` となった。期限イベントは1件、遅延合意を拒否し署名0件。確定段で全体期限を迎えた別ケースは `stopped.stage=finalize`、PDF 0件。 |
| (f) 取り消し・権限 | 承認・確定・部分署名後の全段で開始者の確認が必要。管理者・指名外の判断を拒否し、部分署名が進む前の取り消しトークンを拒否した。新しい確認では既署名者と理由を保存。承認段で確認を受理した直後の停止からも取り消しが復元された。 |
| (g) 再起動・再送 | 製品が確定・送信・最終合意を記録し、サービス側が結果を保存する前の3か所で SIGKILL。同じキーで再開し、PDF 1件、エンベロープ1件、署名2件、封印1件、証跡13件のまま完了。開始 ID の予約直後、票の受理直後も復旧した。HTTP 試験では送信確認を挟んでサービスを再起動し、同じ最終合意を2接続で送った。 |
| (h) 未対応水準・入力 | 全体既定と署名者別の双方で L2・L3 は `unsupported`、`details.supported_levels=["L1"]`。親・成果物の作成前に拒否。確定後に判明する署名欄のページ超過は署名段で `validation_failed`、確定 ID を保持しエンベロープ0件。 |

### 製品回帰と既存チェックポイント

| 対象 | 実測 |
|---|---|
| Rust ワークスペース | ビルド成功。テスト175件成功、失敗0、無視0。`cargo fmt --check` 出力0 B、全ターゲットの Clippy は警告0。 |
| 固定原稿の正規化 SHA-256 | 週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。3件とも固定値と一致。 |
| 公開 MCP | 実 stdio の `tools/list` は34件。`--print-registry` は定義 JSON と88,499 B 全バイト一致。SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。 |
| 第18バッチ形式の保存状態 | 起点 `a6d2ede` のサービスで単独 `approval` と `finalize` に各1票を保存し、今回のサービスで再開した。状態・既存監査（各7行・9行）が一致し、残る本人票で2件とも完了。確定 PDF は1件。 |
| 帳票とスライドの通し | `forms/invoice-valid.jsheet`（`invoice-jp` 適用、PDF 140,851 B）と `proposal.jslide`（PDF 123,997 B）も各1人の L1 署名で完了し、独立計算した PDF ハッシュが一致。`invoice.jsheet` は発行者・取引日などの必須項目の不足を検出し、承認待ちに入る前に停止した。 |

## 再実行

リポジトリのルートで実行する。ローカルの PDF レンダラー・フォント・sRGB ICC プロファイルを含む製品ビルド環境が必要となる。この検証では Linux、CPython 3.14.4、SQLite 3.46.1、LangGraph 1.2.24、チェックポイント共通部 4.3.2、SqliteSaver 3.1.3 を使用した。[依存の固定一覧](../services/workflow-langgraph/requirements.txt)

```sh
cargo build --locked --workspace
cargo test --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
target/debug/office-mcp --print-registry | cmp - docs/schemas/mcp-tools.json

cd services/workflow-langgraph
python3 -m venv .venv
.venv/bin/python -m pip install --no-index --find-links /path/to/wheels -r requirements.txt
.venv/bin/python -m pip check
.venv/bin/python -B -m unittest discover -v -s tests
```

`/path/to/wheels` には固定依存のローカル wheel ディレクトリを指定する。今回の環境では第18バッチの `target/batch18/venv` と `target/batch18/wheels` を再利用した。複合15件に絞るには上の unittest に `-p test_composite.py` を加える。通信の再計測はループバックとプロセス追跡を許可した環境で実行する。

```sh
strace -f -qq -e trace=connect,bind -o /tmp/workflow-network.trace \
  .venv/bin/python -B -m unittest discover -v -s tests
rg 'connect\(.*sa_family=AF_INET|bind\(.*sa_family=AF_INET' /tmp/workflow-network.trace
```

## 継続事項

TSA と L2 運営者証明書の選定、D-011・D-014・D-015 の確定は本人判断待ち。N2（差し戻し票の集約）・N3（原稿消失時の扱い）は検討を継続する。L2 PAdES・L3/JPKI、プラグインの動的コードロード、製品への CRDT 組み込み、PostgresSaver への移行は後続となる。
