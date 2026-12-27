# ライセンス切り替えに先立つ事実確認（2026-12-27）

## 確認結果

- Git の全参照からたどれる608コミットの著者欄は2名義・3アドレス。main は537コミット。マージ済みPRは検索結果0件。配布版の履歴に含まれるのは Shota Imai 名義の498件で、共同著者欄の記録もある。名義と実際の作業者の対応、権利の帰属は要確認。
- dev-01 の配布実物4本は、配布時の検査値と全件一致した。全形式に Noto のOTF 5本と SIL Open Font License 1.1 の本文がある。PDF用のICCプロファイルも全形式で実行ファイル中に見つかった。
- **Linux AppImage に `libjbig.so.0` があり、同梱の `libjbig0/copyright` は `Files: *` に `GPL-2+` と記す。** GTK、GLib などの共有ライブラリと LGPL の記載もある。実行時の読み込み範囲、該当する条件やその充足は要確認。
- 配布版の Cargo.lock 2本にある外部依存は重複を除いて566件。LGPL を選択肢に含む2件は配布対象の依存ツリーには出なかった。MPL-2.0 の5件は Desktop の通常依存に出た。ネイティブライブラリは Cargo とは別に調べた。

この報告の範囲は事実の記録まで。ライセンスの選択・変更、職務著作の該当性、許諾条件の適用や適合性の判定は行っていない。配布物の再ビルド・再配布、リリース操作、関係者への送付も行っていない。

## 1. 調査の起点と負荷

`yokohama-dev-01` でリポジトリを新規に全履歴クローンし、`git fetch origin` と `git merge --ff-only origin/main` を実行した。作業開始時に次の3値が一致し、作業ツリーはクリーン、`git rev-parse --is-shallow-repository` は `false` だった。

| 確認対象 | 実測値 |
| --- | --- |
| `git rev-parse HEAD` | `ef00258f99c4b4553984b41bb7340a92ff7d6f5e` |
| `git rev-parse origin/main` | `ef00258f99c4b4553984b41bb7340a92ff7d6f5e` |
| `git ls-remote origin refs/heads/main` | `ef00258f99c4b4553984b41bb7340a92ff7d6f5e` |

1分負荷は `/proc/loadavg` の先頭値。以下は2026-12-27 UTC。16以上では重い処理の開始を待った。例えば deb は07:50:12に16.07、07:50:42に16.79で待機。AppImage の再確認でも07:52:28に18.84、07:53:58に16.00で待機した。

| 開始時刻 | 処理 | 1分負荷 |
| --- | --- | ---: |
| 07:48:03 | クローン | 9.62 |
| 07:49:30 | 配布4本のSHA-256照合 | 11.46 |
| 07:51:12 | deb 展開 | 13.80 |
| 07:51:13 | AppImage の先頭候補を検査 | 13.80 |
| 07:51:15 | Windows NSIS 展開 | 13.10 |
| 07:51:19 | macOS DMG 展開 | 12.77 |
| 07:54:28 / 07:54:29 | AppImage の位置再確認 / 展開 | 14.78 / 14.78 |
| 07:56:12 | Git 全履歴のファイル内容検索 | 15.25 |
| 07:57:20 | Cargo キャッシュ準備 | 14.18 |
| 07:57:22 / 07:57:28 | Cargo metadata 取得（PDF / Desktop） | 14.18 / 13.52 |
| 07:57:29 | 展開物・フォント・実行ファイル照合 | 12.76 |
| 07:58:13 / 07:58:32 | crate 検査値照合 / 手続きマクロ除外の比較 | 13.87 / 15.97 |

## 2. 著者・外部貢献・取り込みの記録

### 著者の実測

調査起点までの履歴を固定した。`git rev-list --count --all`、`git rev-list --count HEAD`、`git rev-list --count 7927c1c` をそれぞれ `git log --format='%H%x09%an%x09%ae%x09%at'` の該当範囲と照合した。アドレスは集計後にドメインだけを表示した。表の期間は全参照での著者日時（UTC）。コミットの重複はハッシュで除いた。

| 著者欄の表示 | メールドメイン | 全参照 | main | 配布版まで | 最初～最後 |
| --- | --- | ---: | ---: | ---: | --- |
| Shota Imai | `datavault.co.jp` | 2 | 2 | 2 | 11/29 09:39:50～11/29 10:12:36 |
| Shota Imai | `users.noreply.github.com` | 602 | 534 | 496 | 11/29 09:42:06～12/27 02:14:20 |
| ZEN (office line) | `uphash.net` | 4 | 1 | 0 | 12/23 05:22:00～12/25 20:06:39 |
| **合計** | **表示名2、アドレス3** | **608** | **537** | **498** | **2026年** |

- 表示名で集約すると Shota Imai 604件、ZEN (office line) 4件。コミッター欄も名義・ドメイン別の件数が上表の全参照列と一致した。
- origin の8ブランチ、6タグを含む。main にない71件は `converter/conv-1` の65件と `release/` 6ブランチの各1件。リリースの W49～W51 は Shota Imai、W52・W52-b115・W52-b115b は ZEN (office line) 名義。リリースタグ6本はmain側のコミットを指すため、タグだけではリリース枝の6件を拾えない。ルートコミットは `51a881f` の1件。
- `Co-Authored-By` には Claude Opus 5.5（`anthropic.com`）106件、5.6（同ドメイン）3件。109件とも著者欄は Shota Imai、main に含まれ、うち95件は配布版までの履歴に含まれる。これらはコミットへの付記なので総数に加算しなかった。

後から同じ集合を数え直すには、当時の各ブランチ先端を固定して次を実行する。

```sh
git rev-list --count ef00258 b17d691 6a2e02a af83f5f 07c25e3 b7a6b03 4238a3e 7900ee3
```

### 外部PRとソースの調査

- GitHub の `repo:hateniri/ai-native-office-suite is:pr is:merged` に該当するPRは0件。`git rev-list --all --merges --count` は0。全履歴のメッセージに `Merge pull request`、`(#番号)`、`cherry picked from commit`、`git-subtree` の定型記録も見つからなかった。これらの検索では、直接コミットや出典を書かずに転記された素材の由来までは確定できない。
- 起点の追跡ファイル672件と、`git log --all --name-only --no-renames` に現れた過去のパス849件を確認した。`vendor/`、`third_party/`、`third-party/`、`node_modules/`、`.gitmodules` 等の外部コード一括収録用のパスと、起点の Git サブモジュールは検出しなかった。
- `git rev-list --objects --all` と `git cat-file --batch` でファイル内容2,307種類を走査。NULを含む71件は本文検索から分け、テキスト2,236件に `copied from`、`adapted from`、`derived from`、`SPDX-License`、`copyright`、URL、出典・引用・転載・移植・由来等を照合した。Rust、JS、TS、Python、C、シェル、HTML、CSS、CJS、パッチの該当箇所を点検した。製品ソースに第三者コードの直接コピーを明記した箇所は見つからなかった。`vendor` の例は未知属性の試験、`08b850a` の `derived from` は変換器自身の入力データの説明だった。

| 外部由来の記録・調査箇所 | 観測した事実 |
| --- | --- |
| `crates/office-pdf/assets/README.md`、`79e6911`、`098ef64` | Noto CJK の固定版、krilla 0.8.2 由来のICC、CC0本文、フォントのOFL本文、krillaのMIT・Apache本文とNOTICEを収録。実物との突合は第3節。 |
| `crates/office-pdf/assets/krilla-NOTICE.md` | krilla 側が resvg（MPL）、typst、svg2pdf、vello（各 Apache 2）由来の部分を記載。各部分がこのビルドに含まれるかは要確認。 |
| `tools/windows_notices.py`、`tools/windows_native_notices.py`、`docs/THIRD_PARTY_NOTICES_INDEX.json` | WebView2、MinGW、GCC、Netlib等の取得元や検査値を記録。索引は第92の別のWindows ZIPの23件を指す。今回のNSISの同梱物には加えていない。 |
| `origin/converter/conv-1` の `corpus/README.md`、`corpus/inputs.tsv`、`c49486f`、`332220d` | 固定40冊中、公式配布様式28冊。小樽市の請求書3冊と国土交通省北海道開発局の `mlit_bond_notice.xlsx` 1冊はテスト用に原本を追跡し、残り24冊は取得先を記録。別ブランチの検証データで、配布実物4本のファイル一覧に当該Excel原本はない。 |

## 3. 配布した 0.1.0-beta.1 の実物

### 3.1 所在と同一性

`~/projects/ai-native-office-suite/target/batch114/` で `RECORD.md`、`artifacts/`、`dist/`、`dist.manifest.json`、`SHA256SUMS.txt` を確認し、`dist/` の4本を展開した。`feab8e7:target/batch114/` の検査値ファイルとmanifestは手元の記録にバイト一致。Desktop 実行 `50473618266`、ビルド元 `7927c1c5217e739b8fc73600c2b9ec1457729140` に対応する。`docs/REVIEW_BATCH114.md` 第(2)項と公開時の照合記録も参照した。

`dist/` で `sha256sum -c SHA256SUMS.txt` を実行して4/4一致。検査値ファイルは430 B、SHA-256 は `b64793d1f0e17f4d4c82b0c4aa054883107c8cfe056636487dce671902a57b35`。これは下表の4本には含めない。

| 配布ファイル名 | 実物 B | SHA-256 |
| --- | ---: | --- |
| `JKOffice-0.1.0-beta.1-linux-amd64.deb` | 87,838,612 | `d74dd2abccc2a26952ae3e230c89aac5c681504ceb16cabb73912d76c6283a91` |
| `JKOffice-0.1.0-beta.1-linux-x86_64.AppImage` | 162,904,568 | `ad7e143712543b737897d8bbc56020fad2944b7a6beb346c87523672ec7620f2` |
| `JKOffice-0.1.0-beta.1-macos-aarch64.dmg` | 84,987,468 | `db4a70147a1e5b8712ac73bbbc07162527368eef1c426e343c7b72cce1d9397d` |
| `JKOffice-0.1.0-beta.1-windows-x64-setup.exe` | 67,168,298 | `18bebe698f7f0aa44490d5d3eea1b6ff19ec93e91c6ee26835a155b91c2bc425` |

### 3.2 展開と件数

通常ファイルは展開後の論理サイズを合算し、ディレクトリとリンク先の重複を除いた。ファイル名・サイズ・リンク先の全件は付録A・Bに掲載した。インストーラーは起動していない。

| 形式 | 展開方法 | 通常ファイル | リンク | 通常ファイル合計 B |
| --- | --- | ---: | ---: | ---: |
| Windows NSIS | 7-Zip 26.00 `7z x` | 14 | 0 | 122,058,155 |
| macOS DMG | 同じく `7z x`、HFS+ | 11 | 1 | 123,877,066 |
| Linux deb | `dpkg-deb --raw-extract` | 15 | 0 | 132,677,264 |
| Linux AppImage | `unsquashfs -o 944632` | 382 | 30 | 388,231,667 |
| **合計** | **配布時 402,898,946 B** | **422** | **31** | **766,844,152** |

