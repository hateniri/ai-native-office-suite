# dev-01 で未署名の Windows x64 ビルドを再現する

第89バッチでは、dev-01 から `x86_64-pc-windows-gnu` の release ビルドで製品3本と Tauri GUI を生成した。未署名 NSIS は makensis の SIGBUS で停止し、代替 ZIP の内容を Linux 上で照合した。Windows での起動・インストール・操作は実機確認待ち。以下の実測ログの基点は共有ツリーの `target/batch89/`。

## dev-01 の前提

| 項目 | 作業開始時の実測 |
| --- | --- |
| ホスト | `yokohama-dev-01`、Ubuntu 26.04.1 LTS、Linux 7.0.0-44-generic、x86_64 |
| Rust | rustup 1.29.3、stable rustc 1.100.0 (`0ef1bc386`、LLVM 23.1.5)、Cargo 1.100.0。既定の rustup home の導入済みターゲットは `x86_64-unknown-linux-gnu` と `wasm32-unknown-unknown` |
| コンパイラ・リンカ | ホスト GCC 15.2.0、GNU ld/objdump 2.46、clang / clang-cl / llvm-rc-21 21.1.8。PATH 上に x86_64 MinGW の gcc・ld・windres、lld-link はなかった。Rust 同梱の rust-lld は 23.1.5（GNU / link フレーバー） |
| インストーラーと CLI | PATH 上に makensis、WiX、7z、cargo-tauri、cargo-xwin、xwin はなかった。`cargo tauri --version` は「no such command」を返した。既設 npm 版の絶対パスで `tauri-cli 2.13.0` を確認 |
| 照合道具 | file 5.46、GNU objdump 2.46、Python 3.14.4。7-Zip 26.00 はパッケージの検査用に後から利用者領域へ追加 |

### ビルドに入る依存

- 3製品とデスクトップはすべて `office-core` 経由で rusqlite 0.32.1 の `bundled` を使う。libsqlite3-sys 0.30.1 のビルドスクリプトが SQLite の C ソースをターゲット用にコンパイルするため、Rust の標準ライブラリに加え、Windows 用 C コンパイラ・アーカイバ・リンカと MinGW のヘッダー・ライブラリが要る。非 Unix のスナップショットは一時ディレクトリ内のファイルをロックする。
- `office-inspect` は `office-core` の CLI。`office-web` は同じコアと同梱 HTML・CSS・JavaScript を使い、Rust の TCP API で HTTP を提供する。`office-mcp` は rmcp 3.12.0 の標準入出力、Tokio 1.54.1、SQLite、`office-pdf` を使う。PDF のフォント5本と ICC はコンパイル時に埋め込む。MCP と PDF の rustix 依存は Unix 限定。非 Unix の利用者名取得には `whoami` を呼ぶ分岐がある。3製品に固有の `build.rs` はない。
- `crates/office-desktop` はルート workspace の対象外で、専用の `Cargo.lock` を持つ。既定の `gui` と `custom-protocol` を使う。Tauri 2.13.0、tauri-runtime-wry 2.13.0、wry 0.58.2、tao 0.38.0、tauri-plugin-dialog 2.9.0、rfd 0.18.0 が入る。`build.rs` は tauri-build 2.8.0 を呼び、tauri-winres 0.3.7 / embed-resource 3.0.12 が Windows リソースを作る。`icons/icon.ico` は実在する5画像入りの 2,822 B の ICO。`frontendDist` はチェックイン済みの `../office-web/ui` を指す。
- デスクトップの Windows 側には WebView2 Runtime が必要。webview2-com / webview2-com-sys 0.39.1 は GNU で `WebView2Loader.dll` を動的リンクし、MSVC では静的ローダーを選ぶ。ローダー DLL と Runtime は別々に確認する。Windows ターゲットの依存木は `logs/dependencies-product.txt` と `logs/dependencies-desktop.txt` に保存した。

## 利用者領域に道具を用意する

以下は dev-01 用の Bash 手順。第89で使ったパスを示す。別の日に再現するときは、空の作業用ディレクトリと同じソース版の別クローンを用意して `B89` と `B89_CLONE` を読み替える。`TMPDIR`、Cargo・rustup・バンドラーの出力とキャッシュはすべて `/tank` に置く。

