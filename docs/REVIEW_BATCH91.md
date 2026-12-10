# 第91バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

対象は main の `ea4b23386b0e8c0db351524fcf96c916a35c5902`（第91バッチ実装）。第90独立判定 NG（`docs/REVIEW_BATCH90.md`）の指摘A・Bの再判定を含む。実装側の記録（`target/batch91/`）は照合だけに使った。数字はすべて判定側の別クローン・別出力先で測り直した。

| 第90の指摘 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 指摘A: 空 CARGO_HOME の代替手順が通らない | **解消** | 手順書のブロック1→5→6→8をそのまま抜き出して実行し、終了0。ブロック8の直前の `CARGO_HOME` は0件、`blobs` も0件だった。再生成した `licenses/` は、第90 ZIP と 21/21件、計 3,746,760 B でバイト一致した |
| 指摘B: 同時登録試験が高負荷下で1回失敗 | **解消** | 全回帰は 497/497 成功。ロック保持の再現では、修正前は約5秒で `registry_storage` を返し、修正後は保持20秒まで `duplicate_plugin` を返した。試験の反復は 512/512 成功。リトライで失敗を成功扱いにする仕掛けはない |

## 1. 作業条件

- 判定用クローン: `/tank/userdata/codex-tmp/batch91-checker`（GitHub main のクローン。HEAD `ea4b233`、作業ツリーの差分0）。
- 判定側の出力先: `/tank/userdata/codex-tmp/checker91-out`（回帰）、`/tank/userdata/codex-tmp/checker91-doc`（指摘A）、`/tank/userdata/codex-tmp/checker91-probe`（指摘B）。
  - 実装側の `target/batch91/` は読み取りだけに使った。
  - 共有ツリーの Git 状態は変えていない。
- 並列度: Cargo は `CARGO_BUILD_JOBS=4`（デスクトップと共同編集は回帰スクリプトどおり2）、`RUST_TEST_THREADS=2`。
  - 回帰中のホストの1分負荷は 4.84〜29（各段の開始・終了の値は `checker91-out/logs/*.load-*`）。
- 回帰に使った道具: 実装側の回帰手順 `regress.sh` の各コマンドを、出力先だけ判定側に替えて実行した（`checker91-out/regress.sh`）。
  - 記録済みの fmt を飛ばす分岐は削除し、全段を実行した。
  - `CARGO_HOME` は実装側の回帰用キャッシュの複写を使い、オフラインで実行した。

## 2. 起点・差分・push（検証項目4）

- 祖先関係は `71b5463` → `ff0d16a`（指示書 `docs/BATCH91_INSTRUCTIONS.md` の1ファイルのみ） → `ea4b233` で、指示書が先に記録されている。
- `git diff --stat ff0d16a ea4b233` は次の4ファイルのみで、主張どおり。
  - `WORKLOG.md` +103
  - `crates/office-mcp/src/plugins/store.rs` +3
  - `crates/office-mcp/tests/plugin_hardening_stdio.py` +14/−6
  - `docs/WINDOWS_CROSS_BUILD.md` +8/−7
  - 合計 126 insertions / 15 deletions。
- WORKLOG の既存部分は変わっていない。
  - 現行 WORKLOG の先頭 1,060,833 B は `71b5463` の WORKLOG と `cmp` で一致した。
  - SHA-256 は `e2ab8a9e416d985612ae385e1126e4bc0795736e26492e0b763be3638b5f83a6` で、主張と一致した。
- push の三者一致は、判定開始時と判定書作成前の2回確認した。
  - `git ls-remote origin refs/heads/main` が `ea4b233…`。
  - fetch 後の `origin/main` が `ea4b233…`。
  - 実装側の納品クローン（`target/batch91/delivery-clone`）の HEAD が `ea4b233…`。
  - 判定側クローンの HEAD も `ea4b233…`。
  - `push-verification.json` の `changed_since_instructions` 4件と一致した。

## 3. 指摘A: 空キャッシュでの第三者表示の再生成（検証項目2）

### 手順書の記述

- `docs/WINDOWS_CROSS_BUILD.md` 157行は、第90の出荷物を再現する経路（ブロック1→5→6→8）について、次のように明記している。
  - 「空のキャッシュから進めるには crates.io の索引・アーカイブと、許諾文・SDK の配布元（GitHub、Mozilla、NuGet）への HTTPS 接続が要る」
