# 第90バッチ 独立判定（D-013 チェッカー）

## 判定

**NG**

第90バッチは、第89独立判定 NG の修正バッチである。判定の物差しは次のとおり。

- 監督側の指示書 `docs/BATCH90_INSTRUCTIONS.md`（受け入れ条件1〜7）
- 決定台帳の D-010・D-013・D-017・D-030
- 第89判定書 `docs/REVIEW_BATCH89.md`（指摘1〜3と「修正バッチで直す範囲」）
- 判定指示書（共有ツリー `target/batch90/REVIEW_INSTRUCTIONS.md`）の検証項目1〜7

生成物そのものは、判定側の測り直しで実装側の記録と合った。

- 未署名 NSIS: 判定側でも3回とも終了0。中身29件は実装側の保管版と全件一致した。
- 第三者表示: 判定側の空キャッシュからの再生成が、実装側の同梱品と全21ファイルでバイト一致した。
- ZIP: 判定側で再作成した ZIP が、実装側の ZIP（26件、106,141,716 B）とバイト一致した。
- 全回帰: 判定側の実行は 497件中496件成功・1件失敗だった。製品 release の `plugin_hardening_serializes_case_variant_registrations` が、全回帰の中で1回失敗した。単独では11回とも成功し、原因は確定していない（指摘B）。fmt 3構成の差分0、clippy 4構成の警告0、HTTP スモーク4文書は満たした。

しかし、**手順書に書かれた第三者表示の生成手順の一部が、書かれたとおりには通らない**。

- 手順書は「空の CARGO_HOME を使う場合」の代替として、`cargo fetch --locked --target x86_64-pc-windows-gnu` の2行を示している。判定側でこのとおりに実行すると、`tools/windows_notices.py` の中の `cargo metadata --offline` が `failed to download errno v0.3.15`（デスクトップは `async-channel v2.5.0`）で終了101になり、生成が止まった。
- 「第90の出荷物を再現する」経路（第89 ZIP の再利用。クロスビルドをしない）では、温まったキャッシュがない。このため、もう一方の `cp` の経路も空のキャッシュを複写するだけになり、同じく止まる。
- 実装側は温まったキャッシュ（第89の 758 crate）を複写する経路だけを実行していた。代替の2行は未実行のまま、通る手順として書かれている。

さらに、**判定側の全回帰で製品の試験1件が失敗した**（指摘B）。製品の同時登録の試験 `plugin_hardening_serializes_case_variant_registrations` が、高負荷下の全回帰で1回失敗し、497件中496件成功だった。単独では11回とも成功し、原因は確定していない。第90に製品コードの差分はないため、第90の退行ではない。それでも、判定指示書の「497件すべて成功」を判定側の実測で満たさない。

第89判定の指摘1・3は解消した。指摘2は、同梱物と記録は解消したが、生成手順の再現性が手順書のとおりには成り立たない（下の指摘A）。受け入れ条件3（生成手順の再現性が記録から追える）、指示書の「生成手順は手順書に書き、再生成して同じ結果になることを確認する」、D-010（初めての人が追える）を満たさない。

### 第89判定の指摘ごとの結論

| 第89の指摘 | 結論 | 根拠（判定側の実測） |
|---|---|---|
| 指摘1: NSIS の可否 | **解消** | 実装側の6回の記録は一次証拠と一致した。判定側の3回も、すべて終了0で生成できた。WORKLOG 第90節と手順書は、SIGBUS を「再現しない一時的な失敗。原因未確定」と条件つきで訂正した。「生成できない」という一般化と、別環境・実機・Actions への誘導は残っていない |
| 指摘2: 第三者許諾表示 | **未解消**（手順の再現性） | 331件の全件性、表示の中身、欠けの明記、ZIP・NSIS への同梱、WebView2・MinGW の出典と送付前の要対応は満たす。ただし、手順書の空キャッシュ経路は通らない（指摘A） |
| 指摘3: 手順書の前提 | **解消** | node の版・所在と CLI の node 依存、rustc・rustup の所在、7-Zip の起動方法、成功時の元 EXE の扱いの4点が明記され、実物と一致した |

### 検証項目ごとの結果

| 検証項目 | 結果 |
|---|---|
| (1) 起点・差分・指示書 | 満たす。祖先は `eddd5c4` → `50a65e4` → `1d95aa8`。指示書だけが先に記録されている。差分は5ファイルで、`push-verification.json` と一致した。製品コードの差分はない。WORKLOG は起点の 1,050,472 B が先頭とバイト一致した |
| (2) 指摘1（NSIS） | 満たす。上の表のとおり |
| (3) 指摘2（第三者表示） | **満たさない**（指摘A）。それ以外の内容は満たす |
| (4) 指摘3（手順書の前提） | 満たす。Bash 10ブロックはすべて `bash -n` を通った。ただし、ブロック8の代替経路は実行すると通らない（指摘A） |
| (5) EXE 再利用 | 満たす。4本とローダー DLL は第89 ZIP の同名品とバイト一致した。第89判定で検証済みの PE 値と同じである |
| (6) 回帰と挙動不変 | **満たさない**（指摘B）。判定側の全回帰は 497件中496件成功・1件失敗だった。単独の再実行では11回とも成功した。残りの基準（試験名・件数の一致、fmt・clippy、HTTP スモーク、ワークフローサービス）は満たす |
| (7) WORKLOG・手順書・push | 数字は一次証拠と一致した。未確認を確認済みのように書いた箇所は、指摘Aの代替経路だけである。三者は `1d95aa8` で一致した |

