# 第22バッチ　プラグイン登録簿の堅牢化

大文字小文字だけが違うプラグインID・ツール名の重複を拒否する。保存定義が現行規則に合わない場合は、その定義だけを隔離する。人間は `office_get_capabilities` で隔離理由を確認し、従来の2段階確認で登録を解除できる。第21バッチの独立判定 `1d097c8` の留意1・2を対象とし、留意3の確認待ち応答はクライアント向け手順に明記した。[指示書](BATCH22_INSTRUCTIONS.md)・[独立判定](REVIEW_BATCH21.md)・[登録と解除の手順](PLUGIN_REGISTRY.md#登録から解除まで)

## 大小文字と既存データ

- **新規登録**　IDと完全修飾ツール名の重複判定では、許可済みの ASCII 英字の大小を無視する。たとえば `N-m_9` が登録されているとき、`n-m_9` の登録は `duplicate_plugin` になる。一つの定義に `plugin.Other.Outline` と `plugin.Other.outline` があれば、定義全体を `duplicate_tool` で拒否する。大文字を含む既存の定義や、その名前を呼ぶクライアントを引き続き使えるよう、公開名・所有ID・呼び出しの綴りは維持した。
- **同梱ファイル**　人間の接続時に、同じIDを宣言する複数の配置ファイルをまとめて拒否する。標準エラーの `plugin_rejected` には元のファイル名・ID・理由を残す。明示登録と同梱取り込みは、ともに SQLite の `BEGIN IMMEDIATE` 内で大小を無視した衝突検査を行う。拒否された候補は既存の定義を置き換えない。人間が解除した同梱ファイルは、同じファイル内でIDの大小だけを変更しても解除状態を保つ。
- **旧登録簿の衝突**　保存IDを SQLite の `COLLATE BINARY` 順に検証し、大小を無視して等しいIDのうち、最初に検証を通った1件を公開する。この順序は挿入順やプロセスの再起動に依存しない。後続の有効な定義には `duplicate_plugin` と公開中の相手IDを、検証に失敗した定義にはその検証理由を表示する。保存行と元の定義は保持する。大小同一視の索引は非一意にして、既に衝突行のある登録簿も開けるようにした。

## 隔離状態の確認と解除

一覧、capabilities、プラグイン呼び出しは同じ公開判定を使う。保存したマニフェストを行ごとに読み、JSON、スキーマ、命名・契約、保存IDと宣言IDの完全一致を検証する。全ツールが検証を通った定義だけが `tools/list` と `capabilities.plugins` に出る。隔離状態は元の保存行から照会のたびに再判定するため、別の接続や再起動後にも確認できる。[公開判定と解除](../crates/office-mcp/src/plugins/store.rs)

同梱行の保存マニフェストだけが壊れていて、無変更の同梱ファイルが現行規則に適合する場合、次の人間の接続時にそのファイルから書き戻す。ファイルを削除すると従来どおり同梱行も削除されるため、人間の再接続後にもこの種の隔離が見えるのは、同梱ファイル自体が現行規則に合わなくなった場合に限られる。保存IDなどの列を読み取れない場合の扱いは第23バッチに記載した。[行単位の隔離](PLUGIN_ROW_ISOLATION.md)

人間の `office_get_capabilities` 応答には、隔離中の行があるときだけ `plugins_quarantined` 配列が加わる。各項目に理由コードとメッセージを載せる。保存IDが UTF-8 の TEXT として読める場合は、その綴りを `plugin_id` に載せる。ID自体を読めない場合は `plugin_id` を省略し、`row_ref` で行を特定する。特定できたツール名は `tool`、大小違いで競合する公開IDは `conflicts_with` に載る。たとえば旧登録簿の `ReView` が公開中なら、同じIDと判定された `review` は次のように表示される。

```json
{
  "plugin_id": "review",
  "reason": "duplicate_plugin",
  "message": "この plugin_id は登録済みです（英字の大小は区別しません）。",
  "conflicts_with": "ReView"
}
```

この例では、人間が表示どおりの `plugin_id` を `office/plugins/unregister` に渡す。IDを読めない行では `row_ref` を渡す。最初の応答の `ok=false` と `error.code="confirmation_required"` は確認待ちを示す。隔離中なら最上位の `quarantine` に同じ診断が入り、既に公開ツールがないため `diff.before` と `diff.after` はともに空配列になる。公開中の行を解除すると別の有効な旧定義が公開される場合は、`diff.becomes_public` にそのIDが入る。人間が差分を確認し、同じ主体で同じ `plugin_id` または `row_ref` と `confirmation_token` を渡すと解除される。プレビュー後に隔離行が公開に移った場合や次の公開対象が変わった場合は、再確認が必要になる。エージェント・サービスには公開分のみを提示し、解除権限は人間に限る。

## 実測

2026-11-30 UTC、指示書コミット `25eb4bb` を起点に、実製品バイナリと一時ワークスペースで検証した。

| 実stdioの検証 | 観測した結果 |
|---|---|
| 明示登録と並行登録 | 大小だけが違うID・完全修飾名を拒否し、一覧・capabilities・保存行は拒否前と一致。別の2接続から `Race` と `rACE` を同時登録しても成功1件、`duplicate_plugin` 1件、保存1行。 |
| 同梱取り込み | 明示登録→同梱、同梱→明示登録の両方で拒否。新規の同梱ファイル2件に大小違いのIDがあれば両方を拒否。局所ツール名だけが重複する同梱定義も拒否した。 |
| 保存定義1件の隔離 | 登録済み `Review` の2番目のツールを不正なスキーマにすると、37ツール中、同じ定義の2件が公開から外れた。コア34件と健全な同梱ツール1件は一覧・capabilitiesに残り、週報のメタデータ取得と同梱ツールによる26ブロックの集計が成功。人間には `invalid_schema` と該当名が表示された。 |
| 隔離行の解除 | 不正なJSON、非UTF-8バイト列、配列以外の `tools`、保存ID不一致、旧規則で受理できた大小違いのツール名で個別に確認した。再接続した人間が各行を解除でき、元の一覧・capabilitiesに戻った。他主体の確認、古い公開状態のトークンは拒否された。 |
| 旧登録簿の複数行 | 同じIDの綴り4種を保存。先頭の壊れた `REVIEW` を隔離し、有効な `ReView` を公開、`Review`・`review` に競合相手を表示。再起動後も保存4行の全列が一致した。個別解除と次の公開IDの切り替わりも確認した。 |

製品試験は**191件成功**（既存183件と新規8件、実stdioは計86件）、失敗0・無視0。ワークスペースのビルド成功、`cargo fmt --check` の出力は0 B、全ターゲットの Clippy は警告0。製品試験全件を子プロセス込みで `strace` 計測し、`connect` と `bind` はともに0回だった。[新規実stdio試験](../crates/office-mcp/tests/plugin_hardening_stdio.py)

最終版の製品バイナリを使った LangGraph サービス回帰は **39件すべて成功**（563.670秒）、失敗・エラー・スキップ0。サービスと子プロセスの IP 接続22回はすべて `127.0.0.1` 宛てだった。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。ほかにローカルの Unix ソケットへの接続試行が8回あり、すべて未接続で終了した。製品・サービス両回帰とも外部接続は **0回**。

別途、第21バッチのバイナリで大小違いのID・ツール名を実際に登録し、同じワークスペースを最終版で開いた。公開は39件から36件になり、`n-m_9` に `duplicate_plugin`、`PairTools` に `duplicate_tool` が表示された。保存4行の内容は移行前と全列一致し、隔離2件を人間が解除した後も36件が利用できた。

プラグイン無しの公開は34ツール。`--print-registry` と `docs/schemas/mcp-tools.json` は **88,499 B 全バイト一致**し、SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。変更前後のバイナリに同じ要求を送ると、初期化、一覧、capabilities、固定3原稿のメタデータの実stdio応答6件も全バイト一致した（計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。

| 固定原稿 | `office-inspect` と実MCPの正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

リポジトリのルートで、ローカルの Cargo 依存キャッシュと第18バッチの固定仮想環境を使用する。新規試験だけを選ぶには `cargo test --locked -p office-mcp --test stdio plugin_hardening_` を使う。サービス回帰はローカルHTTPの待ち受けができる環境で実行する。[サービス環境の準備](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o /tmp/office-product.trace \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > /tmp/office-registry.json
cmp /tmp/office-registry.json docs/schemas/mcp-tools.json
wc -c /tmp/office-registry.json
sha256sum /tmp/office-registry.json
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
cd services/workflow-langgraph
strace -f -qq -e trace=connect,bind -o /tmp/office-service.trace \
  ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
```

## 継続事項

TSA・L2運営者証明書の選定、D-011・D-014・D-015は本人判断待ち。署名水準はL1。プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaverへの移行は後続とし、N2（差し戻し票の集約）・N3（原稿消失時の扱い）は継続検討とする。第20バッチの留意3件は、サービス開始時の署名者重複検査、空の辞退理由の扱い、製品側の子の承認段が二重に見え得る点である。[第20バッチ独立判定](REVIEW_BATCH20.md)
