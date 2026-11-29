# 第8バッチ指示書（第7バッチ チェッカー指摘 M1〜M3 の修正）

前提:
- 第7バッチはチェッカー判定 OK（docs/REVIEW_BATCH7.md、コミット 45181d4 で push 済み、ローカルと origin/main 一致を確認済み）。
- 本バッチは新規機能ではなく、第7バッチで見つかった中重要度3件（M1〜M3）を最初に直し切る修正バッチとする。ワークフロー・署名は本バッチでも実装しない（capabilities は false のまま）。次段階（段階6 承認ワークフロー）は本バッチのチェッカー OK の後に別バッチで開始する。
- 仕様を覆す変更はしない。判断が必要な点は実装前に DECISIONS への追記案として提示し、WORKLOG に記録すること。

## 1. M1: 生成した文書のファイル権限
- 場所: crates/office-core/src/snapshot.rs の publish（creating のとき set_permissions を通らない）。
- 直し: generate_from_template で新規作成される文書は、テンプレートの権限を引き継ぐ。テンプレート権限が取得できない場合は umask に従った通常の新規作成権限（0666 & !umask）にする。NamedTempFile の既定 0600 がそのまま残らないこと。
- 試験: umask 022 の環境で 0644 のテンプレートから生成し、生成物が 0644 になることを確認する権限の試験を1件以上追加する。既存文書の更新で元の権限を引き継ぐ既存の挙動は壊さない。

## 2. M2: リッチテキストセルの必須項目を validate_form が誤判定する問題
- 場所: crates/office-core/src/forms/invoice.rs の text()（v.as_str() しか受け付けない）。
- 直し: 名称系の項目（発行者名・受領者名・登録番号など文字列として判定する項目）では、リッチセルを block_text 相当で平文にしてから判定する。未置換の {"t":"field"} が残っている場合は「不足」として扱い、「形式不正」にしない。
- 試験: リッチセルの差込欄を持つテンプレートで generate_from_template → validate_form が指摘0件（正しく差し込まれた場合）になる生成→検証の試験を追加する。同梱の平文テンプレートでの既存試験も維持する。

## 3. M3: generate_from_template の冪等性宣言と実挙動の不一致
- 場所: crates/office-mcp/src/registry.rs（全ツール一律 idempotentHint: true）。
- 採用方針: レビュー推奨の (a) を採る。generate_from_template では idempotency_key を必須にする。キーなしの呼び出しは validation_failed 等の構造化エラーで拒否し、新規文書を作らない。DECISIONS への追記案（番号は既存の続き）を本文と理由つきで用意し、WORKLOG にも記録する。
- あわせて registry の宣言と実挙動が一致していることを確認する。他ツールで同様の不一致があれば WORKLOG の要確認に挙げる（本バッチで直す範囲は generate_from_template のみ）。
- 試験: キーなし生成が拒否され文書が増えないこと、同じキーでの再送で新規文書が1件だけであること（既存試験の維持）、異なるキーでは別文書になることを実 stdio で確認する。
- docs/schemas/mcp-tools.json と office-mcp --print-registry の全バイト一致を維持する。README の該当記述も新しい必須仕様に合わせる。

## 4. L2: 仕様への追跡性
- 比較演算子 = と IF の遅延評価、invoice-jp が読む名前付き項目名・表名の約束について、FORMAT_SPEC 第4.5節・第6章への追記案、または DECISIONS の項目として残す。場所と文案を WORKLOG に記録し、リポジトリ内の docs に反映する（監督・チェッカーが追える形にする）。
- L1（README の型検査範囲の記述）、L3（IF で選ばれなかった側の構文誤り）、L4 は、本バッチで安全に直せるものだけ直し、残すものは WORKLOG の要確認に理由つきで残す。無理に広げない。

## 受け入れ条件
- cargo test --locked --workspace 全件成功（件数を WORKLOG に記録。第7バッチの110件から増えていること）。
- cargo fmt --check 差分0、cargo clippy --locked --workspace --all-targets -- -D warnings 警告0。
- 固定3フィクスチャの office-inspect content_hash が従来値と一致（週報 18cc841c…、請求書 9ab5073e…、提案書 bf2d0818…）。入力フィクスチャ自体に差分がないこと。
- 実 stdio で M1〜M3 の再現試験がすべて期待どおり（権限、リッチセル生成→検証0件、キーなし拒否・同一キー再送で1件）。
- ワークフロー・署名の capabilities が false のまま、公開ツールに該当ツールが無いこと。
- WORKLOG.md に第8バッチの作業履歴・ツール別実測・受け入れ検証・要確認を追記する。
- 完了したらコミットする。push は試行し、結果（成功したコミット、または失敗した理由）を WORKLOG と完了報告に正直に記録する。

## 完了報告の形
ペインの完了報告に次を含める: 変更点（M1〜M3 それぞれ）、追加した試験と総件数、fmt/clippy 結果、固定ハッシュ照合結果、実 stdio 実測の要点、コミットハッシュと push 結果、残した要確認。