- NSIS は `$PLUGINSDIR` の補助ファイル6件を含む。展開器が列挙したエントリを数えた。インストール時に生成・取得するファイルは範囲外。
- DMG の `Applications` は `7z x -so` でリンク先 `/Applications`（13 B）を確認した。7-Zip 表示の12件・123,877,079 B はリンク1件とその13 Bを含む。
- deb は `DEBIAN/control` と `DEBIAN/md5sums` を含む。データ部だけなら13件・132,676,029 B。
- AppImage は最初の `hsqs`（194,183 B位置）が無効だった。`unsquashfs -s` で 944,632 B位置の SquashFS 4.0 を確認して展開した。先頭のランタイムは通常ファイル数に含まれない。

### 3.3 フォント・色管理資産と許諾ファイル

4形式それぞれの `fonts/` に以下の5本と `OFL-1.1.txt` がある。OTF は1形式あたり88,159,492 B。計20本を `crates/office-pdf/assets/` とSHA-256で照合して全件一致した。同ディレクトリは `7927c1c` と調査起点とで差分0。ほかの拡張子 `.ttf`、`.ttc`、`.woff`、`.woff2` の通常ファイルは検出しなかった。

| フォント | B | 各形式で一致したSHA-256 |
| --- | ---: | --- |
| `NotoSansCJKjp-Bold.otf` | 17,032,620 | `e53dcb0dcb2922e45d01aae1ebd2f382bb81d4229b18b6b883bd170678af1f76` |
| `NotoSansCJKjp-Regular.otf` | 16,467,736 | `68a3fc98800b2a27b371f2fb79991daf3633bd89309d4ffaa6946fd587f375b5` |
| `NotoSansJP-Regular.otf` | 4,533,028 | `dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073` |
| `NotoSerifCJKjp-Bold.otf` | 25,552,244 | `861a2b2c0e24b23745c262be8c3fdef63f12628f0492fb120ee51aa55c503af8` |
| `NotoSerifCJKjp-Regular.otf` | 24,573,864 | `d9854c7a8ef170b5a7932558856fd64eb8de0b007cd823fed6f9f514ad2803d3` |

- `OFL-1.1.txt` はmacOS・deb・AppImageで4,301 B（SHA-256 `6a73f9541c2de74158c0e7cf6b0a58ef774f5a780bf191f2d7ec9cc53efe2bf2`）。Windowsは4,393 B（`88f117575237307bdd86a17ef15e21790fc9a662fe4dfb103ca1ca077f0d9982`）。CRLF 92か所をLFにそろえると4形式の本文が原本にバイト一致。
- `crates/office-pdf/src/renderer.rs` が `include_bytes!` で参照する `sRGB-v4.icc` は480 B。原本のバイト列を各 `office-pdf` で検出した。先頭からWindows 9,444,422 B、Mac 6,959,246 B、deb・AppImage 各1,229,518 Bの位置。`assets/README.md` は由来を Compact ICC Profiles、許諾を CC0 1.0 と記す。
- 展開パスに `CC0-1.0.txt`、`krilla-LICENSE-*`、`krilla-NOTICE.md`、`font-copyright.txt`、`THIRD-PARTY-NOTICES.txt` は無かった。第92の索引をこの版の同梱証拠として流用していない。独立ファイルの有無と、バイナリ内部や別経路での提示は分けて扱う。

### 3.4 ネイティブ同梱物・依存物の記録

ライセンス関連のファイル名（`license`・`licence`・`copying`・`copyright`・`notice`・`OFL` 等）と中身、Linux の `readelf -d`、Windows の `objdump -p`、Mac の `llvm-objdump-21 --macho --dylibs-used` を照合した。静的な依存宣言の範囲で、実行時の到達状況は未測定。

| 形式 | 同梱・参照の事実 |
| --- | --- |
| Windows | 該当する独立の許諾ファイルはOFL 1件。NSIS用DLL 5件の内訳は付録A。アプリ本体とPDFのインポートDLL名は大文字小文字をまとめると26件と13件。`kernel32.dll`、`VCRUNTIME140.dll` 等のインポートがある。 |
| macOS | 該当する独立の許諾ファイルはOFL 1件。アプリ本体15件、PDF 3件の参照は `/System/Library/` 又は `/usr/lib/` 配下。WebKit、AppKit、libiconv等。DMGの通常ファイルに別のdylibは無かった。 |
| deb | 独立の許諾ファイルはOFL 1件。`DEBIAN/control` の `Depends` は `libwebkit2gtk-4.1-0` と `libgtk-3-0`。両ライブラリ本体はdebに無い。`libgsttauriasset.so` の文字列に `MIT/X11` があり、`libgstreamer-1.0.so.0`、`libglib-2.0.so.0` 等を参照する。 |
| AppImage | OFL 1件と `usr/share/doc/*/copyright` 111件。ELF 178件のうち名前に `.so` を含むものが173件。GTK・WebKit・GStreamer 系等の実体を含む。先頭ランタイムの `License` 表示には type2-runtime、musl、libfuse（`LGPL2.txt` への参照）、squashfuse、libzstd、zlib の6項目がある。 |

Linux 2形式とも `jk-office` の `DT_NEEDED` は15件、`office-pdf` は4件。本体の直接参照には GTK、WebKit、GLib、libsoup、JavaScriptCore 等がある。両形式の `usr/share/metainfo/jp.co.datavault.office.metainfo.xml` は `metadata_license` と `project_license` に `Apache-2.0` と記す。

#### AppImage で確認した主な表示と対象

以下の `copyright` は `usr/share/doc/<パッケージ名>/copyright`。全111件の個別一覧を付録Bに収録した。

| 実体又は記録 | 実測した表示・対応箇所 |
| --- | --- |
| `usr/lib/libjbig.so.0` | `libjbig0` の5～7行目が `Files: *`、`License: GPL-2+`。`libpixbufloader-tiff.so` → `libtiff.so.6` → `libjbig.so.0` を各ELFの `DT_NEEDED` で確認。`jk-office` の直接参照には無い。 |
| `libatomic.so.1` | `libatomic1` の98～106行に GPL v3以降と GCC Runtime Library Exception 3.1 の併記があり、対象の列挙にlibatomicがある。 |
| `libgtk-3.so.0`、`libglib-2.0.so.0` | `libgtk-3-0t64` の93行は `LGPL-2+ and LGPL-2.1+ and Expat`。同97行の `GPL-3+` は `debian/tests/run-with-display`。`libglib2.0-0t64` の222行は `LGPL-2.1+`。 |
| `libwebkit2gtk-4.1.so.0`、`libjavascriptcoregtk-4.1.so.0` | 各記録の `Files: *` は BSD-2-clause。個別の節にも LGPL・GPL・MPL 等の記載がある。 |
| `libblkid.so.1`、`libmount.so.1`、`libcolord.so.2`、`libkeyutils.so.1` | 記録の全体欄は GPL-2+。`libblkid/*`、`libmount/*`、`lib/colord/*` は LGPL-2.1+、`keyutils.*` は LGPL-2+ と個別に記載。 |
| `libgcrypt.so.20`、`libgnutls.so.30`、`libtasn1.so.6` | 各記録のライブラリについての説明に LGPLv2.1+。ツール等について別にGPLの記載がある。 |

111件の全文で GPL 67件、LGPL 54件、MPL 13件、GFDL 7件、AGPL・EPL・CDDL・EUPL 各0件。重複あり。いずれかの語があるものは75件。うち個々のバイナリにどの節が関係するかは要確認。全111件中81件は `/usr/share/common-licenses/` を参照する。展開した AppImage 内に同パス以下のファイルは無かった。

### 3.5 配布時点の Cargo 依存

`7927c1c` から取り出したルートの `Cargo.lock`（外部266件）と `crates/office-desktop/Cargo.lock`（外部506件）を使用。`cargo metadata --locked --format-version 1` の `license` を取得し、外部crateの配布アーカイブ566件すべてを各ロックのチェックサムと照合した。ライセンス欄の欠落は0件。起点の同じ2本でも外部依存の名前と版の集合はそれぞれ一致した。試験・実験専用の別ロックは配布ビルドの集計対象から除いた。

`tools/desktop_package.py` の2つのビルド単位で、`cargo tree --locked --offline --target <対象> -p <パッケージ> --edges <種別> --prefix none` を実行した。ルートで `office-pdf`、Desktop 側で `office-desktop` を指定。パス依存を除き、名前と版が同じものは1件とした。通常依存にはコンパイル時に動作する手続きマクロも入るため除外時も測った。

| 対象 | Desktop 通常 | PDF 通常 | 両者の通常 | 通常＋ビルド | 通常から手続きマクロを除外 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `x86_64-pc-windows-msvc` | 278 | 168 | 313 | 330 | 244 |
| `aarch64-apple-darwin` | 281 | 171 | 316 | 333 | 249 |
| `x86_64-unknown-linux-gnu` | 342 | 170 | 377 | 399 | 304 |
| **3対象の和集合** | | | **416** | **438** | **339** |

| 該当する license 表記 | crate と版 | 実測した範囲 |
| --- | --- | --- |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | `r-efi` 5.3.0、6.0.0 | ロック上の2件。配布3対象とも `normal,build` に出現しない。 |
| `MPL-2.0` | `option-ext` 0.2.0 | 全3対象のDesktopで `normal,no-proc-macro` にも出現。 |
| `MPL-2.0` | `cssparser` 0.38.0、`cssparser-macros` 0.7.1、`dtoa-short` 0.3.5、`selectors` 0.41.0 | 全3対象のDesktopの `normal` に出現し、`normal,no-proc-macro` では消える。 |

これ以外の GPL・LGPL・AGPL・MPL・EPL・CDDL・EUPL 表記はこの566件の `license` 欄では検出しなかった。表記の全内訳は付録C。ビルド用、他対象用を含むロックの出現と最終バイナリへの収録は別々に確認する必要がある。

## 4. 職務著作の点検材料

`git log --all --name-only --no-renames` を著者欄、時刻、コミット別に突合した。パス数は各名義・ドメインの中で重複を除いた値で、削除も含む。これはコミットに記録された変更範囲であり、実際の担当者や各行の執筆者は未確定。

| 名義・期間（2026年、UTC） | 変更範囲と根拠 |
| --- | --- |
| Shota Imai（`datavault.co.jp`）11/29 | `51a881f` と `1b0378f` の計21パス。初期の `LICENSE`、README、要件、仕様、判断台帳、スキーマ、参加手引き、PRテンプレート等。`crates/` の変更は0件。 |
| Shota Imai（`users.noreply.github.com`）11/29～12/27 | `6f1aa8d`～`ef00258`。11月193件、12月409件の計841パス。`crates/` 285、`docs/` 261、`stress/` 93、`tests/` 39、`tools/` 7、ほか。全履歴で `crates/` に触れた148コミットの著者欄はすべてこの名義。 |
| ZEN (office line)（`uphash.net`）12/23 | main の `114fda9` は `.gitignore` の変更と `target/` 以下の過去の検証記録53件の削除。 |
| ZEN (office line)（同ドメイン）12/25 | `b7a6b03`、`4238a3e`、`7900ee3` はリリースブランチのマニュアル・サイト・画面画像。12/23分との合計は62パス。`crates/` の変更は0件。 |

`crates/` の内訳は次のとおり。1コミットが複数の領域に触れるため行の件数は加算しない。

