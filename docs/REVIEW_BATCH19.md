# 第19バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点 `40d0d99`、実装 `aa14124`、記録 `3bd08f2`。`git archive 3bd08f2` を `target/checker19/src` に展開し、実装者とは別の Cargo ホーム（`target/checker19/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得）と別のビルド先（`target/checker19/build`）で検証した。製品175件（既存164件＋新規11件）は全件成功・失敗0・無視0。実 stdio の複合試験11件を個別にも再実行して全件成功した。第18バッチのサービス試験24件も今回のチェッカービルドで全件成功。これとは別に独自プローブ9件（K1〜K9）を作成し、全件成功した。[バッチ指示書](BATCH19_INSTRUCTIONS.md)・[別紙3 §9.4](WORKFLOW_SPEC.md)・[MCP仕様 §6.7](MCP_SPEC.md#67-ワークフロー承認状態管理は別紙3-langgraph設計に従う)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `40d0d99..3bd08f2` の22ファイルは `crates/office-mcp/`（ソース14件・試験6件）、`docs/MCP_SPEC.md`、`docs/schemas/mcp-tools.json`、`WORKLOG.md`。`tests/fixtures`・他クレート（office-core／office-pdf／office-web／office-inspect）・Cargo.toml／Cargo.lock・`services/`・`experiments/`・`docs/DECISIONS.md` の差分は0。 |
| 試験 | `cargo test --locked --workspace` は **175件成功**・失敗0・無視0（office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 70、office-pdf 12、office-web 11）。164件から11件増。`cargo build --locked --workspace` 成功。 |
| 書式・警告 | `cargo fmt --check` 出力0 B・終了0。`cargo clippy --locked --workspace --all-targets -- -D warnings` 終了0・警告0。 |
| 固定3ハッシュ | `office-inspect` と、自作の stdio クライアントによる実 `file_read_meta` の両方で、週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`（各リビジョン1）。読み取り後のファイルはフィクスチャと `cmp` で一致。`git diff --exit-code 40d0d99 3bd08f2 -- tests/fixtures` は差分0。 |
| 公開ツール・レジストリ | 自作クライアントの `tools/list` は34件で、レジストリ60件のうち `x_implemented` の34件と名前集合が一致。新規ツールはなし。`office-mcp --print-registry` は88,499 B、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリーの `docs/schemas/mcp-tools.json`、コミット `3bd08f2` の同ファイル、作業ツリーの同ファイルの3つと `cmp` で全バイト一致。 |
| capabilities | `signing_levels=["L1"]`、`workflow_graphs=["approval","finalize","signing","approval_to_signing"]`。L2・L3 を指定した開始は `unsupported`・`supported_levels=["L1"]`（同梱試験 prerequisites）。 |
| サービス回帰 | 第18バッチの venv（CPython 3.14.4）で `services/workflow-langgraph` の `python -B -m unittest discover -v -s tests` を、`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` にチェッカービルドを指定して実行。**24件成功**・失敗0・エラー0（195.3秒）。本環境ではループバックの HTTP 試験も最初から実行できた。HTTP 再起動の未回答 3→2→1→0、承認後編集の新ハッシュ `75a05fed…5ce94`、確定直後停止の監査22行を再観測。 |

## 実 stdio 試験 (a)〜(h) の再実行

`cargo test --locked -p office-mcp --test stdio composite -- --test-threads=1` で11件成功（124.9秒）。さらに `composite_stdio.py` の happy／changed／restart をチェッカービルドに直接つないで出力を確認した。

| 項目 | 同梱試験 | 再観測値 |
|---|---|---|
| (a) 通し | happy | 承認2名（順次）→確定→L1 署名2名。`result` に `approved_hash=sha256:18cc841c…ab110`、`finalized_id=01M8MWR3122GTSDQ7YJGJH3NMY`、`signing_id=01M8MWR3M80KZRH9ZD2B265WBY`。確定 PDF 252,693 B（実装者と同サイズ）。PDF の独立 SHA-256 `c0e05f5d…28f78` がエンベロープの `document_hash`・`pdf_hash`・`final_hash` と一致し、`signing_verify.valid=true`、署名証跡13イベント。PDF ハッシュの値は ID と時刻を埋め込むため実行ごとに異なる（実装者の `a7ab956f…` とは別値で正常）。 |
| (b) 却下 | reject | 修正依頼で `stopped={stage:approval, code:changes_requested}`、再提出（第2ラウンド）で理由付き却下 → `rejected`。`approved`／`finalized`／`signing_prepared` イベント0、PDF・エンベロープ0。 |
| (c) 承認後の変更 | changed, handoff_conflict | 確定段で `revision_conflict` → 承認段の第2ラウンド待ちに戻り、`approved_hash` 取り下げ、成果物0。新ハッシュ `sha256:76196873cb2b893613d2c0ebc6e26341a3ba33c38f591dd7c8c1bc9d7904351e`（実装者記録と一致）で PDF 1件。確定後・署名準備前の変更は親 `failed`、確定 ID は保持、エンベロープ0。 |
| (d) 辞退 | decline | 親 `rejected`、署名側 `declined`、`stopped={stage:signing, code:declined, actor:bob, reason:支払条項の再確認}`。署名1件・封印0、証跡検証 valid。 |
| (e) 期限切れ | expiry | 親・署名とも `expired`、期限後の合意は `validation_failed`、期限イベント1件、署名0。 |
| (f) 取り消し・権限 | authority | 承認・確定・署名の各段で開始者の二段階取り消しが成功。管理者・閲覧者・エージェント・サービス・指名者の取り消しは `permission_denied`。指名外の判断・送信も拒否。 |
| (g) 再起動・再送 | restart, renderer | 確定済み・署名準備前で SIGKILL → 再起動で3成果目を取得。同一キー再送・2接続の同時合意を含め、PDF 1、エンベロープ1、署名2、封印1、証跡13イベント（出力を再観測）。 |
| (h) 前提違反 | prerequisites, atomic | 原稿 ID・親 ID での署名準備／送信は `not_found`、外部確定 ID 指定・署名者重複・署名者欠落は `validation_failed`、成果物0。存在しないページの署名欄は確定後に `failed`・エンベロープ0。親の保存失敗時は署名・封印・証跡もロールバックし、再送1回で完了。 |

## 独自プローブ

同梱の `Harness`（一時ワークスペースと合成の本人資格）だけを土台に、実 stdio の `office-mcp`（チェッカービルド）へ接続して書いた。原文は `target/checker19/probe/probe19.py`（Git 管理外）。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| K1 並列承認＋並列署名 | 承認手順 `mode=parallel`（chika・bob）と署名 `mode=parallel`（alice・bob）。各段で `workflow_get_status` と `signing_get_status` の `signing_status`・`signing_id`・`workflow_id`・`document_hash`/`pdf_hash`・`approved_hash`・`evidence` を突き合わせ。開始時ハッシュは固定値・`file_read_meta` と一致。1票目では成果物0。送信先は2名同時、bob→alice の順で合意し完了。PDF 252,693 B の独立ハッシュ＝最終ハッシュ、証跡13イベント。 | 成功 |
| K2 段違いの操作 | 承認段で親 ID への `signing_request`／`signing_sign`／`signing_cancel` は `not_found`。署名段で旧承認者の `workflow_approve` は `validation_failed`、`workflow_reject` は `permission_denied`。送信前の合意は `permission_denied`。管理者・指名者・エージェント等の `signing_cancel` は拒否。完了後の `workflow_cancel`・辞退は `validation_failed`。いずれも親の状態は不変。 | 成功（留意1） |
| K3 各段での SIGKILL | 承認途中（2名中1名）、署名 draft、部分署名、完了の4時点で全 stdio を強制終了し、再起動後の親状態が停止前と完全一致。同一キーの `workflow_start`・票・合意の再送は初回と同一応答。同じキーで異なる params の開始は `validation_failed`、チェックポイント行1のまま。最終的に PDF 1・エンベロープ1・署名2・封印1、`pdf_finalize`／`signing_prepared`／`completed` 各1回。 | 成功 |
| K4 期限（署名側から先に照会） | 親の全体期限を署名期限より早く設定し、エンベロープの `expires_at` が親の期限に一致。期限後に `signing_get_status` を先に読んでも `expired`、続く親も `expired`・`pending=null`。遅れた合意は `validation_failed`、期限イベント1件、署名0、再照会で状態不変。 | 成功 |
| K5 署名中の原稿編集 | 1人目の合意後に原稿を編集。2人目の合意は成功し、親 `completed`、`final_hash` は確定 PDF のハッシュ、`approved_hash` は旧版のまま、証跡 valid。署名は確定 PDF に束縛される設計どおり。 | 成功（留意5） |
| K6 固定3形式 | 実 stdio の `file_read_meta` で3形式とも従来値・リビジョン1。ファイル不変。 | 成功 |
| K7 取り消しトークン | 親 w1 の取り消しトークンを w2 に流用すると `confirmation_mismatch`。管理者がトークンを持っても `permission_denied`。開始者で取り消し後、承認者の票は `validation_failed`、成果物0。 | 成功 |
| K8 開始資格 | エージェント・閲覧権限なし・読み取りのみの指名者による複合開始は `permission_denied`。チェックポイント・エンベロープ・PDF いずれも0。 | 成功 |
| K9 送信前・承認段での期限 | 署名 draft のまま期限が過ぎると親・署名とも `expired`、以後の送信は `validation_failed`。承認段で期限が過ぎた親は `expired`・`stopped.stage=approval`、遅れた票は拒否。確定・エンベロープは draft の1件だけ。照会時の期限再評価（`status` の再帰）が終端に収束することも確認。 | 成功 |

## 指示書・別紙3への適合

- 1（実装）　`workflow_start(workflow="approval_to_signing")` を受け付け、未定義名は従来どおり `unsupported`。既存試験の `approval_to_signing`→`unsupported` の期待は `unknown_graph` に置き換えられており、弱化ではなく仕様変更に沿った修正である。親が `current_stage` と `result` を持ち、`approved_hash`→`finalized_id`／`pdf_hash`→`signing_id` の順に積む（K1・happy）。承認・確定・署名はそれぞれ既存の状態機械・`finalize::advance`・`Envelope::prepare`／`signing_sign` を呼んでおり、複合専用の複製実装はない。複合固有の部分は `workflow/composite.rs`（275行）の受け渡しと同期、署名側の親接続（`parent_store`／`parent_target`／`cancel_parent`／`refresh_expiry`）に限られる。
- ハッシュの束縛　署名準備直前に原稿の文書 ID・版・正規ハッシュと確定記録・PDF ハッシュを再照合し、不一致なら親を `failed` にしてエンベロープを作らない（handoff_conflict）。親と署名の同期（`sync`）でも同じ組を照合する。
- 失敗の伝播　`stopped` に段・コード・実行者・理由が残り、後段は開始されない（(b)(c)(d)(e)、K9）。辞退は `rejected`、理由に辞退者。
- 冪等性　確定キー `<親ID>:pdf_finalize`、署名準備 `<親ID>:signing_prepare`、エンベロープの一意列 `workflow_id` に親 ID。親と署名の状態・証跡は SQLite の `ATTACH` で同一トランザクション（atomic、K3）。WORKLOG に記録あり。
- 状態照会　親の状態と `signing_get_status` が各段で矛盾しない（K1・K3・K4）。`workflow_list_pending` には担当者ごとに1件。
- 別紙3 §9.2 の代替確認は `confirmation_method=workflow_approval` と最後の承認者で監査に残る（happy）。§9.4 の「止まった段から再開」は renderer・restart・K3 で確認。
- WORKLOG の要確認には TSA・L2 運営者証明書、D-011・D-014・D-015、L2 PAdES と L3、サービス側の `approval_to_signing`、プラグインの動的コードロード、N2・N3 がすべて含まれる。push 結果も記録されている（`40d0d99..aa14124`、終了0）。

## 指摘・留意（判定を変えないもの）

1. 複合の確定 PDF に対して、別途 `signing_prepare` で独立したエンベロープを作れる（K2。`signing_envelopes.finalized_id` に一意制約がない第11バッチ以来の挙動）。親の状態・成果は一切変わらず、別エンベロープを完了させても親に影響しないことを確認した。ただし同じ確定 PDF に複数の署名依頼が並び得るため、複合が保有する PDF への外部依頼を拒否するかは今後の検討事項。
2. 段違いの拒否コードが一様でない。署名段での旧承認者の `workflow_approve` は `validation_failed`、`workflow_reject` は `permission_denied`。いずれも拒否され状態は不変。
3. `approved_hash` は原稿の正規ハッシュ、署名の `document_hash`／`final_hash` は確定 PDF のハッシュで、値は異なる。両者は PDF への原稿 ID・版・承認ハッシュの埋め込みと、署名準備・同期時の再照合で束縛されている。指示書の「同一ハッシュに束縛」をこの連鎖として解釈しており、MCP 仕様 §6.7 にも明記されている。
4. 「再利用できない部分の理由と差分」は WORKLOG の作業履歴に文章で記されているが、独立した一覧ではない。また新規ツールなしの旨は「公開34件」の実測で示されている。レジストリは `workflow_start.params` の `oneOf` に複合用の2形（平置き・`signing` 入れ子）が加わり76,591 B→88,499 B に増え、これに伴うプラグイン試験の `tools/list` 期待ハッシュ更新は妥当。
5. 署名段に入った後の原稿編集は署名を止めない（K5）。署名は確定 PDF に束縛されるため仕様上は正しいが、署名者への「原稿が更新された」旨の案内はない。
6. 実装者環境ではサービスの HTTP 試験1件がサンドボックスの `EPERM` でエラーになり、許可環境で再実行したと記録されている。本検証では最初から24件すべて成功した。
7. Python の LangGraph サービス側の `approval_to_signing` は指示書どおり範囲外で、後続として要確認に残っている。
8. 判定記録のコミットと push は監督側が行う。

以上から、指示書の 1・2 と受け入れ条件をすべて満たすと判断し、**OK** とする。
