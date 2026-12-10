# 第89バッチ 独立判定（D-013 チェッカー）

## 判定

**NG**

第89バッチは、dev-01（Linux）から Windows x64 向け未署名ビルドができるかを実測で確定させるバッチである。判定の物差しは次のとおり。

- 監督側の指示書 `docs/BATCH89_INSTRUCTIONS.md`（受け入れ条件1〜7）
- 決定台帳の D-010・D-013・D-017・D-030
- 判定指示書（共有ツリー `target/batch89/REVIEW_INSTRUCTIONS.md`）の検証項目1〜7

4本の Windows ビルド、PE と DLL、代替 ZIP の中身、全回帰497件、fmt・clippy は、判定側の測り直しで実装側の記録と合った。しかし、バッチの中心の結論の1つである **「未署名 NSIS インストーラーは生成できない」が、判定側では再現しなかった**。

- 同じ dev-01、同じ NSIS 3.10（deb の SHA-256 が一致）、手順書の Tauri CLI 手順そのもの（出力先だけ読み替え）で、未署名 NSIS インストーラーが終了0で生成できた。
- 実装側が失敗した生成スクリプトと、失敗時の入力 EXE（`eed17d1b…`）の複写でも、`makensis` は終了0で生成できた。

実装側の「当時の試行は SIGBUS で失敗した」という記録は、一次証拠と合っている。一方、WORKLOG と手順書は、この1回の失敗から次のように一般化している。

- 不足の別を「道具の実行環境（makensis の一時ファイル処理）」と分類した
- インストーラーの可否を「不可」として確定させた
- 次の一手を別環境・Windows 実機・Actions に向けた

これは実測と合わない。受け入れ条件3（インストーラーの可否の確定）と4（未確認のことを確認済みのように書かない）を満たさない。加えて、代替 ZIP を「身内ベータ候補」としているのに、同梱バイナリに静的リンクされた第三者の許諾表示が欠けている（下の指摘2）。

| 検証項目 | 結果 |
|---|---|
| (1) 起点・差分・指示書 | 満たす。祖先関係は `21562dd` → `eca59e6` → `c47bf30`。指示書の SHA-256 は原本と一致した。製品コードの差分は `_lock` への改名2行だけで、`tauri.conf.json` と全 manifest・lockfile は起点から不変 |
| (2) 棚卸しと再現手順 | 版・所在・容量は判定側の実測と一致した。Bash 6ブロックはすべて `bash -n` を通った。手順書どおりに道具を用意でき、ビルドも通った。ただし前提の書き漏れがある（指摘3） |
| (3) Windows x64 ビルド | 満たす。判定側の別クローン・別出力先で4本とも終了0。PE32+、`0x8664`、証明書表・遅延インポート0、DLL 7/7/7/23本、SQLite は静的。Windows GNU 向け clippy は2コマンドとも警告0 |
| (4) NSIS と代替 ZIP | **満たさない**。判定側では NSIS を2経路とも生成できた（指摘1）。ZIP の13件・CRC・ハッシュは記録と一致したが、第三者の許諾表示が欠けている（指摘2） |
| (5) 制約の遵守 | 満たす。sudo・システム導入・代理同意・秘密情報の使用の形跡はない。`makensis` の `/tmp` 匿名ファイルは RAM 上の tmpfs で、終了時に消える。残留物もなく、OS ドライブへの生成物配置には当たらない |
| (6) 回帰と挙動不変 | 満たす。判定側で497件がすべて成功し、失敗・無視は0。fmt は3構成で差分0、clippy は4構成で警告0、HTTP スモークも成功。Linux の出荷用3本は第88判定側の3本とバイト一致した |
| (7) WORKLOG・手順書・push | 数字は一次証拠と一致し、過去節の書き換えもない。ただし NSIS の結論と次の一手が実測と合わない（指摘1）。三者は `c47bf30` で一致した |

## 1. 作業条件