- ブロック8では `--target` のない `cargo fetch --locked` を2 manifest に実行する（ネットワーク接続を使う取得）。その後、`windows_notices.py` の中で `cargo metadata --offline` を実行する。
- 193行は「初回は HTTPS で読み、2回目からは `blobs` の内容を再照合して使う」と書いている。
- 空キャッシュかつ完全オフラインで再生成できるという誤記はない。実行時の実態（下記）とも合う。
- 265行に、インストーラー本体のハッシュは試行ごとに変わり得ること、照合は展開後29件の相対パス・サイズ・各 SHA-256 で行うことが明記された（第90の留意を反映）。

### 判定側の実行

- 手順書の Bash ブロック1・5・6・8を正規表現でそのまま抜き出し、1本のスクリプトとして実行した（`checker91-doc/run.sh`、`run.log`）。
  - 差し替えたのは、ブロック1の先頭2行の `B89`・`B89_CLONE` と、`B90` の値だけ。いずれも判定側の新しい空ディレクトリを指す。
  - `env -i` で、最小限の環境から実行した。
- ブロック1は、GitHub からのクローンと `1d95aa8` への switch、rustup home の複製、ターゲットの追加、MinGW・NSIS・7-Zip の deb 10件の取得・展開まで、そのまま通った。
- 実行時間と終了状態: 15:28:46〜15:30:01 UTC、終了0。最後の `diff -r`（crates・native の2回生成）も差分0だった。
- ブロック8の直前の状態（スクリプト内で記録）: `CARGO_HOME_BEFORE_BLOCK8: 0 entries; blobs: 0`。
- 取得物は実装側の主張と一致した。
  - `cargo fetch` 2回で取得した公開 crate は 522件（`registry/cache` の件数）。
  - `blobs` は10件、9,051,738 B。
- 第90 ZIP（`target/batch90/packaging/batch90-windows-x64-unsigned.zip`、SHA-256 `a4761e20…25c9`）の `licenses/` と比べた。
  - 生成した `stage/licenses/` は、パス集合が一致し、21/21件で全バイトが一致した。合計は 3,746,760 B。
  - `find licenses -type f | sort | xargs sha256sum` の一覧の SHA-256 は `34b774acc561645568fb6ce6c5f86d2f775d0c5909eebc33c0edfcac8196b486`。実装側の `doc-check/licenses.sha256` と同じ値になった。

結論: 書かれた手順どおりに、空の CARGO_HOME と HTTPS 接続ありの前提で再現できた。ネットワークの前提も正しく書かれている。指摘Aは解消した。

## 4. 指摘B: 大小違い ID の同時登録（検証項目3）

### 修正の内容

- `plugins/store.rs` の `open(write=true)` で、書き込み接続を開いた直後、`synchronous=FULL` と `BEGIN IMMEDIATE` より前に、`busy_timeout(30s)` を設定する。
  - rusqlite 0.32.1 の既定値は5秒。署名用ストア（`signing/store.rs:40`）も同じ30秒である。
- 次の点は変わっていない。
  - 重複判定（`has_case_variant` と `INSERT … ON CONFLICT`）
  - トランザクション境界
  - 監査
  - エラーの形
- 試験 `concurrent()` の変更点:
  - assertion 群を `try/except` で包み、失敗時に両 ID の応答全体を標準エラーへ JSON で出す。
  - その後、例外を再送出（`raise`）する。
  - assertion の内容は変わっていない。再試行・ループ・期待値の緩和はない。
  - Rust 側の `stdio.rs` に変更はない（1回実行して終了コードを見るだけ）。

### 意図的に失敗させた場合の出力

`stored_rows` を偽の値に差し替えて `concurrent()` を実行した（`checker91-probe/forcefail.py`）。

- 標準エラーに `{"Race": {...ok:true...}, "rACE": {...reason:"duplicate_plugin"...}}` の全体が出力された。
- そのあと `AssertionError` で終了1になった。失敗は握りつぶされない。

### ロック保持による応答意味論の確認（判定側の独自プローブ）

`checker91-probe/lockprobe.py` で、外部の SQLite 接続が登録簿に `BEGIN IMMEDIATE` し、`Race` の行を挿入したまま N 秒保持した。その間に実プロセスの別セッションが `rACE` を登録し、保持を終えたら COMMIT した。

