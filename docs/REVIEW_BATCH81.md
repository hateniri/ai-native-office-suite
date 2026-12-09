# 第81バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第81バッチ（D-042 業種別パッケージ形式の仕様化。委任状を実例とする）は、検証項目1〜7をすべて満たす。根拠は判定側で測り直した値である。実装者の WORKLOG と `target/batch81/` の記録は照合のために読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 仕様の完全性 | 満たす。指示書「対象」1の全項目を PACK_SPEC §1〜§11 が定めている。置き場の判断理由は §1 にある |
| (2) 取り違え防止 | 満たす。拡張子 `.choba-pack` と `kind` 宣言の両方を必須にし、文書用キーの併記を禁じている。負例2方向が §2 の表にある。常設試験と判定側のプローブの双方で、どちらの方向も拒否された |
| (3) 安全の線引き | 満たす。実行可能物を含むパッケージは「パッケージ全体を拒否」と §9.3 で固定している。§9.5 は検証を省く経路を設けないと定める。スキーマは許可リスト外のパスを拒否し、これを常設試験で固定している |
| (4) 委任状の実例 | 満たす。固定文に差し替え4欄（宛名・日付・委任事項・記名押印）を加えた構成。付録に対応表がある。収録物5件の SHA-256 を判定側で再計算し、manifest と全件一致した。差し込み後の文書は通常文書として開けた |
| (5) D-042 の台帳収録 | 満たす。1,689バイトで、SHA-256 は `56bcf241…5946` とバイト一致する。D-041 の直後にあり、先頭55,543バイトは起点と一致する。D-001〜D-042 は42件連続し、常設試験も成功した |
| (6) 回帰 | 満たす。455件すべて成功し、失敗・無視は0。fmt 差分0、clippy 警告0。ワークフローサービスの初回実行では、高負荷によるタイムアウトが2件出た（留意1）。再実行では39件すべて成功した |
| (7) WORKLOG と push | 満たす。仕様の判断、対応表、回帰結果が記録されている。ls-remote、origin/main、HEAD の三者が `8c4be87` で一致した |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker81` に新しくクローンした。HEAD は `8c4be87b5c229fa7797cee3ba338abb5efd95c0f` で、指示の目安と同じ。作業ツリーの差分は0件。起点 `041d987` と実装コミット `e8c511d`・`c07d5aa`・`f0ec042` は、いずれもこの祖先にある。
  - 起点から HEAD までの変更は9ファイル。内訳は WORKLOG、`decisions.test.cjs`、`industry_pack.rs`、BATCH81_INSTRUCTIONS、DECISIONS、PACK_SPEC、docs/README、実例、`pack-manifest.json`。製品コード・サービスのコードに変更はない。
- 回帰には判定側のドライバー `target/checker81/step81.sh <段>` を使い、`all81.sh` で段ごとに順に実行した（どちらも追跡外）。第80判定の `step80.sh` から作業場所だけを変えたもの。
  - 各段に `timeout` と `stdin=/dev/null` を付けた。
  - `--locked --offline` を付け、`TMPDIR=/tank/userdata/codex-tmp/checker81-tmp` を指定した。
  - ビルド出力は新しいディレクトリに出し、実装側のキャッシュは使っていない。
- 実行期間は 2026-12-09T02:08:51Z〜04:50:17Z。出荷用バイナリの SHA-256 は次のとおり。
  - office-mcp：`bed759da…471c`（第80判定でビルドしたものと同一）
  - office-inspect：`2f89a53c…64be`
  - office-web：`f7177a65…a983`
  - 全段の終了後に `sha256sum -c` で再照合し、3件とも OK だった。

## 2. 仕様の完全性（検証項目1）

指示書「対象」1の各項目について、`docs/PACK_SPEC.md` の該当箇所を確認した。

| 指示書の項目 | PACK_SPEC の該当 |
|---|---|
| 置き場と理由 | §1。文書1件と業種配布物では、識別子、更新・削除の単位、検証内容が異なる。このため別紙 PACK_SPEC.md と `schemas/pack-manifest.json` に置く |
| 入れ物・拡張子・ZIP 構成 | §2。拡張子 `.choba-pack`、ZIP マジック、ルートの manifest.json の `kind`。エントリの許可表（templates/fields/checks/workflows/ai）、stored または Deflate、ディレクトリエントリなし |
| manifest 必須項目と版管理 | §3。必須は kind、pack_version、pack_id、name、version、publisher、industry、license、schema_version、files（path と sha256）。manifest 形式の版は `pack_version` |
| 未知フィールドの保持 | §9.4。未知値は元の階層と値のまま保持し、未編集の収録物は元バイトのまま書き戻す。将来の minor を格下げしない。FORMAT_SPEC 1.6 と同じ考え方 |
| a. 文書テンプレート | §4。土台は .jmd と .jsheet で、.jslide は 1.0 の対象外（理由つき）。差し替え箇所の記法は `{{field:名}}` とリッチテキストの field |
| b. 入力項目 | §5。名前、型（text/date/integer/boolean）、required、default、master（company/partner）、fill（today/document_number） |
| c. チェック規則 | §6。`max_length` と `invoice-jp` を定め、後者は validate_form の rule_set と FORMAT_SPEC 6.1 に接続する。必須不足・型違い・error は生成を止め、warning は通す。定義の誤りがあればパッケージを拒否する |
| d. 承認ワークフロー | §7。使えるのは WORKFLOW_SPEC の `approval` だけ。assignees（役割名）、順序（steps の配列順、sequential/parallel、quorum）、期限（deadline_after_hours）、催促（remind_on_deadline） |
| e. AIへの作り方の指示 | §8。`ai/<key>.txt` は UTF-8 の平文。`generate_from_template` を経由し、D-034 と MCP_SPEC 3・6章に接続する。指示文の中の命令は本体が実行しない |
| 取り込み・取り外し | §9 で検証を、§10 で登録・更新・取り外しを定める。取り外しても生成済み文書、確定 PDF、進行中の承認、マスタは残る |
| 版と schema_version の対応・移行 | §11。version、pack_version、schema_version を独立に扱う対応表を持つ。移行規則は D-028 項目3の自動マイグレーション試験に接続する |
| 安全の線引き | §9.3 と §9.5（次章） |
| 法務監修の対象外 | 付録の冒頭に太字で明記している |

## 3. 取り違え防止（検証項目2）

- 仕様の構造は次のとおり（§2）。
  - 取り込みに進む条件は「拡張子 `.choba-pack`」「ZIP マジック」「`kind: "choba-pack"`」の3つすべて。
  - 業種別 manifest では文書用の `format`・`format_version`・`main`・`main_file` を禁じる（スキーマ上は `false`）。
  - 文書 manifest には `format` 等が必須で、`kind`・`pack_version` を持たない。このため両方に合格する manifest は作れない。
  - 負例2方向は §2 の表にある。
- 常設試験 `renaming_the_two_zip_fixtures_cannot_satisfy_the_other_manifest` は、判定側の release 実行で `ok` だった。
- 判定側の独立プローブ（Python jsonschema 4.19.2、Draft 2020-12）の結果は次のとおり。
  - 文書パッケージの見本 `tests/fixtures/package/image.jmd` の manifest は、業種別スキーマで不合格になった。
  - 判定側でビルドした出荷用 office-inspect に渡した結果：
    - 実例を `pack-as.jmd` に改名したもの：終了コード1、`manifest.json: missing field 'format'`
    - 実例を `.choba-pack` のまま渡したもの：終了コード1（同じ理由）

## 4. 安全の線引き（検証項目3）

- 仕様上の扱いは次のとおり。
  - §9.3 はスクリプト・バイナリ、マクロ・実行フック、外部参照からの自動読み込み・実行を要求するものについて「パッケージ全体を拒否」と定める。別名を付けた実行ファイル、外部画像の自動取得、プラグインのロード指示も同じ扱いである。
  - §9.5 は、信頼済み発行者、警告の承諾、手動コピーを含め、検証を省く登録経路を設けないと定める。
  - §9 冒頭により、UI・MCP・同梱配布・更新のすべてに同じ検証が適用される。
  - 警告で通す選択肢は取っていない。
- 常設試験 `manifest_schema_accepts_passive_extensions_and_rejects_invalid_inventory` は、次の目録をスキーマで拒否することを固定している。
  - `templates/delegation.js`
  - `templates/../delegation.jmd`
  - 不正な kind、pack_version 2.0、空白だけの license、短い SHA-256
  - 文字列末尾に改行を足した6通り
- 判定側プローブでも、次の目録はすべてスキーマで拒否された。
  - パス：`scripts/run.sh`、`bin/tool.exe`、`ai/x.js`、`templates/x.jslide`、絶対パス、バックスラッシュ
  - SHA-256 の大文字表記
  - `main` の追加、templates の欠落、license の欠落
- 実例の ZIP の6エントリは、すべて通常ファイル（0644）で、実行ビット・暗号化・ディレクトリエントリはなかった。

## 5. 委任状の実例（検証項目4）

- `docs/examples/power-of-attorney.choba-pack` は3,813バイト、SHA-256 `55b41f2d…70da8`。先頭4バイトは `50 4b 03 04`。中身は manifest と5件で、いずれも stored。
- 判定側で `unzip -p | sha256sum` により5件を再計算した。すべて manifest の値と一致した。

| path | SHA-256 |
|---|---|
| templates/delegation.jmd | `e9423912…5631` |
| fields/delegation.json | `f6718fcc…1d55` |
| checks/delegation.json | `09bcf939…32c8` |
| workflows/delegation.json | `5cc9aaef…de97` |
| ai/delegation.txt | `8161d24f…e79d` |

- テンプレートは、固定文「私は、次の事項を委任します。」に `{{field:宛名}}`・`{{field:日付}}`・`{{field:委任事項}}`・`{{field:記名押印}}` を差し込む形。`fields` は required の4欄で、D-042 の説明どおりである。
- 付録の対応表は §1〜§11 の各節と実例の場所を対応付けている。
- 取り出したテンプレートを office-inspect で開くと、終了コード0、6ブロックの文書として読めた。
- 常設試験 `delegation_fills_the_four_declared_fields_and_reopens_as_an_ordinary_document` は `ok` だった。この試験は4欄を差し込み、新しい ID で再ロードし、検証エラー0と段落6件の一致を確かめる。

## 6. D-042 の台帳収録（検証項目5）

- 監督側の原文 `target/batch81/D-042.md`（共有ツリー）は1,689バイト、SHA-256 `56bcf241fed75db3bd57e740529e9d2d17a2ab5eecebbd0922b4e7093cb55946` で、指示の値と一致した。
- HEAD の `docs/DECISIONS.md` の測定結果は次のとおり。
  - 全体は57,233バイト、SHA-256 `7e5599c5…1b45`。
  - 先頭55,543バイトは `git show 041d987:docs/DECISIONS.md` と完全に一致した（SHA-256 `82a854fc…b8b9`）。
  - その後に区切りの `0a` が1バイトあり、続く407行目の `## D-042` から末尾までが原文と全バイト一致した。
  - 見出しは D-001〜D-042 の42件で、連続・重複なし。D-041 の直後に D-042 がある。