## 1. 作業条件

- 開始は 2026-12-10T10:49:51Z。`git ls-remote` の main、fetch 後の `origin/main`、判定側クローンの HEAD は、いずれも `1d95aa8779185f6fb6460a62dee5b4cb22be687a` だった（`target/checker90/start.txt`）。
  - GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker90` に新しくクローンした。
  - 作業ツリーの差分は0件だった。既存の checker90 クローンや `docs/REVIEW_BATCH90.md` はなかった。
- 共有ツリー `/tank/userdata/projects/ai-native-office-suite` では、Git の状態を変えていない。`git remote get-url`・`git log`・`git status` の読み取りだけである。
- 実装側証拠 `target/batch90/` は、読み取りだけに使った。
  - ZIP とインストーラーの展開先は、判定側の `target/checker90/` である。
- 判定側が読み取りで使った既設物は次のとおり。いずれも `target/batch90/` の外にある。
  - 第89判定側の道具一式 `ai-native-office-suite-checker89/target/checker89/winx/tools/`（私有 Rust、MinGW・NSIS・7-Zip の展開先。deb の SHA-256 は第89判定で実装側と一致済み）
  - 共有ツリーの Tauri CLI `target/checker68/tools/tauri-cli`
  - 第89 ZIP `target/batch89/packaging/batch89-windows-x64-unsigned.zip`（手順書のブロック6が指すもの）
  - 回帰用の `target/checker62/cargo`、`target/batch62/env.sh`、`target/batch63/tools`、`target/batch70/js-tools`、`target/batch18/venv`
- 判定側の出力は次の場所に置いた（すべて追跡外）。
  - `target/checker90/`（ログ・スクリプト・生成物・照合結果）
  - `/tank/userdata/codex-tmp/checker90-bundle`（NSIS 用の detached worktree、`1d95aa8`）
  - `/tank/userdata/codex-tmp/checker90-tmp`（TMPDIR）
- 長い段には `timeout` と `stdin=/dev/null` を付けた。開始・終了時刻、終了コード、load average を各段の `.start`・`.end`・`.rc` と各試行の `start`・`end`・`exit-code` に残した。
- マシンは可視 CPU 8、メモリ 61 GiB（開始時の空き約 8 GiB、スワップは満杯）。期間中の load average（1分）は 68.83〜105.85 だった（60秒ごとの記録は `target/checker90/load.txt`）。
- sudo、システム全体への導入、ライセンスへの代理同意、秘密情報の使用はしていない。取得は crates.io（Cargo、lockfile のチェックサムで照合）と、スクリプトに SHA-256 が固定された公開資料の HTTPS 取得だけである。

## 2. 起点・差分・指示書（検証項目1）

記録は `target/checker90/log/ancestry.txt`。

- `50a65e4` の親は `eddd5c4`、`1d95aa8` の親は `50a65e4` である。
- `eddd5c4..50a65e4` の差分は、`docs/BATCH90_INSTRUCTIONS.md` の新規1件（+53行）だけである。指示書が先に記録されている。
- 指示書の SHA-256 `ee4407dc…6a39b` は、作業ツリー・`50a65e4` の Git オブジェクト・監督側原本の3つで一致した。
- `50a65e4..1d95aa8` の差分は5ファイルで、`push-verification.json` の `changed_since_instructions` と一致した。
  - `WORKLOG.md`（+50）
  - `docs/BATCH90_ARTIFACTS.json`（新規 +724）
  - `docs/WINDOWS_CROSS_BUILD.md`（+158/−73）
  - `tools/windows_native_notices.py`（新規 +106）
  - `tools/windows_notices.py`（新規 +254）
- 製品コード（`crates/`、`Cargo.toml`・`Cargo.lock`、`services/`、`experiments/`）の差分はない。
- `git show eddd5c4:WORKLOG.md` の 1,050,472 B は、新しい WORKLOG（1,060,833 B）の先頭とバイト一致した（`cmp -n`）。第90節の追記だけで、過去節は書き換えられていない。
- 差分は全件読んだ。

## 3. 指摘1（NSIS）の解消（検証項目2）

### 3.1 実装側の6回の記録と一次証拠

`target/batch90/nsis/{raw,cli,with-notices}-{1,2}/` の `start`・`end`・`exit-code`・`installer.bytes`・`installer.sha256`・`stub.txt` を読んだ。

- 6回すべてで、WORKLOG 第90節の表と一致した。
  - 開始・終了時刻
  - 開始時の load average（例: 失敗時スクリプト1は 80.54 / 76.56 / 76.57、表示同梱 CLI 2は 85.52 / 84.54 / 81.38）
  - `/tmp` の空き（開始 → 終了）
  - 終了0
  - 生成物のバイト数（7,010,820 ×2、7,011,772、7,010,069、7,121,172、7,124,429）
- 各回の入力 EXE は、前後で同じハッシュだった。
  - 失敗時スクリプトは `eed17d1b…`
  - CLI は `07fc5d74…`
- 3条件それぞれで2回ずつ試行しており、1回の結果で一般化していない。
- 試行スクリプト `nsis/trial.sh` は、`strace -e trace=openat,lseek,write,writev,pwrite64,ftruncate,fallocate,mmap,munmap` で各回をトレースしている。第89判定が求めた `write`・`ftruncate`・`fallocate` を含む。

### 3.2 判定側の独立試行

手順書の NSIS ブロック（ブロック9）を、次の読み替えで3回実行した（`target/checker90/pkg90b.sh`、ログ `log/pkg90b.log`、各回 `pkg/nsis-trial-{1,2,3}/`）。

- 読み替え1: `B90` を `target/checker90/pkg` にした。
- 読み替え2: `B89` を第89判定側の `winx` にした。
- 読み替え3: `bundle_tree` を `/tank/userdata/codex-tmp/checker90-bundle` にした。
- 入力の単体 EXE は、手順書のブロック6で第89 ZIP から取り出した複写である。元の EXE と実装側証拠は変更していない。

| 試行 | UTC 開始〜終了 | 開始時 load average | `/tmp` の空き B（開始 → 終了） | 終了 | 生成物 B | SHA-256 | 展開件数 |
|---|---|---|---:|---:|---:|---|---:|
| 1 | 10:59:47〜11:00:47 | 97.73 / 94.05 / 85.92 | 6,996,537,344 → 6,996,537,344 | 0 | 7,121,935 | `419eafd7…` | 29 |
| 2 | 11:00:52〜11:01:48 | 90.09 / 92.59 / 85.97 | 6,996,525,056 → 6,996,504,576 | 0 | 7,123,648 | `c5eaf186…` | 29 |
| 3 | 11:01:55〜11:02:31 | 87.23 / 91.58 / 86.06 | 6,996,504,576 → 6,996,500,480 | 0 | 7,118,094 | `d991fec0…` | 29 |

- 3本とも次のとおりだった。
  - `file`: PE32 / Intel i386 / Nullsoft Installer self-extracting archive
  - `objdump -p`: Security Directory は `00000000 00000000`（未署名）
  - 7-Zip の `l -slt`: `Method = LZMA:23`、`Solid = +`、`SubType = NSIS-3 Unicode`
- 成功後、`CARGO_TARGET_DIR` の元 EXE は単体品と `cmp` で一致した。CLI は元 EXE を元に戻している。
- 展開した29件の SHA-256 一覧は、3回とも同じだった。実装側の保管版（`packaging/Office Editor_0.1.0_x64-setup.exe`）の展開物とも全件一致した（`instcheck/impl-contents.sha256`）。
- インストーラーのバイト列は、毎回わずかに異なる。実装側の同構成2回（7,121,172 / 7,124,429 B）も同様である。中身は同じなので、差は NSIS のヘッダ側にあると見るが、内訳は特定していない。可否の判断には影響しない。
- 生成された `installer.nsi` には、`INSTALLWEBVIEW2MODE "downloadBootstrapper"` がある（`tauri.conf.json` に指定はなく、Tauri の既定）。手順書の「Runtime 不在時にブートストラッパーを取得する設定」と合う。

### 3.3 実装側の保管版インストーラー

判定側で読んだ結果は `target/checker90/instcheck/` にある。

- 7,124,429 B、SHA-256 `5b315a2f30f264c53c7cf4ba787ac29fe2ffc51cd72caa9cfff5fc90866eb1dc`。記載と一致した。
- PE32（Magic `0x10b`）/ i386 スタブで、Security Directory は0（未署名）だった。
- 7-Zip で展開した29件の内訳:
  - `$PLUGINSDIR/` の補助6件
  - `office-desktop.exe`
  - `WebView2Loader.dll`
  - `licenses/` 21件
- `licenses/` 21件は、ZIP の `licenses/` と `diff -r` で一致した。インストーラー側にも同じ表示が入っている。
- 同梱の `office-desktop.exe` は、単体品 `07fc5d74…` と3バイトだけ異なる。違いは `__TAURI_BUNDLE_TYPE_VAR_UNK` → `…_NSS` である。`WebView2Loader.dll` はバイト一致した。
- 7-Zip の SubType には `BadCmd=13` が付く。これは第89判定側の CLI 生成品や、実装側の表示なし版にも同じく出る。7-Zip の解析上の表示であり、本バッチ固有ではない。

### 3.4 記述の訂正

- WORKLOG 第90節は、第89節を書き換えていない。第89節の「生成できなかった」を「07:11〜07:14 UTC の観測に限る」「今回再現しなかった一時的失敗であり、根本原因は未確定」と訂正している。
  - tmpfs やメモリとの因果は「推測にとどまる」と明記している。
  - 別環境手配という次の一手は「取り下げた」と明記している。
- 手順書は、NSIS を通った手順として書き直している。再発時の切り分け（時刻・負荷・`df -B1 /tmp`・`write`/`ftruncate`/`fallocate` を含む strace）も書いている。
- 両文書を `生成できな|不可|別環境|Actions|道具の実行環境` で検索した（`log/claims.txt` の前段）。「生成できない」という一般化や、別環境・実機・Actions への誘導は残っていない。
- 代替 ZIP は「CLI 3本も必要な場合やインストーラーを使わない場合の選択肢」と位置づけられた。配布候補とするには「末尾の条件確認が必要」という条件がついている。
- 本判定は、Windows 実機での起動・インストール・操作を確認していない。手順書・WORKLOG も「未実施」と明記している。

## 4. 指摘2（第三者許諾表示）（検証項目3）

### 4.1 対象 crate の全件性

判定側の独自スクリプト `target/checker90/licenses/count.py` で数え直した（実装側のツールとは別のコード）。

- 方法: `cargo metadata --filter-platform x86_64-pc-windows-gnu --locked --offline` で、4本から通常依存（`kind = null`）の辺をたどった。
- 結果: MCP 194、inspect 126、web 126、GUI 286、和集合 **331件**（`licenses/count.txt`、`third-party-90.json`）。
- この331件は、次の2つと名前・版・許諾式が全件一致した。
  - 第89判定側の一覧（`checker89/licenses/third-party.json`）
  - 実装側の `licenses/crates/index.json`
- `index.json` の `lockfiles` の SHA-256 は、判定側クローンの `Cargo.lock`（`a83d4f78…`）と `crates/office-desktop/Cargo.lock`（`f5657968…`）に一致した。

### 4.2 表示の中身と欠けの明記

実装側の同梱品を `licenses/bookcheck.py` で照合した（`licenses/book-check.txt`）。

- `index.json` の331件それぞれについて、次を確認した。
  - `THIRD-PARTY-NOTICES.txt` に見出し（名前・版・許諾式）がちょうど1回ある。
  - 本文の区間613件の位置・長さ・SHA-256 が、すべて原文と一致した。
- 本文を1件も持たない crate はない。
- crate 内で本文を特定できなかった11件はすべて記録されている。
  - 8件は、補完元（上流の版固定 URL、Mozilla の MPL、既存の krilla 原文）つきで補われた。
  - 残る3件（`brotli-decompressor 6.4.2` の MIT、`dunce 1.0.5` の Apache-2.0・MIT-0、`ident_case 1.0.1` の Apache-2.0）は「text still unconfirmed」として明記されている。
- 明示の著作権者を特定できなかった45件も、個別に明記されている。
- 欠けの記録は3か所にあり、相互に一致した。
  - `gaps.tsv` の75行
  - 本の `CHECK:` 75行
  - `docs/BATCH90_ARTIFACTS.json` の一覧
- 欠けを黙って落とした crate はない。

### 4.3 判定側の再生成と決定性

手順書のブロック5・6・8を、判定側の出力先で実行した（`pkg90.sh` → `pkg90b.sh`）。

- 公開資料の `blobs` は空から開始し、HTTPS で取得した。取得物はスクリプトに固定した SHA-256 で照合された。結果は 10件、9,051,738 B で、WORKLOG の値と同じだった。
- CARGO_HOME は空から開始した（4.4 を参照）。
- 2回生成した結果（`stage/licenses` と `repeat`）は、`diff -r` で全ファイル一致した。
- 判定側で生成した `licenses/`（21件）は、実装側 ZIP の `licenses/` と `diff -r` でバイト一致した（`licenses/regen-compare.txt`）。
- 決定性は確認できた。

### 4.4 手順書の空キャッシュ経路（指摘A の実測）

記録は `target/checker90/fetchprobe/probe.txt` と `log/pkg90.log`。

- **プローブ1（手順書の代替2行）**
  - 空の CARGO_HOME で、手順書の `cargo fetch --locked --target x86_64-pc-windows-gnu`（2 manifest）を実行した。いずれも成功し、367件を取得した。
  - その後、`windows_notices.py` の `cargo metadata --offline` が終了101になった（`failed to download errno v0.3.15`、デスクトップは `async-channel v2.5.0`）。スクリプトは Traceback で止まった（`log/pkg90.rc` = 1）。
  - 取得物（`targeted-fetch-crates.txt`）に `errno`・`async-channel` はない。
- **プローブ3（空のキャッシュの `cp`）**: ブロック1は `$CARGO_HOME` を作るだけで crate を取得しない。この空のキャッシュに対する `cargo metadata --offline` は、`no matching package named chrono` で終了101になった。
- **プローブ2（Windows 向けクロスビルドで満たしたキャッシュ）**: 第89判定側のキャッシュ（424件）の複写では、両 manifest とも終了0だった。
- **プローブ4（判定側の回避）**: 同じ CARGO_HOME に `cargo fetch --locked`（`--target` なし）を足した（計522件）。生成は終了0で、結果は 4.3 のとおり実装側とバイト一致した。
- 実装側の `doc-check/block-08.sh` は、温まった第89キャッシュ（758件）の `cp` だけを実行していた。代替2行はコメントのまま、未実行である。

## 5. ZIP（検証項目3）

`target/checker90/zipcheck.py`（Python の `zipfile`・`zlib.crc32`）で、実装側の ZIP を照合した（結果は `zipcheck/impl-zip.txt`）。

- 106,141,716 B、SHA-256 `a4761e20d90a351c740a045bde88f264d5ffba8500ba78086256cdd981a325c9`。
- `testzip` は異常なし。26件すべてで、次が `docs/BATCH90_ARTIFACTS.json` と一致した。
  - 格納された CRC
  - 再計算した CRC-32
  - サイズ
  - 展開後の SHA-256
- 展開後の合計は 196,019,431 B だった。
- 判定側が手順書のブロック10で作り直した ZIP（`pkg/batch90-windows-x64-unsigned.zip`）は、同じ 106,141,716 B・同じ SHA-256 で、実装側とバイト一致した。
  - 7-Zip の `t` は `Everything is Ok`、`Files: 26` だった。
  - 7-Zip の展開物と stage の `sha256sum -c` は、26件すべて OK だった。

## 6. WebView2Loader.dll と MinGW の記録（検証項目3）

- `windows_native_notices.py` は、版固定の NuGet パッケージ `microsoft.web.webview2.1.0.3800.47.nupkg`（SHA-256 `56c9f26b…` を照合）を判定側でも取得した。
  - その `runtimes/win-x64/native/WebView2Loader.dll` は、同梱 DLL とバイト一致した（一致しなければ例外で止まる作り）。
  - 判定側で nuspec を読んだ結果は、`version 1.0.3800.47`、`requireLicenseAcceptance false`、`license type="file"` → `LICENSE.txt` で、記載と一致した。
  - 同梱の `WebView2-SDK-LICENSE.txt` は BSD 型の条文で、バイナリ配布時の著作権・条件・免責の再掲と、名前の推奨利用の禁止を定める。手順書の要約と合う。
  - 出典 URL（nuget.org の版指定 License、Microsoft Learn の配布手順）は手順書に記載されている。
- MinGW-w64 13.0.0 の上流表示3件と GCC 13.2 の `COPYING3`・`COPYING.RUNTIME` は、版固定の URL と SHA-256 つきで `sources.json` に記録されている。
  - deb 由来の copyright 2件は、判定側の MinGW 展開先でも SHA-256 が一致した。
- 判定側の `x86_64-w64-mingw32-nm` でも、4本すべてに `__mingw_setusermatherr`・`___chkstk_ms`・`_Unwind_Resume` の定義（`T`）があった（`log/claims.txt`）。
- 確認できない点は、手順書の「送付前の要対応と実機確認」と WORKLOG 第90節の両方に「送付前の要対応」として明記されている。
  - 3 crate の選択ライセンスの本文
  - 45 crate の著作権者
  - Cephes・Wine 由来部分と GCC 例外の、個々の静的オブジェクトへの適用
- 配布候補の記述は、この条件つきである。
- ライセンスへの代理同意の形跡はない。`requireLicenseAcceptance` は false で、SDK は ZIP として読むだけである。

## 7. 指摘3（手順書の前提）（検証項目4）

判定側の実測は `target/checker90/log/prereq.txt`。

- (a) node: `/tank/userdata/.nvm/versions/node/v22.23.4/bin/node` は `v22.23.4`。CLI の先頭行は `#!/usr/bin/env node` である。
  - PATH に node がないと `env: 'node': No such file or directory`（終了127）で止まる。
  - node を足すと `tauri-cli 2.13.0` が起動する。
  - 手順書の前提表とブロック1・5は、版・所在・PATH 追加を明記している。