ソース用の別クローン・作業ツリーは既存の Cargo workspace の外に置く。Linux 回帰の準備で共有リポジトリの `target/batch89/` の下にソースを置いたところ、専用 manifest の `cargo metadata` が `current package believes it's in a workspace when it's not` で止まった。`/tank/userdata/codex-tmp/` 直下へ移して解消した。

```bash
export B89=/tank/userdata/projects/ai-native-office-suite/target/batch89
export B89_CLONE=/tank/userdata/codex-tmp/batch89-implementation
export TMPDIR=/tank/userdata/codex-tmp
export CARGO_HOME="$B89/tools/cargo-home" RUSTUP_HOME="$B89/tools/rustup"
export CARGO_TARGET_DIR="$B89/cross" XDG_CACHE_HOME="$B89/cache"
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
mkdir -p "$B89"/{tools/debs,tools/mingw,logs} "$CARGO_HOME"

# 新しい別クローンを用意する場合。第89を再現するソース版はこの手順書を追加したコミット。
if [ ! -e "$B89_CLONE" ]; then
  git clone --branch main --single-branch https://github.com/hateniri/ai-native-office-suite.git "$B89_CLONE"
  revision=$(git -C "$B89_CLONE" log -1 --diff-filter=A --format=%H -- docs/WINDOWS_CROSS_BUILD.md)
  git -C "$B89_CLONE" switch --detach "$revision"
fi

# dev-01 にある Linux 用 Rust 1.100.0 を専用の rustup home に複製する（初回のみ）。
test ! -e "$RUSTUP_HOME" && cp -a --reflink=auto /tank/apps/tools/rustup "$RUSTUP_HOME"
rustc -vV
rustup target add x86_64-pc-windows-gnu
rustup target list --installed
# Windows 向け clippy の検査にもこの私有コピーを使う。
rustup component add clippy

cd "$B89/tools/debs"
apt-get -o Dir::Cache::pkgcache="" -o Dir::Cache::srcpkgcache="" download \
  gcc-mingw-w64-x86-64-posix gcc-mingw-w64-x86-64-posix-runtime gcc-mingw-w64-base \
  binutils-mingw-w64-x86-64 binutils-mingw-w64-base mingw-w64-common mingw-w64-x86-64-dev \
  nsis nsis-common 7zip
sha256sum ./*.deb
for deb in ./*.deb; do dpkg-deb -x "$deb" "$B89/tools/mingw"; done
cd "$B89/tools/mingw/usr/bin"
test -e x86_64-w64-mingw32-gcc || ln -s x86_64-w64-mingw32-gcc-posix x86_64-w64-mingw32-gcc
export PATH="$B89/tools/mingw/usr/bin:$PATH" NSISDIR="$B89/tools/mingw/usr/share/nsis"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
x86_64-w64-mingw32-gcc --version
x86_64-w64-mingw32-windres --version
makensis -VERSION
```

`apt-get download` はパッケージを取得し、`dpkg-deb -x` は指定したディレクトリに展開する。システムにパッケージを登録せず、sudo も使わない。展開では alternatives が作られないため、上記の gcc のリンクを同じディレクトリに置いた。

| 追加したもの | 版・内容 | 保存先（`$B89/` から） | サイズ |
| --- | --- | --- | ---: |
| Rust toolchain の私有コピー | Rust 1.100.0、Windows GNU 標準ライブラリと clippy 0.1.100 を含む | `tools/rustup/` | 798,348,062 B |
| うち Windows GNU 標準ライブラリ | 1.100.0、ターゲット用 rustlib | `tools/rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-pc-windows-gnu/` | 145,406,454 B |
| Ubuntu の deb 10本 | GCC MinGW 13.2.0-6ubuntu1+26.1、binutils-mingw 2.45.90.20260125-1ubuntu1+13.3、mingw-w64 headers/CRT 13.0.0-2ubuntu1、NSIS 3.10-2ubuntu2、7zip 26.00+dfsg-1 | `tools/debs/` | 67,655,500 B |
| 上記の展開先 | コンパイラ・リンカ・ar・windres、headers/CRT、makensis と stubs/plugins、7-Zip | `tools/mingw/` | 453,040,661 B |

公開 crate の私有キャッシュはクロス用 `tools/cargo-home/` が 632,518,839 B、Linux 回帰用 `linux/cargo/` が 438,833,532 B。

