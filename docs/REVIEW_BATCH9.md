# 第9バッチ 独立チェッカー判定（段階6 承認ワークフロー 第1弾・MCP 側）

- チェッカー: Claude Code（レビュー専任。コードは変更していない）
- 実施日: 2026-11-29
- 対象: 実装 `40b5678`・`82a9fcb`・`abfb3b1`、操作例 `d93f063`、受け入れ記録 `ce90a7f`（判定時の main 先端 `beb6c76`。`ce90a7f` 以降の差分は WORKLOG のみ）
- 物差し: docs/BATCH9_INSTRUCTIONS.md の受け入れ条件、別紙3 WORKFLOW_SPEC.md（第2〜8章、9.1、10章）、別紙4 AUTH_SPEC.md（2.3、3章、4.2、4.3 固定規則、7章）、DECISIONS.md
- 対象外: D-011（Shota の確定待ちで据え置き。指示どおり判定に含めない）

## 判定: **OK**

受け入れ条件は全項目を満たす。順次・並列承認、過半数、版変更時の再審査、差し戻し、修正依頼と再提出、期限超過、取り消しの二段階確認、指名外・エージェント・サービスの拒否、再起動後の復旧が実 stdio で動くことを、同梱の試験とは別に書いたプローブでも確かめた。SQLite は整合性検査を通り、イベントの欠番もない。固定原稿3件のハッシュとレジストリの全バイト一致も保たれている。

ただし、進める前に監督側で確認してほしい点が1つある。**依頼文の「D-013 の門」に当たる項目が DECISIONS.md にない**（第4節 N1）。D-013 を物差しにした判定はできていない。そのため D-010 の綺麗さの基準を代わりに使った。第4節の N2〜N7 は差し戻しの理由にならない改善点で、次バッチ以降で扱えばよい。

## 1. 実測（チェッカー側で再実行）

| 項目 | 結果 |
|---|---|
| `cargo test --locked --workspace` | **129件成功 / 0件失敗 / 無視0**（第8バッチの117件から12件増）。監督側の実測、WORKLOG の記録と一致 |
| `cargo fmt --check` | 差分 **0**（終了0） |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 警告 **0**（終了0） |
| 追加の試験 | 実在を確認した。単体2件（`checkpoints_conform_to_the_shared_schema_including_decisions_and_terminals`、`an_elapsed_deadline_emits_one_final_event`）と実 stdio 10件（`workflow/sequential`・`parallel`・`changed_document`・`rejected`・`changes`・`restart`・`authority`・`cancel`・`terminal_and_scope`・`atomic_checkpoint`）。どれも状態・履歴・監査・原稿のバイト列まで中身のある検査をしており、空の試験はない |
| レジストリ | `office-mcp --print-registry` と `docs/schemas/mcp-tools.json` を `cmp` で比べ、**全66,886バイト一致**。SHA-256 `6b1ac990…390e` は WORKLOG と一致 |
| 公開ツール | `x_implemented=true` は **28件**（第8バッチは22件。差は workflow_start / get_status / list_pending / approve / reject / cancel の6件だけ）。署名系5件は未公開のまま。`features` は `workflow:true`、`signing:false`。実 stdio の `tools/list` も28件（`terminal_and_scope` で確認） |
| 固定原稿 | `office-inspect` の content_hash: 週報 `18cc841c…b110`、請求書 `9ab5073e…7bff`、提案書 `bf2d0818…dd21b`。**3件とも従来値と一致**。`5c35aaa..HEAD` で `tests/fixtures/` と `docs/DECISIONS.md` の差分は0 |

## 2. 仕様適合（コードを読んで照合した結果）

| 観点 | 根拠 | 判定 |
|---|---|---|
| 共通状態スキーマ | `State` が別紙3 第2章の全項目を持ち、`thread_id = workflow_id`。チェックポイントを `workflow-state.json` で検証する単体試験があり、判断済み・修正待ち・終端の状態をシリアライズして読み戻すと一致する。文書の内容は持たず、ID・版・ハッシュだけを持つ | 適合 |
| 状態遷移 | running→waiting→running、completed / rejected / cancelled / expired / failed。終端からの操作は `apply` 冒頭で `validation_failed` になり、状態は変わらない。修正依頼は rejected にせず、waiting と `pending.kind=changes_requested`（担当は開始者）に戻す | 適合 |
| 順次承認 | `wait_for_approval` が未承認の先頭1名だけを pending に出す。2人目が先に承認すると `permission_denied` | 適合 |
| 並列・過半数 | `all` は全員、`any` は1名、`majority` は `n/2+1` 名（厳密な過半数）。すでに判断した人は pending から外れ、二重投票できない | 適合 |
| 版変更時の再審査 | 現在の版またはハッシュが pending と違えば、判断を記録せず `revision_conflict` を返す。そのうえで新しい版で手順1から組み直す（別紙3 4.2・第5章）。旧い判断は履歴に残し、新しい巡回の票数には数えない（`round`） | 適合 |
| 差し戻し・再提出 | `reason` はスキーマ（`minLength:1`、`pattern:\S`）とハンドラの両方で必須。再提出は開始者だけができ、`changes_requested` 中に同じ `workflow_id` で行い、`params` の差し替えは受け付けない | 適合 |
| 期限超過 | 全体の `deadline` 経過後、最初に触れた時点で `service:workflow` を actor とする `expired` を1件だけ記録する | 適合（期限の判定は触れた時点で行う。N6） |
| 取り消しの二段階確認 | 初回は `confirmation_required` とトークンを返す。トークンは要求の指紋・イベント連番・版・ハッシュに結び付き、承認が1件でも進むと `confirmation_mismatch` になる。他人がトークンを使うと `permission_denied`。確定後の監査は `confirmed_by` に本人が入る | 適合 |
| 固定規則（別紙4 4.3） | `call` の入口で人間以外の開始・承認・差し戻し・取り消しを拒否する。指名者の判定は接続時に決まる `Actor` からだけ行う。`actor` / `actor_id` 引数は `additionalProperties:false` で `validation_failed` になり、なりすましはできない。手順の assignees にもエージェントは指定できない。管理者でも指名されていなければ承認できない | 適合 |
| 認証 | `.office-actors.json`（所有者が本人、モード0600、シンボリックリンク不可）にトークンの SHA-256 を照合する。トークンなし・未登録トークンでは起動時に拒否する。資格情報ファイルは dotfile として文書一覧から隠れ、`.gitignore` にも入っている | 適合 |
| 再起動復旧 | チェックポイント・イベント・監査・再送結果が1つの IMMEDIATE トランザクションに載り、`synchronous=FULL` で書く。プロセスを kill した後も状態と履歴が完全に一致し、そのまま承認を続けられる | 適合 |
| 監査 | 開始・判断・修正依頼・取り消し・完了・期限超過・失敗が既存の監査表に actor つきで記録される。監査にコメント本文は入らない | 適合 |
| 未対応グラフ | `finalize` / `signing` / `approval_to_signing` は `unsupported` を返す。WORKLOG の要確認にも記載がある | 適合 |

