# 帳票PDFをデスクトップで配布するための調査

第59バッチ、2026-12-06 JST。調査対象は第58バッチ判定記録 `f607ab362bf079a421b5194bb0a32c8604652a7b` を含む `6d0529575ed5a737604ee6d873de6e5c2b6b89b4`。

**提案は部分移行。** 最初に `office-pdf` の帳票・画像・印影を、フォントを明示して渡せる Rust ライブラリ krilla に移す。既存の文書モデル、計算、承認、証跡は引き続き使う。新旧の出力は並べて検証し、保存用PDFの識別情報・日本語組版・両OSの配布試験が通った時点で、デスクトップから Cairo/Pango と Ghostscript の実行経路を外す。移行中の旧版は検証用のLinux環境に置く。製品側の決定は監督側に委ねる。[決定 D-024〜026](docs/DECISIONS.md#d-024-難しい実装はリサーチから始める)

根拠は実物の `tests/fixtures/invoice.jsheet` である。試作は2ページ・16,942バイト。既存の請求書テストで指定された16個の文字列と、ページ別に空白を正規化した全文が現行出力と一致した。32×32の透過PNGを印影として重ねた版は17,513バイトで、2ページ目の指定矩形内だけに534画素の差が出た。両方が独立した veraPDF 1.30.4 の PDF/A-2b プロファイルを通った。現行版の太字、金額の右寄せ、ルビ、長い表、保存時の原稿識別情報までの同等性は、この2例からは確定できない。

## 現行の実行経路と配布条件

対象の母集団は `Cargo.toml:2` の製品5クレート、`services/` の1サービス、別ワークスペースの実験クレート1件。Git管理下のソースで子プロセス起動・FFI・環境変数・固定名の参照・ファイル読み込みを調べた。Ubuntu 26.04 x86_64では4本の既存実行ファイルの `readelf -d`、`ldd`、サービスの import 時にマップされた共有オブジェクト、固定wheelの内容も突き合わせた。第58バッチのビルドから起点までの `git diff c108691..6d05295 -- crates services Cargo.toml Cargo.lock` は0行。推移的なLinux部品・wheelの内訳は末尾に掲載した。

| 対象と呼び出し元（起点でのファイルと行） | 実行時に必要なもの・必要になる条件 | Apache-2.0製品とパートナー再配布での扱い・一次資料 |
|---|---|---|
| office-pdf 通常出力 · `crates/office-pdf/src/main.rs:9`、`src/lib.rs:24`・`:27`・`:66`・`:83`（同クレート） | CLIは入力・出力を引数で受け、出力先ディレクトリで一時ファイルを作って置換する。通常PDFはCairoで完結する。 | アプリのコードはApache-2.0。書込先は利用者が選択する。下記の描画ライブラリと字体を個別に配布判断する。[本リポジトリの許諾](LICENSE) |
| Cairo · `crates/office-pdf/src/native.rs:25`・`:27`・`:28`・`:158` | Linuxは `libcairo.so.2`、他OSはリンク名 `cairo`。PDF surface、描画・文書情報に使う。 | Cairo実装は LGPL-2.1 又は MPL-1.1。商用利用は可能。採用した許諾でライブラリの表示、変更した対象ソース等を提供する。LGPL経路では利用者が互換ライブラリに交換できる配布・規約とする。[Cairoの許諾](https://www.cairographics.org/)・[1.18.4の配布ソース](https://cairographics.org/releases/cairo-1.18.4.tar.xz) |
| PangoCairo と Pango · `crates/office-pdf/src/native.rs:58`・`:64`・`:73`・`:75`・`:207`・`:242` | `libpangocairo-1.0.so.0` と `libpango-1.0.so.0`。他OSのリンク名は `pangocairo-1.0` と `pango-1.0`。字形・行分割・寸法・描画に使う。 | Pangoは上流COPYINGのLGPL v2に加え、適用ファイルにv2以降・v2.1以降の指定がある。観測版は1.57.0。交換可能な共有ライブラリ、対象ソースと許諾表示を配布設計に含める。[上流COPYING](https://raw.githubusercontent.com/GNOME/pango/main/COPYING)・[layoutの許諾ヘッダ](https://raw.githubusercontent.com/GNOME/pango/main/pango/pango-layout.c) |
| GLib・GObject · `crates/office-pdf/src/native.rs:96`・`:98`・`:104`・`:106` | `libgobject-2.0.so.0` と `libglib-2.0.so.0`、他OSは `gobject-2.0` と `glib-2.0`。参照と割当メモリを解放する。 | LGPL-2.1-or-later。動的リンクでも、同梱するライブラリの著作権・許諾とソース提供、交換・デバッグを妨げない条件を確認する。[GLibの許諾](https://github.com/GNOME/glib/blob/main/LICENSES/LGPL-2.1-or-later.txt) |
| システム字体とフォント探索 · `crates/office-pdf/src/native.rs:183`、`crates/office-pdf/src/text.rs:103`・`:111`・`:112`・`:123` | Pangoのfont mapから「Noto Sans CJK JP / Noto Sans JP」と「Noto Serif CJK JP / Noto Serif JP」の両系統を必須として選ぶ。LinuxではFontconfigの設定・キャッシュとフォントファイル、FreeType、HarfBuzz、PangoFT2が経路に入る。製品ソースに絶対フォントパスはない。 | Noto CJKはOFL-1.1。フォントと許諾・著作権を同梱可、PDFへのサブセット埋め込み可。フォント単体販売、改変時の予約名、再配布時の許諾に注意。Fontconfig/HarfBuzzは許諾表示、FreeTypeはFTLを選べる。[Sans](https://github.com/notofonts/noto-cjk/blob/main/Sans/LICENSE)・[Serif](https://github.com/notofonts/noto-cjk/blob/main/Serif/LICENSE)・[FreeType](https://freetype.org/license.html)・[HarfBuzz](https://github.com/harfbuzz/harfbuzz/blob/main/COPYING) |
| 保存用PDFの変換 · `crates/office-pdf/src/archive.rs:27`・`:39`・`:51`・`:69`・`:75` | OS一時領域の専用ディレクトリで `input.pdf`・`intent.ps`・`srgb.icc` を用意し、PATH上の `gs` を `pdfwrite -dPDFA=2`、フォント埋め込み・サブセット指定で起動し `archive.pdf` を読む。通常PDFのエクスポートには不要。 | Ghostscriptの選択肢はAGPL-3.0-or-laterとArtifexの商用契約。別プロセス化だけでは、統合製品・パートナー契約の再配布条件は確定しない。閉じた統合版に同梱する場合、AGPLで構成全体を配布できるか、商用契約がパートナー再配布まで許すかの判断が必要。見積額・契約範囲は未確認。[Artifexの許諾](https://www.ghostscript.com/licensing/)・[上流LICENSE](https://raw.githubusercontent.com/ArtifexSoftware/ghostpdl/master/LICENSE) |
| Python経由の変換 · `crates/office-pdf/src/archive.rs:75`・`:77`、`crates/office-pdf/src/ghostscript.py:9`・`:12`・`:22`・`:26`・`:31` | `gs` 起動がENOENTのときだけ `python3 -I -c` を起動し、標準 `ctypes.util.find_library("gs")` と `CDLL` でlibgsをロードする。Linuxの実体は `libgs.so.10`。CPython 3.14の探索は `/sbin/ldconfig -p`、必要に応じて `gcc/cc`・`objdump`・`ld` に依存し得る。`gs` が実行後に失敗した場合には切り替えない。 | CPythonのPSF許諾と同梱の個別通知は商用配布に対応。呼び出すlibgsには直前と同じ条件が残る。Linuxの探索用glibc・GNUツールはOS提供を想定する。Windows/macOSの実探索は未確認。[CPythonの許諾](https://docs.python.org/3.14/license.html)・[探索の実装](https://github.com/python/cpython/blob/3.14/Lib/ctypes/util.py)・[Ghostscript](https://www.ghostscript.com/licensing/) |
| sRGBプロファイル · `crates/office-pdf/src/archive.rs:18`・`:22`・`:42`・`:44`・`:47`・`:50` | `OFFICE_PDFA_SRGB_ICC` 未指定時は `/usr/share/color/icc/ghostscript/srgb.icc` 固定。ヘッダの `RGB ` と `acsp` を確認して実バイトを出力インテントに埋め込む。ホストの実物は2,576バイト、SHA-256 `eddaf344b5edea13269e0d20055f335610e5e0b6e33e6e536f2701bc18c5f7d5`、著作権タグはArtifex 2011。 | ArtifexのLICENSEは `iccprofiles` を明示的に対象とし、フォントへの例外は `Resource/Font` に定めている。このICCの再配布・出力への埋め込みを別途無条件とする根拠は未確認。差し替える場合はファイルと許諾を対で固定する。試作ではCC0の別プロファイルを実測した。[Artifex LICENSE](https://raw.githubusercontent.com/ArtifexSoftware/ghostpdl/master/LICENSE)・[試作プロファイルの許諾](https://raw.githubusercontent.com/LaurenzV/krilla/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/icc/LICENSE) |
| office-core · `crates/office-core/Cargo.toml:11`・`:23`、`crates/office-core/src/snapshot.rs:16`・`:96`・`:102`・`:118`、`crates/office-core/src/json.rs:14`、`crates/office-core/src/package.rs:124` | DBは文書の親の `.office-state.sqlite3`。Unixはディレクトリをロックし、非UnixはOSのtempに `office-dir-<digest>.lock` を作る。Rust側SQLiteはrusqliteの `bundled`。スキーマはコンパイル時に取り込み、ZIPの `manifest.json` は文書内部の名前。外部CLIの呼び出しは見つからない。 | 自社コード・同梱スキーマはApache-2.0。rusqliteはMIT、同梱SQLite本体はpublic domain。コンパイル時のCツールは配布先での要件に含めない。[自社許諾](LICENSE)・[rusqlite](https://raw.githubusercontent.com/rusqlite/rusqlite/master/LICENSE)・[SQLite](https://www.sqlite.org/copyright.html) |
| office-inspect · `crates/office-inspect/src/main.rs:4`・`:48` | 引数の原稿を読み、office-coreで検査。ホストでの直接共有依存はlibgcc_s・libm・libc・ELFローダー。子プロセスやPDF描画系の共有依存は見つからない。 | アプリはApache-2.0。OS提供のランタイム、同梱する場合のGCCランタイム例外・glibc LGPLは末尾の配布物に対応する。[自社許諾](LICENSE)・[GCCランタイム例外](https://gcc.gnu.org/onlinedocs/libstdc++/manual/license.html) |
| office-web · `crates/office-web/src/main.rs:20`・`:36`・`:37`・`:44`、`crates/office-web/src/http.rs:134`・`:138`・`:142`・`:146`・`:150`、`crates/office-web/ui/app.js:352` | 文書とポートを受けてIPv4 loopbackにbind。スレッドで要求を受け、同梱HTML/CSS/JSを返す。`/api/document` は同一オリジン。ブラウザは利用者側。サーバーはNode・ブラウザ子プロセスを起動しない。 | 既存実行ファイルの直接共有依存はinspectと同じ。UIはアプリのApache-2.0。TauriのWebView・コード署名は後続の配布条件。[自社許諾](LICENSE)・[Tauriの配布](https://v2.tauri.app/distribute/) |
| office-mcp のPDF入口・保存先 · `crates/office-mcp/Cargo.toml:9`・`:17`、`crates/office-mcp/src/workflow/finalize.rs:130`・`:290`・`:323`、`crates/office-mcp/src/signing/reports.rs:58`、`crates/office-mcp/src/signing/source.rs:85`・`:149`・`:200` | 確定PDFは原稿隣の `<finalized_id>.pdf`、署名証跡のPDFにも `render_archive` を使う。MCPのELF自体に5描画ライブラリの `DT_NEEDED` がある。stdio初期化やレジストリの表示にもローダーが先に必要。SQLiteはbundled。 | 実行ファイルはApache-2.0。MCPだけをTauri sidecar化しても、動的依存は残る。PDF生成、特に確定と署名証跡の双方の切替が必要。[自社許諾](LICENSE)・[Cairo](https://www.cairographics.org/)・[Artifex](https://www.ghostscript.com/licensing/) |
| MCPの認証 · `crates/office-mcp/src/actor.rs:38`・`:39`・`:47`・`:49`・`:52`、`crates/office-mcp/Cargo.toml:24` | `.office-actors.json` も `OFFICE_MCP_TOKEN` もないローカル接続時、Unixはrustixの実効UID、非UnixはPATHの `whoami` を子として実行。Windowsでは標準コマンドをホストから使用する想定。 | 自社設定はApache-2.0。Windows付属プログラムをアプリに同梱する許可は未確認。OS提供コマンドとして使う構成と実機試験を区別する。[自社許諾](LICENSE)・[rustixの許諾](https://github.com/bytecodealliance/rustix#license)・[Microsoftのwhoami](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/whoami)・[Microsoftの使用条件](https://www.microsoft.com/useterms) |
| MCPのレジストリ・状態 · `crates/office-mcp/src/plugins/mod.rs:69`・`:236`、`crates/office-mcp/src/plugins/manifest.rs:94`・`:146`、`crates/office-mcp/src/plugins/store.rs:25`・`:247`、`crates/office-mcp/src/signing/store.rs:8`、`crates/office-mcp/src/workflow/mod.rs:237`、`crates/office-mcp/src/workspace.rs:60`、`crates/office-mcp/src/registry.rs:69` | workspaceの `.office-plugins`、`.office-plugin-inbox`、`.office-plugin-registry.sqlite3`、`.office-signing.sqlite3`、文書隣の `.office-state.sqlite3` を扱う。カタログは組込。許可した定義・ブロック集計はホスト内で実行する。外部プラグイン実行ファイルやシェルの起動口は見つからない。 | 自社の形式とホストはApache-2.0、SQLiteは前掲。利用者が持ち込むデータ・素材の権利は配布するサンプルと区別する。[自社許諾](LICENSE)・[SQLite](https://www.sqlite.org/copyright.html) |
| workflow-langgraphのプロセスと通信 · `services/workflow-langgraph/workflow_service/__main__.py:30`・`:78`・`:80`・`:87`・`:89`、同 `mcp.py:30`・`:34`、`service.py:156` | CPythonで起動し、既定のPATH名 `office-mcp` または `--office-mcp` の実体をstdio子プロセスとして開始（所有者と呼出者）。workspace・state-dirを引数指定。HTTPは `127.0.0.1`、既定8765。LangSmithのワークフロー実行トレースは明示的に無効。 | Python・標準ライブラリはPSF等、MCPは前掲。ローカルサービスを同梱する場合にはCPythonと各OSのwheel・追加許諾も必要。[CPython](https://docs.python.org/3.14/license.html)・[LangSmith SDK](https://github.com/langchain-ai/langsmith-sdk/blob/main/LICENSE)・[自社許諾](LICENSE) |
| サービスの排他・スキーマ・DB · `services/workflow-langgraph/workflow_service/service.py:5`・`:10`・`:13`・`:39`・`:41`・`:43`・`:58`・`:61`・`:86`、同 `state.py:12`・`:15` | `fcntl.flock` を `writer.lock` に使うため、このままではWindows標準CPythonでimportできない。`checkpoints.sqlite3`・`audit.sqlite3` はstate-dir内。Pythonの `sqlite3` はこのホストでは `libsqlite3.so`。スキーマは `__file__.resolve().parents[3]/docs/schemas/workflow-state.json` をimport時に読む。ツリーの並びごと必要。 | UnixのfcntlはPython標準、SQLite本体はpublic domain、スキーマは自社Apache-2.0。PDFの移行とサービスのWindows移植は別工程になる。[fcntlの対応OS](https://docs.python.org/3.14/library/fcntl.html)・[SQLite](https://www.sqlite.org/copyright.html)・[自社許諾](LICENSE) |
| サービス固定wheel · `services/workflow-langgraph/requirements.txt:1`・`:5`〜`:9`・`:12`〜`:52`、`workflow_service/graph.py:8`・`service.py:13`・`state.py:12`（同サービス） | 直接5・残り41。手元の46ファイルのうち11配布物にLinux用共有オブジェクトあり。`sqlite-vec` の `vec0.so` を含むが、今回のサービスimport時のマップに同ファイルはなかった。`certifi/cacert.pem` 等のパッケージ内データも対象。 | MIT/BSD等に加え、certifiはMPL-2.0、orjsonにはMPL-2.0とMIT/Apacheの両条件。APIクライアントの許諾と外部サービスの利用契約は別。全46件の行番号・版・許諾文書は末尾の表。[certifi](https://github.com/certifi/python-certifi/blob/master/LICENSE)・[orjson](https://github.com/ijl/orjson#license)・[Mozillaの配布条件](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) |
| collab-proto（製品外の独立クレート） · `experiments/collab-proto/Cargo.toml:6`・`:9`・`:19`、`src/model.rs:8`・`src/integration/measure.rs:9`・`src/integration/room/delivery.rs:19`・`src/bin/yrs-integration.rs:62`・`src/bin/collab-trial-inject.rs:20`（同クレート） | seed・週報はビルド時に取り込む。実験の名簿・チェックポイント等は引数で受け、loopbackの空きポート、OSの乱数を使う。ソースに外部子プロセス・システム描画FFIなし。 | 実験はApache-2.0、yrsはMIT、AutomergeはMIT。v1バイナリに含める計画はD-026の対象外。[実験マニフェスト](experiments/collab-proto/Cargo.toml)・[yrs](https://github.com/y-crdt/y-crdt/blob/main/LICENSE)・[Automerge](https://github.com/automerge/automerge/blob/main/LICENSE) |

ホスト固有のファイル探索も採取した。`native.rs:183`・`text.rs:103` からの通常CLIでは `/etc/fonts/fonts.conf`、`/var/cache/fontconfig/`、`/usr/share/fonts/` への参照があり、`execve` は本体の1件。`ghostscript.py:9` と同じ探索を通る既存読取器ではPythonに続いて `/sbin/ldconfig -p` の実行1件と、`/usr/share/ghostscript/` 配下の資源探索があった。各トレースの終了は0。利用者のfontconfig設定、フォントディレクトリ、GSのResource/CMap、OSのローダー/NSSはプラットフォームで変わる。第58判定のサービス側には `/var/run/nscd/socket` の不在照会も記録された。CMapにはAdobeの別許諾がある。[Fontconfigの設定](https://fontconfig.pages.freedesktop.org/fontconfig/fontconfig-user.html)・[Ghostscript配布物の許諾](https://raw.githubusercontent.com/ArtifexSoftware/ghostpdl/master/LICENSE)・[第58判定](docs/REVIEW_BATCH58.md)

Linux実測では `office-pdf` と `office-mcp` の直接共有依存は各9件、`office-web` と `office-inspect` は各4件。`libgs.so.10` には `libjbig2dec.so.0`、さらにTIFF経由で `libjbig.so.0` も入る。特に前者はAGPL/商用、後者はGPL/個別商用のため、Artifexとの契約だけで任意のLinuxパッケージの中身まで覆えると仮定できない。開発用の `cargo`・Cリンカー・`strace`、テキスト抽出用 `crates/office-pdf/tests/read_pdf.py:10` のPython/GS、今回のJava/veraPDF/pypdfは、試作を出荷する要件から外せる。[jbig2dec LICENSE](https://github.com/ArtifexSoftware/jbig2dec/blob/master/LICENSE)・[JBIG-KITの配布条件](https://www.cl.cam.ac.uk/~mgk25/jbigkit/)・[本製品の許諾](LICENSE)

## 方式の比較

比較の単位は「原稿の内容・計算」と「PDFへの配置・保存」。金額や原稿ハッシュの正本には `office_core::operations::Evaluator` と既存の正規化を使う。可視の印影、L1の証跡、認定TSAの時刻証明は、それぞれ検証の対象とする。PAdESの扱いは末尾のD-031に従う。D-026が求める地図・点群はまずキャプチャ画像の貼り込みを対象とする。[現行の計算とレイアウト](crates/office-pdf/src/content.rs)・[D-026](docs/DECISIONS.md#d-026-バージョン12027年6月の優先順位と範囲の再定義)

| 観点 | krilla 0.8.2 を直接組み込む（第一候補） | TypstをRustライブラリとして組み込む | pdf-writer 0.15.0 を直接使う | 現行のCairo/Pango＋GS |
|---|---|---|---|---|
| 帳票・表・改ページ | 2ページの明細・請求合計・罫線を実測。自動行送り・列分割・繰返し見出しは製品側で移植する。[試作](#請求書による実証) | 表組み・見出し・ページ割りをエンジンが持つ。既存のセルID・計算結果をレイアウトモデルに写す必要がある。現行帳票との一致は未確認。[table](https://typst.app/docs/reference/model/table/) | 座標・コンテンツストリームから書ける。表・ページ分割・再掲は自作。現行帳票は未確認。[上流API](https://docs.rs/pdf-writer/0.15.0/pdf_writer/) | 実測2ページ。長表・横方向分割には既存の試験がある。[配置](crates/office-pdf/src/layout.rs)・[回帰](crates/office-pdf/tests/export.rs) |
| 印影・予定画像 | 通常版と透過PNG版の画素差を実測。矩形を指定したラスター配置が可能。JPEG・地図の実データ、欄に対するアンカー・改ページ追従は未確認。[Surface](https://docs.rs/krilla/0.8.2/krilla/surface/struct.Surface.html) | `image` と `place` でサイズ・位置を指定できる。帳票セルへの追従・透過印影の再現性は未確認。[image](https://typst.app/docs/reference/visualize/image/)・[place](https://typst.app/docs/reference/layout/place/) | Image XObjectに画素、透過にはsoft maskを自分で登録する。配置は行列で行う。製品の入力制限・色管理も自作。[上流画像例](https://github.com/typst/pdf-writer/blob/main/examples/image.rs) | 画像ブロックは代替テキスト、インライン画像もalt出力。元の画像データの描画・可視印影は製品未実装。[content.rs:84](crates/office-pdf/src/content.rs#L84)・[text.rs:72](crates/office-pdf/src/text.rs#L72) |
| PDF/A-2・検索性 | `Archival::A2_B`、埋込sRGB、XMP、埋込日本語CFF、ToUnicodeを実測。2ファイルをveraPDFで検証。元原稿の証跡属性は後続。[固定版ソース](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/src)・[測定](#請求書による実証) | 出力標準にPDF/A-2b・2u等を指定できる。文書の日付・字体・メタデータを渡す。本件の原稿識別、抽出順、ICCハッシュは未確認。[PDF出力仕様](https://typst.app/docs/reference/pdf/) | 低水準のPDFオブジェクトを提供。ICC/XMP、埋込フォント、CID対応、Unicode CMap、全体の適合チェックは呼出側の責務。既成の適合結果は未確認。[pdf-writer](https://github.com/typst/pdf-writer)・[krillaが追加する機能](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5) | 通常CLIはPDF 1.4。確定・署名証跡で `-dPDFA=2` と `pdfmark` を使用し、原稿ID・版・ハッシュ・確定ID/日時を渡す。[保存処理](crates/office-pdf/src/archive.rs)・[既存試験](crates/office-pdf/tests/export.rs#L373) |
| 日本語の字体・禁則・縦書き | パッケージ版の `simple-text` はrustybuzz 0.20.1。TTC JP face 0の横書きを実測。`TopToBottom` は字形の方向指定。縦の列進行、句読点の向き、縦中横、行頭・行末禁則、ルビの製品同等性は未確認。[固定版のshape](https://github.com/LaurenzV/krilla/blob/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/src/text/shape.rs)・[JLReq](https://www.w3.org/TR/jlreq/) | 言語・フォント・フォールバックの指定あり。日本語禁則の製品基準、縦書き・ルビは未確認。上流の縦組みRFCとも突き合わせる。[text](https://typst.app/docs/reference/text/text/)・[縦組みRFC](https://github.com/typst/typst/issues/5908) | シェーピング・改行・縦字形選択・埋込フォントを別途統合。上流のsubsetterは字体の削減を担う。日本語の組版品質は未確認。[API](https://docs.rs/pdf-writer/0.15.0/pdf_writer/)・[subsetter](https://github.com/typst/subsetter) | 明朝/ゴシック・ルビと括弧代替、縦書き指定は横書き注記にフォールバック。完全な縦書き・JLReq適合は未確認。[字形](crates/office-pdf/src/text.rs#L103)・[縦書き分岐](crates/office-pdf/src/content.rs#L31) |
| 許諾と素材 | krilla・pdf-writerはMIT/Apache-2.0選択、rustybuzzはMIT、同梱ICCはCC0、字体はOFL。固定lockの外部75パッケージは宣言上、許諾選択・表示を引き継げる。Unicode-3.0等のデータ通知も必要。[固定版マニフェスト](https://docs.rs/crate/krilla/0.8.2/source/Cargo.toml)・[ICC](https://raw.githubusercontent.com/LaurenzV/krilla/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/icc/LICENSE) | コンパイラ本体はApache-2.0。組込バージョン、フォント・テンプレート・依存一式の配布許諾は選定時に固定する。本製品用の全許諾一覧は未確認。[Typst LICENSE](https://github.com/typst/typst/blob/main/LICENSE) | コアはMIT/Apache-2.0。採用する書体、ICC、subsetter、shaperは個別に固定する。素材の配布条件は選択次第。[pdf-writer](https://github.com/typst/pdf-writer)・[Noto](https://github.com/notofonts/noto-cjk/blob/main/Sans/LICENSE) | LGPL/MPL・OFL・ArtifexのAGPL/商用とプロファイル、間接依存が混在。詳細は前節と末尾の実物一覧。[Cairo](https://www.cairographics.org/)・[Artifex](https://www.ghostscript.com/licensing/) |
| Windows/macOS | Rust内でシリアライズ。Linuxの試作は描画DLL相当・外部変換プロセス0。フォントをアプリのresourceに入れてバイトで渡す構成を取れる。両OSの署名済みバイナリは未確認。[Font API](https://docs.rs/krilla/0.8.2/krilla/text/struct.Font.html)・[Tauri配布](https://v2.tauri.app/distribute/) | 上流は両OSのCLIを配布。`World` が入力・フォント・日付をアプリから供給できる。sidecar方式ならターゲット別バイナリが必要。製品への埋込・署名・サイズは未確認。[公式リリース](https://github.com/typst/typst/releases)・[World](https://docs.rs/typst/latest/typst/trait.World.html)・[sidecar](https://v2.tauri.app/develop/sidecar/) | Rustクレートを直接リンク可。フォント探索をなくせる設計は可能だが、両OSでの動作、バンドルと署名は未確認。[上流](https://github.com/typst/pdf-writer)・[Tauriの配布](https://v2.tauri.app/distribute/) | 非Linux用のリンク名があってもDLL/dylib、字体、GS探索、ICC配置は別途必要。Pythonサービスはfcntlも要移植。双方のクリーン環境での配布は未確認。[FFI](crates/office-pdf/src/native.rs)・[Tauri sidecar](https://v2.tauri.app/develop/sidecar/) |
| 移行工数の目安（人日） | PDF経路と配布確認で**16〜30**。60〜63の内訳を後掲。2ページ試作から、3形式・12本の既存試験とMCPの2入口へ拡張する見積もり。[試験](crates/office-pdf/tests/export.rs) | **20〜38**。入力モデル→Typstとフォント供給5〜9、テンプレートと3形式8〜15、PDF/A証跡・配布7〜14。既存の表処理とTypst表を照合する作業が増える。[table](https://typst.app/docs/reference/model/table/)・[World](https://docs.rs/typst/latest/typst/trait.World.html) | **30〜55**。PDF/A辞書・埋込・ToUnicode 10〜18、日本語＋画像＋既存レイアウト12〜22、回帰・配布8〜15。krillaが提供する層も自社で保守する見積もり。[PDF生成API](https://docs.rs/pdf-writer/0.15.0/pdf_writer/)・[既存試験](crates/office-pdf/tests/export.rs) | **8〜18＋契約待ち**。2OS分のライブラリ・素材収集と署名4〜9、導入・交換・配布試験4〜9。製品の画像/印影追加と契約期間は別。契約額・納期は未確認。[Tauriの配布](https://v2.tauri.app/distribute/)・[Artifex](https://www.ghostscript.com/licensing/) |

工数は1名が既存モデルを使う場合の設計見積もりで、実装所要日数の実測ではない。根拠の規模は `native.rs` 318行、`text.rs` 227行、`layout.rs` 400行、`content.rs` 368行、`archive.rs` 95行の計1,408行、3入力形式、保存用2入口、配布先2OS。Typstは表を作る機能が広い一方、既存モデルと組版を二重に持つ費用がかかる。pdf-writerは自主実装の自由度が高いが、文字検索・PDF/Aの適合を維持する範囲が広い。krillaなら現在の計算系を保ったまま、このバッチで実証した範囲から移せる。

## 請求書による実証

`tests/fixtures/invoice.jsheet`（SHA-256 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`）を両者の入力とした。試作はJSONから見出し・列ID・各行・レイアウトセルを読み、対象原稿にある乗算と合計を計算する。抽出したPDFテキストを入力に戻していない。試作用の2式限定の計算と固定2ページの配置は汎用エンジンではない。製品に移す際は現行Evaluatorの計算結果を渡す。

| 観測 | 現行CLI | krillaの帳票 | krillaの帳票＋印影 |
|---|---:|---:|---:|
| ファイルサイズ | 122,010 B | 16,942 B | 17,513 B |
| ページと規格 | A4縦2、PDF 1.4 | A4縦2、PDF 1.7 / A-2b | A4縦2、PDF 1.7 / A-2b |
| 埋込フォント辞書 | Noto Sans CJK JP Regular/Bold 各1 | 同 Regular 1 | 同 Regular 1 |
| PDF/A-2bの独立検証 | 通常出力として比較 | 144規則、1,699チェック合格、失敗0 | 144規則、1,766チェック合格、失敗0 |
| SHA-256 | `ce0baab3fe7b283029bbc04d70042d6e4ef2023d5db47abd338c429f8d56bf6a` | `bd8bfd60858c388ee85a7ebeaf51a71281255806a3467f09361bf2074824ae5d` | `4461a33bf62e2fdf7bb66f124a15ef9773446220afce55502bca2811182aec72` |

**抽出した全文**。各ページ内で空白・改行の連続を半角スペース1個にし、先頭末尾を除いた。元の抽出には列間の空白幅の差があり、生テキストのバイト列は異なる。下記の両ページは3出力で一致した。

~~~text
十一月分 点検業務請求書 明細 品目 数量 単価 (JPY) 税率区分 金額 (JPY) = 数量 * 単価 現場点検 3 120000 10% 360000 交通費 1 18400 10% 18400
十一月分 点検業務請求書 請求書 セル 内容 A1 御請求書 A3 378400
~~~

- **構造**　pypdf 6.7.0で参照を解決し、`/OutputIntents[0]/DestOutputProfile` の実ストリーム480バイト、ICCヘッダのRGB・acsp、`/S /GTS_PDFA1` を確認。識別ラベル自体は `Custom`。抽出したICCのSHA-256 `c56e1685d888f5edb92fe07f2750f387f8fe8e91b32ff8fb0b56bfbbb9458353` は上流 `sRGB-v4.icc` と同じ。XMPの `pdfaid:part=2`・`conformance=B`、各フォントの `/FontFile3`・`/ToUnicode` も確認した。veraPDFは独立した検証器として使った。[ISO 19005-2](https://www.iso.org/standard/50655.html)・[検証器のプロファイル指定](https://docs.verapdf.org/cli/validation/)
- **印影**　32×32 RGBAの模擬印影を2ページ目の左上基準 `(430,210)` ptに36×36 ptで配置。PDFの画像XObjectは1個、soft maskあり。同じGhostscriptで両者の2ページ目を72 dpi、595×842画素へ展開すると、変更した534画素の外接範囲は `x=432..463, y=212..244`（両端含む）。指定矩形外の差は0。実印の本人性・暗号署名、点群や地図の実素材、JPEG/EXIF/大画像は未確認。
- **再現性と実行時依存**　同一入力・固定メタデータで通常試作を2回生成し全バイト一致。`strace -f` では試作本体の `execve` 1件、追加のプログラム起動0件。`readelf -d` は `libgcc_s.so.1`・`libm.so.6`・`libc.so.6`・ELFローダーの4件。開いたデータは指定した原稿とフォント。OSのローダーキャッシュと `/proc/self/maps` も観測した。事前取得後のビルド・PDF生成はオフラインで動く。
- **既存試験との距離**　`crates/office-pdf/tests/export.rs:91` のページ数、指定文字列11＋5、`未評価` の不在は確認。現行はRegular/Boldの2書体、試作はRegularだけで表内の数値も左寄せ。`:141` の通常版ではタイトル・Subjectと日付等の非開示を要求するが、試作は保存用設定で固定日付を持ち、`/Subject` も未設定。`:373` の原稿ハッシュ・著者・版・確定ID等、`:187` の書体と縦書き注記、`:234`・`:265` の分割・見出し反復、`:297` のスライド、`:322`・`:353` の入出力保護は別途受け入れる。[既存12試験](crates/office-pdf/tests/export.rs)

### 実行記録と再現に使う値

Ubuntu 26.04 x86_64、rustc / cargo 1.100.0、CPython 3.14.4。GhostscriptはCLIがPATHになく、既存テキスト読取器がlibgs 10.06.0を使った。`Font::new` に渡した `NotoSansCJK-Regular.ttc` は19,484,784バイト、face 0がJP、SHA-256 `b76b0433203017ca80401b2ee0dd69350349871c4b19d504c34dbdd80541690a`。PDF配布物のサイズとフォント資産のサイズは別に見積もる。ホストのSans/SerifのRegular/Boldを4本のTTCのまま含めると合計93,343,956バイトになる。

以下で `D=target/batch59`、`B=target/batch58/src/target/batch40-check.M29iVVos/target/debug`、`F=tests/fixtures/invoice.jsheet`、`N=/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`。`B` はこの実測の既存ビルドで、別の複製では同じ起点からビルドしたバイナリを指定できる。すべての試作ソース・生成物・検証器はGit管理外の `D` に置いた。下記の `RC` は各コマンドのプロセス終了コード。

| 実行コマンド（リポジトリ直下） | RC | 記録したもの |
|---|---:|---|
| `cargo fetch --manifest-path "$D/spike/Cargo.toml"` | 101 → 0 | 初回は隔離環境でcrates.ioのDNS解決不可。許可された通信で依存取得後、以降のCargo操作は `--offline --locked`。固定外部75パッケージ、lockのSHA-256 `1cfa0e7462091ff82357a7c67f4edfdbcfac719502e262d300f42b358754aa90`。 |
| `cargo build --offline --locked --manifest-path "$D/spike/Cargo.toml" --target-dir "$D/build" -j 2` | 0 | 作業リポジトリのCargo.toml/Cargo.lockから独立した `[workspace]`。`evidence/build.log`。 |
| `"$B/office-pdf" "$F" "$D/current.pdf"` | 0 | 既存CLI、2ページ。`evidence/commands.json` にargvと終了コード。 |
| `"$D/build/debug/invoice-spike" "$F" "$N" "$D/spike.pdf"`、出力だけ `repeat.pdf` に替えて再実行 | 0、0 | 2回のPDFが全バイト一致。 |
| `"$D/build/debug/invoice-spike" "$F" "$N" "$D/stamp.pdf" "$D/ring.png"` | 0 | 透明な模擬印影を追加。 |
| `python3 crates/office-pdf/tests/read_pdf.py "$D/current.pdf"`、同じ読取器で `spike.pdf`・`stamp.pdf` | 各0 | ページ別の生文字列を `evidence/{current,spike,stamp}.txt.json` に保存。比較ではページをまたいで空白を連結しない。 |
| `python3 "$D/measure.py"` | 0 | `PdfReader(strict=True)` の辞書・ICC・XMP、通常版と印影版のPPM画素比較を `evidence/metrics.json` に記録。`ppmraw -r72 -dFirstPage=2 -dLastPage=2` を使用。 |
| `"$D/jre/bin/java" -Djava.awt.headless=true -Duser.home="$PWD/$D" -jar "$D/verapdf/bin/cli-1.30.4.jar" --flavour 2b --format xml "$D/spike.pdf" "$D/stamp.pdf"` | 0 | `evidence/verapdf.xml` の2ジョブとも `isCompliant=true`、failedRules / failedChecks各0。検証器JARのSHA-256 `61f833f6766ca277784fe70b2048161b2ca65ee0de2f3ba092b822ba883c63ac`。 |
| `strace -f -qq -e trace=execve,execveat,openat -o "$D/evidence/spike.trace" "$D/build/debug/invoice-spike" "$F" "$N" "$D/traced.pdf"` | 1 → 0 | 初回は環境のptrace制限。許可を得た実行で採取し、`cmp` も0。 |
| `python3 "$D/inventory.py"`、`cargo metadata --format-version=1 --offline --locked --manifest-path "$D/spike/Cargo.toml"` | 各0 | `evidence/{wheels,elf,system-libraries,cargo}.json`。Rustの `links` を宣言する依存0。アプリ用PDFを生成するのに検証用のPython/JREは使わない。 |

### 保存用の現行対照と実証の再現条件

MCPの正式な確定入口でも同じ請求書を試した。`python3 -B "$D/archive_baseline.py" "$F"` 相当の初回は終了1。`workflow_start` が `invoice-jp` の `validation_failed`（登録番号、発行者等7件）を返し、ドライバーの成功前提の検査で停止した。これは原稿の業務検証であり、この入力の現行保存PDFを得た扱いにはしない。比較表の122,010バイトは通常CLIの値である。[確定時の検査](crates/office-mcp/src/workflow/finalize.rs#L25)

同じコードで `python3 -B "$D/archive_baseline.py" tests/fixtures/forms/invoice-valid.jsheet` を実行すると終了0。正規のstdioで承認・確定した別原稿は2ページ・140,851バイト、PDFハッシュ `c3df0345ac22e2366da3204157ae33860dad7c94f3dc6c38646963c81921d028` が確定の応答値と一致した。pypdfで取り出したICCは現行プロファイル2,576バイトと全バイト一致。元原稿ID・版・ハッシュ・確定ID・時刻のSubjectを確認した。`read_pdf.py` と上表と同じ `--flavour 2b` のveraPDFは各終了0、144規則・6,013チェック合格、失敗0。確定ID・日時はこの呼出で採番された。この対照で得たファイルは `current-archive.pdf`、応答・検証XMLは `evidence/valid-archive*` にある。

試作を作り直すときは、独立したRust 2024のcrateに `krilla = {version="=0.8.2", default-features=false, features=["simple-text","raster-images"]}` と `serde_json`（実測1.0.154、`arbitrary_precision`）を置く。上流コミットは `3ffdf0588cf98050aad6edba51ca70162e1fb5b5`、使い捨ての `spike/src/main.rs` のSHA-256は `c2c77e38acb059c4bcc1a8a52a92b02ba4ebcef3193368a76663888aeb19b2f4`。[同版の描画例](https://github.com/LaurenzV/krilla/blob/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/examples/basic.rs)

~~~rust
let configuration = ConfigurationBuilder::new().with_version(PdfVersion::Pdf17)
    .with_archival_validator(Archival::A2_B).finish().unwrap();
let mut doc = Document::new_with(SerializeSettings { configuration, ..Default::default() });
let font = Font::new(std::fs::read(font_path)?.into(), 0).unwrap();
~~~

`title` は原稿の `meta.title`、言語 `ja-JP`、生成日時は固定の2026-11-23 09:00 +09。各シートをA4の1ページにし、左上基準の `(48,65)` と `(48,99)` ptに文書名・シート名を配置。表は `(48,117)` ptから幅498 ptを等分し、5列明細と2列セル一覧を描く。見出しには通貨と式、データ行には数量×単価を入れ、A3にはその合計を渡す。線幅0.5 pt、本文10 pt、行高は1行につき12 ptと上下合計10 pt。`draw_text(..., false, LeftToRight)` で検索可能なテキストを描画し、`finish()` が検証エラーなら出力しない。透過画像の対照は32×32、半径8〜14 pxの赤い環（RGBA 196,22,22,205、背景α0）。PNGのSHA-256は `4c392dd4602aca6497a58ea55b80cd12e0785ccf62e1445f7531feb0df7f28f2`。`push_transform` → `draw_image` → `pop` で同じ帳票へ1個だけ加えた。

## 第60バッチ以降の提案と受け入れ条件の草案

調査中に監督側が反映した `a278767c94bd45667663f1c3eaf276126f5b2768` は `docs/DECISIONS.md` のみにD-030・D-031を追加した。実測に用いた製品・試験・原稿の版は同じ。以下の順序はD-030に従う。v1の署名目標はL1の証跡と認定TSAのRFC 3161タイムスタンプ、事業者証明書によるPAdES B-T / B-LTはv1.5以降。可視印影の成功をいずれかの署名判定に流用しない。[D-030・D-031の記録](https://github.com/hateniri/ai-native-office-suite/commit/a278767c94bd45667663f1c3eaf276126f5b2768)

| バッチ案・工数 | 仕事 | 受け入れ条件の草案 |
|---|---|---|
| 60 · PDF基盤（3〜5人日） | krillaの版と許諾、JP字体とICCを固定し、既存Evaluatorが返す値を渡す。帳票を通常用と保存用に分け、資産を呼出側から渡す。 | 同じinvoiceから2ページ・16指定文字列・ページ別正規化全文一致、2回の通常出力が同一。通常版の公開メタデータ契約と保存版のPDF/A-2b・埋込フォント・ICC・ToUnicodeを個別確認。Linuxの出荷候補を字体のない環境で実行し、外部変換子0・描画系動的依存0、同梱素材の許諾原本を提示。 |
| 61 · Package内の画像と形式移行（4〜8人日） | 画像を原稿Packageに保存し、旧原稿からの移行と再保存を用意。ページ・セル・対象ブロックに結びつけた画像と印影を描く。 | 既存の1ファイル形式を読める。移行・再読込の前後で原稿本文と画像SHA-256が一致。透明印影、地図・点群キャプチャをオフラインで表示し、原寸・拡縮・改ページ後の矩形と抽出文字列を確認。不正参照・巨大画像は規定エラーになり元原稿を保持する。保存用サンプルをveraPDFで検証。 |
| 62 · Tauriの最小の殻（3〜6人日） | 先にPDFを作れる最小デスクトップを組み、Windows/macOSごとに字体とライセンスをresourcesに入れる。MCPをsidecarにする場合はターゲット別にビルドする。 | クリーンなWindows/macOSでインストールから請求書の出力まで実機で完走。GS・Python・システムNotoがない条件を含める。Windowsは署名検証、macOSは署名・公証・Gatekeeperの結果、配布サイズ、両OSの依存一覧を保存。署名済み証明書を要する本番試験の可否は監督側と切り分ける。[Windows署名](https://v2.tauri.app/distribute/sign/windows/)・[macOS署名](https://v2.tauri.app/distribute/sign/macos/) |
| 63 · 旧PDF依存の撤去判定（6〜11人日） | 週報・表・スライド、明朝/ゴシック・ルビ、確定と署名証跡、入出力保護を揃える。旧版との比較は出荷外の独立検証環境で行う。 | 既存12試験の契約に対し、3形式の全文・ページ寸法・長表の見出し・横分割・別名保護・非公開情報の排除を確認。禁則は行頭の閉じ括弧・句読点と行末の開き括弧を実ページで評価。縦書きはまず現行フォールバックの注記を保存し、縦組みを提供する際は句読点・縦中横・列順・抽出順を別に試験。MCP両入口で元原稿ID・hash・版・確定ID/日時・著者と応答ハッシュを照合し、全対象保存PDFがveraPDF適合。MCPを含め旧ライブラリの強制ロード0を両OSで確認して切り替える。[JLReq](https://www.w3.org/TR/jlreq/)・[UAX #14](https://www.unicode.org/reports/tr14/)・[UAX #50](https://www.unicode.org/reports/tr50/) |

いずれかの入口で原稿識別・日本語検索・印影位置が崩れた場合は、その入口を切り替えず、最小原稿と失敗したPDFを保存して比較を続ける。サービスをデスクトップへ含める判断は別に必要で、Windowsの排他、リソース化したスキーマ、OS別wheelとライセンス、所有者・呼出者のstdioを通した回帰が条件になる。証明書、Apple Developer登録、商標の準備はD-030で12月に並行着手する監督側の事項。上記4件の工数にはその審査期間・サービス移植・真の縦組み・TSA実装を含めていない。

## 配布物別の根拠資料

<details><summary>固定した46配布物の許諾とネイティブ部品（クリックで展開）</summary>

起点は各行の `services/workflow-langgraph/requirements.txt`。配布元の当該版で公開されたwheelを対象に、手元の46ファイルを固定SHA-256に照合し、ZIP内部の `*.dist-info/METADATA` と同梱の許諾文書を読んだ。表の許諾パスは `*.dist-info/` からの相対。ソース取得と通知を要するMPLファイルはパートナー向け配布でも別管理する。ネイティブ欄は当該wheel中の共有オブジェクトで、ロードの有無とは別に集計した。

| requirements.txt の行 | 配布物と版 | 許諾と同梱時の扱い | Linux用のネイティブ部品 | 配布元の原本 |
|---:|---|---|---|---|
| 5 | langgraph 1.2.24 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langgraph/1.2.24/#files) `licenses/LICENSE` |
| 6 | langgraph-checkpoint-sqlite 3.1.3 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langgraph-checkpoint-sqlite/3.1.3/#files) `licenses/LICENSE` |
| 7 | langgraph-checkpoint 4.3.2 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langgraph-checkpoint/4.3.2/#files) `licenses/LICENSE` |
| 8 | langsmith 0.16.3 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langsmith/0.16.3/#files) `licenses/LICENSE` |
| 9 | jsonschema 4.25.1 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/jsonschema/4.25.1/#files) `licenses/COPYING` |
| 12 | aiosqlite 0.22.1 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/aiosqlite/0.22.1/#files) `licenses/LICENSE` |
| 13 | annotated-types 0.8.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/annotated-types/0.8.0/#files) `licenses/LICENSE` |
| 14 | anyio 4.16.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/anyio/4.16.0/#files) `licenses/LICENSE` |
| 15 | attrs 26.1.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/attrs/26.1.0/#files) `licenses/LICENSE` |
| 16 | certifi 2026.11.20 | MPL-2.0。対象ファイルのソース入手方法を提供 | — | [当該版の配布物](https://pypi.org/project/certifi/2026.11.20/#files) `licenses/LICENSE` |
| 17 | charset-normalizer 3.5.3 | MIT。許諾・著作権表示を保持 | `cd`, `md` | [当該版の配布物](https://pypi.org/project/charset-normalizer/3.5.3/#files) `licenses/LICENSE` |
| 18 | distro 1.9.0 | Apache-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/distro/1.9.0/#files) `LICENSE` |
| 19 | h11 0.16.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/h11/0.16.0/#files) `licenses/LICENSE.txt` |
| 20 | httpcore 1.0.9 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/httpcore/1.0.9/#files) `licenses/LICENSE.md` |
| 21 | httpcore2 2.16.2 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/httpcore2/2.16.2/#files) `licenses/LICENSE.md` |
| 22 | httpx 0.29.0 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/httpx/0.29.0/#files) `licenses/LICENSE.md` |
| 23 | httpx2 2.16.2 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/httpx2/2.16.2/#files) `licenses/LICENSE.md` |
| 24 | idna 3.20 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/idna/3.20/#files) `licenses/LICENSE.md` |
| 25 | jsonpatch 1.48 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/jsonpatch/1.48/#files) `licenses/LICENSE` |
| 26 | jsonpointer 3.12 | BSD-3-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/jsonpointer/3.12/#files) `licenses/AUTHORS`, `licenses/LICENSE.txt` |
| 27 | jsonschema-specifications 2025.9.1 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/jsonschema-specifications/2025.9.1/#files) `licenses/COPYING` |
| 28 | langchain-core 1.8.5 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langchain-core/1.8.5/#files) `licenses/LICENSE` |
| 29 | langchain-protocol 0.0.22 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langchain-protocol/0.0.22/#files) `licenses/LICENSE` |
| 30 | langgraph-prebuilt 1.1.3 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langgraph-prebuilt/1.1.3/#files) `licenses/LICENSE` |
| 31 | langgraph-sdk 0.4.14 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/langgraph-sdk/0.4.14/#files) `licenses/LICENSE` |
| 32 | orjson 3.13.0 | MPL-2.0 AND (Apache-2.0 OR MIT)。対象ファイルのソース入手方法を提供 | `orjson` | [当該版の配布物](https://pypi.org/project/orjson/3.13.0/#files) `licenses/LICENSE-APACHE`, `licenses/LICENSE-MIT`, `licenses/LICENSE-MPL-2.0` |
| 33 | ormsgpack 1.13.1 | Apache-2.0 OR MIT。許諾・著作権表示を保持 | `ormsgpack` | [当該版の配布物](https://pypi.org/project/ormsgpack/1.13.1/#files) `licenses/LICENSE-APACHE`, `licenses/LICENSE-MIT` |
| 34 | packaging 26.4 | Apache-2.0 OR BSD-2-Clause。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/packaging/26.4/#files) `licenses/LICENSE`, `licenses/LICENSE.APACHE`, `licenses/LICENSE.BSD` |
| 35 | pydantic 2.14.4 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/pydantic/2.14.4/#files) `licenses/LICENSE` |
| 36 | pydantic_core 2.50.5 | MIT。許諾・著作権表示を保持 | `_pydantic_core` | [当該版の配布物](https://pypi.org/project/pydantic_core/2.50.5/#files) `licenses/LICENSE` |
| 37 | PyYAML 6.0.4 | MIT。許諾・著作権表示を保持 | `_yaml` | [当該版の配布物](https://pypi.org/project/PyYAML/6.0.4/#files) `licenses/LICENSE` |
| 38 | referencing 0.37.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/referencing/0.37.0/#files) `licenses/COPYING` |
| 39 | requests 2.34.2 | Apache-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/requests/2.34.2/#files) `licenses/LICENSE`, `licenses/NOTICE` |
| 40 | requests-toolbelt 1.0.0 | Apache-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/requests-toolbelt/1.0.0/#files) `LICENSE` |
| 41 | rpds-py 2026.9.1 | MIT。許諾・著作権表示を保持 | `rpds` | [当該版の配布物](https://pypi.org/project/rpds-py/2026.9.1/#files) `licenses/LICENSE` |
| 42 | sniffio 1.3.1 | MIT OR Apache-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/sniffio/1.3.1/#files) `LICENSE`, `LICENSE.APACHE2`, `LICENSE.MIT` |
| 43 | sqlite-vec 0.1.9 | MIT OR Apache-2.0。許諾・著作権表示を保持 | `vec0` | [当該版の配布物](https://pypi.org/project/sqlite-vec/0.1.9/#files) [MIT](https://github.com/asg017/sqlite-vec/blob/v0.1.9/LICENSE-MIT) / [Apache](https://github.com/asg017/sqlite-vec/blob/v0.1.9/LICENSE-APACHE)（wheelに許諾本文なし） |
| 44 | tenacity 9.2.1 | Apache-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/tenacity/9.2.1/#files) `licenses/LICENSE` |
| 45 | truststore 0.10.5 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/truststore/0.10.5/#files) `licenses/LICENSE` |
| 46 | typing-inspection 0.4.5 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/typing-inspection/0.4.5/#files) `licenses/LICENSE` |
| 47 | typing_extensions 4.16.0 | PSF-2.0。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/typing_extensions/4.16.0/#files) `licenses/LICENSE` |
| 48 | urllib3 2.8.0 | MIT。許諾・著作権表示を保持 | — | [当該版の配布物](https://pypi.org/project/urllib3/2.8.0/#files) `licenses/LICENSE.txt` |
| 49 | uuid_utils 0.20.0 | BSD-3-Clause。許諾・著作権表示を保持 | `_uuid_utils` | [当該版の配布物](https://pypi.org/project/uuid_utils/0.20.0/#files) `licenses/LICENSE.md` |
| 50 | websockets 17.4 | BSD-3-Clause。許諾・著作権表示を保持 | `speedups` | [当該版の配布物](https://pypi.org/project/websockets/17.4/#files) `licenses/LICENSE` |
| 51 | xxhash 4.1.0 | BSD-2-Clause。許諾・著作権表示を保持 | `_xxhash` | [当該版の配布物](https://pypi.org/project/xxhash/4.1.0/#files) `licenses/LICENSE` |
| 52 | zstandard 0.25.0 | BSD-3-Clause。許諾・著作権表示を保持 | `_cffi`, `backend_c` | [当該版の配布物](https://pypi.org/project/zstandard/0.25.0/#files) `licenses/LICENSE` |

</details>

<details><summary>このLinux環境で特定した61ソースパッケージと共有オブジェクト（クリックで展開）</summary>

P は `crates/office-pdf/src/native.rs:25`・`:58`・`:73`・`:96`・`:104` からの PDF/MCP、G は `crates/office-pdf/src/ghostscript.py:12` からの libgs。S は `services/workflow-langgraph/workflow_service/service.py:5`・`:10`・`:13` と CPython、O は `crates/office-inspect/src/main.rs:48`・`crates/office-web/src/main.rs:36` などに共通するOSランタイム。行の起点は、そのソースパッケージのいずれかの部品に到達した経路を示す。`ldd` の SONAME とサービス import 時の `/proc/self/maps` の実体名を併記した。`linux-vdso.so.1` はカーネルが提供する仮想イメージ。wheel内の共有オブジェクトは前表に収録した。

リンクはこのホストのAPTが示した配布元のバイナリで、本文はその `/usr/share/doc/<バイナリパッケージ>/copyright`（同梱のリンク先を含む）。同一ソースに複数のバイナリがある行は代表パッケージを示す。「表示」は許諾文・帰属・個別の条件を引き継ぐ場合、「条件」はライブラリのソース提供・交換可能性・選択許諾や例外などの条件を確認した場合に同梱の余地がある。「要審査」は閉じたパートナー製品への組み込みに個別判断が必要。ここで列挙したホスト部品を丸ごとデスクトップへコピーする設計は採らない。

| 起点 | ソースパッケージ、観測した共有オブジェクト | 配布時に確認する許諾 | 原本を含む配布物 |
|---|---|---|---|
| G | avahi · `libavahi-client.so.3`, `libavahi-common.so.3` | クライアントライブラリは LGPL-2.1+（条件） | [libavahi-client3](https://archive.ubuntu.com/ubuntu/pool/main/a/avahi/libavahi-client3_0.8-18ubuntu1.1_amd64.deb) |
| P/G | brotli · `libbrotlicommon.so.1`, `libbrotlidec.so.1` | MIT（表示） | [libbrotli1](https://archive.ubuntu.com/ubuntu/pool/main/b/brotli/libbrotli1_1.2.0-3ubuntu0.1_amd64.deb) |
| P/G/S | bzip2 · `libbz2.so.1.0`, `libbz2.so.1.0.4` | bzip2 の BSD 系許諾（表示） | [libbz2-1.0](https://archive.ubuntu.com/ubuntu/pool/main/b/bzip2/libbz2-1.0_1.0.8-6ubuntu0.1_amd64.deb) |
| P | cairo · `libcairo.so.2` | LGPL-2.1 又は MPL-1.1（条件） | [libcairo2](https://archive.ubuntu.com/ubuntu/pool/main/c/cairo/libcairo2_1.18.4-3_amd64.deb) |
| G | cups · `libcups.so.2` | Apache-2.0＋上流記載の例外（表示） | [libcups2t64](https://archive.ubuntu.com/ubuntu/pool/main/c/cups/libcups2t64_2.4.16-1ubuntu1.3_amd64.deb) |
| G | dbus · `libdbus-1.so.3` | AFL-2.1 又は GPL-2+、同梱コードの表示も保持（条件） | [libdbus-1-3](https://archive.ubuntu.com/ubuntu/pool/main/d/dbus/libdbus-1-3_1.16.2-2ubuntu4_amd64.deb) |
| G | e2fsprogs · `libcom_err.so.2` | lib/et は MIT/SIPB・BSD 系。名称利用の条件あり（表示） | [libcom-err2](https://archive.ubuntu.com/ubuntu/pool/main/e/e2fsprogs/libcom-err2_1.47.2-3ubuntu4_amd64.deb) |
| P/G/S | expat · `libexpat.so.1`, `libexpat.so.1.11.2` | MIT（表示） | [libexpat1](https://archive.ubuntu.com/ubuntu/pool/main/e/expat/libexpat1_2.7.4-1ubuntu0.4_amd64.deb) |
| P/G | fontconfig · `libfontconfig.so.1` | Keith Packard ほかの permissive 許諾（表示） | [libfontconfig1](https://archive.ubuntu.com/ubuntu/pool/main/f/fontconfig/libfontconfig1_2.17.1-3ubuntu1_amd64.deb) |
| P/G | freetype · `libfreetype.so.6` | FTL 又は GPL-2。FTL を選び文書で帰属表示（表示） | [libfreetype6](https://archive.ubuntu.com/ubuntu/pool/main/f/freetype/libfreetype6_2.14.2+dfsg-1ubuntu0.2_amd64.deb) |
| P | fribidi · `libfribidi.so.0` | LGPL-2.1+（条件） | [libfribidi0](https://archive.ubuntu.com/ubuntu/pool/main/f/fribidi/libfribidi0_1.0.16-5_amd64.deb) |
| P/G/S/O | gcc-16 · `libatomic.so.1`, `libgcc_s.so.1`, `libstdc++.so.6` | GPL-3.0+ と GCC Runtime Library Exception 3.1、適格なコンパイルが条件（条件） | [libatomic1](https://archive.ubuntu.com/ubuntu/pool/main/g/gcc-16/libatomic1_16-20260322-1ubuntu1_amd64.deb) |
| P | glib2.0 · `libgio-2.0.so.0`, `libglib-2.0.so.0`, `libgmodule-2.0.so.0`, `libgobject-2.0.so.0` | LGPL-2.1+（条件） | [libglib2.0-0t64](https://archive.ubuntu.com/ubuntu/pool/main/g/glib2.0/libglib2.0-0t64_2.88.0-1ubuntu0.1_amd64.deb) |
| P/G/S/O | glibc · `ld-linux-x86-64.so.2`, `libc.so.6`, `libdl.so.2`, `libm.so.6`, `libpthread.so.0`, `libresolv.so.2`, `librt.so.1` | LGPL-2.1+（ローダー・標準ライブラリ）（条件） | [libc6](https://archive.ubuntu.com/ubuntu/pool/main/g/glibc/libc6_2.43-2ubuntu2.7_amd64.deb) |
| G | gmp · `libgmp.so.10` | LGPL-3+ 又は GPL-2+（条件） | [libgmp10](https://archive.ubuntu.com/ubuntu/pool/main/g/gmp/libgmp10_6.3.0+dfsg-5ubuntu2_amd64.deb) |
| G | gnutls28 · `libgnutls.so.30` | 共有ライブラリは LGPL-2.1+ 等、ファイル別（条件） | [libgnutls30t64](https://archive.ubuntu.com/ubuntu/pool/main/g/gnutls28/libgnutls30t64_3.8.12-2ubuntu1.1_amd64.deb) |
| P | graphite2 · `libgraphite2.so.3` | LGPL-2.1+ / MPL-1.1 / GPL-2+ の選択肢（条件） | [libgraphite2-3](https://archive.ubuntu.com/ubuntu/pool/main/g/graphite2/libgraphite2-3_1.3.14-11ubuntu1.1_amd64.deb) |
| P | harfbuzz · `libharfbuzz.so.0` | MIT系＋Unicode・ISC等の表示（表示） | [libharfbuzz0b](https://archive.ubuntu.com/ubuntu/pool/main/h/harfbuzz/libharfbuzz0b_12.3.2-2_amd64.deb) |
| G | ijs · `libijs-0.35.so` | libijs は MIT/Expat（表示） | [libijs-0.35](https://archive.ubuntu.com/ubuntu/pool/main/i/ijs/libijs-0.35_0.35-16_amd64.deb) |
| G | jbig2dec · `libjbig2dec.so.0` | AGPL-3+ 又は商用許諾（要審査） | [libjbig2dec0](https://archive.ubuntu.com/ubuntu/pool/main/j/jbig2dec/libjbig2dec0_0.20-1ubuntu0.26.04.1_amd64.deb) |
| G | jbigkit · `libjbig.so.0` | GPL-2+、別途商用許諾の照会先あり（要審査） | [libjbig0](https://archive.ubuntu.com/ubuntu/pool/main/j/jbigkit/libjbig0_2.1-6.1ubuntu3_amd64.deb) |
| G | keyutils · `libkeyutils.so.1` | libkeyutils は LGPL-2+（条件） | [libkeyutils1](https://archive.ubuntu.com/ubuntu/pool/main/k/keyutils/libkeyutils1_1.6.3-6ubuntu3_amd64.deb) |
| G | krb5 · `libgssapi_krb5.so.2`, `libk5crypto.so.3`, `libkrb5.so.3`, `libkrb5support.so.0` | MIT Kerberos の許諾と同梱物別の表示・名称条件（表示） | [libgssapi-krb5-2](https://archive.ubuntu.com/ubuntu/pool/main/k/krb5/libgssapi-krb5-2_1.22.1-2ubuntu4.3_amd64.deb) |
| G | lerc · `libLerc.so.4` | Apache-2.0（表示） | [liblerc4](https://archive.ubuntu.com/ubuntu/pool/main/l/lerc/liblerc4_4.0.0+ds-5ubuntu2_amd64.deb) |
| P | libdatrie · `libdatrie.so.1` | ライブラリ LGPL-2.1+（条件） | [libdatrie1](https://archive.ubuntu.com/ubuntu/pool/main/libd/libdatrie/libdatrie1_0.2.14-1_amd64.deb) |
| G | libdeflate · `libdeflate.so.0` | MIT（表示） | [libdeflate0](https://archive.ubuntu.com/ubuntu/pool/main/libd/libdeflate/libdeflate0_1.23-2ubuntu1_amd64.deb) |
| P/G | libffi · `libffi.so.8` | MIT/X11 系、対象ファイル別（表示） | [libffi8](https://archive.ubuntu.com/ubuntu/pool/main/libf/libffi/libffi8_3.5.2-4_amd64.deb) |
| G | libice · `libICE.so.6` | X11/MIT系、複数権利者（表示） | [libice6](https://archive.ubuntu.com/ubuntu/pool/main/libi/libice/libice6_1.1.1-1build1_amd64.deb) |
| G | libidn · `libidn.so.12` | ライブラリ LGPL-3+ 又は GPL-2+（条件） | [libidn12](https://archive.ubuntu.com/ubuntu/pool/main/libi/libidn/libidn12_1.43-2ubuntu0.26.04.1_amd64.deb) |
| G | libidn2 · `libidn2.so.0` | ライブラリ LGPL-3+ 又は GPL-2+（条件） | [libidn2-0](https://archive.ubuntu.com/ubuntu/pool/main/libi/libidn2/libidn2-0_2.3.8-4build1_amd64.deb) |
| G | libjpeg-turbo · `libjpeg.so.8` | IJG・BSD・zlib、帰属表示など個別条件（表示） | [libjpeg-turbo8](https://archive.ubuntu.com/ubuntu/pool/main/libj/libjpeg-turbo/libjpeg-turbo8_2.1.5-4ubuntu4_amd64.deb) |
| G | libpaper · `libpaper.so.2` | この配布物は非 relocatable ビルドで MIT（表示） | [libpaper2](https://archive.ubuntu.com/ubuntu/pool/main/libp/libpaper/libpaper2_2.2.5-0.3maysync1_amd64.deb) |
| P/G | libpng1.6 · `libpng16.so.16` | libpng 独自の許諾ほか（表示） | [libpng16-16t64](https://archive.ubuntu.com/ubuntu/pool/main/libp/libpng1.6/libpng16-16t64_1.6.57-1ubuntu0.1_amd64.deb) |
| P | libselinux · `libselinux.so.1` | ライブラリ本体は public domain、同梱物別条件（表示） | [libselinux1](https://archive.ubuntu.com/ubuntu/pool/main/libs/libselinux/libselinux1_3.9-4build1_amd64.deb) |
| G | libsm · `libSM.so.6` | X11/MIT系（表示） | [libsm6](https://archive.ubuntu.com/ubuntu/pool/main/libs/libsm/libsm6_1.2.6-1build1_amd64.deb) |
| G | libtasn1-6 · `libtasn1.so.6` | ライブラリ LGPL-2.1+（条件） | [libtasn1-6](https://archive.ubuntu.com/ubuntu/pool/main/libt/libtasn1-6/libtasn1-6_4.21.0-2_amd64.deb) |
| P | libthai · `libthai.so.0` | LGPL-2.1+（条件） | [libthai0](https://archive.ubuntu.com/ubuntu/pool/main/libt/libthai/libthai0_0.1.30-1_amd64.deb) |
| G | libunistring · `libunistring.so.5` | ライブラリ LGPL-3+ 等（条件） | [libunistring5](https://archive.ubuntu.com/ubuntu/pool/main/libu/libunistring/libunistring5_1.3-2build1_amd64.deb) |
| G | libwebp · `libsharpyuv.so.0`, `libwebp.so.7` | BSD-3-Clause 等、特許の条件も添付（表示） | [libsharpyuv0](https://archive.ubuntu.com/ubuntu/pool/main/libw/libwebp/libsharpyuv0_1.5.0-0.1build1_amd64.deb) |
| P/G | libx11 · `libX11.so.6` | MIT/X11ほかファイル別（表示） | [libx11-6](https://archive.ubuntu.com/ubuntu/pool/main/libx/libx11/libx11-6_1.8.13-1ubuntu0.1_amd64.deb) |
| P/G | libxau · `libXau.so.6` | X11系（表示） | [libxau6](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxau/libxau6_1.0.11-1build2_amd64.deb) |
| P/G | libxcb · `libxcb-render.so.0`, `libxcb-shm.so.0`, `libxcb.so.1` | MIT/X11系（表示） | [libxcb-render0](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxcb/libxcb-render0_1.17.0-2ubuntu1_amd64.deb) |
| P/G | libxdmcp · `libXdmcp.so.6` | OpenGroup-MIT（表示） | [libxdmcp6](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxdmcp/libxdmcp6_1.1.5-2_amd64.deb) |
| P | libxext · `libXext.so.6` | X11/MIT系（表示） | [libxext6](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxext/libxext6_1.3.4-1build3_amd64.deb) |
| P | libxrender · `libXrender.so.1` | X11/MIT系（表示） | [libxrender1](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxrender/libxrender1_0.9.12-1ubuntu0.26.04.1_amd64.deb) |
| G | libxt · `libXt.so.6` | X11/MIT系（表示） | [libxt6t64](https://archive.ubuntu.com/ubuntu/pool/main/libx/libxt/libxt6t64_1.2.1-1.3build1_amd64.deb) |
| G/S | libzstd · `libzstd.so.1`, `libzstd.so.1.5.7` | BSD-3-Clause 又は GPL-2、前者を選択可（表示） | [libzstd1](https://archive.ubuntu.com/ubuntu/pool/main/libz/libzstd/libzstd1_1.5.7+dfsg-3_amd64.deb) |
| G | nettle · `libhogweed.so.6`, `libnettle.so.8` | LGPL-3+ 又は GPL-2+ 等（条件） | [libhogweed6t64](https://archive.ubuntu.com/ubuntu/pool/main/n/nettle/libhogweed6t64_3.10.2-1_amd64.deb) |
| G | openjpeg2 · `libopenjp2.so.7` | BSD-2-Clause 等（表示） | [libopenjp2-7](https://archive.ubuntu.com/ubuntu/pool/main/o/openjpeg2/libopenjp2-7_2.5.4-1ubuntu0.1_amd64.deb) |
| S | openssl · `libcrypto.so.3`, `libssl.so.3` | Apache-2.0、同梱コード別条件（表示） | [libssl3t64](https://archive.ubuntu.com/ubuntu/pool/main/o/openssl/libssl3t64_3.5.5-1ubuntu3.8_amd64.deb) |
| G | p11-kit · `libp11-kit.so.0` | BSD-3-Clause 等（表示） | [libp11-kit0](https://archive.ubuntu.com/ubuntu/pool/main/p/p11-kit/libp11-kit0_0.26.2-2_amd64.deb) |
| P | pango1.0 · `libpango-1.0.so.0`, `libpangocairo-1.0.so.0`, `libpangoft2-1.0.so.0` | LGPL-2+ と LGPL-2.1+、ファイル別（条件） | [libpango-1.0-0](https://archive.ubuntu.com/ubuntu/pool/main/p/pango1.0/libpango-1.0-0_1.57.0-1_amd64.deb) |
| P | pcre2 · `libpcre2-8.so.0` | BSD 系（バイナリライブラリの例外等あり）（表示） | [libpcre2-8-0](https://archive.ubuntu.com/ubuntu/pool/main/p/pcre2/libpcre2-8-0_10.46-1ubuntu0.1_amd64.deb) |
| P | pixman · `libpixman-1.so.0` | MIT/Expat 系（表示） | [libpixman-1-0](https://archive.ubuntu.com/ubuntu/pool/main/p/pixman/libpixman-1-0_0.46.4-1_amd64.deb) |
| S | python3.14 · `_asyncio`, `_bz2`, `_decimal`, `_hashlib`, `_hmac`, `_interpreters`, `_lzma`, `_queue`, `_sqlite3`, `_ssl`, `_uuid`, `_zoneinfo`, `_zstd`（cp314 x86_64 Linux拡張） | PSF-2.0＋同梱物別許諾（表示） | [libpython3.14-minimal](https://archive.ubuntu.com/ubuntu/pool/main/p/python3.14/libpython3.14-minimal_3.14.4-1ubuntu0.2_amd64.deb) |
| S | sqlite3 · `libsqlite3.so.0.8.6` | SQLite 本体は public domain（表示） | [libsqlite3-0](https://archive.ubuntu.com/ubuntu/pool/main/s/sqlite3/libsqlite3-0_3.46.1-9ubuntu0.5_amd64.deb) |
| G | systemd · `libsystemd.so.0` | libsystemd は LGPL-2.1+ 等（条件） | [libsystemd0](https://archive.ubuntu.com/ubuntu/pool/main/s/systemd/libsystemd0_259.9-0ubuntu0.1_amd64.deb) |
| G | tiff · `libtiff.so.6` | libtiff の permissive 許諾（Hylafax 等）（表示） | [libtiff6](https://archive.ubuntu.com/ubuntu/pool/main/t/tiff/libtiff6_4.7.0-3ubuntu5.2_amd64.deb) |
| P/G/S | util-linux · `libblkid.so.1`, `libmount.so.1`, `libuuid.so.1`, `libuuid.so.1.3.0` | libmount・blkid は LGPL-2.1+ 系、uuid は BSD-3-Clause。ファイル別（条件） | [libblkid1](https://archive.ubuntu.com/ubuntu/pool/main/u/util-linux/libblkid1_2.41.3-3ubuntu2.4_amd64.deb) |
| G/S | xz-utils · `liblzma.so.5`, `liblzma.so.5.8.3` | liblzma の 0BSD 等、ファイル別（表示） | [liblzma5](https://archive.ubuntu.com/ubuntu/pool/main/x/xz-utils/liblzma5_5.8.3-1ubuntu0.1_amd64.deb) |
| P/G/S | zlib · `libz.so.1`, `libz.so.1.3.1` | Zlib（表示） | [zlib1g](https://archive.ubuntu.com/ubuntu/pool/main/z/zlib/zlib1g_1.3.dfsg+really1.3.1-1ubuntu3.2_amd64.deb) |

</details>