| バイナリ | 保持 | 後続の応答までの秒数 | 後続の理由 | 保存行 |
|---|---:|---:|---|---|
| 修正前（第90判定時の出荷用 `1e014ba3…`） | 1.0 s | 2.51 | `duplicate_plugin` | Race, Warm |
| 修正前 | 8.5 s | 5.04 | `registry_storage`（`database is locked`、`retryable:false`） | Race, Warm |
| 修正前 | 8.5 s | 5.03 | `registry_storage` | Race, Warm |
| 修正前 | 35 s | 5.02 | `registry_storage` | Race, Warm |
| 修正後（判定側ビルド `2d6004ba…`） | 1.5 s | 1.97 | `duplicate_plugin` | Race, Warm |
| 修正後 | 8.5 s | 8.91 | `duplicate_plugin` | Race, Warm |
| 修正後 | 8.5 s | 8.92 | `duplicate_plugin` | Race, Warm |
| 修正後 | 20 s | 20.28 | `duplicate_plugin` | Race, Warm |
| 修正後 | 35 s | 30.17 | `registry_storage`（`database is locked`） | Race, Warm |

（`checker91-probe/before.jsonl`・`after.jsonl`。負荷 11〜12）

評価:

- **機構は実在する。** 修正前は、競合する書き込みが5秒を超えてロックを持つと、負けた側は重複判定に到達しない。その結果、`duplicate_plugin` ではなく `registry_storage` を返す。
  - 第90の失敗箇所は 63行の reason の assertion で、片方の成功・片方の失敗という形だった。この機構と整合する。
  - 実装側の記録（8.5秒保持で修正前8回すべて `registry_storage`、修正後12回すべて `duplicate_plugin`）を、判定側の別の方法で再現できた。
- **保証の範囲は有限であり、手順書・WORKLOG はそれを正直に書いている。** 修正は待機の上限を5秒から30秒にしたものである。ロック保持が30秒未満なら、負けた側は必ず `duplicate_plugin` を返す。30秒を超えると、修正前と同じく `registry_storage` を返す（30.17秒で実測）。
  - どの場合も、保存行は1行のままで、データの整合は崩れない。`BEGIN IMMEDIATE` による直列化は待機時間に依存しない。
  - 上限のない待機はハングの危険があるため、有限の上限は妥当な設計である。正常な登録のトランザクションは数ミリ秒〜数百ミリ秒で終わる（下の反復の所要時間）。30秒の余裕は、第90の失敗時の負荷（72〜96）や実装側が測った負荷（最大113）での遅延を大きく上回る。
  - したがって、これは単なる先送りではなく、原因（5秒という短すぎる待機上限）に対する正当な修正と判断する。WORKLOG は「30秒を超えるロック保持は今回の測定範囲外」「第90の1回の直接原因は遡及して断定できない」と書いており、過大な一般化はしていない。
- 副作用:
  - 待機は書き込み接続だけに適用され、有限である。デッドロックの経路は増えない。`BEGIN IMMEDIATE` は先に RESERVED を取るため、読み取りから書き込みへの昇格によるデッドロックが起きない。
  - `sync_bundled` と解除の経路も同じ `open(write)` を通るため、同じく30秒まで待つ。
  - 製品挙動の変更はこの待機時間だけで、指示書の制約3（最小限の修正）に収まる。

### 試験の反復（判定側）

試験スクリプト本体 `plugin_hardening_stdio.py concurrent <判定側ビルド office-mcp>` をそのまま反復した。人為的な停止は入れていない。

| 組 | UTC | 並列 | 成功 / 試行 | 開始時1分負荷 |
|---|---|---:|---:|---|
| 1 | 15:35:14–15:40:22 | 4 | 256 / 256 | 13.79〜27.16 |
| 2 | 15:40:30–15:43:16 | 8 | 256 / 256 | 25.10〜28.98 |

（`checker91-probe/rep/results.txt`、`rep2/results.txt`。どちらも製品 release 回帰の実行と重なっている）

