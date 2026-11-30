# 第28バッチ　解除監査に残るJSON型と整数IDの集計

第27バッチの独立判定で挙がった留意1・2を、指示書 `718278f` を起点に実stdioで検証した。登録解除を拒否した場合にも、要求者が `plugin_id` として送ったJSONの型と値が監査に残った。[指示書](BATCH28_INSTRUCTIONS.md)・[第27バッチ独立判定](REVIEW_BATCH27.md)・[解除監査の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)

## 主体別の応答と監査

実際の `office-mcp` にエージェント・サービス・人間として接続し、各入力をプレビューとトークン付き確定の両方で送った。トークンは人間が隔離行 `Saved-A` を正規にプレビューして取得した。表の各入力について、エージェントは2要求、サービスは2要求、人間は2要求。監査の `status` は各応答のエラーコードに一致した。[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 送った入力 | エージェント・サービスの応答 | 人間の応答 | 監査の `plugin_id` の型と値 | 件数 |
|---|---|---|---|---:|
| IDに浮動小数 | `permission_denied` | `validation_failed` | `real`、`42.0` | 6 |
| IDに真偽値 | `permission_denied` | `validation_failed` | `true`、JSONの `true` | 6 |
| IDに配列 | `permission_denied` | `validation_failed` | `array`、`[42,"array-note-28"]` | 6 |
| IDにオブジェクト | `permission_denied` | `validation_failed` | `object`、`{"note":"object-note-28","values":[true,1,1.0]}` | 6 |
| 対照としてIDに整数 | `permission_denied` | `validation_failed` | `integer`、`42` | 6 |
| 対照としてIDに未登録の文字列 | `permission_denied` | `not_found` | `text`、`"42"` | 6 |
| 形式不正の `row_ref` だけを指定 | `permission_denied` | `validation_failed` | `null`、明示的なJSONの `null` | 6 |

追加4型の24要求は入口拒否16件・引数エラー8件。対照を含む42要求はすべて `ok=false`、`confirmed=false` で、監査に `row_ref` キーはなかった。各要求の直後に監査が1行増えたことを確認し、型を区別したJSON比較で配列・オブジェクトの中身まで照合した。人間の引数エラーは `reason="invalid_arguments"`、入口拒否の詳細は空だった。各入力の試行前後で保存行の全列と保存型が一致した。

正規プレビュー1件・同じトークンによる正規解除1件を含む解除監査は **44件**。内訳は `permission_denied` 28件、`validation_failed` 12件、`not_found` 2件、`confirmation_required` 1件、`success` 1件。第27バッチのチェッカービルドに同じ新規試験を実行しても、この内訳と以下の検索結果は一致した。

## 整数42を数える

同じ登録簿で、解除監査に対し次の2本を実行した。最初の検索はSQLの数値比較で `42.0` も拾う。2本目はJSON型と値の両方を指定して、整数42だけを数える。

```sql
SELECT json_type(entry,'$.plugin_id') AS id_type, COUNT(*) AS n
FROM audit
WHERE file = 'plugin_registry'
  AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (42,'42')
GROUP BY 1 ORDER BY 1;

SELECT COUNT(*) AS integer_42
FROM audit
WHERE file = 'plugin_registry'
  AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
  AND json_type(entry,'$.plugin_id') = 'integer'
  AND json_extract(entry,'$.plugin_id') = 42;
```

| 検索 | ヒットした監査 |
|---|---|
| `IN (42,'42')` | `integer` 6件、`real` 6件、`text` 6件の **計18件** |
| `json_type = 'integer'` と値 `42` | **6件** |

## 監査本文に残る値

登録1件と解除44件を含む監査本文全体に、`SELECT COUNT(*) FROM audit WHERE instr(entry,?) > 0` を実行した。検索文字列はパラメーターで渡し、実トークンは試験プロセス内で照合した。

| 原文を送った欄 | 検索した値 | ヒット数 |
|---|---|---:|
| `plugin_id` の配列要素 | `array-note-28` | 6 |
| `plugin_id` のオブジェクトの `note` | `object-note-28` | 6 |
| `confirmation_token` | システムが発行し、確定要求に使った確認トークン | 0 |
| `row_ref` | 形式不正の `28:invalid-audit-reference` | 0 |

要求者がID欄に書き込んだ内容は、文字列でも構造の一部でも監査本文から読める。確認トークンを所定の欄に送ったときと、形式不正の参照を参照欄に送ったときは、これらの原文は本文に含まれなかった。44件の解除監査で `arguments` にあったのは `sha256` だけで、表の42要求について送信引数から再計算したダイジェストが一致した。

## 回帰と固定出力

製品は既存204件と新規1件の **205件全件成功**、失敗0・無視0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 100件、office-pdf 12件、office-web 11件。監査に絞った8件も成功した。ワークスペースのビルド成功、`cargo fmt --check` は出力0 B、全ターゲットのClippyは警告0。全製品試験を子プロセス込みで追跡し、`connect`・`bind` は各0回だった。

最終版の `office-mcp` と `office-inspect` を使ったLangGraphサービスは **39件全件成功**（605.008秒）、失敗・エラー・スキップ0。子プロセス込みのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回で、Unixソケット接続試行8回はすべて `ENOENT`。製品・サービスとも外部接続は0回だった。

プラグイン無しの公開は34ツール。`--print-registry` は `docs/schemas/mcp-tools.json` および第27バッチのチェッカービルドの出力と **88,499 B全バイト一致**。SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。初期化・ツール一覧・capabilities・固定3原稿のメタデータの6応答も、JSON-RPCの `id` 順で33,478 B全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

リポジトリのルートから実行する。監査試験は実トークンを発行して本文検索も行う。サービスには既存の仮想環境を使った。[サービスの依存一覧](../services/workflow-langgraph/requirements.txt)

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

型別のSQLを手元で再実行するには、次の手順で登録簿を残す。`sqlite3 -readonly "$trial_dir/ids/.office-plugin-registry.sqlite3"` を開いて「整数42を数える」の2本を実行すると、18件の内訳と整数限定の6件を再集計できる。

```sh
python3 -B - "$trial_dir/ids" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from plugin_row_stdio import Harness, audit_non_string_ids

root = Path(sys.argv[1])
root.mkdir()
h = Harness("target/debug/office-mcp", root)
with h.stack:
    audit_non_string_ids(h)
PY
```
