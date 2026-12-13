# dev-01 で未署名の Windows x64 ビルドを再現する

dev-01 では、Windows x64 用の4本の単体 EXE、デスクトップ用の未署名 NSIS インストーラー、4本をまとめた ZIP を生成できる。第90バッチでは第89の EXE を再利用し、両形式に第三者表示を同梱した。第92では同じ単体品に再調査後の表示を同梱した。第93では、その表示23件を固定索引とした。配布時は複製してハッシュを照合するだけにした（[固定索引と配布時の検証](#第三者表示の固定索引と配布時の検証第93)）。Windows 実機での起動・インストール・操作は未実施。送付前の要確認事項は末尾に記す。第89のビルド記録は共有ツリーの `target/batch89/`、第90の試行記録は `target/batch90/`、第92の同梱品と展開結果は `target/batch92/packaging/` にある。[第90のファイル別検査値](BATCH90_ARTIFACTS.json)

## dev-01 の前提

| 項目 | 作業開始時の実測 |
| --- | --- |
| ホスト | `yokohama-dev-01`、Ubuntu 26.04.1 LTS、Linux 7.0.0-44-generic、x86_64 |
| Rust | rustup 1.29.3、stable rustc 1.100.0 (`0ef1bc386`、LLVM 23.1.5)、Cargo 1.100.0。既定の rustup home の導入済みターゲットは `x86_64-unknown-linux-gnu` と `wasm32-unknown-unknown` |
| コマンドの所在 | `rustc`・`rustup`・`cargo` は `/tank/apps/tools/cargo/bin`。Tauri の npm CLI は起動時に `env node` を使う。Node.js v22.23.4 は `/tank/userdata/.nvm/versions/node/v22.23.4/bin/node` |
| コンパイラ・リンカ | ホスト GCC 15.2.0、GNU ld/objdump 2.46、clang / clang-cl / llvm-rc-21 21.1.8。PATH 上に x86_64 MinGW の gcc・ld・windres、lld-link はなかった。Rust 同梱の rust-lld は 23.1.5（GNU / link フレーバー） |
| インストーラーと CLI | PATH 上に makensis、WiX、7z、cargo-tauri、cargo-xwin、xwin はなかった。`cargo tauri --version` は「no such command」を返した。既設 npm 版の絶対パスで `tauri-cli 2.13.0` を確認 |
| 照合道具 | file 5.46、GNU objdump 2.46、Python 3.14.4、Git、ripgrep、strace。7-Zip 26.00 はパッケージの検査用に後から利用者領域へ追加 |

### ビルドに入る依存

- 3製品とデスクトップはすべて `office-core` 経由で rusqlite 0.32.1 の `bundled` を使う。libsqlite3-sys 0.30.1 のビルドスクリプトが SQLite の C ソースをターゲット用にコンパイルするため、Rust の標準ライブラリに加え、Windows 用 C コンパイラ・アーカイバ・リンカと MinGW のヘッダー・ライブラリが要る。非 Unix のスナップショットは一時ディレクトリ内のファイルをロックする。
- `office-inspect` は `office-core` の CLI。`office-web` は同じコアと同梱 HTML・CSS・JavaScript を使い、Rust の TCP API で HTTP を提供する。`office-mcp` は rmcp 3.12.0 の標準入出力、Tokio 1.54.1、SQLite、`office-pdf` を使う。PDF のフォント5本と ICC はコンパイル時に埋め込む。MCP と PDF の rustix 依存は Unix 限定。非 Unix の利用者名取得には `whoami` を呼ぶ分岐がある。3製品に固有の `build.rs` はない。
- `crates/office-desktop` はルート workspace の対象外で、専用の `Cargo.lock` を持つ。既定の `gui` と `custom-protocol` を使う。Tauri 2.13.0、tauri-runtime-wry 2.13.0、wry 0.58.2、tao 0.38.0、tauri-plugin-dialog 2.9.0、rfd 0.18.0 が入る。`build.rs` は tauri-build 2.8.0 を呼び、tauri-winres 0.3.7 / embed-resource 3.0.12 が Windows リソースを作る。`icons/icon.ico` は実在する5画像入りの 2,822 B の ICO。`frontendDist` はチェックイン済みの `../office-web/ui` を指す。
- デスクトップの Windows 側には WebView2 Runtime が必要。webview2-com / webview2-com-sys 0.39.1 は GNU で `WebView2Loader.dll` を動的リンクし、MSVC では静的ローダーを選ぶ。ローダー DLL と Runtime は別々に確認する。Windows ターゲットの依存木は `logs/dependencies-product.txt` と `logs/dependencies-desktop.txt` に保存した。

## 利用者領域に道具を用意する

以下は dev-01 の Bash 手順。新規ビルドでは下記の未使用パスを使う。第90で道具を再利用する場合は、`B89=/tank/userdata/projects/ai-native-office-suite/target/batch89` として既設の道具を参照する。既存のビルドやキャッシュを上書きする準備手順は不要。`TMPDIR`、Cargo・rustup・バンドラーの出力とキャッシュはすべて `/tank` に置く。

ビルドする版は、ブロックの前に `export WINDOWS_BUILD_REVISION=<コミット>` で指定する。新規ビルドでは配布する版（通常は main の最新のコミット）、第90の再現では `batch90` とする。受け付けるのはコミットのハッシュ（40桁、または一意に決まる短縮形）と `batch90` だけ。`main`・`origin/main` などのブランチ名、`HEAD`、タグ名、`<コミット>~1` のような式は、実在していても、別クローンが新規でも既存でも、版の表示の前に止まる。main の最新をビルドするときは `git ls-remote https://github.com/hateniri/ai-native-office-suite.git refs/heads/main` が表示する40桁を指定する。未設定または空のときは、クローンを作る前に止まる。指定した版が別クローンに見つからないとき、別クローンをその版へ切り替えられないとき（未コミットの変更があるなど）も、版の表示の前に止まり、道具の準備へ進まない。止まった後に版を設定して同じブロックを実行し直せば、指定した版で進む。別クローンが既にあるときは main を取得し直してから指定した版へ切り替えるので、前回と違う版を指定しても指定どおりになる。

ブランチ名などを最新へ読み替えずに止めるのは、指定した文字列とビルドする版を1対1にするため。`main` は実行した時点で指す版が変わり、`origin/main` へ読み替えても、main の取得に失敗したときは前回取得した古い版のまま進む。ブロックでは、解決したコミットのハッシュが指定した文字列で始まることを確かめている（大文字の16進は小文字にそろえて比べる）。第104までは、既存の別クローンで `main` を指定すると、前回クローンした時点のローカルのブランチに解決され、古い版のまま道具の準備へ進んだ（第104判定の実測）。

ブロック全体を `{` と `}` で囲み、確認には `${変数:?理由}` を使っている。スクリプトとして実行したとき（`bash ファイル`、`env -i … bash`）は、止まった時点でシェルが終了1で終わる。対話シェルに貼り付けたときは、理由を表示してブロックの残りをすべて飛ばし、シェルは終了しない（対話シェルの展開エラーは、`{ … }` で囲んだ1つのコマンド全体を打ち切るため）。対話シェルでは `set -e` を使わない（使うと、止まったときに端末ごと閉じ、以降のブロックにも効き続けるため）。第103までは、版の確認と切り替えが「別クローンがないとき」の中だけにあった。そのため、止まった後の再実行・存在しない版の指定・対話シェルへの貼り付けでは、指定と違う main の先頭で道具の準備へ進んだ（第103判定の実測）。第102までは指定の手段がなく、クローン後に常に第90の版（`docs/BATCH90_ARTIFACTS.json` を加えたコミット）へ切り替えていた。そのため、字句どおりに実行すると、第91以降の修正を含まない版をビルドしていた（第103の実測）。

ソース用の別クローン・作業ツリーは既存の Cargo workspace の外に置く。Linux 回帰の準備で共有リポジトリの `target/batch89/` の下にソースを置いたところ、専用 manifest の `cargo metadata` が `current package believes it's in a workspace when it's not` で止まった。`/tank/userdata/codex-tmp/` 直下へ移して解消した。

```bash
{
# ビルドする版を WINDOWS_BUILD_REVISION に指定する（新規ビルドは配布する版のコミット、第90の再現は batch90）。
# ブランチ名・HEAD・タグ名は受け付けない。
# 未設定・空なら、クローンを作る前にここで止まる。
: "${WINDOWS_BUILD_REVISION:?ビルドする版を export WINDOWS_BUILD_REVISION=<コミット> で指定する}"
export B89=/tank/userdata/codex-tmp/windows-x64-tools
export B89_CLONE=/tank/userdata/codex-tmp/windows-x64-src
export PATH="/tank/apps/tools/cargo/bin:/tank/userdata/.nvm/versions/node/v22.23.4/bin:$PATH"
command -v rustup rustc cargo node
node --version
export TMPDIR=/tank/userdata/codex-tmp
export CARGO_HOME="$B89/tools/cargo-home" RUSTUP_HOME="$B89/tools/rustup"
export CARGO_TARGET_DIR="$B89/cross" XDG_CACHE_HOME="$B89/cache"
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
mkdir -p "$B89"/{tools/debs,tools/mingw,logs} "$CARGO_HOME"

# 新しい別クローンには、この手順書と tools/windows_notices.py のある版を使う。
# 既存の別クローンでも毎回 main を取得し直し、指定した版へ切り替える。
if [ ! -e "$B89_CLONE" ]; then
  git clone --branch main --single-branch https://github.com/hateniri/ai-native-office-suite.git "$B89_CLONE"
else
  git -C "$B89_CLONE" fetch origin main
fi
if [ "$WINDOWS_BUILD_REVISION" = batch90 ]; then
  revision=$(git -C "$B89_CLONE" log -1 --diff-filter=A --format=%H origin/main -- docs/BATCH90_ARTIFACTS.json)
else
  revision=$(git -C "$B89_CLONE" rev-parse --verify --quiet "$WINDOWS_BUILD_REVISION^{commit}")
  # ハッシュが指定の文字列で始まらなければ、ブランチ名・HEAD・タグ名などの指定なので止める。
  case $revision in "${WINDOWS_BUILD_REVISION,,}"*) ;; *) revision= ;; esac
fi
: "${revision:?指定した版が別クローンに見つからないか、コミットのハッシュでも batch90 でもない（ブランチ名・HEAD・タグ名は使えない。WINDOWS_BUILD_REVISION を確かめる）}"
git -C "$B89_CLONE" switch --detach "$revision"
head=$(git -C "$B89_CLONE" rev-parse HEAD)
[ "$head" = "$revision" ] || head=
: "${head:?別クローンを指定した版へ切り替えられない（別クローンの変更を確かめる）}"
git -C "$B89_CLONE" log -1 --format='build revision %H'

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
export seven="$B89/tools/mingw/usr/lib/7zip/7z"
"$seven" i | head -n 4
}
```

`apt-get download` はパッケージを取得し、`dpkg-deb -x` は指定したディレクトリに展開する。システムにパッケージを登録せず、sudo も使わない。deb の `usr/bin/7z` は絶対パス `/usr/lib/7zip/7z` を呼ぶラッパーなので、上の `seven` で展開先の実行ファイルを起動する。展開では alternatives が作られないため、上記の gcc のリンクを同じディレクトリに置いた。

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

## 第92の表示と梱包を既設の道具で再現する

第92の対象は検査済みの第89単体品4本・ローダー・既存表示8件。第91の製品変更を含む EXE を新規ビルドする場合は、そのビルドに対して依存関係と静的オブジェクトを再検査する。

既存の第89の道具で第92を再現する場合は、新しい Bash で次を実行し、直後の梱包手順から順に進む。`B89_CLONE` と `BUNDLE_TREE` は既存 Cargo workspace の外の絶対実体パスを指定する。梱包先とキャッシュには空の場所を使う。

```bash
set -eu
export TMPDIR=/tank/userdata/codex-tmp WINDOWS_NOTICE_BATCH=92
export CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=2
export B89=/tank/userdata/projects/ai-native-office-suite/target/batch89
export B89_CLONE=/tank/userdata/codex-tmp/windows-batch92-src
export B90=/tank/userdata/codex-tmp/windows-batch92-package
export BUNDLE_TREE=/tank/userdata/codex-tmp/windows-batch92-bundle
git clone --branch main --single-branch https://github.com/hateniri/ai-native-office-suite.git "$B89_CLONE"
revision=$(git -C "$B89_CLONE" log -1 --diff-filter=A --format=%H -- docs/BATCH92_ARTIFACTS.json)
git -C "$B89_CLONE" switch --detach "$revision"
```

## 梱包する単体 EXE と既存の表示をそろえる

以降は新規の `B90` の下に作成する。下の既定値は第89で展開した道具と、第90の生成スクリプトを含む別クローンを指す。新規ビルドでは、そのときの `B89` と `B89_CLONE` を引き継ぐ。

`WINDOWS_NOTICE_BATCH` は梱包する配布物のバッチ番号で、ZIP の名前 `batch<番号>-windows-x64-unsigned.zip` になる。第92の再現では上のブロックが `92` を設定する。第90の単体品を再梱包する場合は `90` を設定する。4本を新たにビルドした場合は、梱包する Bash でこのブロックの前に `export WINDOWS_NOTICE_BATCH=<このバッチの番号>` を実行する。ビルドと梱包を別の Bash で行う場合も、梱包側で設定する。未設定のときは、このブロックが梱包先を作る前に終了1で止まる。第101までは ZIP のブロックが未設定時に `90` を補っていたため、新規ビルドの梱包だけを別の Bash で行うと、中身は正しいのに第90の配布物と同じ `batch90-windows-x64-unsigned.zip` という名前になった（第101判定の留意1、第102の実測）。別のバッチの成果物と取り違えないよう、既定値を置かず、番号の指定を必須にした。

```bash
set -eu
: "${WINDOWS_NOTICE_BATCH:?梱包する配布物のバッチ番号を export WINDOWS_NOTICE_BATCH=<番号> で設定する}"
export TMPDIR=/tank/userdata/codex-tmp
export PATH="/tank/apps/tools/cargo/bin:/tank/userdata/.nvm/versions/node/v22.23.4/bin:$PATH"
export B90="${B90:-/tank/userdata/codex-tmp/windows-x64-package}"
export B89="${B89:-/tank/userdata/projects/ai-native-office-suite/target/batch89}"
export B89_CLONE="${B89_CLONE:-/tank/userdata/codex-tmp/windows-x64-src}"
export seven="$B89/tools/mingw/usr/lib/7zip/7z"
mkdir "$B90"
export stage="$B90/stage"
```

**第90・第92の既存の単体品を再梱包する場合**は、道具を用意し、梱包先を作り、次の手順で判定済みの第89 ZIP の13件を取り出す。この経路ではクロスビルドを省く。表示は再生成せず、「第三者表示の固定索引と配布時の検証（第93）」で第92の保管品を複製して照合するため、配布時に crate の取得や許諾文・SDK の配布元への接続は要らない。ネットワークを使うのは、リポジトリのクローン（第92の再現と `NOTICE_CLONE`）の取得だけ。表示を再生成する場合（ドリフト検知や表示の調べ直し）に要る取得と接続先は、「lockfile から第三者表示を生成する」とドリフト検知の節に記す。

```bash
base=c47bf30895ae5a670af2af90a6ae54d863939c49
if [ "${WINDOWS_NOTICE_BATCH:-90}" = 92 ]; then
  git -C "$B89_CLONE" diff --exit-code "$base" -- Cargo.toml Cargo.lock \
    ':(glob)crates/**/Cargo.toml' crates/office-desktop/Cargo.lock crates/office-desktop/tauri.conf.json
else
  git -C "$B89_CLONE" diff --exit-code "$base" -- Cargo.toml Cargo.lock crates
fi
prior=/tank/userdata/projects/ai-native-office-suite/target/batch89/packaging/batch89-windows-x64-unsigned.zip
echo "9c92781a9c1c345961d68823434f671425f241f9873c9b331956bf1808a15494  $prior" | sha256sum -c -
"$seven" x -y "-o$stage" "$prior"
```

**4本を新たに個別ビルドした場合**は、新しい空の `stage` を次のように組み立てる。`release` と `assets` はその4本を作ったときの出力先とソースを指す。第90では4本とも再リンクせず、第89 ZIP と同じ単体品を使った。

```bash
release="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
assets="$B89_CLONE/crates/office-pdf/assets"
mkdir -p "$stage/licenses"
cp "$release"/{office-mcp.exe,office-web.exe,office-inspect.exe,office-desktop.exe,WebView2Loader.dll} "$stage/"
cp "$B89_CLONE/LICENSE" "$stage/licenses/"
cp "$assets"/{OFL-1.1.txt,CC0-1.0.txt,krilla-LICENSE-APACHE.txt,krilla-LICENSE-MIT.txt,krilla-NOTICE.md} "$stage/licenses/"
cp "$assets/README.md" "$stage/licenses/PDF-ASSETS.md"
python3 - "$assets" "$stage/licenses/font-copyright.txt" <<'PY'
from pathlib import Path
import sys
assets, dest = map(Path, sys.argv[1:])
notices = ["© 2014-2021 Adobe (http://www.adobe.com/).", "© 2017-2024 Adobe (http://www.adobe.com/)."]
rows = []
for font in sorted(assets.glob("*.otf")):
    data = font.read_bytes()
    notice, = (n for n in notices if n.encode("utf-16-be") in data)
    rows.append(f"{font.name}\t{notice}")
assert len(rows) == 5
dest.write_text("\n".join(rows) + "\n", encoding="utf-8")
PY
```

## 梱包の環境変数（配布時も飛ばさない）

次の3行は、下の「lockfile から第三者表示を生成する」と「未署名 NSIS を生成する」の両方が前提とする。第100までは表示の生成ブロックの冒頭にあったため、配布時に生成ブロックを飛ばすと設定されず、NSIS の段が終了1で止まった（第100の1回目と第101の実測）。生成ブロックから切り離したこのブロックは、配布時も必ず実行する。

- `RUSTUP_HOME`: Tauri CLI は NSIS の生成時に `cargo metadata` を実行する。未設定だと rustup が使う toolchain を選べず、終了1になる。
- `PATH`: Tauri CLI が呼ぶ `makensis` は第89の MinGW 展開先にある。PATH にないと `failed to bundle project: cannot find binary path` で終了1になる。
- `PYTHONDONTWRITEBYTECODE`: 以降の Python がバイトコードを書かないようにする。

```bash
export RUSTUP_HOME="$B89/tools/rustup"
export PATH="$B89/tools/mingw/usr/bin:$PATH"
export PYTHONDONTWRITEBYTECODE=1
```

配布時は、表示を再生成せず、次の順に実行する（表示の生成は上流のドリフト検知や表示の調べ直しのときだけ行う）。どちらの経路でも、梱包先の `licenses/` に23件をそろえて照合してから、NSIS と ZIP を作る。

1. 既存の単体品を再梱包する場合: 「第92の表示と梱包を既設の道具で再現する」のブロック → 「梱包する単体 EXE と既存の表示をそろえる」の冒頭ブロック → 同節の既存単体品を取り出すブロック → このブロック → 「第三者表示の固定索引と配布時の検証（第93）」のブロック → 「未署名 NSIS を生成する」 → 「4本を格納する ZIP の作成と検査」
2. 4本を新たにビルドした場合: 「利用者領域に道具を用意する」 → 「同じターゲットで4本を個別にビルドする」 → 「梱包する単体 EXE と既存の表示をそろえる」の冒頭ブロック → 同節の新規ビルドのブロック → このブロック → 「第三者表示の固定索引と配布時の検証（第93）」のブロック → 「未署名 NSIS を生成する」 → 「4本を格納する ZIP の作成と検査」

ビルドと梱包を別の Bash で行う場合も、梱包側の Bash でこのブロックを実行する。

## lockfile から第三者表示を生成する

上の「梱包の環境変数」のブロックを実行してから進む。Python 3.11 以降と Cargo を使う。入力はルートと `crates/office-desktop` の `Cargo.toml`・`Cargo.lock`、4本のソース、ロックされた公開 `.crate`、第89の MinGW 展開先、同梱するローダー DLL。補完に使う上流の許諾文と Microsoft の SDK パッケージは URL と SHA-256 をスクリプトに固定した。初回は HTTPS で読み、2回目からは `blobs` の内容を再照合して使う。SDK は ZIP として読み取る。

```bash
export CARGO_HOME="$B90/cargo"
mkdir -p "$CARGO_HOME"
# 後続のオフライン metadata が読む他のターゲットの依存も、両 lockfile から取得する。
cargo fetch --locked --manifest-path "$B89_CLONE/Cargo.toml"
cargo fetch --locked --manifest-path "$B89_CLONE/crates/office-desktop/Cargo.toml"

for out in "$stage/licenses" "$B90/repeat"; do
  python3 "$B89_CLONE/tools/windows_notices.py" "$B89_CLONE" "$B90/blobs" "$out/crates"
  python3 "$B89_CLONE/tools/windows_native_notices.py" "$B90/blobs" \
    "$B89/tools/mingw" "$stage/WebView2Loader.dll" "$out/native"
done
diff -r "$stage/licenses/crates" "$B90/repeat/crates"
diff -r "$stage/licenses/native" "$B90/repeat/native"
```

- `windows_notices.py` が両 manifest に `cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-gnu` を実行する。各バイナリから通常依存の辺をたどり、通過する自前 crate を除いた配布元・名前・版の和集合を取る。第90では MCP 194、inspect 126、web 126、GUI 286、重複を除いて **331件**。第89判定の331件と名前・版・許諾式が全件一致した。各 `.crate` は対応する lockfile の SHA-256 で照合した。
- `licenses/crates/THIRD-PARTY-NOTICES.txt` に crate ごとの原文・出典・著作権表示を収める。`index.json` は配布元のソースアーカイブ、対象バイナリ、manifest の許諾式、本文の位置・長さ・SHA-256、著作権表示の出所を引ける。著者欄は独立した参考情報として保持する。ファイル名・宣言済み許諾ファイル・許諾ディレクトリに加え、許諾本文のある README とソース先頭の表示も調べる。原文の識別は既知の条文に基づく機械判定で、識別できなかった条項も記録する。
- 第90で見つかった crate 内の本文欠けは11件。そのうち8件を当時補完し、3件・4本文が残っていた。第92ではその3件の `.crate` と配布時の上流を全件照合した。どちらのルートにも、`brotli-decompressor` は BSD-3-Clause、`dunce` は CC0-1.0、`ident_case` は MIT の本文があった。`brotli-decompressor` の `src/context.rs` は MIT を、`ident_case` の `src/lib.rs` は Apache-2.0 と MIT を参照している。`dunce` の3つの選択肢は manifest に明記されている。[配布時リビジョン・原文・取得日・SHA-256](BATCH92_NOTICE_AUDIT.json)
- 3件の欠けには宣言された版の標準原文を補った。MIT と MIT-0 は SPDX のリスト v3.26.0、Apache-2.0 は Apache Software Foundation の原文を使う。`gaps.tsv` は crate 内での欠けと補完 URL を併記する。生成後の未確認本文は0件。標準文の氏名・年の空欄は原形を保ち、索引の `scope` に標準文の出所を記した。[crate 別の照合結果](BATCH92_NOTICE_AUDIT.json)
- 第90の著作権者未特定45件は、配布された全ファイルと当該版上流のパッケージ内・親の許諾表示を確認した。`winnow 1.0.5` は上流の `COPYRIGHT` に各寄与者による権利の留保と nom の Geal ほかの寄与を明記しており、全文を追加した。残る44件のうち4件で、Unicode データ2版、libyaml の C コード、zmij の C++ コードについて出所と権利者表示を確認し、その範囲を明示して同梱した。他の40件は調査範囲内で該当する明示表示を特定できなかった。[45件の個別台帳](BATCH92_NOTICE_AUDIT.json)

### ローダー DLL と MinGW の再配布条件

- `WebView2Loader.dll` のファイル版は `1.0.3800.47`。Microsoft が NuGet で公開した同版の `runtimes/win-x64/native/WebView2Loader.dll` と全バイトが一致した。SDK の `LICENSE.txt` はバイナリとともに著作権表示・条件・免責を文書等に再掲すること、無断で Microsoft や寄与者の名を推奨・宣伝に使わないことを定める。`licenses/native/WebView2-SDK-LICENSE.txt` と `WebView2-SDK-NOTICE.txt` に原文を同梱した。NuGet の `requireLicenseAcceptance` は `false`。WebView2 Runtime は別途必要で、今回の ZIP と NSIS に Runtime 本体は入れていない。[Microsoft の版指定 SDK と許諾文](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47/License)・[Microsoft のローダー配布手順](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution#files-to-ship-with-the-app)
- MinGW-w64 13.0.0 は、静的ランタイムの一部についてバイナリ配布時にも著作権・条件・免責の添付を求め、上流は一括表示 `COPYING.MinGW-w64-runtime.txt` の同梱を案内している。4本の PE に `__mingw_setusermatherr`、`___chkstk_ms`、`_Unwind_Resume` 等の定義を確認した。`licenses/native` に上流のランタイム表示全文（gdtoa 等を含む）、全体の COPYING、MinGW の他の部分との適用区分、使用 deb の copyright を収めた。[MinGW-w64 13.0.0 のランタイム表示](https://github.com/mingw-w64/mingw-w64/blob/v13.0.0/COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt)・[上流の適用区分](https://github.com/mingw-w64/mingw-w64/blob/v13.0.0/COPYING.MinGW-w64/COPYING.MinGW-w64.txt)
- GCC 13.2 の libgcc 等には対象ファイルごとに GPLv3 と GCC Runtime Library Exception 3.1 が適用される。例外第1項は独立したモジュールとの結合、対象コードの全生成工程が適格であることを条件に、その結合物を当該モジュールと両立する条件で配布できるとする。GPLv3、例外全文、使用したランタイム deb の copyright を同梱した。DLL インポート一覧だけでは個々の静的オブジェクトの由来・例外適用は確定しない。`licenses/native/sources.json` が配布元と同梱原文のハッシュを結ぶ。[GCC 13.2 の例外本文](https://github.com/gcc-mirror/gcc/blob/releases/gcc-13.2.0/COPYING.RUNTIME)

## 未署名 NSIS を生成する

Tauri CLI 2.13.0 が作業用 manifest を調整し、一時的に GUI のバンドル種別を `UNK` から `NSS` に置き換える。単体品を保存した `stage` と別の worktree・ターゲット出力先を使う。`resources.json` は許諾ファイルとインストール先の相対パスだけを追加する。製品リポジトリの `tauri.conf.json` を編集する必要はない。

```bash
bundle_tree="${BUNDLE_TREE:-$B90/bundle-src}"
git -C "$B89_CLONE" worktree add --detach "$bundle_tree" HEAD
tauri_cli=/tank/userdata/projects/ai-native-office-suite/target/checker68/tools/tauri-cli/node_modules/.bin/tauri
export NSISDIR="$B89/tools/mingw/usr/share/nsis"
export CARGO_TARGET_DIR="$B90/nsis-target"
export XDG_CACHE_HOME="$B90/cache" XDG_CONFIG_HOME="$B90/config" XDG_DATA_HOME="$B90/data" XDG_STATE_HOME="$B90/state"
release="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
mkdir -p "$release" "$XDG_CACHE_HOME"
# 既取得の nsis_tauri_utils 0.6.1 があればコピーする。空なら CLI が取得・照合する。
if [ -d "$B89/cache/tauri" ]; then cp -a "$B89/cache/tauri" "$XDG_CACHE_HOME/"; fi
cp "$stage"/{office-desktop.exe,WebView2Loader.dll} "$release/"
python3 - "$stage" "$B90/resources.json" <<'PY'
import json, sys
from pathlib import Path
stage, dest = map(Path, sys.argv[1:])
resources = {str(p.resolve()): p.relative_to(stage).as_posix()
             for p in sorted((stage / "licenses").rglob("*")) if p.is_file()}
dest.write_text(json.dumps({"bundle": {"resources": resources}}), encoding="utf-8")
PY
cd "$bundle_tree/crates/office-desktop"
ulimit -c 0
"$tauri_cli" bundle --target x86_64-pc-windows-gnu --bundles nsis --ci --no-sign --config "$B90/resources.json"
cmp "$release/office-desktop.exe" "$stage/office-desktop.exe"
installer="$release/bundle/nsis/Office Editor_0.1.0_x64-setup.exe"
file "$installer"
objdump -p "$installer" | rg 'Security Directory'
stat -c %s "$installer"
sha256sum "$installer"
"$seven" l -slt "$installer"
"$seven" x -y "-o$B90/nsis-extracted" "$installer"
diff -rq "$stage/licenses" "$B90/nsis-extracted/licenses"
(cd "$B90/nsis-extracted" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum)
```

第90では旧失敗スクリプト＋当時の EXE の複写、上の CLI コマンドの `--config` を省いた元手順、表示同梱手順を各2回実行し、**6回とも終了0**。元手順は各8件、表示同梱版は各29件を展開した。6本のスタブはいずれも PE32 / Intel i386、証明書表の位置・長さは0。ペイロードの GUI とローダーは x64。CLI 成功時は元 EXE が復元され、単体品との `cmp` が通る。第89のように失敗してハッシュが変わった場合だけ、保存した単体品で作業用コピーを復元する。単体品の控えがない場合は同じ manifest と設定で GUI を再リンクする。

同じ入力で再生成しても、NSIS インストーラー本体のサイズと SHA-256 は試行ごとに変わり得る。再生成時は展開後の全ファイル（第90は29件、第92は31件）の相対パス・サイズ・SHA-256 を対象バッチの照合表と突き合わせる。インストーラー本体の SHA-256 は保管した個体の識別に使う。

表示同梱版の2回目は **7,124,429 B**、SHA-256 `5b315a2f30f264c53c7cf4ba787ac29fe2ffc51cd72caa9cfff5fc90866eb1dc`。デスクトップ、ローダー、NSIS の補助ファイル6件、`licenses/` の21件が入った。第90の保管先は `target/batch90/packaging/Office Editor_0.1.0_x64-setup.exe`。各回の時刻・負荷・空き容量、サイズ・SHA-256 と、各構成の全ファイル名・サイズ・SHA-256 を照合表に記録した。同じ構成の2回は展開後の全件が一致した。照合表の各 `trial` にある `member_set` が `member_sets` の一覧を指す。各回のコマンド・生ログ・展開物は `target/batch90/nsis/trial.sh` と同階層の `raw-1`、`raw-2`、`cli-1`、`cli-2`、`with-notices-1`、`with-notices-2` にある。[NSIS 各回の照合表](BATCH90_ARTIFACTS.json)

第89の 07:11〜07:14 UTC は CLI が終了1、同じ入力 `eed17d1b…` を処理した `makensis` が3回とも終了135。`/tmp` の匿名ファイルを `MAP_SHARED` した箇所で `SIGBUS / BUS_ADRERR` を記録した。今回再現しなかった一時的失敗で、原因は未確定。当時のトレースには `write`・`ftruncate`・`fallocate` と当時の空き容量がなく、tmpfs の空きやメモリ状態との関係は推測にとどまる。`makensis` 3.10 は `TMPDIR` の指定下でも RAM 上の `/tmp` に `O_TMPFILE` を開き、終了時に解放する。成果物・キャッシュは `/tank` に残す。再発時は、再実行の前後で `date -u`・`cat /proc/loadavg`・`df -B1 /tmp` と終了コードを採り、生成先の `nsis/x64` の複写で `strace -f -e trace=openat,lseek,write,writev,pwrite64,ftruncate,fallocate,mmap,munmap -o "$B90/nsis-io.trace" makensis -V4 installer.nsi` を実行する。[第89判定の一次証拠と再現条件](REVIEW_BATCH89.md)

## 4本を格納する ZIP の作成と検査

同じ `stage` を使う。ZIP は CLI 3本も必要な場合や、インストーラーを使わずに展開する場合の選択肢。GUI は WebView2 Runtime 導入済みの Windows x64 が対象で、ZIP を展開しても Runtime は導入されない。NSIS は GUI 用で、Runtime 不在時にブートストラッパーを取得する `downloadBootstrapper` 設定を含む。いずれも配布候補とするには末尾の条件確認が必要である。

```bash
archive="$B90/batch${WINDOWS_NOTICE_BATCH:?梱包する配布物のバッチ番号を設定する}-windows-x64-unsigned.zip"
python3 - "$stage" "$archive" <<'PY'
from pathlib import Path
from shutil import copyfileobj
from zipfile import ZipFile, ZIP_DEFLATED, ZipInfo
import sys

stage, dest = map(Path, sys.argv[1:])
with ZipFile(dest, "x") as archive:
    for path in sorted(p for p in stage.rglob("*") if p.is_file()):
        entry = ZipInfo(path.relative_to(stage).as_posix(), (1980, 1, 1, 0, 0, 0))
        entry.compress_type = ZIP_DEFLATED
        entry.external_attr = 0o100644 << 16
        with path.open("rb") as src, archive.open(entry, "w") as dst:
            copyfileobj(src, dst, 1024 * 1024)
with ZipFile(dest) as archive:
    assert archive.testzip() is None
PY
stat -c %s "$archive"
sha256sum "$archive"
"$seven" t "$archive"
"$seven" x -y "-o$B90/zip-extracted" "$archive"
diff -rq "$stage" "$B90/zip-extracted"
(cd "$stage" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum) > "$B90/stage.sha256"
(cd "$B90/zip-extracted" && sha256sum -c "$B90/stage.sha256")
```

第90の `target/batch90/packaging/batch90-windows-x64-unsigned.zip` は **26件、106,141,716 B**、SHA-256 `a4761e20d90a351c740a045bde88f264d5ffba8500ba78086256cdd981a325c9`。展開後は 196,019,431 B。元の13件は第89と全バイト一致し、追加した13件は crate 表示3件とネイティブ部品の表示・出典10件。全件について CRC-32、サイズ、SHA-256 を調べ、7-Zip による別展開も元ファイルと照合した。[ZIP 各メンバーの CRC・SHA-256](BATCH90_ARTIFACTS.json)

## 第92の再生成・展開の照合

空の Cargo キャッシュと補完キャッシュを2組用意し、各組で2回生成した。4回とも生成した15ファイル（crate 3、ネイティブ12）がバイト一致した。331件のアーカイブを lockfile と照合し、索引の622区間を原バイトと照合した。第90から9区間増え、8 crate の表示内容が変わった。ほかに304件の索引では開始位置だけが移動した。[入力・生成・展開後のファイル別照合表](BATCH92_ARTIFACTS.json)

| 保管ファイル（`target/batch92/packaging/`） | 展開後 | 第90との差分 |
| --- | ---: | --- |
| `batch92-windows-x64-unsigned.zip` | 28件 | 既存22件が一致、表示4件を更新、Cephes 表示2件を追加 |
| `Office Editor_0.1.0_x64-setup.exe` | 31件 | 既存25件が一致、同じ表示4件を更新、同じ2件を追加 |

ZIP の元の13件は第89とバイト一致した。NSIS の GUI・ローダー・補助6件は第90の展開後の同名ファイルと一致した。両形式の `licenses/` 全23件をステージと比較した。再生成した個体の照合には、表のファイル名ごとに展開後の相対パス・サイズ・SHA-256 を使う。[第92の両形式のメンバー一覧](BATCH92_ARTIFACTS.json)

## 第三者表示の固定索引と配布時の検証（第93）

第92の `licenses/` 23件（3,785,504 B）を [固定索引](THIRD_PARTY_NOTICES_INDEX.json) に記録した。各ファイルの相対パス、バイト数、SHA-256、出所が載っている。索引は保管済みの第92 ZIP から作った。NSIS とステージ、2つの展開先の各23件、[第92の照合表](BATCH92_ARTIFACTS.json) の両形式とも一致している。第92同梱品2本の SHA256SUMS と再展開の照合結果は [第93の照合表](BATCH93_ARTIFACTS.json) にある。

**配布時は表示を再生成しない。** 固定索引と一致する保管済みの `licenses/` を複製し、ハッシュが一致することだけを確認する。複製元には第92の保管個体（ZIP の `licenses/`、または `target/batch92/packaging/stage/licenses`）を使う。検証はネットワークを使わない。

検証と下のドリフト検知には、`tools/check_notices_drift.py` と `docs/THIRD_PARTY_NOTICES_INDEX.json` を含むコミット（`5912cb2` 以降、通常は main の最新）のクローン `NOTICE_CLONE` を使う。第92の再現手順で `B89_CLONE` を固定する `0c79142` には、この2ファイルがない。そのため `B89_CLONE` とは別のクローンにする。第92の再現手順の `B89_CLONE` は `0c79142` のまま変えない。`NOTICE_CLONE` も既存の Cargo workspace の外の実体パスに置く。クローンの取得だけはネットワークを使う。

複製元 `source_licenses` は、23件が直下にある `licenses` ディレクトリそのものを指す。既定値は第92の保管ステージ。ZIP から取り出す場合は、空のディレクトリに `licenses/` だけを展開し、その `licenses` を指定する（コメントの2行）。`stage` は梱包手順と同じ梱包先を指す。梱包手順が `$stage/licenses` を先に作っていても、未作成でもよい。複製は `"$source_licenses/."` から `"$stage/licenses/"` へ中身を写すため、何度実行しても `licenses/licenses/` のような入れ子はできない。下のブロックは、そのまま2回続けて実行しても同じ結果になる。

```bash
set -eu
: "${stage:?梱包先の stage を先に設定する}"
export NOTICE_CLONE="${NOTICE_CLONE:-/tank/userdata/codex-tmp/windows-notices-check}"
if [ ! -d "$NOTICE_CLONE/.git" ]; then
  git clone --branch main --single-branch https://github.com/hateniri/ai-native-office-suite.git "$NOTICE_CLONE"
fi
git -C "$NOTICE_CLONE" merge-base --is-ancestor 5912cb2 HEAD   # 終了0なら検証用の2ファイルを含む
test -f "$NOTICE_CLONE/tools/check_notices_drift.py" && test -f "$NOTICE_CLONE/docs/THIRD_PARTY_NOTICES_INDEX.json"

source_licenses="${source_licenses:-/tank/userdata/projects/ai-native-office-suite/target/batch92/packaging/stage/licenses}"
# ZIP から取り出す場合（zip は保管 ZIP のパス）: notice_src=$(mktemp -d); "$seven" x -y "-o$notice_src" "$zip" 'licenses/*'
#                       source_licenses="$notice_src/licenses"
test -f "$source_licenses/crates/THIRD-PARTY-NOTICES.txt"   # licenses ディレクトリそのものを指しているか
test ! -L "$stage/licenses"   # 梱包先の licenses がリンクなら止める（実ディレクトリに複製するため）
mkdir -p "$stage/licenses"
cp -a "$source_licenses/." "$stage/licenses/"
python3 -B "$NOTICE_CLONE/tools/check_notices_drift.py" verify "$stage/licenses"   # 0 なら全件一致
```

`verify` は索引にない余分なファイル（`EXTRA`）、欠けているファイル（`MISSING`）、バイト数か SHA-256 が違うファイル（`CHANGED`）を1行ずつ出し、1件でもあれば終了値1を返す。全件一致なら0。`$stage/licenses` に前の生成物など索引にないファイルが残っていると、`EXTRA` として終了値1になる。その場合は梱包先を作り直す。

検証できない場合は終了値2を返し、traceback は出さず、理由を1行で出す。該当するのは次の場合。

- 索引がない、読めない、形式が壊れている、ファイル一覧が空
- 検証するディレクトリがない、またはディレクトリでない
- 検証するディレクトリそのもの、またはその下のサブディレクトリを読めない（`chmod 000` など。第95までは読み飛ばして `MISSING`・終了値1になっていた）
- サブディレクトリの名前は読めるが中に入れない（`chmod 644`・`444` など。第96までは `MISSING`・終了値1になっていた）
- ファイルや項目の情報を読めない、ファイルの中身を読めない

終了値2は差分ありの1とも、一致の0とも区別できる。

検証先ディレクトリの下にあるシンボリックリンクはたどらない。ファイルへのリンク、ディレクトリへのリンク、壊れたリンク、その他の通常ファイルでもディレクトリでもない項目（FIFO など）は、索引にない内容として差分に数え、終了値1にする。索引にないパスなら `EXTRA`、索引が通常ファイルを期待するパスなら `NOTFILE` と出す（第96までは、ディレクトリへのリンクは数えられずに無視され、ファイルへのリンクは指す先の中身で照合されていた）。終了値2ではなく1にするのは、検証先は読めており、索引と違うものがあることまでは確かめられたからである。ZIP・NSIS の展開ではリンクは作られないので、配布物の正しい複製ではリンクは現れない。

この「たどらない」は検証先の下の項目についての規則である。`verify` に渡した検証先のパスそのものがシンボリックリンクの場合は、利用者が明示したパスなので、リンク先のディレクトリを検証する。上の手順は `test ! -L "$stage/licenses"` で、梱包先の `licenses` が既にシンボリックリンクなら複製の前に止まる（`set -eu` のため終了値1）。この確認を通った後は `mkdir -p` が実ディレクトリを作るか既存の実ディレクトリを使うので、配布時の手順では検証先そのものがリンクになる場合は起きない。確認がないと、`mkdir -p` は既存のリンクを残して終了0になり、23件はリンク先に複製され、`verify` はリンク先を検証して0を返すが、梱包先 `$stage` の中には実体が入らない。

ディレクトリはそれ自体を数えない。索引は通常ファイルだけを固定しており、索引にない空のディレクトリには表示の内容がないので、差分にしない（終了値は変わらない）。権限が `755` でも、名前は読めるが中に入れない `644` でも同じで、中身がなければ調べる項目がないため終了値2にもならない。ただし、名前の一覧を取れない空のディレクトリ（`000`・`311`）は、空かどうかを確かめられないので、上の「読めない」の規則どおり終了値2になる。

### 上流のドリフト検知（オンライン前提）

`tools/check_notices_drift.py regenerate` は、実行したクローン（`NOTICE_CLONE`）の両 lockfile とソースを入力にする。新しい作業ディレクトリに次の4つを用意して、表示23件を作り直す。

- 空の Cargo home
- 空の補完キャッシュ
- `cargo fetch --locked` による両 manifest の取得
- 上の2本の生成スクリプト

リポジトリから写す7件とフォント表示1件も同じ手順で作り直す。そのうえで、23件すべてを固定索引と比べる。終了値は次のとおり。

| 終了値 | 意味 |
| ---: | --- |
| 0 | 差分なし |
| 1 | 差分があり、一覧を出力した |
| 2 | 生成に失敗した。外部コマンドの非0終了、コマンドの不在、複製元の欠落、件数違いなど、生成過程の例外はすべてこの値にする。索引を読めない場合は、ダウンロードの前にこの値で止まる。traceback は出さず、理由を1行で出す |

この再生成は、次の配布元への HTTPS 接続を前提とする。

- crates.io の索引・アーカイブ
- GitHub、Mozilla、NuGet、Apache、Unicode、Netlib

取得物はスクリプトに固定した SHA-256 で照合する。空のキャッシュから完全にオフラインで再生成することは構造的にできないため、手順に含めない。`--cargo-home` と `--cache` を指定すると既存のキャッシュを使える。その場合も SHA-256 は照合する。

```bash
export RUSTUP_HOME="$B89/tools/rustup" TMPDIR=/tank/userdata/codex-tmp
python3 -B "$NOTICE_CLONE/tools/check_notices_drift.py" regenerate \
  --mingw "$B89/tools/mingw" --loader "$stage/WebView2Loader.dll" --work-parent /tank/userdata/codex-tmp
```

第93では空のキャッシュから実行し、終了値は0だった。23件すべてが索引と一致した。取得量は次のとおり。

- crate アーカイブ: 522件、Cargo home 791,938,544 B
- 補完原文: 20件、9,140,507 B

1件を改変した複製で2通り試し、どちらも終了値1になった。

- 再生成した表示の複製で `native/gcc-COPYING3` に1バイトを追加し、`verify` で検査した。
- 索引の複製で `crates/gaps.tsv` の SHA-256 を書き換え、`regenerate` で比べた。

第94では生成失敗の扱いを直し、次の5通りがいずれも終了値2になり、traceback を出さないことを確かめた。

- `cargo` が PATH にない
- 存在しない MinGW を指定した
- 作業ディレクトリの親がない
- 複製元 `CC0-1.0.txt` が欠けたリポジトリの複製
- フォントを1本減らしたリポジトリの複製（件数違い）

差分なしの0と差分ありの1は第93と同じ結果だった。

差分が出たときは、上流や依存が変わったことを示す。その場合は配布を止め、新しいバッチで表示を調べ直したうえで、索引を作り直す。

### フロントエンドの第三者依存

`crates/office-web/ui` は11ファイルで、第三者依存はない。第93で実測した根拠は次のとおり。[ファイル別のバイト数・SHA-256](BATCH93_ARTIFACTS.json)

- 構成: `app`・`dom`・`sheets`・`templates` の各 `.ts` と `.js`、`index.html`、`style.css`、`tsconfig.json`
- 読み込み: `import` は同じディレクトリの `./dom.js`・`./sheets.js`・`./templates.js` だけ。`index.html` が読むのは `/style.css` と `/app.js` だけ
- 外部参照: 11ファイルとも `http://`・`https://` の参照は0件
- CSS: `style.css` に `@import`・`url(`・`@font-face` はなく、フォントは利用者環境の既存フォント名を指定するだけ
- 生成コード: `tsconfig.json` の出力先は ES2022 で、`tslib` 等の補助関数は出力に入っていない
- パッケージ: リポジトリ全体に `package.json`・lockfile・`node_modules`・`vendor/`・`.min.js` はない

`office-web` は `.js`・`index.html`・`style.css` を `include_bytes!` で埋め込む。デスクトップの `frontendDist` は同じディレクトリを指す。どちらも第三者のコードを含まないため、表示に追加するものはない。依存を追加したときは、索引と表示を作り直す。

## 送付前の要対応と実機確認

| 対象 | 第92で確認した事実 | 送付前の要確認 |
| --- | --- | --- |
| Rust の許諾と表示 | 3件・4本文を標準原文で補完。45件中1件は寄与者に帰属する旨の明示を確認し、4件は構成部分について表示を追加した。 | 各 crate に適用する許諾、全体の権利者名を特定できない44件の扱い、追加表示の要否を担当者が確認する。 |
| MPL-2.0 のソース | GUI の通常依存木にある `cssparser`、`cssparser-macros`、`dtoa-short`、`option-ext`、`selectors` の版固定 URL は2026-12-10 UTC にすべて HTTP 200。取得物は索引・lockfile の SHA-256 と一致し、全65ファイルが第89ビルド時の Cargo 展開物とバイト一致した。 | 送付時にも受領者が索引の URL と取得方法を利用できるか確認する。最終品に変更があれば、その変更を含む対応ソースの提供方法を確認する。 |
| MinGW-w64 / Cephes | `libmsvcrt.a` の `cbrt.o` は再配置を除く437 B が4本の EXE と一致。v13.0.0 の `math/cbrt.c` は PD 表記と `cephes_mconf.h` の参照を持つ。Netlib 版と近似式の係数5個が一致し、原著作者 Stephen L. Moshier の表示と Netlib の利用説明を同梱した。 | 上流一括表示の Cephes に関する FIXME、ファイル別表示、実装の差を踏まえ、静的に取り込んだ部分の条件を確認する。 |
| MinGW-w64 / Wine | 同版の `msxml.idl` は Wine 10.8 とバイト一致し、LGPL-2.1 以降と著作権者2名を明記する。WIDL が生成した `msxml.h` は、PE と機械語が一致する6オブジェクトに対応したソースの再プリプロセスで参照された。 | 宣言・マクロ・インライン実装のどの部分が実際のターゲットコードに残ったかと、その範囲の表示・ソース提供要否を確認する。 |
| GCC Runtime Library Exception 3.1 | `libgcc_eh.a(unwind-seh.o)` は再配置を除く1,531 B が4本で一致し、対応するソースに例外が明記されている。`___chkstk_ms` で一致した実装は Rust の `compiler_builtins`。 | 例外の対象ファイル、結合するモジュールの独立性、事前ビルド分を含むすべての Target Code の生成工程が第0–1項の条件を満たすか、最終構成で確認する。 |

MPL の個別 URL・ソース照合値と、各ランタイムのオブジェクト名・PE 内位置・比較したソース・例外本文は台帳に記録した。[crate・MPL の一次資料](BATCH92_NOTICE_AUDIT.json)・[静的ランタイムの一次資料](BATCH92_NATIVE_AUDIT.json)・[MPL 2.0 第3.1–3.2項](https://www.mozilla.org/en-US/MPL/2.0/#responsibilities)・[GCC 13.2 の例外本文](https://github.com/gcc-mirror/gcc/blob/releases/gcc-13.2.0/COPYING.RUNTIME)

`Office Editor`、`org.example.office-editor`、`0.1.0` は仮置き。配布前に担当者が確認する。署名・MSVC 用 SDK の取得と同意・ベータ送付は本バッチの対象外。NSIS 生成は dev-01 で完了した。Windows 実機での DLL 解決、起動、インストール・アンインストール、GUI 操作はいずれも未実施。