- (b) rustc・rustup: 最小 PATH では見つからない。`/tank/apps/tools/cargo/bin` に `rustc 1.100.0`・`rustup 1.29.3`・`cargo` がある。手順書の前提表とブロック1・5に明記されている。
- (c) 7-Zip: 展開先の `usr/bin/7z` は `exec /usr/lib/7zip/7z` のラッパーで、`not found` になる。展開先の `usr/lib/7zip/7z` は `7-Zip 26.00` として動く。手順書は `seven="$B89/tools/mingw/usr/lib/7zip/7z"` と理由を明記している。
- (d) 成功時の元 EXE: 判定側の3回とも、成功後の元 EXE は単体品と `cmp` で一致した（3.2）。手順書は「CLI 成功時は元 EXE が復元され…失敗してハッシュが変わった場合だけ…復元」「控えがない場合は…再リンク」と書いている。
- 手順書の Bash 10ブロックは、すべて `bash -n` を通った（`target/checker90/docblocks/bash-n.txt`）。
- ただし、ブロック8の代替経路は構文上は通るが、実行すると通らない（指摘A）。

## 8. EXE 再利用の妥当性（検証項目5）

- 判定側で第89 ZIP（SHA-256 `9c92781a…` を照合）から取り出した4本と `WebView2Loader.dll` は、第90 ZIP の同名品と `cmp` でバイト一致した（`log/exe-reuse.txt`）。
  - `office-mcp` `cd4d433b…`、`office-inspect` `24d07e85…`、`office-web` `7702f7b6…`、`office-desktop` `07fc5d74…`、DLL `86545b66…`