- 開始は 2026-12-10T07:51:33Z。`git ls-remote` の main、fetch 後の `origin/main`、判定側クローンの HEAD は、いずれも `c47bf30895ae5a670af2af90a6ae54d863939c49` だった（`target/checker89/start.txt`）。
  - GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker89` に新しくクローンした。作業ツリーの差分は0件で、既存の checker89 クローンや `docs/REVIEW_BATCH89.md` はなかった。
- 共有ツリー `/tank/userdata/projects/ai-native-office-suite` では Git 操作をしていない。`git remote get-url` と `git ls-remote` の読み取りだけである。
  - 実装側証拠 `target/batch89/` は読み取りと複写だけに使い、書き込んでいない。
  - 実装側の NSIS 用 worktree `/tank/userdata/codex-tmp/batch89-bundle` では、`git status`・`git diff`・`git rev-parse` で状態を読んだだけで、変更していない。
  - 手順書が指す共有ツリーの Tauri CLI（`target/checker68/tools/tauri-cli`）は、実行のために読み取りだけで使った。
- 判定側の出力は次の場所に置いた（すべて追跡外）。
  - `target/checker89/`（ログ・道具・ビルド出力・照合結果）
  - `/tank/userdata/codex-tmp/checker89-cross-src`（クロスビルド用の detached worktree、`c47bf30`）
  - `/tank/userdata/codex-tmp/checker89-bundle`（NSIS 用の worktree）
  - `/tank/userdata/codex-tmp/checker89-tmp`（TMPDIR）
- 長い段には `timeout` と `stdin=/dev/null` を付けた。開始・終了時刻、終了コード、load average を各段の `.start`・`.end`・`.rc` に残した。
- マシンは可視 CPU 8。期間中の load average（1分）は 64.15〜96.00 だった（60秒ごとの記録は `target/checker89/load.txt`）。

## 2. 起点・差分・指示書（検証項目1）

- `eca59e6` の親は `21562dd`、`c47bf30` の親は `eca59e6`。`21562dd..eca59e6` の差分は `docs/BATCH89_INSTRUCTIONS.md` の新規1件（+48行）だけで、指示書が先に記録されている。
- 指示書の SHA-256 `0c34594cc01bf22cb099ff7af2a24df367348396cdca97d14b7a5a600190f3de` は、作業ツリー・`eca59e6` の Git オブジェクト・監督側原本の3つで一致した。
- `eca59e6..c47bf30` の差分は3ファイルだった。
  - `WORKLOG.md`（+56）。起点の WORKLOG 全体が新しい WORKLOG の先頭とバイト一致し、第89節の追記だけである。
  - `docs/WINDOWS_CROSS_BUILD.md`（新規、+223）
  - `crates/office-core/src/snapshot.rs`（+2/−2）
- 製品コードの差分は `publish` の引数 `lock` → `_lock` と、`#[cfg(unix)] lock.sync_all()?;` → `_lock.sync_all()?;` の2行だけである。
  - 型 `&File`、借用期間、Unix の `sync_all()?` の位置（永続化成功後、`finalize` の前）は変わっていない。
  - 非 Unix の処理も変わっていない（同期呼び出しがコンパイルされないだけ）。
- 次の範囲で `git diff 21562dd c47bf30` は空だった。
  - `crates/office-desktop`（`tauri.conf.json` を含む）
  - ルートの `Cargo.toml`・`Cargo.lock`、各 crate の `Cargo.toml`
- `tauri.conf.json` は `productName = "Office Editor"`、`identifier = "org.example.office-editor"`、`version = "0.1.0"` のままである。手順書の「判断待ちと実機確認」と WORKLOG の要確認に、仮置きであることが明記されている。

## 3. 棚卸しと再現手順（検証項目2）

### 3.1 dev-01 の道具

判定側の実測（`target/checker89/log/inventory.txt`）は、手順書の前提表と一致した。

- ホスト・OS: `yokohama-dev-01`、Ubuntu 26.04.1 LTS、7.0.0-44-generic、x86_64
- Rust: rustup 1.29.3、rustc 1.100.0（`0ef1bc386`、LLVM 23.1.5）、Cargo 1.100.0
  - 既定の `~/.rustup` の導入済みターゲットは `wasm32-unknown-unknown` と `x86_64-unknown-linux-gnu`
  - 複製元の `/tank/apps/tools/rustup` は Linux のみ
- ホスト側: GCC 15.2.0、GNU ld / objdump 2.46、clang / clang-cl 21.1.8、file 5.46、Python 3.14.4
- PATH 上にないもの: Windows 用 gcc・ld・windres、lld-link、makensis、WiX、7z、cargo-tauri、cargo-xwin、xwin
- Tauri CLI: 既設 npm 版 2.13.0

### 3.2 手順書どおりの道具の用意

手順書の最初の Bash ブロックを、次の読み替えだけで実行した（`target/checker89/winx-setup.sh`、ログ `log/winx-setup.log`、終了0、07:52:29〜07:53:37Z）。

- 読み替え1: `B89` を `target/checker89/winx` にした。
- 読み替え2: `B89_CLONE` を `/tank/userdata/codex-tmp/checker89-cross-src` にした（判定側クローンの detached worktree、`c47bf30`）。
- 読み替え3: `TMPDIR` を `/tank/userdata/codex-tmp/checker89-tmp` にした。
- 逸脱: 先頭に `PATH=/tank/apps/tools/cargo/bin:$PATH` を足した。判定側の非対話シェルでは `rustc`・`rustup` が PATH になく、手順書はこれを前提として書いていない（指摘3）。

結果:

- `rustup target add x86_64-pc-windows-gnu` と `rustup component add clippy` は成功した。
- 取得した deb 10本の SHA-256 は、実装側 `logs/debs.sha256` と全件一致した。
- 展開後の版は MinGW GCC 13-posix、windres 2.45.90.20260125、makensis v3.10-2。
- 容量（`du -sb`）は実装側と同値だった。
  - 私有 Rust: 798,348,062 B
  - deb: 67,655,500 B
  - 展開先: 453,040,661 B
- 実装側の Windows GNU 標準ライブラリ 145,406,454 B、クロス用 cargo-home 632,518,839 B、Linux 回帰用 cargo 438,833,532 B、NSIS プラグイン 104,474 B も、判定側の `du -sb` で記載どおりだった。

