# 第18バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-29）。起点 `7f99513`、実装 `6b39d45`。実装者の作業環境とは別に `git archive 6b39d45` を `target/checker18/src` に展開し、別のビルド先（`target/checker18/build`）、別の venv（`target/checker18/venv`）で検証した。Python の依存は本チェッカーが PyPI から `requirements.txt` のとおり改めて取得した46配布物を使い、実装者が使った wheel 46件と SHA-256 が全件一致することを確かめた。同梱のサービス試験24件、製品164件はいずれも全件成功・失敗0・無視0。これとは別に独自プローブ7件（K1〜K7）を作成し、全件成功した。[バッチ指示書](BATCH18_INSTRUCTIONS.md)・[結果文書](WORKFLOW_LANGGRAPH_SERVICE.md)・[別紙3](WORKFLOW_SPEC.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 製品の隔離と受け入れ条件

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `7f99513..6b39d45` の15ファイルは `services/workflow-langgraph/` の13件、`docs/WORKFLOW_LANGGRAPH_SERVICE.md`、`docs/README.md`（1行追加）、`WORKLOG.md` だけ。`crates/`・製品 Cargo.toml／Cargo.lock・`tests/`（固定フィクスチャ）・`docs/schemas`・`docs/DECISIONS.md`・`experiments/` の差分は0件。 |
| 製品 | `cargo test --locked --workspace` は164件成功・失敗0・無視0。`cargo fmt --check` は差分出力0 B（終了0）。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了0・警告0。`cargo build --locked --workspace` も成功。 |
| 固定3ハッシュ | `office-inspect` と実 stdio MCP の `file_read_meta` の両方で、週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` が従来値と一致（リビジョンは各1）。 |
| 公開ツール・レジストリ | 自作の stdio クライアントで `tools/list` を呼ぶと34件。レジストリ60件のうち `x_implemented` の34件と名前の集合が一致。`office-mcp --print-registry` の出力76,591 Bは、`docs/schemas/mcp-tools.json` と起点 `7f99513` の同ファイルの両方と `cmp` で全バイト一致。SHA-256 `ff49f5d00dfc75310f1335a8998d622e6963e4ec0272e39bb086c38a95381211`。 |
| 依存のピン留め | langgraph 1.2.24、langgraph-checkpoint 4.3.2、langgraph-checkpoint-sqlite 3.1.3、jsonschema 4.25.1 を含む46配布物。`--no-index` でインストールし、`pip check` は問題なし、`pip freeze` は46件。CPython 3.14.4、SQLite 3.46.1。 |

## サービス試験の再実行

`services/workflow-langgraph` で `python -m unittest discover -v -s tests` を `strace -f -e trace=connect,bind` 下で実行した。製品バイナリは本チェッカーのビルド結果を `OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` で指定した。

- **24件成功・失敗0・スキップ0**（404.9秒。実装者の288.2秒より遅いのは strace とデバッグビルドを使う環境の差で、判定に影響しない）。
- 通信　IP の `connect` は11回で、すべて `127.0.0.1` 宛て。`bind` も `127.0.0.1` のみ。その他は nscd の UNIX ソケット4回だけで、外部ネットワークへの接続は0件。結果文書の「11回すべてループバック」と一致。
- 試験の出力で次を再観測した。

| 検証 | 再観測値 |
|---|---|
| HTTP サービスの SIGKILL と再起動 | PID 2058755 → 2060826。未回答 3→2→1→0、再起動後に読み出した監査9行が停止前と一致。残る2人の同時 POST は `waiting` 1件と `completed` 1件、PDF 1件。別依頼は再起動後の理由付き却下で `rejected`。 |
| 承認成立後の変更 | `approved_hash` は固定値 `…ab110` のまま `running` で停止。編集後のハッシュは `75a05fedfd514dd930c598a6250553ba2085b56ba6b0d8c59f8853c9b8b5ce94` で結果文書と一致。`verify_hash` は `matched=false`、`approved_hash=null`、`diff_summary` に「承認後に変更あり」。第1ラウンドの製品側依頼は0件。再承認後の票のラウンドは [1, 2]、PDF 1件。 |
| 製品の確定直後の停止 | 原稿編集後の復旧でも同じ確定 ID を回収。PDF 1件、製品の `finalized_pdfs` 行1件、サービスの `pdf_finalize` イベント1件、監査22行（結果文書と同数）。 |
| 二重照合 | サービスの照合後、製品への最終票の前に編集すると製品が競合を返し、旧依頼を `cancelled` にして第2ラウンドへ戻る。旧依頼を閉じた直後の停止でも第2ラウンドに戻り、再承認後の冪等キーは `<wf>:pdf_finalize.r2`。 |
| 期限・監査 | 手順期限の催促1回、再走査で追加0件、時差付き全体期限で `expired`。遅延票は期限を再照合して `expired`。監査 DB の UPDATE・DELETE・INSERT OR REPLACE はトリガーで拒否。チェックポイント DB を削除しても監査行は全件読める。書き換えたチェックポイントはダイジェスト照合で検出。 |

## 独自プローブ

実装者の試験とは別に、同梱の `support.Case`（一時ワークスペースと合成の本人資格）を土台に、公開 API と HTTP だけを使って書いた。すべて実 stdio の `office-mcp` に接続し、IP の `connect` 16回はすべて `127.0.0.1` 宛て。

| プローブ | 確認したこと |
|---|---|
| K1 定期ジョブによる期限切れ（HTTP） | HTTP サービスを起動し、全体期限を20秒後とした `finalize` を開始。誰も応答しないまま、サービスの30秒間隔の `scan_deadlines()` だけで開始応答から34.4秒後に `expired` になった。最終監査行は `expired`・actor `service:workflow`。期限後の票は 400 で拒否、PDF 0件。なお期限を3秒にした初回は、開始処理（帳票検証と実 MCP 往復）の間に期限が過ぎ、開始応答の時点で `expired` だった。仕様どおりの安全側の挙動である。 |
| K2 本人性の偽装 | 本文に `"actor": "user:alice"` を加えた bob の票は 400、未登録トークンは 401、参加者外の票は 403、本文の `initiator` 指定は 400、開始者以外による開始は 403。いずれも票・`decision` イベントは0件。 |
| K3 監査の欠落と改ざん | 監査 DB の削除トリガーを外して末尾3行を消すと、次の起動時にチェックポイントの journal から同じ3行が再追記され、元の7行と全件一致した。更新トリガーを外して判断行を書き換えると、起動時に `Checkpoint and append-only audit disagree` で拒否した。 |
| K4 単一書き手と結び付け | 稼働中のサービスと同じ状態ディレクトリを開くと `BlockingIOError`。停止後に別の開始者（alice）の資格で開くと「another workspace or initiator」で拒否。 |
| K5 workflow_id と thread_id | 生成された `workflow_id` は Crockford Base32 の26文字で、先頭10文字の時刻は生成時刻と±5 ms 以内。チェックポイント DB の `thread_id` はこの値1種類だけ。 |
| K6 順次手順の間での SIGKILL | `finalize` で手順1（alice）→手順2（bob・chi の並列）。alice と chi の票の後に HTTP サービスを SIGKILL し（PID 2082712 → 2083727）、再起動後の公開状態と監査15行が停止前と完全一致。`pending` は手順 s2 の bob だけ。bob の承認で確定し、PDF のSHA-256 が結果の `pdf_hash` と一致、`approved_hash` は開始時のハッシュ。 |
| K7 並列の途中で編集し、再起動後に旧版で投票 | alice の票の後に原稿を編集し、サービスを閉じて開き直す。bob が旧ハッシュで票を出すと、その票は記録されずに第2ラウンド（未回答 alice・bob、新ハッシュ）に戻った。PDF 0件。再承認後に確定し、票の記録は (alice, 1)・(alice, 2)・(bob, 2)。照合の記録は `review_hash` 一致→不一致→一致→一致、`verify_hash` 一致2回。 |

プローブの原文は検証用の展開先 `target/checker18/probe/test_checker18.py`（Git 管理外）にある。提出物のツリーには含めていない。

## 指示書・別紙3への適合

- 1（置き場所と隔離）　独立した `services/workflow-langgraph/` に置き、コアとの接続は `office-mcp` の stdio だけ。サービスは原稿・製品 DB・生成先のファイルに触れない（コードを確認）。LangGraph 1.x 系に固定し、版と理由を結果文書に記録している。チェックポインタは `SqliteSaver`（`durability="sync"`）。HTTP は `127.0.0.1` に bind。
- 2(a)　状態は `docs/schemas/workflow-state.json` で生成時と再開時に検証している。`workflow_id` は ULID で `thread_id` と一致（K5）。開始・承認・確定・終了・取り消しの遷移を試験とプローブで確認した。
- 2(b)　承認手順で `pending` を固定して `interrupt` し、プロセスの強制終了と再起動を挟んで承認・却下を受け付けた（同梱試験、K6）。再開前に JSON Schema、グラフ版、スレッド ID、状態ダイジェスト、`pending` と interrupt の一致を照合する。
- 2(c)　票は `content_hash_seen` と提示版、確定前は `approved_hash` と現在の `file_read_meta` を照合し、食い違えば実行せず再承認へ戻す（同梱試験、K7）。製品側でも `workflow_approve` 時に版とハッシュを照合するため、サービスの照合と実行の間の編集も止まる。使うハッシュは `office-inspect`・`file_read_meta` の従来値と一致。
- 2(d)　並列手順は承認者ごとに `Send` で分岐して各分岐が interrupt し、全員の票が揃うまで確定に進まない（3→2→1→0）。N2 は理由付き却下1票で終了する従来の扱いを変えていない。
- 2(e)　期限検出は `scan_deadlines()` として用意し、HTTP サービスが30秒間隔で呼ぶ（K1 で実測）。遷移・判断・照合結果は別ファイルの追記専用監査 DB に残る（K3）。
- 2(f)　製品の MCP を実際に起動して使い、モックはない。MCP から得たハッシュと Python の独立計算の一致を、固定3形式と MCP で編集した週報で示している。
- 3（範囲外）・4（判定材料）　`approval_to_signing`、L2・L3、PostgresSaver、実ネットワーク配備、通知チャネル連携を範囲外として明記。依存取得でのネットワーク失敗も再現手順とともに記録している。結果文書は `docs/README.md` から辿れる。

## 指摘・留意（判定を変えないもの）

1. 別紙3 9.2 は「ワークフロー承認で確認を代替した旨を監査に残す」と定める。本実装は確認を省略せず、人間の最終承認者のセッションで製品の `workflow_approve` を呼ぶ。このため代替は発生していないが、その旨を明示する監査項目もない。代替を導入するときに追加が必要。
2. 別紙3 4.3 の「打ち切られた承認者への notify」は、`quorum_reached` イベントに未回答者を記録するだけで、通知チャネルはない（通知連携は範囲外）。
3. 別紙3 6 の「催促は状態を変えない」について、`status` は変わらないが、重複防止のため `payload.reminded` と `updated_at` を更新する。実害はないが、文言との差として記録する。
4. 第2ラウンド以降の確定キーは `<workflow_id>:pdf_finalize.r<n>` で、別紙3 8.1 の `<workflow_id>:<step_id>` の形を、手順 ID に版を含めることで保っている。製品の `workflow_start` には `<wf>:prepare:<round>` を使う。結果文書の記述と一致する。
5. HTTP サーバーは単一スレッド（`HTTPServer`）で、要求ごとに `office-mcp` を起動して本人を認証する。ローカル1開始者の用途では妥当。複数利用者・サーバー運用は後続（結果文書の制約と整合）。
6. 開始処理より短い全体期限を指定すると、開始応答の時点で `expired` になる（K1 初回）。安全側だが、利用者向けの入力検証や案内は今後の検討事項。
7. 試験時間は環境で変わる（本検証404.9秒、実装者288.2秒）。期限の試験は1秒の余裕で組まれているため、非常に遅い環境では揺らぐ可能性がある。本検証では揺らぎはなかった。
8. 判定記録のコミットと push は監督側が行う。

以上から、指示書の 1〜4 と受け入れ条件をすべて満たすと判断し、**OK** とする。
