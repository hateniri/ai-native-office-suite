# 第31〜40バッチ　解除監査の数値の綴りと引数ハッシュ

解除監査の数値IDと引数のSHA-256には、製品がJSONに**直列化した後の綴り**を使う。指数記号を小文字の `e` に揃え、省略された指数符号を `+` で補うため、`1E0` と `1e0` の記録はどちらも `1e+0` になる。指数部の先頭0は保持される。引数のキーは整列し、キーや区切りの前後の空白を除く。同じトークンを使えば、キー順や空白を変えても両入力のハッシュは一致する。`0.10e1` の記録は `0.10e+1` で、SQLiteで取り出した数値が同じ1.0でも別のハッシュになる。[第32バッチの実測](#第32バッチの実測)・[指数部の先頭0](#指数部の先頭0)・[運用文書](PLUGIN_ROW_AUDIT.md#保存idの扱い)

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

## 第33バッチの実測

第32バッチの判定記録 `8e61980` と指示書 `c99a19d` を起点に、i64の下限・上限の外側と、浮動小数のアンダーフローを検証した。3主体が7入力をプレビューとトークン付き確定で送り、それぞれ引数の空白・キー順を変えた2形式を使った。84要求の内訳は、エージェント・サービス各28件が `permission_denied`（`details={}`）、人間28件が `validation_failed`（`details={"reason":"invalid_arguments"}`）。要求ごとに監査が1行増え、応答コードと詳細、主体、IDの型・綴り、引数全体のSHA-256、`row_ref` の省略、保存行の全列・型が期待どおりだった。元のトークンで正規解除が成功し、解除監査は86件、登録を含む全87件でトークンの原文は0件だった。[指示書](BATCH33_INSTRUCTIONS.md)・[第32バッチ独立判定](REVIEW_BATCH32.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

下表は新しい登録簿の拒否監査を、記録された綴り・JSON型・SQLiteで取り出した型と値で集計した結果である。2^63の比較対象に隣の整数と小数表記を、アンダーフローの比較対象に `0.0` と `0` を使った。各行の綴りは送信したJSONの数値トークンと一致した。数値はSQLite CLIの表示で記した。

| 監査本文の綴り | `json_type` | `typeof(json_extract(...))` | `json_extract` の値 | 件数 |
|---|---|---|---:|---:|
| `-9223372036854775808`（i64最小） | `integer` | `integer` | `-9223372036854775808` | 12 |
| `9223372036854775808`（2^63） | `integer` | `real` | `9.22337203685478e+18` | 12 |
| `9223372036854775809`（2^63＋1） | `integer` | `real` | `9.22337203685478e+18` | 12 |
| `9223372036854775808.0` | `real` | `real` | `9.22337203685478e+18` | 12 |
| `1e-400` | `real` | `real` | `0.0` | 12 |
| `0.0` | `real` | `real` | `0.0` | 12 |
| `0` | `integer` | `integer` | `0` | 12 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
    AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed')
)
SELECT spelling, id_type, typeof(value), value, COUNT(*) FROM ids
GROUP BY spelling, id_type, typeof(value), value ORDER BY spelling;
```

2^63はREALで正確に表せるが、その隣の整数（2^63＋1）も同じREALに丸められる。次のSQLで、数値一致は小数表記を含む36件。JSON整数に限定した24件も比較時のSQL型はすべて `real` だった。2^63の整数の綴りを指定すると、その入力の12件に絞れた。結果の4列は `36 | 24 | 24 | 12` となる。

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT COUNT(*),
       COUNT(*) FILTER (WHERE id_type='integer'),
       COUNT(*) FILTER (WHERE id_type='integer' AND typeof(value)='real'),
       COUNT(*) FILTER (WHERE spelling='9223372036854775808')
FROM ids WHERE value=9223372036854775808;
```

`1e-400` は `json_type='real'` で、`json_extract` はアンダーフローして0.0を返す。`IN (1,0)` に該当した36件は、SQLの実数0.0が24件、整数0が12件。実数の24件を綴りで集計すると `1e-400` と `0.0` が各12件になる。

```sql
SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
       json_extract(entry,'$.plugin_id') AS value, COUNT(*)
FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND json_extract(entry,'$.plugin_id') IN (1,0)
GROUP BY spelling, id_type, value ORDER BY spelling;
```

### serde_jsonの数値判定

`1e400` は有効なJSON数値だが、その大きさは有限の `f64` の範囲を超える。製品と同じserde_json 1.0.154のビルド成果物（`arbitrary_precision` 有効）で、`Value::is_number()` は `true`、直列化結果は `1e+400`。一方、`is_f64()`・`is_i64()`・`is_u64()` はすべて `false`、`as_f64()` は `None` だった。`1e-400` では `is_f64()` が `true`、`as_f64()` は `Some(0.0)` となった。2^63では `is_u64()` が真、i64最小では `is_i64()` が真だった。[依存バージョン](../Cargo.lock)・[機能設定](../crates/office-core/Cargo.toml)

現行の監査は取り出したJSON値を保って直列化するため、`1e+400` という綴りと、その綴りで計算した引数ハッシュが残る。今後 `plugin_id` 等に `is_f64()` や `as_f64()` による分岐を加える場合は、この数値が `false`／`None` 側に入ることを考慮する。`is_f64()` の成立を条件に非有限値を変換する変異は、この入力に対して等価となる。[監査の実装](../crates/office-mcp/src/plugins/store.rs)・[第32バッチの変異M10・M10b・M10c](REVIEW_BATCH32.md#検証力変異チェッカーが独自に作成)

```rust
let id: serde_json::Value = serde_json::from_str("1e400").unwrap();
assert!(id.is_number());
assert_eq!(id.to_string(), "1e+400");
assert_eq!((id.is_f64(), id.is_i64(), id.is_u64(), id.as_f64()),
           (false, false, false, None));
```

第32バッチの別々のビルド先にある通常製品・M10・M10b・M10cをSHA-256で識別して再測定した（先頭16桁は順に `57073e46f1e94c33`、`c4c5987ffc490d14`、`e9f5286a4a605d43`、`1474c0c7e7711d2e`）。`1e400` に対して通常製品・M10・M10bはそれぞれ12要求の監査照合に成功した。数値の3述語がすべて偽のときに `null` へ変換するM10cでは、最初の要求で監査の `plugin_id` が `null` になり、要求ごとの照合が変化を検出した。

第34バッチでは、ロック済みの製品ビルドから `arbitrary_precision` 有効のserde_json 1.0.154を使って次の4入力を測定した。すべて `Value::is_number()` は真で、`to_string()` は入力欄の綴りを返した。[依存バージョン](../Cargo.lock)・[数値IDの監査](PLUGIN_ROW_AUDIT.md#保存idの扱い)

| 入力 | `is_f64()` | `is_i64()` | `is_u64()` | `as_f64()` |
|---|---|---|---|---|
| `-9223372036854775809`（i64最小−1） | false | false | false | `Some(-9.223372036854776e18)` |
| `18446744073709551615`（u64最大） | false | false | true | `Some(1.8446744073709552e19)` |
| `18446744073709551616`（2^64） | false | false | false | `Some(1.8446744073709552e19)` |
| `1e+400` | false | false | false | `None` |

i64最小−1と2^64も3述語すべてが偽になる。この2整数は有限の `f64` に変換でき、`as_f64()` が返す値はそれぞれ−2^63と2^64である。`1e+400` は有限の範囲を超えるため `None` になる。丸めた数値から監査本文の整数の綴りを復元することはできない。

### 第33バッチの自己検証

2026-11-30、製品用 `TMPDIR` はビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch33-check.48SkbVgN/product-tmp` に設定し、Pythonの選択先とZFS上の配置を確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験13件が全件成功した。

製品回帰は19:45:41–19:56:51 UTC、既存209件と新規1件の **210件全件成功**。失敗0・無視0、strace込み670.12秒、終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 105件、office-pdf 12件、office-web 11件。製品全件と、数値判定・監査・変異・固定出力のプローブをそれぞれ `strace -f` で計測し、子プロセスも含め `connect`・`bind` は各0回だった。

製品試験・プローブ・文書のSQL再実行の終了後、20:05:41–20:15:45 UTCに最終製品の `office-mcp` と `office-inspect` でサービスを単独実行した。仮想環境のPythonが `tempfile.gettempdir()` で選んだ先は `/tank/userdata/projects/ai-native-office-suite/target/batch33-check.48SkbVgN/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**。失敗・エラー・スキップ0、unittest計600.159秒、strace込み604.43秒、終了コード0だった。

サービスと子プロセスのIP接続22回はすべて `127.0.0.1` 宛て。`bind` は `127.0.0.1` に4回、`::1` に18回。ローカルのUnixソケット `/var/run/nscd/socket` への接続試行8回はいずれも `ENOENT` で、製品・サービスとも外部接続0回だった。

起点製品と今回の製品の双方で、新規84要求と型・綴り別集計が一致した。プラグイン無しの公開ツールは34件。レジストリはスキーマおよび起点製品と88,499バイト全バイト一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。実stdioと `office-inspect` の固定3原稿のハッシュは固定原稿表の値に一致し、起点・今回の実stdio 6応答も要求ID順で33,478バイトすべて一致した。[固定原稿表](#自己検証)

## 第34バッチの実測

第33バッチの判定記録 `aad5cb4` を起点に、指示書 `e06e5c8` を単独でpushした後、範囲外整数の試験を追加した。エージェント・サービス・人間が下表の3入力をプレビューとトークン付き確定で送り、各要求にコンパクトな形式と空白・キー順を変えた形式を使った。36要求のうち、エージェント・サービス各12件は `permission_denied`（`details={}`）、人間12件は `validation_failed`（`details={"reason":"invalid_arguments"}`）だった。[指示書](BATCH34_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

要求ごとに監査が1行増え、応答コードと詳細、主体、IDの型・綴り、引数全体のSHA-256、`row_ref` の省略を照合した。保存行の全列・型は各要求の前後で一致した。元のトークンで正規解除が成功し、解除監査38件、登録を含む全39件でトークンの原文は0件だった。

| 送信・監査本文の綴り | `json_type` | `typeof(json_extract(...))` | SQLiteの値（有効数字17桁） | 件数 |
|---|---|---|---:|---:|
| `-9223372036854775809` | `integer` | `real` | `-9.2233720368547758e+18` | 12 |
| `18446744073709551615` | `integer` | `real` | `1.8446744073709552e+19` | 12 |
| `18446744073709551616` | `integer` | `real` | `1.8446744073709552e+19` | 12 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
    AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed')
)
SELECT spelling, id_type, typeof(value), printf('%!.17g',value), COUNT(*)
FROM ids GROUP BY spelling, id_type, typeof(value), value ORDER BY spelling;
```

SQLite 3.46.1ではu64最大が2^64と同じREALに丸められた。次の検索はJSON整数に限定しても24件に一致する。そのうち、u64最大の綴りが12件、2^64の綴りが12件だった。数値条件の右辺を `18446744073709551615` に変えても、結果は同じ `24 | 12 | 12` だった。[運用上の検索条件](PLUGIN_ROW_AUDIT.md#保存idの扱い)

```sql
SELECT COUNT(*),
       COUNT(*) FILTER (WHERE (entry -> '$.plugin_id')='18446744073709551615'),
       COUNT(*) FILTER (WHERE (entry -> '$.plugin_id')='18446744073709551616')
FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
  AND json_type(entry,'$.plugin_id')='integer' AND json_extract(entry,'$.plugin_id')=18446744073709551616;
```

### stdinを閉じるタイミング

固定3原稿の比較には、初期化、ツール一覧、capabilities、原稿メタデータ3件の計6要求と `notifications/initialized` 通知を使う。まとめて書いた直後にstdinを閉じると、起点製品でも一部の応答だけを返して終了コード0となる場合がある。第33バッチ判定の比較6回では `initialize` だけが起点版で2回、当時の最終版で1回だった。第34バッチ判定では起点版でID 1〜3の3応答、当時の最終版でID 1〜4の4応答で終わった試行も観測された。発生頻度は合否条件にしない。[第33バッチ判定の留意2](REVIEW_BATCH33.md#指摘留意判定を変えないもの)・[第34バッチ判定の留意1](REVIEW_BATCH34.md#指摘留意判定を変えないもの)

比較手順では初期化の応答を待ってから通知と残り5要求を送り、期待した要求IDをすべて受け取ってからstdinを閉じる。並行応答は要求ID順に並べ、各行の改行を含む生バイトを比較する。製品試験の `Client` とサービスの `Office` は、各要求を送った後もstdinを開いたまま対応する応答を読み、セッション終了時に閉じる。このため両者は即時終了の影響を受けない。[比較スクリプト](../crates/office-mcp/tests/compare_stdio.py)・[製品試験](../crates/office-mcp/tests/stdio.py)・[サービスのクライアント](../services/workflow-langgraph/workflow_service/mcp.py)

`git archive aad5cb4` から再ビルドした起点製品（バイナリのSHA-256先頭16桁 `08ff944aee09410a`）で、即時EOFを直列に30回試すと全回で6応答がそろった。独立したワークスペースを最大4個並行させると、24回中4回は `initialize` だけ、20回は6応答だった。同じ試行で製品を1 CPUに固定すると24回中22回が `initialize` だけだった。全試行の終了コードは0。今回の製品（`220a39dea8532533`）でも直列30回中1回が `initialize` だけだった。各回のスケジューリングで結果が変わるため、発生頻度は合否条件に使っていない。

応答を待つ比較を再ビルドした起点製品と今回の製品で3回実行すると、毎回6応答が33,478バイト全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。第33バッチのビルド（`db36b85b2119272f`、`44efa97` から `aad5cb4` までの差分は判定文書のみ）との比較6回も同じ結果だった。

### 第34バッチの自己検証

製品用 `TMPDIR` はビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch34-check.yAxfDc6M/product-tmp`（ZFS）に設定し、Pythonの選択先を確認した。ビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験14件が成功した。製品回帰は21:35:48–21:43:28 UTC、既存210件＋新規1件の **211件全件成功**。失敗0・無視0、strace込み460.03秒、終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 106件、office-pdf 12件、office-web 11件だった。

起点・今回ともプラグイン無しで公開34ツール。レジストリはスキーマおよび起点と88,499バイト全バイト一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。固定3原稿のハッシュは実stdioの `file_read_meta` と `office-inspect` の両方で従来値に一致した。文書の手順で第31〜34バッチの4登録簿を新しく作り、SQL全9本の出力が記載値と一致することを確かめた。[固定原稿表](#自己検証)

子プロセスを含む製品全件の `connect`・`bind` は各0回。数値判定・実stdio比較・即時EOFのプローブでも各0回だった。文書のSQL再実行で観測した18回の接続試行はすべてローカルのUnixソケット `/var/run/nscd/socket` 宛てで、いずれも `ENOENT`。外部接続は0回だった。

2026-11-30、製品試験・プローブ・文書の再実行が終わった後、22:25:43–22:37:33 UTCに最終製品でサービス回帰を単独実行した。仮想環境のPythonが選んだ一時領域は `/tank/userdata/projects/ai-native-office-suite/target/batch34-check.yAxfDc6M/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**。失敗・エラー・スキップ0、unittest計700.627秒、strace込み709.90秒、終了コード0だった。子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛て。待ち受けは `127.0.0.1` が4回、`::1` が18回で、Unixソケット `/var/run/nscd/socket` への8回の試行は `ENOENT`。サービスの外部接続は0回だった。

## 第35バッチの実測

起点 `71d1256` から指示書 `5ccf970` を単独でpushし、リモート一致を確認してから、2つの実stdio試験を追加した。各数値をエージェント・サービス・人間がプレビューとトークン付き確定で送り、引数はコンパクトなJSONと空白・キー順を変えた形式の2通りを使った。各綴り12要求で、エージェント・サービス各4件は `permission_denied`（`details={}`）、人間4件は `validation_failed`（`details={"reason":"invalid_arguments"}`）だった。[指示書](BATCH35_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

要求ごとに監査が1行増え、主体・応答コード・詳細、監査IDの型と綴り、引数ハッシュ、`row_ref` の省略を照合した。保存行は全列の値と型が一致し、最後に元のトークンで正規解除できた。下限側の登録簿は拒否36件・全監査39件、上限側は拒否60件・全監査63件で、それぞれ全監査に確認トークンの原文は0件だった。起点製品でも同じ96要求と検索結果を確認した。

### i64最小付近の整数

SQLite 3.46.1で、右辺にi64最小の整数リテラル `-9223372036854775808` を指定した。JSON整数に限定した検索に次の3群、計36件が一致した。最小値そのものはSQLの整数で正確に表せる。その外側の2整数は `json_extract` がともに実数の −2^63 を返すため、同じ数値条件に入る。

| 監査に残った綴り | `json_type` | `typeof(json_extract(...))` | 一致件数 |
|---|---|---|---:|
| `-9223372036854775808` | `integer` | `integer` | 12 |
| `-9223372036854775809` | `integer` | `real` | 12 |
| `-9223372036854775810` | `integer` | `real` | 12 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*) FROM ids
WHERE id_type='integer' AND value=-9223372036854775808
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

この `WHERE` に `AND spelling='-9223372036854775809'` を加えると、最小値より1小さい入力の12件だけになる。最小値そのもの、または2小さい値を綴りで指定しても、それぞれの12件を取り出せた。[運用時の検索条件](PLUGIN_ROW_AUDIT.md#保存idの扱い)

### 2の64乗付近の実数

右辺 `18446744073709551616`（2^64）の数値検索は60件に一致した。全件でSQLの型は `real`、取り出した値は `1.8446744073709552e19`。JSONの型に `integer` を指定すると整数2群の24件に絞られ、実数3群は各0件だった。

| 送信値 | 監査上の綴り | `json_type` | 数値一致 | うちJSON整数 |
|---|---|---|---:|---:|
| `18446744073709551615` | `18446744073709551615` | `integer` | 12 | 12 |
| `18446744073709551616` | `18446744073709551616` | `integer` | 12 | 12 |
| `18446744073709551615.0` | `18446744073709551615.0` | `real` | 12 | 0 |
| `18446744073709551615e0` | `18446744073709551615e+0` | `real` | 12 | 0 |
| `1.8446744073709552e19` | `1.8446744073709552e+19` | `real` | 12 | 0 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), printf('%!.17g',value), COUNT(*),
       COUNT(*) FILTER (WHERE id_type='integer') FROM ids
WHERE value=18446744073709551616
GROUP BY spelling, id_type, typeof(value), value ORDER BY spelling;
```

監査の綴りを文字列で指定する検索では、実数の3群も各12件に分かれた。たとえば `AND spelling='18446744073709551615e+0'` を加えると、指数部を `e0` として送った群が得られる。送信した指数の正符号は直列化時に補われる。[綴りで検索する際の注意](PLUGIN_ROW_AUDIT.md#保存idの扱い)

### 即時EOFの応答数

起点と今回の製品に対し、固定3原稿を置いた新しいワークスペースごとに6要求と初期化済み通知をまとめて送り、すぐstdinを閉じた。直列は各30セッション、並行は各4セッション×6組。受信した要求IDと終了コードを記録する観測用スクリプトは、全応答を待つ比較と同じ要求・JSON符号化を使う。[観測スクリプト](../crates/office-mcp/tests/observe_stdio_eof.py)・[全応答を待つ比較](../crates/office-mcp/tests/compare_stdio.py)

表の各列は、指定の応答数で終了したセッション数である。起点は `git archive 71d1256` から再ビルドした製品（SHA-256先頭16桁 `074126d4dcf49b28`）、今回の製品は `220a39dea8532533`。全108セッションの終了コードは0だった。

| 製品 | 条件 | 0応答 | 1応答 | 2応答 | 3応答 | 4応答 | 5応答 | 6応答 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 起点 | 直列30回 | 0 | 0 | 0 | 0 | 0 | 1 | 29 |
| 起点 | 4並行×6組 | 0 | 15 | 0 | 0 | 0 | 0 | 9 |
| 今回 | 直列30回 | 0 | 0 | 0 | 0 | 0 | 0 | 30 |
| 今回 | 4並行×6組 | 0 | 0 | 0 | 0 | 0 | 0 | 24 |

第35バッチの両製品は同じ製品コードを使っている。今回の54回すべてで6応答がそろった分布と起点の分布の違いは、共有マシンの負荷とスケジューリングによる揺らぎである。独立判定で製品回帰と並行して同じ観測を行うと、今回の製品でも並行24回中16回は `initialize` のみ、1回はID 1・2・3・6の4応答で正常終了した。[第35バッチ判定の留意1](REVIEW_BATCH35.md#指摘留意判定を変えないもの)

起点の5応答の要求IDは `1, 2, 3, 5, 6` で、ID 4だけが欠けた。1応答の15回はいずれもID 1（`initialize`）だった。即時EOFで返る件数もIDの組み合わせも試行ごとに変わり得る。頻度は合否条件に使わず、起点との比較では6個すべての要求IDがそろうまでstdinを閉じない。[第34バッチ判定の3応答・4応答の観測](REVIEW_BATCH34.md#指摘留意判定を変えないもの)

### 第35バッチの自己検証

2026-11-30、製品用 `TMPDIR` はビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch35-check.hIo09htQ/product-tmp`（ZFS）に設定し、Pythonの選択先を確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験16件が全件成功した。製品回帰は23:46:52–23:53:43 UTC、既存211件＋新規2件の **213件全件成功**。失敗0・無視0、strace込み410.27秒、終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 108件、office-pdf 12件、office-web 11件だった。

起点と今回の製品はともにプラグイン無しで公開34ツール。レジストリは両製品とスキーマで88,499バイトすべて一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。実stdioの `file_read_meta` と `office-inspect` は固定3原稿の従来のハッシュに一致した。全応答を待つ比較を3回実行し、毎回、要求ID順の6応答が33,478バイト全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。[固定原稿表](#自己検証)

文書の手順から第31〜35バッチの6登録簿を新しく作り、SQL全11本を再実行した。第35バッチの2本は、それぞれの綴りを `WHERE` に加えると表の該当行だけが得られた。製品全件・監査関連16件・起点比較・即時EOF観測の `connect` と `bind` は子プロセスを含め各0回。文書の再実行での接続試行38回はローカルのUnixソケット `/var/run/nscd/socket` 宛てで、外部接続は0回だった。

2026-12-01、製品試験・プローブ・文書の再実行を終え、00:15:54–00:27:58 UTCにサービスを最終製品で単独実行した。仮想環境のPythonが選んだ一時領域は `/tank/userdata/projects/ai-native-office-suite/target/batch35-check.hIo09htQ/service-tmp`（ZFS）。複合15件・障害回復6件・通常ワークフロー18件の **39件全件成功**。失敗・エラー・スキップ0、unittest計719.876秒、strace込み723.69秒、終了コード0だった。子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛て。待ち受けは `127.0.0.1` が4回、`::1` が18回、Unixソケット `/var/run/nscd/socket` への接続試行は8回で、サービスの外部接続は0回だった。

## 第36バッチの実測

起点 `28251ce` と今回の製品に対し、i64最大付近と −2^64 付近を別々の登録簿で検証した。各登録簿で4通りの数値をエージェント・サービス・人間がそれぞれプレビューと確認トークン付き確定で送った。空白・キー順を変えた2形式を使い、1綴りあたり12要求とした。各主体16要求のうち、エージェント・サービスの応答は `permission_denied`、人間の応答は `validation_failed`（`invalid_arguments`）だった。[指示書](BATCH36_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

各要求に対応する監査1行で、主体・結果・IDのJSON型と綴り・引数ハッシュ・`row_ref` の省略を照合した。拒否の前後で保存行の値と型が一致し、元の確認トークンで正規解除に成功した。各登録簿の監査は登録1件・正規解除のプレビューと確定各1件・拒否48件の計51件で、確認トークンの原文は0件だった。

### i64最大付近の整数

SQLite 3.46.1 の `json_extract` で `= 9223372036854775808`（2^63）を検索すると36件だった。JSON整数に限定しても、`9223372036854775808` と `9223372036854775809` が同じSQLの実数 2^63 となり、計24件に一致する。これは第33バッチと同じ結果である。対照として加えたi64最大値はSQLの整数で正確に保持され、最大値そのものを指定したときだけ12件に一致した。[第33バッチの実測](#第33バッチの実測)

| 監査に保存された綴り | JSON型 | 抽出後のSQL型 | 2^63に一致 | うちJSON整数 | i64最大値に一致 |
|---|---|---|---:|---:|---:|
| `9223372036854775807` | integer | integer | 0 | 0 | 12 |
| `9223372036854775808` | integer | real | 12 | 12 | 0 |
| `9223372036854775808.0` | real | real | 12 | 0 | 0 |
| `9223372036854775809` | integer | real | 12 | 12 | 0 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*) FILTER (WHERE value=9223372036854775808),
       COUNT(*) FILTER (WHERE value=9223372036854775808 AND id_type='integer'),
       COUNT(*) FILTER (WHERE value=9223372036854775807) FROM ids
WHERE id_type IN ('integer','real')
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

### マイナス2の64乗付近の数値

数値条件 `= -18446744073709551616` には整数2群と実数2群の計48件が一致した。抽出後のSQL値はすべて同じ実数 −2^64 だった。第35バッチの正側と同じく、JSON整数に限定すると実数群を除いた24件が残り、さらに保存された綴りを指定すると各12件に分かれる。指数表記の入力 `-1.8446744073709552e19` は監査で正の指数符号が補われる。[正側の2^64の実測](#2の64乗付近の実数)

| 監査に保存された綴り | JSON型 | 抽出後のSQL型 | −2^64に一致 | うちJSON整数 |
|---|---|---|---:|---:|
| `-1.8446744073709552e+19` | real | real | 12 | 0 |
| `-18446744073709551615` | integer | real | 12 | 12 |
| `-18446744073709551616` | integer | real | 12 | 12 |
| `-18446744073709551616.0` | real | real | 12 | 0 |

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), printf('%!.17g',value), COUNT(*),
       COUNT(*) FILTER (WHERE id_type='integer') FROM ids
WHERE value=-18446744073709551616
GROUP BY spelling, id_type, typeof(value), value ORDER BY spelling;
```

両方のSQLで `WHERE` に `AND spelling='…'` を追加すると、その綴りの1行だけを取り出せる。たとえば上限側の `'9223372036854775809'`、負側の `'-1.8446744073709552e+19'` はそれぞれ12件だった。[運用時の検索条件](PLUGIN_ROW_AUDIT.md#保存idの扱い)

### 第36バッチの自己検証

2026-12-01、製品用の一時領域をビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch36-check.jACK13np/product-tmp`（ZFS）に設定し、Pythonが同じ場所を選んだことを確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験18件が成功した。製品全件は seccomp 有効（01:47:19–01:55:28 UTC、488.81秒）と無効（01:55:28–02:06:30 UTC、662.06秒）の2回とも **215件成功・失敗0・無視0**。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 110件、office-pdf 12件、office-web 11件だった。

製品全件の `connect`・`bind` は子プロセスを含め両計測とも各0回だった。名前なしの `<detached ...>` は両方0行。seccomp 無しのログには `???( <unfinished ...>` が1行あり、同じPIDは直後に `SIGKILL` で終了した。この行も名前なしとして別に数えた。第35バッチの独立判定では seccomp 有効時に名前なしの `<detached ...>` が3行あり、無効時の再計測でも通信0回だった。[第35バッチ判定の留意2](REVIEW_BATCH35.md#指摘留意判定を変えないもの)

再ビルドした起点 `28251ce` と今回の製品は、プラグイン無しで公開34ツール、レジストリはスキーマと両製品で88,499バイト全バイト一致（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。固定3原稿は実stdioと `office-inspect` の双方で従来のハッシュに一致した。要求IDがすべてそろうまでstdinを開く比較を3回行い、各回とも6応答・33,478バイトが全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。[固定原稿表](#自己検証)

即時EOFの観測では、直列30回のうち起点は全回で6応答、今回は2回がID 1（`initialize`）だけだった。4並行×6組では両製品とも4回がID 1だけで、残る各20回は6応答だった。全108セッションの終了コードは0。第35バッチの分布と同様、合否は応答を待つ手順で確認した。[即時EOFの分布表と高負荷での観測](#即時eofの応答数)

再実行手順から8個の登録簿を作り直し、本文のSQL全13本の出力を照合した。第35・36バッチの4本は各綴りを指定して該当の1行だけになることも確認した。監査関連試験・起点との比較・即時EOF観測の `connect` と `bind` は各0回。文書の再実行ではローカルのUnixソケット `/var/run/nscd/socket` への接続試行が58回あり、外部接続は0回だった。

製品・プローブ・SQL再実行の終了後、02:15:45–02:26:29 UTCにサービス回帰を単独実行し、**39件全件成功**（複合15件・障害回復6件・通常ワークフロー18件）、失敗・エラー・スキップ0だった。使用した `target/batch18/venv/bin/python` の `tempfile.gettempdir()` は `/tank/userdata/projects/ai-native-office-suite/target/batch36-check.jACK13np/service-tmp`（ZFS）。unittest計639.653秒、seccomp 無しのstrace込み643.67秒、終了コード0。子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛て。待ち受けは `127.0.0.1` が4回、`::1` が18回で、Unixソケット `/var/run/nscd/socket` への接続試行が8回。外部接続は0回だった。

## 第37バッチの実測

i64の最大値と最小値を小数表記・指数表記で `plugin_id` に指定し、境界ごとに別の登録簿で整数表記と比較した。各綴りをエージェント・サービス・人間がプレビューとトークン付き確定で送り、空白・キー順を変えた2形式を使った。各綴り12件のうち、エージェント・サービスは各4件が `permission_denied`、人間は4件が `validation_failed`（`invalid_arguments`）だった。[指示書](BATCH37_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

起点 `c1c7b33` を再ビルドし、今回の製品と同じ入力で照合した。両製品とも最大側は48要求・全監査51行、最小側は60要求・全監査63行。拒否ごとに応答・監査1行・主体・IDの綴りと型・引数ハッシュ・保存行を照合した。各登録簿で元のトークンによる正規解除が成功し、全監査にトークンの原文は0件だった。

### i64最大値の実数綴り

`9223372036854775807.0` と `9.223372036854775807e+18` は、監査本文では送信した綴りのまま別々のJSON実数として残る。SQLite 3.46.1 の `json_extract` はどちらも実数の 2^63 に丸める。この2群は整数のi64最大値を指定した数値検索では各0件、2^63の検索では各12件になる。後者にJSON整数条件を加えると両方とも0件になる。[第36バッチの整数との比較](#i64最大付近の整数)

| 監査に保存された綴り | JSON型 | 抽出後のSQL型 | i64最大値に一致 | 2^63に一致 | 2^63に一致するJSON整数 |
|---|---|---|---:|---:|---:|
| `9.223372036854775807e+18` | real | real | 0 | 12 | 0 |
| `9223372036854775807` | integer | integer | 12 | 0 | 0 |
| `9223372036854775807.0` | real | real | 0 | 12 | 0 |
| `9223372036854775808` | integer | real | 0 | 12 | 12 |

次のSQLを `i64-max-real` の登録簿で実行する。最大値そのものに一致する12件はすべて整数表記。2^63の数値条件は実数2群と整数1群の計36件を拾う。最大値を実数で送った要求を特定するには、たとえば `WHERE` に `AND spelling='9223372036854775807.0'` を加える。指数表記を指定しても、その綴りの12件を個別に取り出せる。

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*) FILTER (WHERE value=9223372036854775807),
       COUNT(*) FILTER (WHERE value=9223372036854775808),
       COUNT(*) FILTER (WHERE value=9223372036854775808 AND id_type='integer') FROM ids
WHERE id_type IN ('integer','real')
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

### i64最小値の実数綴り

i64最小値 −2^63 はSQLの実数でも正確に表せる。`-9223372036854775808.0` と `-9.223372036854775808e+18` は監査上のJSON型と抽出後のSQL型がどちらも `real` で、最小値の数値条件に各12件一致した。整数限定では両実数群が外れ、第35バッチで確認した3つの整数表記が各12件、計36件残った。[第35バッチの最小付近の整数](#i64最小付近の整数)

| 監査に保存された綴り | JSON型 | 抽出後のSQL型 | i64最小値に一致 | うちJSON整数 |
|---|---|---|---:|---:|
| `-9.223372036854775808e+18` | real | real | 12 | 0 |
| `-9223372036854775808` | integer | integer | 12 | 12 |
| `-9223372036854775808.0` | real | real | 12 | 0 |
| `-9223372036854775809` | integer | real | 12 | 12 |
| `-9223372036854775810` | integer | real | 12 | 12 |

次のSQLを `i64-min-real` の登録簿で実行する。数値条件に一致する全60件から指数表記の12件を取り出すには、`WHERE` に `AND spelling='-9.223372036854775808e+18'` を加える。小数表記を指定した場合も該当する12件だけになる。[運用時の検索条件](PLUGIN_ROW_AUDIT.md#保存idの扱い)

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*), COUNT(*) FILTER (WHERE id_type='integer')
FROM ids WHERE value=-9223372036854775808
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

### 第37バッチの自己検証

2026-12-01、製品用 `TMPDIR` をビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch37-check.UDT0Mjl7/product-tmp`（ZFS）に設定し、Pythonの選択先を確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験20件が成功した。製品回帰は seccomp 有効（03:47:56–03:58:42 UTC、645.36秒）と無効（03:58:42–04:07:30 UTC、527.99秒）の2回とも **217件全件成功**、失敗0・無視0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 112件、office-pdf 12件、office-web 11件だった。

製品回帰2回と監査関連試験・起点比較・即時EOF観測は、子プロセスを含む `connect`・`bind` と名前なし行がすべて0回だった。同じ `awk` を第36バッチの独立判定の保存ログにも適用した。seccomp 有効時の `<detached ...>` 2行と `<unfinished ...>` 1行は合計 `unnamed=3`、無効時は `unnamed=0`、`connect`・`bind` は両方とも各0回だった。[再実行手順](#再実行)

起点と今回の製品で公開34ツール（プラグイン無し）、レジストリは両製品とスキーマで88,499バイト全バイト一致（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。固定3原稿は実stdioの `file_read_meta` と `office-inspect` の双方で従来のハッシュに一致した。全要求IDの応答を受け取ってからstdinを閉じる比較を3回行い、毎回6応答・33,478バイトが全バイト一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。[固定原稿のハッシュ](#自己検証)・[stdioの比較手順](#stdinを閉じるタイミング)

再実行手順で10個の登録簿を作り直し、本文のSQL全15本の出力を照合した。今回の2本は `WHERE` に各綴りを指定した場合も表の該当行だけになった。文書の再実行で記録した接続試行80回はすべてローカルのUnixソケット `/var/run/nscd/socket` 宛てで、外部接続は0回だった。

製品試験・プローブ・文書の再実行を終え、04:15:48–04:27:11 UTCにサービス回帰を単独実行した。`target/batch18/venv/bin/python` の `tempfile.gettempdir()` は `/tank/userdata/projects/ai-native-office-suite/target/batch37-check.UDT0Mjl7/service-tmp`（ZFS）。**39件全件成功**（複合15件・障害回復6件・通常ワークフロー18件）、失敗・エラー・スキップ0。unittest計673.868秒、seccomp 無しのstrace込み682.87秒、終了コード0だった。子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛てで、待ち受けは `127.0.0.1` が4回、`::1` が18回。Unixソケット `/var/run/nscd/socket` への接続試行が8回あり、外部接続は0回だった。

## 第38バッチの実測

i64の境界近傍の丸めと指数表記の正規化を、別々の登録簿で検証した。各入力をエージェント・サービス・人間がプレビューとトークン付き確定で送り、引数には空白・キー順の異なる2形式を使った。各入力12要求のうち、エージェント・サービスは各4件が `permission_denied`、人間は4件が `validation_failed`（`invalid_arguments`）だった。[指示書](BATCH38_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

起点 `5b99c9d` から再ビルドした製品と今回の製品で、各要求につき監査1行、主体・結果・IDの綴り・引数ハッシュ・保存行を照合した。境界近傍は7入力84要求・全監査87行、指数表記は8入力96要求・全監査99行。各登録簿で元の確認トークンによる正規解除が成功し、全監査にトークン原文は0件だった。

### i64境界近傍の小数表記

SQLite 3.46.1 の `json_extract` は、`9223372036854775806.0`（i64最大値−1）を実数の 2^63 に、`-9223372036854775807.0`（i64最小値＋1）を実数の −2^63 に丸めた。監査本文には元の数字列と小数点が残る。対照の `9223372036854774784.0` は 2^63−1024 を実数で正確に表し、その値にだけ一致した。実数の3入力はすべて `json_type='integer'` の集計から外れた。[境界値そのものの実測](#第37バッチの実測)

| 保存された綴り | JSON型 | 抽出後のSQL型 | = i64最大値 | = 2^63 | = −2^63 | = 2^63−1024 | JSON整数の件数 |
|---|---|---|---:|---:|---:|---:|---:|
| `-9223372036854775807.0` | real | real | 0 | 0 | 12 | 0 | 0 |
| `-9223372036854775808` | integer | integer | 0 | 0 | 12 | 0 | 12 |
| `-9223372036854775808.0` | real | real | 0 | 0 | 12 | 0 | 0 |
| `9223372036854774784.0` | real | real | 0 | 0 | 0 | 12 | 0 |
| `9223372036854775806.0` | real | real | 0 | 12 | 0 | 0 | 0 |
| `9223372036854775807` | integer | integer | 12 | 0 | 0 | 0 | 12 |
| `9223372036854775807.0` | real | real | 0 | 12 | 0 | 0 | 0 |

次のSQLを `near-i64` の登録簿で実行する。数値条件で同じ列に数えられる入力も、`WHERE` に `AND spelling='9223372036854775806.0'` のように綴りを指定すると、その綴りの12件に分けられる。

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*) FILTER (WHERE value=9223372036854775807),
       COUNT(*) FILTER (WHERE value=9223372036854775808), COUNT(*) FILTER (WHERE value=-9223372036854775808),
       COUNT(*) FILTER (WHERE value=9223372036854774784), COUNT(*) FILTER (WHERE id_type='integer')
FROM ids WHERE id_type IN ('integer','real')
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

### 境界での指数表記の正規化

監査への直列化で指数記号 `E` は `e` に変わり、指数の符号を省いた `E18`・`e0` には `+` が付く。仮数が負の場合にも同じ規則が働く。各行で左の入力を12回、右の正規形も12回送った。監査に保存されたのは右の綴りで、完全一致検索は左が0件、右が24件だった。保存後は同じ群の24件から元の表記だけを識別できない。4群はすべてJSON・SQLともに `real` で、数値比較では正側が 2^63、負側が −2^63 に各48件一致した。[第32バッチの正規化の実測](#第32バッチの実測)

| 非正規形で送った綴り | 監査の綴り（正規形でも送信） | 左の綴りで検索 | 右の綴りで検索 |
|---|---|---:|---:|
| `-9.223372036854775808E+18` | `-9.223372036854775808e+18` | 0 | 24 |
| `-9223372036854775808e0` | `-9223372036854775808e+0` | 0 | 24 |
| `9.223372036854775807E18` | `9.223372036854775807e+18` | 0 | 24 |
| `9223372036854775807e0` | `9223372036854775807e+0` | 0 | 24 |

次のSQLを `i64-exponents` の登録簿で実行すると、送信時の非正規形と保存された綴りの検索件数を同じ行で照合できる。[運用時の検索条件](PLUGIN_ROW_AUDIT.md#保存idの扱い)

```sql
WITH forms(sent, stored) AS (VALUES
  ('9.223372036854775807E18', '9.223372036854775807e+18'),
  ('9223372036854775807e0', '9223372036854775807e+0'),
  ('-9.223372036854775808E+18', '-9.223372036854775808e+18'),
  ('-9223372036854775808e0', '-9223372036854775808e+0')
), ids AS (
  SELECT entry -> '$.plugin_id' AS spelling FROM audit
  WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT sent, stored, (SELECT COUNT(*) FROM ids WHERE spelling=forms.sent) AS sent_hits,
       (SELECT COUNT(*) FROM ids WHERE spelling=forms.stored) AS stored_hits
FROM forms ORDER BY sent;
```

### 第38バッチの自己検証

製品のビルド前から `TMPDIR` を `/tank/userdata/projects/ai-native-office-suite/target/batch38-check.VBhVnLKv/product-tmp`（ZFS）に設定し、Pythonの選択先と一致することを確認した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。監査関連の実stdio試験22件が成功した。

初回に停止したワークフローの締切試験は、同じ2秒の条件で単独再実行して成功した。製品全件の再実行は `RUST_TEST_THREADS=2` で行い、子プロセスまで追跡した。経過はstrace込みの秒数である。[初回に停止した2本の切り分け](../WORKLOG.md#初回に停止した2本の切り分け)

| 製品全件の計測 | 開始–終了（UTC） | 経過（秒） | 成功 | 失敗 | 無視 | `connect` | `bind` | 名前なし行 |
|---|---|---:|---:|---:|---:|---:|---:|---|
| seccomp有効 | 09:41:50–10:28:06 | 2,775.32 | 219 | 0 | 0 | 0 | 0 | 1（`<detached ...>`） |
| seccomp無効 | 10:28:06–11:40:00 | 4,314.54 | 219 | 0 | 0 | 0 | 0 | 0 |

両回とも終了コード0。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 114件、office-pdf 12件、office-web 11件で、初回に停止したワークフロー試験も両回で成功した。

再実行手順から新規2個を含む12個の登録簿を作り直し、本文のSQL全17本で表どおりの出力を確認した。綴りで集計するSQL 7本（第35〜38バッチ）では表の各綴りを個別に指定して該当の1行だけが返ることも確かめた。起点の `Cargo.lock` を使ったserde_jsonの数値判定は既出の4行と一致した。文書の再実行は12:06:12 UTCに完了し、通信は `/var/run/nscd/socket` への接続試行98回（すべて `ENOENT`）、`bind` 0回、外部接続0回だった。[登録簿を作り直す手順](#再実行)

再ビルドした起点と今回の製品はどちらもプラグイン無しで公開34ツール。レジストリは両製品とスキーマで88,499バイトすべて一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。固定3原稿のハッシュは実stdioの `file_read_meta` と `office-inspect` でそれぞれ従来値に一致した。全要求IDに対する応答を受け取ってからstdinを閉じる比較を3回行い、各回6応答・33,478バイトすべてが一致した（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。[固定原稿のハッシュ](#自己検証)・[実stdio比較](#stdinを閉じるタイミング)

即時EOFの補助観測では、seccomp無効の4並行で初回は今回の製品、再試行は起点の製品が60秒の期限に達した。両製品をseccomp有効で測り直すと、同じ期限・並行数で全108セッションが終了コード0となった。6応答がそろったのは直列で起点30/30回・今回15/30回、4並行で起点0/24回・今回0/24回だった。応答がそろう前にstdinを閉じると、プロセスが正常終了しても受信件数は揺れる。監査関連22件・起点比較・この補助観測では、子プロセスを含む `connect`・`bind`・名前なし行はいずれも0だった。[即時EOFの観測条件](#即時eofの応答数)

最後の製品プローブは12:28:24 UTCに終了した。サービス専用の `TMPDIR` は `/tank/userdata/projects/ai-native-office-suite/target/batch38-check.VBhVnLKv/service-tmp`（ZFS）。`/tank/userdata/projects/ai-native-office-suite/target/batch18/venv/bin/python` の `tempfile.gettempdir()` がこのディレクトリを返した。初回のサービス単独実行では署名の送信準備と子プロセスの待機でエラーが各1件あった。期限を維持してseccomp有効で全件を単独再実行し、12:55:48–13:08:23 UTCに39件すべて成功した（複合15・障害回復6・通常ワークフロー18、失敗・エラー・スキップ0）。unittestは752.413秒、strace込み755.07秒、終了コード0だった。[初回の例外と再試行の記録](../WORKLOG.md#第38バッチの自己検証)

サービスの子プロセスを含むIP接続22回はすべて `127.0.0.1` 宛てで、Unixソケットへの接続試行8回はすべて `/var/run/nscd/socket`（`ENOENT`）だった。`bind` は `127.0.0.1` に4回、`::1` に18回、外部接続は0回。名前なしの `???( <unfinished ...>` 1行は別に数えた。

第37バッチの独立判定の保存ログを手順の `awk` で再集計した。seccomp 有効時は名前なし1行、無効時は名前なし2行で、`connect`・`bind` は両方とも各0回。無効時の2行はいずれも `???( <unfinished ...>` で、対応する各PIDに `SIGKILL` の終了記録があった。[第37バッチ判定の留意1](REVIEW_BATCH37.md#指摘留意判定を変えないもの)

## 第39バッチの実測

### 指数部の先頭0

正の仮数 `9.223372036854775806` と負の仮数 `-9.223372036854775807` に、それぞれ `e+018`・`E+018`・`E018`・`e+18` を付けて、数値の `plugin_id` として実stdioから送った。指数記号と省略された正符号は正規化される。指数の数字列は保存され、最初の3入力が `e+018`、最後の入力が `e+18` の群に入る。例えば `-9.223372036854775807E+018` の監査には `-9.223372036854775807e+018` が残った。[指示書](BATCH39_INSTRUCTIONS.md)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

各綴りを3主体（エージェント・サービス・人間）がプレビューとトークン付き確定で送り、引数の空白・キー順を変えた2形式でも照合した。1入力あたり12要求で、綴りの完全一致検索では先頭0付きが各36件、先頭0なしが各12件だった。SQLite 3.46.1 の `json_extract` で数値として検索すると正側は 2^63、負側は −2^63 に各48件が一致した。[保存IDの検索](PLUGIN_ROW_AUDIT.md#保存idの扱い)

起点 `790666b` から再ビルドした製品と今回の製品で各99行の監査を確認した。96要求のうちエージェントとサービスの64件は `permission_denied`、人間の32件は `validation_failed`。拒否ごとに監査1行・引数ハッシュ・登録行の全列を照合し、最後は元の確認トークンで解除できた。トークン原文は監査に0件だった。

| 保存された綴り | JSON型 | 抽出後のSQL型 | 綴り一致 | = 2^63 | = −2^63 |
|---|---|---|---:|---:|---:|
| `-9.223372036854775807e+018` | real | real | 36 | 0 | 36 |
| `-9.223372036854775807e+18` | real | real | 12 | 0 | 12 |
| `9.223372036854775806e+018` | real | real | 36 | 36 | 0 |
| `9.223372036854775806e+18` | real | real | 12 | 12 | 0 |

次のSQLを `exponent-leading-zero` の登録簿で実行する。例えば `WHERE` に `AND spelling='9.223372036854775806e+018'` を加えると、先頭0付きの正の36件だけを取り出せる。

```sql
WITH ids AS (
  SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
         json_extract(entry,'$.plugin_id') AS value
  FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')='office/plugins/unregister'
)
SELECT spelling, id_type, typeof(value), COUNT(*), COUNT(*) FILTER (WHERE value=9223372036854775808),
       COUNT(*) FILTER (WHERE value=-9223372036854775808)
FROM ids WHERE id_type='real'
GROUP BY spelling, id_type, typeof(value) ORDER BY spelling;
```

### 第39バッチの自己検証

製品用 `TMPDIR` はビルド前から `/tank/userdata/projects/ai-native-office-suite/target/batch39-check.i75TzeUD/product-tmp`（ZFS）で、Pythonの選択先も一致した。ワークスペースのビルド成功、fmt出力0バイト、全ターゲットのClippy警告0。ビルドと試験の並列数を1に設定し、初回から各工程の終了を待って次を開始した。

| 製品全件の計測 | 開始–終了（UTC） | strace込み（秒） | 成功 | 失敗 | 無視 | `connect` | `bind` | 名前なし行 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| seccomp有効 | 15:05:52–15:31:38 | 1,545.97 | 220 | 0 | 0 | 0 | 0 | 0 |
| seccomp無効 | 15:56:56–16:22:08 | 1,512.38 | 220 | 0 | 0 | 0 | 0 | 0 |

両方式とも実stdio 115件を含む全220件（既存219＋新規1）が成功し、子プロセスを含め外部接続0回だった。seccomp無効の初回は実行セッションが終了コード143で中断したため、同じ条件で全件を再実行した。[初回のログと直列実行の記録](../WORKLOG.md#第39バッチの自己検証)

製品回帰後の監査関連試験は23件成功。続いて起点との比較を行い、プラグイン無しで両製品とも公開34ツール、レジストリは両製品とスキーマで88,499バイトすべて一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。6要求すべての応答を受信してからstdinを閉じ、要求ID順に並べた生の応答を照合した。3回とも33,478バイト全バイト一致（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。[実stdio比較の手順](#stdinを閉じるタイミング)

| 固定原稿 | 起点・今回の実stdioと `office-inspect` で一致した `content_hash`（SHA-256） |
|---|---|
| `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

新しい登録簿を含む13個を再作成し、本文のSQL全18本を掲載順に実行した。綴りを1種類に限定する検索36通りでも各表の該当行が返り、serde_jsonの数値判定は既出の4行と一致した。文書再実行は16:33:03 UTCに終了。`connect` 108回はすべてローカルのUnixソケット `/var/run/nscd/socket` 宛て（`ENOENT`）、`bind`・名前なし行・外部接続は0回だった。監査関連試験と起点比較では `connect`・`bind` ともに0回だった。[再実行手順](#再実行)

サービスには `/tank/userdata/projects/ai-native-office-suite/target/batch18/venv/bin/python` を使用した。`tempfile.gettempdir()` は専用の `/tank/userdata/projects/ai-native-office-suite/target/batch39-check.i75TzeUD/service-tmp`（ZFS）を返した。製品試験・プローブ・文書再実行の終了後に、無効、有効の順に単独で計測した。

| サービス計測 | 開始–終了（UTC） | unittest（秒） | strace込み（秒） | 成功 | 名前付き `connect` | 名前付き `bind` | 名前なし行 | 外部接続 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| seccomp無効 | 16:33:04–16:44:19 | 670.495 | 674.16 | 39 | 30 | 22 | 0 | 0 |
| seccomp有効 | 16:44:19–16:54:14 | 591.087 | 595.24 | 39 | 30 | 22 | 0 | 0 |

両回とも複合15件・障害回復6件・通常ワークフロー18件が成功し、失敗・エラー・スキップは0だった。子プロセスを含む `connect` の内訳は各回とも `127.0.0.1` 宛て22回、`/var/run/nscd/socket` 宛て8回（すべて `ENOENT`）。`bind` は `127.0.0.1` に4回、`::1` に18回だった。両方のトレースを同じ `awk` で集計した。

## 第40バッチの自己検証

### 文書再実行1回の通信

掲載手順を `REPEAT_DOC_REPLAY=1` で実行し、1回目（`replay/`、20:54:25–20:56:24 UTC）と再現確認（`replay-check/`、20:56:25–20:58:19 UTC）で、それぞれ新しい登録簿13個を作った。serde_jsonの数値判定4行は本文の表に一致し、掲載SQL 18本の出力は検証ディレクトリ名を除いて両回とも第39バッチの保存出力に一致した。出力の照合には保存ログを使い、各回の `sqlite3` 起動は掲載SQLの18回だった。[数値判定の表](#serde_jsonの数値判定)・[再実行手順](#再実行)

| 工程と各ディレクトリ内のトレース | nscd宛て `connect` 1回目 | nscd宛て `connect` 再現確認 | 宛先・戻り値 | `bind`（各回） | 名前なし行（各回） |
|---|---:|---:|---|---:|---:|
| 登録簿13個の作成 `registries.trace` | 0 | 0 | — | 0 | 0 |
| 掲載SQL 18本 `sql.trace` | 36 | 36 | `AF_UNIX /var/run/nscd/socket`、全件 `-1 ENOENT` | 0 | 0 |
| その他（Cargo・serde_jsonの数値判定） `flags.trace` | 0 | 0 | — | 0 | 0 |
| 各回の合計 | **36** | **36** | 外部接続0回 | **0** | **0** |

両方の `sql.trace` で、Pythonが受け取った `SIGCHLD` の子PID 18個が `connect` の接続元PID 18個と一致し、各PIDに2回ずつ記録されていた。SQLite CLI 3.46.1を文ごとに1回起動したため、1回の手順で **18起動 × 2回 = 36回**、再現確認を含む2回の合計は72回となる。子プロセスを含めてIP宛ての接続は両回とも0回。この検証機（glibc 2.43）ではnscdのソケットが存在しなかった。nscdの稼働状況や名前解決の設定によって、試行回数や戻り値は変わり得る。

第40バッチ判定の単独 `strace` では、`sqlite3` が起動時に `~/.sqliterc` を探すためにパスワードデータベースを参照し（`/etc/nsswitch.conf` の `passwd: files systemd`）、その際にnscd宛ての `connect` が1起動につき2回発生した。`HOME` や `.sqliterc` の扱い、nscdの稼働状況によって、接続試行の回数や戻り値は変わり得る。[第40バッチ判定の留意3](REVIEW_BATCH40.md#指摘留意判定を変えないもの)

第41バッチ判定の単独 `strace` では、この検証機のSQLite CLI 3.46.1が探す `.sqliterc` のパスは、パスワードデータベースに登録されたホームディレクトリから決まった。`HOME` を変更または未設定にしても、変更先の `.sqliterc` の有無によっても、nscd宛ての `connect` は1起動につき2回だった。`-init FILE` で初期化ファイルを明示した場合（実測は `-init /dev/null`）、このパスワードデータベース参照は起きず、nscd宛ては0回だった。通常起動の2回の試行は `/etc/nsswitch.conf` を開く前に起きており、`passwd: files systemd` はその後の検索順を指定する。[第41バッチ判定の単独計測](REVIEW_BATCH41.md#指摘留意判定を変えないもの)

### 第39バッチの108回の内訳（補足）

第39バッチの自己検証とWORKLOGの「`connect` 108回」は、当時の検証用 `replay.py` 全体を子プロセス込みで測った値である。保存された `target/batch39-check.i75TzeUD/replay.trace` では54個のPIDが各2回、すべて `AF_UNIX /var/run/nscd/socket` に接続を試みて `-1 ENOENT` となった。当時の再実行手順では登録簿作成とSQLをトレースの外で実行しており、手順末尾の集計にはこの108回が入らなかった。[第39バッチの自己検証](#第39バッチの自己検証)・[当時のWORKLOG](../WORKLOG.md#第39バッチの自己検証)

| 第39バッチで検証用スクリプトが実行した工程 | `sqlite3` CLIの起動回数 | nscd宛ての `connect` |
|---|---:|---:|
| 登録簿13個の作成・serde_jsonの数値判定 | 0 | 0 |
| 文書に掲載されたSQL 18本 | 18 | 36 |
| 手順外で綴りを1種類に限定した検索（SQL 10〜16・18の各結果行） | 36 | 72 |
| 全体 | 54 | 108 |

保存トレースの `SIGCHLD` の `si_pid` を接続元PIDと突き合わせると、掲載SQLを回したPython（PID 926272）の子18個で36回、追加検索を回した親（PID 917476）の子36個で72回だった。第39バッチ判定は登録簿作成と掲載SQLをそれぞれ計測し、作成0回、SQL 18本で36回を観測した。両記録の差72回は、実装者が追加で実行した36検索の分である。[第39バッチ判定の留意1](REVIEW_BATCH39.md#指摘留意判定を変えないもの)

### 新しいビルド先と製品回帰

2026-12-01 UTC、専用ディレクトリ `target/batch40-check.bmexOKmY` に `target` が存在しないことをビルド前に確認した。`cargo build --locked --workspace` は依存関係とワークスペースの全5クレートをコンパイルし、216.87秒、`Compiling` 177行、終了コード0だった。fmtの出力は0バイト、全ターゲットのClippy警告は0件。以下の実行には同じビルド先を使い、ビルド・試験の並列数はともに1とした。[開始・終了と実行環境](../WORKLOG.md#第40バッチの自己検証)

| 製品回帰 | 開始–終了（UTC） | strace込み（秒） | 成功 | 失敗 | 無視 | `connect` | `bind` | 名前なし行 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| seccomp有効 | 20:01:25–20:25:37 | 1,452.05 | 220 | 0 | 0 | 0 | 0 | 0 |
| seccomp無効 | 20:25:39–20:47:45 | 1,326.09 | 220 | 0 | 0 | 0 | 0 | 0 |

両回とも初回で既存220件が成功した。内訳はoffice-core 77件、office-inspect 2件、office-mcp単体3件・実stdio 115件、office-pdf 12件、office-web 11件。子プロセスを含めて外部接続は0回だった。

seccomp有効時の製品トレースでは、名前なし行の数は実行ごとに変動する。第41バッチ判定では2行（`<detached ...>` と `<unfinished ...>` が各1行）、第42バッチ実装者の自己検証では1行（`<detached ...>`）、第42バッチ判定では0行だった。同じ3回のseccomp無効時は毎回0行だった。現行の手順どおり、`???(` で始まる行を `unnamed` として、名前付きの `connect`・`bind` とは別に数えて記録する。[第41バッチ判定の実測](REVIEW_BATCH41.md#受け入れ条件の実測)・[第42バッチの自己検証](../WORKLOG.md#第42バッチの自己検証)・[第42バッチ判定の留意3](REVIEW_BATCH42.md#指摘留意判定を変えないもの)

第43バッチ判定では、seccomp有効時の名前なし行は2行（`<unfinished ...>` と `<detached ...>` が各1行）だった。先の3回に今回を加えた4回の記録は順に2・1・0・2行で、実行ごとに件数が変わり得ることを改めて確認した。無効時はこの4回とも0行だったが、第37バッチ判定では無効時にも `<unfinished ...>` が2行あった。どちらの方式でも、現行の手順どおり名前なし行を `unnamed` として名前付きの `connect`・`bind` と別に数えればよい。[第43バッチ判定の留意2](REVIEW_BATCH43.md#指摘留意判定を変えないもの)・[第37バッチ判定の実測](REVIEW_BATCH37.md#受け入れ条件の実測)

製品回帰後に監査関連23件が全件成功した。起点 `ccbfad0` と今回の製品はいずれもプラグイン無しで公開34ツール。`--print-registry` の出力は両製品と `docs/schemas/mcp-tools.json` で88,499バイトすべてが一致した（SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`）。起点・今回の実stdioで6応答をすべて受け取ってからstdinを閉じ、要求ID順の生バイトを比較した。3回とも33,478バイト全バイト一致（SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`）。監査プローブ、固定出力、実stdio比較3回でも、子プロセスを含む `connect`・`bind`・名前なし行は各0だった。[比較に使ったコード](../crates/office-mcp/tests/compare_stdio.py)

| 固定原稿 | 起点・今回の実stdioと `office-inspect` で一致したSHA-256 |
|---|---|
| `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

### サービス回帰の両方式計測

すべての製品試験・プローブ・起点比較と文書の再現確認が終わった20:58:19 UTCの後、サービス39件を無効、有効の順に単独実行した。両回とも `target/batch18/venv/bin/python` の `tempfile.gettempdir()` は検証ディレクトリの `service-tmp`（`/tank` のZFS）だった。

| サービス回帰 | 開始–終了（UTC） | unittest（秒） | strace込み（秒） | 成功 | 名前付き `connect` | 名前付き `bind` | 名前なし行 | 外部接続 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| seccomp無効 | 20:58:20–21:07:49 | 565.794 | 568.79 | 39 | 30 | 22 | 0 | 0 |
| seccomp有効 | 21:07:50–21:16:59 | 547.166 | 548.98 | 39 | 30 | 22 | 0 | 0 |

両回とも複合15件、障害回復6件、通常ワークフロー18件が全件成功し、失敗・エラー・スキップは0件。子プロセスを含め、各回の `connect` は `127.0.0.1` 宛て22回（`-1 EINPROGRESS`）と `/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）、`bind` は `127.0.0.1` に4回、`::1` に18回（すべて戻り値0）だった。開始時の1分 load average は順に2.61・2.88で、両回とも直前1秒の標本に他の重いプロセスは見られなかった。[負荷標本と直列実行の記録](../WORKLOG.md#第40バッチの自己検証)

第44バッチ実装者のサービス回帰では、seccomp無効時の `service-plain.trace` の217行目に、PID 1909404の名前なし行 `???( <unfinished ...>` が1行あった。次の218行目で同じPIDが `SIGKILL` により終了した。実装者のseccomp有効時は0行、第44バッチ判定では無効・有効ともに0行だった。この実例は、seccompの有無を問わず名前なし行が出得るという説明がサービス回帰にも当てはまることを示す。製品トレースの比較対象は前節の4回に限り、サービスでも現行の手順どおり、方式ごとに名前なし行を `unnamed` として名前付きの `connect`・`bind` とは別に数える。[第44バッチの自己検証](../WORKLOG.md#第44バッチの自己検証)・[第44バッチ判定の留意1・2](REVIEW_BATCH44.md#指摘留意判定を変えないもの)

第45バッチ実装者のseccomp無効時の `service-plain.trace` では、85行目のPID 2962853（fd 4）と86行目のPID 2962852（fd 7）が、それぞれ `127.0.0.1:36377` 宛ての `connect` を `<unfinished ...>` で開始した。87行目と88行目の `<... connect resumed>` は同じPID順で、どちらも `-1 EINPROGRESS` を返した。名前付きの呼び出しは開始行で各1回と数え、再開行で戻り値を確認する。名前なし行 `???( <unfinished ...>` は別に数える。この規則で同トレースの `connect` は30回、うち `EINPROGRESS` は22回だった。第45バッチ判定のseccomp無効時にも、同じ85〜88行でPID 3395276・3395275の `127.0.0.1:44717` 宛ての2回が同じ形で分かれた。同判定の製品・サービス回帰4回の開始時の1分 load average は2.04〜3.35であり、第26バッチ留意2・第38バッチ判定留意1の高負荷時の締切試験は引き続き確認事項とする。[第45バッチ判定の留意1・2](REVIEW_BATCH45.md#指摘留意判定を変えないもの)

第47バッチ以降は、サービス回帰39件をseccomp無効（`plain`）、有効（`bpf`）の順に単独で測る。初回は片方が失敗しても両方式を実行する。全件成功しなかった方式だけを、同じ製品・同じ新規venv・同じ方式専用の `/tank` 上の `TMPDIR` で、初回の後に最大2回まで単独再実行できる。各試行の開始時の1・5・15分 load average、成功・失敗・エラー・スキップ件数、失敗・エラーの試験名と例外、終了コード、通信トレースの保存先を残す。初回と再実行の記録をすべて保持し、両方式それぞれでいずれか1回が39件全件成功（失敗・エラー・スキップ0）、かつ全試行で子プロセスを含む外部接続が0回であることを受け入れ条件とする。負荷とエラーの因果関係を特定できないときは、その旨も記録する。

第46バッチ判定では、seccomp無効の初回（開始時の1分 load average 11.17）に `test_loopback_kill_restart_approve_and_reject` の同時承認中にHTTP読み取りが25秒で `TimeoutError: timed out` となり、同じ製品・venvでの単独再実行では39件すべてが成功した。子の到達待ち40秒、署名期限12秒、親期限18秒に加え、HTTP読み取り25秒も時間に依存する試験の観測例として扱う。第47バッチはこれらの期限値を維持する。高負荷時の締切・応答期限は後続の確認事項とし、期限値の見直しは複数バッチの再実行記録がそろってから別途判断する。[第46バッチ判定の留意1〜3](REVIEW_BATCH46.md#指摘留意判定を変えないもの)

## 再実行

第48バッチ以降は「第48バッチ以降の再実行」の起動コマンドを使う。文書再実行とサービス回帰の間でvenvを作成し、サービス各試行のUnixソケットの宛先を確認する手順を含む。[第48バッチ以降の再実行](#第48バッチ以降の再実行)

第47バッチ以降は、末尾の「サービス回帰の初回と再実行」にある組み立てコマンドから全工程を起動する。[実行コマンドと試行記録](#サービス回帰の初回と再実行)

サービス回帰には第18バッチのPython仮想環境 `target/batch18/venv` を使う。新しい複製では、このパスにvenvを作ってサービスの固定依存をローカルのwheelから導入する。同じマシンに準備済みの環境がある場合は、複製の `target/batch18` から既存の `target/batch18` へのシンボリックリンクでも実行できる。[サービスの試験環境と依存の導入手順](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

この検証機では `/tmp` の容量割当のため、`python3 -m venv` の `ensurepip` が `Disk quota exceeded` で失敗し得る。venvを作る前に `/tank` 上に一時ディレクトリを作り、その絶対パスを `TMPDIR` に設定する。固定依存のwheelはGit追跡対象外で新しい複製には含まれないため、`pip install --no-index --find-links` には作業リポジトリ側のwheelディレクトリの絶対パス（この検証機では `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels`）を渡す。[第41バッチ判定の留意1](REVIEW_BATCH41.md#指摘留意判定を変えないもの)

この検証機でvenvを新規作成するときは、失敗が再現するかどうかにかかわらず、毎回 `TMPDIR` に `/tank` 上の一時ディレクトリの絶対パスを設定してから `python3 -m venv` を実行する。一時領域を `/tmp` のままにした第41バッチ判定では `ensurepip` が `Disk quota exceeded` で失敗し、第42バッチ判定では同じ操作が成功した。`/tmp` はtmpfsで、作成の成否はその時点の使用状況に左右される。[第41バッチ判定の留意1](REVIEW_BATCH41.md#指摘留意判定を変えないもの)・[第42バッチ判定の留意1](REVIEW_BATCH42.md#指摘留意判定を変えないもの)

`/tank` 上のリポジトリルートで、以下をBashスクリプトとして実行する。**初回から直列に**、新しいビルド先での全体ビルド、製品回帰2回、監査プローブ、起点との比較、文書再実行、サービス回帰2回の順で、各工程の終了を待って次に進む。開始・終了時刻と終了コードは `timeline`、所要秒数は各 `.time`、開始時の load average と稼働プロセスの1秒間のCPU使用率（`pidstat`）は各 `.load` に残る。先頭と末尾の丸括弧を含めて実行すると、各設定はサブシェル内に適用される。[サービスの試験環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)・[第39バッチ判定の留意事項](REVIEW_BATCH39.md#指摘留意判定を変えないもの)

検証用ディレクトリの下に作る `target` の絶対パスを `CARGO_TARGET_DIR` に設定する。製品試験の内部から起動したCargoも、プローブ・文書・サービスが呼ぶバイナリもこのビルド先を使う。比較用の起点製品は判定記録 `ccbfad0` から展開し、同じ検証ディレクトリの `baseline-target` にビルドする。

通信は `strace -f` で子プロセスまで追う。タスクの強制終了とトレース処理が競合すると、`--seccomp-bpf` の有無にかかわらず、呼び出し欄が `???(` で始まる名前なし行が出得る。第37バッチの独立判定では seccomp 有効時に `???( <detached ...>` が1行、無効時にも `???( <unfinished ...>` が2行あり、後者の各PIDは直後に `SIGKILL` で終了した。下の `awk` は両ログでこの接頭辞の行をすべて `unnamed` に数え、`connect`・`bind` の計数から除く。呼び出し名が付いた `connect(... <unfinished ...>` は開始行で1回と数える。同じ製品全件を両方式で測り、それぞれの名前付き呼び出し数を確認する。サービスでは宛先も確認する。[第37バッチ判定の留意1](REVIEW_BATCH37.md#指摘留意判定を変えないもの)

サービス39件はseccomp無効（`plain`）、有効（`bpf`）の順に単独実行する。方式ごとに名前付きの `connect` と `bind`、名前なし行の件数を別々のログから数え、IPとUnixソケットの宛先を確認する。起点比較では常に6応答を受信してからstdinを閉じる。過去の即時EOFの分布も再現したい場合は `OBSERVE_STDIO_EOF=1` を指定すると、文書再実行の後に補助観測（直列と4並行）だけが走り、その終了後にサービスが始まる。[即時EOFの観測条件](#即時eofの応答数)

文書再実行1回で、serde_jsonの数値判定、13個の登録簿作成、掲載SQL 18本をそれぞれ子プロセス込みで計測する。`replay/{flags,registries,sql}.trace` が対応する。SQLごとに `sqlite3 -readonly` を1回起動する。再現性も確かめるときは `REPEAT_DOC_REPLAY=1` を指定する。同じ3工程を新しい登録簿で繰り返し、2回目のログとトレースを `replay-check/` に残す。末尾の集計は実行回・工程ごとの値を表示する。

```sh
(
  set -eo pipefail
  repo_dir=$(pwd -P)
  mkdir -p "$repo_dir/target"
  run_dir=$(mktemp -d "$repo_dir/target/batch40-check.XXXXXXXX")
  echo "$run_dir"
  mkdir "$run_dir/product-tmp" "$run_dir/service-tmp"
  export TMPDIR="$run_dir/product-tmp" CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
  export CARGO_TARGET_DIR="$run_dir/target"
  bin_dir="$CARGO_TARGET_DIR/debug"
  base_bin_dir="$run_dir/baseline-target/debug"
  df -PT "$TMPDIR" "$run_dir/service-tmp"
  record() (
    label=$1
    shift
    { cat /proc/loadavg; LC_ALL=C pidstat -u -h 1 1; } > "$run_dir/$label.load"
    printf 'START %s %s\n' "$label" "$(date -u '+%F %T.%N UTC')" | tee -a "$run_dir/timeline"
    rc=0
    /usr/bin/time -f '%e %x' -o "$run_dir/$label.time" "$@" > "$run_dir/$label.log" 2>&1 || rc=$?
    printf 'END %s %d %s\n' "$label" "$rc" "$(date -u '+%F %T.%N UTC')" | tee -a "$run_dir/timeline"
    if (( rc )); then tail -n 20 "$run_dir/$label.log" >&2; fi
    return "$rc"
  )
  check_tmpdir() {
    "$1" -B - <<'PY'
import os
import sys
import tempfile
from pathlib import Path
selected = Path(tempfile.gettempdir()).resolve()
assert selected == Path(os.environ["TMPDIR"]) and selected.is_relative_to("/tank")
print(sys.executable, selected)
PY
  }
  check_tmpdir python3 | tee "$run_dir/product-tmp.log"
  test ! -e "$CARGO_TARGET_DIR"
  printf 'absent %s %s\n' "$CARGO_TARGET_DIR" "$(date -u '+%F %T.%N UTC')" | tee "$run_dir/build-target.before"
  record build cargo build --locked --workspace
  awk '/^[[:space:]]*Compiling / {n++} END {print n+0, "Compiling"; exit !n}' "$run_dir/build.log"
  record fmt cargo fmt --check
  test ! -s "$run_dir/fmt.log"
  record clippy cargo clippy --locked --workspace --all-targets -- -D warnings
  record product-bpf strace -f -qq --seccomp-bpf -e trace=connect,bind -o "$run_dir/product-bpf.trace" \
    cargo test --locked --workspace
  record product-plain strace -f -qq -e trace=connect,bind -o "$run_dir/product-plain.trace" \
    cargo test --locked --workspace
  record focused strace -f -qq --seccomp-bpf -e trace=connect,bind -o "$run_dir/focused.trace" \
    cargo test --locked -p office-mcp --test stdio plugin_row_audit_

  mkdir "$run_dir/baseline-src"
  git archive ccbfad0 | tar -x -C "$run_dir/baseline-src"
  record baseline-build cargo build --locked --manifest-path "$run_dir/baseline-src/Cargo.toml" \
    --target-dir "$run_dir/baseline-target" -p office-mcp -p office-inspect
  record fixed strace -f -qq -e trace=connect,bind -o "$run_dir/fixed.trace" \
    python3 -B - "$run_dir" "$bin_dir" "$base_bin_dir" <<'PY'
import hashlib
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from stdio import FIXTURES, GOLDEN

schema = Path("docs/schemas/mcp-tools.json").read_bytes()
for label, directory in zip(("current", "baseline"), map(Path, sys.argv[2:]), strict=True):
    registry = subprocess.check_output([directory / "office-mcp", "--print-registry"])
    (Path(sys.argv[1]) / f"{label}-registry.json").write_bytes(registry)
    assert registry == schema and len(registry) == 88499
    print(label, len(registry), hashlib.sha256(registry).hexdigest())
    for name, digest in GOLDEN.items():
        lines = subprocess.check_output([directory / "office-inspect", FIXTURES / name], text=True).splitlines()
        assert f"content_hash: sha256:{digest}" in lines, (name, lines)
        print(label, name, digest)
PY
  for attempt in 1 2 3; do
    record "compare-$attempt" strace -f -qq --seccomp-bpf -e trace=connect,bind -o "$run_dir/compare-$attempt.trace" \
      python3 -B crates/office-mcp/tests/compare_stdio.py "$base_bin_dir/office-mcp" "$bin_dir/office-mcp"
  done
  # 起点の一時コピーで、製品と同じCargo.lockと機能設定を使って3述語とas_f64の表を再現する。
  mkdir -p "$run_dir/baseline-src/crates/office-mcp/examples"
  cat > "$run_dir/baseline-src/crates/office-mcp/examples/audit_number_flags.rs" <<'RS'
fn main() {
    for raw in ["-9223372036854775809", "18446744073709551615", "18446744073709551616", "1e+400"] {
        let id: serde_json::Value = serde_json::from_str(raw).unwrap();
        println!("{id} {:?}", (id.is_f64(), id.is_i64(), id.is_u64(), id.as_f64()));
    }
}
RS
  replay_document() (
    pass=$1
    replay_dir="$run_dir/$pass"
    mkdir "$replay_dir"
    record "$pass/flags" strace -f -qq -e trace=connect,bind -o "$replay_dir/flags.trace" \
      cargo run --quiet --locked --manifest-path "$run_dir/baseline-src/Cargo.toml" \
        --target-dir "$run_dir/baseline-target" -p office-mcp --example audit_number_flags

    record "$pass/registries" strace -f -qq -e trace=connect,bind -o "$replay_dir/registries.trace" \
      python3 -B - "$replay_dir" "$bin_dir/office-mcp" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "crates/office-mcp/tests")
from plugin_row_stdio import (Harness, audit_exponent_leading_zero, audit_i64_exponent_normalization,
                              audit_i64_max_real_search, audit_i64_max_search,
                              audit_i64_min_real_search, audit_i64_min_search,
                              audit_near_i64_real_search, audit_negative_two_to_64_search,
                              audit_number_limits, audit_number_spellings,
                              audit_serialized_numbers, audit_u64_real_search, audit_wide_integers)
for name, scenario in (("ids", audit_number_spellings), ("serialized-ids", audit_serialized_numbers),
                       ("range-ids", audit_number_limits), ("wide-ids", audit_wide_integers),
                       ("i64-min", audit_i64_min_search), ("u64-real", audit_u64_real_search),
                       ("i64-max", audit_i64_max_search), ("minus-two64", audit_negative_two_to_64_search),
                       ("i64-max-real", audit_i64_max_real_search), ("i64-min-real", audit_i64_min_real_search),
                       ("near-i64", audit_near_i64_real_search), ("i64-exponents", audit_i64_exponent_normalization),
                       ("exponent-leading-zero", audit_exponent_leading_zero)):
    root = Path(sys.argv[1]) / name
    root.mkdir()
    h = Harness(sys.argv[2], root)
    with h.stack:
        scenario(h)
PY
    # 各節のSQLを掲載順に実行する。出力は同じディレクトリの sql.log に残る。
    record "$pass/sql" strace -f -qq -e trace=connect,bind -o "$replay_dir/sql.trace" \
      python3 -B - "$replay_dir" docs/PLUGIN_AUDIT_SPELLING.md <<'PY'
from pathlib import Path
import re
import subprocess
import sys

registries = ("ids", "ids", "serialized-ids", "serialized-ids", "range-ids", "range-ids", "range-ids",
              "wide-ids", "wide-ids", "i64-min", "u64-real", "i64-max", "minus-two64", "i64-max-real",
              "i64-min-real", "near-i64", "i64-exponents", "exponent-leading-zero")
queries = re.findall(r"^```sql\n(.*?)^```$", Path(sys.argv[2]).read_text(), re.M | re.S)
for index, (name, query) in enumerate(zip(registries, queries, strict=True), 1):
    db = Path(sys.argv[1]) / name / ".office-plugin-registry.sqlite3"
    print(f"SQL {index} {db}", flush=True)
    subprocess.run(["sqlite3", "-readonly", db], input=query, text=True, check=True)
PY
  )
  replay_document replay
  if [[ ${REPEAT_DOC_REPLAY:-0} == 1 ]]; then replay_document replay-check; fi

  if [[ ${OBSERVE_STDIO_EOF:-0} == 1 ]]; then
    record eof bash -c 'dir=$1; shift; exec "$@" > "$dir/eof.jsonl" 2> "$dir/eof.stderr"' bash "$run_dir" \
      strace -f -qq --seccomp-bpf -e trace=connect,bind -o "$run_dir/eof.trace" python3 -B crates/office-mcp/tests/observe_stdio_eof.py \
        "$base_bin_dir/office-mcp" "$bin_dir/office-mcp" || \
      printf '即時EOFの補助観測は終了コード%d。詳細は %s/eof.stderr を参照。\n' "$?" "$run_dir" >&2
    cat "$run_dir/eof.jsonl"
  fi

  cd "$repo_dir/services/workflow-langgraph"
  export TMPDIR="$run_dir/service-tmp"
  export OFFICE_MCP_BIN="$bin_dir/office-mcp" OFFICE_INSPECT_BIN="$bin_dir/office-inspect"
  service_python="$repo_dir/target/batch18/venv/bin/python"
  for mode in plain bpf; do
    check_tmpdir "$service_python" | tee "$run_dir/service-$mode-tmp.log"
    flags=()
    if [[ $mode == bpf ]]; then flags+=(--seccomp-bpf); fi
    record "service-$mode" strace -f -qq "${flags[@]}" -e trace=connect,bind -o "$run_dir/service-$mode.trace" \
      "$service_python" -B -m unittest discover -v -s tests
  done
  # サービスと文書再実行の宛先・戻り値を確認する。未完の呼び出しは同じPIDの resumed 行と組にして読む。
  for trace in "$run_dir"/*.trace "$run_dir"/replay*/*.trace; do
    awk '/^[[:space:]]*([0-9]+[[:space:]]+)?connect\(/ {c++}
         /^[[:space:]]*([0-9]+[[:space:]]+)?bind\(/ {b++}
         /^[[:space:]]*([0-9]+[[:space:]]+)?\?\?\?\(/ {u++}
         END {printf "%s connect=%d bind=%d unnamed=%d\n", FILENAME,c,b,u}' "$trace"
  done
  for trace in "$run_dir"/service-*.trace "$run_dir"/replay*/*.trace; do
    awk '/^[[:space:]]*([0-9]+[[:space:]]+)?((connect|bind)\(|<\.\.\. (connect|bind) resumed>)/ {print FILENAME, $0}
         /^[[:space:]]*([0-9]+[[:space:]]+)?\?\?\?\(/ {print FILENAME, "unnamed", $0}' "$trace"
  done
)
```

### サービス回帰の初回と再実行

リポジトリルートを `/tank` 上に置き、上記の手順で `target/batch18/venv` を新規作成する。以下のサービス区間は掲載Bashの `record` と `check_tmpdir` を使う。初回は無効・有効の両方式を順に実行し、その後は39件全件成功した方式を飛ばす。試行番号1が初回、2・3が再実行に当たる。各方式の `TMPDIR` は `$run_dir/service-tmp/{plain,bpf}`。同じ方式は再実行でも同じ一時ディレクトリを使う。

`$run_dir/service-attempts/<方式>/<試行番号>/` に、Pythonと一時領域の選択先（`python.log`）、開始時負荷と稼働プロセス（`tests.load`）、unittestの全出力（`tests.log`）、所要秒と終了コード（`tests.time`・`exit`）、子プロセス込みの生トレース（`network.trace`）を保存する。`result.json` は件数、例外、宛先・戻り値の内訳を収録する。試験の集約行まで到達しなかったときは `ran` が `null` となり、件数はログで確認できた分を示す。記録の読み取りに失敗した場合は `summary.stderr` に診断が残る。時刻は全工程と同じ `timeline` で追える。

```bash
  # 第47バッチのサービス区間
  summarize_service() {
    python3 -B - "$1" <<'PY'
from collections import Counter
from ipaddress import ip_address
from pathlib import Path
import json
import re
import sys

trial = Path(sys.argv[1])
rc = int((trial / "exit").read_text())
log = (trial / "tests.log").read_text(errors="replace")
footer = re.search(r"^Ran (\d+) tests? in [\d.]+s\n\n(OK|FAILED)(?: \(([^)\n]+)\))?$", log, re.M)
counts = Counter()
if footer:
    counts = Counter({name.strip(): int(n) for name, n in re.findall(r"([\w ]+)=(\d+)", footer[3] or "")})
    ran = int(footer[1])
    passed = ran - sum(counts.values())
else:
    ran = None
    passed = len(re.findall(r"^(?:ok|test_.* \.\.\. ok)$", log, re.M))
    for field, tag in (("failures", "FAIL"), ("errors", "ERROR")):
        counts[field] = len(re.findall(rf"^{tag}: ", log, re.M))
details = re.findall(r"^(?:ERROR|FAIL): .*?^[-]{60,}\n.*?(?=\n[=-]{60,}\n|\Z)", log, re.M | re.S)
tests_ok = bool(footer and footer[2] == "OK" and rc == 0 and ran == passed == 39)

trace = trial / "network.trace"
calls, destinations = Counter(), Counter()
external = unresolved = 0
pending = {}
for line in trace.read_text(errors="replace").splitlines() if trace.is_file() else ():
    start = re.match(r"^\s*(?:(\d+)\s+)?(connect|bind|\?\?\?)\(", line)
    resumed = re.match(r"^\s*(?:(\d+)\s+)?<\.\.\. (connect|bind) resumed>", line)
    if start:
        pid, name = start.groups()
        calls[name] += 1
        if name == "???":
            continue
        if "<unfinished ...>" in line:
            unresolved += int((pid, name) in pending)
            pending[pid, name] = line
            continue
    elif resumed:
        pid, name = resumed.groups()
        if (pid, name) not in pending:
            unresolved += 1
            continue
        line = pending.pop((pid, name)) + line
    else:
        continue
    unix = re.search(r'sun_path=(@?"[^"]*")', line)
    addr = re.search(r'inet_addr\("([^"]+)"\)|inet_pton\(AF_INET6, "([^"]+)"', line)
    result = re.search(r"\)\s+=\s+(-1 \w+|\d+)", line)
    if "sa_family=AF_UNIX" in line:
        address = unix[1] if unix else "AF_UNIX"
    elif addr:
        address = addr[1] or addr[2]
        external += int(name == "connect" and not ip_address(address).is_loopback)
    else:
        address = "unknown"
        unresolved += 1
    unresolved += int(result is None)
    destinations[name, address, result[1] if result else "?"] += 1
unresolved += len(pending)
network_ok = trace.is_file() and external == unresolved == 0
report = dict(ran=ran, passed=passed, failures=counts["failures"], errors=counts["errors"],
              skipped=counts["skipped"], details=details, exit_code=rc, tests_ok=tests_ok,
              loadavg=(trial / "tests.load").read_text().split()[:3], trace=str(trace),
              connect=calls["connect"], bind=calls["bind"], unnamed=calls["???"], external=external,
              unresolved=unresolved, network_ok=network_ok,
              destinations=[[*key, n] for key, n in sorted(destinations.items())])
(trial / "result.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
print(int(tests_ok), int(network_ok))
PY
  }

  mkdir "$run_dir/service-attempts" "$run_dir/service-tmp"/{plain,bpf}
  mkdir "$run_dir/service-attempts"/{plain,bpf}
  declare -A passed=([plain]=0 [bpf]=0)
  service_status=0
  for attempt in 1 2 3; do
    for mode in plain bpf; do
      if (( passed[$mode] )); then continue; fi
      label="service-attempts/$mode/$attempt"
      trial="$run_dir/$label"
      mkdir "$trial"
      export TMPDIR="$run_dir/service-tmp/$mode"
      flags=()
      if [[ $mode == bpf ]]; then flags+=(--seccomp-bpf); fi
      command=(strace -f -qq "${flags[@]}" -e trace=connect,bind -o "$trial/network.trace"
               "$service_python" -B -m unittest discover -v -s tests)
      if ! check_tmpdir "$service_python" > "$trial/python.log" 2>&1; then command=(false); fi
      rc=0
      record "$label/tests" "${command[@]}" || rc=$?
      printf '%s\n' "$rc" > "$trial/exit"
      if [[ -f $trial/network.trace ]]; then
        ln -s "$trial/network.trace" "$run_dir/service-$mode-$attempt.trace"
      fi
      if summarize_service "$trial" > "$trial/status" 2> "$trial/summary.stderr" &&
         read -r tests_ok network_ok < "$trial/status"; then
        passed[$mode]=$tests_ok
        if (( !network_ok )); then service_status=1; fi
      else
        service_status=1
      fi
    done
  done
  if (( !passed[plain] || !passed[bpf] )); then service_status=1; fi
  shopt -s nullglob
```

次のコマンドをリポジトリルートから1回実行する。掲載Bashのサービス用ループを上の区間に差し替え、元の末尾の集計2本を残した実行用コピーを `target/` に作る。各試行の `network.trace` は `service-<方式>-<試行番号>.trace` からも参照できるため、末尾の集計が全試行を拾う。試験終了コード0でも、未実行やスキップを含む方式は再実行の対象になる。どちらかの方式が上限までに39件成功に達しなかった場合や、いずれかの試行に外部接続・未解決の宛先・計測不備があった場合は、集計後に非ゼロで終了する。

```bash
(
  set -e
  mkdir -p target
  driver=$(mktemp "$PWD/target/plugin-audit.XXXXXXXX")
  python3 - "$driver" <<'PY'
from pathlib import Path
import re
import sys

doc = Path("docs/PLUGIN_AUDIT_SPELLING.md").read_text()
original, = re.findall(r"^```sh\n(.*?)^```$", doc, re.M | re.S)
service, = re.findall(r"^```bash\n(  # 第47バッチのサービス区間\n.*?)^```$", doc, re.M | re.S)
start = original.index("  for mode in plain bpf; do\n")
end = original.index("  # サービスと文書再実行の宛先", start)
tail = original[end:]
assert tail.endswith(")\n")
Path(sys.argv[1]).write_text(original[:start] + service + tail[:-2] + '  exit "$service_status"\n)\n')
PY
  bash -n "$driver"
  REPEAT_DOC_REPLAY=1 bash "$driver"
)
```

### 第48バッチ以降の再実行

**宛先の確認。** 第47バッチの `summarize_service` は、`AF_INET`・`AF_INET6` のループバック以外への名前付き `connect` を `external` に数える。`AF_UNIX` の呼び出しは `external` への加算対象外で、全宛先を各試行の `result.json` の `destinations` に残す。外部接続の確定時は、無効・有効の初回と再実行をすべて対象に、この一覧を同じ試行の `network.trace` と照合する。`/var/run/nscd/socket`（nscd）以外のUnixソケットがあれば、人がパスまたは抽象ソケット名と利用元を調べ、どのローカルサービスのものかを特定する。方式・試行番号・宛先・呼び出し・件数・確認根拠を `WORKLOG.md` に記録してから「外部接続0回」を確定する。未特定なら確認中と記録する。文書再実行についても、各組の数値判定・登録簿作成・SQLの生トレースでUnixソケットの宛先を確認する。`network_ok` はこの人手確認を含まない。名前なし行は合否に使わず、各方式・各試行で別に数える。分割された名前付き `connect` は開始行で1回と数え、同じPIDの再開行で戻り値を確認する。[第47バッチ判定の留意1・2](REVIEW_BATCH47.md#指摘留意判定を変えないもの)

**venvを作る時点。** 標準は文書再実行の終了後（2組なら `replay-check/sql` の終了後）、サービス回帰の初回開始前とする。「再実行」冒頭の既存環境へのリンクと、「サービス回帰の初回と再実行」冒頭の「上記の手順で……新規作成する」は過去の手順である。第47バッチ判定では組み立て前に作成し、同バッチの実装者は文書2組目の後に作成した。以降は下のコマンドが後者の位置で新規作成する。作業リポジトリのwheelディレクトリを絶対パスで指定し、作成・導入時の `TMPDIR` とサービスの方式別 `TMPDIR` はいずれも `/tank` 上に置く。[第47バッチ判定の留意3](REVIEW_BATCH47.md#指摘留意判定を変えないもの)

**実行用コピー。** 原則として1回ごとに新しい複製を使う。同じ複製を使うときは、実行前に既存の `target/plugin-audit.XXXXXXXX` の個数を数えて記録する。下のコマンドはどちらの場合も作成前の個数と今回のパスを `$driver.before` に保存する。各回でコピーが1個増える。複製の `target/` はGitの管理外なので、コピーが残っていても作業ツリーのクリーンさには影響しない。[第47バッチ判定の留意4](REVIEW_BATCH47.md#指摘留意判定を変えないもの)

次の区間を、第47バッチのサービス区間の直前に組み込む。新しい複製では `target/batch18/venv` を使う。複製を再利用し、そこにvenvや共有環境へのリンクがある場合は、今回の検証ディレクトリに新規作成する。両方式とその再実行は同じPythonを使う。

```bash
  # 第48バッチのサービス用venv
  venv_dir="$repo_dir/target/batch18/venv"
  if [[ -L $repo_dir/target/batch18 || -e $venv_dir || -L $venv_dir ]]; then
    venv_dir="$run_dir/venv"
  fi
  service_python="$venv_dir/bin/python"
  (
    export TMPDIR="$run_dir/venv-tmp"
    mkdir "$TMPDIR" "$run_dir/venv-setup"
    [[ ! -e $venv_dir && ! -L $venv_dir ]]
    {
      printf 'absent %s %s\n' "$venv_dir" "$(date -u '+%F %T.%N UTC')"
      printf 'wheels %s\n' "$OFFICE_AUDIT_WHEELS"
      df -PT "$TMPDIR"
      check_tmpdir python3
    } > "$run_dir/venv-setup/inputs.log"
    trace=(strace -f -qq --seccomp-bpf -e trace=connect,bind)
    record venv-create "${trace[@]}" -o "$run_dir/venv-setup/create.trace" python3 -m venv "$venv_dir"
    pip=("$service_python" -m pip --isolated --disable-pip-version-check --no-cache-dir)
    record venv-install "${trace[@]}" -o "$run_dir/venv-setup/install.trace" "${pip[@]}" install \
      --no-index --find-links "$OFFICE_AUDIT_WHEELS" --only-binary=:all: \
      --report "$run_dir/venv-setup/install.json" -r requirements.txt
    record venv-check "${trace[@]}" -o "$run_dir/venv-setup/check.trace" "${pip[@]}" check
  )
```

以下がリポジトリルートから1回実行する起動コマンドである。`OFFICE_AUDIT_WHEELS` の既定値はこの検証機の作業リポジトリを指す。他の場所では固定wheelを保存した作業リポジトリ側の絶対パスを渡す。第47バッチの組み立て処理を使い、生成したコピーに上のvenv区間を追加してから全工程を起動する。

```bash
(
  set -e
  export OFFICE_AUDIT_WHEELS="${OFFICE_AUDIT_WHEELS:-/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels}"
  [[ $OFFICE_AUDIT_WHEELS == /* && -d $OFFICE_AUDIT_WHEELS ]]
  mkdir -p target
  shopt -s nullglob
  copies=(target/plugin-audit.????????)
  driver=$(mktemp "$PWD/target/plugin-audit.XXXXXXXX")
  printf 'before=%d\ncopy=%s\n' "${#copies[@]}" "$driver" > "$driver.before"
  python3 - "$driver" <<'ASSEMBLE48'
from pathlib import Path
import re
import subprocess
import sys

doc = Path("docs/PLUGIN_AUDIT_SPELLING.md").read_text()
driver = Path(sys.argv[1])
previous, = re.findall(r"""^  python3 - "\$driver" <<'PY'\n(.*?)^PY$""", doc, re.M | re.S)
subprocess.run([sys.executable, "-", str(driver)], input=previous, text=True, check=True)
setup, = re.findall(r"^```bash\n(  # 第48バッチのサービス用venv\n.*?)^```$", doc, re.M | re.S)
script = driver.read_text()
start = "  # 第47バッチのサービス区間\n"
assert script.count(start) == 1
driver.write_text(script.replace(start, setup + start, 1))
ASSEMBLE48
  bash -n "$driver"
  REPEAT_DOC_REPLAY=1 bash "$driver"
)
```

### 第49バッチ以降の完了報告と検証記録

**判定依頼に指定するHEAD。** 第48バッチの判定開始時は実装コミット `bedf715` が対象で、GitHub反映を記録する4行はその後の `46f6b36` で確定した。第49バッチからは次の順で完了を報告し、監督側にD-013の独立判定を引き継ぐ。[第48バッチ判定の留意1](REVIEW_BATCH48.md#指摘留意判定を変えないもの)

1. 実装と自己検証・引き継ぎをコミットし、`main` にpushする。
2. 実装コミットの完全ハッシュ、pushした範囲とリモート照合結果を `WORKLOG.md` のGitHub反映欄に追記する。この反映記録を別のコミットにして `main` にpushする。
3. そのpushが終了してから、`git ls-remote origin refs/heads/main` の完全ハッシュが `git rev-parse origin/main` と `git rev-parse HEAD` の両方に一致し、`git status --porcelain=v1 --untracked-files=all` の出力が0行であることを確認する。この確認を終えて初めて完了報告・判定依頼を出す。判定対象として記すのは、この反映記録コミットを含む最終HEADの完全ハッシュである。

**工程数の内訳。** `timeline` の同じ工程名の `START` と `END` を1組として数える。`WORKLOG.md` には掲載コマンドどおりの工程数、掲載手順の外で任意に追加した工程の名称・件数、両者の合計を記す。掲載規則に従ってサービスを再実行した場合は、その試行も掲載手順の工程に数え、方式別の再実行回数を併記する。追加区間があるときは、実行全文からその区間だけを除き、掲載コマンドが生成したコピーと全バイトが一致するかを照合して結果を残す。第48バッチの判定側は掲載22工程（従来の19とvenvの3）、追加0、合計22だった。実装者は同じ掲載22工程に指定起点との比較5工程（ビルド1・固定出力1・実stdio比較3）を加え、合計27工程だった。5工程の区間を除いた実行全文は掲載コマンドの生成物と全バイト一致した。[第48バッチ判定の留意4](REVIEW_BATCH48.md#指摘留意判定を変えないもの)

**サービス再実行と期限値。** 第48バッチの実装者・判定側ともに、seccomp無効・有効の初回でそれぞれ39件全件が成功した。第49バッチの自己検証でも両方式が初回で39件全件成功し、再実行は0回だった。実サービスで失敗した方式だけを再実行する経路は、これまで第47バッチの制御試験でのみ確認している。実際に再実行した際は初回からの全試行を記録し、高負荷時の締切・応答期限は後続で引き続き確認する。第49バッチでは子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒の各期限値を維持する。[第48バッチ判定の留意2](REVIEW_BATCH48.md#指摘留意判定を変えないもの)

**製品トレースの名前なし行。** 第48バッチ判定のseccomp有効時は、901行目のPID 209764と1020行目のPID 237713に `???( <unfinished ...>` が各1行あった。どちらも同じPIDの次の記録は `+++ killed by SIGKILL +++`（904行目と1022行目）で、そのPIDの記録はこの2行だけだった。有効時の名前なしは2行、無効時は0行、名前付き `connect`・`bind` は両方式とも0回だった。この型も従来どおり方式ごとの名前なし行に計上し、名前付き呼び出しの件数と合否には使わない。[第48バッチ判定の留意3](REVIEW_BATCH48.md#指摘留意判定を変えないもの)

### 第50バッチ以降の高負荷時の観測・トレース・最終HEAD照合

**サービス回帰の開始時負荷。** 第49バッチ判定側では、seccomp無効・有効の初回がそれぞれ39件全件成功し、開始時の1分 load average は順に27.09、21.81だった。実装者の有効方式も開始時20.04で初回に39件全件が成功した。いずれも高負荷時に通った観測例で、負荷値は各試行の開始時点の標本である。これらの値から締切・応答期限までの余裕は求められない。第50バッチの自己検証でも両方式が初回で39件全件成功した。実サービスで失敗した方式だけを再実行する経路は引き続き実地では未観測で、第47バッチの制御試験でのみ確認している。実際に再実行が生じたときは、初回の失敗と方式別の全試行を照合する。子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒は第50バッチでも維持し、高負荷時の締切・応答期限の確認を後続に引き継ぐ。[第49バッチ判定の留意1](REVIEW_BATCH49.md#指摘留意判定を変えないもの)

**名前なし行の数え方。** 第49バッチ実装者のseccomp有効の製品トレースは、310行目の `722471 ???( <detached ...>` が名前なし1行で、同じPIDの記録はこの1行だけだった。実装者の無効時と判定側の両方式は名前なし0行だった。実装者・判定側ともに、名前付き `connect`・`bind` は両方式で0回だった。この `<detached ...>` 型も方式ごとの名前なし行に別計数する。名前付き `connect` が分割された場合は、従来どおり開始行で1回と数え、同じPIDの再開行で戻り値を確認する。[第49バッチ判定の留意2](REVIEW_BATCH49.md#指摘留意判定を変えないもの)

**最終HEADの照合結果を置く場所。** `WORKLOG.md` のGitHub反映欄には、実装コミットのpushと照合結果を記録する。その欄を含む最終HEADのハッシュはコミットを作成して初めて確定し、照合結果をそこに書き足すと別のHEADになる。第49バッチで定めたとおり、反映記録のpush後に得た `git ls-remote origin refs/heads/main`・`origin/main`・ローカルHEADの完全ハッシュ、作業ツリーのクリーン確認と照合時刻は、各バッチのGit管理外の `push-verification.json`（今回は `target/batch50/push-verification.json`）と完了報告に置く。チェッカーは依頼されたその最終HEADについて、判定の開始時と終了後に、同じ三者一致とクリーンを独立に確かめる。[第49バッチの完了手順](#第49バッチ以降の完了報告と検証記録)・[第49バッチ判定の留意3](REVIEW_BATCH49.md#指摘留意判定を変えないもの)

**wheelのSHA-256。** 自己検証では `venv-setup/install.json` の全導入項目をたどる。各 `download_info.url` が指定したwheelディレクトリの元ファイルを指すことを確かめ、そのファイルからSHA-256を再計算して `download_info.archive_info.hashes.sha256` と照合する。照合件数、一致件数、不一致があれば該当ファイルを `WORKLOG.md` に記す。第49バッチ判定側が行ったのは、全URLの確認、`pip freeze` の全行一致、および `pip check` だった。[第49バッチ判定のwheel照合範囲](REVIEW_BATCH49.md#本バッチの中身)

### 第51バッチ以降の中断記録とサービス依存のハッシュ固定

**中断時の記録。** まず実行ディレクトリを保存し、起動セッションまたは背景タスクが返した終了コードと、駆動スクリプト自身の終了記録の有無・値をそれぞれ控える。`timeline` の最後の `START`・`END`、完了した工程と実行中だった工程、最後に書き込まれたファイルのパス・更新時刻（UTC）を記す。取得できた標準エラー、外部からの終了要求・シグナルに関する記録、出力先の空き容量・割当や書き込みエラーを保存する。コード143だけでは、誰がどの理由でセッションを終了したかは特定できない。根拠と確定できた範囲をWORKLOGに書き、原因が分からなければ「原因未特定」とする。再開前に残存プロセスを確認し、中断分を保存したまま、新しい実行の開始時刻・検証先・工程数を別に記録する。第50バッチ実装者の初回は開始18・終了17、最後の開始は `replay/registries`、最後の書き込みは16:40:49 UTC、セッションは143で駆動側の終了記録はなかった。[第50バッチ判定の留意1](REVIEW_BATCH50.md#指摘留意判定を変えないもの)

**背景実行の出力先。** 製品・venv・サービスの一時領域に加えて、起動時から標準出力・標準エラー、駆動の終了コード、トレース、集計結果も `/tank` 上のバッチ専用ディレクトリに保存する。出力の書き込みが失敗した場合は、失敗したファイルの場所とエラー、取得できる容量・割当の情報を控え、駆動の終了記録と各工程の `END` を確認する。第50バッチ判定側では `/tmp/claude-1000` の容量上限で背景出力が失敗し、背景タスクは1を返した。一方、`/tank` に保存した `run-doc.exit` は0で、`timeline` の掲載22工程もすべて0だった。以後の集計出力も `/tank` に保存した。[第50バッチ判定の留意5](REVIEW_BATCH50.md#指摘留意判定を変えないもの)

チェッカーはClaude Codeを起動する前に、`/tank` 上の作業リポジトリのルートで次を設定する。バッチ番号は判定対象に合わせる。

    checker_dir="$(pwd -P)/target/checker51"
    mkdir -p "$checker_dir/claude-tmp" "$checker_dir/own-tmp"
    export CLAUDE_CODE_TMPDIR="$checker_dir/claude-tmp"
    export TMPDIR="$checker_dir/own-tmp"
    df -PT "$CLAUDE_CODE_TMPDIR" "$TMPDIR" > "$checker_dir/temp-filesystems.txt"

`temp-filesystems.txt` で両方の保存先が `/tank` 上にあることを確認してから、そのシェルからチェッカーを起動する。集計コマンドの標準出力・標準エラーも、例えば `> "$checker_dir/verify-own.txt" 2>&1` として `target/checker*/` 配下に残す。既存の `/tmp/claude-1000` は中身を削除せず、そのまま残す。製品・venv・サービスの各工程では、前掲の手順がその工程専用の `TMPDIR` を選ぶ。

**サービスの名前なし行。** 第50バッチ判定側のseccomp無効・試行1では、PID 871118が21行目で名前付き `bind(::1) = 0` を実行し、22行目に `???( <unfinished ...>` が出た。同じPIDの次の記録は25行目の `+++ killed by SIGKILL +++` で、26行目に親がその子の `CLD_KILLED` を受けた。製品でも観測したこの型を、サービスでも方式別・試行別の名前なし行に1行として計上する。21行目の `bind` は名前付きに1回だけ数える。この試行は名前付き `connect` 30回・`bind` 22回、名前なし1行、有効方式の初回は名前なし0行だった。名前付き `connect` の分割は従来どおり開始行で1回とし、同じPIDの再開行から戻り値を読む。[第50バッチ判定の留意2](REVIEW_BATCH50.md#指摘留意判定を変えないもの)

**サービス再実行と期限。** 第50バッチの実装者・判定側と第51バッチの自己検証はいずれも、両方式が初回で39件全件成功した。実サービスで失敗した方式だけを再実行する経路は引き続き実地では未観測で、第47バッチの制御試験でのみ確認している。実際に失敗した場合は、両方式の初回とその後の方式別再実行の全試行を記録する。開始時の負荷は各試行の一時点の標本である。子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒を維持し、高負荷時の締切・応答期限の余裕は後続で確認する。[第50バッチ判定の留意3](REVIEW_BATCH50.md#指摘留意判定を変えないもの)

**導入前に固定するwheelのSHA-256。** 第51バッチでは、検証対象のCPython 3.14 Linux向けに、作業リポジトリの `target/batch18/wheels` にある46ファイル全体からSHA-256を計算した。各wheelの配布名と版を確認して、固定した各依存に `--hash=sha256:…` を付けた。`requirements.txt` 冒頭の `--require-hashes` により、通常の `pip install -r requirements.txt` でも全件のハッシュ照合が必須になる。新しいvenvでは前掲の `--no-index --find-links` に作業リポジトリ側の絶対パスを指定する。導入後は `pip check` を実行し、要件ファイルの期待値・手元のwheelから再計算した値・`install.json` の値を配布物ごとに照合する。固定値の根拠はこのローカルのwheel集合であり、配布元での来歴の確認は別の作業となる。[ハッシュ付きrequirements](../services/workflow-langgraph/requirements.txt)・[第50バッチ判定の留意4](REVIEW_BATCH50.md#指摘留意判定を変えないもの)

### 第52バッチ以降の中断調査項目

実行が中断したら、起動セッションの終了コード、駆動側の終了記録の有無と値、最後の `START`・`END`、最後に更新されたファイルとUTC時刻を控える。その場で次の3項目をすべて調べ、調べた時刻・対象・観測結果を項目ごとにWORKLOGへ記録する。[第51バッチ判定の留意1](REVIEW_BATCH51.md#指摘留意判定を変えないもの)

| 調査項目 | 確かめるもの | 記録する結果 |
|---|---|---|
| 外部からの終了要求・シグナル | 起動ログ、標準エラー、駆動側のシグナル受信記録 | 該当時刻・シグナルと根拠行。調べたログに該当行がなければ「該当記録なし」と書く。 |
| 出力先の容量・書き込みエラー | 本体・背景出力・一時領域の実パス、`df -PT`・`df -Pi`、取得できる割当情報と書き込みエラー | 対象のファイルシステム、空き容量・inode、エラーの有無。事後の空き容量しか得られないときは観測時刻を付ける。 |
| 子プロセスの残存 | 駆動のPID・親子関係、実行ディレクトリに属するプロセス | 残存したPID・親PID・状態を控え、該当しなければ「残存なし」と書く。 |

ログを取得できなかった場合は「確認不能」として理由を添え、調査で確認した「なし」と区別する。終了コード143だけで終了要求の発行元は特定できない。裏付けのある事実と未確定の点を書き分ける。中断分のログ・トレースを元の場所に保存し、再実行の検証先・開始時刻・掲載／追加工程数を別に記録する。最後まで実行できたバッチは、WORKLOGに中断がなかった旨を記す。

**自己検証の対象。** 実装を `main` にpushし、その完全ハッシュをリモートで確認する。その後、新しい複製を作り、そのハッシュをチェックアウトして自己検証を始める。複製のHEAD、実装コミットとの差分、対象ファイルをコミットの内容とバイト比較した結果、未追跡ファイルを含む作業ツリーの状態をWORKLOGに残す。自己検証の結果とGitHub反映記録を別コミットとしてpushし、その最終HEADの三者一致・クリーンをGit管理外の `push-verification.json` と完了報告に記録する。[第51バッチ判定の留意2](REVIEW_BATCH51.md#指摘留意判定を変えないもの)

**監督側チェッカーの起動準備。** 判定セッションを開始する前に、前回判定用のCargoホームの内容を今回専用の新しいCargoホームに複写し、その絶対パスを `CARGO_HOME` に設定する。第52バッチなら `/tank` 上の作業リポジトリの `target/checker51/cargo` から `target/checker52/cargo` に、オフライン解決に使うレジストリとキャッシュを含めて複写する。同じシェルで `CLAUDE_CODE_TMPDIR` を今回の `target/checker52/claude-tmp`、`TMPDIR` を `target/checker52/own-tmp` の絶対パスに設定する。3つのディレクトリが `/tank` 上にあることを確かめてから、そのシェルから新しいセッションを起動する。集計結果も今回の判定用ディレクトリに保存し、既存の `/tmp/claude-1000` はそのまま残す。[第51バッチの出力先設定](#第51バッチ以降の中断記録とサービス依存のハッシュ固定)・[第51バッチ判定の留意3](REVIEW_BATCH51.md#指摘留意判定を変えないもの)

**サービス再実行とwheel検証。** 第51バッチのサービス回帰は実装者・判定側とも両方式が初回で成功した。失敗した方式だけを再実行する経路の確認は第47バッチの制御試験に限られる。実地で再実行が生じたら、両方式の初回からの全試行を記録する。開始時の負荷は一時点の標本である。高負荷時の期限の余裕は、子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒を維持して後続で確認する。固定46件のSHA-256の根拠は手元のwheel集合で、配布元の公表値との照合は未実施である。製品・サービスのコードに変更がない今回の変異試験はpipのハッシュ検証に限る。正規のrequirementsを対照とし、作業用コピーでハッシュ1文字を変えた場合と1件のハッシュを外した場合に、オフラインのdry-runがそれぞれ対応する理由で拒否されることを確認する。[第51バッチ判定の留意4〜6](REVIEW_BATCH51.md#指摘留意判定を変えないもの)

### 第53バッチ以降のチェッカー起動と製品の名前なし行

**チェッカーは判定前に新しいセッションで起動する。** 第52バッチでは、依頼前から動いていたチェッカー本体が旧一時領域の割当制限（`EDQUOT`）に達した。子コマンドに環境変数を設定しても、起動済みの本体の背景出力先は切り替わらなかった。第53バッチ以降は監督側が次の順序で準備する。実装者はこの手順を申し送る。[第52バッチ判定の留意1](REVIEW_BATCH52.md#指摘留意判定を変えないもの)

1. 判定開始前に、作業リポジトリのルートで新しいシェルを開く。前回の判定用Cargoホームの中身を、今回専用のCargoホームに複写する。次は第53バッチの例。後続バッチでは `checker52` を前回、`checker53` を今回のディレクトリに読み替える。

       repo=$(git rev-parse --show-toplevel)
       checker="$repo/target/checker53"
       export CARGO_HOME="$checker/cargo"
       export CLAUDE_CODE_TMPDIR="$checker/claude-tmp"
       export TMPDIR="$checker/own-tmp"
       mkdir -p -- "$CARGO_HOME" "$CLAUDE_CODE_TMPDIR" "$TMPDIR"
       cp -a -- "$repo/target/checker52/cargo/." "$CARGO_HOME/"

2. 複写の成功を確認する。同じシェルで3変数の実パスと各ファイルシステムを記録する。各実パスとマウント先が `/tank` 配下（マウント先の `/tank` 自体を含む）であることを1件ずつ確認する。

       {
         for path in "$CARGO_HOME" "$CLAUDE_CODE_TMPDIR" "$TMPDIR"; do
           realpath -e -- "$path"
           df -PT -- "$path"
         done
       } > "$checker/temp-filesystems.txt"
       cat "$checker/temp-filesystems.txt"

3. 確認したシェルからチェッカーCLIを新規セッションとして起動し、そこで判定を開始する。判定コマンドの標準出力・標準エラーと終了コードは今回の `target/checker*/` 配下に残す。既存の `/tmp/claude-1000` は保持し、参照・削除・移動を含めて手を触れない。

**製品の名前なし行は方式・試行別に記録する。** 子プロセスを含む各生トレースを行番号付きで読み、`connect(` と `bind(` の開始回数、`???(` の行数を別々に記録する。分割された名前付き呼び出しは開始行で1回と数え、同じPIDの再開行から戻り値を読む。名前なし行には元ファイル・方式・試行・行番号・PID・原文を付ける。次の判別では間に入った別PIDの行を飛ばす。

- `???( <unfinished ...>` に続く同じPIDの最初の記録が `+++ killed by SIGKILL +++` なら「SIGKILL型」とし、終了行の番号も控える。
- 別の記録が続く場合はその行番号と内容を記し、「その他」に分類する。`<detached ...>` は原文のまま区別する。同じPIDの後続行がなければ「後続なし・判別不能」と記録する。
- 各試行で名前なしの総数と型別の内訳を照合し、0件の方式・試行も明記する。名前なし行の件数は実行ごとの観測値として残す。通信の合否は名前付き呼び出しとその宛先で確認する。

第52バッチの製品seccomp有効・初回では、実装側は名前なし0行、判定側は2行だった。判定側の `product-bpf.trace` では897行目（PID 3381584）から899行目、1016行目（PID 3422293）から1018行目がいずれも上記のSIGKILL型だった。無効・初回は双方0行で、名前付き `connect`・`bind` は全4試行で各0回だった。[第52バッチ判定の留意3](REVIEW_BATCH52.md#指摘留意判定を変えないもの)

**サービス再実行・期限とwheelの引き継ぎ。** 第52バッチは実装側・判定側ともサービス両方式が初回で成功した。失敗方式だけを再実行する経路を確認したのは第47バッチの制御試験である。今後実地で必要になった場合は両方式の初回を終え、未成功の方式だけを最大2回再実行し、全試行を保存する。第52バッチ判定側の有効方式の開始時1分負荷14.98は一時点の標本である。子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒の高負荷時の余裕は後続で確認する。固定46件のSHA-256の根拠は手元のwheel全体であり、配布元の公表値との照合は未実施。製品・サービスのコードに変更がない今回の変異試験はpipのハッシュ改変と欠落の否定試験2件に限り、正規入力の対照1件を別に記録する。[サービス回帰の初回と再実行](#サービス回帰の初回と再実行)・[第52バッチ判定の留意2・4・5](REVIEW_BATCH52.md#指摘留意判定を変えないもの)

### 第54バッチ以降のチェッカーの一時領域とfmtの計時

**判定前に確かめる一時領域。** 第53バッチの判定記録では、最後の事実収集で旧一時領域の一覧を1回読み取った。出力を破棄しても参照に当たる。第54バッチ以降、監督側はチェッカーの依頼文・判定手順・最後の事実収集のいずれにも、既存の `/tmp/claude-1000` を参照・一覧・存在確認する指示やコマンドを含めない。旧領域はそのまま保持する。[第53バッチ判定の留意1](REVIEW_BATCH53.md#指摘留意判定を変えないもの)

監督側は前回判定用のCargoホームを今回用に複写し、同じシェルで `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を今回の `/tank` 上の絶対パスに設定する。この3パスだけについて `realpath -e` と `df -PT` の結果を `target/checker*/temp-filesystems.txt` に保存する。使用する一時領域の存在とファイルシステムはこの記録で確認できる。確認を終えたシェルから新しいチェッカーセッションを起動する。依頼文には今回用の3パスとその記録の保存先を指定する。起動と実際の確認は監督側が担当する。[起動手順](#第53バッチ以降のチェッカー起動と製品の名前なし行)

**製品の名前なし行。** 子プロセスを含む各方式・試行の生トレースで、名前付き `connect`・`bind` は開始行で各1回と数える。名前なしの `???(` は別に数え、元ファイル・行番号・PID・原文を控える。別PIDの行を飛ばして同じPIDの次の記録を調べ、未完了行にSIGKILL終了が続く場合は「SIGKILL型」、別の記録なら「その他」としてその内容と行番号を残す。後続行がなければ「後続なし・判別不能」と書く。方式・試行ごとの総数と型別内訳には0件も記し、件数そのものは固定の合否値にしない。第53バッチの初回では、実装側は両方式0行、判定側は有効方式1行・無効方式0行だった。判定側の `product-bpf.trace` の1017行目にPID 814707の `???( <unfinished ...>` があり、同じPIDの次の記録は1018行目の `+++ killed by SIGKILL +++` だった。全4試行とも名前付きの両呼び出しは各0回だった。[第53バッチ判定の留意2](REVIEW_BATCH53.md#指摘留意判定を変えないもの)

**fmtの計時。** 第53バッチ実装側の `timeline`・`timeline.raw`・`run.out` では、fmtの開始は06:32:15.495112925 UTC、終了は06:32:25.368801644 UTCだった。工程区間は9.873688719秒、同じ試行の `fmt.time` は4.89秒・終了コード0。差は4.983688719秒で、当時の記録から原因は未特定である。[第53バッチ判定の留意4](REVIEW_BATCH53.md#指摘留意判定を変えないもの)

初回のfmt実行で、開始行を書き出す直前と書き出し完了直後、`/usr/bin/time` を呼ぶ直前、終了行を書き出す直前と書き出し完了直後の時刻を別ファイルに保存する。掲載手順から生成する駆動スクリプトのバイト列を保ち、観測出力はfmtの標準出力・標準エラーとは別に残す。工程区間は掲載の `START fmt` から `END fmt` まで、コマンド実測は `fmt.time` の値とする。両値を同じ試行の `timeline` と `timeline.raw` に残す。開始・終了記録処理の全区間と、そのうち工程区間に入る分を分けて集計し、記録終了から計時開始までの受け渡し、コマンド前後の観測区間と実測の差も示す。目立った差が出ない場合も両値を書く。時刻の分解能と測定境界で説明できない原因は「未特定」と記録する。

**再実行・期限とwheel。** 第53バッチのサービスは実装側・判定側とも両方式の初回で成功した。失敗方式だけの再実行は第53バッチまで実地では未観測で、確認は第47バッチの制御試験に限られる。実地で必要になった際は両初回を終え、未成功の方式だけを最大2回再実行し、全試行の結果・例外・開始時負荷を残す。開始時の負荷は一時点の標本であり、子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒の高負荷時の余裕は後続で確認する。固定46件のSHA-256は手元のwheel全体が根拠で、配布元の公表値との照合は未実施。製品・サービスのコードに変更がない今回の変異試験はpipハッシュ改変・欠落の否定試験2件とし、正規ファイルの対照1件を分けて記録する。駆動が中断した場合は、外部終了、出力先の容量・書き込みエラー、子プロセスの残存を確認し、再実行と元の記録を区別する。[第53バッチ判定の留意3・5](REVIEW_BATCH53.md#指摘留意判定を変えないもの)・[中断時の調査手順](#第52バッチ以降の中断調査項目)

### 第55バッチ以降の中断記録とfmt観測の保存先

**中断した試行と報告に使う試行。** 第54バッチ判定の1回目は13:59:27 UTCに始まった。fmtの記録処理を同じ試行で測るため、判定側がビルド中の14:00:34 UTCにプロセスグループにSIGTERMを送った。当時の記録では容量・書き込みエラーはなく、停止後の子プロセスは0件だった。1回目の記録は `target/checker54/aborted1/` と `aborted-run1.txt` にある。2回目は14:01:25 UTCに新しい複製で最初から開始し、掲載22工程を完走した。第54バッチ判定の実測値はすべて2回目の値である。[第54バッチ判定の留意1](REVIEW_BATCH54.md#指摘留意判定を変えないもの)

中断時は試行番号、実行場所、開始時刻、最後の書き込み時刻、最後のSTART・END、セッションと駆動の終了コードを保存する。外部終了の根拠（送信元、シグナル、駆動側の終了記録）、出力先の容量・inode・クォータと書き込みエラー、子プロセスの残存（PID・親・状態と確認時刻）を個別に調べる。証拠が得られなかった項目は「未確認」とする。中断分を別の場所に保存し、再実行には新しい複製と検証先を用いる。両試行の開始時刻・場所・完了工程数を併記し、集計に採用した試行を明示する。初回で完走したときも中断の有無をWORKLOGに記録する。[中断時の調査手順](#第52バッチ以降の中断調査項目)

**fmtの観測先。** 第54バッチ実装側ではフックが `timeline` に `FMT_TIMING` を1行追加した。第55バッチ以降は判定側と同じく、観測値を実行ディレクトリの外に保存する。起動前に保存先とフックの動作を確かめる。同一のfmtで、STARTの書き出し直前・直後、計時コマンドの呼び出し直前、ENDの書き出し直前・直後の5点を、時刻・PID付きで別ファイルに採る。工程区間はSTART〜END、コマンド実測は `fmt.time` の値を使う。差を開始記録の区間内分、計時への受け渡し、計時前後の区間から実測を引いた分、終了記録の区間内分に分ける。第53バッチ実装側の差4.983688719秒に対し、第54バッチは実装側0.019197721秒、判定側0.024983783秒だった。約5秒差の原因は引き続き未特定である。[第54バッチ判定の留意2](REVIEW_BATCH54.md#指摘留意判定を変えないもの)

`timeline` とその原本の写し `timeline.raw` に残すのは掲載形式のSTART／END行だけとし、完了時に全バイトを照合する。各工程の開始時負荷と稼働プロセスの標本は既存の `<工程名>.load` に保存する。イベントと標本を工程名で対応付けた一覧も実行ディレクトリの外に作り、一覧から取り出したイベント列が原本と一致することを確認する。観測ありの駆動スクリプトと観測なしの駆動スクリプトをバイト比較し、指定起点の比較区間だけを除いた全文を掲載コマンドの生成物とも照合する。

**製品の名前なし行。** 第54バッチの子を含む生トレースを数え直すと、実装側の有効方式初回では284行目、PID 1468834の `???( <detached ...>` に同じPIDの後続行がなかった。実装側の無効方式と判定側の両方式は0行で、4試行とも名前付き `connect`・`bind` は各0回だった。各方式・試行で名前付きの開始行を数え、名前なし行はファイル名・行番号・PID・原文を記録する。直後の同じPIDの行を調べ、unfinishedに続くSIGKILL終了は「SIGKILL型」、別の記録は「その他」として根拠の行番号・原文を添える。同じPIDの以後の記録がなければ「後続なし・判別不能」とする。0件の試行を含め、総数と型別件数を報告する。名前なしの件数は実行ごとの観測値とする。[第54バッチ判定の留意3](REVIEW_BATCH54.md#指摘留意判定を変えないもの)

**サービスとwheel。** 第54バッチ判定側は開始時1分負荷が無効14.74・有効15.99で、両方式とも初回に39件成功した。unittestの時間は934.630秒・867.951秒だった。実装側より約2〜4割長く、一時点の標本である。子の到達待ち40秒・署名12秒・親18秒・HTTP読み取り25秒の高負荷時の余裕は後続で確認する。失敗方式だけの再実行は第54バッチまで実地では未観測で、確認は第47バッチの制御試験に限られる。両方式の初回を終えてから未成功の方式だけを最大2回再実行し、全試行の負荷・例外・結果を保存する。固定46件のSHA-256の根拠は手元のwheel全体で、配布元の公表値とは未照合である。製品・サービスのコードに変更がない今回の変異試験はpipのハッシュ改変・欠落の否定試験2件とし、正規入力の対照1件を別に記す。[第54バッチ判定の留意4・5](REVIEW_BATCH54.md#指摘留意判定を変えないもの)

**監督側への一時領域の申し送り。** 判定前に前回のCargoホームを今回用へ複写し、`CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を今回の `/tank` 上の3パスに設定する。その3パスの `realpath -e` と `df -PT` を記録したシェルから新しいチェッカーセッションを起動する。依頼文・判定手順・最後の事実収集のいずれからも旧一時領域の参照・一覧・存在確認を外す。起動と確認は監督側が行う。[第54バッチの一時領域の手順](#第54バッチ以降のチェッカーの一時領域とfmtの計時)

### 第56バッチ以降の起動記録と監査プローブの名前なし行

**起動時と完走時の終了コード。** 第55バッチの判定側では、呼び出し元のシェルがプロセスグループの先頭だったため、`setsid` がforkしてすぐに戻った。19:40:35 UTCに背景タスクが終了コードファイルを読んだ時点では駆動は実行中で、読み取りに失敗した背景タスクの終了コードは1だった。駆動本体のPID・PGIDはともに3476610で、1回の実行を中断なく完走し、`run-doc.exit` は `rc=0` だった。当時の記録ではTERM・HUPの受信記録も容量・書き込みエラーもなく、終了後に同じPGIDのプロセスは0件だった。[第55バッチ判定の留意1](REVIEW_BATCH55.md#指摘留意判定を変えないもの)

起動の前に試行ごとの保存場所を決める。呼び出し側は起動方式・時刻・即時戻り値を保存する。駆動側は自身のPID・PGID、開始・終了時刻、終了コードを別に保存する。起動直後に終了記録がまだなければ、PID・PGIDと直近の工程・最終書き込み時刻を照合し、駆動の終了を待つ。完走・中断の判定には駆動の終了記録と工程のSTART／ENDを使う。次の3項目は証拠ごとに記録し、採取できなかったものは「未確認」とする。

- 外部終了については、TERM・HUPの受信を記録する場所と、その記録の有無を確認する。他に終了を示す記録があれば、送信元・シグナル・時刻も添える。
- 容量・書き込みエラーについては、出力先の開始時と終了時の空き容量・inode、書き込み結果、駆動と工程の標準エラーを照合する。異常があれば該当ファイル・行番号と確認時刻を控える。
- 子プロセスの残存については、駆動の終了後にPID・PGIDを使ってプロセス表を再確認する。実行中に把握した子はPIDと開始時刻も照合し、別のグループへ移動した子やPIDの再利用を区別する。残存件数、該当PIDと状態、照合時刻を保存する。

中断時は元の試行を保存し、新しい複製と検証先で再実行する。両試行の場所・開始時刻・完了工程数、報告の数字に採用した試行を併記する。初回で完走した場合も中断の有無を記す。[中断と再実行の手順](#第55バッチ以降の中断記録とfmt観測の保存先)

**製品回帰と監査プローブの生トレース。** 製品のseccomp有効・無効と監査プローブのseccomp有効を、方式・試行別の同じ表と `product-unnamed.json` に載せる。各生トレースで子プロセスを含む名前付き `connect`・`bind` の開始回数と、名前なし `???(` の件数を分けて数える。分割された名前付き呼び出しは同じPIDの再開行と結び、開始行で1回と数える。名前なし行にはファイル名・行番号・PID・原文を付け、別PIDの行を飛ばしてその後の同じPIDの最初の記録を調べる。`<unfinished ...>` の直後にSIGKILL終了があれば「SIGKILL型」、別の記録なら「その他」として後続の行番号と原文を示す。同じPIDの記録がそこで尽きる場合は「後続なし・判別不能」とする。0件の試行も載せ、総数と型別内訳を照合する。名前なし行の件数は実行ごとの観測値である。

第55バッチの生トレース6本を数え直した。実装側の製品有効方式は453行目（PID 2959314）と593行目（PID 2980044）の2行、監査プローブは `focused.trace` の1行目（PID 3233606）の1行だった。3行とも原文は `???( <detached ...>` で同じPIDの後続はなかった。実装側の製品無効方式と判定側の3試行は0行だった。全6試行で名前付き `connect`・`bind` は各0回だった。[第55バッチ判定の留意2・3](REVIEW_BATCH55.md#指摘留意判定を変えないもの)

**サービスとwheel。** 第55バッチ判定側のサービスは無効・有効とも初回39件成功し、開始時1分負荷は15.83・14.48、unittestは800.855秒・813.588秒だった。実装側より約7〜10%長く、負荷は試行開始時の標本である。子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒の高負荷時の余裕は後続で確認する。失敗方式だけの再実行は第55バッチまで実地では未観測で、確認は第47バッチの制御試験に限られる。必要な場合は両方式の初回を終え、未成功の方式だけを最大2回再実行し、全試行の結果・例外・負荷を保存する。固定46件のSHA-256の根拠は手元のwheel全体で、配布元の公表値とは未照合である。製品・サービスのコードに変更がない今回の変異試験はpipハッシュ改変・欠落の否定試験2件とし、正規入力の対照1件を別に記録する。[第55バッチ判定の留意4・5](REVIEW_BATCH55.md#指摘留意判定を変えないもの)

**fmtと監督側の一時領域。** 同一試行のfmtの5観測点と `fmt.time` を使った計算は実行ディレクトリの外に保存する。`timeline` と `timeline.raw` はSTART／END行だけとし、負荷・プロセス標本は工程名で対応付ける。判定前には監督側が前回のCargoホームを今回用へ複写し、`CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を今回の `/tank` 上の3パスに設定する。この3パスの実パスとマウント先を `realpath -e`・`df -PT` で記録したシェルから、新しいチェッカーセッションを起動する。依頼文、判定手順、最後の事実収集のいずれからも旧一時領域の参照・一覧・存在確認を外す。起動準備とD-013の独立判定は監督側が担当する。[fmtの外部観測と一時領域の手順](#第55バッチ以降の中断記録とfmt観測の保存先)

### 第57バッチ以降のツールチェーンPATHと全トレースの名前なし行

**判定依頼前にツールチェーンのPATHを確かめる。** 第56バッチ判定の1回目は00:50:55 UTCに開始した。セッションのPATHに `~/.cargo/bin` がなく、`build.log` に `/usr/bin/time: cannot run cargo: No such file or directory` が残り、最初のbuildが00:50:56 UTCに終了コード127で終わった。試行は `target/checker56/attempt1/` に保存された。判定側はPATHを補い、新しい複製と検証先で00:51:24 UTCに2回目を開始した。判定の実測は掲載22工程を完走した2回目の値である。[第56バッチ判定の留意1](REVIEW_BATCH56.md#指摘留意判定を変えないもの)

監督側は判定依頼を出す前に、前回のCargoホームを今回用に複写し、`CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を今回の `/tank` 上の3パスに設定する。その3パスの `realpath -e`・`df -PT` の出力と、次の起動前確認を今回の `target/checker*/` に保存する。依頼文・判定手順・最後の事実収集のいずれからも旧一時領域の参照・一覧・存在確認を外す。

1. 新しいチェッカーセッションを起動するのと同じシェルで、`command -v cargo rustc rustfmt cargo-clippy` を実行し、各実行ファイルの解決先を記録する。ツールごとに実行可能であることも確かめる。
2. 同じシェルで `cargo --version`、`rustc --version`、`cargo fmt --version`、`cargo clippy --version` を実行し、それぞれの出力・終了コードと確認時刻（UTC）を残す。見つからないツールがあれば実際のインストール先をPATHに追加し、4件すべてを再確認する。
3. 確認を終えたシェルからチェッカーを起動する。呼び出し側の即時戻り値、駆動本体のPID・PGIDと終了コードは別に記録する。中断・失敗時は元の試行を保存し、TERM・HUP、容量・書き込みエラー、子プロセスの残存を調べる。証拠のない項目は「未確認」とし、元の試行と再実行の場所・開始時刻・成功／失敗工程数、報告に採用した試行を併記する。チェッカーの起動準備・D-013の独立判定は監督側が担当する。[駆動の終了と残存を確認する手順](#第56バッチ以降の起動記録と監査プローブの名前なし行)

**全トレースの名前なし行を方式・試行別に記録する。** 子を含む `strace -f` の生ファイルを実行先から列挙し、工程名、seccompの有効・無効、試行番号と対応付ける。対象は製品両方式・監査プローブ、両起点の固定出力・実stdio比較、文書再実行の両組、venv作成・導入・依存確認、サービスの初回と各再実行、pipの正規対照・改変・欠落の各試験。サービスの別名が同じ `network.trace` を指す場合は実体を1本として数え、別名との対応も残す。

各実体の名前付き `connect`・`bind` は開始行で数え、分割呼び出しの戻り値は同じPIDの再開行で確かめる。名前なし `???(` は別計数とし、元ファイル・行番号・PID・原文を保存する。別PIDの行を飛ばし、直後の同じPIDの行が `+++ killed by SIGKILL +++` で元が `<unfinished ...>` なら「SIGKILL型」、ほかの後続記録なら「その他」とし、その行番号と原文を添える。同じPIDの後続行がなければ「後続なし・判別不能」として、元の `<unfinished ...>`・`<detached ...>` の別を保つ。全方式・全試行を同じ表に並べ、0件の行も記す。製品2方式と監査プローブは従来どおり `product-unnamed.json` にも保存する。名前なし行は実行ごとの観測値として総数と型別内訳を照合する。外部接続の判定には名前付き呼び出しの宛先・戻り値と全 `AF_UNIX` 行の照合を使う。

第56バッチの生トレースを数え直したところ、製品2方式・監査プローブの名前なし行は実装側・判定側とも各0件だった。判定側のサービス無効・初回では217行目のPID 1027478の `???( <unfinished ...>` に、同じPIDの218行目のSIGKILL終了が続いた。判定側のvenv作成 `create.trace` では18行目のPID 973714と19行目のPID 973712が `???( <unfinished ...>`、20行目のPID 973711が `???( <detached ...>` で、3行とも同じPIDの後続記録はなかった。[第56バッチ判定の名前なし行](REVIEW_BATCH56.md#指摘留意判定を変えないもの)

**サービス、wheel、fmtの引き継ぎ。** 第56バッチのサービスは両側・両方式とも初回39件成功した。開始時1分負荷は無効・有効の順で判定側13.13・16.98、実装側23.48・13.98である。失敗方式だけの再実行は第56バッチまで実地では未観測で、確認は第47バッチの制御試験に限られる。必要になれば両方式の初回を終えてから未成功の方式だけを最大2回再実行し、全試行の結果・例外・負荷を残す。子の到達待ち40秒、署名12秒、親18秒、HTTP読み取り25秒の高負荷時の余裕は後続で確認する。固定46件のSHA-256は手元のwheel全体が根拠で、配布元の公表値との照合は未実施である。製品・サービスのコードに変更がない今回の変異試験はpipハッシュ改変・欠落の否定試験2件とし、正規の対照1件を別に記す。fmtの5観測点と `fmt.time` を使った計算は実行ディレクトリの外に置き、`timeline`・`timeline.raw` はSTART／END行だけに保つ。[第56バッチ判定の留意3・4](REVIEW_BATCH56.md#指摘留意判定を変えないもの)・[fmtの外部観測](#第55バッチ以降の中断記録とfmt観測の保存先)
