# 第93バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `5912cb242aea2c2093e27142087c83852ca39a72`（第93バッチ実装。起点は第92独立判定 OK の記録 `a812f02707f957d3c36e6015379f1767494d8d7c`）
- 物差し:
  - 監督側の指示書 `target/batch93/INSTRUCTIONS.md`（共有ツリー）の作業1〜6と受け入れ条件
  - 判定指示書 `target/batch93/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定はそのセッションの文脈を持たない独立チェッカーが行った。実装側の記録（共有ツリー `target/batch93/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**表示を固定・検証できる状態にしたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は実装側・判定側とも行っておらず、動作したとは扱わない。

| 受け入れ条件 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. SHA256SUMS と同梱品照合 | **満たす** | 第92同梱品2本のバイト数・SHA-256 を判定側で計算し、`docs/BATCH93_ARTIFACTS.json` と一致した。判定側の SHA256SUMS（199 B）は実装側のファイルとバイト一致した。`sha256sum -c` は2件 OK・終了0。7-Zip の検査・展開は4回とも終了0。展開は ZIP 28件（196,058,175 B）・NSIS 31件（38,413,305 B）で、第92記録とパス・バイト・SHA-256 まで全件一致した。ZIP の CRC-32 も28件一致した |
| 2. 固定索引23件 | **満たす** | 索引23件（3,785,504 B）は7系統と全件一致した（判定側の ZIP・NSIS 展開物、ステージ、実装側の2つの展開先、第92照合表の両形式）。SHA256SUMS 形式の SHA-256 `1767a73d…` も再計算で一致した。手順書は「配布時は再生成しない、複製＋ハッシュ検証のみ」と明記している |
| 3. ドリフト検知 | **満たす** | `verify` は差分なしで0を返した（3系統）。改変・欠落・余分・複合・空ディレクトリ・存在しないディレクトリ・索引改変の7通りでは1を返し、差分一覧も出た。空キャッシュからのオンライン `regenerate` は終了0・23/23一致（crate 522件・791,938,544 B、補完原文20件・9,140,507 B。実装側の記録と同値）。索引改変での `regenerate` は1、存在しない MinGW の指定は2だった。生成失敗の終了値が2にならない経路があるため、留意1に記録した |
| 4. フロントエンド依存 | **満たす** | `crates/office-web/ui` は11ファイルで、照合表のバイト・SHA-256 と全件一致した。`import` 先は同ディレクトリの3ファイルだけ。外部 URL の参照は0件。CSS に `@import`・`url(`・`@font-face` はない。`package.json`・lockfile・`node_modules`・`vendor/`・`.min.js` は追跡ファイル・作業ツリーとも0件。根拠として十分と判断した |
| 5. 回帰 | **満たす** | 497/497 成功、失敗・無視0。試験名は第92判定側・第93実装側の両方と、追加・欠落とも0件で一致した。fmt は3構成とも 0 B。clippy は Linux 4構成と Windows GNU 2構成で、警告・エラー0。HTTP スモーク4文書は成功した |
| 6. 記録と push | **満たす** | WORKLOG 第93節と照合表の数字は判定側の実測と一致した。第92節までの 1,088,695 B はバイト不変。対象外の項目は要確認として残っている。三者一致は判定開始時と判定書作成前に `5912cb2` で確認した。push 後の確認は §8 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/projects/ai-native-office-suite-checker93`
  - GitHub main から新規に作成した。既存の checker93 クローンや `docs/REVIEW_BATCH93.md` はなかった。
- 開始時の状態（2026-12-11T00:47:21Z、`/tank/userdata/codex-tmp/checker93-out/start.txt`）:
  - `ls-remote`・fetch 後の `origin/main`・HEAD は、いずれも `5912cb242aea2c2093e27142087c83852ca39a72`。
  - 作業ツリーの差分は0件。1分負荷は 13.41。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを一切実行していない。実装側の `target/batch93/` と第92同梱品 `target/batch92/packaging/` は読み取りだけに使った。
- 祖先関係: `a812f02707f957d3c36e6015379f1767494d8d7c` は `5912cb2` の親で、`git merge-base --is-ancestor` で確認した。
- `git diff --numstat a812f02 5912cb2` は主張どおり5ファイル。
  - WORKLOG.md +60/−0
  - docs/BATCH93_ARTIFACTS.json +183（新規）
  - docs/THIRD_PARTY_NOTICES_INDEX.json +157（新規）
  - docs/WINDOWS_CROSS_BUILD.md +69/−1（冒頭段落の1行を書き換えた）
  - tools/check_notices_drift.py +121（新規）
- 5ファイルの差分は全件読んだ。製品コード（`crates/`・`services/`・`experiments/`）、依存（`Cargo.toml`・`Cargo.lock`）、ビルド設定の変更は0件。
- WORKLOG の前提: `a812f02` の WORKLOG.md は 1,088,695 B・SHA-256 `1167b2a685607ec9239f9213509f9a007a0af3c34d1230dc8df48c8359940c96`。`5912cb2` の先頭 1,088,695 B はこれと `cmp` でバイト一致した。削除行は0件。
- 新規ファイルの検査値は WORKLOG の記載と一致した。
  - `tools/check_notices_drift.py`: 5,655 B・`9cc7f24b…`
  - `docs/BATCH93_ARTIFACTS.json`: 5,757 B・`d133eaaf…`
  - `docs/THIRD_PARTY_NOTICES_INDEX.json`: 6,106 B・`41b863e2…`

## 2. 受け入れ条件1: SHA256SUMS と同梱品照合

ログは `/tank/userdata/codex-tmp/checker93-doc/step1.log`、照合結果は `compare.json`（2026-12-11T00:51Z、負荷 14.67）。

| ファイル | 判定側のバイト | 判定側の SHA-256 | 照合表 |
|---|---:|---|---|
| batch92-windows-x64-unsigned.zip | 106,147,634 | `b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b` | 一致 |
| Office Editor_0.1.0_x64-setup.exe | 7,127,645 | `0f22cbd0b392ef2d6189b0501ad60a53de0e3ba57e315f57fe5bceb8c62bf392` | 一致 |

- 判定側の SHA256SUMS（`checker93-doc/SHA256SUMS`）は 199 B・SHA-256 `a8e4c49d…`。実装側の `target/batch93/artifacts/SHA256SUMS` と `cmp` で一致した。
- `sha256sum -c` は2件 OK・終了0。実装側が複製した2本も、同じ SHA256SUMS で OK だった。
- 7-Zip（`target/batch89/tools/mingw/usr/lib/7zip/7z`）の終了値は、ZIP の `t`・`x` と NSIS の `t`・`x` の4回すべて0。`unzip -t` も0。
- 判定側の展開物（`checker93-doc/zipx/`・`nsisx/`）を `docs/BATCH92_ARTIFACTS.json` のメンバー記録と比べた。
  - ZIP: 28件・196,058,175 B。28/28 がパス・バイト・SHA-256 で一致し、余分・欠落は0件。Python `zipfile` の CRC 検査は異常なし。記録した CRC-32 とも28/28一致した。
  - NSIS: 31件・38,413,305 B。31/31 が一致し、余分・欠落は0件。

## 3. 受け入れ条件2: 固定索引23件

- 索引は23件・3,785,504 B。各件にパス・バイト・SHA-256・出所が記録されている。
- 判定側で7系統と比べ、いずれも23/23一致・余分0件だった（`compare.json`）。
  - 判定側の ZIP 展開物と NSIS 展開物の `licenses/`
  - 第92のステージ `target/batch92/packaging/stage/licenses`
  - 実装側の `zip-extracted/licenses`・`nsis-extracted/licenses`
  - `BATCH92_ARTIFACTS.json` の ZIP・NSIS メンバー記録
- 23行の SHA256SUMS 形式（`<sha256>  <path>\n`）の SHA-256 を再計算した。`1767a73d08bd68ec514bafaf0632b6acd09907aa77e9fe14cc7e7e0306fef707` で、索引と照合表の記載に一致した。
- 運用の明記: `docs/WINDOWS_CROSS_BUILD.md` の「第三者表示の固定索引と配布時の検証（第93）」に「**配布時は表示を再生成しない。** 固定索引と一致する保管済みの `licenses/` を複製し、ハッシュが一致することだけを確認する」とある。`verify` はネットワークを使わず、生成器も呼ばない（コードで確認）。実態と合っている。コマンド例のパスには留意2がある。

## 4. 受け入れ条件3: ドリフト検知

`tools/check_notices_drift.py` を全行読んだ。

- `verify DIR` は索引とディレクトリの全ファイルを比べる。`MISSING`・`EXTRA`・`CHANGED`（バイト数または SHA-256 の違い）を1行ずつ出し、1件でもあれば1、なければ0を返す。
- `regenerate` は次の順で処理し、最後に `verify` と同じ比較をする。外部コマンドが非0なら2を返す。
  - 新しい作業ディレクトリに、空の Cargo home と空の補完キャッシュを作る
  - 両 manifest を `cargo fetch --locked` する
  - 既存の `tools/windows_notices.py`・`tools/windows_native_notices.py` で生成する
  - リポジトリから7件を複製し、フォント表示1件を作る

### verify（オフライン、`checker93-doc/verify-tests.log`）

| 入力 | 終了値 | 出力 |
|---|---:|---|
| 判定側 ZIP 展開物の `licenses/` | 0 | 23/23 一致 |
| 判定側 NSIS 展開物の `licenses/` | 0 | 23/23 一致 |
| 第92ステージ（読み取りのみ） | 0 | 23/23 一致 |
| 複製の `native/gcc-COPYING3` に1バイト追加 | 1 | `CHANGED` 1件（35,147→35,148 B） |
| 複製の `crates/gaps.tsv` の1ビットを反転（サイズ同じ） | 1 | `CHANGED` 1件（SHA-256 だけ相違） |
| 複製から `LICENSE` を削除 | 1 | `MISSING LICENSE` |
| 複製に `EXTRA.txt` を追加 | 1 | `EXTRA EXTRA.txt` |
| 変更・欠落・余分を1件ずつ | 1 | 3件を列挙 |
| 空ディレクトリ／存在しないディレクトリ | 1／1 | `MISSING` 23件 |
| `gaps.tsv` の SHA-256 を改変した索引の複製で、正しい展開物を検査 | 1 | `CHANGED` 1件 |

### regenerate（オンライン）

| 実行 | 終了値 | 結果 |
|---|---:|---|
| 空キャッシュからのオンライン再生成（00:52:14〜00:52:46Z、開始時負荷 13.36。`checker93-doc/regen.sh`・`regen.log`） | 0 | 23/23 一致。Cargo home は crate 522件・791,938,544 B、補完原文は20件・9,140,507 B で、実装側の記録と同値 |
| 改変した索引の複製で、上の Cargo home と補完キャッシュを再利用 | 1 | `CHANGED crates/gaps.tsv` 1件 |
| 存在しない MinGW を指定し、キャッシュを再利用 | 2 | `regeneration failed` |
| `cargo` を PATH から外す（`checker93-doc/nocargo.log`） | **1** | `FileNotFoundError` の traceback で終了。留意1 |

- 再生成は crates.io と各配布元への HTTPS を使った。空キャッシュかつ完全オフラインでの再生成は対象外で、手順書もオンライン前提を明記している。
- 判定側で秘密情報・認証は使っていない。
- 再生成物は `checker93-doc/regen-work/notices-drift-113t9ekb/` にある。

## 5. 受け入れ条件4: フロントエンドの第三者依存

ログは `checker93-doc/step-diff-frontend.log`。

- `crates/office-web/ui` は11ファイル: `app`・`dom`・`sheets`・`templates` の各 `.ts`／`.js`、`index.html`、`style.css`、`tsconfig.json`。照合表の11件のバイト・SHA-256 と全件一致した。
- `import` 先は `./dom.js`・`./sheets.js`・`./templates.js` だけ。`require(` と動的 `import(` はない。
- `index.html` が読むのは `/style.css`・`/app.js`・`data:,`（アイコン）だけ。
- 11ファイルとも `http://`・`https://` の参照は0件。
- `style.css` に `@import`・`url(`・`@font-face` はない。`font-family` は利用者環境のフォント名（Noto/Yu/Hiragino、総称族）を指定するだけ。
- 出力 JS に `__awaiter`・`__extends`・`__assign`・`__generator` 等の補助関数はない。`tsconfig.json` の出力先は ES2022、`types: []`。
- `package.json`・`package-lock.json`・`yarn.lock`・`pnpm-lock.yaml`・`node_modules/`・`vendor/`・`.min.js`・`.min.css` は、Git の追跡ファイルと作業ツリーのどちらにもない。
- 配布物への入り方:
  - `office-web` は `.js` 4本・`index.html`・`style.css` を `include_bytes!` で埋め込む（`crates/office-web/src/http.rs:193-213`）。
  - デスクトップの `frontendDist` は `../office-web/ui`（`crates/office-desktop/tauri.conf.json:7`）。
- 回帰の `NODE_PATH`（`target/batch70/js-tools/node_modules`）は試験専用で、同梱品には入らない。
- 以上から「依存なし」の根拠は十分と判断した。

## 6. 受け入れ条件5: 回帰

判定側の実行は 2026-12-11T00:49:25Z〜01:29:54Z（Linux 全段）と 01:29:54Z〜01:34:55Z（Windows GNU clippy）で、全段が終了0。

- スクリプト: `/tank/userdata/codex-tmp/checker93-out/`（`env.sh`・`regress.sh`・`all.sh`・`cross.sh`）。実装側の手順と同じ構成で、出力先だけ判定側に分けた。
- 条件: `CARGO_BUILD_JOBS=2`・`RUST_TEST_THREADS=2`・`RAYON_NUM_THREADS=2`。`TMPDIR=/tank/userdata/codex-tmp/checker93-out/tmp`。
- キャッシュ: 第92判定側のオフライン Cargo キャッシュを判定側専用に複製した（`checker93-out/cargo`・`cargo-cross`）。`Cargo.lock` は変わっていない。
- 負荷の扱い: 各段の開始前に1分負荷が16以上なら待つゲートを置いた。開始時の負荷は 3.21〜13.78 で、待機は0回だった。失敗によるリトライも0回。
- 各段の開始・終了時刻、終了値、負荷: `checker93-out/logs/*.{start,end,rc,load-start,load-end}`

| 試験 | 成功 | 失敗 | 無視 | 時刻（UTC） |
|---|---:|---:|---:|---|
| 製品 workspace（release） | 360 | 0 | 0 | 01:00:47〜01:08:29 |
| デスクトップ GUI 有効 | 6 | 0 | 0 | 01:10:31〜01:15:16 |
| デスクトップ GUI 無効 | 6 | 0 | 0 | 01:15:16〜01:15:47 |
| 共同編集 | 79 | 0 | 0 | 01:17:14〜01:19:24 |
| Python サービス | 39 | 0 | 0 | 01:20:07〜01:29:54 |
| ブラウザー | 5 | 0 | 0 | 01:19:58〜01:20:07 |
| スキーマ JS | 2 | 0 | 0 | 01:19:57〜01:19:58 |
| **合計** | **497** | **0** | **0** | |

- 集計は判定側で別に書いたスクリプト（`/tank/userdata/codex-tmp/checker93-scripts/count.py`）で行った。結果は `checker93-out/count.json`。
- 製品の `--list` は360件で、実行数と一致した。
- 試験名は、第92判定側（`checker92-out/logs`）と第93実装側（`target/batch93/regression/logs`）の両方と比べ、7スイートとも追加・欠落0件だった。
- Python サービスは `Ran 39 tests`・`OK`、`FAIL`・`ERROR`・`skipped` は0件。39件の `ok` のうち3件は、HTTP ログ等の出力が間に入ってから `ok` が出ている（集計は unittest の要約で数えた）。
- fmt: 製品・デスクトップ・共同編集の3構成とも出力 0 B・終了0。
- clippy（`-D warnings`）: 次の6構成で、終了0・`warning`／`error` 行0件。
  - Linux 4構成: 製品 workspace、デスクトップ GUI 有効・無効、共同編集
  - Windows GNU 2構成（`x86_64-pc-windows-gnu`・release）: 製品3本は 01:29:54〜01:31:49Z、デスクトップは 01:31:49〜01:34:55Z。`cross.sh`、`logs/cross-clippy-*.log`
- HTTP スモーク: `weekly-report.jmd`・`invoice.jsheet`・`proposal.jslide`・`empty-notes.jslide` の4文書。GET と POST は200で、編集後の無変更 POST はバイト一致した（4/4）。
- 判定側の release バイナリ（`checker93-out/runtime/SHA256SUMS`）:
  - office-mcp `29c5ec61…`
  - office-web `f5bcd7b7…`
  - office-inspect `00c92b2e…`

## 7. 受け入れ条件6: 記録と push

- WORKLOG 第93節の数字は、判定側の実測と照合して全件一致した。
  - 同梱品2本のバイト・SHA-256、展開28件・31件
  - 索引23件・3,785,504 B・`1767a73d…`
  - 再生成の crate 522件・791,938,544 B、補完20件・9,140,507 B
  - 改変時の終了値1、生成失敗の終了値2
  - 回帰497件の内訳、fmt 0 B、clippy 警告0、HTTP スモーク4文書
  - 新規ファイルのバイトと SHA-256、前提の 1,088,695 B・`1167b2a6…`
- 照合表 `docs/BATCH93_ARTIFACTS.json` の数字も同様に一致した。
- 実装側の照合票 `target/batch93/push-verification.json` は、`5912cb2` での三者一致を記録している。判定側の開始時の実測とも一致した。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG の「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成は行っていない
  - 手順書: 末尾の「送付前の要対応と実機確認」表（Rust の許諾、MPL のソース、MinGW-w64／Cephes／Wine、GCC 例外）。`Office Editor`・`org.example.office-editor`・`0.1.0` は仮置きと明記。Windows 実機での DLL 解決・起動・インストール・GUI 操作は「いずれも未実施」
  - 再生成がオンライン前提であることの明記
- 「表示を固定・検証できる」ことを「送付してよい」と読み替える記述は、第93の追加分にない。

## 8. push 後の三者一致

- 判定書作成前（2026-12-11T01:35:13Z、`/tank/userdata/codex-tmp/checker93-out/prepush.txt`）: `ls-remote`・fetch 後の `origin/main`・判定側 HEAD は、いずれも `5912cb242aea2c2093e27142087c83852ca39a72`。作業ツリーの差分は本書だけ。
- 本書は、判定側クローンから `docs/REVIEW_BATCH93.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker93-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **生成失敗の終了値が2にならない経路がある。**
   - 手順書と docstring は「2 = 生成に失敗した」とする。ただし `regenerate` は、外部コマンドの非0終了しか2に変換しない。
   - 再現手順: `cargo` が PATH にない環境で `regenerate` を実行すると、`subprocess.run` の `FileNotFoundError` が traceback になり、終了値は1になる。判定側の実測は `env PATH=/usr/bin:/bin python3 -I -B tools/check_notices_drift.py regenerate --mingw /nonexistent --loader /nonexistent.dll --work-parent …` で、終了1。
   - 同様に、リポジトリ内の複製元の欠落や、フォント表示の件数違い（`ValueError`）でも1になると読める（コード読み）。
   - この場合、差分ありの1と区別できない。0 を誤って返す経路は見つからなかった。このため受け入れ条件（差分ありで非ゼロ、差分なしで0）は満たす。
   - 次の修正機会で `regenerate` 内の例外も2へ変換することを勧める。
2. **配布時検証のコマンド例のパス。**
   - 手順書の例は `python3 -B "$B89_CLONE/tools/check_notices_drift.py" verify …`。
   - 同じ手順書の第92再現手順は、`B89_CLONE` を `docs/BATCH92_ARTIFACTS.json` を追加したコミット `0c79142` に固定する。そこには `tools/check_notices_drift.py` と `docs/THIRD_PARTY_NOTICES_INDEX.json` がない（`git ls-tree 0c79142 tools/` で0件）。
   - その手順どおりに進めると、検証コマンドが見つからない。`5912cb2` 以降のクローンを指定する旨を書き足すことを勧める。
3. 索引 `docs/THIRD_PARTY_NOTICES_INDEX.json` の `description` に `tools/check_notices_drift.py --verify` とある。実際のサブコマンドは `verify`（`--` なし）。
4. 本判定の照合は第92同梱品の固定値（ハッシュ・件数）にとどまる。表示内容が許諾条件を満たすか、送付してよいかは、第92判定と同じく担当者・法務の確認事項として残っている。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker93-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker93-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`
  - 集計: `count.json`
- 同梱品照合・索引・ドリフト検知: `/tank/userdata/codex-tmp/checker93-doc/`
  - ログ: `step1.log`・`compare.json`・`step-diff-frontend.log`・`verify-tests.log`・`regen.log`・`regen-variants.log`・`nocargo.log`
  - 生成物: `SHA256SUMS`・`zipx/`・`nsisx/`・`vt/`・`regen-work/`・`regen-work2/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker93-scripts/`（`compare.py`・`count.py`）