- 第90 ZIP には、従来の表示8件も同じく入っている。
- これらのハッシュは、第89判定側の PE 検査結果（`checker89/pe/impl-zip-pe.json`）と同じ値である。
  - PE32+、`0x8664`、証明書表・遅延インポート0、DLL 23/7/7/7本、SQLite 静的
- 再利用は WORKLOG（「Windows 用 EXE の再ビルドは0本」）と ARTIFACTS（`matched_batch89_entries: 13`）に記録されている。
- 再利用の前提として、`git diff --exit-code c47bf30 -- Cargo.toml Cargo.lock crates` が判定側でも空だった（ブロック6）。

## 9. 回帰と挙動不変（検証項目6）

判定側の全回帰は `target/checker90/all90.sh`（`step90.sh` の各段を順に実行）で、10:50:08〜12:16:19 に実行した。集計は `python3 target/checker90/count.py target/checker90/log <checker89 のログ>`（第89判定側の試験名と照合）。

| 系 | 成功 | 失敗 | 無視 | 試験名の一致 |
|---|---|---|---|---|
| 製品 release | **359** | **1** | 0 | 失敗1件を除き一致（360件の一覧は `product-list` で360） |
| デスクトップ GUI 有効 | 6 | 0 | 0 | 一致 |
| デスクトップ GUI 無効 | 6 | 0 | 0 | 一致 |
| 共同編集 | 79 | 0 | 0 | 一致 |
| ワークフローサービス | 39 | 0 | 0 | 一致（`Ran 39 tests in 1161.858s` / `OK`） |
| ブラウザー | 5 | 0 | 0 | 一致 |
| 公開スキーマ・決定台帳 | 2 | 0 | 0 | 一致 |
| 合計 | **496** | **1** | 0 | |