| 領域 | 最初～最後（UTC） | コミット数 | パス数 |
| --- | --- | ---: | ---: |
| `office-core` | 11/29～12/25 | 73 | 75 |
| `office-inspect` | 11/29～12/09 | 10 | 3 |
| `office-web` | 11/29～12/25 | 37 | 47 |
| `office-mcp` | 11/29～12/25 | 56 | 42 |
| `office-pdf` | 11/29～12/16 | 11 | 29 |
| `office-desktop` | 12/06～12/19 | 11 | 19 |
| `office-convert`（変換ブランチ） | 12/06～12/09 | 22 | 70 |

共同著者欄の Claude Opus 5.5 は `9efca2a`～`ce0b208`（11/29～12/25）、文書・Web・Core・Desktop等152パス。5.6 は `e298418`～`ef00258`（12/25～12/27）、`docs/` の3パス。付記のないコミットにおける支援の有無はこの情報から判別できない。

### 要確認の事項と必要な一次資料

| 事項 | 記録だけで確定できない点と確認資料 |
| --- | --- |
| 要確認・実作業者 | 2種のドメインを持つ同一表示名の対応、ZEN名義を使用した担当者・自動処理の区別。アカウント管理台帳、ジョブの実行記録、原稿や画像の作業記録を照合する。 |
| 要確認・期間と関係 | 11/29～12/27の各時点の雇用・役員・委託・兼務の関係。契約書、在任・在籍期間、職務分掌、就業規則・知財規程とその施行日、譲渡・許諾に関する合意の原本が必要。ドメインから所属を推定していない。 |
| 要確認・指示と作業範囲 | 初期仕様、製品、変換器、配布用文書・サイト・画像の区分ごとに、企画・指示者、実施者、検収者と作業時間を、発注・稟議・バッチ指示書・作業日報・検収記録と突き合わせる。Gitの時刻は勤務時間を示さない。 |
| 要確認・公表時の表示 | 初回公表の日時・名義、法人と各名義の関係。`7927c1c` の設定とdebの `Maintainer`（株式会社VAULT）、当時の配布ページ、リリース記録、承認記録を照合する。 |
| 要確認・第三者と支援ツール | PR外の持ち込み、共同著者欄に対応する操作・編集者、支援ツールの利用条件。元資料、差分、当時の契約・利用記録を確認する。 |
| 要確認・同梱物 | フォントの著作権表示、ICC・krilla・NSISの補助ファイル、AppImage本体・共有ライブラリの各対象版とソースの対応、例外、別添の許諾・入手案内の有無。配布時の原本、ビルド記録、同時に提供した文書を確認する。 |

実際に確認した範囲は、取得可能なGit参照とPR記録、dev-01の第114の配布物・記録、ビルド時のロックと依存メタデータ。履歴から失われた変更、非公開の契約・人事資料、インストール後に取得するもの、動的にロードされた全モジュールや全バイナリ内部のソース単位の由来までは確認できていない。

## 5. 納品差分

起点 `ef00258f99c4b4553984b41bb7340a92ff7d6f5e` からの対象は `docs/LICENSE_FACTCHECK_20261227.md` の追加1件。`git diff --cached --name-status` と `git diff --cached --check` で検査し、報告書以外のパスを対象にした `git diff --cached --exit-code` でも差分0を確認した。`LICENSE`、`README.md`、`Cargo.toml`、`crates/` を含む既存ファイルの変更はない。

### 報告書のpush後に行った確認

報告書本体をmainにpushし、`git fetch origin main` 後の 2026-12-27T08:05:58Z に次の値を実測した。

| 照合先 | コミット |
| --- | --- |
| HEAD | `9e22be4f4ca2b34cf34a7516ecf4c274a391be6f` |
| origin/main | `9e22be4f4ca2b34cf34a7516ecf4c274a391be6f` |
| リモート main（`git ls-remote`） | `9e22be4f4ca2b34cf34a7516ecf4c274a391be6f` |

三者一致。`git diff --name-status ef00258 9e22be4` は `A  docs/LICENSE_FACTCHECK_20261227.md` の1行。`git diff --check` の起点からの検査、報告書を除外した `git diff --exit-code` はともに終了値0で、作業ツリーはクリーンだった。

本節は上記の実測後、同じ報告書だけに追記した。追記後の最終コミットと三者の再照合結果は完了報告に記載する。

## 付録A　配布物を展開した全ファイル

パッケージ内の相対パスを記載した。通常ファイルの先頭の数値はバイト数。リンクはリンク先を併記し、リンク先のファイルを再計上していない。ディレクトリ自体は数に含めない。AppImage のうち `usr/share/doc/` 以下の111件は、各ファイルのライセンス表示と併せて付録Bにまとめた。

### Windows NSIS　通常ファイル14件・リンク0件

```text
     15360  $PLUGINSDIR/NSISdl.dll
      7680  $PLUGINSDIR/StartMenu.dll
     12288  $PLUGINSDIR/System.dll
     26494  $PLUGINSDIR/modern-wizard.bmp
      9728  $PLUGINSDIR/nsDialogs.dll
     29184  $PLUGINSDIR/nsis_tauri_utils.dll
  17032620  fonts/NotoSansCJKjp-Bold.otf
  16467736  fonts/NotoSansCJKjp-Regular.otf
   4533028  fonts/NotoSansJP-Regular.otf
  25552244  fonts/NotoSerifCJKjp-Bold.otf
  24573864  fonts/NotoSerifCJKjp-Regular.otf
      4393  fonts/OFL-1.1.txt
  20962816  jk-office.exe
  12830720  office-pdf.exe
```

### macOS DMG　通常ファイル11件・リンク1件

```text
      2279  JKオフィス/.VolumeIcon.icns
      1995  JKオフィス/JKオフィス.app/Contents/Info.plist
  23182112  JKオフィス/JKオフィス.app/Contents/MacOS/jk-office
  12524608  JKオフィス/JKオフィス.app/Contents/MacOS/office-pdf
  17032620  JKオフィス/JKオフィス.app/Contents/Resources/fonts/NotoSansCJKjp-Bold.otf
  16467736  JKオフィス/JKオフィス.app/Contents/Resources/fonts/NotoSansCJKjp-Regular.otf
   4533028  JKオフィス/JKオフィス.app/Contents/Resources/fonts/NotoSansJP-Regular.otf
  25552244  JKオフィス/JKオフィス.app/Contents/Resources/fonts/NotoSerifCJKjp-Bold.otf
  24573864  JKオフィス/JKオフィス.app/Contents/Resources/fonts/NotoSerifCJKjp-Regular.otf
      4301  JKオフィス/JKオフィス.app/Contents/Resources/fonts/OFL-1.1.txt
      2279  JKオフィス/JKオフィス.app/Contents/Resources/icon.icns
      link  JKオフィス/Applications -> /Applications
```

### Linux deb　通常ファイル15件・リンク0件

```text
       227  DEBIAN/control
      1008  DEBIAN/md5sums
  29681784  usr/bin/jk-office
  14634136  usr/bin/office-pdf
  17032620  usr/lib/jk-office/fonts/NotoSansCJKjp-Bold.otf
  16467736  usr/lib/jk-office/fonts/NotoSansCJKjp-Regular.otf
   4533028  usr/lib/jk-office/fonts/NotoSansJP-Regular.otf
  25552244  usr/lib/jk-office/fonts/NotoSerifCJKjp-Bold.otf
  24573864  usr/lib/jk-office/fonts/NotoSerifCJKjp-Regular.otf
      4301  usr/lib/jk-office/fonts/OFL-1.1.txt
    194696  usr/lib/jk-office/gstreamer-1.0/libgsttauriasset.so
       287  usr/share/applications/jk-office.desktop
       468  usr/share/icons/hicolor/128x128/apps/jk-office.png
       392  usr/share/metainfo/jp.co.datavault.office.metainfo.xml
       473  usr/share/mime/packages/jp.co.datavault.office.xml
```

<details>
<summary>Linux AppImage　通常ファイル271件・リンク30件（付録Bの111件を除く）</summary>