手順書の Bash 6ブロックは、すべて `bash -n` を通った（`target/checker89/docblocks/`）。

### 3.3 依存の追跡

lockfile、manifest、判定側の `cargo tree --target x86_64-pc-windows-gnu`（`log/cross-tree-{product,desktop}.log`）、実ビルドの出力から、手順書の記載をすべて追えた。

- rusqlite 0.32.1 は `bundled`。libsqlite3-sys 0.30.1 のビルド出力に `cargo:rustc-link-lib=static=sqlite3` と `out/libsqlite3.a` がある。
- rmcp 3.12.0、Tokio 1.54.1、krilla は MCP 側にある。Windows ターゲットの依存木に rustix はない。
- 非 Unix の利用者名取得は `whoami` crate ではなく、`whoami` コマンドの外部実行である（`crates/office-mcp/src/actor.rs:85`）。手順書の「`whoami` を呼ぶ分岐」はこの意味で正しい。
- デスクトップ側の版:
  - Tauri 2.13.0、tauri-build 2.8.0、tauri-runtime-wry 2.13.0
  - wry 0.58.2、tao 0.38.0、tauri-plugin-dialog 2.9.0、rfd 0.18.0
  - tauri-winres 0.3.7、embed-resource 3.0.12、webview2-com / -sys 0.39.1
- `icons/icon.ico` は 2,822 B で、ICO ヘッダの画像数は5。`frontendDist` は `../office-web/ui`。

## 4. Windows x64 ビルドの独立再現（検証項目3）

手順書の個別ビルド4コマンドを、判定側の worktree と出力先 `target/checker89/winx/cross` で順に実行した（`target/checker89/cross89.sh`）。

- 判定側の CARGO_HOME は空から開始した。公開 crate は lockfile に従って crates.io から取得した。

| 対象 | 期間（UTC） | 終了 | 所要 |
|---|---|---:|---|
| office-inspect | 07:53:37〜08:00:15 | 0 | 6m35s |
| office-web | 08:00:15〜08:00:38 | 0 | 23s |
| office-mcp | 08:00:38〜08:07:26 | 0 | 6m46s |
| office-desktop | 08:07:26〜08:16:25 | 0 | 8m57s |

4本ともビルドに成功した。ログの `warning` 行は0件。

### 4.1 判定側で生成した PE

判定側の検査スクリプト `target/checker89/pe/pecheck.py` で測った。PE ヘッダーと `objdump -p` を読む。結果は `pe/checker-pe.json`。

| ファイル | サブシステム | バイト数 | SHA-256 |
|---|---|---:|---|
| `office-mcp.exe` | console | 124,523,551 | `5609f9996cccf843251f83a6115e0e5edf577aefe9722f53f0d0b0713b122be6` |
| `office-inspect.exe` | console | 16,494,547 | `4aec071bf35ac353cfadbe5d1056b099c72e0371e65f6a1303777123df14f6a7` |
| `office-web.exe` | console | 17,002,932 | `ccb20e0b74a86eb269c92176c5235c799de079435ee4b53ce6c9af316bd26937` |
| `office-desktop.exe` | GUI | 34,175,908 | `0a6a3048632e290bf2606d29a05921089e4374836b868e65d8377bd78fad8fb1` |

- 4本とも PE32+（Optional Header Magic `0x20b`）で、Machine は `0x8664`。
- Security Directory（証明書表）と Delay Import Directory は、位置・長さとも0だった。
- 動的インポート DLL（大小文字違いは1本と数える）:
  - 製品3本は各7本: `api-ms-win-core-synch-l1-2-0.dll`、`bcryptprimitives.dll`、`KERNEL32.dll`、`msvcrt.dll`、`ntdll.dll`、`USERENV.dll`、`WS2_32.dll`
  - デスクトップは計23本: 上の7本に16本が加わる（`ADVAPI32`、`api-ms-win-core-winrt-error-l1-1-0`、`combase`、`comctl32`、`dwmapi`、`gdi32`、`imm32`、`msimg32`、`ole32`、`oleaut32`、`propsys`、`rpcrt4`、`shell32`、`shlwapi`、`user32`、`WebView2Loader`）
  - DLL 一覧は、実装側 ZIP 内の同名ファイルと全件一致した。
- SQLite は静的にリンクされている。根拠は次の3つ。
  - 4本とも `x86_64-w64-mingw32-nm` で `T sqlite3_open_v2`（定義）が出る。
  - インポート一覧に `sqlite3.dll` がない。
  - 上のビルド出力に `static=sqlite3` がある。
