# 第21バッチ　プラグイン定義の受け入れと公開

`office-mcp` に、人間がローカルのマニフェストを登録し、公開を解除する stdio の入口を追加した。登録した定義は既存の接続からも `tools/list` と `office_get_capabilities.plugins` で取得できる。実測では、読み取りと変更の2定義を登録すると一覧が34件から36件になり、capabilities のコア一覧は34件を保持した。[第21バッチ指示書](BATCH21_INSTRUCTIONS.md)・[別紙2 第8章](MCP_SPEC.md#8-プラグインによるツール追加)

## 登録から解除まで

1. ワークスペース直下に `.office-plugin-inbox` を作り、下の例を UTF-8 の `review.json` として保存する。ファイルの配置だけでは公開されない。
2. `office-mcp --workspace /path/to/workspace` に人間の資格で stdio 接続し、MCP の初期化後に `office/plugins/register` を呼ぶ。主体は接続時の `OFFICE_MCP_TOKEN`、資格台帳のないローカル環境では従来の OS 利用者から確定する。
3. AI クライアントは `office_get_capabilities` の `plugins` で提供元・版・ツール名を確認し、`tools/list` から入出力スキーマを取得する。`definition_only` に載るツールに対する `tools/call` は、`isError=true`、`error.code="unsupported"`、`details.implemented=false` を返す。実装前の機能も発見でき、呼び出す側は結果を成功と区別できる。
4. 人間が `office/plugins/unregister` を呼ぶ。最初の応答で、解除される全ツール名と確認トークンを取得する。差分を確認して同じ `plugin_id` とトークンを送ると、公開が解除される。

クライアントは最初の応答の `result.ok=false` と `error.code="confirmation_required"` を確認待ちとして扱い、`result.diff` と `result.confirmation_token` を使って人間の確認に進む。

```json
{
  "plugin_id": "review",
  "version": "1.0",
  "tools": [{
    "name": "plugin.review.outline",
    "description": "レビュー用の見出し一覧を返す予定のツール",
    "read_only": true,
    "destructive": false,
    "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
    "outputSchema": {"type": "object"},
    "contract": {"errors": "mcp", "audit": "host", "confirmation": "none", "base_revision": "none"}
  }]
}
```

同じ接続で使う JSON-RPC メッセージの例。最後の呼び出しには直前の応答で得たトークンを使う。

```jsonl
{"jsonrpc":"2.0","id":2,"method":"office/plugins/register","params":{"manifest":"review.json"}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"office_get_capabilities","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"plugin.review.outline","arguments":{}}}
{"jsonrpc":"2.0","id":6,"method":"office/plugins/unregister","params":{"plugin_id":"review"}}
{"jsonrpc":"2.0","id":7,"method":"office/plugins/unregister","params":{"plugin_id":"review","confirmation_token":"<応答6のconfirmation_token>"}}
```

管理の2操作には stdio の JSON-RPC 拡張メソッドを選んだ。これによりコアの公開34ツール、起動応答、ワークスペースに依存しない `--print-registry` の出力を維持できる。管理メソッドの結果は成功時に `result.ok=true`、失敗時に `result.ok=false` と共通の `error` を持つ。エラーの種類は `error.code` で判定し、マニフェストに関する拒否の詳細は `error.details` の `reason`、`plugin_id`、`tool`、`issues` で確認できる。

## マニフェストと検証範囲

第12バッチの `plugin_id / version / tools` 形式とコンパイラを再利用し、新しい定義に `contract` を加えた。受理したマニフェストがそのプラグインの定義元であり、ここから MCP の `Tool`、検証器、公開名一覧を生成する。コアの既存名・計画名は静的 JSON の生成にも使う `registry::catalog()` から参照する。[検証実装](../crates/office-mcp/src/plugins/manifest.rs)・[コアレジストリ](../crates/office-mcp/src/registry.rs)

| 項目 | 機械的に検証・強制すること | 宣言の意味・実行時の範囲 |
|---|---|---|
| 命名・件数 | `plugin.<plugin_id>.<tool_name>` の3区分、所有 ID の完全一致、両部分は各1〜32文字の ASCII 英数字・`_`・`-`。両部分と名前の先頭で8種の予約接頭辞を大文字小文字を問わず拒否。コアとの完全一致、同一マニフェストの重複名、公開中 ID の再登録を拒否。 | 第12バッチの文字集合を引き継ぎ、コアの最長名23文字を収める上限32文字を選んだ。第21バッチでは重複判定で大小を区別した。第22バッチ以降は ASCII 英字の大小を無視して重複を判定する。[現在の規則と隔離時の操作](PLUGIN_HARDENING.md) |
| 形式・読み込み | 空の版・説明・ツール一覧、必須フィールド欠落、未知のマニフェスト項目を拒否。入出力ともルートが object の Draft 2020-12 インラインスキーマをコンパイルし、外部参照を含む `$ref` 等を拒否。ファイルは256 KiB以下。 | 新規定義の `implementation` は省略または `definition_only`。受け入れ先は `.office-plugin-inbox` 直下の明示した通常の `.json` ファイル。URL、絶対パス、階層移動、リンク経由の入力は拒否する。 |
| エラー・監査 | `errors="mcp"` と `audit="host"` が必須。ホストが共通のエラー形式を生成し、呼び出しの成否を記録する。 | 将来の実装が返す独自出力の内容は宣言に留まる。現在の呼び出しは `unsupported` として監査される。 |
| 確認 | 非破壊定義は `confirmation="none"`。破壊的宣言に2段階確認がなければ `invalid_confirmation`。2段階確認を宣言しても、別紙4の権限表に従い破壊的操作自体の公開を拒否する。 | 公開解除はホストが実行する管理操作。共通ストアの10分間のトークンを、人間の接続主体・メソッド・対象 ID・登録世代に束縛する。 |
| 版 | 読み取り宣言は `base_revision="none"`。変更宣言は `base_revision="required"` に加え、入力ルートの `required` に `base_revision` があり、そのプロパティが `type=integer` かつ `minimum` が1以上の整数であることを検査する。 | 本バッチの変更宣言は列挙と未実装応答まで。文書を変更する実処理、実行直前の版照合、プラグインコード固有の動作検証は後続。 |

名前・規約・入出力のどれか1ツールでも失敗すると、同じマニフェストの全件を拒否する。登録時に確定した内容は、受け入れ元のファイルを変更・削除しても維持される。更新するには旧登録の解除を確認した上で登録し直す。[権限の固定規則とツール対応](AUTH_SPEC.md)・[公開ストア](../crates/office-mcp/src/plugins/store.rs)

## 保存と従来の同梱ツール

公開内容・登録世代・管理監査はワークスペースの `.office-plugin-registry.sqlite3` に保存する。同一 ID の同時登録、確認の消費、公開変更と監査の書き込みは SQLite のトランザクションで処理する。管理操作の監査には接続主体、操作、対象、成否、引数のハッシュを記録する。公開したツールの呼び出しは従来のワークスペース監査に、呼び出し主体と `plugin:<plugin_id>` の両方を残す。

従来の `.office-plugins/*.json` は、人間の接続開始時にローカル配置を検証して同じ公開ストアに反映する。この経路で動くのは同梱済みの読み取り専用実装 `document_block_count`。旧形式で `contract` を省略できるのは、ホストがこの実装のエラー・監査・読み取り権限を強制するためである。エージェントとサービスは承認済みの公開内容を参照できる。明示的に解除した同梱プラグインは、同じ配置ファイルを残して人間が再接続しても解除状態を保つ。[従来の同梱例](../examples/plugins/document-stats.json)

## 受け入れ結果

| 条件 | 実 stdio での結果 |
|---|---|
| (a) 登録と別枠列挙 | 1マニフェストの読み取り・変更の2定義が、別の接続の `tools/list` と `plugins` に現れた。コア34件、総数36件。2ツールとも構造化した `unsupported` を返し、呼び出し監査に2件を記録。候補ファイルを削除し登録側を強制終了した後も定義を復元した。 |
| (b) 命名 | 8接頭辞の単独名・局所名・所有 ID を含む33例を拒否。32文字の両部分は受理し、33文字、所有 ID 不一致、余分な区切り、空名、非 ASCII 名を拒否した。 |
| (c) 共通規約 | エラー・監査・確認・版の宣言矛盾、変更定義の必須版欠落・型違い・下限不足、実行プログラムの指定を拒否した。各拒否の前後で一覧・capabilities が一致。 |
| (d) 衝突と原子性 | コアの `doc_get`・`validate_form` と計画名 `file_delete`、重複 ID・ツール名、必須項目の欠落を拒否。2接続の同時登録は成功1・拒否1。監査の挿入失敗時は登録・解除ともロールバック。確認の消費で失敗したケースも同じトークンで復旧後に解除できた。 |
| (e) 主体と解除 | エージェント・サービスは登録と解除を拒否された。最初に接続した両主体が同梱定義を公開できないこと、他の人間・別の登録世代へのトークン流用の拒否、再起動後の解除の持続を確認した。 |
| (f) 空の状態 | 未登録時、候補を置いた時、全件解除後のいずれも公開34件と従来の capabilities が一致。起点バイナリと今回のバイナリで、初期化・一覧・capabilities・固定3形式のメタデータの6応答、計33,478 Bが実 stdio 上で全バイト一致した。 |
| 隔離 | 新規8試験を全子プロセス込みで `strace` 計測し、`connect`・`bind` とも0回。入力ファイル・ディレクトリのリンク、URL、サイズ超過、スキーマの外部参照はいずれも拒否。 |

別途、上の JSON-RPC 例を実行し、別 ID に対するトークンの転用と期限切れトークンの両方で `confirmation_mismatch` を確認した。プラグイン2件の公開が維持され、それぞれの新しい確認で解除できた。

製品の `cargo test --locked --workspace` は**183件成功**（既存175件、新規8件）、失敗0・無視0。実 stdio は78件。ビルド成功、fmt出力0 B、全ターゲットの Clippy は警告0。`--print-registry` と定義 JSON は88,499 B全バイト一致し、SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。[実 stdio 試験](../crates/office-mcp/tests/plugin_registry_stdio.py)

完成版の製品バイナリを接続した第18〜20バッチのサービス回帰は **39件成功**、失敗・エラー・スキップ0、318.138秒。実 LangGraph のチェックポイント復元、ループバック HTTP、署名までの通しを含む。サービスとその依存、製品の他クレート、固定入力、決定台帳、公開スキーマは起点 `2d5ca1c` と同一だった。

| 固定原稿 | `office-inspect` と実 MCP の正規化 SHA-256 |
|---|---|
| 週報 | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

リポジトリのルートで実行する。製品のPDFレンダラー・フォント・ICCプロファイルと、ローカルの Cargo 依存キャッシュを使用する。試験は一時ワークスペースに固定原稿と合成の資格を作る。

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
cargo test --locked -p office-mcp --test stdio plugin_registry_
cargo test --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
target/debug/office-mcp --print-registry | cmp - docs/schemas/mcp-tools.json
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
strace -f -qq -e trace=connect,bind -o /tmp/plugin-registry.trace \
  cargo test --locked -p office-mcp --test stdio plugin_registry_
```

サービス回帰には第18バッチの固定仮想環境を使った。ループバック HTTP を利用できる環境で、`services/workflow-langgraph` から仮想環境の Python で `-B -m unittest discover -v -s tests` を実行する。[サービスのセットアップ](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

## 継続事項

- TSA と L2 運営者証明書の選定、D-011・D-014・D-015 の確定は本人判断待ち。署名水準は L1。
- プラグインの動的コードロード、CRDT の製品組み込み、PostgresSaver への移行は後続。N2（差し戻し票の集約）・N3（原稿消失時の扱い）は検討継続。
- 第20バッチの留意3件は、サービスで署名者の重複が開始時に拒否されないこと、辞退理由が空でもよいこと、製品側の子の承認段が二重に見え得ること。[第20バッチ独立判定](REVIEW_BATCH20.md)