- 判定側の全回帰の中でも、`plugin_hardening_serializes_case_variant_registrations ... ok` だった。
- 判定側の負荷は、第90の失敗時（72〜96）より低い。その差は、上のロック保持プローブで決定論的に補った。
- 実装側の自然反復（修正前 576回、修正後 128回が全件成功）と、ロック保持の記録（`stress/summary.json`、`stress/diagnosis/*/observed.json`）は、WORKLOG の表と一致した。照合は次の項目で行った。
  - 各回の先行 ID・保持時間・`test_rc`
  - 修正前 before-case-1〜4 の `test_rc=1` と `registry_storage`
  - 修正後 after-case / exact-after-case の `test_rc=0`

指摘Bは解消した。

## 5. 全回帰・fmt・clippy（検証項目1）

判定側の実行は 15:28:03〜16:19:08 UTC で、全段が終了0（`checker91-out/all.log`、`logs/`）。

| 構成 | 成功 | 失敗 | 無視 |
|---|---:|---:|---:|
| 製品 release（`cargo test --release --offline --locked --workspace --no-fail-fast`） | 360 | 0 | 0 |
| デスクトップ GUI 有効 | 6 | 0 | 0 |
| デスクトップ GUI 無効 | 6 | 0 | 0 |
| 共同編集 | 79 | 0 | 0 |
| ワークフローサービス（`Ran 39 tests in 716.455s` / `OK`） | 39 | 0 | 0 |
| ブラウザー（node test） | 5 | 0 | 0 |
| 公開スキーマ・決定台帳（node test） | 2 | 0 | 0 |
| **合計** | **497** | **0** | **0** |

- 製品の `-- --list` は360件だった。成功した試験名の集合は、実装側の `regression/logs/product-release.log` の360件と完全に一致した。
- fmt は3構成（製品・デスクトップ・共同編集）とも終了0で、出力は 0 B。
- clippy（`-D warnings`）は Linux の4構成（製品、デスクトップ GUI 有効・無効、共同編集）とも終了0で、`warning` を含む行は0。
- Windows GNU 向けの clippy は、判定側では再実行していない。実装側が主張する残り2構成は、判定指示書でも Linux 4構成が最低線のため。
- HTTP スモークは終了0で、4文書を確認した（開発チーム週次報告・十一月分 点検業務請求書・点検アプリ導入提案×2）。
- 判定側でビルドした Linux 版のハッシュ: office-mcp `2d6004ba…`、office-web `8f067938…`、office-inspect `93b0f027…`（`checker91-out/runtime/SHA256SUMS`）。

## 6. 範囲外（NG の理由にしていない）

- Windows 実機での起動・インストール・操作確認。WORKLOG 第91節には「未実施」と明記されている。
- 署名。
- 空キャッシュかつ完全オフラインでの再生成。Cargo.lock には許諾本文がないため、構造的に不可能である。手順書はオンラインの前提を正しく書いている。

## 留意（NG の根拠ではない）

1. 読み取り専用の接続（`open(write=false)`、`published()` など）は、既定の5秒の busy timeout のままである。ロールバックジャーナル方式では、書き込み側のコミット中に読み取りが待たされる。極端な I/O 遅延が5秒を超えると、読み取りが `registry_storage` を返し得る。今回の試験と判定では観測していない。
2. 30秒を超えるロック競合では、`registry_storage` / `database is locked` が `retryable:false` で返る。一時的な競合として `retryable:true` にするかは、別途検討の余地がある（既存の仕様のまま）。
3. WORKLOG 第91節は、判断待ちの事項（TEXT の書式集合、LOOKUP の改名など）に触れていない。第91の指示書の受け入れ条件には含まれないため、指摘にはしない。

## 判定側の記録の所在

- 回帰: `/tank/userdata/codex-tmp/checker91-out/`（`regress.sh`、`all.sh`、`all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`）
- 指摘A: `/tank/userdata/codex-tmp/checker91-doc/`（`block{1,5,6,8}.sh`、`run.sh`、`run.log`、`start.txt`、`rc.txt`、`mine.sha256`、`zip90/`）
- 指摘B: `/tank/userdata/codex-tmp/checker91-probe/`（`lockprobe.py`、`before.jsonl`、`after.jsonl`、`forcefail.py`、`repeat.sh`、`rep/`、`rep2/`）

## push

この判定書だけを1コミットとして `ea4b233` の上に作り、force なしで main に push する。push の前に `ls-remote`・`origin/main`・HEAD がすべて `ea4b233` であることを確認した。