- 常設試験 `published decision headings are consecutive from D-001 through at least D-042` は判定側の node 実行で `ok` だった。

## 7. 回帰（検証項目6）

| 構成 | 第80 | 第81 成功 | 失敗 | 無視 |
|---|---:|---:|---:|---:|
| 製品 release | 316 | 320 | 0 | 0 |
| デスクトップ GUI 有効 | 6 | 6 | 0 | 0 |
| デスクトップ GUI 無効 | 6 | 6 | 0 | 0 |
| 共同編集 | 79 | 79 | 0 | 0 |
| ワークフローサービス | 39 | 39 | 0 | 0 |
| ブラウザー（Chrome 互換） | 3 | 3 | 0 | 0 |
| 公開スキーマ・決定台帳 | 2 | 2 | 0 | 0 |
| **合計** | **451** | **455** | **0** | **0** |

- 製品 release は 02:18:17〜03:08:37Z に実行し、終了コード0。
  - `-- --list` の320件と成功した試験名を多重集合で比べ、完全に一致した。
  - 第80判定の試験名316件はすべて含まれる。追加は `industry_pack.rs` の4件だけ。
  - デスクトップ・共同編集も、第80判定の試験名と同じ集合だった。
- fmt は3構成とも出力0バイト。clippy は4構成とも `--all-targets -- -D warnings` で終了コード0、警告0件。HTTP スモークは4文書とも再保存に成功した（別枠）。
- ワークフローサービスの初回実行は、39件中37件が成功した。残る2件はエラーで、どちらも `TimeoutError: Child did not reach the test barrier` だった（`test_cancel_paused_finalization_and_refuse_agents`、`test_edit_after_approval_reopens_review`）。
  - 実行時間は1,974秒、直後の1分 load average は 81.86（8コア）。
  - 同じ出荷用バイナリで再実行すると、39件すべて成功した（1,350秒、`OK`、skip なし。試験名は第80と一致）。
  - 途中、外部からの SIGTERM で中断した実行が1回あり、`setsid` で切り離して再実行した。
  - 原ログは `target/checker81/log/service-attempt1.log` と `service-attempt2-killed.log`（追跡外）。表には最終の再実行結果を載せた（留意1）。

