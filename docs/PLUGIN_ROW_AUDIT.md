# 第24バッチ　プラグイン隔離行の解除応答と監査記録

指示書コミット `7b54e36` を起点に、第23バッチの独立判定で挙がった3件に対応した。人間が `row_ref` で隔離行を解除したとき、保存IDが読めれば、解除の成功応答と登録簿の監査に同じ綴りが残る。これにより、IDで監査を検索しても、この経路の解除をたどれる。[指示書](BATCH24_INSTRUCTIONS.md)・[第23バッチ独立判定](REVIEW_BATCH23.md#指摘留意判定を変えないもの)

## 保存IDの扱い

人間が `office/plugins/unregister` で解除するには、文字列の `plugin_id` または `row_ref` の一方を指定する。監査には入口で拒否した要求や引数エラーも残る。下表の `null` は JSON のキーと値があり、「省略」はキー自体がないことを示す。監査の `status` には応答のエラーコード、解除成功時には `success` が入る。入口拒否の記録はプレビューと確認トークン付きの要求に共通する。

| 主体・対象指定 | 応答 | 監査の `plugin_id` | 監査の `row_ref` |
|---|---|---|---|
| 人間、`row_ref` で照合。IDは UTF-8 の TEXT、世代列や取り込み元列が読めない | 隔離診断に保存ID・問題の列・参照、解除成功応答にも保存ID | プレビュー・確定とも保存ID | 照合した参照 |
| 人間、`row_ref` で照合。ID自体が BLOB、非UTF-8の TEXT、または NULL | 隔離診断は `plugin_id` を省略し、問題の列と参照を表示。解除成功応答のIDは `null` | プレビュー・確定とも `null` | 照合した参照 |
| 人間、行は照合できたが `row_ref` の確認トークンが別の人間のもの | `confirmation_mismatch` | 読めた保存ID、読めなければ `null` | 照合した参照 |
| 人間、形式は正しいが解除済みの `row_ref` | プレビューは `not_found`、確定は `confirmation_mismatch` | `null` | 引数の参照 |
| 人間、`plugin_id` で登録行を照合 | 確認待ち、次いで解除成功 | 保存ID | 保存列の診断に参照があればその値、通常の登録行では省略 |
| 人間、未登録の文字列 `plugin_id`（例 `"1"`・`"0"`・`"42"`） | `not_found` | 引数の文字列 | 省略 |
| エージェント・サービス、文字列 `plugin_id` で入口拒否 | `permission_denied` | 引数の文字列（未登録の `"42"` も同じ） | 省略 |
| エージェント・サービス、形式の正しい `row_ref` で入口拒否 | `permission_denied` | `null` | 引数の参照 |
| 形式不正の `row_ref` だけを対象に指定 | エージェント・サービスは `permission_denied`、人間は `validation_failed`（`invalid_arguments`） | **`null`** | **省略** |
| 整数 `-1`・`0`・`1`・`42` を `plugin_id` に指定 | エージェント・サービスは `permission_denied`、人間は `validation_failed`（`invalid_arguments`） | 引数の整数（`integer`） | 省略 |
| 浮動小数（例 `0.0`・`1.0`・`42.0`）、真偽値 `true`・`false`、配列（例 `[true]`）、オブジェクトを `plugin_id` に指定（プレビュー・トークン付き確定） | エージェント・サービスは `permission_denied`、人間は `validation_failed`（`invalid_arguments`） | 引数の型と値。SQLite の `json_type` はそれぞれ `real`、`true`・`false`、`array`、`object`。配列の要素とオブジェクトの各項目も残る | 省略 |
| 文字列 `plugin_id` と形式の正しい `row_ref` を同時指定（プレビュー・トークン付き確定） | エージェント・サービスは `permission_denied`、人間は `validation_failed`（`invalid_arguments`） | 引数の文字列 | 引数の参照 |
| `-5:` と小文字16進64桁で、存在しない行を指定 | エージェント・サービスは `permission_denied`。人間のプレビューは `not_found`、トークン付き確定は `confirmation_mismatch` | `null` | 引数の負の行番号を含む参照 |

エージェント・サービスの要求は行を読む前に拒否する。ID指定の拒否を検索するときは、要求者が指定したJSONの型と値を使う。該当する行の存在は未確認である。形式の正しい `row_ref` だけを指定して拒否された要求は、保存IDが読める行でも参照で検索する。不正な参照で両方の識別子が使えないときは、主体・操作・時刻・結果で監査を絞り込める。[第26バッチの実測](PLUGIN_AUDIT_PATHS_AND_SPEED.md)

**監査の `plugin_id` は文字列とは限らず、集計時は型を確認すること。** SQLite の `json_extract` はJSONの `true`・`false` をSQLの整数 `1`・`0` として返し、数値比較では `42.0` も `42` に一致する。JSON上の整数IDだけを数えるには、値の条件に `json_type(entry,'$.plugin_id')='integer'` を併用する。取り出した値のSQL型は `typeof(json_extract(entry,'$.plugin_id'))` で確認できる。明示的なJSONの `null` も `json_type` で識別でき、結果は文字列 `'null'` になる。

- i64最大値 `9223372036854775807` はSQLの整数で正確に比較できる。その上の `9223372036854775808` と `9223372036854775809` は監査上は異なるJSON整数だが、SQLiteの `json_extract` はともに同じ実数 2^63 を返す。第36バッチの `=9223372036854775808` は小数表記も含む36件、JSON整数限定は第33バッチと同じ24件。i64最大値を整数で送った12件はこの36件から外れる。整数の綴りを1つだけ数えるには `(entry -> '$.plugin_id')='9223372036854775808'` のように文字列で指定する（12件）。[第33バッチの実測](PLUGIN_AUDIT_SPELLING.md#第33バッチの実測)・[i64最大付近の検索SQL](PLUGIN_AUDIT_SPELLING.md#i64最大付近の整数)
- **i64最大値を実数で綴った要求は、保存された綴りで探す。** `9223372036854775807.0` と `9.223372036854775807e+18` はともにJSONの `real` で、SQLでは実数の 2^63 になる。第37バッチの `=9223372036854775807` には各0件、`=9223372036854775808` には各12件、後者をJSON整数に限ると各0件だった。小数表記だけを見つける条件は `(entry -> '$.plugin_id')='9223372036854775807.0'` である。[最大値の実数綴りと検索SQL](PLUGIN_AUDIT_SPELLING.md#i64最大値の実数綴り)
- i64最小付近も綴りで絞る。`json_type(entry,'$.plugin_id')='integer'` と `json_extract(entry,'$.plugin_id')=-9223372036854775808` を併用すると、最小値そのものに加え、SQLの `real` の −2^63 に丸められる `-9223372036854775809` と `-9223372036854775810` も一致する。第35バッチの検索は計36件で、`(entry -> '$.plugin_id')='-9223372036854775809'` を加えると、その綴りの12件に絞れた。[負の側の検索結果](PLUGIN_AUDIT_SPELLING.md#i64最小付近の整数)
- i64最小値の `-9223372036854775808.0` と `-9.223372036854775808e+18` はともにJSONの `real` で、SQLでは正確に実数の −2^63 になる。`= -9223372036854775808` は両群に各12件一致した。JSON整数条件を加えると両群は各0件となり、第35バッチと同じ整数36件が残る。指数表記だけを探すには `(entry -> '$.plugin_id')='-9.223372036854775808e+18'` を使う。[最小値の実数綴りと検索SQL](PLUGIN_AUDIT_SPELLING.md#i64最小値の実数綴り)
- 2^64付近も綴りで絞る。`18446744073709551615`（u64最大）と `18446744073709551616`（2^64）はどちらもJSONの `integer` で、SQLiteの `json_extract` はどちらにも同じ `real` 値（`1.8446744073709552e19`）を返す。第34バッチの登録簿で、JSON整数に限定した `=18446744073709551616` は24件。そこに `(entry -> '$.plugin_id')='18446744073709551616'` を加えると2^64の12件、文字列を `'18446744073709551615'` に変えるとu64最大の12件に絞れた。i64最小より1小さい `-9223372036854775809` も監査本文に元の数字列で残り、JSON型は `integer` だった。[2^64付近の検索結果とSQL](PLUGIN_AUDIT_SPELLING.md#第34バッチの実測)
- 2^64の数値条件には、監査上の `18446744073709551615.0`、`18446744073709551615e+0`、`1.8446744073709552e+19` も一致する。これらはJSONの `real` で、取り出した値はすべて `1.8446744073709552e19`。第35バッチでは数値一致60件のうち実数が36件、JSON整数に絞ると整数2群の24件だった。実数を個別に検索するときは、`entry -> '$.plugin_id'` に直列化後の綴りを文字列で指定する。各綴りは12件だった。[実数の送信表記と監査の綴り](PLUGIN_AUDIT_SPELLING.md#2の64乗付近の実数)
- 負側でも `= -18446744073709551616` は同じSQLの実数 −2^64 に丸められる全群に一致する。第36バッチでは整数 `-18446744073709551616` と `-18446744073709551615`、小数表記 `-18446744073709551616.0`、指数表記の計48件。JSON整数に限定すると小数・指数の群が外れて24件になる。指数表記を送った12件を探す条件は、監査に保存された正の指数符号を含む `(entry -> '$.plugin_id')='-1.8446744073709552e+19'` である。[負側の検索SQLと綴り別件数](PLUGIN_AUDIT_SPELLING.md#マイナス2の64乗付近の数値)
- `1e-400` は本文に同じ綴りで残り、`json_type` は `real`。SQLiteの `json_extract` ではアンダーフローして0.0になり、`IN (1,0)` に実数の0として12件入った。`entry -> '$.plugin_id'` の綴り別集計では `1e-400` と `0.0` が各12件の別群になる。[アンダーフローの検索結果](PLUGIN_AUDIT_SPELLING.md#第33バッチの実測)
- 第31バッチの登録簿で `json_extract(entry,'$.plugin_id') = -1` は整数 `-1` と浮動小数 `-1.0` に各6件、計12件一致した。同じ条件に `json_type(entry,'$.plugin_id')='integer'` を加えると6件、`'real'` を加えた場合も6件だった。[負のIDの集計SQL](PLUGIN_AUDIT_SPELLING.md#負のidの集計)
- 浮動小数と文字列の0・1を含む第30バッチの登録簿で、`json_extract(entry,'$.plugin_id') IN (1,0)` は真偽値12件・整数12件・浮動小数12件の計36件に一致した。浮動小数 `1.0`・`0.0` は各6件、文字列 `"1"`・`"0"` は各0件。整数0・1に絞る条件は `IN (1,0)` と `json_type(entry,'$.plugin_id')='integer'` の併用で、各6件の計12件だった。文字列を値に指定した `IN ('1','0')` では文字列が各6件見つかった。[型・値別の検索結果](PLUGIN_AUDIT_FLOAT_STRING.md#数値条件と文字列条件)
- 第29バッチの入力では `IN (1,0)` は `true` 6件・`false` 6件・`integer` 12件の計24件。同じ登録簿で `=42` は整数・浮動小数の計12件、整数型に絞ると6件だった。[第29バッチの検索SQL](PLUGIN_AUDIT_BOOL_INT.md#数値条件とjson型)
- 文字列 `"42"` も含めた第28バッチの `IN (42,'42')` は、`integer`・`real`・`text` 各6件の計18件。整数42を数える条件は `json_type(entry,'$.plugin_id')='integer' AND json_extract(entry,'$.plugin_id')=42` で、6件だった。[第28バッチの型別集計](PLUGIN_AUDIT_ID_TYPES.md#整数42を数える)

両指定子が記録された拒否では、IDと参照はそれぞれ要求から採った値で、別々の登録行を指す場合もある。[両指定子の検索結果](PLUGIN_AUDIT_EDGE_FORMS.md#監査の検索)

`row_ref` の行番号は符号付き64ビット整数の標準の十進表記で、コロンの後に小文字16進64桁が続く。`-5` は照合に進み、`-05` は形式不正になる。[プレビュー・確定の実測](PLUGIN_AUDIT_EDGE_FORMS.md#解除要求と監査)

数値IDの監査本文に残るのは、製品がJSONに**直列化した後の綴り**である。指数記号は小文字の `e` になり、省略された指数の符号は `+` で補われる。`1E0` と `1e0` は同じ `1e+0` に、`0.10e1` は `0.10e+1` になる。`arguments.sha256` は、引数オブジェクトのキーを整列し、キーや区切りの前後の空白を除いて直列化したUTF-8バイト全体から計算する。`1E0` と `1e0` のハッシュはプレビューでも同一で、同じ確認トークンを添えた確定でも同一だった。外部で両者を浮動小数として読み、`1.0` と再直列化するとハッシュが変わる。[綴りと引数ハッシュの実測](PLUGIN_AUDIT_SPELLING.md#第32バッチの実測)

整数の負のゼロ `-0` は監査本文では `-0`、SQLiteの `json_type` は `integer`、`json_extract` の値は0となる。第32バッチの登録簿では整数限定の `IN (1,0)` に12件入り、浮動小数の `-0.0` とは別の綴りに集計された。`1e400` は本文では `1e+400` のまま12件残り、SQLiteで数値を取り出すと `real` の正の無限大（`Inf`）になる。両入力とも3主体のプレビューとトークン付き確定で拒否され、各要求後に保存行は全列一致した。綴りの監査には `entry -> '$.plugin_id'` で集計する。試験ではこの集計だけで、指数表記が `1.0` にまとまる変異M5と、浮動小数の負のゼロが `0.0` にまとまる変異M7を検出した。[綴り別の集計と変異](PLUGIN_AUDIT_SPELLING.md#綴り別の集計と変異)

`1e+400` は有効なJSON数値で、有限の `f64` の範囲を超える。製品のserde_json 1.0.154（`arbitrary_precision` 有効）では `is_f64()`・`is_i64()`・`is_u64()` はすべて `false`、`as_f64()` は `None` になる。監査は取得したJSON値を保ち、製品が直列化した綴り `1e+400` を記録するのが正しい。今後 `plugin_id` などの処理を `is_f64()`／`as_f64()` で分岐させる場合、この入力は `false`／`None` 側に入るため、その分岐でも数値の扱いを確認する。`is_f64()` の成立を前提に非有限値を変換する変異は、その入力では変換が作動せず等価変異となる（第32バッチのM10・M10b）。[数値判定の実測](PLUGIN_AUDIT_SPELLING.md#serde_jsonの数値判定)・[監査書き込み](../crates/office-mcp/src/plugins/store.rs)

i64最小の外側の `-9223372036854775809` とu64最大の外側の `18446744073709551616` でも、この3述語はすべて `false` になる。例示した2整数の `as_f64()` は有限の `f64` を `Some` で返す。`1e+400` では `None` になるため、3述語だけで数値の範囲や元の整数を判定することはできない。監査と引数ハッシュには直列化した綴りを使う。[ロック済みserde_jsonでの4入力の比較](PLUGIN_AUDIT_SPELLING.md#serde_jsonの数値判定)

要求者が `plugin_id` に入れた文字列は、配列やオブジェクトの内側でも、拒否された要求の監査本文から検索できる。試験で送った配列とオブジェクトの識別用文字列は、それぞれ6件に残った。システム発行の確認トークンを `confirmation_token` に送ったときの原文と、形式不正の参照を `row_ref` に送ったときの原文は、同じ登録簿の監査本文全体で各0件だった。`arguments` には引数全体のSHA-256だけが残る。ID欄に記入する内容は監査に保存される前提で扱う。[入力欄ごとの原文検索](PLUGIN_AUDIT_ID_TYPES.md#監査本文に残る値)

人間の `row_ref` 指定では、書き込みトランザクション内で行番号と内容を照合する。そこで得た隔離診断を保存IDの出所とした。マニフェストに別のIDが書かれていても、同じ綴りの公開行があっても、対象行の識別を保てる。この経路の成功応答は `ok=true`、`status="unregistered"`、`row_ref`、`plugin_id` を返す。同じ参照が監査にも残るため、IDが読めない行も参照に含まれる行番号で追跡できる。

プレビューでは `quarantine` に表示した保存IDを監査にも使う。監査の `status` と `confirmed` はプレビューで `confirmation_required` と `false`、確定で `success` と `true` になる。確認トークンは操作・人間の主体・指定方法・行の参照に束縛される。確定時の対象行の `manifest` 更新、トークン消費、監査追記は同じトランザクションで行う。監査書き込みに失敗した試験では全行の保存値が元のままで、復旧後に同じトークンで解除できた。[実装](../crates/office-mcp/src/plugins/store.rs)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

隔離一覧の説明を、IDを表示できる条件と `row_ref` を使う手順に合わせて修正した。同じ綴りの TEXT 行と BLOB 行が共存するとき、健全な TEXT 行は公開され、BLOB 行は人間の隔離一覧に現れることも記載した。[隔離状態の確認と解除](PLUGIN_HARDENING.md#隔離状態の確認と解除)・[行の検証と表示](PLUGIN_ROW_ISOLATION.md#行の検証と表示)

## 自己検証

2026-11-30 UTC、製品試験は既存197件と新規3件の **200件全件成功**、失敗0・無視0。内訳は office-core 77件、office-inspect 2件、office-mcp 単体3件・実stdio 95件、office-pdf 12件、office-web 11件。ワークスペースのビルド成功、`cargo fmt --check` は出力0 B、全ターゲットの Clippy は警告0。試験全件と子プロセスを `strace` で計測し、`connect` と `bind` は各0回、外部接続は0回だった。

新規の実stdio試験では、実際の `office-mcp` を一時ワークスペースで起動した。隔離行は保存型を指定して用意し、監査は SQLite 登録簿の `audit` から読み戻した。

| 実stdio試験 | 観測した結果 |
|---|---|
| 世代列・取り込み元列だけが読めない行 | マニフェストに `Other` と記載した2行で、成功応答とプレビュー・確定の監査に実際の保存ID `Gen-A` と `Src_9` が残った。各解除で対象行の `manifest` だけが NULL になった。 |
| ID自体が読めない行 | BLOB 型の `Twin`、非UTF-8の TEXT、NULL を別々の `row_ref` で解除した。3行とも成功応答と監査に `plugin_id` キーがあり、値は `null`。同じ綴りの健全な TEXT 型の `Twin` は公開を続けた。 |
| プラグイン無しの動作 | 初期状態と通常の解除後の一覧・capabilities、静的レジストリの全バイトを検証した。唯一の隔離行の解除後に新しいプロセスで接続しても、公開34ツール、capabilities、固定3原稿のハッシュが一致した。 |

第23バッチのチェッカービルド（起点と製品コードが一致）にも同じ入力を送った。隔離中の一覧・capabilities・診断と、トークン値を除くプレビューが一致した。読めるIDの行は従来、成功応答の `plugin_id` が省略され、監査の値が `null` だった。今回の成功応答と監査には `Gen-A` が入り、行番号を含む `row_ref` は両版で一致した。別の人間が同じ行に他人のトークンを使ったときは `confirmation_mismatch` となり、照合済みの保存IDは `error.details` と監査に残った。エージェントの権限拒否と、解除後の古い参照での再試行では、監査のIDは `null` だった。

最終製品バイナリを使った LangGraph サービス回帰は **39件全件成功**（621.760秒）、失敗・エラー・スキップ0。子プロセスを含む IP の `connect` 22回はすべて `127.0.0.1` 宛てだった。`bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットへの接続試行8回はすべてローカルの `/var/run/nscd/socket` で `ENOENT`。サービスの外部接続は0回だった。

静的レジストリの `--print-registry` 出力と `docs/schemas/mcp-tools.json` は **88,499 B 全バイト一致**。SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。プラグイン無しの起点版と最終版の実stdio応答6件（初期化、一覧、capabilities、原稿メタデータ3件）も33,478 B全バイト一致し、SHA-256 は `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` だった。

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

### 再実行

起点製品と6応答を比較するときは、全要求IDの応答がそろうまでstdinを開いておく。6要求を書いた直後に閉じると、一部の応答だけを返して正常終了し得る。`initialize` だけの場合も、さらにいくつかの要求に応答した時点で終了する場合もある。即時EOFで返る件数や発生頻度は合否条件に使わない。製品試験とワークフローサービスもstdinを開いたまま応答を待つ。[stdinの閉じ方と比較手順](PLUGIN_AUDIT_SPELLING.md#stdinを閉じるタイミング)・[直列と並行の観測](PLUGIN_AUDIT_SPELLING.md#即時eofの応答数)

第35バッチで今回の製品が54回とも6応答だった分布は、同じ製品コードを共有マシン上で動かしたときの負荷とスケジューリングによる揺らぎを含む。高負荷下では同じ製品の並行24回中16回が `initialize` だけ、1回がID 1・2・3・6だけで終了した。[分布表と観測条件](PLUGIN_AUDIT_SPELLING.md#即時eofの応答数)

子プロセスを含めて `strace -f --seccomp-bpf` で計測すると、強制終了したタスクなどで、呼び出し欄が `???(` で始まる名前なし行（`???( <detached ...>`、`???( <unfinished ...>` など）が出ることがある。手順の `awk` はこの接頭辞で始まる行をすべて別に数え、`connect`・`bind` の計数から除く。0回を機械的に確認するときは、同じ試験を seccomp 無しの `strace -f -e trace=connect,bind` でも測る。サービスではUnixソケットとループバックの宛先を確認する。[通信計測と境界値の登録簿を作り直す手順](PLUGIN_AUDIT_SPELLING.md#再実行)

以下は第24バッチの検証をリポジトリのルートから再実行する手順である。サービス試験は第18バッチの固定仮想環境を使う。[サービス試験環境](WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行)

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_audit_
RUST_TEST_THREADS=2 strace -f -qq -e trace=connect,bind -o /tmp/office-b24-product.trace \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > /tmp/office-b24-registry.json
cmp /tmp/office-b24-registry.json docs/schemas/mcp-tools.json
wc -c /tmp/office-b24-registry.json
sha256sum /tmp/office-b24-registry.json
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
cd services/workflow-langgraph
strace -f -qq -e trace=connect,bind -o /tmp/office-b24-service.trace \
  ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
```

## 継続事項

- TSA・L2運営者証明書の選定と D-011・D-014・D-015 は本人判断待ち。現行の署名水準は L1。
- プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaverへの移行は後続。N2（差し戻し票の集約）と N3（原稿消失時の扱い）は継続検討とする。
- 第20バッチから、サービス開始時の署名者重複検査、空の辞退理由の扱い、製品側の子の記録で承認段が二重に見え得る点の3件を引き継ぐ。[第20バッチ独立判定](REVIEW_BATCH20.md)
- 第22バッチから、負荷下で締切に依存する既存試験（留意1）と、同梱取り込み・明示登録の同時競合で同梱側が先に確定する順序の観測（留意3）を引き継ぐ。[第22バッチ独立判定](REVIEW_BATCH22.md)