サイズはディレクトリごとの `du -sb`（見かけのバイト数）。deb ごとの版とファイル長は `logs/packages.tsv`、取得物の SHA-256 は `logs/debs.sha256`。複製元の Rust は Linux 用ターゲットだけを持ち、専用コピーに Windows GNU を加えた時点で 781,174,995 B。後から clippy を加えた増分は 17,173,067 B。既定の rustup home は別にある。

## 同じターゲットで4本を個別にビルドする

上の環境変数を設定したシェルで実行する。第89では既存の Cargo キャッシュ2か所から公開 crate のアーカイブを専用の `CARGO_HOME/registry/cache/` にコピーし、残りは Cargo が lockfile に従って取得した。空のキャッシュから開始する場合は crates.io に接続できることが前提となる。

```bash
cd "$B89_CLONE"
target=x86_64-pc-windows-gnu
cargo build --release --locked --target "$target" -p office-inspect --bin office-inspect
cargo build --release --locked --target "$target" -p office-web --bin office-web
cargo build --release --locked --target "$target" -p office-mcp --bin office-mcp
cargo build --release --locked --target "$target" \
  --manifest-path crates/office-desktop/Cargo.toml --bin office-desktop
```

各コマンドの終了コードと全出力は `$B89/logs/cross-<名前>.{rc,log}`。成功したファイルは `$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/` 直下に出る。検査するファイルを `exe` に指定し、Linux 上で次の順に読む。

```bash
exe="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/office-inspect.exe"
file "$exe"
stat -c %s "$exe"
sha256sum "$exe"
objdump -f "$exe"
objdump -p "$exe" | awk '/DLL Name:|Security Directory|Delay Import Directory/'
```

同じ Windows ターゲットの clippy も次の2コマンドで終了0・警告0だった。

```bash
cd "$B89_CLONE"
cargo clippy --release --locked --target x86_64-pc-windows-gnu \
  -p office-inspect -p office-web -p office-mcp --bins -- -D warnings
cargo clippy --release --locked --target x86_64-pc-windows-gnu \
  --manifest-path crates/office-desktop/Cargo.toml --bin office-desktop -- -D warnings
```

## 生成した4本とリンクの内訳

下表は NSIS 試行後に ZIP 用として確認し直した単体 EXE の値。4本とも x86-64 (COFF Machine `0x8664`)、PE32+ (`0x20b`)。Security Directory と Delay Import Directory の位置・長さはすべて 0。Windows 上では実行していない。

| ファイル | Windows サブシステム | バイト数 | SHA-256 |
| --- | --- | ---: | --- |
| `office-mcp.exe` | console | 124,494,744 | `cd4d433b09d23f4976a23c12269c2dc51bba5308e7595723c6113276bdb0b4a6` |
| `office-inspect.exe` | console | 16,479,500 | `24d07e85dc34d7321600122e2c7b289b09d17778b7f93966947c10816f6fad7f` |
| `office-web.exe` | console | 16,987,424 | `7702f7b6791bcf9ed06e97e8d084e11a445dfb6c434f4a7c32815aeacacddae6` |
| `office-desktop.exe` | GUI | 34,150,123 | `07fc5d74b3a416dca3a9afdf0486853949025aac71f8bd0a84a9f718d19c460e` |