```text
       274  AppRun
     31552  AppRun.wrapped
      1594  apprun-hooks/linuxdeploy-plugin-gtk.sh
  29721481  usr/bin/jk-office
  14641281  usr/bin/office-pdf
     25025  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-ani.so
     28401  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-bmp.so
     33737  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-gif.so
     20505  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-icns.so
     33081  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-ico.so
     24153  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-pnm.so
     20281  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-qtif.so
     19649  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so
     24681  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-tga.so
     33521  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-tiff.so
     24633  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-xbm.so
     41657  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-xpm.so
      2317  usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache
       150  usr/lib/gio/modules/giomodule.cache
     71329  usr/lib/gio/modules/libdconfsettings.so
     30145  usr/lib/gio/modules/libgiognomeproxy.so
    150769  usr/lib/gio/modules/libgiognutls.so
     25393  usr/lib/gio/modules/libgiolibproxy.so
     75720  usr/lib/girepository-1.0/Atk-1.0.typelib
     57192  usr/lib/girepository-1.0/Atspi-2.0.typelib
      7228  usr/lib/girepository-1.0/AyatanaAppIndicator3-0.1.typelib
      9288  usr/lib/girepository-1.0/AyatanaIdo3-0.4.typelib
       712  usr/lib/girepository-1.0/DBus-1.0.typelib
       560  usr/lib/girepository-1.0/DBusGLib-1.0.typelib
     16656  usr/lib/girepository-1.0/Dbusmenu-0.4.typelib
     29424  usr/lib/girepository-1.0/GIRepository-2.0.typelib
       948  usr/lib/girepository-1.0/GL-1.0.typelib
    227796  usr/lib/girepository-1.0/GLib-2.0.typelib
      2084  usr/lib/girepository-1.0/GLibUnix-2.0.typelib
      1908  usr/lib/girepository-1.0/GModule-2.0.typelib
     66620  usr/lib/girepository-1.0/GObject-2.0.typelib
    235840  usr/lib/girepository-1.0/Gdk-3.0.typelib
     19872  usr/lib/girepository-1.0/GdkPixbuf-2.0.typelib
      2372  usr/lib/girepository-1.0/GdkPixdata-2.0.typelib
     10944  usr/lib/girepository-1.0/GdkX11-3.0.typelib
    370192  usr/lib/girepository-1.0/Gio-2.0.typelib
     14436  usr/lib/girepository-1.0/GioUnix-2.0.typelib
    679424  usr/lib/girepository-1.0/Gtk-3.0.typelib
    147796  usr/lib/girepository-1.0/HarfBuzz-0.0.typelib
     18720  usr/lib/girepository-1.0/JavaScriptCore-4.1.typelib
     76908  usr/lib/girepository-1.0/Pango-1.0.typelib
      4412  usr/lib/girepository-1.0/PangoCairo-1.0.typelib
      2856  usr/lib/girepository-1.0/PangoFT2-1.0.typelib
      3928  usr/lib/girepository-1.0/PangoFc-1.0.typelib
      5584  usr/lib/girepository-1.0/PangoOT-1.0.typelib
      4280  usr/lib/girepository-1.0/PangoXft-1.0.typelib
      8344  usr/lib/girepository-1.0/Rsvg-2.0.typelib
     70404  usr/lib/girepository-1.0/Soup-3.0.typelib
     59380  usr/lib/girepository-1.0/Vulkan-1.0.typelib
    145520  usr/lib/girepository-1.0/WebKit2-4.1.typelib
    178100  usr/lib/girepository-1.0/WebKit2WebExtension-4.1.typelib
     14356  usr/lib/girepository-1.0/cairo-1.0.typelib
       400  usr/lib/girepository-1.0/fontconfig-2.0.typelib
       344  usr/lib/girepository-1.0/freetype2-2.0.typelib
       668  usr/lib/girepository-1.0/libxml2-2.0.typelib
       240  usr/lib/girepository-1.0/xfixes-4.0.typelib
       464  usr/lib/girepository-1.0/xft-2.0.typelib
       836  usr/lib/girepository-1.0/xlib-2.0.typelib
       640  usr/lib/girepository-1.0/xrandr-1.3.typelib
     31977  usr/lib/gtk-3.0/3.0.0/immodules/im-am-et.so
     19873  usr/lib/gtk-3.0/3.0.0/immodules/im-broadway.so
     19689  usr/lib/gtk-3.0/3.0.0/immodules/im-cedilla.so
     19689  usr/lib/gtk-3.0/3.0.0/immodules/im-cyrillic-translit.so
     23785  usr/lib/gtk-3.0/3.0.0/immodules/im-inuktitut.so
     19689  usr/lib/gtk-3.0/3.0.0/immodules/im-ipa.so
     25225  usr/lib/gtk-3.0/3.0.0/immodules/im-multipress.so
     20193  usr/lib/gtk-3.0/3.0.0/immodules/im-thai.so
     31977  usr/lib/gtk-3.0/3.0.0/immodules/im-ti-er.so
     31977  usr/lib/gtk-3.0/3.0.0/immodules/im-ti-et.so
     23785  usr/lib/gtk-3.0/3.0.0/immodules/im-viqr.so
     34033  usr/lib/gtk-3.0/3.0.0/immodules/im-wayland.so
     48257  usr/lib/gtk-3.0/3.0.0/immodules/im-xim.so
      1441  usr/lib/gtk-3.0/3.0.0/immodules.cache
    163689  usr/lib/gtk-3.0/3.0.0/printbackends/libprintbackend-cups.so
     40217  usr/lib/gtk-3.0/3.0.0/printbackends/libprintbackend-file.so
  17032620  usr/lib/jk-office/fonts/NotoSansCJKjp-Bold.otf
  16467736  usr/lib/jk-office/fonts/NotoSansCJKjp-Regular.otf
   4533028  usr/lib/jk-office/fonts/NotoSansJP-Regular.otf
  25552244  usr/lib/jk-office/fonts/NotoSerifCJKjp-Bold.otf
  24573864  usr/lib/jk-office/fonts/NotoSerifCJKjp-Regular.otf
      4301  usr/lib/jk-office/fonts/OFL-1.1.txt
    561409  usr/lib/libLerc.so.4
     24273  usr/lib/libXau.so.6
     19521  usr/lib/libXcomposite.so.1
     50177  usr/lib/libXcursor.so.1
     20001  usr/lib/libXdamage.so.1
     32433  usr/lib/libXdmcp.so.6
     84817  usr/lib/libXext.so.6
     32673  usr/lib/libXfixes.so.3
     87329  usr/lib/libXi.so.6
     20009  usr/lib/libXinerama.so.1
     54057  usr/lib/libXrandr.so.2
     49441  usr/lib/libXrender.so.1
    187329  usr/lib/libatk-1.0.so.0
    261937  usr/lib/libatk-bridge-2.0.so.0
     42785  usr/lib/libatomic.so.1
    260425  usr/lib/libatspi.so.0
     80625  usr/lib/libavahi-client.so.3
     59553  usr/lib/libavahi-common.so.3
    245089  usr/lib/libblkid.so.1
    146825  usr/lib/libbrotlicommon.so.1
     56705  usr/lib/libbrotlidec.so.1
     88521  usr/lib/libbsd.so.0
     85457  usr/lib/libbz2.so.1.0
     49609  usr/lib/libcairo-gobject.so.2
   1350081  usr/lib/libcairo.so.2
     58009  usr/lib/libcap.so.2
    355329  usr/lib/libcolord.so.2
   5469713  usr/lib/libcrypto.so.3
    676225  usr/lib/libcups.so.2
    778409  usr/lib/libcurl-gnutls.so.4
     36457  usr/lib/libdatrie.so.1
    343185  usr/lib/libdbus-1.so.3
     81121  usr/lib/libdeflate.so.0
    317569  usr/lib/libduktape.so.207
    752937  usr/lib/libdw.so.1
    128929  usr/lib/libelf.so.1
     58369  usr/lib/libenchant-2.so.2
   1318521  usr/lib/libepoxy.so.0
    124665  usr/lib/libevdev.so.2
     53281  usr/lib/libffi.so.8
   1356937  usr/lib/libgcrypt.so.20
   1074065  usr/lib/libgdk-3.so.0
    201297  usr/lib/libgdk_pixbuf-2.0.so
    201297  usr/lib/libgdk_pixbuf-2.0.so.0
    201297  usr/lib/libgdk_pixbuf-2.0.so.0.4200.10
   1985097  usr/lib/libgio-2.0.so
   1985097  usr/lib/libgio-2.0.so.0
   1985097  usr/lib/libgio-2.0.so.0.8000.0
   1401569  usr/lib/libglib-2.0.so.0
     28033  usr/lib/libgmodule-2.0.so.0
   2132377  usr/lib/libgnutls.so.30
    425193  usr/lib/libgobject-2.0.so
    425193  usr/lib/libgobject-2.0.so.0
    425193  usr/lib/libgobject-2.0.so.0.8000.0
    156209  usr/lib/libgraphite2.so.3
    353705  usr/lib/libgssapi_krb5.so.2
     41681  usr/lib/libgstallocators-1.0.so.0
     98201  usr/lib/libgstapp-1.0.so.0
    565537  usr/lib/libgstaudio-1.0.so.0
    572945  usr/lib/libgstbase-1.0.so.0
     48433  usr/lib/libgstfft-1.0.so.0
    636673  usr/lib/libgstgl-1.0.so.0
    296113  usr/lib/libgstpbutils-1.0.so.0
   1454505  usr/lib/libgstreamer-1.0.so.0
    277881  usr/lib/libgsttag-1.0.so.0
    900865  usr/lib/libgstvideo-1.0.so.0
   8381185  usr/lib/libgtk-3.so.0
     61129  usr/lib/libgudev-1.0.so.0
     20457  usr/lib/libharfbuzz-icu.so.0
    305097  usr/lib/libhogweed.so.6
     31769  usr/lib/libhyphen.so.0
  30800033  usr/lib/libicudata.so.74
   4015505  usr/lib/libicui18n.so.74
   2324233  usr/lib/libicuuc.so.74
    138777  usr/lib/libidn2.so.0
  32556737  usr/lib/libjavascriptcoregtk-4.1.so.0
     73193  usr/lib/libjbig.so.0
    542889  usr/lib/libjpeg.so.8
    186377  usr/lib/libk5crypto.so.3
     28761  usr/lib/libkeyutils.so.1
    854385  usr/lib/libkrb5.so.3
     55297  usr/lib/libkrb5support.so.0
     67553  usr/lib/liblber.so.2
    410729  usr/lib/liblcms2.so.2
    396673  usr/lib/libldap.so.2
    145329  usr/lib/liblz4.so.1
    211257  usr/lib/liblzma.so.5
    199945  usr/lib/libmanette-0.2.so.0
     61825  usr/lib/libmd.so.0
    325113  usr/lib/libmount.so.1
    365945  usr/lib/libnettle.so.8
    181857  usr/lib/libnghttp2.so.14
    747633  usr/lib/liborc-0.4.so.0
   1723713  usr/lib/libp11-kit.so.0
    466345  usr/lib/libpango-1.0.so
    466345  usr/lib/libpango-1.0.so.0
    466345  usr/lib/libpango-1.0.so.0.5200.1
     78041  usr/lib/libpangocairo-1.0.so
     78041  usr/lib/libpangocairo-1.0.so.0
     78041  usr/lib/libpangocairo-1.0.so.0.5200.1
    123617  usr/lib/libpangoft2-1.0.so
    123617  usr/lib/libpangoft2-1.0.so.0
    123617  usr/lib/libpangoft2-1.0.so.0.5200.1
    632073  usr/lib/libpcre2-8.so.0
    720825  usr/lib/libpixman-1.so.0
    235233  usr/lib/libpng16.so.16
     14488  usr/lib/libproxy.so.1
     81257  usr/lib/libpsl.so.5
     55288  usr/lib/libpxbackend-1.0.so
   6716225  usr/lib/librsvg-2.so
   6716225  usr/lib/librsvg-2.so.2
   6716225  usr/lib/librsvg-2.so.2.50.0
    129929  usr/lib/librtmp.so.1
    107545  usr/lib/libsasl2.so.2
    130649  usr/lib/libseccomp.so.2
    417497  usr/lib/libsecret-1.so.0
    187849  usr/lib/libselinux.so.1
     27809  usr/lib/libsharpyuv.so.0
    664425  usr/lib/libsoup-3.0.so.0
   1515601  usr/lib/libsqlite3.so.0
    484225  usr/lib/libssh.so.4
    935785  usr/lib/libsystemd.so.0
     94265  usr/lib/libtasn1.so.6
     49833  usr/lib/libthai.so.0
    587777  usr/lib/libtiff.so.6
    215937  usr/lib/libudev.so.1
   1780265  usr/lib/libunistring.so.5
     70217  usr/lib/libunwind.so.8
     41233  usr/lib/libwayland-cursor.so.0
     19233  usr/lib/libwayland-egl.so.1
     93833  usr/lib/libwayland-server.so.0
  95204697  usr/lib/libwebkit2gtk-4.1.so.0
    500945  usr/lib/libwebp.so.7
     28009  usr/lib/libwebpdemux.so.2
     57121  usr/lib/libwebpmux.so.3
     70129  usr/lib/libxcb-render.so.0
     19785  usr/lib/libxcb-shm.so.0
    301545  usr/lib/libxkbcommon.so.0
   2023281  usr/lib/libxml2.so.2
    276697  usr/lib/libxslt.so.1
    765321  usr/lib/libzstd.so.1
     20281  usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/WebKitNetworkProcess
     20281  usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/WebKitWebProcess
     20265  usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/injected-bundle/libwebkit2gtkinjectedbundle.so
       287  usr/share/applications/jk-office.desktop
       342  usr/share/glib-2.0/schemas/10_gsettings-desktop-schemas.gschema.override
      2917  usr/share/glib-2.0/schemas/gschema.dtd
     39444  usr/share/glib-2.0/schemas/gschemas.compiled
       845  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.applications.gschema.xml
       828  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.gschema.xml
       676  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.interface.gschema.xml
      4897  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.keyboard.gschema.xml
      9380  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.magnifier.gschema.xml
      2907  usr/share/glib-2.0/schemas/org.gnome.desktop.a11y.mouse.gschema.xml
      1841  usr/share/glib-2.0/schemas/org.gnome.desktop.app-folders.gschema.xml
      2612  usr/share/glib-2.0/schemas/org.gnome.desktop.background.gschema.xml
       427  usr/share/glib-2.0/schemas/org.gnome.desktop.calendar.gschema.xml
       439  usr/share/glib-2.0/schemas/org.gnome.desktop.datetime.gschema.xml
      3092  usr/share/glib-2.0/schemas/org.gnome.desktop.default-applications.gschema.xml
      6756  usr/share/glib-2.0/schemas/org.gnome.desktop.enums.xml
      2839  usr/share/glib-2.0/schemas/org.gnome.desktop.input-sources.gschema.xml
     12608  usr/share/glib-2.0/schemas/org.gnome.desktop.interface.gschema.xml
      3454  usr/share/glib-2.0/schemas/org.gnome.desktop.lockdown.gschema.xml
      2604  usr/share/glib-2.0/schemas/org.gnome.desktop.media-handling.gschema.xml
      2838  usr/share/glib-2.0/schemas/org.gnome.desktop.notifications.gschema.xml
     16019  usr/share/glib-2.0/schemas/org.gnome.desktop.peripherals.gschema.xml
      4907  usr/share/glib-2.0/schemas/org.gnome.desktop.privacy.gschema.xml
      6191  usr/share/glib-2.0/schemas/org.gnome.desktop.screensaver.gschema.xml
      1907  usr/share/glib-2.0/schemas/org.gnome.desktop.search-providers.gschema.xml
       668  usr/share/glib-2.0/schemas/org.gnome.desktop.session.gschema.xml
      1055  usr/share/glib-2.0/schemas/org.gnome.desktop.sound.gschema.xml
       600  usr/share/glib-2.0/schemas/org.gnome.desktop.thumbnail-cache.gschema.xml
       866  usr/share/glib-2.0/schemas/org.gnome.desktop.thumbnailers.gschema.xml
     13506  usr/share/glib-2.0/schemas/org.gnome.desktop.wm.keybindings.gschema.xml
     12390  usr/share/glib-2.0/schemas/org.gnome.desktop.wm.preferences.gschema.xml
       448  usr/share/glib-2.0/schemas/org.gnome.system.locale.gschema.xml
      1159  usr/share/glib-2.0/schemas/org.gnome.system.location.gschema.xml
      6363  usr/share/glib-2.0/schemas/org.gnome.system.proxy.gschema.xml
       931  usr/share/glib-2.0/schemas/org.gtk.Settings.ColorChooser.gschema.xml
       833  usr/share/glib-2.0/schemas/org.gtk.Settings.Debug.gschema.xml
       623  usr/share/glib-2.0/schemas/org.gtk.Settings.EmojiChooser.gschema.xml
      6212  usr/share/glib-2.0/schemas/org.gtk.Settings.FileChooser.gschema.xml
       468  usr/share/icons/hicolor/128x128/apps/jk-office.png
       392  usr/share/metainfo/jp.co.datavault.office.metainfo.xml
       473  usr/share/mime/packages/jp.co.datavault.office.xml
      link  .DirIcon -> jk-office.png
      link  jk-office.desktop -> usr/share/applications/jk-office.desktop
      link  jk-office.png -> usr/share/icons/hicolor/128x128/apps/jk-office.png
      link  usr/lib/im-am-et.so -> gtk-3.0/3.0.0/immodules/im-am-et.so
      link  usr/lib/im-broadway.so -> gtk-3.0/3.0.0/immodules/im-broadway.so
      link  usr/lib/im-cedilla.so -> gtk-3.0/3.0.0/immodules/im-cedilla.so
      link  usr/lib/im-cyrillic-translit.so -> gtk-3.0/3.0.0/immodules/im-cyrillic-translit.so
      link  usr/lib/im-inuktitut.so -> gtk-3.0/3.0.0/immodules/im-inuktitut.so
      link  usr/lib/im-ipa.so -> gtk-3.0/3.0.0/immodules/im-ipa.so
      link  usr/lib/im-multipress.so -> gtk-3.0/3.0.0/immodules/im-multipress.so
      link  usr/lib/im-thai.so -> gtk-3.0/3.0.0/immodules/im-thai.so
      link  usr/lib/im-ti-er.so -> gtk-3.0/3.0.0/immodules/im-ti-er.so
      link  usr/lib/im-ti-et.so -> gtk-3.0/3.0.0/immodules/im-ti-et.so
      link  usr/lib/im-viqr.so -> gtk-3.0/3.0.0/immodules/im-viqr.so
      link  usr/lib/im-wayland.so -> gtk-3.0/3.0.0/immodules/im-wayland.so
      link  usr/lib/im-xim.so -> gtk-3.0/3.0.0/immodules/im-xim.so
      link  usr/lib/libpixbufloader-ani.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-ani.so
      link  usr/lib/libpixbufloader-bmp.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-bmp.so
      link  usr/lib/libpixbufloader-gif.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-gif.so
      link  usr/lib/libpixbufloader-icns.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-icns.so
      link  usr/lib/libpixbufloader-ico.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-ico.so
      link  usr/lib/libpixbufloader-pnm.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-pnm.so
      link  usr/lib/libpixbufloader-qtif.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-qtif.so
      link  usr/lib/libpixbufloader-svg.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so
      link  usr/lib/libpixbufloader-tga.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-tga.so
      link  usr/lib/libpixbufloader-tiff.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-tiff.so
      link  usr/lib/libpixbufloader-xbm.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-xbm.so
      link  usr/lib/libpixbufloader-xpm.so -> gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-xpm.so
      link  usr/lib/libprintbackend-cups.so -> gtk-3.0/3.0.0/printbackends/libprintbackend-cups.so
      link  usr/lib/libprintbackend-file.so -> gtk-3.0/3.0.0/printbackends/libprintbackend-file.so
```