- `WebView2Loader.dll` の確認結果:
  - PE32+ / `0x8664`、160,880 B、SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`
  - 判定側 CARGO_HOME の `webview2-com-sys-0.39.1/x64/WebView2Loader.dll` とバイト一致した（crate の `license = "MIT"`）。
  - 直接インポートは `KERNEL32.dll`、遅延インポートは `ADVAPI32.dll` と `ole32.dll`（`llvm-readobj-21 --coff-imports`）。
  - 証明書表は位置 150,528・長さ 10,352。

### 4.2 実装側 ZIP 内の4本

同じ PE 検査を実装側 ZIP の展開物に行った（`pe/impl-zip-pe.json`）。

- サイズと SHA-256 は、手順書・WORKLOG の表の4行と全件一致した。
- PE32+、`0x8664`、証明書表・遅延インポート0、DLL 7/7/7/23本、SQLite の定義もすべて記載どおりだった。

### 4.3 判定側品と実装側品の違い

判定側品と実装側品は、SHA-256 が4本とも異なり、サイズは判定側が 15,047〜28,807 B 大きい。実測で言えることは次のとおり（`pe/path-delta.txt`）。

- `.text` を含め、`.rdata` 以外の各セクションの大きさは同じだった。差は `.rdata` に集中している。
  - inspect は +8,992 B、desktop は +17,280 B
- PE の Time/Date は各ビルド時刻だった（例: inspect は判定側 08:00:14、実装側 07:13:18）。
- 埋め込まれた CARGO_HOME の絶対パスの出現回数は両者で同じだった（inspect 531、web 543、mcp 1,323、desktop 1,026）。パスの長さの差（判定側 +17 B）から見込まれる差は 9,027 / 9,231 / 22,491 / 17,340 B で、`.rdata` の差とほぼ一致する。
- ファイル全体の差の残り（約6〜8 KB）の内訳は特定していない。COFF 記号表など、ロードされない部分の差と推測するが、確認はしていない。

ビットの再現性は約束されていない。手順書は「再リンク時の PE と ZIP のメンバー時刻が変わり得るため、再作成した ZIP はその回の元ファイルと突き合わせる」と書いている。したがって、ハッシュの不一致は成功・失敗のどちらの根拠にもしない。

### 4.4 Windows GNU 向け clippy

手順書の2コマンドを判定側で実行した（`log/cross-clippy-{product,desktop}.log`）。

- 製品3本の `--bins`: 08:16:31〜08:18:33Z、終了0、警告0
- デスクトップの `--bin office-desktop`: 08:18:33〜08:20:39Z、終了0、警告0

### 4.5 実機確認の区別

手順書の冒頭・生成物の節・判断待ちの節と、WORKLOG の ZIP の段落と要確認は、「Windows 上では実行していない」「実機での起動・インストール・操作、送付は未実施」と明記している。判定側も Windows 実機での起動・操作は確認していない。本判定のどの記述も、Windows で動いたことを意味しない。

## 5. NSIS と代替 ZIP（検証項目4）

### 5.1 実装側の一次証拠

実装側の一次証拠は、記録と合っていた。

- `logs/tauri-bundle.log`: 07:10:44〜07:11:46Z、終了1。末尾は `Error failed to bundle project: \`Failed to bundle app with makensis\``。NSIS プラグイン 0.6.1 のダウンロードとハッシュ照合、`Target: x64`、`Running makensis` まで進んでいる。
- `logs/makensis-{diagnostic,verbose,io}.rc`: 3回とも終了135。`makensis-verbose.log` の最後の行は `File: "office-desktop.exe"`。
- `logs/makensis-io.trace` の末尾: `openat(…, "/tmp", O_RDWR|O_EXCL|O_TMPFILE, 0600)` → `lseek(…, 51252873)` ×2 → `mmap(NULL, 325530, …, MAP_SHARED, …, 0)` → `SIGBUS {si_code=BUS_ADRERR}` → `+++ killed by SIGBUS (core dumped) +++`
- `logs/nsis-tmp-bind.log`: 終了1、`bwrap: No permissions to create a new namespace`
- 実装側の出力先 `cross/x86_64-pc-windows-gnu/release/bundle/nsis/` にインストーラーはない。`packaging/first-tauri/office-desktop.exe` は SHA-256 `eed17d1be861aa730a8fbcccc27e8eadf41eb3bdd0a5b201ceb92680369ca1a6` で、記録どおりの試行入力である。

注意点が1つある。実装側の strace は `openat`・`lseek`・`mmap`・`munmap`・`newfstatat` だけを記録しており、`write` と `ftruncate` は1行もない。このため、このトレースからは、匿名ファイルが `mmap` 前に伸長されたかどうかを判断できない。

### 5.2 判定側の独立試行

元の EXE と実装側証拠は変更していない。複写と別出力先だけを使い、`ulimit -c 0` でコアダンプを止めた。

**(a) 合成入力**（`target/checker89/nsis-probe/`）

1,000 B と 34,150,123 B の乱数ファイルを、次の4条件で `makensis` にかけた。8通りすべて終了0だった。

- 既定圧縮
- `SetCompress off`
- `SetCompressor lzma`
- `SetCompressor /SOLID lzma`

**(b) 実装側の生成スクリプトの複写**（`target/checker89/nsis-repro/`）

- 実装側の `nsis/x64/` 一式、失敗時の入力 EXE（`eed17d1b…`）、`WebView2Loader.dll`、NSIS プラグインを複写した。
- `installer.nsi` は、絶対パス5行だけを複写先に置き換えた。
- `makensis -V4 installer.nsi` を strace つきで実行した（07:56:57〜07:57:44Z、load 76.71）。終了0で、`nsis-output.exe` を生成した。
  - 生成物: 7,010,821 B、SHA-256 `2066f692608e0f07ba42d405c059c19ec6855d7d7b8bc213961feb3a0f73c9b6`