- **office-mcp、office-inspect、office-web** は3本とも同じ7 DLL を直接インポートする。`api-ms-win-core-synch-l1-2-0.dll`、`bcryptprimitives.dll`、`KERNEL32.dll`、`msvcrt.dll`、`ntdll.dll`、`USERENV.dll`、`WS2_32.dll`。同じ DLL の大小文字違いは1本と数えた。
- **office-desktop** は上記7本に加え、`ADVAPI32.dll`、`api-ms-win-core-winrt-error-l1-1-0.dll`、`combase.dll`、`comctl32.dll`、`dwmapi.dll`、`gdi32.dll`、`imm32.dll`、`msimg32.dll`、`ole32.dll`、`oleaut32.dll`、`propsys.dll`、`rpcrt4.dll`、`shell32.dll`、`shlwapi.dll`、`user32.dll`、`WebView2Loader.dll` の16本を直接インポートする（計23本）。
- **静的リンク**は SQLite で確認した。libsqlite3-sys のビルド出力に `cargo:rustc-link-lib=static=sqlite3` と `libsqlite3.a` があり、4本の PE に `sqlite3_open_v2` 等の定義がある。`sqlite3.dll` と MinGW の追加ランタイム DLL は上記の直接インポート一覧に現れなかった。DLL 表は `objdump -p` と `llvm-readobj-21 --coff-imports` で照合した。
- GUI の隣に置く `WebView2Loader.dll` は x86-64 PE32+、160,880 B、SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`。lockfile にある webview2-com-sys 0.39.1 の `x64/WebView2Loader.dll` とバイト一致し、`KERNEL32.dll` を直接、`ADVAPI32.dll` と `ole32.dll` を遅延インポートする。元の証明書テーブル（10,352 B）もそのままコピーされている。署名の新規付与・信頼性の検証は行っていない。

## 未署名 NSIS の試行で止まった箇所

専用の作業ツリーで実行した。下の `tauri_cli` は dev-01 に既設の npm 版 CLI 2.13.0 の絶対パス。バンドラーはここで使う manifest の tauri・tauri-build 依存に空の `features` を追記し、`CARGO_TARGET_DIR` にある EXE に NSIS の種別を埋め込む。単体 EXE と取り違えないよう、試行後はデスクトップを再リンクした。

```bash
bundle_tree=/tank/userdata/codex-tmp/batch89-bundle
tauri_cli=/tank/userdata/projects/ai-native-office-suite/target/checker68/tools/tauri-cli/node_modules/.bin/tauri
git -C "$B89_CLONE" worktree add --detach "$bundle_tree" HEAD
cd "$bundle_tree/crates/office-desktop"
export XDG_CONFIG_HOME="$B89/bundle-config" XDG_DATA_HOME="$B89/bundle-data" XDG_STATE_HOME="$B89/bundle-state"
"$tauri_cli" bundle \
  --target x86_64-pc-windows-gnu --bundles nsis --ci --no-sign
```

CLI は x64 を選び、nsis_tauri_utils 0.6.1 をダウンロードしてハッシュを照合した。追加のキャッシュは `$B89/cache/tauri/NSIS-plugins/nsis_tauri_utils-0.6.1/`、104,474 B。生成された `release/nsis/x64/installer.nsi` には GUI 本体、ローダー DLL、WebView2 の `downloadBootstrapper` 設定がある。CLI は終了1、`release/bundle/nsis/` は空だった。

```text
Error failed to bundle project: `Failed to bundle app with makensis`
```

不足の別は **道具の実行環境（makensis の一時ファイル処理）**。同じ生成スクリプトを `makensis -V4 installer.nsi` で読ませると、最後の行は `File: "office-desktop.exe"`。終了135（SIGBUS）だった。`TMPDIR`・`TMP`・`TEMP` をすべて `/tank/userdata/codex-tmp` にしても同じだった。システムコール記録の末尾に次の原文がある。

```text
+++ killed by SIGBUS (core dumped) +++
```

makensis は `openat(..., "/tmp", O_RDWR|O_EXCL|O_TMPFILE, 0600)` で匿名ファイルを開き、そのファイルの `MAP_SHARED` 領域内で `BUS_ADRERR` を受けた。SIGBUS の根本原因までは特定していない。`/tmp` は RAM 上の tmpfs、OS ドライブは ext4、`/tank` は ZFS。成果物・キャッシュの保存先はすべて `/tank`。この匿名ファイルは TMPDIR の指定に従わなかった。私有ディレクトリをプロセス内の `/tmp` に割り当てる利用者権限の確認も `bwrap: No permissions to create a new namespace` で止まった。sudo、システム設定の変更、別版 NSIS の追加は行っていない。

原本は `logs/tauri-bundle.log`、`logs/makensis-verbose.log`、`logs/makensis-io.trace`、`logs/nsis-tmp-bind.log` と各終了コード。インストーラーの次の候補は、利用者領域の一時ファイルで makensis を動かせるビルド環境、または必要な道具と承認がそろった Windows 実機である。

## 代替 ZIP の作成と検査

代替ファイルは `$B89/packaging/batch89-windows-x64-unsigned.zip`、105,887,421 B、SHA-256 `9c92781a9c1c345961d68823434f671425f241f9873c9b331956bf1808a15494`。全13メンバーの CRC を検査し、解凍して読んだ全バイトの SHA-256 とサイズを元ファイルと照合した。7-Zip 26.00 で独立に展開した13件でも全ハッシュが一致した（展開後合計 192,311,650 B）。個別値は `logs/zip-verification.json`、別展開の結果は `logs/zip-7z-sha256-check.txt` にある。

4本の EXE と `WebView2Loader.dll` は ZIP の直下に置き、同じ場所に展開する。ほかのメンバーは `licenses/` 内の `LICENSE`、`OFL-1.1.txt`、`CC0-1.0.txt`、`krilla-LICENSE-APACHE.txt`、`krilla-LICENSE-MIT.txt`、`krilla-NOTICE.md`、`PDF-ASSETS.md`、`font-copyright.txt`。GUI を試す候補は **WebView2 Runtime 導入済みの Windows x64**。ZIP は Runtime の導入を行わない。

第89では NSIS 試行後に次のコマンドで新しい単体 GUI を作り、Python 標準ライブラリで梱包した。ソースの更新時刻を変えて Cargo に再リンクさせた。Rust ソースの内容は同一である。

```bash
cd "$B89_CLONE"
touch -m crates/office-desktop/src/main.rs
cargo build --release --locked --target x86_64-pc-windows-gnu \
  --manifest-path crates/office-desktop/Cargo.toml --bin office-desktop

