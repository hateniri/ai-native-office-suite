# 承認ワークフロー LangGraph サービス（第18バッチ）

固定週報を3人に回覧し、全員が同じ版を承認したときに製品の MCP で PDF を1件確定した。途中でプロセスを強制終了しても、残りの承認者は同じ依頼に応答できた。最終票を保存した後に原稿を変更したケースでは、旧版の PDF は0件で、新版の再承認後に1件になった。[指示書](BATCH18_INSTRUCTIONS.md)・[別紙3](WORKFLOW_SPEC.md)・[実装](../services/workflow-langgraph/)

## グラフと状態

`approval` と `finalize` が承認ノードを共有する。ワークフローごとに ULID を生成し、これをそのまま LangGraph の `thread_id` に使う。共通状態には開始時の `base_revision` を保存し、現在の版・ハッシュ・承認ラウンドは `payload` に持つ。各票には人間の actor、判断、時刻、コメント、ラウンドと対象ハッシュが残る。[共通 JSON Schema](schemas/workflow-state.json)

| 契機 | 状態と処理 |
|---|---|
| 開始・提示 | 実 stdio の `file_read_meta` から文書 ID・版・ハッシュを取得。`running → waiting` で手順・担当者・判断対象を `pending` に固定する。帳票の確定では指定した `invoice-jp`、または請求書レイアウトから選んだ同規則で事前検証する。製品も確定依頼時に構造と帳票を検証する。 |
| 順次・並列承認 | 順次は列の先頭1人、並列は未回答者ごとに LangGraph の `Send` で分岐し、各分岐が `interrupt` する。API は認証した本人の応答を interrupt ID に対応付けて `Command(resume=…)` を渡す。同じ実行ステップの他分岐はいったん票を返さずに合流し、未回答者に改めて interrupt を発行する。reducer で受けた判断を履歴に追記し、当ラウンドの actor ごとに集計する。 |
| 承認成立 | `waiting → running` で `content_hash_seen`・提示した版・現在の文書を照合。最後の手順で `approved_hash` を固定する。`approval` は `completed / approved`。今回の `finalize` は全員承認を必須とし、`verify_hash → pdf_finalize → notify → completed / finalized` と進む。`notify` はローカルの監査イベント。 |
| 却下・修正 | 理由付きの却下1票で `rejected`。修正依頼は開始者を担当とする `waiting`。再提出すると同じ ID のまま全承認手順をやり直す。過去ラウンドの判断を保持する。単独の `approval` では明示した `any / majority` にも対応し、成立時に未回答者を記録する。N2 の当面の扱いは従来どおり。 |
| 期限・取消・失敗 | `scan_deadlines()` を HTTP サービスが30秒間隔で呼ぶ。手順期限では同一ラウンド・手順の催促を1回記録。全体期限では `__timeout__` を渡し、グラフで `expired` にする。通常の応答でも期限を再照合する。開始者または設定した管理者の `__cancel__` は `cancelled`。原稿消失時は N3 の現行動作に従い `failed` で終了する。 |

## 製品との接続とハッシュ

コアには独立した `pdf_finalize` 公開ツールや正規化バイト列全体を返すリソースがない。そこで全票が揃い、Python のグラフが `approved_hash` を照合した時点で、開始者の MCP セッションから `workflow_start(workflow="finalize")` を呼ぶ。返された製品側ワークフローの ULID を SQLite に確保し、実行直前にもう一度 `file_read_meta` を読む。最後に投票した本人のセッションから、元の版とハッシュを指定して `workflow_approve` を呼ぶ。製品は PDF 保存時にも競合を検出する。サービスから原稿・製品 DB・生成先へのファイル操作は行わない。

サービス側の確定要求キーは `<thread_id>:<action step_id>`。最初は `pdf_finalize`、第2ラウンド以降は `pdf_finalize.r2` のように版の違う依頼を区別する。同一ラウンドの再送は同じキーを使う。製品内の保存キーは `<製品側ULID>:pdf_finalize`。監査に両キー・両ワークフロー ID・確定 ID を記録する。製品の PDF 監査には実行者 `service:workflow` と人間の最終承認者が残る。

実行時の比較対象はコアが返す SingleText の SHA-256 とリビジョンである。Python による独立計算は、固定3形式の正規化バイト列と、実 MCP の `doc_update_block` で見出しを変えた週報で確認した。後者は既知の正規ヘッダーに `doc_get(format="text")` が返した変更後の本文を組み合わせて SHA-256 を計算した。任意の未知ヘッダーやシート全体を現行 MCP の部分ビューから再直列化する機能は対象外である。[SingleText の仕様](FORMAT_SPEC.md)

| 固定原稿 | Python・`office-inspect`・実 `file_read_meta` で一致した SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

週報の独立計算にはリポジトリの正規化済み参照ファイルを使った。未正規化の入力ファイルそのものの SHA-256 は `bff769ecc4298a0667457ab51aa5ed6cdfb6c4e56b77ee6a2de6d89a27535b06` である。[正規化済み週報](../tests/fixtures/canonical/weekly-report.jmd)