</details>

## 付録B　AppImage に同梱された著作権・ライセンス情報111件

各行のパスは AppImage 内の通常ファイル。合計2,053,531 B、内容が異なるものは90種類。`Files: *` 節にある `License` の先頭行と、個別の節・自由形式の本文から拾った記載を分けた。空欄は該当形式の記載又は補足がないことを示す。複数の部品・文書・ツールの節を含むため、この表の一つの用語を共有ライブラリ全体に適用できるかは要確認。

末列は改行を空白にまとめた全文から、語頭の GPL・LGPL・AGPL・MPL・GFDL・EPL・CDDL・EUPL と対応する英語正式名を大文字小文字を区別せず検索した結果。例外条項やテスト・文書だけの言及も含む。GPL は LGPL の部分一致を除いた。

<details>
<summary>111件のパス、容量、記載内容と全文中の該当語</summary>

| パス | B | `Files: *` の `License` | 個別記載など | 全文中の該当語 |
| --- | ---: | --- | --- | --- |
| `usr/share/doc/libatk-bridge2.0-0t64/copyright` | 11841 | `LGPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libatk1.0-0t64/copyright` | 11841 | `LGPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libatomic1/copyright` | 69004 |  | `libatomic は GPL v3+ と GCC Runtime Library Exception 3.1` | LGPL、GPL、GFDL |
| `usr/share/doc/libatspi2.0-0t64/copyright` | 11841 | `LGPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libavahi-client3/copyright` | 5487 |  | `GNU Lesser General Public License v2+` | LGPL、GPL |
| `usr/share/doc/libavahi-common3/copyright` | 5487 |  | `GNU Lesser General Public License v2+` | LGPL、GPL |
| `usr/share/doc/libblkid1/copyright` | 23160 | `GPL-2+` | `libblkid/* は LGPL-2.1+` | LGPL、GPL |
| `usr/share/doc/libbrotli1/copyright` | 1354 | `MIT` |  |  |
| `usr/share/doc/libbsd0/copyright` | 22396 |  | `先頭の License は BSD-3-clause` |  |
| `usr/share/doc/libbz2-1.0/copyright` | 2228 | `BSD-variant` |  | GPL |
| `usr/share/doc/libcairo-gobject2/copyright` | 28461 |  | `LGPL v2.1 又は MPL v1.1` | LGPL、MPL |
| `usr/share/doc/libcairo2/copyright` | 28461 |  | `LGPL v2.1 又は MPL v1.1` | LGPL、MPL |
| `usr/share/doc/libcap2/copyright` | 4631 | `BSD-3-clause or GPL-2` |  | GPL |
| `usr/share/doc/libcolord2/copyright` | 22086 | `GPL-2+` | `lib/colord/* は LGPL-2.1+` | LGPL、GPL、GFDL |
| `usr/share/doc/libcups2t64/copyright` | 6757 | `Apache-2.0-with-GPL2-LGPL2-Exception` |  | LGPL、GPL |
| `usr/share/doc/libcurl3t64-gnutls/copyright` | 21749 | `curl` |  | GPL |
| `usr/share/doc/libdatrie1/copyright` | 2129 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libdbus-1-3/copyright` | 21100 | `GPL-2+ or AFL-2.1, and Expat and Tcl-BSDish` |  | LGPL、GPL |
| `usr/share/doc/libdeflate0/copyright` | 1529 | `Expat` |  |  |
| `usr/share/doc/libduktape207/copyright` | 3492 | `expat` |  |  |
| `usr/share/doc/libdw1t64/copyright` | 8725 | `GPL-3+` | `ライブラリ別の節に LGPL-3+ or GPL-2+` | LGPL、GPL、GFDL |
| `usr/share/doc/libelf1t64/copyright` | 8725 | `GPL-3+` | `ライブラリ別の節に LGPL-3+ or GPL-2+` | LGPL、GPL、GFDL |
| `usr/share/doc/libenchant-2-2/copyright` | 7564 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libepoxy0/copyright` | 1352 | `Expat` |  |  |
| `usr/share/doc/libevdev2/copyright` | 5460 | `MIT` |  | GPL |
| `usr/share/doc/libffi8/copyright` | 10165 | `Expat` |  | LGPL、GPL、MPL |
| `usr/share/doc/libgcrypt20/copyright` | 24896 |  | `ライブラリ LGPLv2.1+、マニュアル・ツール GPLv2+` | LGPL、GPL |
| `usr/share/doc/libgdk-pixbuf-2.0-0/copyright` | 5506 | `LGPL-2+ and LGPL-2.1+ and CC0-1.0` |  | LGPL、GPL |
| `usr/share/doc/libglib2.0-0t64/copyright` | 54957 | `LGPL-2.1+` |  | LGPL、GPL、MPL |
| `usr/share/doc/libgnutls30t64/copyright` | 54039 |  | `主ライブラリ LGPLv2.1+、GnuTLS Extra GPLv3+` | LGPL、GPL、GFDL |
| `usr/share/doc/libgraphite2-3/copyright` | 9348 | `LGPL-2.1+ or MPL-1.1 or GPL-2+` |  | LGPL、GPL、MPL |
| `usr/share/doc/libgssapi-krb5-2/copyright` | 63047 |  | `本文に許諾条項あり` | GPL |
| `usr/share/doc/libgstreamer-gl1.0-0/copyright` | 36312 |  | `先頭の License は LGPL-2+` | LGPL、GPL、MPL |
| `usr/share/doc/libgstreamer-plugins-base1.0-0/copyright` | 36312 |  | `先頭の License は LGPL-2+` | LGPL、GPL、MPL |
| `usr/share/doc/libgstreamer1.0-0/copyright` | 22328 |  | `先頭の License は LGPL-2+` | LGPL、GPL |
| `usr/share/doc/libgtk-3-0t64/copyright` | 60525 | `LGPL-2+ and LGPL-2.1+ and Expat` | `GPL-3+ の例は debian/tests/run-with-display` | LGPL、GPL |
| `usr/share/doc/libgudev-1.0-0/copyright` | 1056 | `LGPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libharfbuzz-icu0/copyright` | 31737 | `MIT` |  | LGPL、GPL |
| `usr/share/doc/libhogweed6t64/copyright` | 24280 | `LGPL-3+ or GPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libhyphen0/copyright` | 25977 | `GPL-2+ or LGPL-2.1+ or MPL-1.1+` |  | LGPL、GPL、MPL |
| `usr/share/doc/libicu74/copyright` | 2214 | `MIT` |  | GPL |
| `usr/share/doc/libidn2-0/copyright` | 5348 | `GPL-3+` | `*.c *.h は LGPL-3+ or GPL-2+、lib/* 等は GPL-3+` | LGPL、GPL |
| `usr/share/doc/libjavascriptcoregtk-4.1-0/copyright` | 273584 | `BSD-2-clause` | `Source/ThirdParty 以下などに個別指定あり` | LGPL、GPL、MPL |
| `usr/share/doc/libjbig0/copyright` | 1849 | `GPL-2+` | `jbigkit、本文は /usr/share/common-licenses/GPL-2 を参照` | GPL |
| `usr/share/doc/libjpeg-turbo8/copyright` | 38846 |  | `先頭の License は BSD-BY-LC-NE` |  |
| `usr/share/doc/libk5crypto3/copyright` | 63047 |  | `本文に許諾条項あり` | GPL |
| `usr/share/doc/libkeyutils1/copyright` | 2104 | `GPL-2+` | `keyutils.* は LGPL-2+` | LGPL、GPL |
| `usr/share/doc/libkrb5-3/copyright` | 63047 |  | `本文に許諾条項あり` | GPL |
| `usr/share/doc/libkrb5support0/copyright` | 63047 |  | `本文に許諾条項あり` | GPL |
| `usr/share/doc/liblcms2-2/copyright` | 5362 | `MIT` |  | GPL |
| `usr/share/doc/libldap2/copyright` | 62837 | `OpenLDAP-2.8` |  | GPL |
| `usr/share/doc/liblerc4/copyright` | 1242 | `Apache-2.0` |  |  |
| `usr/share/doc/liblz4-1/copyright` | 3275 | `BSD-2-clause` |  | GPL |
| `usr/share/doc/liblzma5/copyright` | 15465 | `PD` |  | LGPL、GPL |
| `usr/share/doc/libmanette-0.2-0/copyright` | 1066 | `LGPL-2.1+` |  | LGPL |
| `usr/share/doc/libmd0/copyright` | 8018 |  | `先頭の License は BSD-3-clause` |  |
| `usr/share/doc/libmount1/copyright` | 23160 | `GPL-2+` | `libmount/* は LGPL-2.1+` | LGPL、GPL |
| `usr/share/doc/libnettle8t64/copyright` | 24280 | `LGPL-3+ or GPL-2+` |  | LGPL、GPL |
| `usr/share/doc/libnghttp2-14/copyright` | 6535 | `Expat` |  | GPL |
| `usr/share/doc/liborc-0.4-0t64/copyright` | 3331 |  | `ソースとバイナリの再頒布条件を記載` |  |
| `usr/share/doc/libp11-kit0/copyright` | 15380 | `BSD-3-clause` |  | LGPL、GPL |
| `usr/share/doc/libpango-1.0-0/copyright` | 20042 | `LGPL-2+ and LGPL-2.1+` |  | LGPL |
| `usr/share/doc/libpangocairo-1.0-0/copyright` | 20042 | `LGPL-2+ and LGPL-2.1+` |  | LGPL |
| `usr/share/doc/libpangoft2-1.0-0/copyright` | 20042 | `LGPL-2+ and LGPL-2.1+` |  | LGPL |
| `usr/share/doc/libpcre2-8-0/copyright` | 6626 | `BSD-3-clause-Cambridge with BINARY LIBRARY-LIKE PACKAGES exception` |  |  |
| `usr/share/doc/libpixman-1-0/copyright` | 2247 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libpng16-16t64/copyright` | 13051 | `libpng` |  | GPL |
| `usr/share/doc/libproxy1v5/copyright` | 9257 | `LGPL-2.1+` |  | LGPL、GPL、MPL |
| `usr/share/doc/libpsl5t64/copyright` | 3310 | `MIT` |  |  |
| `usr/share/doc/librsvg2-2/copyright` | 20481 | `LGPL-2+` |  | LGPL、GPL、MPL |
| `usr/share/doc/librtmp1/copyright` | 2726 |  | `ライブラリ GNU Lesser General Public License v2.1+` | LGPL、GPL |
| `usr/share/doc/libsasl2-2/copyright` | 24643 | `BSD-3-Clause-Attribution` |  | GPL |
| `usr/share/doc/libseccomp2/copyright` | 1429 | `LGPL-2.1` |  | LGPL |
| `usr/share/doc/libsecret-1-0/copyright` | 4158 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libselinux1/copyright` | 1957 | `public-domain` |  | GPL |
| `usr/share/doc/libsharpyuv0/copyright` | 6293 | `BSD-3-Clause` |  |  |
| `usr/share/doc/libsoup-3.0-0/copyright` | 3968 | `LGPL-2+` |  | LGPL、MPL |
| `usr/share/doc/libsqlite3-0/copyright` | 1833 | `public-domain` |  | GPL |
| `usr/share/doc/libssh-4/copyright` | 12158 | `LGPL-2.1+~OpenSSL` |  | LGPL、GPL |
| `usr/share/doc/libssl3t64/copyright` | 2543 | `Apache-2.0` |  | GPL |
| `usr/share/doc/libsystemd0/copyright` | 12776 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libtasn1-6/copyright` | 3451 |  | `ライブラリ LGPLv2.1+、ビルド・試験・CLI GPLv3+` | LGPL、GPL、GFDL |
| `usr/share/doc/libthai0/copyright` | 2458 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libtiff6/copyright` | 1935 | `Hylafax` |  |  |
| `usr/share/doc/libudev1/copyright` | 12776 | `LGPL-2.1+` |  | LGPL、GPL |
| `usr/share/doc/libunistring5/copyright` | 6564 | `LGPL-3+ or GPL-2+` |  | LGPL、GPL、GFDL |
| `usr/share/doc/libunwind8/copyright` | 3613 | `Expat` |  | GPL |
| `usr/share/doc/libwayland-cursor0/copyright` | 1934 | `X11` |  |  |
| `usr/share/doc/libwayland-egl1/copyright` | 1934 | `X11` |  |  |
| `usr/share/doc/libwayland-server0/copyright` | 1934 | `X11` |  |  |
| `usr/share/doc/libwebkit2gtk-4.1-0/copyright` | 273584 | `BSD-2-clause` | `Source/ThirdParty 以下などに個別指定あり` | LGPL、GPL、MPL |
| `usr/share/doc/libwebp7/copyright` | 6293 | `BSD-3-Clause` |  |  |
| `usr/share/doc/libwebpdemux2/copyright` | 6293 | `BSD-3-Clause` |  |  |
| `usr/share/doc/libwebpmux3/copyright` | 6293 | `BSD-3-Clause` |  |  |
| `usr/share/doc/libxau6/copyright` | 1224 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxcb-render0/copyright` | 1781 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxcb-shm0/copyright` | 1781 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxcomposite1/copyright` | 2324 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxcursor1/copyright` | 2774 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxdamage1/copyright` | 1221 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxdmcp6/copyright` | 1265 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxext6/copyright` | 10421 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxfixes3/copyright` | 2320 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxi6/copyright` | 4435 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxinerama1/copyright` | 3670 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxkbcommon0/copyright` | 3566 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxml2/copyright` | 3067 | `MIT-1` |  |  |
| `usr/share/doc/libxrandr2/copyright` | 3733 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxrender1/copyright` | 2252 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libxslt1.1/copyright` | 3282 |  | `本文に許諾条項あり` |  |
| `usr/share/doc/libzstd1/copyright` | 5389 | `BSD-3-clause or GPL-2` |  | GPL |