- 失敗した試験は `office-mcp` の `tests/stdio.rs` の `plugin_hardening_serializes_case_variant_registrations`（シナリオ `hardening/concurrent`）である。
  - `product-release` 段（11:01:56〜11:38:37、終了101）の `stdio` 試験バイナリで、130件中129件成功・1件失敗だった（`log/product-release.log` 373・451〜471行）。
  - 失敗箇所は `plugin_hardening_stdio.py` 63行の `assert … ["error"]["details"]["reason"] == "duplicate_plugin"` である。2セッションが大小違いの ID（`Race`・`rACE`）を同時に登録し、片方だけが成功した。ただし、負けた側の拒否理由が `duplicate_plugin` ではなかった。スクリプトが応答を出力しないため、実際の理由はログに残っていない。
  - この段の間、load average（1分）は 72.32〜95.60 だった。最初の数分は判定側の NSIS 試行（〜11:03）と重なっていた。
- 切り分け（`target/checker90/flake/`）
  - 63行の直前で負けた側の応答を出力するようにした複製 `diag.py` を作った（差分は `diff` で3行だけ）。同じ release バイナリ（`target/build/release/office-mcp`、SHA-256 `4211691…`）で、単独で10回実行した（12:18:07〜12:18:48、load 70〜73）。10回とも終了0で、負けた側は毎回 `duplicate_plugin` だった（勝者は `Race` が8回、`rACE` が2回）。`summary.txt`、`run1〜10.log`
  - `cargo test --release -p office-mcp --test stdio -- --exact plugin_hardening_serializes_case_variant_registrations` も、1回成功した（12:19:00〜12:19:15、`cargo-exact.log`）。
  - 実装側の回帰では、この試験は成功していた（製品 360件成功）。
  - 第90バッチに製品コードの差分はない（検証項目1）。したがって、第90で持ち込まれた退行ではない。しかし、高負荷下で同時登録が `duplicate_plugin` 以外で拒否される経路（製品側の競合か、試験側のタイミング依存か）が存在することを示す。判定側では原因を確定できなかった。
