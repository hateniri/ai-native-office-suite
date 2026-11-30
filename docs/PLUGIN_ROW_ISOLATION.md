# 第23バッチ　プラグイン登録簿の行単位隔離

保存IDを文字列として読み取れない行があっても、`tools/list`、`office_get_capabilities`、コアおよび健全なプラグインの呼び出しは動作する。人間は隔離された行を `row_ref` で指定し、2段階で解除できる。起点は第23バッチ指示書 `e5a957a`。第22バッチ独立判定の留意2・4に対応した。[指示書](BATCH23_INSTRUCTIONS.md)・[第22バッチ独立判定](REVIEW_BATCH22.md)

## 行の検証と表示

SQLite の保存型のまま行を読み、`id`・`generation` は UTF-8 の TEXT、`source` は UTF-8 の TEXT または NULL として各行で検証する。`manifest` の TEXT・BLOB は従来のJSON・定義検証に渡し、NULL は解除済みの印として扱う。列を読み取れない行には `unreadable_column`、該当する列名、期待する形式と実際の保存型を含むメッセージを付ける。マニフェストの検証に失敗した場合は従来の理由コードを返す。データベース自体を開けない場合や SQLite がクエリを継続できない場合は、登録簿のストレージエラーとして扱う。[列の読み取り](../crates/office-mcp/src/plugins/row.rs)・[公開と解除](../crates/office-mcp/src/plugins/store.rs)

人間が `office_get_capabilities` を呼ぶと、該当行は `plugins_quarantined` に現れる。次は健全な登録1件と BLOB 型IDの行1件を置いたときの実際の項目で、公開ツールは35件だった。保存IDを文字列として読める場合は `plugin_id` も表示する。エージェントとサービスには健全な公開内容だけを返す。

```json
{
  "reason": "unreadable_column",
  "column": "id",
  "message": "保存列 id には UTF-8 の TEXT が必要です（SQLite型 Blob）。",
  "row_ref": "2:a83600b8c6c6196c6c36ab1baa54fb6bf13df83fdf789e45dbbb9e79e6ec6189"
}
```

`row_ref` は SQLite の行番号と、ID・登録世代・取り込み元・マニフェストの4列について保存型と値を含めて計算した SHA-256 を組み合わせる。クライアントは表示された文字列をそのまま使う。これにより、同じバイト列の TEXT と BLOB、内容が同じ複数の NULL 主キー行も区別できる。生のIDを文字列に変換する必要がなく、行番号が再利用された場合も元の参照を照合できる。

SQLite では保存型が違うため、同じ綴りの TEXT 型IDと BLOB 型IDは別の行として共存できる。健全な TEXT 行は公開され、BLOB 行は公開対象から外れて `plugins_quarantined` に現れる。利用者には同じプラグインが公開と隔離の両方にあるように見える場合がある。隔離側の `row_ref` で解除すると、TEXT 行の公開は続く。

## 人間による解除

1. 人間の接続で `office/plugins/unregister` を呼び、引数に隔離一覧の `row_ref` を1つ渡す。プレビューは `ok=false`、`error.code="confirmation_required"`。最上位の `quarantine` で列名と理由を確認する。隔離行には公開中のツールがないので、`diff.before` と `diff.after` は空配列になる。
2. 同じ接続主体が、同じ `row_ref` とプレビューで受け取った `confirmation_token` を送る。確認の有効期間は10分。トークンは操作、主体、指定方法、対象行の参照に束縛される。保存IDを読める場合は、従来の `plugin_id` 指定でも2段階の操作ができる。確認まで同じ指定方法を使う。
3. 成功時は `ok=true`、`status="unregistered"` と対象が返る。公開解除、確認の消費、監査の記録を同じ書き込みトランザクションで確定し、対象行の `manifest` を NULL にする。照会・プレビューでは全列を保持し、確定後もID・世代・取り込み元はそのまま残る。有効な同梱元がある解除済みの行は、取り込み元ファイルを取り除いた後の人間の再接続で整理される。

行の内容や保存型がプレビュー時点と異なる場合、確定要求は `confirmation_mismatch` になる。古い参照での再照会は `not_found`。人間は再び capabilities を開いて対象を確認できる。複数の人間が同じ行を確認した場合も解除は1回だけ成立する。

登録簿の `audit` には、接続主体、操作、対象の `row_ref`、結果、確認済みかどうかを記録する。人間の要求で行を照合すると、読める保存IDはその綴りで `plugin_id` に記録し、文字列にできないIDは `null` とする。引数はダイジェストで記録し、不正な参照引数の中身や確認トークンを監査本文に保存しない。エージェント・サービスからの `row_ref` 指定はプレビューも確定も入口で `permission_denied` になり、監査の `plugin_id` は `null` になる。[保存IDと監査の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)

## 同梱ファイルと保存行

