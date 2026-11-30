# 第29バッチ　真偽値と整数の解除監査、サービス回帰の実行手順

第28バッチの独立判定 `1eb299d` と指示書 `b240aab` を起点に、同じ登録簿の真偽値・整数・浮動小数を検索した。数値条件に一致した監査から整数IDだけを数えるには、JSON型と値の両方を指定する。[指示書](BATCH29_INSTRUCTIONS.md)・[第28バッチ独立判定](REVIEW_BATCH28.md)・[解除監査の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)

## 主体別の応答と監査

新規の実stdio試験では、人間が隔離行 `Saved-A` を正規にプレビューして確認トークンを取得した。以下の各IDについて、エージェント・サービス・人間がトークンなしのプレビューと、このトークンを添えた確定を1回ずつ送った。各要求の直後、SQLiteの登録簿に増えた監査1行を応答と突き合わせた。[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 送った `plugin_id` | エージェント（2件） | サービス（2件） | 人間（2件） | 監査のJSON型 | 件数 |
|---|---|---|---|---|---:|
| `true` | `permission_denied` | `permission_denied` | `validation_failed` | `true` | 6 |
| `false` | `permission_denied` | `permission_denied` | `validation_failed` | `false` | 6 |
| `1` | `permission_denied` | `permission_denied` | `validation_failed` | `integer` | 6 |
| `0` | `permission_denied` | `permission_denied` | `validation_failed` | `integer` | 6 |
| 対照の `42` | `permission_denied` | `permission_denied` | `validation_failed` | `integer` | 6 |
| 対照の `42.0` | `permission_denied` | `permission_denied` | `validation_failed` | `real` | 6 |

真偽値と整数0・1の24要求は入口拒否16件・引数エラー8件。対照を含む36要求すべてで、主体、監査の `status`、IDの型と値が一致した。`row_ref` キーは省略され、`ok` と `confirmed` はともに `false`。引数欄のSHA-256も送信引数から再計算した値に一致した。入口拒否の応答詳細は空で、人間の引数エラーは `reason="invalid_arguments"` だった。各入力の試行前後で保存行の全列と保存型が一致した。

元の行参照とトークンで正規解除も成功した。準備の `confirmation_required` 1件、`permission_denied` 24件、`validation_failed` 12件、`success` 1件で、解除監査は **38件**。登録操作1件を含む登録簿の監査全体は39件だった。第28バッチのチェッカービルドでも新規試験が通り、同じ件数を得た。

## 数値条件とJSON型

SQLiteの `json_extract` はJSONの `false` と `true` をSQLの整数0と1として返す。`json_type` は元のJSONに従って `'false'`、`'true'`、`'integer'` を区別する。実測には同じ登録簿と次の2本のSQLを使った。

```sql
SELECT json_type(entry,'$.plugin_id') AS json_kind,
       json_extract(entry,'$.plugin_id') AS id_value, COUNT(*) AS n
FROM audit
WHERE file = 'plugin_registry'
  AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (1,0)
GROUP BY 1,2 ORDER BY 1,2;

SELECT json_extract(entry,'$.plugin_id') AS integer_id, COUNT(*) AS n
FROM audit
WHERE file = 'plugin_registry'
  AND json_extract(entry,'$.tool') = 'office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (1,0)
  AND json_type(entry,'$.plugin_id') = 'integer'
GROUP BY 1 ORDER BY 1;
```

| 値の条件 | JSON型を限定しない場合 | `json_type(entry,'$.plugin_id')='integer'` を加えた場合 |
|---|---|---|
| `IN (1,0)` | `false` → 0 が6件、整数0が6件、整数1が6件、`true` → 1 が6件。計 **24件** | 整数0と1が各6件。計 **12件** |
| `=42` | 整数42と浮動小数42.0が各6件。計 **12件** | 整数42の **6件** |

42の行は、上の2本の `IN (1,0)` を `=42` に置き換えて検索した結果である。この数値比較にも同じ型条件を使える。文字列 `"42"` を含めて検索した第28バッチの集計も参照できる。[第28バッチの検索SQL](PLUGIN_AUDIT_ID_TYPES.md#整数42を数える)

## 回帰と固定出力

製品は既存205件と新規1件の **206件全件成功**、失敗0・無視0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 101件、office-pdf 12件、office-web 11件。監査に絞った9件も成功した。ワークスペースのビルド成功、fmt出力0 B、全ターゲットのClippy警告0。完走した製品試験は子プロセス込みで `connect`・`bind` 各0回だった。

製品試験の初回は実stdioの途中で終了コード143となり、ログでは終了原因を特定できなかった。2回目は共有 `/tmp` への一時ファイル作成が `Disk quota exceeded`（OSエラー122）で失敗し、office-coreの5件が失敗した。3回目は製品用の `TMPDIR` を `/tank` 上に移し、同じテストを全件再実行した。製品回帰は13:35:40–13:44:43 UTC、計測経過542.17秒、終了コード0。

2026-11-30のサービス回帰は製品全件の終了後、13:46:03–14:00:01 UTCに単独で実行した。Pythonが使った `TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/batch29-check.2dG7zhi9/service-tmp`（ZFS）。最終版の `office-mcp` と `office-inspect` で **39件全件成功**（複合15件、障害回復6件、通常ワークフロー18件）。unittest計811.751秒、strace込み経過838.05秒、終了コード0。失敗・エラー・スキップ0で、18秒の締切場面も通過した。

サービスと子プロセスのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回。Unixソケット `/var/run/nscd/socket` への接続試行8回はすべて `ENOENT` で、製品・サービスとも外部接続0回だった。

プラグイン無しの実stdioで公開34ツールを確認した。`office-mcp --print-registry` は `docs/schemas/mcp-tools.json` および第28バッチの製品出力と **88,499 B全バイト一致**し、SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。初期化、一覧、capabilities、固定3原稿のメタデータの実stdio 6応答も、JSON-RPCの `id` 順で33,478 B全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 再実行

`/tank` 上に配置したリポジトリのルートで実行する。製品試験でも共有 `/tmp` の書き込みクォータ超過を観測したため、再実行例では製品用の一時ディレクトリも `/tank` 上に作る。最初に製品試験・固定出力の照合を終える。

```sh
set -e
export CARGO_NET_OFFLINE=true
repo_dir=$(pwd -P)
mkdir -p "$repo_dir/target"
run_dir=$(mktemp -d "$repo_dir/target/batch29-check.XXXXXXXX")
mkdir "$run_dir/product-tmp"
export TMPDIR="$run_dir/product-tmp"
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_audit_
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o "$run_dir/product.trace" \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > "$run_dir/registry.json"
cmp "$run_dir/registry.json" docs/schemas/mcp-tools.json
wc -c "$run_dir/registry.json"
sha256sum "$run_dir/registry.json"
for name in weekly-report.jmd invoice.jsheet proposal.jslide; do
  target/debug/office-inspect "tests/fixtures/$name"
done
```

SQLの実測を再現するには次の手順で試験用登録簿を残す。`sqlite3 -readonly "$run_dir/ids/.office-plugin-registry.sqlite3"` で上の2本を実行できる。

```sh
python3 -B - "$run_dir/ids" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from plugin_row_stdio import Harness, audit_bool_int_ids

root = Path(sys.argv[1])
root.mkdir()
h = Harness("target/debug/office-mcp", root)
with h.stack:
    audit_bool_int_ids(h)
PY
```

### サービス回帰の単独実行

ビルド・製品試験・独自プローブ・変異などの重い処理を終えてから、サービス39件を単独で実行する。Pythonと子プロセスの `TMPDIR` は `/tank` 上に作った専用ディレクトリに設定する。`df -PT` でファイルシステムを、`tempfile.gettempdir()` でPythonの実際の選択先を確認する。以下は前の手順と同じシェルで、サービスの依存を導入済みの仮想環境を使う。[サービスの依存一覧](../services/workflow-langgraph/requirements.txt)

```sh
service_tmp="$run_dir/service-tmp"
mkdir "$service_tmp"
df -PT "$service_tmp"
(
  cd "$repo_dir/services/workflow-langgraph"
  export TMPDIR="$service_tmp"
  export OFFICE_MCP_BIN="$repo_dir/target/debug/office-mcp"
  export OFFICE_INSPECT_BIN="$repo_dir/target/debug/office-inspect"
  service_python="$repo_dir/target/batch18/venv/bin/python"
  "$service_python" -B -c 'import os,tempfile; assert tempfile.gettempdir() == os.environ["TMPDIR"]; print(tempfile.gettempdir())'
  /usr/bin/time -f '%e %x' -o "$run_dir/service.time" \
    strace -f -qq -e trace=connect,bind -o "$run_dir/service.trace" \
    "$service_python" -B -m unittest discover -v -s tests > "$run_dir/service.log" 2>&1
)
rg '^Ran |^OK$' "$run_dir/service.log"
cat "$run_dir/service.time"
rg '(connect|bind)\(' "$run_dir/product.trace" "$run_dir/service.trace"
```

サービスの `test_finalization_deadline_records_the_parent_stage` は現在時刻の **18秒後** を締切に設定し、再開後に親ワークフローの停止段階を検証する。高負荷で準備がこの予算を使い切ると試験が失敗し得る。第28バッチの判定では、共有tmpfsの `/tmp` を使った別の試行でチェックポイント用SQLiteのI/Oエラーも観測された。[サービスの締切試験](../services/workflow-langgraph/tests/test_composite.py)・[第28バッチの観測](REVIEW_BATCH28.md#指摘留意判定を変えないもの)

第26バッチ留意2の **5秒** は、製品の実stdio試験が締切場面でPDF変換器の入口を待つ上限の最小値である。実際の上限は `max(5秒, 4 × 復元時の入口到達時間)`。復元が速く、締切場面だけが遅れると起動待ちで失敗する。[製品の締切試験](../crates/office-mcp/tests/finalize_stdio.py)・[第26バッチ判定](REVIEW_BATCH26.md#指摘留意判定を変えないもの)