- 判定指示書は「497件がすべて成功し、失敗・無視0であること」と「自分の再実行結果を正とする」を求めている。判定側の実行はこれを満たさないため、指摘Bとする。既知の範囲外はワークフローサービスの負荷依存タイムアウトだけであり、この試験は含まれない。
- その他の基準は満たした。
  - fmt 3構成（製品・デスクトップ・共同編集）の出力は、すべて 0 B・終了0。
  - clippy 4構成（製品、デスクトップ GUI 有効・無効、共同編集）は、すべて終了0・`warning`/`error` 行0。
  - HTTP スモークは終了0で4文書（開発チーム週次報告・十一月分 点検業務請求書・点検アプリ導入提案×2）。
  - Linux 出荷用3本は再ビルドして第89判定側と同じハッシュ（`office-mcp` `1e014ba3…`、`office-inspect` `314b6d48…`、`office-web` `cc36ab12…`）。`ship-after.txt` は3本とも OK。

## 10. WORKLOG・手順書・push（検証項目7）

- WORKLOG 第90節には、次の項目がそろっている。
  - NSIS 再試行の条件と結果（6回の表）
  - 第三者表示の生成と同梱
  - ZIP・インストーラーの数字
  - 回帰結果
  - 送付前の要対応
  - 判断待ち（独立判定の手配、仮置きの製品名等）
