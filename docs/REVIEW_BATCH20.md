# 第20バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点 `a6d2ede`、実装 `f1c1125`、記録 `1fc2c86`。`git archive 1fc2c86` を `target/checker20/src` に展開し、実装者とは別の Cargo ホーム（`target/checker20/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得）と別のビルド先（`target/checker20/build`）で検証した。製品175件は全件成功・失敗0・無視0。サービス試験39件（既存24件＋複合15件）も展開ツリーとチェッカービルドで全件成功した。これとは別に独自プローブ8件（P1〜P7、P3b）と前提違反の比較1件（Q1）を作成し、全件成功した。[バッチ指示書](BATCH20_INSTRUCTIONS.md)・[結果文書](WORKFLOW_LANGGRAPH_COMPOSITE.md)・[別紙3 §9.4](WORKFLOW_SPEC.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `a6d2ede..1fc2c86` の15ファイルは `services/workflow-langgraph/workflow_service/`（7件。新規 `requests.py`・`signing.py`）、同 `tests/`（5件。新規 `test_composite.py`・`process_support.py`）、`docs/WORKFLOW_LANGGRAPH_COMPOSITE.md`（新規）、`docs/WORKFLOW_LANGGRAPH_SERVICE.md`（後続事項2行）、`WORKLOG.md`（追記のみ）。`crates/`・`tests/fixtures`・`Cargo.toml`／`Cargo.lock`・`docs/schemas`・`docs/DECISIONS.md`・`experiments/`・`services/workflow-langgraph/requirements.txt` の差分は0。 |
| 製品試験 | `cargo test --locked --workspace` は **175件成功**・失敗0・無視0（office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 70、office-pdf 12、office-web 11）。`cargo build --locked --workspace` 成功。 |
| 書式・警告 | `cargo fmt --check` 出力0 B・終了0。`cargo clippy --locked --workspace --all-targets -- -D warnings` 終了0・警告0。 |
| 固定3ハッシュ | `office-inspect` と、サービスの `Office` クライアントによる実 stdio の `file_read_meta` の両方で、週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`（各リビジョン1）。読み取り後のファイルはフィクスチャとバイト一致。 |
| 公開ツール・レジストリ | 実 stdio の `tools/list` は34件で、レジストリ60件のうち `x_implemented` の34件と名前集合が一致。`office-mcp --print-registry` は88,499 B、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリー、コミット `1fc2c86`、作業ツリーの `docs/schemas/mcp-tools.json` の3つと `cmp` で全バイト一致。 |
| 依存 | 第18バッチの venv（CPython 3.14.4、SQLite 3.46.1）で LangGraph 1.2.24、langgraph-checkpoint 4.3.2、langgraph-checkpoint-sqlite 3.1.3。`requirements.txt` と一致し、`pip check` は問題なし。版の変更なし。 |
| サービス試験 | 展開ツリーの `services/workflow-langgraph` で `OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` をチェッカービルドに指定し、`python -B -m unittest discover -v -s tests` を実行。**39件成功**（test_composite 15、test_recovery 6、test_workflow 18）・失敗0・エラー0・スキップ0（324.3秒）。既存24件の試験名は起点から1件も減っていない。既存試験の変更は補助関数の `process_support.py` への移動と、`sqlite3` 接続を `closing` で閉じる修正だけで、期待値の変更はない。 |
| 通信 | 独自プローブ一式を `strace -f -e trace=connect,bind` の下で実行。IPv4 の `connect` 13回はすべて `127.0.0.1`、IPv6 の `connect` 0回。bind は `127.0.0.1` 6回と、IPv6 利用可否の確認用 `::1` 7回だけ。外部への接続0回。 |

## 同梱試験 (a)〜(h) の再観測

| 項目 | 同梱試験 | 再観測値 |
|---|---|---|
| (a) 通し | three_receipts | 3人の並列多数決から並列の L1 署名2名まで完了。保存履歴に3成果が0→1→2→3件の順で現れる。`approved_hash=sha256:18cc841c…ab110`、確定 ID `01M8N05WS7184XE3F5CSBVZ9HD`、署名 ID `01M8N05X7REB6EXW0NQHYGRJSN`。PDF 252,693 B（実装者と同サイズ）。独立に計算した SHA-256 `92b90486…54fb29` が `document_hash`・`final_hash` と一致。成果物は PDF 1、エンベロープ1、署名2、封印1、証跡13。PDF ハッシュは ID と時刻を埋め込むため、実行ごとに値が変わる（実装者の `731a0e2b…` とは別値。これは正常）。 |
| (b) 却下 | reject_changes | 修正依頼が `stopped={stage:approval, code:changes_requested, actor, reason}` で残り、同じキーの再送も同じ応答になる。再提出後の第2ラウンドで却下 → `rejected`。製品の子・PDF・エンベロープは0。 |
| (c) 原稿変更 | edit_after_approval, edit_after_pdf | 承認後の編集では `stopped.stage=finalize`・`revision_conflict` で承認段に戻り、成果物0。再承認後の新ハッシュ `75a05fed…b5ce94` は実装者の記録と一致。確定後・署名準備前に編集して元の内容へ戻したケースは版3で検出し、親は `failed`。確定 ID を保持し、エンベロープ0。 |
| (d) 辞退 | external_decline | 製品 MCP から直接行った辞退が、親に `rejected`／`declined` として反映される。`stopped` に署名段・辞退者・理由が残る。 |
| (e) 期限 | signing_deadline, finalization_deadline | 署名期限で親・署名とも `expired`、期限イベント1件、遅れた合意は `validation_failed`。確定段で全体期限を迎えたケースは `stopped.stage=finalize`、PDF 0。 |
| (f) 取り消し・権限 | cancel_and_roles, cancel_paused | 全段で取り消しには開始者の確認が要る。管理者・承認者・指名外の利用者は拒否される。部分署名で古くなったトークンは `confirmation_mismatch`。エージェントとサービス主体による開始・判断は拒否される。 |
| (g) 再起動・再送 | restart_after_product_commits, loopback, resend, start_claim, confirmed_cancel | 3回の SIGKILL を経て成果物は (1, 1, 2, 1, 13)。`decision`／`pdf_finalize`／`signing_prepared`／`completed` は各1回。HTTP の再起動と同時合意2接続でも重複しない。 |
| (h) 未対応水準 | l2_l3 | 全体既定・署名者別とも `unsupported`、`supported_levels=["L1"]`。スレッド0・成果物0。ページ超過は署名段で `failed`・PDF 1・エンベロープ0。 |

## 独自プローブ

同梱の `Case`／`ProcessHarness`（一時ワークスペースと合成の本人資格）だけを土台にした。実 LangGraph・SqliteSaver・実 stdio の `office-mcp`（チェッカービルド）に接続して書いている。原文は `target/checker20/probe/probe20.py`・`probe20b.py`（Git 管理外）。製品の子ワークフロー数は、製品の `workflow_checkpoints` を直接数えて確かめた。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| P1 段の間のハッシュ束縛 | 順次2名の承認。1人目の後に偽のハッシュで投じた票は記録されず、待機のまま `result={}`。成立後、親の `approved_hash`＝`result.content_hash`＝固定週報。エンベロープの `document_id`・`revision`・`approved_hash`・`finalized_id` が親の成果と一致し、`pdf_hash`＝`document_hash`＝PDF の独立ハッシュ（`7ef39227…a5b5`、252,693 B）＝署名待ちの `pending.content_hash`。PDF には原稿 ID・承認ハッシュ・確定 ID が埋め込まれている。別ハッシュでの送信はサービスが `revision_conflict` で拒否し、製品に届く前に止まる（エンベロープは draft のまま）。承認ハッシュを提示した合意は製品が `revision_conflict` で拒否し、署名0件。完了後に `signing_verify.valid=true`、製品の子は1件。 | 成功 |
| P2 承認段の途中での編集 | 2名のうち1人目の承認後に原稿を編集し、2人目が旧ハッシュで承認した。票は成立せず第2ラウンドへ進み、`stopped={stage:approval, code:revision_conflict}`、`approved_hash=None`。製品の子・PDF は0件。再承認後の承認ハッシュとエンベロープの版は新版（`75a05fed…`、版2）。 | 成功 |
| P3 各段での正常再起動と再送 | 並列承認と順次2名の署名で、承認0票、承認1票、draft、sent、部分署名、完了の6時点ごとにサービスを閉じて開き直した。親の状態と監査は開く前と完全に一致した。同一キーで開始・票・送信・合意を再送すると、同じ状態が返る。同じキーで内容の違う票は `CoreError`。順次署名で2人目が先に合意すると `permission_denied`。最終成果物は (1, 1, 2, 1, 13)、製品の子1、`approved`／`pdf_finalize`／`signing_prepared`／`completed` は各1回。 | 成功 |
| P3b HTTP サービスの SIGKILL | 実 HTTP サービスを開始後、承認後、送信後、1人目の合意後、完了後の5回 `SIGKILL` で落とし、再起動するたびに同じキーで直前の要求を再送した。開始は同じ `workflow_id`、送信は `sent`、合意は `partially_signed`、完了応答も同一。成果物 (1, 1, 2, 1, 13)、製品の子1、監査29行のうち `completed` は1行。 | 成功 |
| P4 サービス経由の辞退（順次） | 1人目がサービスの `/resume` から理由付きで辞退すると、親は `rejected`／`declined`、`stopped={stage:signing, code:declined, actor:bob, reason:金額の誤り}`、`pending=None`。同じキーの再送は同一応答。2人目の合意は `validation_failed`、終端後の取り消しも拒否される。署名0件・封印0件。 | 成功（留意3） |
| P5 承認段と下書きでの期限 | 承認段で全体期限を過ぎると、照会だけで親 `expired`・`stopped.stage=approval`・判断主体 `service:workflow`。遅れた票は拒否され、製品の子・PDF は0件。署名を送信前（draft）のまま期限を過ぎさせると、親・署名とも `expired`、`stopped.stage=signing`。以後の送信は `validation_failed`、`scan_deadlines` は空。 | 成功 |
| P6 下書きの取り消しとトークンの範囲 | w1 の取り消しトークンを w2 に使う、理由を変えて使う、承認成立で署名段に移った後に使う、の3通りはいずれも `confirmation_mismatch`。承認者・署名者・管理者・閲覧者の取り消しは拒否される。開始者が確認し直すと draft の段で取り消され、`stopped={stage:signing, code:cancelled, actor:writer, reason}`、エンベロープも `cancelled`、以後の送信は拒否。参加者でない利用者の状態照会は `PermissionError`。 | 成功 |
| P7 署名水準と計画の形 | L1＋L3 の混在と `level_default=L2` は `unsupported`・`supported_levels=["L1"]` で、スレッド0。明示 L1 は開始できる。空の署名者は開始時に拒否。単独グラフ（finalize）に署名計画を付けると `ValueError`。 | 成功（留意2） |
| Q1 前提違反の比較 | 同じ計画を、製品の `workflow_start(approval_to_signing)` に直接渡した場合とサービスに渡した場合で比べた。空の署名者は両方とも開始時に `validation_failed`。未登録の署名者は両方とも開始できる（製品の既存挙動）。署名者の重複は、製品が開始時に `validation_failed` を返すのに対し、サービスは開始を受け付けて承認段を通し、確定段で `failed`・`validation_failed` になる（PDF 0、エンベロープ0）。 | 成功（留意2） |

## 指示書への適合

- 1（実装）　`graph_id="approval_to_signing"` を受け付け、未対応の応答は残っていない（`new_state` の対応グラフに追加し、第18バッチ文書の後続事項からも外れた）。親が `current_stage` と `result` を持ち、`approved_hash`→`finalized_id`（および `pdf_hash`）→`signing_id` の順に別々のチェックポイントへ積む（(a)・P3）。承認段は第18バッチの interrupt・集約・再承認ノードをそのまま使う。確定段は既存の `open_core`／`publish` が製品の子ワークフローを開き、子の種類を `approval_to_signing` に切り替えている。署名段の新規ノード（`sync_signing`／`await_signing`）は製品の `workflow_get_status`／`signing_get_status`／`signing_request`／`signing_sign`／`signing_cancel`／`signing_verify` を読み書きするだけで、署名の状態機械はサービス側に複製されていない。確定と署名準備の間の編集を外から検出できないため、製品の複合を子に使うという差分の理由は、WORKLOG の作業履歴2と結果文書に記録されている。
- 2（ハッシュ束縛）　`sync_signing` は親の成果、製品の子の `result`、エンベロープの組（`document_id`・`revision`・`approved_hash`・`finalized_id`・PDF ハッシュ）を毎回照合し、不一致なら例外で止まる。段の間の原稿変更は、承認段では新ラウンド、確定前は承認段へ戻し、確定後・署名準備前は `failed`／`revision_conflict` として親に残る。いずれも下位段は開始されない（(c)・P2）。この振る舞いは第19バッチの製品側 (c) と一致する。
- 3（中断・再開・冪等性）　開始キーは初期状態と一緒に `start_requests` に予約され、票と再送キーは同じチェックポイントの監査に入る。署名操作の再送は製品の冪等記録に `<親ID>:<キーの要約>` の形で委ねている。受理済みの取り消しは `confirmed_cancels` に永続化され、再起動時に先に適用される。SIGKILL を含めて成果物が重複しないことを (g)・P3・P3b で確認した。却下・修正依頼・辞退・期限切れ・取り消しは、いずれも発生した段で `status` と `stopped`（段・判断者・理由）として残る（(b)(d)(e)(f)・P4〜P6）。
- 4（隔離と互換性）　差分範囲、依存の版、ループバック限定、既存24件の回帰なしをいずれも確認した（上表）。
- 5・6　結果文書に実測と再実行方法があり、WORKLOG に作業履歴・受け入れ検証・要確認・push 記録（`a6d2ede..f1c1125`、終了0、`ls-remote` で一致）がある。ローカルの `HEAD` と `origin/main` はともに `1fc2c86`。要確認には TSA・L2 運営者証明書、D-011・D-014・D-015、L2 PAdES・L3/JPKI、N2・N3、プラグインの動的コードロード、CRDT、PostgresSaver が残っている。

## 指摘・留意（判定を変えないもの）

1. サービスの確定段は、製品の `approval_to_signing` を子として開き、その中の1人だけの承認手順 `publish` を最後の承認者の資格で通す。つまり製品の子にも、サービスの承認とは別に1名だけの承認段がある（コードで確認。製品監査の行は個別に数えていない）。サービスは製品の子の `stopped.stage=approval` を親の `finalize` に読み替えて記録しており（`take_receipt`）、親の表示は矛盾しない。ただし製品側の記録だけを読む人には承認が二重に見えるおそれがあるため、結果文書で一言触れるとよい。
2. 署名計画の意味的な検査は製品に任せている（`validate_plan` は形と水準だけを確かめる）。そのため署名者の重複は、製品に直接渡せば開始時に拒否されるのに、サービス経由では承認段を通った後の確定段で `failed` になる（Q1）。成果物は0件で終端の状態も正しいが、承認者の作業が無駄になる。開始時に製品と同じ検査を行うか、結果文書に明記することを推奨する。
3. 辞退の理由はサービス・製品とも必須ではない（製品スキーマの `reason` は `minLength` なしの文字列）。空の理由で辞退した場合、`stopped.reason` は空文字になる。製品と矛盾はしないが、指示書3の「理由」を常に残すなら、辞退の理由を必須にするかどうかを検討してほしい。
4. 承認段で提示と異なるハッシュの票は拒否されず「提示した版を再確認してください」で待機に戻る（第18バッチ以来の挙動。P1）。票は記録されないため安全である。
5. 第19バッチ留意1（複合が保有する確定 PDF に、外部から別のエンベロープを作れる）は製品側の事項で、本バッチの範囲外のため残っている。
6. 判定記録のコミットと push は監督側が行う。

以上から、指示書の 1〜4 と受け入れ条件 (a)〜(h)、製品回帰・固定3ハッシュ・公開34ツール・レジストリ全バイト一致をすべて満たすと判断し、**OK** とする。