## 3. 独立プローブ（実 stdio、同梱試験とは別条件）

プローブ: `/tmp/claude-1000/-tank-userdata-projects-ai-native-office-suite/5facb12e-e36c-46f8-aca4-01fb6e85c02d/scratchpad/probe/probe.py`。同梱の `Harness` を流用し、ビルド済みの `target/debug/office-mcp` に接続した。

| 条件 | 結果 |
|---|---|
| 並列4名・majority | 2票で `waiting`、3票で `completed` |
| 同一人物が別々の2プロセスから同時に承認 | 1件だけ成功し、もう1件は `permission_denied`。判断の記録は1件 |
| 現在の手順と違う `step_id` | `validation_failed` |
| エージェントの開始、サービスの取り消し | どちらも `permission_denied`。エージェントの承認待ち一覧は空 |
| 完了済みの依頼の取り消し | `validation_failed` |
| 修正依頼の後、原稿を変えずに再提出 | 受理され、2巡目の `waiting` になる（仕様上の禁止はない） |
| 並列 `any` で最初の応答が差し戻し | 依頼全体が `rejected` で終わる（N2） |
| 原稿を一時的に壊し、承認の後で元に戻す | `validation_failed` で `failed` になり、原稿を戻しても `failed` のまま（N3） |
| SQLite の整合性 | `PRAGMA integrity_check = ok`。7件のワークフローすべてで seq に欠番がない。イベント48件と監査48件が1対1で対応する。原稿のバイト列は全工程で不変 |

## 4. 指摘（いずれも差し戻しの理由にはならない）

- **N1（監督側で要確認）D-013 が台帳にない**　HEAD の DECISIONS.md は D-011（追記案）で終わり、D-012 と D-013 はない。`git log --all -S D-013` でもリポジトリの履歴には一度も出てこない。依頼にある「D-013 の門」を指す決定がどこかで行われたのなら、先に台帳へ記録すること（D-010「決定の理由が台帳に残る」）。今回は D-013 を物差しにできていない。
- **N2（仕様の明文化）並列手順での差し戻しの扱い**　`quorum=any` / `majority` でも、1人の差し戻しで依頼全体が rejected になる。現実的な挙動ではあるが、別紙3 4.3 は承認の集約しか定めていない。次の改訂で「差し戻しは1票で確定」か「差し戻しも quorum で数える」かを決めて明記するとよい。
- **N3（要改善）原稿の破損・消失で即 failed**　判断の時点で原稿が読めないと、待機中の依頼がそのまま終端の failed になる。後で原稿を戻しても再開できない。別紙3 第3章の failed は「running からの復旧不能な失敗」としているが、一時的な破損や外部ツールでの名前変更は、利用者が直せる失敗である。このとき指名された承認者が1回呼ぶだけで、依頼が取り返しのつかない状態になる。エラーを返して waiting を保つか、failed にする条件を仕様に書くかを、次バッチで検討すること。
- **N4（推奨）`content_hash_seen` が任意**　`base_revision` は必須で、サーバー側でも pending と照合するので、見ていない版への承認が成立する穴はない。ただし別紙3 4.2 の再開入力は `content_hash_seen` を前提にしている。LangGraph へ繋ぐ次バッチまでに必須へ揃えるとよい。
- **N5（推奨）追記専用が DB で強制されていない**　`workflow_events` と `audit` には UPDATE / DELETE を止めるトリガーがなく、追記のみはコードの規律で守っている。別紙4 4.3-4 の固定規則に合わせ、BEFORE UPDATE / DELETE で RAISE するトリガーを置く余地がある。
- **N6（既知・記録済み）期限は触れた時点で判定する**　`expired` イベントの `at` は期限の時刻ではなく、最初に触れた時刻になる。WORKLOG の要確認に定期走査は後続と書かれており、今回の範囲では問題ない。
- **N7（既知・記録済み）エージェント資格は文書権限 `none` に固定**　資格情報ファイルを使うと、エージェントはどの文書ツールも使えない。安全側の暫定であり、別紙4 4.4 のスコープ（`agent-scope.json`）を実装する段階で外すこと。

## 5. 次への申し送り

- 第9バッチは受け入れてよい。次バッチ（LangGraph サービス、finalize / signing）に進む前に N1 を解消し、N3 と N2 の扱いを仕様に書くことを勧める。
- D-011 は今回も追記案のままで、判定の対象外とした。