- 照合して一致した数字:
  - NSIS 6回の時刻・負荷・空き・終了・バイト数
  - インストーラーと ZIP のサイズ・SHA-256・件数・展開後合計
  - 331件と製品別件数
  - 613区間、欠け11件・残3件・著作権者未特定45件
  - `blobs` の 9,051,738 B
  - サービスの `Ran 39 tests in 1623.646s` / `OK` と開始時負荷 74.22 / 74.53 / 76.03（`regression/logs/service.log`・`service-load.log`）
- 未確認のことを確認済みのように書いた箇所は、手順書の空キャッシュ経路（指摘A）だけだった。
- 実装側の照合票 `push-verification.json` は、`1d95aa8` で三者一致を記録している。判定側も開始時に同じ一致を確認した。判定書の作成前の再確認は、末尾の「push の照合」に記す。

## 指摘（NG の根拠）

### 指摘A: 第三者表示の生成手順が、手順書の空キャッシュ経路では通らない

- 該当箇所: `docs/WINDOWS_CROSS_BUILD.md`「lockfile から第三者表示を生成する」のブロック（199〜204行）
  - 「第89の温まったキャッシュを使う場合は…複写する」
  - 「空の CARGO_HOME を使う場合は上の cp に代えて次の2行を実行する」と `cargo fetch --locked --target x86_64-pc-windows-gnu …` の2行
- 再現手順
  1. 空のディレクトリを `CARGO_HOME` にする。
  2. 手順書の2行（`cargo fetch --locked --target x86_64-pc-windows-gnu --manifest-path …/Cargo.toml` と `…/crates/office-desktop/Cargo.toml`）を実行する。
  3. 同じブロックの `python3 "$B89_CLONE/tools/windows_notices.py" …` を実行する。

  結果は次のとおり。`cargo metadata … --offline --filter-platform x86_64-pc-windows-gnu` が `failed to download errno v0.3.15`（`attempting to make an HTTP request, but --offline was specified`）で終了101になり、スクリプトは Traceback で終了1になる（`target/checker90/log/pkg90.log`）。`cargo metadata` は対象外プラットフォームの依存（`errno`・`async-channel` など）も含めて全解決を読むが、`--target` 付きの `fetch` はそれらを取得しないためである。
- 同じ問題は、手順書の「第90の出荷物を再現する場合」（ブロック1 → 5 → 6 → 8。クロスビルドをしない）でも起きる。ブロック1は空の `$B89/tools/cargo-home` を作るだけなので、`cp` の経路でも空のキャッシュの複写になり、同様に終了101で止まる（プローブ3）。
- 実装側は、第89の温まったキャッシュ（758件）を複写する経路だけを実行していた（`target/batch90/doc-check/block-08.sh`）。代替2行は未実行のまま、通る手順として書かれている。
- 抵触
  - 第90指示書の対象2: 「生成手順（コマンド列と入力）は手順書に書き、再生成して同じ結果になることを確認する」
  - 受け入れ条件3: 「生成手順の再現性が記録から追える」
  - D-010: 初めての人が前提から追えること。未確認の手順を確認済みのように書かないこと。
  - 判定指示書の検証項目3: 手順書のコマンド列を判定側で再実行し、同じ結果になること
