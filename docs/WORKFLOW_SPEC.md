# 別紙3 LangGraph状態設計 v0.1

対象: 日本向けAIネイティブオフィススイート
位置づけ: 要件定義書 第9章の詳細化。承認・確定・署名のワークフローを LangGraph で実装するための状態設計の規範。MCPツールの外形は別紙2 第6.7 / 6.8 節、本別紙はその内側の状態遷移を規定する。

---

## 0. 配置と境界（最初に決めること）

### 0.1 ワークフロー層はコアの外に置く
- コアは Rust であり、LangGraph は Python / TypeScript の仕組みである。コアに混ぜない
- ワークフロー層は独立したサービス（以下、ワークフローサービス）として動かす
  - サーバー配置: 独立プロセス。チェックポイントは Postgres
  - ローカル配置（デスクトップ版）: Tauri のサイドカーとして同梱プロセスを起動する。チェックポイントは SQLite。オフラインで完結する
- 実装言語は Python（LangGraph）を正とする。理由: チェックポインタと interrupt の実績が最も厚く、承認系の事例が多い。TypeScript版への移植が必要になった場合は、本別紙の状態スキーマをそのまま持ち越せる形にしておく（状態は言語非依存のJSONで定義する、第2章）

### 0.2 コアとの接続は MCP のみ
- ワークフローサービスは文書ファイルに直接触らない。文書の読み書き、検証、確定、署名準備はすべて別紙2の MCP ツール経由で行う
- これにより、人間・AI・ワークフローの全操作が同じ監査ログに残り、権限とリビジョンの規則も一箇所で効く
- ワークフローサービスは「1つのAIエージェント」としてコアに認証される（actor = `workflow-service`）。ただし承認の判断は人間の actor で記録され、サービスは代理実行者として併記される（別紙2 1章）

### 0.3 状態の持ち主
- ワークフローの進行状態の正本は、LangGraph のチェックポインタに置く
- 文書の正本はコアに置く。ワークフロー状態には文書の内容を持たず、文書ID・リビジョン・ハッシュだけを持つ
- 監査用のイベント履歴は、チェックポインタとは別に追記専用のイベントログ（第7章）にも残す。チェックポインタは再開のため、イベントログは監査のためのものと役割を分ける

## 1. ワークフローの種別

v0.1 で定義するグラフは3つと、それらを繋ぐ1つの複合テンプレートとする。

| graph_id | 目的 | 主な終端 |
|---|---|---|
| approval | 順次・並列の承認 | approved / rejected / changes_requested |
| finalize | 検証→承認→確定PDF生成 | finalized（確定IDを返す） |
| signing | 確定PDFへの署名依頼と完了待ち | signed / declined / expired |
| approval_to_signing | 承認→確定→署名 の一気通貫（複合） | signed |

- グラフ定義には版を持たせる（`graph_version`）。実行中のワークフローは開始時点の版で最後まで動き、新規開始だけが新しい版を使う（第8章）

## 2. 共通状態スキーマ

すべてのグラフは次の共通状態を持つ。グラフ固有の項目は `payload` の中に入れ、共通部分の形を崩さない。機械可読な定義は `schemas/workflow-state.json`。

| 項目 | 型 | 意味 |
|---|---|---|
| workflow_id | ULID | ワークフローのID。LangGraph の thread_id と一致させる |
| graph_id | string | 上表の種別 |
| graph_version | string | グラフ定義の版 |
| document_id | ULID | 対象文書 |
| base_revision | integer | 開始時点の文書リビジョン |
| approved_hash | string \| null | 承認が成立した時点の content_hash。実行時の照合に使う（第5章） |
| initiator | string | 開始者の actor ID |
| status | enum | 第3章の状態 |
| steps | Step[] | 手順の定義と各手順の結果（2.1） |
| current_step | integer | 現在の手順番号（並列時は複数になりうるため、その場合は最小の未完了番号） |
| pending | object \| null | interrupt 中の提示内容（2.2）。待機していないときは null |
| result | object \| null | 終端時の成果（確定ID、署名IDなど） |
| error | object \| null | 失敗時の構造化エラー（別紙2 4.3 の形式に合わせる） |
| created_at / updated_at | RFC3339 | 作成・更新日時 |
| deadline | RFC3339 \| null | 全体の期限。過ぎたら expired（第6章） |
| payload | object | グラフ固有の状態 |

