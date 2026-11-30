# 第25バッチ　プラグインの拒否監査とPDF公開時の締切試験

第24バッチの独立判定 `0151cc2` と指示書 `052f35c` を起点に、登録解除を入口で拒否した場合の監査検索を文書化し、既存の実stdio試験でPDF変換中の締切超過を確認できるようにした。変更対象は試験と文書である。[指示書](BATCH25_INSTRUCTIONS.md)・[第24バッチ独立判定](REVIEW_BATCH24.md)

## 拒否された解除要求を検索する

人間が `row_ref` で対象行を照合した場合、読める保存IDは監査の `plugin_id` に残る。エージェント・サービスによる要求は、プレビューも確定も行の読み取り前に `permission_denied` になる。対象の保存IDが読めても、この経路の監査は `plugin_id=null` になる。拒否試行を含む履歴は `row_ref` で検索する。この違いを監査文書の表の直下に記し、行単位隔離の文書から同じ表を参照できるようにした。[保存IDと監査の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[人間による解除](PLUGIN_ROW_ISOLATION.md#人間による解除)

世代列だけが壊れた保存ID `Gen-A` の行で、実stdioの応答と SQLite の監査を照合した。人間のプレビューと確定の間に、エージェントとサービスが各2回（プレビュー・確定）拒否された。ID検索は人間の2件、同じ `row_ref` での検索は6件を返し、拒否4件すべてに明示的な `null` があった。第24バッチのチェッカービルドと今回の製品で同じ結果を確認した。

## PDF公開時の締切試験

旧試験は、メタデータ取得、ワークフロー開始、最終承認、変換器起動をすべて「現在から5秒」の締切に含めていた。一方、変換器の起動は承認要求を送った後から最大15秒待っていた。負荷で先に締切が来ると、製品は承認時または変換前の期限判定で終了する。試験はその時点で `converter did not start` となり、本来調べたい公開直前の再検査に到達できなかった。第22バッチの初回全件実行で観測された条件は `strace -f`、`RUST_TEST_THREADS=4` だった。[第22バッチ独立判定](REVIEW_BATCH22.md)

修正した試験では、実際の変換器を呼ぶラッパーが入口のUTC時刻を一時ファイルに書き、リネームで試験側に知らせてから解放指示を待つ。メタデータ取得を先に済ませ、続く2つの場面で次を確認する。[試験コード](../crates/office-mcp/tests/finalize_stdio.py)

1. 締切を設けない外部編集の場面で、ワークフロー開始直前から変換器入口を観測するまでを単調時計で測る。入口で原稿を書き換え、`revision_conflict`、新しい版での承認待ち、`verify_hash_conflict` の履歴を確認する。
2. 締切の場面の起動待ち上限を、直前の実測の3倍と従来の15秒のうち長い方にする。ワークフロー開始直前に、その上限よりさらに1秒先の絶対締切を実際の開始要求に設定する。変換器自身が記した入口時刻が締切前であることを確かめ、UTCが締切に達してから解放する。変換器に入る前に承認要求が終了した場合は、その応答で試験が失敗する。
3. 締切の場面では、承認応答が `validation_failed` で対象の `status="expired"` を返し、最終状態と結果も `expired`、サービス主体の失効イベントが締切以降にちょうど1件あることを検査する。両場面ともPDF確定イベント、`finalized_pdfs` の行、出力PDFは0件である。

実製品は変換後、保存トランザクションのコミット直前に原稿と締切を再確認する。試験は実時計と実変換器でこの境界を通る。最初の場面の60秒は起動停止を検出するための上限で、通常は入口の通知で直ちに進む。[製品の公開処理](../crates/office-mcp/src/workflow/finalize.rs)

### 負荷下の実測

2026-11-30 UTC、専用の一時ワークスペース4個で同じ試験を4並列実行し、各プロセスとその子を `strace -f` で計測した。**4回すべて成功**。下表の「解放」は解放指示を出す直前のUTCを用いた。別に第22バッチと同条件の全件実行でも同じRustの試験入口から成功し、負荷下で計5回成功した。

| 並列試行 | 外部編集時の入口まで（秒） | 次の起動待ち上限（秒） | 締切試験の入口から締切まで（秒） | 締切から解放まで（ミリ秒） |
|---|---:|---:|---:|---:|
| 1 | 6.888 | 20.663 | 21.387 | 0.179 |
| 2 | 6.882 | 20.646 | 21.448 | 0.188 |
| 3 | 7.052 | 21.156 | 21.898 | 0.209 |
| 4 | 6.519 | 19.557 | 20.274 | 0.159 |

全4回で外部編集は承認待ちに戻り、締切超過は失効1件となり、どちらもPDF・保存行は0件だった。追加の対照として、同じ原稿と変換器で2分先に締切を設定して入口ですぐ解放したところ、期限内に `completed`、PDF 1個・保存行1件・失効0件となった。

## 製品・サービスの回帰と固定出力

| 検証 | 実測 |
|---|---|
| 製品 | ワークスペースのビルド成功。既存 **200件全件成功**（実stdio 95件）、失敗0・無視0。`cargo fmt --check` 出力0 B、全ターゲットの Clippy 警告0。 |
| LangGraphサービス | 製品バイナリを使って **39件全件成功**（595.667秒）、失敗・エラー・スキップ0。 |
| 通信 | 子プロセスを含めて、製品全件と並列試行4回はいずれも `connect`・`bind` 各0回。サービスのIP接続は22回すべて `127.0.0.1` 宛て。IPの `bind` は `127.0.0.1` に4回、`::1` に18回。ローカルUnixソケットへの試行8回はすべて `ENOENT`。外部接続は0回。 |
| プラグイン無し | 公開34ツール。`--print-registry` と `docs/schemas/mcp-tools.json` は **88,499 B全バイト一致**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。第24バッチのチェッカービルドと今回の実stdio応答6件（初期化、一覧、capabilities、固定3原稿のメタデータ）は33,478 B全バイト一致、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`。 |

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

### 再実行

リポジトリのルートで実行する。並列試行の時刻は各回の標準出力に残る。サービスは第18バッチの固定仮想環境を使う。[サービス試験環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o /tmp/office-b25-product.trace \
  cargo test --locked --workspace
seq 1 4 | xargs -P 4 -I '{}' sh -c 'strace -f -qq -e trace=connect,bind \
  -o "/tmp/office-b25-deadline-$1.trace" python3 -B crates/office-mcp/tests/finalize_stdio.py \
  during_render target/debug/office-mcp > "/tmp/office-b25-deadline-$1.log" 2>&1' batch25 '{}'
target/debug/office-mcp --print-registry > /tmp/office-b25-registry.json
cmp /tmp/office-b25-registry.json docs/schemas/mcp-tools.json
wc -c /tmp/office-b25-registry.json
sha256sum /tmp/office-b25-registry.json
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
cd services/workflow-langgraph
strace -f -qq -e trace=connect,bind -o /tmp/office-b25-service.trace \
  ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
```

## 継続事項

- TSA・L2運営者証明書の選定、D-011・D-014・D-015 は本人判断待ち。署名水準は L1。
- プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaverへの移行は後続。N2（差し戻し票の集約）・N3（原稿消失時の扱い）は継続検討とする。
- 第20バッチの留意3件は、サービス開始時の署名者重複検査、空の辞退理由の扱い、製品側の子の記録で承認段が二重に見え得る点。[第20バッチ独立判定](REVIEW_BATCH20.md)
- 第22バッチの留意3は、同梱取り込みと明示登録の同時競合で同梱側が先に確定する順序の観測。[第22バッチ独立判定](REVIEW_BATCH22.md)
