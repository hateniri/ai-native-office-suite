# 第9バッチ指示書（段階6 承認ワークフロー 第1弾：承認グラフの MCP 側実装）

前提:
- 第8バッチはチェッカー判定 OK（docs/REVIEW_BATCH8.md、コミット 9efca2a で push 済み、ローカルと origin/main の一致を監督側で確認済み）。テスト117件成功、fmt差分0、clippy警告0、固定3ハッシュ一致。
- 本バッチは実装順序の段階6（承認ワークフロー）の第1弾とする。範囲は「承認グラフ（approval）の MCP 側と状態の永続化」までを縦に薄く通す。LangGraph（Python）のワークフローサービス本体は次バッチとし、本バッチでは MCP ツールと状態遷移が仕様どおりに動くことを完成条件とする。
- D-011（生成の再送キー必須化）はチェッカーが昇格を推奨したが、確定には Shota の確認を要する点として切り分ける。本バッチでは D-011 を追記案のまま変更せず、承認ワークフローの実装を先に進める。WORKLOG の要確認にその旨を残すこと。

## 1. ワークフロー状態の実装（別紙3 WORKFLOW_SPEC 第2・3章）
- 共通状態スキーマ（docs/schemas/workflow-state.json）に沿って、ワークフローの状態を持つ: workflow_id（ULID、thread_id と一致）、graph_id、graph_version、document_id、base_revision、approved_hash、initiator、status、steps、current_step、pending、result、error、created_at / updated_at、deadline、payload。
- 状態遷移は別紙3 第3章どおり: running → waiting（人間の判断が必要）→ running（再開入力）、running → completed、差し戻し確定 → rejected、取り消し → cancelled、期限超過 → expired、復旧不能 → failed。終端状態からは遷移しない。
- 「修正依頼（changes_requested）」は rejected にせず、status を waiting に戻し pending に修正待ちを入れる（別紙3 第3章の注記どおり）。
- 状態の正本はファイルに永続化し、サーバー再起動後に同じ workflow_id で状態と履歴が読み戻せること（チェックポイント相当）。文書の内容は状態に持たず、文書ID・リビジョン・ハッシュだけを持つ。
- 監査: 開始・承認・差し戻し・修正依頼・取り消し・完了を既存の監査ログに actor つきで記録する。判断の履歴は追記のみとし、上書きしない。

## 2. MCP ツールの公開（別紙2 第6.7節）
- 次の6件を単一レジストリから公開する: workflow_start（書）、workflow_get_status（読）、workflow_list_pending（読）、workflow_approve（書）、workflow_reject（書、理由必須）、workflow_cancel（破、開始者または管理者のみ）。
- capabilities の workflow は、本バッチで上記が実働したら true にする。signing は false のまま、署名ツールは公開しない。
- docs/schemas/mcp-tools.json と office-mcp --print-registry の全バイト一致を維持する。
- workflow_start の対象は graph_id = approval のみ（finalize / signing / approval_to_signing は本バッチでは未対応として構造化エラーで返し、WORKLOG に残す）。

## 3. 承認の規則（別紙3 第2・5章、別紙4の固定規則）
- 承認手順は sequential（順次）と parallel（並列、quorum は all / any / majority）を実装する。
- workflow_approve は、承認対象として提示された pending の content_hash を記録し、承認成立時に approved_hash として保持する。承認待ちの間に文書が変わっていた場合（現在の content_hash が pending のものと異なる場合）は、その承認を受け付けず構造化エラーで返し、状態を壊さない。
- 承認者は呼び出しの actor から特定する。steps の assignees に含まれない actor の承認・差し戻しは拒否する。なりすまし（他人の actor を引数で指定する形）はできない構造にする。
- AI エージェントとワークフローサービス自身は承認できない（別紙4の固定規則）。agent 系 actor からの workflow_approve / workflow_reject は拒否し、試験で確認する。
- workflow_reject は理由必須。理由なしは validation_failed。

## 4. 試験（実 stdio を含む）
- 実 stdio で次を確認する試験を追加する: (a) 順次承認2名で、1人目の承認後に waiting のまま2人目へ進み、2人目の承認で completed になる。(b) 並列承認 quorum=majority で過半数の承認で completed になる。(c) 承認待ちの間に文書を変更すると承認が拒否される。(d) 差し戻しで rejected になり理由が履歴に残る。(e) 修正依頼で waiting に戻る。(f) 再起動後に状態と履歴が読み戻せる。(g) assignees 外の actor と agent actor の承認が拒否される。(h) 取り消しは開始者以外できない。
- 既存の全試験（117件）を壊さない。固定3フィクスチャの content_hash は従来値と一致させる。

## 受け入れ条件
- cargo test --locked --workspace 全件成功（件数を WORKLOG に記録。117件から増えていること）。
- cargo fmt --check 差分0、cargo clippy --locked --workspace --all-targets -- -D warnings 警告0。
- 固定3フィクスチャの office-inspect content_hash が従来値と一致（週報 18cc841c…、請求書 9ab5073e…、提案書 bf2d0818…）。入力フィクスチャ自体に差分がないこと。
- 実 stdio の試験で上記4の (a)〜(h) がすべて期待どおり。
- capabilities は workflow: true、signing: false。公開ツールは 22件から workflow 6件を加えた件数になり、レジストリと schemas の全バイト一致。
- WORKLOG.md に第9バッチの作業履歴・ツール別実測・受け入れ検証・要確認（D-011 の確定待ち、finalize / signing グラフと LangGraph サービスは次バッチ以降、を含む）を追記する。
- 完了したらコミットし、push を試行して結果を WORKLOG と完了報告に正直に記録する。

## 完了報告の形
ペインの完了報告に次を含める: 変更点、追加した試験と総件数、fmt/clippy 結果、固定ハッシュ照合結果、実 stdio 実測の要点、コミットハッシュと push 結果、残した要確認。