</details>

## 付録C　配布版の Cargo 依存と license 表記

2ロックの外部依存を名前と版でまとめ、Cargo metadata の表記32種類を原文のまま集計した。3対象のいずれかで該当した件数を右側に示す。各列は重複を除いた集合なので、横には加算しない。

| license | 全ロック | 通常＋ビルド | 通常 | 通常から手続きマクロを除外 |
| --- | ---: | ---: | ---: | ---: |
| `MIT OR Apache-2.0` | 242 | 189 | 180 | 144 |
| `MIT` | 141 | 113 | 108 | 85 |
| `Apache-2.0 OR MIT` | 54 | 48 | 44 | 38 |
| `MIT/Apache-2.0` | 21 | 13 | 11 | 9 |
| `Zlib OR Apache-2.0 OR MIT` | 19 | 10 | 10 | 9 |
| `Unicode-3.0` | 18 | 18 | 18 | 15 |
| `Unlicense OR MIT` | 15 | 5 | 5 | 4 |
| `Apache-2.0` | 6 | 3 | 3 | 3 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 5 | 2 | 2 | 2 |
| `MPL-2.0` | 5 | 5 | 5 | 1 |
| `Apache-2.0/MIT` | 4 | 3 | 3 | 3 |
| `BSD-3-Clause` | 4 | 4 | 4 | 4 |
| `MIT OR Apache-2.0 OR Zlib` | 4 | 4 | 3 | 3 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 3 | 3 | 3 | 3 |
| `BSD-2-Clause` | 2 | 2 | 2 | 2 |
| `MIT OR Zlib OR Apache-2.0` | 2 | 2 | 2 | 2 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 2 | 0 | 0 | 0 |
| `BSD-2-Clause OR Apache-2.0 OR MIT` | 2 | 1 | 1 | 1 |
| `Zlib` | 2 | 2 | 2 | 1 |
| `BSD-3-Clause OR MIT OR Apache-2.0` | 2 | 0 | 0 | 0 |
| `Unlicense/MIT` | 2 | 2 | 2 | 2 |
| `0BSD OR MIT OR Apache-2.0` | 1 | 1 | 1 | 1 |
| `MIT-0` | 1 | 1 | 1 | 1 |
| `(Apache-2.0 OR MIT) AND BSD-3-Clause` | 1 | 0 | 0 | 0 |
| `Apache-2.0 OR BSL-1.0` | 1 | 1 | 1 | 1 |
| `BSD-3-Clause AND MIT` | 1 | 1 | 1 | 1 |
| `BSD-3-Clause/MIT` | 1 | 1 | 1 | 1 |
| `Apache-2.0 AND MIT` | 1 | 1 | 1 | 1 |
| `CC0-1.0 OR MIT-0 OR Apache-2.0` | 1 | 1 | 1 | 1 |
| `Apache-2.0 / MIT` | 1 | 1 | 1 | 1 |
| `ISC` | 1 | 0 | 0 | 0 |
| `Apache-2.0 WITH LLVM-exception` | 1 | 1 | 0 | 0 |
| **計** | **566** | **438** | **416** | **339** |