### 2.1 Step（手順）
```json
{
  "step_id": "s1",
  "kind": "approval",
  "title": "部長承認",
  "assignees": ["user:tanaka"],
  "mode": "sequential",
  "quorum": "all",
  "status": "waiting",
  "decisions": [
    { "actor": "user:tanaka", "decision": "approved", "comment": "問題なし", "at": "2026-11-28T15:00:00+09:00" }
  ],
  "deadline": "2026-12-01T18:00:00+09:00"
}
```
- kind: approval（人間の判断）/ check（自動検証。例: validate_form、sheet_evaluate）/ action（MCPツールの実行）/ notify（通知）
- mode（approval時）: sequential（列の順に1人ずつ）/ parallel（全員同時）
- quorum（parallel時）: all（全員承認）/ any（1人で可）/ majority（過半数）
- decisions は追記のみ。判断の取り消しは「新しい判断で上書き」ではなく、履歴として両方残す

### 2.2 pending（interrupt の提示内容）
承認待ちで止まっている間、承認者に見せる内容を固定する。
```json
{
  "kind": "approval",
  "step_id": "s1",
  "title": "部長承認",
  "summary": "請求書 2026-11（合計 378,400円）の承認をお願いします",
  "document_id": "01J9…",
  "revision": 12,
  "content_hash": "sha256:…",
  "diff_summary": "前回承認時から明細が2行追加されています",
  "actions": ["approve", "reject", "request_changes"],
  "requested_at": "2026-11-28T14:30:00+09:00"
}
```
- 承認者は文書そのものではなく、この pending と文書の現物（MCPリソース経由）を見て判断する
- `content_hash` が承認の対象を特定する。承認後に文書が変わっていた場合の扱いは第5章

## 3. 状態遷移

共通の status と遷移を次のとおりとする。グラフ固有の内部状態は payload 側で持ち、共通 status の意味は変えない。

```
running ──(人間の判断が必要)──> waiting ──(再開入力)──> running
running ──(全手順完了)──> completed
running / waiting ──(差し戻し確定)──> rejected
running / waiting ──(開始者・管理者が取り消し)──> cancelled
running / waiting ──(期限超過、第6章)──> expired
running ──(復旧不能な失敗)──> failed
completed / rejected / cancelled / expired / failed は終端（以後遷移しない）
```

- `waiting` の間もチェックポイントは保存されており、プロセスが落ちても失われない
- 終端状態への遷移時に、結果（result）と最終イベントを必ず記録する
- rejected と changes_requested の違い: 承認グラフでは「修正依頼」は rejected の一種ではなく、文書の修正後に同じワークフローを再開できる中間結果として扱う。実装上は status を `waiting` に戻し、pending に「修正待ち（担当: 開始者）」を入れる。修正が済んで再提出されたら承認手順をやり直す。ワークフロー自体を終了させて作り直すことはしない

## 4. interrupt と再開

### 4.1 止め方
- approval 手順に到達したノードは、pending を組み立てて LangGraph の interrupt を発する
- interrupt の時点でチェックポイントが保存され、グラフはそこで停止する。ポーリングで状態を保持しない

### 4.2 再開入力（resume）
承認系ツールの呼び出し（別紙2 workflow_approve 等）は、API層が次の形に変換してグラフへ渡す。
```json
{
  "step_id": "s1",
  "actor": "user:tanaka",
  "decision": "approved",
  "comment": "問題なし",
  "content_hash_seen": "sha256:…"
}
```
- actor の本人性は API層（認証）が保証する。グラフは resume 内の actor を信用する設計とし、グラフ単体を外部に公開しない
- `content_hash_seen` は、承認者が見た版のハッシュ。現在の文書ハッシュと食い違う場合は、その承認を無効とし、pending を新しい版で組み立て直して再び止まる（見ていない版への承認を成立させない）
- decision は approve / reject / request_changes の3値。reject は理由（comment）を必須とする（API層で検証）
- 印影の表示（DECISIONS.md D-007）: 承認が成立した手順については、承認者の印影を画面と確定PDFに表示できる。印影は承認の記録（actor、日時、content_hash）と結び付いてレンダリングされる表現であり、それ自体に証拠力は無い。単独で貼れる画像スタンプとしては提供しない