## 永続化と監査

`SqliteSaver` と `durability="sync"` を使う。公開状態、各分岐の停止位置、監査イベント列を `checkpoints.sqlite3` に保存する。再開前には JSON Schema、グラフ版、スレッド ID、公開状態の SHA-256、`pending` と interrupt の内容を照合する。状態ディレクトリは原稿ワークスペースと開始者に結び付け、プロセスロックで書き手を1つにする。

監査の保管先は別ファイル `audit.sqlite3` の `events(workflow_id, seq, entry)`。開始、手順開始・完了、待機、再開、判断、照合の成否、製品側の依頼、エラー、終端を JSON で記録する。各行が `at / type / step_id / actor / executor / summary / document_revision / content_hash / round / status` を持つ。照合行には `matched` と現在値、確定行には製品の確定 ID・PDF ハッシュも入る。結果を返す前とサービス起動時にチェックポイントとログの連番・既存行の内容を照合し、未転記の末尾だけを追記する。更新・削除・既存連番の置換は SQLite のトリガーが拒否する。試験ではチェックポイントを削除した後も全監査行を読み出せた。

## 受け入れ検証の実測

サービス試験は24件成功、失敗・スキップともに0件。18件で状態・照合・製品境界を検証し、6件で別プロセスを停止・再開するか、実行中の製品との競合を発生させた。最終の全件実行は 2026-11-29 UTC、接続先の計測込みで288.232秒だった。[状態と製品の試験](../services/workflow-langgraph/tests/test_workflow.py)・[プロセス境界の試験](../services/workflow-langgraph/tests/test_recovery.py)

| 検証 | 観測結果 |
|---|---|
| 並列 interrupt の復元 | 依頼 `01M8MQTZB1MR5VBMRFDXM8B2NG` は3分岐で停止。1票の後に HTTP サービス（PID 2000394）を SIGKILL し、PID 2001137 で同じ DB を開いた。公開状態・監査9行が停止前と一致。残る2人の同時 POST は `waiting` 1件と `completed` 1件、PDF 1件。別の待機依頼は再起動後の理由付き却下で `rejected` になった。 |
| 承認成立後の変更 | 依頼 `01M8MQTDRAJ5Q0ZYK28NGVK0JC` は最終票が永続化された `running` で停止。タイトル変更後のリビジョンは2、ハッシュは `75a05fedfd514dd930c598a6250553ba2085b56ba6b0d8c59f8853c9b8b5ce94`。再開時の照合で `approved_hash=null`、第2ラウンドの `pending.diff_summary` に「承認後に変更あり」。第1ラウンドの製品側依頼・PDF は各0件。再承認後に第2版の PDF が1件となり、両ラウンドの票が残った。 |
| 照合と実行の間の編集 | サービスの直前照合が成功した後、製品が最終票を受け取る前に別の MCP セッションで編集。製品が競合を返し、旧依頼を取り消して再承認へ戻った。旧依頼を閉じた直後に強制終了したケースも同じ第2ラウンドに戻り、PDF は再承認まで0件。 |
| 確定直後の停止 | 依頼 `01M8MQT0E3ZWEH4R6HY93RHQ7D` で、製品の確定完了とサービス側の結果保存の間に SIGKILL。その後原稿を編集して再開した。製品側 ID `01M8MQT6831V200WHSGBJ2A400` から同じ確定 ID `01M8MQT8GN02D0646EVSMW6GQT` を回収。再度の復旧後も PDF ファイル・製品の保存行・サービスの確定イベントは各1件、監査全体は22行。ICC プロファイルの欠落による実レンダラーの障害も、修復後に同じ製品側依頼で確定した。 |
| 提示版・独立計算 | 誤った `content_hash_seen` は票数0のまま再提示。編集を戻してハッシュが同一でも、リビジョン1→3なら再承認となった。合成見出しのリビジョン2は MCP 本文からの独立計算と `file_read_meta` が `07c3bcab62c0c84eb5dc933e40101f6d100ad50482faf4ac49928041ad992264` で一致した。 |
| 期限・取り消し・破損 | 手順期限で催促1件、同じ走査の再実行で追加0件。時差付き全体期限で `expired` 1件。定期走査前の遅延票も受理0件。待機中の管理者取消と、製品への最終票送信前の再起動後の開始者取消はいずれも PDF 0件。書き換えたチェックポイントは再開時のダイジェスト照合で検出した。 |
| 通信・製品回帰 | 全試験と子プロセスを `strace -f -e trace=connect,bind` で計測。IP の `connect` は11回すべて `127.0.0.1` 宛て、ループバック外は0回。製品は `cargo test --locked --workspace` で164件成功・失敗0・無視0。`cargo fmt --check` 出力0 B、`cargo clippy --locked --workspace --all-targets -- -D warnings` 警告0。実 MCP は公開34ツール。`--print-registry` と定義 JSON は全76,591 B一致、SHA-256 は `ff49f5d00dfc75310f1335a8998d622e6963e4ec0272e39bb086c38a95381211`。 |

## 再実行

