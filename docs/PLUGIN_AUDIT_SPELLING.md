# 第31・32バッチ　解除監査の数値の綴りと引数ハッシュ

解除監査の数値IDと引数のSHA-256には、製品がJSONに**直列化した後の綴り**を使う。指数記号を小文字の `e` に揃え、省略された指数符号を `+` で補うため、`1E0` と `1e0` の記録はどちらも `1e+0` になる。引数のキーは整列し、キーや区切りの前後の空白を除く。同じトークンを使えば、キー順や空白を変えても両入力のハッシュは一致する。`0.10e1` の記録は `0.10e+1` で、SQLiteで取り出した数値が同じ1.0でも別のハッシュになる。[第32バッチの実測](#第32バッチの実測)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)

第31バッチは第30バッチの判定記録 `fa459d5` と指示書 `b3b5358` を起点に、次の7種類を実stdioと登録簿で確認した。[第31バッチ指示書](BATCH31_INSTRUCTIONS.md)・[第30バッチ独立判定](REVIEW_BATCH30.md)

## 数値の綴りと引数ハッシュ

下表の7種類を、エージェント・サービス・人間がそれぞれプレビューとトークン付き確定で送った。JSON-RPCの `params` は数値を含むJSON原文を直接パイプに書いた。各行は同じ登録簿で6要求に対応し、表のSHA-256は3主体のプレビューで一致した。トークン付きの3要求についても、発行されたトークンを含む引数全体から別途計算して照合した。[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 送信した `plugin_id` | 監査本文の綴り | SQLiteの型 | プレビューの `arguments.sha256` |
|---|---|---|---|
| `1e0` | `1e+0` | `real` | `7e40269679cdafe547017b4c0450d0fa20ff7383108305287f9f39e059400789` |
| `0.10e1` | `0.10e+1` | `real` | `0bee99a074338b6575f0af5236bcfb75a3575a014a4cbfbf6dd2095771c2d421` |
| `1.0` | `1.0` | `real` | `377cbce966998c0d44ae9866c8b85a49bff21a06c052209fc52452b1ce6b69af` |
| `-0.0` | `-0.0` | `real` | `8b47e573ec8c7dd8c2609dc89eb2e2545e0cdcab9c3ed87c705972ae297a9108` |
| `0.0` | `0.0` | `real` | `c374976cf745cfd6be64cb63c047f17b2d6696c3899afb806461e51d9104c32e` |
| `-1` | `-1` | `integer` | `d0f4a1420d8bc7b1b6d55de503262ec3dd24ffe4a36f08bf485465a3b58411c5` |
| `-1.0` | `-1.0` | `real` | `65ad1ca7d34a814cb7c29c35776a5988612376933ff621140ba6d71fb7825042` |

たとえば `1e0` のプレビューでハッシュの対象になったバイト列は、改行を含まないUTF-8の `{"plugin_id":1e+0}` だった。製品は `serde_json` の `arbitrary_precision` を有効にし、監査書き込み時に引数全体をコンパクトなJSONに直列化してダイジェストを取る。確定要求の直列化では `confirmation_token`、`plugin_id` の順でキーが並ぶ。外部でPython標準の `json.loads` と `json.dumps` を使うと、空白とキー順を揃えても、2つの指数表記はともに `1.0` になる。そのハッシュは表の `1.0` の値になり、両方の指数表記の監査値と異なる。浮動小数の `-0.0` は監査本文にも復号した値にも符号が残り、`0.0` と別のハッシュになった。[serde_json設定](../crates/office-core/Cargo.toml)・[監査書き込み](../crates/office-mcp/src/plugins/store.rs)

42要求のすべてで、要求直後の監査が1行増え、`plugin_id` のJSON型と値、数値トークンの綴り、主体、操作、応答と同じ `status`、`ok=false`、`confirmed=false` を照合した。`row_ref` は省略され、`arguments` の項目は `sha256` だけだった。保存行は各要求後に全列の値とSQLiteの保存型が一致した。

| 主体 | 応答コードと監査の `status` | 応答の `error.details` | 件数 |
|---|---|---|---:|
| エージェント | `permission_denied` | `{}` | 14 |
| サービス | `permission_denied` | `{}` | 14 |
| 人間 | `validation_failed` | `{"reason":"invalid_arguments"}` | 14 |

トークンは隔離行 `Saved-A` の正規プレビューで取得した。42要求後に元の参照とトークンで解除が成功した。解除監査はこれらの正規プレビュー・確定を含め44件、登録1件を加えた監査は全45件だった。発行したトークンの原文を全監査本文で検索した結果は0件だった。

## 負のIDの集計

同じ登録簿で、`json_extract(entry,'$.plugin_id') = -1` が整数と浮動小数に各6件、計12件一致した。整数だけを数える条件は値と `json_type(entry,'$.plugin_id')='integer'` の併用で6件。型条件を `'real'` にすると浮動小数の6件になった。次のSQLでは各列が順に `12 | 6 | 6` となる。

```sql
SELECT COUNT(*) AS all_negative_ones,
       COUNT(*) FILTER (WHERE json_type(entry,'$.plugin_id')='integer') AS integers,
       COUNT(*) FILTER (WHERE json_type(entry,'$.plugin_id')='real') AS reals
FROM audit
WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') = -1;
```

次のSQLは、拒否された要求を記録上の綴りで分ける。SQLiteの `->` でJSON表現を取り出すと、上表の7種類が各6件になる。`json_extract` を使った値の比較では `1e+0`・`0.10e+1`・`1.0` が同じ値として扱われる。

```sql
SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type, COUNT(*)
FROM audit
WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed')
GROUP BY spelling, id_type ORDER BY spelling;
```

第30バッチの12入力を使う既存試験にも `= -1` を加えた。その登録簿では整数 `-1` のみが6件になる。今回の7入力の試験では同じSQL照合を整数・浮動小数の両方に適用する。

自己検証では第30バッチの通常ビルドと、整数 `-1` を監査上で `null` に変える変異M4を使い分けた（バイナリのSHA-256先頭16桁は順に `90b937bfa781e27a`・`94776bd4e8c7b07e`）。通常ビルドで新規試験は成功し、M4では要求直後のID照合が失敗した。さらに別の登録簿へ `-1` と `-1.0` を各6回送り、要求ごとのID照合を通さずに製品試験と同じ集計検証を直接実行した。通常ビルドは整数6・浮動小数6で成功。M4は浮動小数6件の1群だけになり、SQL集計だけでも整数群の欠落を検出した。[第30バッチの変異の記録](REVIEW_BATCH30.md)

## 自己検証

2026-11-30、製品用の `TMPDIR` をビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch31-check.tf3fpAZ8/product-tmp` に設定し、Pythonの選択先とZFS上の配置を確認した。ワークスペースのビルド成功、`cargo fmt --check` の出力0バイト、全ターゲットのClippy警告0。監査関連11件が成功した。

製品回帰は16:26:11–16:35:40 UTC、既存207件と新規1件の **208件全件成功**。失敗0・無視0、strace込み経過568.83秒、終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 103件、office-pdf 12件、office-web 11件。全製品試験と、起点・最終製品の綴りおよび固定出力のプローブをそれぞれ `strace -f` で計測し、子プロセスを含む `connect`・`bind` はどちらも各0回だった。

サービス回帰は製品試験・プローブの終了後、16:45:44–16:56:25 UTCに最終製品の `office-mcp` と `office-inspect` で単独実行した。仮想環境のPythonが `tempfile.gettempdir()` で選んだ先は `/tank/userdata/projects/ai-native-office-suite/target/batch31-check.tf3fpAZ8/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**、失敗・エラー・スキップ0。unittest計637.117秒、strace込み経過640.80秒、終了コード0だった。

サービスと子プロセスのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回で、Unixソケット `/var/run/nscd/socket` への接続試行8回はいずれも `ENOENT`。製品・サービスとも外部接続は0回だった。

プラグイン無しの公開ツールは34件。`office-mcp --print-registry` は88,499バイトで、`docs/schemas/mcp-tools.json` および第30バッチのチェッカービルドと全バイト一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。両ビルドに対する初期化・一覧・capabilities・原稿メタデータ3件の6応答も、JSON-RPCの要求ID順に照合して33,478バイトすべてが一致した。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

## 第32バッチの実測

第31バッチの判定記録 `73caffd` と指示書 `89c1b80` を起点に、エージェント・サービス・人間がそれぞれ下表の7入力を送った。各主体はプレビューと実トークン付きの確定を2形式で送る。一方はコンパクトなJSONで確定時の `confirmation_token` が先、もう一方は空白を加え、確定時はタブも含めて `plugin_id` を先に置いた。各要求の直後に監査1行、応答のコードと詳細、IDの型・値・綴り、引数全体のハッシュ、`row_ref` の省略、保存行の全列・型を照合した。[第32バッチ指示書](BATCH32_INSTRUCTIONS.md)・[第31バッチ独立判定](REVIEW_BATCH31.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 送った数値 | 直列化後の `entry -> '$.plugin_id'` | `json_type` | `json_extract` の数値 | 拒否監査 |
|---|---|---|---:|---:|
| `1E0`・`1e0` | `1e+0` | `real` | 1.0 | 24 |
| `1.0` | `1.0` | `real` | 1.0 | 12 |
| `-0` | `-0` | `integer` | 0 | 12 |
| `-0.0` | `-0.0` | `real` | -0.0 | 12 |
| `0.0` | `0.0` | `real` | 0.0 | 12 |
| `1e400` | `1e+400` | `real` | `Inf` | 12 |

浮動小数 `-0.0` の符号はPythonのSQLite取得値でも確認した。数値として比較すると `0.0` と一致し、綴り別集計では別の群になる。

`1E0` と `1e0` のプレビュー計12件は、すべて `{"plugin_id":1e+0}` のSHA-256 `7e40269679cdafe547017b4c0450d0fa20ff7383108305287f9f39e059400789` に一致した。同一トークンを含む確定計12件も、キー整列・空白除去後の引数から再計算した1つのハッシュに一致した。整数の `-0` のプレビューは `4a3881df31322113b3f6d299c64c8e2e53888a6107c9b5624f0db12dc0aec5b9`、`1e400` は `83d4a1f6dfe6a541129231f7a5a38f8094dde75588de783c6b77a490e5ced2b4` だった。後者のハッシュの数値部分はJSON表現の `1e+400` で、`Inf` はSQLiteで数値として取り出した結果である。

84要求のうちエージェント28件・サービス28件は `permission_denied`（`details={}`）、人間28件は `validation_failed`（`details={"reason":"invalid_arguments"}`）。`-0` と `1e400` も全件拒否され、各要求後に保存行は一致した。元の確認トークンで正規解除に成功し、正規プレビュー・確定を含む解除監査は86件、登録1件を含む全監査は87件。全監査本文を検索してトークンの原文は0件だった。

### 綴り別の集計と変異

上の綴り別SQLを第31・32バッチ双方の実stdio試験に組み込んだ。第31バッチの登録簿は7綴り各6件、第32バッチは上表の6綴り計84件だった。第32バッチの登録簿で次のSQLを実行すると、数値条件の72件のうち整数限定は12件となる。この12件の綴りはすべて `-0`。残りは `real` の0.0が24件、1.0が36件だった。

```sql
SELECT COUNT(*) AS numeric_hits,
       COUNT(*) FILTER (WHERE json_type(entry,'$.plugin_id')='integer') AS integer_hits,
       COUNT(*) FILTER (WHERE (entry -> '$.plugin_id')='-0') AS negative_integer_zeros
FROM audit
WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (1,0);
```

整数の負のゼロと巨大な指数について、綴り・型・数値・件数を同じ行で取り出すと、SQLiteでは `-0 | integer | 0 | 12` と `1e+400 | real | Inf | 12` になる。

```sql
SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
       json_extract(entry,'$.plugin_id') AS id_value, COUNT(*)
FROM audit
WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND (entry -> '$.plugin_id') IN ('-0','1e+400')
GROUP BY spelling, id_type, id_value ORDER BY spelling;
```

第31バッチの通常ビルド・変異M5・変異M7を別の登録簿に対して実行した。3バイナリのSHA-256先頭16桁は順に `b1a38a9f69e05b1e`・`538d8fd01515f5bc`・`0babe24e0a6636bd`。通常ビルドでは新規84要求の試験が成功し、M5・M7では要求直後の照合がそれぞれ失敗した。[使用した変異とビルド先](REVIEW_BATCH31.md#検証力変異チェッカーが独自に作成)

集計単独の検証では、各バイナリに第31バッチの7入力を各6回送り、要求ごとのID・綴り・ハッシュ検査を通さずに42件すべてを記録した。その登録簿に実stdio試験と同じ `check_spelling_counts` を直接適用した。数値を `json_extract` で集計した型・値別の件数は3ビルドで一致した。

| ビルド | `entry -> '$.plugin_id'` で変化を検出した群 | 綴り別集計だけの結果 |
|---|---|---|
| 通常 | 7綴り各6件 | 成功 |
| M5（浮動小数の綴りを正規化） | `1e+0`・`0.10e+1` が各6件から0件に減り、`1.0` が6件から18件に増えた | 不一致を検出 |
| M7（浮動小数の負のゼロの符号を除去） | `-0.0` が6件から0件に減り、`0.0` が6件から12件に増えた | 不一致を検出 |

### 第32バッチの自己検証

2026-11-30、ビルド前から製品用 `TMPDIR` を `/tank/userdata/projects/ai-native-office-suite/target/batch32-check.Ji2qrrX7/product-tmp` に設定し、Pythonの選択先とZFS上の配置を確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連12件が全件成功した。

製品回帰は18:05:41–18:13:08 UTC、既存208件＋新規1件の **209件全件成功**。失敗0・無視0、strace込み446.93秒、終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 104件、office-pdf 12件、office-web 11件。製品全件と、変異・監査・固定出力のプローブを `strace -f` で計測し、子プロセスも含め `connect`・`bind` は各0回だった。

製品試験・プローブ・文書のSQL再実行を終え、18:25:44–18:36:12 UTCに最終製品の `office-mcp` と `office-inspect` でサービスを単独実行した。仮想環境のPythonが `tempfile.gettempdir()` で選んだ先は `/tank/userdata/projects/ai-native-office-suite/target/batch32-check.Ji2qrrX7/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**。失敗・エラー・スキップ0、unittest計623.719秒、strace込み627.44秒、終了コード0だった。

サービスと子プロセスのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回。ローカルのUnixソケット `/var/run/nscd/socket` への接続試行8回はいずれも `ENOENT` で、製品・サービスとも外部接続0回だった。

プラグイン無しの公開34ツールを確認した。レジストリは88,499バイトで、スキーマおよび起点製品と全バイト一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。固定3原稿のハッシュは実stdioと `office-inspect` の双方で上の固定原稿表の値に一致した。起点製品と今回の製品に送った実stdioの6応答も、要求ID順で33,478バイトすべて一致した。[固定原稿表](#自己検証)

## 再実行

`/tank` 上のリポジトリルートで、以下をBashスクリプトとして実行する。対話シェルに貼る場合は、例の先頭と末尾の丸括弧を含めてサブシェルで実行する。`set -eo pipefail` による失敗時の終了と `TMPDIR` の設定はそのサブシェル内に適用される。サービスは製品試験・プローブの終了後に、別の専用一時領域で単独実行する。[サービスの試験環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

```sh
(
  set -eo pipefail
  repo_dir=$(pwd -P)
  mkdir -p "$repo_dir/target"
  run_dir=$(mktemp -d "$repo_dir/target/batch32-check.XXXXXXXX")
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
  for name in weekly-report.jmd invoice.jsheet proposal.jslide; do
    target/debug/office-inspect "tests/fixtures/$name"
  done

  python3 -B - "$run_dir" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from plugin_row_stdio import Harness, audit_number_spellings, audit_serialized_numbers
for name, scenario in (("ids", audit_number_spellings), ("serialized-ids", audit_serialized_numbers)):
    root = Path(sys.argv[1]) / name
    root.mkdir()
    h = Harness("target/debug/office-mcp", root)
    with h.stack:
        scenario(h)
PY
  # 上のSQLは第31バッチを ids、第32バッチを serialized-ids として sqlite3 -readonly で実行する。
  echo "$run_dir/ids/.office-plugin-registry.sqlite3"
  echo "$run_dir/serialized-ids/.office-plugin-registry.sqlite3"
  cd "$repo_dir/services/workflow-langgraph"
  export TMPDIR="$run_dir/service-tmp"
  export OFFICE_MCP_BIN="$repo_dir/target/debug/office-mcp"
  export OFFICE_INSPECT_BIN="$repo_dir/target/debug/office-inspect"
  service_python="$repo_dir/target/batch18/venv/bin/python"
  check_tmpdir "$service_python"
  /usr/bin/time -f '%e %x' -o "$run_dir/service.time" \
    strace -f -qq -e trace=connect,bind -o "$run_dir/service.trace" \
    "$service_python" -B -m unittest discover -v -s tests 2>&1 | tee "$run_dir/service.log"
  cat "$run_dir/service.time"
  rg '(connect|bind)\(' "$run_dir/product.trace" "$run_dir/service.trace"
)
```