### 4.3 並列承認の実装
- parallel 手順は、承認者ごとに分岐して各分岐が interrupt する（LangGraph の動的分岐を使う）
- decisions の集約は reducer で行う: 追記専用リストへの append と、actor をキーとする辞書のマージ。後着の判断が先の判断を消さない形にする
- quorum を満たした時点で残りの分岐は打ち切り、手順を完了とする。打ち切られた承認者には notify 手順でその旨を伝える

## 5. 実行時の一貫性（承認と文書の結び付け）

承認系ワークフローの核心として、次の規則を置く。

1. 承認が成立した瞬間の content_hash を `approved_hash` に記録する
2. action 手順（確定、署名依頼など）は実行直前に文書の現在のハッシュを MCP 経由で取得し、`approved_hash` と照合する
3. 食い違う場合、action は実行しない。ワークフローは承認手順へ戻り、新しい版で再承認を求める（pending の diff_summary に「承認後に変更あり」と明記）
4. これにより「承認されたものと違う内容が確定・送信される」事故を構造で防ぐ

- リビジョンについても同じ照合を行うが、正はハッシュとする（リビジョンは同一サーバー内でのみ意味を持ち、ハッシュは移行後も通用するため）

## 6. 期限・催促・取り消し

- LangGraph 自体にはタイマーがないため、期限管理はワークフローサービスの定期ジョブ（スケジューラ）が担う
  - ジョブは waiting 状態のワークフローを走査し、手順の deadline に応じて催促通知（notify）を送る。催促は状態を変えない
  - 全体 deadline を過ぎたら、ジョブが特殊な再開入力 `{ "decision": "__timeout__" }` をグラフへ渡し、グラフ側が expired へ遷移させる。状態遷移の判断はグラフ内に閉じ、ジョブはきっかけだけを与える
- 取り消し（workflow_cancel）も同様に `{ "decision": "__cancel__", "actor": … }` の再開入力として実装し、どの状態からでも終端へ寄せられるようにする
- 署名グラフの「署名者の期限切れ・辞退」も、外部からのイベントを再開入力として受ける形に統一する（第9章）

---

## 7. 監査とイベントログ

- グラフの全遷移（開始、手順の開始・完了、判断、再開、失敗、終端）でイベントを1件ずつ、追記専用テーブルへ記録する
```json
{
  "workflow_id": "01J9…", "seq": 7, "at": "2026-11-28T15:00:00+09:00",
  "type": "decision", "step_id": "s1",
  "actor": "user:tanaka", "summary": "承認（コメントあり）",
  "document_revision": 12, "content_hash": "sha256:…"
}
```
- seq はワークフロー内で単調増加。欠番があれば欠落として検出できる
- イベントログはチェックポインタとは別系統に二重で持つ。チェックポインタを消しても（保持期間切れ等）監査が残るようにするため
- コア側の監査ログ（別紙2 4.5）にも、action 手順のMCP実行は通常どおり残る。両者は workflow_id と content_hash で突き合わせできる

## 8. 冪等性・障害復旧・グラフの版

### 8.1 冪等性
- action 手順のMCP呼び出しには、必ず `idempotency_key = "<workflow_id>:<step_id>"` を付ける
- ノードがクラッシュ後に再実行されても、コア側で二重適用にならない（別紙2 3章）
- notify 手順は二重送信がありうる前提で、文面に workflow_id を含め、受け手が重複と分かるようにする（完全な防止はしない）

### 8.2 クラッシュ復旧
- プロセス再起動後は、チェックポインタから全スレッドの状態を復元できること。再開は「最後のチェックポイントから」が既定であり、手順の途中結果はチェックポイント単位でしか保証しない
- 受け入れ条件として、次を試験に含める: 承認待ちでプロセスを落とす→再起動→承認で再開できること。action 実行直後に落とす→再起動→二重確定にならないこと

### 8.3 グラフ定義の版管理
- 状態に graph_version を持たせ、チェックポイントの復元時に定義の版と照合する
- 版が違うスレッドは旧定義で開く。旧定義は「現行と直前の2版」だけを保持する（別紙1の形式サポート方針と揃える）
- 状態スキーマ自体を変更する場合は、読み込み時に旧状態を新スキーマへ寄せる変換（state migration）を定義側に用意する