python3 - <<'PY'
import hashlib, os, zipfile
from pathlib import Path

b, repo = Path(os.environ["B89"]), Path(os.environ["B89_CLONE"])
release = b / "cross/x86_64-pc-windows-gnu/release"
assets = repo / "crates/office-pdf/assets"
out = b / "packaging/batch89-windows-x64-unsigned.zip"
out.parent.mkdir(exist_ok=True)
names = ("office-mcp.exe", "office-inspect.exe", "office-web.exe", "office-desktop.exe", "WebView2Loader.dll")
files = {name: release / name for name in names}
files["licenses/LICENSE"] = repo / "LICENSE"
for name in ("OFL-1.1.txt", "CC0-1.0.txt", "krilla-LICENSE-APACHE.txt", "krilla-LICENSE-MIT.txt", "krilla-NOTICE.md"):
    files["licenses/" + name] = assets / name
files["licenses/PDF-ASSETS.md"] = assets / "README.md"
notices = ["© 2014-2021 Adobe (http://www.adobe.com/).", "© 2017-2024 Adobe (http://www.adobe.com/)."]
lines = []
for font in sorted(assets.glob("*.otf")):
    data = font.read_bytes()
    matches = [v for v in notices if v.encode("utf-16-be") in data]
    assert len(matches) == 1
    lines.append(f"{font.name}\t{matches[0]}")
assert len(lines) == 5
copyrights = out.parent / "font-copyright.txt"
copyrights.write_text("\n".join(lines) + "\n")
files["licenses/font-copyright.txt"] = copyrights
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
    for name, path in files.items():
        z.write(path, name)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None and z.namelist() == list(files)
    for name, path in files.items():
        with z.open(name) as entry, path.open("rb") as src:
            assert hashlib.file_digest(entry, "sha256").digest() == hashlib.file_digest(src, "sha256").digest()
with out.open("rb") as stream:
    print(out.stat().st_size, hashlib.file_digest(stream, "sha256").hexdigest())
PY
```

表と ZIP の SHA-256 は今回保管したファイルの照合値。再リンク時の PE と ZIP のメンバー時刻が変わり得るため、再作成した ZIP はその回の元ファイルと突き合わせる。

## 判断待ちと実機確認

- MSVC 用 SDK / CRT を `cargo-xwin` / `xwin` で取得する経路は、利用条件への同意を伴う。第89では道具の起動・SDK の取得・同意指定を行わず、監督側・Shota の判断待ちとした。Tauri が公式に案内する Windows ターゲットは MSVC である。[Tauri の Windows インストーラー手順](https://v2.tauri.app/distribute/windows-installer/#build-windows-apps-on-linux-and-macos)・[cargo-xwin の利用条件](https://github.com/rust-cross/cargo-xwin#cargo-xwin)
- `tauri.conf.json` の `productName = "Office Editor"`、`identifier = "org.example.office-editor"`、`version = "0.1.0"` は仮置きで、配布前の要確認事項。Azure Artifact Signing は Shota の組織認証手続き待ち。第89で行ったのは未署名ビルドまでで、証明書・鍵・トークンの取り扱いやベータの送付は行っていない。
- Windows 実機を手配した時点で、対象機のアーキテクチャ、DLL の解決、3製品の起動、WebView2 Runtime のある環境での GUI 起動、インストール・アンインストールを確認する。GitHub Actions の利用再開は課金問題の解消後の候補となる。