保存マニフェストの内容だけが壊れた同梱行は、次の人間の接続で有効な配置ファイルから自己修復する。保存ID・登録世代・取り込み元などの列を読み取れない有効行は、人間の確認まで元のデータを保持する。取り込み時にはその行が使用していると判別できるID・ファイルを保留し、他の同梱ファイルの追加と撤去を続ける。[第22バッチ結果文書への追記](PLUGIN_HARDENING.md#隔離状態の確認と解除)

## 自己検証

2026-11-30 UTC、ワークスペースの製品試験は **197件全件成功**（既存191件と新規6件、実stdioは計92件）、失敗0・無視0。ビルド成功、`cargo fmt --check` の出力は0 B、全ターゲットの Clippy は警告0。`RUST_TEST_THREADS=2` で全件と子プロセスを `strace` 計測し、`connect`・`bind` は各0回、外部接続0回だった。

新規の実stdio試験6件は、各試験専用の一時ワークスペースで次を確認した。[試験コード](../crates/office-mcp/tests/plugin_row_stdio.py)

| 試験 | 実測した挙動 |
|---|---|
| BLOB 型IDと同じ綴りの TEXT 型ID | コア34件と健全な同梱1件が一覧・capabilitiesに残り、週報のメタデータと26ブロックの集計を取得。BLOB 行だけに診断が出た。他の人間・エージェント・サービスのトークン利用は拒否。監査の書き込み失敗時は全行・全列が一致し、復旧後に同じトークンで対象1行を解除できた。 |
| 行の取り違えと並行確認 | 同じ内容の NULL 主キー2行に別の参照を発行。別行、同じバイト列の保存型変更、同じ行番号への異なる世代の再挿入、期限切れをすべて拒否。2人が同じ行を同時に確定したときは成功1件。 |
| 別の列読み取り失敗 | IDの非UTF-8 TEXT、世代のBLOB・非UTF-8 TEXT、取り込み元のBLOB・非UTF-8 TEXTの5通り。再接続後も健全な一覧・capabilitiesが一致し、問題の列を特定して解除できた。 |
| 同梱行の保存列破損 | BLOB 型IDの行は、同梱ファイルが残っていても、取り除いた後でも、確認まですべての列が一致した。その間に別の同梱ツールの追加・撤去が成功した。 |
| 同梱行の自己修復 | 同梱ファイルを保ったまま保存JSONだけを壊すと、次の人間の接続で元の公開に戻った。ファイル自体に現行規則違反がある旧定義は `duplicate_tool` で隔離・解除できた。 |
| プラグイン無し | 初期状態、通常の登録解除後、唯一の隔離行の解除後にコア34件。最後の一覧・capabilitiesは初期状態と一致し、固定3原稿のハッシュも一致した。 |

最終製品バイナリで LangGraph サービス回帰 **39件すべて成功**（591.214秒）、失敗・エラー・スキップ0。`strace` で子プロセスまで計測し、IP 接続22回はすべて `127.0.0.1` 宛てだった。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。ローカルの Unix ソケットへの接続試行8回はすべて `ENOENT`。サービスの外部接続は0回だった。

静的レジストリは `--print-registry` と `docs/schemas/mcp-tools.json` が **88,499 B 全バイト一致**。SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。プラグイン無しで第22バッチのチェッカービルドと最終版に同じ入力を送り、初期化、一覧、capabilities、固定3原稿のメタデータの6応答が計33,478 B全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。どちらも空の登録簿ファイルを作成しなかった。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` の正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

### 再実行

リポジトリのルートでローカルの Cargo キャッシュを使う。サービス回帰には第18バッチの固定仮想環境とループバックHTTPを使う。[サービス環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_isolation_
RUST_TEST_THREADS=2 strace -f -qq -e trace=connect,bind -o /tmp/batch23-product.trace \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > /tmp/batch23-registry.json
cmp /tmp/batch23-registry.json docs/schemas/mcp-tools.json
wc -c /tmp/batch23-registry.json
sha256sum /tmp/batch23-registry.json
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
cd services/workflow-langgraph
strace -f -qq -e trace=connect,bind -o /tmp/batch23-service.trace \
  ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
```

## 継続事項

- TSA・L2運営者証明書の選定、D-011・D-014・D-015は本人判断待ち。署名水準はL1。プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaverへの移行は後続。N2（差し戻し票の集約）とN3（原稿消失時の扱い）は継続検討とする。
- 第20バッチの留意3件は、サービス開始時の署名者重複検査、空の辞退理由、製品側の子の承認段が二重に見え得る点。[第20バッチ独立判定](REVIEW_BATCH20.md)
- 第22バッチの留意1（負荷下で締切に依存する既存試験）と留意3（同梱取り込みと明示登録の同時競合で、同梱側が先に確定する順序の観測）は後続に引き継ぐ。[第22バッチ独立判定](REVIEW_BATCH22.md)