- 同じ `/tmp` への `O_TMPFILE` と `lseek(…, 51252873)` の直後に、`write(fd, "\0", 1) = 1` があった。その後の `mmap(NULL, 325530, …, MAP_SHARED, …, 0)` は正常に返った。
- 中に入っていた `office-desktop.exe` は `eed17d1b…` とバイト一致した。

**(c) 手順書の Tauri CLI 手順そのもの**（`target/checker89/bundle89.sh`、ログ `log/tauri-bundle.log`）

手順書の NSIS のブロックを、次の読み替えだけで実行した。

- 読み替え1: `bundle_tree` を `/tank/userdata/codex-tmp/checker89-bundle` にした。
- 読み替え2: 判定側の `cross-env.sh` を読み込んだ（`B89` などは 3.2 と同じ）。
- 逸脱1: `node`（`/tank/userdata/.nvm/versions/node/v22.23.4/bin`）を PATH に足した。足さないと CLI は `env: 'node': No such file or directory` で起動しない（指摘3）。
- 逸脱2: `ulimit -c 0` を付けた。

実行は 08:21:53〜08:22:39Z（load 64.55）で、**終了0** だった。CLI は `Finished 1 bundle at: …/bundle/nsis/Office Editor_0.1.0_x64-setup.exe (6.69 MiB)` を出した。生成物の測定値は次のとおり（複写は `target/checker89/nsis-cli/`）。

- 7,011,145 B、SHA-256 `56bf3455529353aea154a882278823dec57cbea0317be8ebec8a86ecc477ae6c`
- `file`: PE32 / Intel i386 / Nullsoft Installer self-extracting archive。NSIS のスタブは x86 で、未署名。
- 7-Zip 26.00 の `l`: `Type = Nsis`、`Method = LZMA:23`、`Solid = +`、`SubType = NSIS-3 Unicode`、8件
- 展開した8件（`nsis-cli/contents.sha256`）:
  - `$PLUGINSDIR/` 内: `System.dll`、`modern-wizard.bmp`、`nsDialogs.dll`、`nsis_tauri_utils.dll`、`StartMenu.dll`、`NSISdl.dll`
  - `office-desktop.exe`（34,175,908 B、`e6d3ec42…`）
  - `WebView2Loader.dll`（`86545b66…`）
- 同梱の `office-desktop.exe` は、判定側の単体品（`0a6a3048…`）と3バイトだけ異なる。違いは `__TAURI_BUNDLE_TYPE_VAR_UNK` → `…_NSS` のバンドル種別の埋め込みである。
- 成功時、CLI は `CARGO_TARGET_DIR` の元 EXE を元に戻していた（終了後の SHA-256 は `0a6a3048…` のまま）。手順書の「CLI が元 EXE のバンドル種別を NSIS に書き換えた」は、実装側の失敗時の観察としては正しい。ただし、成功時には当てはまらない。
- CLI が worktree の `Cargo.toml` に空の `features = []` を2か所付けたことも、記録どおりだった。

### 5.3 NSIS の判断

- 実装側の「07:11〜07:14Z の試行で、未署名 NSIS は生成できなかった」は、当時の条件では正しい。一次証拠（終了1と135×3、SIGBUS のトレース、空の出力先）がそろっている。
- しかし、同じホスト・同じ版の道具・同じ手順・同じ入力で、判定側では2経路とも生成できた。`/tmp` の匿名ファイルという同じ経路を通っても成功している。したがって、次の一般化は実測と合わない。
  - 「不足の別は道具の実行環境（makensis の一時ファイル処理）」
  - 「インストーラーの次の候補は、利用者領域の一時ファイルで makensis を動かせるビルド環境、または Windows 実機」
  - WORKLOG の「次の候補は一時ファイルを `/tank` に置ける NSIS 環境、承認済みの Windows ビルド環境、課金解消後の Actions」
- 実装側の失敗の原因は、判定側でも特定できていない。可能性として、当時の `/tmp`（tmpfs、判定時点で 31 GiB 中 25 GiB 使用）の空きや、メモリの一時的な状態が考えられる。これは推測であり、確認していない。
- 実装側は失敗後に同条件の再試行をしていない。そのため、失敗が恒常的か一時的かを確かめないまま、インストーラーを「不可」とし、代替 ZIP へ進んでいる。

### 5.4 代替 ZIP

`target/batch89/packaging/batch89-windows-x64-unsigned.zip` を判定側で読んだ（Python の `zipfile` と `zlib.crc32`、結果は `target/checker89/zipcheck/impl-zip.txt`、展開先は `zipcheck/impl/`）。

- サイズは 105,887,421 B、SHA-256 は `9c92781a9c1c345961d68823434f671425f241f9873c9b331956bf1808a15494`。記載と一致した。
- `testzip` は異常なし。13件すべてで CRC が一致し、展開後の合計は 192,311,650 B だった。
- 4本の EXE と `WebView2Loader.dll` のサイズ・SHA-256 は、手順書・WORKLOG の値と一致した。
- `licenses/` の8件は、次のとおり。
  - `LICENSE`、`krilla-LICENSE-APACHE.txt`: いずれも 11,358 B で同一内容（Apache-2.0）
  - `OFL-1.1.txt`、`CC0-1.0.txt`、`krilla-LICENSE-MIT.txt`、`krilla-NOTICE.md`
  - `PDF-ASSETS.md`: `crates/office-pdf/assets/README.md` の複写
  - `font-copyright.txt`: 5書体の Adobe の著作権表示