- 修正バッチで直す範囲
  1. 空のキャッシュから通る取得手順に直す。判定側では、`--target` を外した `cargo fetch --locked`（2 manifest）で生成が終了0になり、実装側とバイト一致した（プローブ4）。別の方法でもよいが、実行して確かめた手順だけを書く。
  2. ブロック1 → 5 → 6 → 8 の「出荷物を再現する」経路で、温まったキャッシュがない場合に何が要るか（ネットワーク接続を含む）を手順書に書く。
  3. 空の CARGO_HOME から、直した手順どおりに表示を再生成し、同梱品（21件）とのバイト一致を記録する。
  4. 生成物（ZIP・NSIS・表示）自体の作り直しは不要である。判定側の再生成で一致を確認済みである。

### 指摘B: 全回帰で、製品の同時登録の試験が1件失敗した（単独では再現しない）

- 該当: `crates/office-mcp/tests/stdio.rs` の `plugin_hardening_serializes_case_variant_registrations`（`plugin_hardening_stdio.py` の `concurrent`）
- 判定側の全回帰（load 72〜96）で1回失敗し、497件中496件成功になった。単独の再実行は11回とも成功した。負けた側の拒否理由は、失敗時のログに残っていない（9章）。
- 抵触: 判定指示書の検証項目6「497件がすべて成功し、失敗・無視0」。既知の範囲外（ワークフローサービスの負荷依存タイムアウト）には当たらない。
- 修正バッチで直す範囲
  1. 試験の失敗時に、両セッションの応答全体を出力するようにする。
  2. 高負荷下（並列の全回帰と同等）で繰り返し実行し、`duplicate_plugin` 以外の拒否理由を捕まえる。製品側の競合（大小違い ID の同時登録の直列化）か、試験側のタイミング依存かを切り分ける。製品側なら直し、試験側なら期待を直す。どちらも、根拠を WORKLOG に書く。
  3. 直した後に全回帰を再実行し、497件の全成功を記録する。

## 留意（NG の根拠ではない）

- インストーラーのバイト列は、同じ入力でも毎回わずかに異なる（中身29件は一致）。再生成したインストーラーは、ハッシュではなく展開後の一覧で照合する旨を手順書に書いておくと、初めての人が迷わない。
- Windows GNU 向け clippy は、実装側も判定側も今回は再実行していない。実装側は、第89のログを製品ソース・manifest・lockfile の一致とともに照合している（`logs/windows-clippy-baseline.json`）。判定側も (1) で製品コードの差分がないことを確認した。
- 判定側の作業領域は、`target/checker90/pkg` に約 1.47 GB（1,473,920,317 B） ある。Git には入れていない。不要になれば、判定側の判断で削除してよい。

## 判定用ログと生成物の所在

すべて `/tank/userdata/projects/ai-native-office-suite-checker90/target/checker90/` からの相対パス（追跡外）。

- `start.txt`: 開始時の三者
- `log/`: 回帰各段の `.log`・`.rc`・`.start`・`.end`、`ancestry.txt`、`prereq.txt`、`claims.txt`、`exe-reuse.txt`、`pkg90.log`（代替経路の失敗）、`pkg90b.log`（再生成・NSIS・ZIP）
- `load.txt`: 60秒ごとの load average
- `step90.sh`・`all90.sh`・`count.py`: 回帰ドライバーと集計
- `pkg90.sh`・`pkg90b.sh`: 手順書ブロック5・6・8・9・10の判定側実行
- `docblocks/`: 手順書の Bash 10ブロックと `bash -n` の結果
- `fetchprobe/`: CARGO_HOME の4条件のプローブ
- `licenses/`: 独立の再計数、本の照合、再生成の比較
- `pkg/stage/`・`pkg/repeat/`: 判定側で生成した表示（2回）
- `pkg/nsis-trial-{1,2,3}/`: NSIS 3回の記録・一覧・展開物
- `pkg/batch90-windows-x64-unsigned.zip`: 判定側で再作成した ZIP
- `zipcheck/`・`instcheck/`: 実装側 ZIP・インストーラーの照合と展開物
- `ship/`: Linux 出荷用3本と `SHA256SUMS`
- `flake/`: 指摘Bの切り分け（`diag.py`・`run1〜10.log`・`summary.txt`・`cargo-exact.log`）

## push の照合

- 判定書の commit 前（2026-12-10T12:20:59Z）に、`git ls-remote` の main、`git fetch` 後の `origin/main`、判定側クローンの HEAD が、いずれも `1d95aa8779185f6fb6460a62dee5b4cb22be687a` であることを再確認した。main は判定開始時から進んでいない。`docs/REVIEW_BATCH90.md` は origin/main に存在しなかった。
- この判定書だけを1コミットとして `1d95aa8` の上に作り、force なしで main に push する。
- push 後の三者（`ls-remote`・fetch 後の `origin/main`・HEAD）の一致は、`target/checker90/push-verification.txt` に記録する（判定書自身には自分のコミット ID を書けないため）。
