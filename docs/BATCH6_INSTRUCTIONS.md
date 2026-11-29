# 第6バッチ指示書: 段階4 MCP基本セット

作成: 2026-11-29（監督役）
位置づけ: 実装順序の段階4（MCP基本セット）。第5バッチまでで段階3 PDF生成が通った（監督側検証済み: テスト86件成功、fmt差分0、Clippy警告0、push回収済みで先端 76271d2、GitHub Actions は実行中を確認）。本バッチは別紙2（MCP_SPEC.md）と別紙4（AUTH_SPEC.md）に基づき、AIエージェントがコアと同じ操作を叩ける入口を縦に通す。ワークフロー（段階6）と署名（段階7）のツールは本バッチでは実装しない。

## 目的

AIエージェントが stdio 経由でこのスイートの文書を読み、リビジョンと確認の規約を守って文書と表を変更できる状態を作る。人間UIとAIが同じコア操作を使う原則（要件2.1）の最初の実証であり、MCP専用の別実装は作らない。

## 作業内容

1. MCPサーバーの入口を作る
   - Rust の MCP サーバーを stdio トランスポートで実装する。クレートは着手前リサーチ（RESEARCH_2026-11.md）の結論どおり公式 Rust SDK rmcp をピン留めして使う。取得できない場合はその旨を WORKLOG.md に記録し、取得は監督側で回収する前提でコードを先に進める
   - サーバーの実体は既存コア（office-core）の操作を呼ぶ薄い層にし、読み書き・検証・直列化のロジックを複製しない。ツール定義は単一レジストリから生成し、schemas/mcp-tools.json との対応を保つ
   - Streamable HTTP は本バッチの必須範囲にしない（やる場合も stdio と同じツール層を使うこと）
2. 読み取り系ツール（副作用なし）
   - office_get_capabilities、file_list、file_read_meta、doc_get_outline、doc_get、sheet_list_sheets、sheet_get_table、sheet_get_range、slides_get、search_in_document
   - 文書の指定、共通返却、エラー形式、ページングと上限は MCP_SPEC 第4章どおりにする。全文取得の上限を超える場合は doc_get_outline から範囲指定へ誘導する形にする
3. 変更系ツール（文書・シートのみ）
   - doc_insert_block、doc_update_block、doc_replace_text、doc_move_block、doc_delete_block、doc_update_meta、sheet_append_rows、sheet_update_rows、sheet_set_cell、sheet_delete_rows
   - 変更系はすべて base_revision 必須とし、不一致は revision_conflict で失敗して何も適用しない（MCP_SPEC 第3章）。成功時は新しい revision と content_hash を返す
   - idempotency_key が指定された場合、同じキーでの再送は初回の結果を返し二重適用しない
4. 確認プロトコル（破壊的操作）
   - doc_delete_block と sheet_delete_rows は destructive として MCP_SPEC 第2章の2段階を確認する: 第1呼び出しは適用せず confirmation_required と confirmation_token（10分有効、呼び出し者・ツール名・引数ハッシュに束縛）、summary、diff を返す。第2呼び出しでトークンと引数が一致した場合のみ適用し、食い違う場合は confirmation_mismatch で失敗する
5. 監査と権限の最小形
   - 変更系ツールの実行ごとに監査ログへ記録する（日時、actor、ツール名、文書ID、変更前後の revision と content_hash、引数の要約、確認の有無）。本文そのものは記録しない（MCP_SPEC 4.5）
   - ローカル stdio ではプロセス所有者＝利用者本人として扱う（MCP_SPEC 第1章）。組織・ロールの本格判定は AUTH_SPEC の段階で扱い、本バッチでは actor を記録に残せる形だけを作る。AIに承認・署名・権限付与をさせない固定規則は破らない
6. 試験と記録
   - MCP クライアントとして実際に stdio で接続し、tools/list と各ツールを呼び出す統合試験を追加する: 読み取りで固定フィクスチャ3形式の内容が返ること、変更後に office-inspect の content_hash と一致すること、base_revision 不一致で何も変わらないこと、破壊的操作が確認なしでは適用されないこと、未編集の読み取りでは元ファイルのバイトが変わらないこと
   - README.md に MCP サーバーの起動方法と基本ツールの使い方を追記する。WORKLOG.md にツールごとの実装範囲と実測を記録する

## 受け入れ条件

- cargo test 全件成功（件数を報告。第5バッチ時点は86件。新規テストは上記6の MCP 統合試験を必ず含む）
- cargo fmt --check 差分なし、cargo clippy --locked --workspace --all-targets -- -D warnings 警告0件
- office-inspect の既存3件の content_hash 固定値が変わらないこと。既存の読み書き・Web UI・PDF の往復一致が壊れないこと
- stdio で実際に接続し、固定フィクスチャに対して読み取り・変更・確認付き削除の一連が動くこと（監督側でも再検証する）
- ワークフロー・署名・帳票のツールを本バッチでは実装しない（capabilities の返却でも未対応と分かる形にする）
- コミットして push を試みる。できない場合はその旨とコミットハッシュを WORKLOG.md に記録する

## 禁止事項

- 仕様（docs/MCP_SPEC.md、docs/AUTH_SPEC.md ほか）と決定（docs/DECISIONS.md）を覆す変更を独断で入れない。必要なら DECISIONS への追記案として提示する
- 判断が要る点が出たら、その点だけを WORKLOG.md の要確認に書き、詰まっていない部分を先に進める
- 段階5（帳票）以降の作業を始めない