- 手順書と WORKLOG には、次の4点が明記されている。
  - WebView2 Runtime 導入済みの Windows x64 向けであること
  - ZIP は Runtime を導入しないこと
  - 未署名であること
  - 実機確認と送付は未実施であること

ただし、許諾・表示には不足がある（指摘2）。

## 6. 制約の遵守（検証項目5）

- 判定側の追加道具は、すべて `target/checker89/winx/tools/` にある。
  - 私有 Rust 798,348,062 B
  - deb 67,655,500 B
  - 展開先 453,040,661 B
  - CARGO_HOME 600,681,509 B
- ビルド出力は `winx/cross/` の 2,758,478,118 B。worktree は2つで、計約 189 MB。いずれも `/tank` にある。
- 道具の取得は `apt-get download` と `dpkg-deb -x` だけである。sudo、dpkg への登録、システム設定の変更、`cargo-xwin` / `xwin` の起動、ライセンス同意の指定、証明書・鍵・トークンの使用は、判定側も実装側も行っていない。
  - 実装側は、記録・スクリプト（`cross-env.sh`、`try-tauri-bundle.sh`）・ログから追える。
  - 判定側は、上のスクリプトとログから追える。

**`/tmp` の匿名ファイル**

`makensis` 3.10 は、`TMPDIR`（実装側は `TMP`・`TEMP` も）の指定に従わず、`/tmp` に `O_TMPFILE` の匿名ファイルを開く。この点は判定側の (b)(c) でも同じだった。判定側の `makensis` 実行も、これを避けられていない。

- `/tmp` は RAM 上の tmpfs（`df -T`）。OS ドライブ `/` は ext4（`/dev/mapper/ubuntu--vg-ubuntu--lv`）で、別物である。
- `O_TMPFILE` のファイルは名前を持たず、プロセス終了時に解放される。判定側の (b)(c) の前後で、`/tmp` の使用量は変わらなかった（25,864,441,856 B → 25,864,437,760 / 25,864,441,856 B）。
- 第89の作業時間帯（06:00Z 以降）に作られた `/tmp` のファイルに、NSIS・makensis・第89に関係するものはなかった。
- 実装側の「core dumped」について、`core_pattern` は apport へのパイプだった。`/var/crash` と `/var/lib/apport/coredump` に makensis 由来のファイルはない。

このため、これは道具内部の一時的な作業領域の使用であり、生成物・キャッシュの配置ではない。OS ドライブへの配置にも当たらない。指示書の「生成物は `/tank` 配下」には反しないと判定する。手順書と WORKLOG がこの点を隠さずに記録していることも確認した。

**対象外の作業**

Azure の申請・署名、macOS 署名・公証、製品名等の確定、ベータ送付、Windows 実機確認は、差分にも証拠にも含まれていない。

## 7. 回帰と挙動不変（検証項目6）

判定側のドライバー `target/checker89/step89.sh <段>` を、`all89.sh` で全段順に実行した（追跡外）。

- 第88判定のドライバーから、作業場所だけを変えた。
- `--locked --offline`、`TMPDIR=/tank/userdata/codex-tmp/checker89-tmp` を付けた。
- 判定側の新しいビルドディレクトリを使った。
- 製品 release は `RUST_TEST_THREADS=2` で実行した。

| 構成 | 第88 | 判定側の成功 | 失敗 | 無視 |
|---|---:|---:|---:|---:|
| 製品 release | 360 | 360 | 0 | 0 |
| デスクトップ GUI 有効 | 6 | 6 | 0 | 0 |
| デスクトップ GUI 無効 | 6 | 6 | 0 | 0 |
| 共同編集 | 79 | 79 | 0 | 0 |
| ワークフローサービス | 39 | 39 | 0 | 0 |
| ブラウザー | 5 | 5 | 0 | 0 |
| 公開スキーマ・決定台帳 | 2 | 2 | 0 | 0 |
| **合計** | **497** | **497** | **0** | **0** |

- ワークフローサービスは 08:56:23〜09:27:56Z に初回で39件すべて成功した（`Ran 39 tests in 1827.453s` / `OK`）。負荷依存タイムアウトは再発しなかった。
- 全段は 07:52:02〜09:27:56Z に、すべて終了0で終わった。回帰後の Linux 出荷用3本は `sha256sum -c` で一致した（`log/ship-after.txt`）。

- 試験名は、判定側 `count.py` で第88判定側のログ（`ai-native-office-suite-checker88/target/checker88/log/`）と構成ごとに照合した。名前と出現回数は全構成で一致した。サービスは `Ran 39 tests` / `OK` で照合した。
  - 実装側 `target/batch89/log-verified/` も同じ方法で集計すると 497 / 0 / 0 で、名前は第88と一致した。
