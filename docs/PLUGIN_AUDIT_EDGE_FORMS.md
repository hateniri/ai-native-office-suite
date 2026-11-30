# 第27バッチ　数値ID・両指定子・負の行番号の解除監査

第26バッチの独立判定で挙がった3つの入力形を、指示書 `c235fd9` を起点に実stdioで検証した。エージェント・サービス・人間が同じ入力を送っても、入口で拒否される場合と、人間の引数検証や保存行の照合まで進む場合で結果が異なる。[指示書](BATCH27_INSTRUCTIONS.md)・[第26バッチ独立判定](REVIEW_BATCH26.md)・[運用文書の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)

## 解除要求と監査

新規3試験はそれぞれ新しいSQLite登録簿を使い、健全な `Keep` と、世代列がBLOBの隔離行 `Saved-A` を用意した。人間が `Saved-A` の行参照で取得した有効な確認トークンを、各試験の確定要求に使った。各要求の直後に増えた監査1行を読み、応答のエラーコードと監査の `status`、主体、`plugin_id` のJSON型と値、`row_ref` キーの有無と値を照合した。[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 入力 | エージェント・サービス（各2件） | 人間のプレビュー | 人間のトークン付き確定 | 監査の `plugin_id` | 監査の `row_ref` | 件数 |
|---|---|---|---|---|---|---:|
| 数値 `42` をIDに指定 | `permission_denied` | `validation_failed` | `validation_failed` | 数値 `42` | 省略 | 6 |
| 文字列 `"42"` をIDに指定（未登録） | `permission_denied` | `not_found` | `not_found` | 文字列 `"42"` | 省略 | 6 |
| `Keep` と `Saved-A` の行参照を同時指定 | `permission_denied` | `validation_failed` | `validation_failed` | 文字列 `"Keep"` | 指定した参照 | 6 |
| 存在しない行番号 `-5:` ＋ `a` 64桁 | `permission_denied` | `not_found` | `confirmation_mismatch` | JSON の `null` | 指定した参照 | 6 |
| 先頭ゼロを含む `-05:` ＋ `a` 64桁 | `permission_denied` | `validation_failed` | `validation_failed` | JSON の `null` | 省略 | 6 |

上の30件は `permission_denied` 20件、`validation_failed` 6件、`not_found` 3件、`confirmation_mismatch` 1件。各行とも `ok=false`、`confirmed=false` で、保存行の全列・保存型は試行前後で一致した。入口拒否の応答の `error.details` は空で、引数エラーでは `reason="invalid_arguments"` を返した。人間による未登録IDの照合は文字列 `"42"` を、負の行番号の照合は完全な `row_ref` をエラー詳細に返した。

試験準備の正規プレビュー3件（`confirmation_required`）と、両指定子の試験後に元の参照と同じトークンで行った正規確定1件（`success`）を含め、解除監査は **34件**。数値IDの試験で13件、両指定子で8件、負の行番号で13件だった。登録操作はこの集計の対象外とした。第26バッチのチェッカーがビルドした製品でも、新規3試験と以下の検索結果が一致した。

## 監査の検索

数値IDの試験で次のSQLを実行した。SQLite の `json_type` と `json_extract` を組み合わせると、整数 `42` と文字列 `"42"` を区別して集計できる。

```sql
SELECT json_type(entry,'$.plugin_id') AS id_type,
       json_extract(entry,'$.plugin_id') AS id_value,
       json_extract(entry,'$.status') AS status,
       COUNT(*) AS n
FROM audit
WHERE file = 'plugin_registry'
  AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (42,'42')
GROUP BY 1,2,3;
```

| 検索した試験 | 条件 | ヒットした解除監査 |
|---|---|---|
| 数値ID | `integer` かつ整数 `42` | 6件。入口拒否4、引数エラー2 |
| 数値ID | `text` かつ文字列 `'42'` | 6件。入口拒否4、未登録2 |
| 両指定子 | `plugin_id='Keep'` と送信した `row_ref` がともに一致 | 6件。入口拒否4、引数エラー2 |
| 両指定子 | `plugin_id='Saved-A'` と同じ `row_ref` がともに一致 | 2件。正規のプレビューと確定 |
| 負の行番号 | IDのJSON型が `null` で、参照が送信した `-5:…` に一致 | 6件。入口拒否4、未検出1、確認不一致1 |
| 負の行番号 | IDのJSON型が `null` で、`json_type(entry,'$.row_ref') IS NULL`（キー省略） | 6件。不正な参照での入口拒否4、引数エラー2 |

3試験の監査本文全体を実際の確認トークンと形式不正の参照文字列で検索し、どちらも該当0件だった。解除監査34件の `arguments` は `sha256` だけを持ち、表の30件では送った引数から計算したSHA-256と値も一致した。

## 回帰と固定出力

| 検証 | 実測 |
|---|---|
| ワークスペース | オフラインでロックファイルを使ってビルド成功。`cargo fmt --check` は出力0 B、全ターゲットのClippyは警告0。 |
| 製品試験 | 既存201件と新規3件の **204件全件成功**、失敗0・無視0。office-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 99件、office-pdf 12件、office-web 11件。監査に絞った7件も全件成功。 |
| 製品の通信 | 製品試験全件と子プロセスで `connect`・`bind` 各0回、外部接続0回。 |
| LangGraphサービス | 最終版の `office-mcp` と `office-inspect` で39件全件成功（721.584秒）。失敗・エラー・スキップ0。 |
| サービスの通信 | 子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回。ローカルUnixソケットへの接続試行8回はすべて `ENOENT`。外部接続0回。 |

プラグイン無しの `tools/list` は34ツールを返した。`office-mcp --print-registry` は `docs/schemas/mcp-tools.json` および第26バッチのチェッカービルドの出力と **88,499 B全バイト一致**し、SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。固定3原稿を一時ワークスペース直下に置き、両版の実stdio 6応答（初期化・一覧・capabilities・3原稿のメタデータ）をJSON-RPCの `id` 順で照合すると、33,478 B全バイトが一致した。SHA-256 は `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

リポジトリのルートで、Cargoの依存キャッシュとサービス試験用のPython仮想環境を使う。下記の `target/batch18/venv` はサービスの依存を導入済みの環境。監査の件数・値・型の照合は新規3件を含む `plugin_row_audit_` で実行できる。[サービスの依存一覧](../services/workflow-langgraph/requirements.txt)

```sh
export CARGO_NET_OFFLINE=true
trial_dir=$(mktemp -d)
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_audit_
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o "$trial_dir/product.trace" \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > "$trial_dir/registry.json"
cmp "$trial_dir/registry.json" docs/schemas/mcp-tools.json
wc -c "$trial_dir/registry.json"
sha256sum "$trial_dir/registry.json"
for name in weekly-report.jmd invoice.jsheet proposal.jslide; do
  target/debug/office-inspect "tests/fixtures/$name"
done
(
  cd services/workflow-langgraph
  OFFICE_MCP_BIN=../../target/debug/office-mcp OFFICE_INSPECT_BIN=../../target/debug/office-inspect \
    strace -f -qq -e trace=connect,bind -o "$trial_dir/service.trace" \
    ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
)
rg '(connect|bind)\(' "$trial_dir/product.trace" "$trial_dir/service.trace"
```

検索を手元で追う場合は、それぞれの試験用DBを一時ディレクトリに残せる。次の例では `sqlite3 "$trial_dir/audit_numeric_ids/.office-plugin-registry.sqlite3"` で上のSQLを実行できる。

```sh
python3 -B - "$trial_dir" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
import plugin_row_stdio as rows

for case in (rows.audit_numeric_ids, rows.audit_combined_selectors, rows.audit_negative_row_ref):
    root = Path(sys.argv[1]) / case.__name__
    root.mkdir()
    h = rows.Harness("target/debug/office-mcp", root)
    with h.stack:
        case(h)
PY
```

## 継続事項

- TSA・L2運営者証明書の選定と D-011・D-014・D-015 は本人判断待ち。署名水準は L1。
- プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaver移行は後続。N2（差し戻し票の集約）・N3（原稿消失時の扱い）は継続検討とする。
- 第20バッチの留意3件はサービス開始時の署名者重複検査、空の辞退理由、製品側の子の記録で承認段が二重に見え得る点。第22バッチ留意3は、同梱取り込みと明示登録の同時競合で同梱側が先に確定する順序の観測。[第20バッチ独立判定](REVIEW_BATCH20.md)・[第22バッチ独立判定](REVIEW_BATCH22.md)
- 第26バッチ留意2では、復元が速く締切場面だけで変換器の入口が最小上限5秒を超えると、起動待ちで試験が失敗する。留意3では、並行して送るstdio要求の応答順は一定しないため、チェッカーはJSON-RPCの `id` を突き合わせてからバイト列やハッシュを比較する。[第26バッチ独立判定](REVIEW_BATCH26.md)