<details>
<summary>表記別に照合した外部依存566件（名前と版）</summary>

- `MIT OR Apache-2.0`（242件）
  - `aes 0.8.4`、`ahash 0.8.15`、`android_system_properties 0.1.7`、`anyhow 1.0.105`、`arbitrary 1.5.0`、`arrayvec 0.7.9`
  - `async-broadcast 0.7.2`、`async-recursion 1.2.0`、`async-trait 0.1.92`、`base64 0.21.7`、`base64 0.22.1`、`base64 0.23.1`
  - `bitflags 2.13.2`、`block-buffer 0.10.4`、`block-buffer 0.12.1`、`block-padding 0.3.3`、`bumpalo 3.20.4`、`camino 1.2.6`
  - `cargo-platform 0.3.3`、`cbc 0.1.2`、`cc 1.12.0`、`cfg-expr 0.20.11`、`cfg-if 1.0.5`、`chrono 0.4.45`
  - `cipher 0.4.4`、`cookie 0.18.3`、`core-foundation-sys 0.8.7`、`core-foundation 0.10.1`、`core-graphics-types 0.2.0`、`core-graphics 0.25.0`
  - `cpufeatures 0.2.17`、`cpufeatures 0.3.1`、`crc32fast 1.5.6`、`crossbeam-channel 0.5.17`、`crossbeam-utils 0.8.23`、`crypto-common 0.1.7`
  - `crypto-common 0.2.2`、`deranged 0.5.9`、`derive_arbitrary 1.5.0`、`digest 0.10.7`、`digest 0.11.3`、`dirs-sys 0.5.0`
  - `dirs 7.0.0`、`displaydoc 0.2.7`、`dtoa 1.0.11`、`dyn-clone 1.0.20`、`email_address 0.2.10`、`embed_plist 1.2.2`
  - `enumflags2 0.7.12`、`enumflags2_derive 0.7.12`、`erased-serde 0.4.11`、`errno 0.3.15`、`euclid 0.22.14`、`fdeflate 0.3.7`
  - `field-offset 0.3.6`、`find-msvc-tools 0.1.16`、`flate2 1.1.11`、`font-types 0.11.3`、`form_urlencoded 1.2.3`、`fraction 0.15.4`
  - `futures-channel 0.3.34`、`futures-core 0.3.34`、`futures-executor 0.3.34`、`futures-io 0.3.34`、`futures-macro 0.3.34`、`futures-sink 0.3.34`
  - `futures-task 0.3.34`、`futures-util 0.3.34`、`futures 0.3.34`、`getrandom 0.3.4`、`getrandom 0.4.3`、`gif 0.14.2`
  - `glob 0.3.4`、`hashbrown 0.12.3`、`hashbrown 0.14.5`、`hashbrown 0.17.2`、`hashlink 0.9.1`、`heck 0.5.0`
  - `hermit-abi 0.5.3`、`hex 0.4.3`、`hmac 0.12.1`、`html5ever 0.40.1`、`http 1.6.0`、`httparse 1.10.1`
  - `hybrid-array 0.4.15`、`iana-time-zone-haiku 0.1.2`、`iana-time-zone 0.1.65`、`idna 1.1.0`、`image-webp 0.2.5`、`inout 0.1.4`
  - `ipnet 2.12.3`、`itoa 1.0.19`、`jetscii 0.5.3`、`jni-sys-macros 0.4.1`、`jni-sys 0.3.1`、`jni-sys 0.4.1`
  - `js-sys 0.3.107`、`jsonptr 0.8.2`、`keyboard-types 0.8.3`、`krilla 0.8.2`、`lazy_static 1.5.1`、`libc 0.2.191`
  - `lock_api 0.4.14`、`log 0.4.35`、`markup5ever 0.40.0`、`md-5 0.10.6`、`mime 0.3.18`、`ndk-context 0.1.1`
  - `ndk-sys 0.6.0+11769913`、`ndk 0.9.0`、`num-bigint 0.4.8`、`num-complex 0.4.6`、`num-conv 0.2.2`、`num-integer 0.1.47`
  - `num-iter 0.1.46`、`num-rational 0.4.2`、`num-traits 0.2.19`、`num 0.4.3`、`once_cell 1.21.4`、`ordered-stream 0.2.0`
  - `parking_lot 0.12.5`、`parking_lot_core 0.9.12`、`pastey 0.2.3`、`pdf-writer 0.15.0`、`percent-encoding 2.3.2`、`piper 0.2.5`
  - `pkg-config 0.3.34`、`png 0.18.1`、`polycool 0.4.0`、`powerfmt 0.2.1`、`ppv-lite86 0.2.21`、`proc-macro-crate 3.5.0`
  - `proc-macro2 1.0.107`、`quote 1.0.47`、`rand 0.9.5`、`rand_chacha 0.9.0`、`rand_core 0.9.5`、`read-fonts 0.39.2`
  - `ref-cast-impl 1.0.27`、`ref-cast 1.0.27`、`regex-automata 0.4.19`、`regex-syntax 0.8.12`、`regex 1.13.2`、`reqwest 0.13.5`
  - `rustc_version 0.4.1`、`rustversion 1.0.23`、`scopeguard 1.2.0`、`semver 1.0.28`、`serde-untagged 0.1.9`、`serde 1.0.229`
  - `serde_core 1.0.229`、`serde_derive 1.0.229`、`serde_derive_internals 0.29.1`、`serde_derive_internals 0.30.0`、`serde_json 1.0.154`、`serde_path_to_error 0.1.20`
  - `serde_repr 0.1.21`、`serde_spanned 1.1.3`、`serde_with 3.25.0`、`serde_with_macros 3.25.0`、`serialize-to-javascript-impl 0.1.2`、`serialize-to-javascript 0.1.2`
  - `servo_arc 0.5.0`、`sha2 0.10.9`、`sha2 0.11.2`、`shlex 2.0.1`、`signal-hook-registry 1.4.9`、`simdutf8 0.1.5`
  - `siphasher 1.0.4`、`skrifa 0.42.1`、`smallvec 1.16.6`、`socket2 0.6.5`、`softbuffer 0.4.8`、`stable_deref_trait 1.2.1`
  - `string_cache 0.11.0`、`string_cache_codegen 0.11.2`、`subsetter 0.2.6`、`swift-rs 1.0.9`、`syn 2.0.119`、`syn 3.0.10`
  - `system-deps 7.0.8`、`system-deps 9.0.1`、`tao-macros 0.1.4`、`tempfile 3.27.0`、`tendril 0.5.1`、`thiserror-impl 1.0.69`
  - `thiserror-impl 2.0.21`、`thiserror 1.0.69`、`thiserror 2.0.21`、`time-core 0.1.9`、`time-macros 0.2.32`、`time 0.3.55`
  - `toml 1.2.3+spec-1.1.0`、`toml_datetime 1.1.3+spec-1.1.0`、`toml_edit 0.25.21+spec-1.1.0`、`toml_parser 1.1.7+spec-1.1.0`、`toml_writer 1.2.0+spec-1.1.0`、`tray-icon 0.27.0`
  - `ttf-parser 0.25.1`、`typeid 1.0.3`、`typenum 1.20.1`、`unicode-bidi 0.3.18`、`unicode-script 0.5.9`、`unicode-segmentation 1.13.3`
  - `unicode_categories 0.1.1`、`url 2.5.9`、`wasm-bindgen-futures 0.4.80`、`wasm-bindgen-macro-support 0.2.130`、`wasm-bindgen-macro 0.2.130`、`wasm-bindgen-shared 0.2.130`
  - `wasm-bindgen 0.2.130`、`wasm-streams 0.5.0`、`web-sys 0.3.107`、`web-time 1.1.0`、`web_atoms 0.3.0`、`weezl 0.1.12`
  - `windows-collections 0.3.2`、`windows-core 0.62.2`、`windows-future 0.3.2`、`windows-implement 0.60.2`、`windows-interface 0.59.3`、`windows-link 0.101.0`
  - `windows-link 0.2.1`、`windows-numerics 0.3.1`、`windows-result 0.4.1`、`windows-strings 0.5.1`、`windows-sys 0.101.0`、`windows-sys 0.45.0`
  - `windows-sys 0.61.2`、`windows-targets 0.42.2`、`windows-threading 0.2.1`、`windows-version 0.1.7`、`windows 0.62.2`、`windows_aarch64_gnullvm 0.42.2`
  - `windows_aarch64_msvc 0.42.2`、`windows_i686_gnu 0.42.2`、`windows_i686_msvc 0.42.2`、`windows_x86_64_gnu 0.42.2`、`windows_x86_64_gnullvm 0.42.2`、`windows_x86_64_msvc 0.42.2`
  - `write-fonts 0.48.1`、`xmp-writer 0.3.3`