## 8. WORKLOG と push（検証項目7）

- WORKLOG の第81バッチ節に次の内容がある。
  - 仕様の判断：置き場、`.choba-pack` と `kind` の対、文書用キーの禁止、安全の線引き、入力への警告と取り込み拒否の区別
  - 付録の対応表
  - 最終回帰の表（455件、失敗・無視0）
  - D-042 原文の照合
  - 「D-013 独立判定は監督側の手配待ち」の明記
- 判定開始時に、`git ls-remote origin main`・`origin/main`・HEAD の三者が `8c4be87b5c229fa7797cee3ba338abb5efd95c0f` で一致した。
- 本判定の記録は、判定側のクローンからコミットして origin/main に push する。push 後の三者一致は判定側で確認する。

## 留意（判定範囲外・NG の根拠にしない）

1. **ワークフローサービスの負荷依存タイムアウト**。1分 load average が約80の共有ホストで、プロセス間バリアの待ち（180秒）を超えたエラーが2件出た。再実行では成功した。本バッチはサービスと office-mcp のコードを変えておらず、office-mcp のバイナリは第80判定の版と同一である。したがって第81の変更による退行ではない。ただ、負荷が高いと回帰が不安定になるため、バリア待ちの上限か実行時の並列度を見直す余地がある。
2. **文書側での拡張子による判別は未実装**。既存の office-inspect は拡張子を見ずにマジックで判別する。このため文書パッケージを `.choba-pack` に改名しても、文書としては開ける（判定側の実測で終了コード0）。§2 の負例が対象とする「業種別取り込みとして開く」方向は manifest の構造で拒否されるので、仕様上の取り違えは起きない。
   - 次の実装バッチでは、取り込みの入口で §2 の3条件をすべて確かめる試験を加えるとよい。
   - あわせて、文書を開く入口が `.choba-pack` を拒否するかどうかも試験で確かめるとよい。
3. **スキーマでは同一パスの重複を検出できない**。path が同じで sha256 の異なる2件は、`uniqueItems` を通過する（判定側プローブで確認）。§3 は「同名パスは §9 で照合する」と定めており、仕様としては足りている。次バッチの取り込み実装で、拒否を常設試験に入れる必要がある。
4. 実行可能物の拒否のうち、内容による判別（別名を付けた実行ファイル、マクロ、外部参照の自動実行）は取り込み実装が前提になる。このため現状の常設試験はパスの許可リストまでで、内容の判別は次バッチの範囲となる。