- 製品 release は 07:59:19〜08:30:03Z に実行した。同じ構成の `-- --list` は360件で、成功行の数（360）と一致した。
- fmt は製品・デスクトップ・共同編集の3構成とも、出力0バイトだった。
- clippy は、製品・デスクトップ GUI 有無・共同編集の4構成とも `--all-targets -- -D warnings` が終了0で、警告0件だった。
- HTTP スモークは終了0だった。
- **Linux 側の挙動不変**
  - 判定側が `c47bf30` からビルドした Linux 用 `office-mcp`・`office-inspect`・`office-web` の SHA-256 は、第88判定側（製品コードは改名前の `1218c26`）の3本とバイト一致した（`1e014ba3…`、`314b6d48…`、`cc36ab12…`）。
  - 改名は Linux の出荷物を1バイトも変えていない。
  - Linux の `office-inspect` を4つのフィクスチャ（`weekly-report.jmd`、`invoice.jsheet`、`proposal.jslide`、`forms/invoice-incorrect.jsheet`）で実行した。いずれも終了0で、形式・題名・ID・content_hash・ブロック数を正しく出した。出力は第88判定側の同名バイナリの出力とバイト一致した（`log/linux-inspect.txt`）。
  - 全回帰と合わせて、Linux 側の挙動不変の根拠は十分である。

## 8. WORKLOG・手順書・push（検証項目7）

### 8.1 照合して一致した数字

- 版番号（Rust・MinGW・binutils・CRT・NSIS・7-Zip・Tauri CLI・プラグイン）
- 容量6件
- 4本と DLL の SHA-256・サイズ・DLL 数
- ZIP のサイズ・SHA-256・13件・展開後合計
- エラー原文（`Failed to bundle app with makensis`、`File: "office-desktop.exe"`、終了135、`killed by SIGBUS`、`bwrap: …`）
- 製品回帰の時刻 06:49:16〜07:16:01Z
- サービス期間の load average（開始 83.65 / 84.45 / 81.89、終了 72.83 / 74.79 / 78.97。`log-verified/service.load-{start,end}`）

これらは一次証拠と一致した。

### 8.2 WORKLOG と push

- WORKLOG 第89節には、棚卸し、試した経路、4本と ZIP の数字、NSIS の壁、次の一手、回帰結果、判断待ちがそろっている。過去節は書き換えられていない。
- 実装側の照合票 `push-verification.json` は、`c47bf30` で三者一致を記録している。判定側も開始時に同じ一致を確認した。判定書の作成前の再確認は、末尾の「push の照合」に記す。

## 指摘（NG の根拠）

### 指摘1: NSIS インストーラーの可否の結論が、実測と合わない

- 該当箇所
  - WORKLOG 第89節「Windows の生成物とインストーラー」の太字「**未署名 NSIS インストーラーは生成できなかった。** 不足の別は道具の実行環境。」と「次の候補は…」
  - 手順書「未署名 NSIS の試行で止まった箇所」の「不足の別は **道具の実行環境（makensis の一時ファイル処理）**」と「インストーラーの次の候補は…」
- 再現手順
  1. 手順書の道具の用意を行う（3.2 の読み替えで可）。
  2. 4本をビルドする。
  3. `node` を PATH に入れた上で、手順書の NSIS ブロックをそのまま実行する。

  判定側では、終了0で `Office Editor_0.1.0_x64-setup.exe`（7,011,145 B）が生成された。実装側の失敗スクリプトと失敗時の入力の複写でも、終了0だった（5.2）。
- 抵触
  - 受け入れ条件3: インストーラーの可否の確定。可能なものを「不可」と確定させ、「生成できた場合はサイズ・SHA-256・中身」の記録がない。
  - 受け入れ条件4: 原因未確定の失敗を、「道具の実行環境」の壁として記述している。
  - 第89指示書の「できる／できない」を実測で確定させるという趣旨
  - D-010: 初めての人が、dev-01 では NSIS を作れないと誤って判断し、不要な環境手配へ進む。
- 修正バッチで直す範囲
  1. dev-01 で NSIS の生成を再試行する。試行回数と、各回の時刻・負荷・`/tmp` の空き・終了コードを記録する。
  2. 生成できた場合は、インストーラーのサイズ・SHA-256・中身（全件とハッシュ）を記録する。
  3. 07:11〜07:14Z の SIGBUS は「再現しない一時的な失敗。原因未確定」として、条件とともに残す。再び失敗した場合は、`write`・`ftruncate`・`fallocate` を含むトレースと `/tmp` の空きを記録して切り分ける。
  4. WORKLOG では、新しい節で訂正する（過去節は書き換えない）。手順書は、通った手順として NSIS を書き直す。代替 ZIP の位置づけと次の一手も、実測に合わせて見直す。

### 指摘2: 代替 ZIP（身内ベータ候補）に、第三者の許諾表示が欠けている