- `MIT`（141件）
  - `atk-sys 0.19.0`、`atk 0.19.0`、`block2 0.6.2`、`bytes 1.12.2`、`cairo-rs 0.22.11`、`cairo-sys-rs 0.22.9`
  - `cargo_metadata 0.23.1`、`caseless 0.2.2`、`cfb 0.14.0`、`color_quant 1.1.0`、`combine 4.6.9`、`core_maths 0.1.1`
  - `darling 0.24.1`、`darling_core 0.24.1`、`darling_macro 0.24.1`、`derive_more-impl 2.1.1`、`derive_more 2.1.1`、`dlopen2 0.8.2`
  - `dlopen2_derive 0.4.3`、`dom_query 0.30.0`、`ecb 0.1.2`、`embed-resource 3.0.12`、`endi 1.1.1`、`entities 1.0.1`
  - `fancy-regex 0.16.2`、`float-cmp 0.9.0`、`fluent-uri 0.3.2`、`gdk-pixbuf-sys 0.22.9`、`gdk-pixbuf 0.22.11`、`gdk-sys 0.19.0`
  - `gdk 0.19.0`、`gdkwayland-sys 0.19.0`、`gdkx11-sys 0.19.0`、`gdkx11 0.19.0`、`generic-array 0.14.7`、`gio-sys 0.22.11`
  - `gio 0.22.11`、`glib-macros 0.22.11`、`glib-sys 0.22.11`、`glib 0.22.11`、`gobject-sys 0.22.9`、`gtk-sys 0.19.0`
  - `gtk3-macros 0.19.0`、`gtk 0.19.0`、`http-body-util 0.1.5`、`http-body 1.1.0`、`hyper-util 0.1.21`、`hyper 1.13.0`
  - `ico 0.6.0`、`imagesize 0.14.0`、`infer 0.22.0`、`is-docker 0.2.0`、`is-wsl 0.4.0`、`javascriptcore-rs-sys 2.1.0`
  - `javascriptcore-rs 2.1.0`、`jsonschema 0.33.0`、`libm 0.2.16`、`libredox 0.1.25`、`libsqlite3-sys 0.30.1`、`lopdf 0.36.0`
  - `memoffset 0.9.1`、`mio 1.2.5`、`new_debug_unreachable 1.0.6`、`nom 8.0.0`、`nom_locate 5.0.0`、`objc2-encode 4.1.0`
  - `objc2-foundation 0.3.2`、`objc2 0.6.5`、`open 5.4.5`、`outref 0.5.2`、`pango-sys 0.22.11`、`pango 0.22.9`
  - `phf 0.14.0`、`phf_codegen 0.14.0`、`phf_generator 0.14.0`、`phf_macros 0.14.0`、`phf_shared 0.14.0`、`plist 1.10.5`
  - `precomputed-hash 0.1.1`、`quick-xml 0.42.0`、`redox_syscall 0.5.18`、`redox_users 0.5.3`、`referencing 0.33.0`、`rfd 0.18.0`
  - `rusqlite 0.32.1`、`rustybuzz 0.20.1`、`schemars 0.8.22`、`schemars 0.9.0`、`schemars 1.2.3`、`schemars_derive 0.8.22`
  - `schemars_derive 1.2.3`、`serde_yaml_ng 0.10.0`、`simd-adler32 0.3.10`、`slab 0.4.12`、`soup3-sys 0.9.0`、`soup3 0.9.0`
  - `strict-num 0.1.1`、`strsim 0.11.1`、`synstructure 0.14.0`、`tauri-winres 0.3.7`、`tokio-macros 2.7.2`、`tokio-util 0.7.20`
  - `tokio 1.54.1`、`tower-http 0.6.11`、`tower-layer 0.3.3`、`tower-service 0.3.3`、`tower 0.5.3`、`tracing-attributes 0.1.31`
  - `tracing-attributes 0.1.32`、`tracing-core 0.1.36`、`tracing 0.1.44`、`try-lock 0.2.5`、`typed-arena 2.0.2`、`uds_windows 1.2.1`
  - `ulid 1.2.1`、`unsafe-libyaml 0.2.11`、`urlpattern 0.6.0`、`uuid-simd 0.8.0`、`version-compare 0.2.1`、`vsimd 0.8.0`
  - `vswhom-sys 0.1.3`、`vswhom 0.1.0`、`want 0.3.2`、`webkit2gtk-sys 3.1.0`、`webkit2gtk 3.1.0`、`webview2-com-macros 0.8.1`
  - `webview2-com-sys 0.39.1`、`webview2-com 0.39.1`、`winnow 1.0.5`、`winreg 0.56.0`、`x11-dl 2.21.0`、`x11 2.21.0`
  - `zbus 5.19.0`、`zbus_macros 5.19.0`、`zbus_names 4.3.5`、`zcheapstr 1.4.0`、`zip 4.6.1`、`zmij 1.0.23`
  - `zvariant 5.15.1`、`zvariant_derive 5.15.1`、`zvariant_utils 4.2.0`
- `Apache-2.0 OR MIT`（54件）
  - `async-channel 2.5.0`、`async-executor 1.14.1`、`async-io 2.6.0`、`async-lock 3.5.0`、`async-process 2.6.0`、`async-signal 0.2.15`
  - `async-task 4.8.0`、`atomic-waker 1.1.2`、`autocfg 1.5.1`、`bit-set 0.11.1`、`bit-set 0.8.0`、`bit-vec 0.10.2`
  - `bit-vec 0.8.0`、`blocking 1.7.0`、`cargo_toml 1.0.1`、`concurrent-queue 2.5.0`、`const-oid 0.10.3`、`ctor 1.0.14`
  - `equivalent 1.0.3`、`event-listener-strategy 0.5.4`、`event-listener 5.4.2`、`fastrand 2.5.0`、`futures-lite 2.7.0`、`idna_adapter 1.2.2`
  - `indexmap 1.9.3`、`indexmap 2.14.2`、`kurbo 0.13.1`、`libappindicator-sys 0.10.0`、`libappindicator 0.10.0`、`link-section 0.19.4`
  - `muda 0.22.2`、`multiversion_no_op 1.0.0`、`parking 2.2.1`、`pin-project-lite 0.2.18`、`polling 3.12.0`、`portable-atomic-util 0.2.8`
  - `portable-atomic 1.15.0`、`rustc-hash 2.1.4`、`tauri-build 2.8.0`、`tauri-codegen 2.8.0`、`tauri-macros 2.8.0`、`tauri-plugin-dialog 2.9.0`
  - `tauri-plugin-fs 2.8.0`、`tauri-plugin-single-instance 2.5.5`、`tauri-plugin 2.8.0`、`tauri-runtime-wry 2.13.0`、`tauri-runtime 2.13.0`、`tauri-utils 2.11.0`
  - `tauri 2.13.0`、`utf8_iter 1.1.0`、`utf_types 1.0.0`、`uuid 1.29.3`、`window-vibrancy 0.8.1`、`wry 0.58.2`
- `MIT/Apache-2.0`（21件）
  - `bs58 0.5.1`、`core_detect 1.0.0`、`fallible-iterator 0.3.0`、`fallible-streaming-iterator 0.1.9`、`foreign-types-macros 0.2.4`、`foreign-types-shared 0.3.1`
  - `foreign-types 0.5.0`、`ident_case 1.0.1`、`jni 0.21.1`、`json-patch 5.0.0`、`num-cmp 0.1.0`、`quick-error 2.0.1`
  - `rangemap 1.9.0`、`stringprep 0.1.5`、`unicode-bidi-mirroring 0.4.0`、`unicode-ccc 0.4.0`、`vcpkg 0.2.15`、`version_check 0.9.5`
  - `winapi-i686-pc-windows-gnu 0.4.0`、`winapi-x86_64-pc-windows-gnu 0.4.0`、`winapi 0.3.9`
- `Zlib OR Apache-2.0 OR MIT`（19件）
  - `bytemuck 1.25.2`、`bytemuck_derive 1.12.1`、`dispatch2 0.3.1`、`objc2-app-kit 0.3.2`、`objc2-cloud-kit 0.3.2`、`objc2-core-data 0.3.2`
  - `objc2-core-foundation 0.3.2`、`objc2-core-graphics 0.3.2`、`objc2-core-image 0.3.2`、`objc2-core-location 0.3.2`、`objc2-core-text 0.3.2`、`objc2-exception-helper 0.1.1`
  - `objc2-io-surface 0.3.2`、`objc2-quartz-core 0.3.2`、`objc2-ui-kit 0.3.2`、`objc2-uniform-type-identifiers 0.3.2`、`objc2-user-notifications 0.3.2`、`objc2-web-kit 0.3.2`
  - `tinyvec 1.13.3`
- `Unicode-3.0`（18件）
  - `icu_collections 2.4.0`、`icu_locale_core 2.4.0`、`icu_normalizer 2.4.0`、`icu_normalizer_data 2.4.0`、`icu_properties 2.4.0`、`icu_properties_data 2.4.0`
  - `icu_provider 2.4.0`、`litemap 0.8.3`、`potential_utf 0.1.6`、`tinystr 0.8.5`、`writeable 0.6.4`、`yoke-derive 0.8.4`
  - `yoke 0.8.4`、`zerofrom-derive 0.1.8`、`zerofrom 0.1.8`、`zerotrie 0.2.5`、`zerovec-derive 0.11.7`、`zerovec 0.11.9`
- `Unlicense OR MIT`（15件）
  - `aho-corasick 1.1.5`、`byteorder-lite 0.1.0`、`byteorder 1.5.1`、`jiff-core 0.1.8`、`jiff-core 1.0.2`、`jiff-static 0.2.46`
  - `jiff-static 1.0.3`、`jiff-tzdb-platform 0.1.3`、`jiff-tzdb-platform 1.0.0`、`jiff-tzdb 0.1.10`、`jiff-tzdb 1.0.0`、`jiff 0.2.46`
  - `jiff 1.0.3`、`memchr 2.8.3`、`winapi-util 0.1.11`
- `Apache-2.0`（6件）
  - `rmcp 3.12.0`、`sync_wrapper 1.0.3`、`tao 0.38.0`、`unicode-general-category 1.1.0`、`unicode-linebreak 0.1.5`、`zopfli 0.8.4`
- `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`（5件）
  - `linux-raw-sys 0.12.1`、`rustix 1.1.6`、`wasi 0.11.1+wasi-snapshot-preview1`、`wasip2 1.0.4+wasi-0.2.12`、`wit-bindgen 0.57.1`
- `MPL-2.0`（5件）
  - `cssparser-macros 0.7.1`、`cssparser 0.38.0`、`dtoa-short 0.3.5`、`option-ext 0.2.0`、`selectors 0.41.0`
- `Apache-2.0/MIT`（4件）
  - `bytecount 0.6.9`、`cesu8 1.1.0`、`dbus 0.9.12`、`libdbus-sys 0.2.7`
- `BSD-3-Clause`（4件）
  - `alloc-no-stdlib 3.0.0`、`alloc-stdlib 0.3.0`、`subtle 2.6.1`、`tiny-skia-path 0.12.0`
- `MIT OR Apache-2.0 OR Zlib`（4件）
  - `raw-window-handle 0.6.2`、`static_vcruntime 3.0.0`、`zune-core 0.5.4`、`zune-jpeg 0.5.15`
- `(MIT OR Apache-2.0) AND Unicode-3.0`（3件）
  - `unicode-ident 1.0.27`、`unicode-normalization 0.1.26`、`unicode-properties 0.1.5`
- `BSD-2-Clause`（2件）
  - `arrayref 0.3.9`、`comrak 0.48.0`
- `MIT OR Zlib OR Apache-2.0`（2件）
  - `miniz_oxide 0.8.9`、`miniz_oxide 0.9.1`
- `MIT OR Apache-2.0 OR LGPL-2.1-or-later`（2件）
  - `r-efi 5.3.0`、`r-efi 6.0.0`
- `BSD-2-Clause OR Apache-2.0 OR MIT`（2件）
  - `zerocopy-derive 0.8.66`、`zerocopy 0.8.66`
- `Zlib`（2件）
  - `foldhash 0.2.0`、`zlib-rs 0.6.9`
- `BSD-3-Clause OR MIT OR Apache-2.0`（2件）
  - `num_enum 0.7.6`、`num_enum_derive 0.7.6`
- `Unlicense/MIT`（2件）
  - `same-file 1.0.6`、`walkdir 2.5.1`
- `0BSD OR MIT OR Apache-2.0`（1件）
  - `adler2 2.0.1`
- `MIT-0`（1件）
  - `borrow-or-share 0.2.4`
- `(Apache-2.0 OR MIT) AND BSD-3-Clause`（1件）
  - `encoding_rs 0.8.44`
- `Apache-2.0 OR BSL-1.0`（1件）
  - `ryu 1.0.23`
- `BSD-3-Clause AND MIT`（1件）
  - `brotli 9.1.5`
- `BSD-3-Clause/MIT`（1件）
  - `brotli-decompressor 6.4.2`
- `Apache-2.0 AND MIT`（1件）
  - `dpi 0.1.2`
- `CC0-1.0 OR MIT-0 OR Apache-2.0`（1件）
  - `dunce 1.0.5`
- `Apache-2.0 / MIT`（1件）
  - `fnv 1.0.7`
- `ISC`（1件）
  - `libloading 0.9.1`
- `Apache-2.0 WITH LLVM-exception`（1件）
  - `target-lexicon 0.13.5`

</details>
