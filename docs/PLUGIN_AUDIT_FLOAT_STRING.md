# 第30バッチ　解除監査の浮動小数・文字列と数値検索

第29バッチの独立判定 `9f0f467` と指示書 `bc19913` を起点に、チェッカーが確認した12種類のIDを1つの登録簿で再現した。SQLiteの数値条件 `IN (1,0)` は浮動小数 `1.0`・`0.0` にも一致する。文字列 `"1"`・`"0"` のヒット数はどちらも0件だった。[指示書](BATCH30_INSTRUCTIONS.md)・[第29バッチ独立判定](REVIEW_BATCH29.md)・[解除監査の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)

## 実stdioの要求と監査

健全な登録 `Keep` と隔離行 `Saved-A` を用意し、人間が `Saved-A` の行参照でプレビューして確認トークンを取得した。エージェント・サービス・人間が各IDについて、トークンなしのプレビューと、このトークンを添えた確定を1回ずつ送った。追加したIDは `1.0`、`0.0`、`"1"`、`"0"`、`-1`、`[true]`。前回の6種類を合わせ、12種類×3主体×2場面で **72要求**を照合した。[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 主体・入力 | 応答コードと監査の `status` | 応答の `error.details` | 件数 |
|---|---|---|---:|
| エージェント、全12種類 | `permission_denied` | `{}` | 24 |
| サービス、全12種類 | `permission_denied` | `{}` | 24 |
| 人間、文字列以外の10種類 | `validation_failed` | `{"reason":"invalid_arguments"}` | 20 |
| 人間、未登録の文字列 `"1"`・`"0"` | `not_found` | `{"plugin_id":"1"}` または `{"plugin_id":"0"}` | 4 |

各要求の直後に増えた監査は1行。主体と操作、応答コード、`ok=false`、`confirmed=false`、`row_ref` キーの省略を照合した。`plugin_id` は入れ子までJSON型と値が一致し、`[true]` の要素も真偽値のままだった。`arguments` は送信引数から再計算したSHA-256の1項目だけで、各要求後に保存行の全列とSQLiteの保存型が試行前と一致した。

72要求の後、最初の行参照とトークンで人間が `Saved-A` を解除できた。正規のプレビュー1件と確定1件を含め解除監査は74件、登録1件を含む監査全体は75件。発行した確認トークンの原文を `instr(entry,?)` で全監査本文から検索して0件だった。第29バッチのチェッカービルドでも同じ新規試験と件数の再集計が成功した。

## 数値条件と文字列条件

表は同じ登録簿を型・値別に検索した結果である。整数限定の列では `json_extract(entry,'$.plugin_id') IN (1,0)` と `json_type(entry,'$.plugin_id')='integer'` を併用する。

| JSON型 | 送ったID | 記録数 | `IN (1,0)` | 整数限定 | `IN ('1','0')` |
|---|---|---:|---:|---:|---:|
| `false` | `false` | 6 | 6 | 0 | 0 |
| `true` | `true` | 6 | 6 | 0 | 0 |
| `integer` | `0` | 6 | 6 | 6 | 0 |
| `integer` | `1` | 6 | 6 | 6 | 0 |
| `real` | `0.0` | 6 | 6 | 0 | 0 |
| `real` | `1.0` | 6 | 6 | 0 | 0 |
| `text` | `"0"` | 6 | 0 | 0 | 6 |
| `text` | `"1"` | 6 | 0 | 0 | 6 |
| `integer` | `-1` | 6 | 0 | 0 | 0 |
| `array` | `[true]` | 6 | 0 | 0 | 0 |
| `integer` | `42` | 6 | 0 | 0 | 0 |
| `real` | `42.0` | 6 | 0 | 0 | 0 |
| **計** | | **72** | **36** | **12** | **12** |

数値条件の36件は真偽値・整数・浮動小数が各12件。整数型に絞った12件は0と1が各6件だった。文字列条件は `text` の2値を各6件拾い、整数型を併用すると0件になった。対照の `=42` は整数42と浮動小数42.0を各6件、整数型を併用すると整数42の6件だけを拾った。

次のSQLで、正規プレビューと正規確定を除いた72件について、表の各列を再集計できる。

```sql
WITH attempts AS (
  SELECT json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS id_value
  FROM audit
  WHERE file = 'plugin_registry'
    AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
    AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed','not_found')
)
SELECT id_type, id_value, COUNT(*) AS recorded,
       SUM(id_value IN (1,0)) AS numeric_hits,
       SUM(id_type = 'integer' AND id_value IN (1,0)) AS integer_hits,
       SUM(id_value IN ('1','0')) AS text_hits
FROM attempts
GROUP BY id_type, id_value ORDER BY id_type, id_value;
```

## 回帰と固定出力

2026-11-30、製品用 `TMPDIR` をビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch30-check.upjMKWT7/product-tmp`（ZFS）に設定し、Pythonの選択先も確認した。ワークスペースのビルド成功、fmt出力0 B、全ターゲットのClippy警告0。製品回帰は14:55:46–15:05:52 UTCに実行し、既存206件と新規1件の **207件全件成功**（失敗0・無視0、計測経過606.50秒）。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 102件、office-pdf 12件、office-web 11件。監査に絞った10件も成功した。全製品試験と子プロセスの `connect`・`bind` は各0回だった。

製品試験とプローブの終了後、15:15:56–15:26:10 UTCに最終製品の `office-mcp` と `office-inspect` でLangGraphサービスを単独実行した。`tempfile.gettempdir()` で確認したPythonの選択先は `/tank/userdata/projects/ai-native-office-suite/target/batch30-check.upjMKWT7/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**。失敗・エラー・スキップ0、unittest計610.102秒、strace込み経過613.90秒、終了コード0だった。

サービスと子プロセスのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回。Unixソケット `/var/run/nscd/socket` への接続試行8回はすべて `ENOENT` で、製品・サービスとも外部接続0回だった。

プラグイン無しの実stdioで公開34ツールを確認した。`office-mcp --print-registry` は `docs/schemas/mcp-tools.json` および第29バッチの製品出力と88,499 B全バイト一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。初期化・ツール一覧・capabilities・固定3原稿のメタデータの実stdio 6応答も、要求ID順で33,478 B全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

`/tank` 上のリポジトリのルートでBashを使う。第29バッチでは共有 `/tmp` で一時ファイル作成がOSエラー122になった。今回は製品用・サービス用の一時ディレクトリを最初に別々に作り、製品のビルド・試験・プローブはすべて製品用の `TMPDIR` で開始する。[第29バッチの実測](PLUGIN_AUDIT_BOOL_INT.md#回帰と固定出力)

```sh
set -eo pipefail
repo_dir=$(pwd -P)
mkdir -p "$repo_dir/target"
run_dir=$(mktemp -d "$repo_dir/target/batch30-check.XXXXXXXX")
mkdir "$run_dir/product-tmp" "$run_dir/service-tmp"
export TMPDIR="$run_dir/product-tmp" CARGO_NET_OFFLINE=true
df -PT "$TMPDIR" "$run_dir/service-tmp"
check_tmpdir() {
  "$1" -B - <<'PY'
import os
import tempfile
from pathlib import Path
selected = Path(tempfile.gettempdir()).resolve()
assert selected == Path(os.environ["TMPDIR"]) and selected.is_relative_to("/tank")
print(selected)
PY
}
check_tmpdir python3
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_audit_
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o "$run_dir/product.trace" \
  cargo test --locked --workspace 2>&1 | tee "$run_dir/product.log"
target/debug/office-mcp --print-registry > "$run_dir/registry.json"
cmp "$run_dir/registry.json" docs/schemas/mcp-tools.json
wc -c "$run_dir/registry.json"
sha256sum "$run_dir/registry.json"
for name in weekly-report.jmd invoice.jsheet proposal.jslide; do
  target/debug/office-inspect "tests/fixtures/$name"
done
```

再集計するには次の手順で試験用登録簿を残し、`sqlite3 -readonly "$run_dir/ids/.office-plugin-registry.sqlite3"` で上のSQLを実行する。

```sh
python3 -B - "$run_dir/ids" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from plugin_row_stdio import Harness, audit_float_string_ids

root = Path(sys.argv[1])
root.mkdir()
h = Harness("target/debug/office-mcp", root)
with h.stack:
    audit_float_string_ids(h)
PY
```

製品試験・ビルド・プローブの完了後、同じシェルからサービス39件を単独で実行する。仮想環境のPythonが選択した `TMPDIR` を確認してから、最終製品バイナリを指定して所要時間と接続を計測する。[サービスの依存一覧](../services/workflow-langgraph/requirements.txt)

```sh
(
  cd "$repo_dir/services/workflow-langgraph"
  export TMPDIR="$run_dir/service-tmp"
  export OFFICE_MCP_BIN="$repo_dir/target/debug/office-mcp"
  export OFFICE_INSPECT_BIN="$repo_dir/target/debug/office-inspect"
  service_python="$repo_dir/target/batch18/venv/bin/python"
  check_tmpdir "$service_python"
  /usr/bin/time -f '%e %x' -o "$run_dir/service.time" \
    strace -f -qq -e trace=connect,bind -o "$run_dir/service.trace" \
    "$service_python" -B -m unittest discover -v -s tests 2>&1 | tee "$run_dir/service.log"
)
rg '^Ran |^OK$' "$run_dir/service.log"
cat "$run_dir/service.time"
rg '(connect|bind)\(' "$run_dir/product.trace" "$run_dir/service.trace"
```