- 判定側の実測
  - `cargo metadata --filter-platform x86_64-pc-windows-gnu` で、4本の通常依存（normal）を自前 crate から辿った。到達する第三者 crate は331件だった（`target/checker89/licenses/third-party.json`）。
  - 内訳は、`MIT OR Apache-2.0` 164、`MIT` 63、`Apache-2.0 OR MIT` 28、`Unicode-3.0` 18、`Unlicense OR MIT` 12、`MIT/Apache-2.0` 8、`Apache-2.0` 5、`MPL-2.0` 5、`BSD-3-Clause` 3 など。
  - ZIP の `licenses/` は、本製品の LICENSE、krilla、フォント（OFL と著作権）、CC0（ICC）、PDF 資産の説明だけだった。それ以外の crate の著作権・許諾文は1件もない。MIT・BSD-3-Clause・Unicode-3.0 は、バイナリ配布でも著作権表示と許諾文の同梱を求める。
  - 同梱の `WebView2Loader.dll` は Microsoft の WebView2 SDK 由来のバイナリである。crate（`license = "MIT"`）にも ZIP にも、この DLL 自体の許諾条件の表示・確認の記録がない。MinGW の静的ランタイム部分の表示要否も、記録がない。
- 該当箇所
  - WORKLOG「許諾・表示8ファイル」「身内ベータ候補」
  - 手順書「代替 ZIP の作成と検査」
- 抵触
  - 判定指示書の検証項目4の「許諾・表示ファイルの不足がないか」
  - 受け入れ条件4: 不足を書かずに配布候補としている。
  - D-001 / D-030 が問題にしてきた、配布物のライセンス両立の確認
- 修正バッチで直す範囲
  1. ZIP（とインストーラー）に入れる第三者表示を、lockfile から機械的に生成して同梱する。生成手順は手順書に書く。
  2. `WebView2Loader.dll` の再配布条件と、MinGW ランタイムの表示要否を一次資料で確認し、記録する。確認できない間は、手順書と WORKLOG に「送付前の要対応」として明記する。

### 指摘3（軽微、指摘1の修正に含める）: 手順書の前提の書き漏れ

- `tauri_cli` の絶対パスでの起動には、`node` が PATH 上に要る。判定側の環境では、`env: 'node': No such file or directory` で起動しなかった。手順書は、Node の版と所在（dev-01 では `/tank/userdata/.nvm/versions/node/v22.23.4/bin`）を書いていない。
- 道具の用意のブロックは、`rustc`・`rustup` が PATH にあることを前提にしている（dev-01 では `/tank/apps/tools/cargo/bin`）。
- deb から展開した `usr/bin/7z` は `/usr/lib/7zip/7z` を呼ぶラッパーで、そのままでは `not found` になる。ZIP の検査に使った 7-Zip の起動方法（展開先の `usr/lib/7zip/7z`）が、手順書にない。
- 成功時の CLI は元 EXE を元に戻す。手順書の「試行後はデスクトップを再リンクした」が必要になるのは、失敗時だけである。

## 留意（NG の根拠ではない）

- 判定側の作業領域は、クロス一式で約 4.7 GB（`target/checker89/winx/`）。不要になれば、判定側の判断で削除してよい。Git には入れていない。
- 回帰ドライバーは、第62判定から続く共有ツリーの `target/checker62/cargo`（CARGO_HOME）、`target/batch62/env.sh`、`target/batch63/tools`、`target/batch70/js-tools`、`target/batch18/venv` を読み取りで使う。いずれも `target/batch89/` 外である。

## 判定用ログと生成物の所在

すべて `/tank/userdata/projects/ai-native-office-suite-checker89/target/checker89/` からの相対パス（追跡外）。

- `start.txt`: 開始時の三者
- `log/`: 各段の `.log`・`.rc`・`.start`・`.end`
- `load.txt`: 60秒ごとの load average
- `winx-setup.sh`・`cross-env.sh`・`cross89.sh`・`bundle89.sh`・`step89.sh`・`all89.sh`・`count.py`
- `docblocks/`: 手順書の Bash 6ブロック
- `winx/ship/`: 判定側の Windows 4本とローダー DLL。`SHA256SUMS` つき
- `pe/`: PE 検査の結果とパス差の計測
- `zipcheck/`: 実装側 ZIP の照合と展開物
- `nsis-probe/`: 合成入力の試行
- `nsis-repro/`: 実装側スクリプトの複写での試行。strace と生成物
- `nsis-cli/`: 手順書の CLI 経路で生成したインストーラーの複写・一覧・展開物
- `licenses/`: 依存メタデータと第三者 crate の一覧
- `ship/`: Linux 出荷用3本と `SHA256SUMS`

## push の照合

- 判定の開始時（2026-12-10T07:51:33Z）と判定書の作成前（2026-12-10T09:29:23Z）に、次の3つが `c47bf30895ae5a670af2af90a6ae54d863939c49` で一致した。main はその後進んでいない。
  - `git ls-remote origin refs/heads/main`
  - fetch 後の `origin/main`
  - 判定側クローンの HEAD
- この判定書は、判定側クローンから `docs/REVIEW_BATCH89.md` だけをコミットして、`origin/main` へ push する。
- push 後の三者一致（`ls-remote`・fetch 後の `origin/main`・判定側 HEAD）は `target/checker89/push-verification.txt` に記録する（判定書は自分自身のコミット ID を含められないため）。