### 8.4 チェックポインタの選択
| 配置 | チェックポインタ | 備考 |
|---|---|---|
| ローカル（デスクトップ） | SqliteSaver | ファイルは文書データと同じ保管領域に置く。バックアップ対象に含める |
| サーバー | PostgresSaver | 既存の Postgres があれば相乗り可。専用DBでもよい |
- 保持期間: 終端から90日を既定とし、その後はイベントログ（第7章）だけを残してチェックポイントは消す。保持期間は配置ごとに設定可能とする

## 9. グラフ詳細

### 9.1 approval（承認）
手順列は開始時に params で与える（承認者の列、mode、quorum、期限）。
```
start → [手順1 approval] → [手順2 approval] → … → 集約 → completed(approved)
                              └ 差し戻し → rejected（理由つき）
                              └ 修正依頼 → waiting（修正待ち）→ 再提出 → 手順1からやり直し
```
- check 手順を開始直後に入れられる（例: 必須項目の検証に失敗した文書は承認へ回さない）

### 9.2 finalize（確定）
```
start → check: validate_form（帳票の場合） → approval（任意、params で有無） 
      → verify_hash（第5章の照合） → action: pdf_finalize → notify → completed
```
- pdf_finalize は破壊的操作であり、別紙2の確認プロトコルも併用する。ワークフロー内の承認が成立している場合は、その承認を確認の代替として扱ってよい（ただし approved_hash の照合は必須）。この「代替可」は本別紙で明示的に認める運用とし、監査にはワークフロー承認で代替した旨を残す

### 9.3 signing（署名）
```
start → action: signing_prepare → action: signing_request（送信）
      → waiting: 署名者の応答待ち（interrupt で停止し、署名基盤からの完了通知を再開入力として受ける）
      → 全員完了 → action: signing_verify → completed(signed)
      → 辞退 → rejected相当（status は completed ではなく rejected、理由に辞退者）
      → 期限切れ → expired
```
- 署名の実処理（本人確認、タイムスタンプ）は外部の署名基盤／自前実装の責務であり、本グラフは「依頼と状態の追跡」に徹する。署名方式の詳細は署名別紙で決める（要確認のまま）

### 9.4 approval_to_signing（複合）
- approval → finalize → signing を1つのワークフローとして連結するテンプレート
- 実装は3グラフの直列実行とし、状態は親ワークフローが持ち、各段の成果（approved_hash、finalized_id、signing_id）を result に積んでいく
- 途中の段で止まった場合、再開はその段から。最初からやり直さない

## 10. MCPツールとの対応（別紙2 第6.7 / 6.8 節の内側）

| MCPツール | 本別紙での実装 |
|---|---|
| workflow_start | 新規スレッドを作成しグラフを開始。thread_id = workflow_id |
| workflow_get_status | チェックポイントの現在状態と、イベントログの履歴を合成して返す |
| workflow_list_pending | status = waiting かつ pending の対象者に自分を含むものを引く（状態DBへの問い合わせ） |
| workflow_approve / reject | 第4.2 の再開入力へ変換して resume する |
| workflow_cancel | `{decision: "__cancel__"}` の再開入力 |
| signing 系 | signing グラフの状態と、署名基盤側の状態を合成して返す |

## 11. 本別紙で決め残した事項（要確認一覧）
1. 署名基盤の選定と方式（簡易サイン／電子署名、タイムスタンプ局）。9.3 の外側として残す
2. 通知チャネルの具体化（アプリ内通知、メール、その他の連携）。notify 手順の出口は配置ごとに決める
3. 承認者の代理・委任（不在時の代理承認）の扱い。v0.1 では扱わない。必要なら手順定義に delegate を足す minor 改訂とする
4. 期限の既定値（手順ごと・全体）。組織の運用で決まるため、テンプレート側の値として持たせ、コアには既定を持たない

---
改訂履歴
- v0.1 2026-11-28: 初版。配置と境界（MCP接続、Python正、チェックポインタ選択）、共通状態スキーマ、状態遷移、interrupt／再開、並列承認、ハッシュ照合による一貫性、期限管理、監査、冪等性と復旧、3グラフ＋複合の詳細を規定