検証環境は Linux、CPython 3.14.4、SQLite 3.46.1。LangGraph は安定版 1.2.24、チェックポイント共通部は 4.3.2、SQLite 実装は 3.1.3 に固定した。動的分岐の interrupt ID、再開入力、保存形式を同じ組み合わせで再現するためである。推移依存を含む46配布物の版と、状態検証に使う jsonschema 4.25.1 を記録した。[依存一覧](../services/workflow-langgraph/requirements.txt)・[LangGraph 1.2.24](https://pypi.org/project/langgraph/1.2.24/)・[SQLite チェックポインタ 3.1.3](https://pypi.org/project/langgraph-checkpoint-sqlite/3.1.3/)・[interrupt の仕様](https://docs.langchain.com/oss/python/langgraph/interrupts)

リポジトリのルートから次を実行する。試験は一時ディレクトリに固定原稿を複製し、合成の本人資格と製品の実バイナリを使う。PDF/A 生成は製品と同じローカルのレンダラー・フォント・sRGB ICC プロファイルを使う。

```sh
cargo build --locked --workspace
cd services/workflow-langgraph
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python -m unittest discover -v -s tests
```

オフラインで再現する場合は同じ Python・プラットフォームで `python3 -m pip download --only-binary=:all: -r requirements.txt -d /path/to/wheels` を先に実行し、インストール時に `--no-index --find-links /path/to/wheels` を渡す。今回、通常のサンドボックスでの初回取得は PyPI の名前解決で失敗した。同じ制限下で `python3 -m pip download --retries 1 --timeout 8 --only-binary=:all: -d /tmp/workflow-wheels langgraph==1.2.24 langgraph-checkpoint-sqlite==3.1.3 jsonschema==4.25.1` を実行すると `Name or service not known` となる。許可された環境で wheel を取得し、作業ツリーの `target/` 下に `--no-index` でインストールして `pip check` を完了した。実行中のサービスはトレーシングを無効にし、標準入出力で製品に接続する。

ローカルで起動するには、製品ワークスペースに登録済みの、編集可能な人間の開始者の資格を `OFFICE_MCP_TOKEN` に設定する。サービスの作業ディレクトリで次を実行する。

```sh
.venv/bin/python -m workflow_service --office-mcp ../../target/debug/office-mcp \
  --workspace /path/to/local-workspace --state-dir /path/to/local-state --port 8765
```

API は `127.0.0.1` に bind し、各呼び出しの `Authorization: Bearer <本人のMCPトークン>` を実 stdio セッションの `office_get_capabilities` で認証する。本文の actor 指定は受け付けない。資格情報は状態と監査に保存しない。

| 呼び出し | 入力・結果 |
|---|---|
| `POST /workflows` | 開始者が例として `{"path":"weekly-report.jmd","graph_id":"finalize","steps":[{"assignees":["user:alice","user:bob"],"mode":"parallel"}]}` を送る。応答に `workflow_id` と `pending` が入る。 |
| `GET /workflows/<id>`、`GET /workflows/<id>/history` | 参加者またはローカル管理者が状態・監査を取得する。 |
| `POST /workflows/<id>/resume` | `pending` の `step_id` と `round`、提示された `content_hash` を `content_hash_seen` として送り、`decision` に `approve / reject / request_changes` を指定する。却下・修正依頼には `comment` が必要。修正待ちには開始者が `resubmit` を送る。 |
| `POST /workflows/<id>/cancel`、`POST /workflows/<id>/recover` | 空の JSON オブジェクトで取り消し、または実行途中のチェックポイントから続行する。製品への最終票がまだ必要なら、その本人が再接続する。確定済みの場合は保存済みの成果を回収する。 |

## 運用上の制約と要確認

- ローカル1ワークスペース・1開始者・単一書き手の実装。読み取りと製品側依頼の作成には設定済み開始者の資格を使う。製品の公開 API は人間の資格を必要とするため、最後の判断は本人のセッションで渡す。サービス専用主体への文書アクセス委任、複数の開始者、OIDC、Tauri 同梱、旧グラフ版からの移行、90日経過後の自動削除は後続。
- 正規化済み原本の全面エクスポートが公開 MCP に加わるまで、任意の文書を独立して再ハッシュするための全バイト取得には制約がある。本文と票が同じ版に結び付くことは、提示時・応答時・確定直前・製品側の保存時の照合で担保する。
- N2 は差し戻し1票で終端。N3 は承認時または確定直前の原稿消失で終端 `failed`。原稿復元後も同じ依頼は再開できない。両規則の設計判断を継続する。
- 承認から確定・L1 署名までを扱う `approval_to_signing` は第20バッチで実装した。[第20バッチの結果と再実行方法](WORKFLOW_LANGGRAPH_COMPOSITE.md)
- L2 PAdES 実署名、L3・JPKI、PostgresSaver によるサーバー運用、実ネットワーク越しの配備、通知チャネル連携は後続。TSA と L2 運営者証明書の選定、D-011・D-014・D-015 の確定と製品への CRDT 組み込みは本人判断待ち。
