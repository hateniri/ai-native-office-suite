# PDF 用字体の配布サイズと Git 履歴（2026-12-07）

**監督側への推奨案は、MCP と PDF CLI を一緒に配る構成で、固定した5本の OTF をインストール先に1組だけ収め、両方から読むこと。** 文字集合と書体の選択を維持して、展開時に重複する 88,159,492 B（84.08 MiB）を削減できる見込みがある。この案は PDF ごとの動的サブセットと原本の通常 Git 管理を維持する。現行の GUI 単体には重複がなく、描画実行体が1本だけの構成でも共有による純削減は0 B。署名・配布前に、同じ配布物にどの実行体を入れるかを監督側が判断するための提案である。[第63バッチ判定の留意2](REVIEW_BATCH63.md)・[D-001 / D-024 / D-026](DECISIONS.md)

## 実行ファイルに入っている字体

測定対象は指示書コミット `032bb1919a216e7872c7ce3547ea9d77060006c7`。Ubuntu 26.04.1 LTS、x86_64-unknown-linux-gnu、Rust/Cargo 1.100.0、ロックファイルどおりの release ビルドを使用した。GUI は既定の `gui` と `custom-protocol` を有効にした。追加の strip は行っておらず、ELF のサイズはビルドパスやツールチェーンにも依存する。以下の B は論理バイト数、1 MiB は 1,048,576 B。ファイルサイズは `stat`、埋め込み数は実行ファイル内で OTF **全体**と一致するバイト列の出現回数で測った。ライブラリ、テスト実行体、ビルドキャッシュは出荷本数に含めていない。

| 同梱 OTF | 用途 | 原本 B | Git の実 pack 内 B |
|---|---|---:|---:|
| NotoSansJP-Regular.otf | 請求書・ゴシック標準で収録済みの文字列 | 4,533,028 | 1,108,495 |
| NotoSansCJKjp-Regular.otf | ゴシック標準の補完 | 16,467,736 | 13,634,930 |
| NotoSansCJKjp-Bold.otf | ゴシック太字 | 17,032,620 | 14,217,847 |
| NotoSerifCJKjp-Regular.otf | 明朝標準 | 24,573,864 | 20,065,289 |
| NotoSerifCJKjp-Bold.otf | 明朝太字 | 25,552,244 | 21,162,163 |
| **合計** | 第63バッチ追加の4本は 83,626,464 B | **88,159,492** | **70,188,724** |

Sans は上流の 2.004、Serif は 2.003。5本の SHA-256 を固定値と照合した。請求書の JP 版は上流が日本向けに切り出した別ファイルで、通常文書でもゴシック標準の入力文字列を収録していればそちらを使う。CJK 版への置換は請求書の字幅・折返しや PDF の再現性を別途照合する変更になる。[資産台帳と各 SHA-256](../crates/office-pdf/assets/README.md)・[書体選択](../crates/office-pdf/src/typography.rs)・[請求書の描画経路](../crates/office-pdf/src/renderer.rs)

| release 成果物 | ファイル B | OTF 原本の出現 | 内訳の字体 B |
|---|---:|---|---:|
| office-mcp | 110,104,056 | 5本が各1回 | 88,159,492 |
| office-pdf | 101,566,928 | 5本が各1回 | 88,159,492 |
| office-inspect | 8,468,872 | 0本 | 0 |
| office-web | 11,522,680 | 0本 | 0 |
| office-desktop | 22,835,368 | 0本 | 0 |
| **全5本** | **254,497,904** | **2組** | **176,318,984** |

`office-core` はライブラリ。MCP と PDF CLI の両方を入れると、合計 211,670,984 B のうち、1組分の 88,159,492 B が同一内容の2個目に当たる。GUI は `office-web` に依存し、現行のバンドル設定には PDF の sidecar も字体リソースもない。[ワークスペース](../Cargo.toml)・[GUI の依存](../crates/office-desktop/Cargo.toml)・[Tauri 設定](../crates/office-desktop/tauri.conf.json)

## Tauri で配る場合

Tauri CLI 2.13.0 で署名なしの Linux amd64 Debian パッケージを3通り作った。1行目は現行設定。残りは D-026 の配布内容を比較するため、同じ GUI に既存 release を sidecar として追加した測定用構成である。両方に同じ製品ライセンス、字体の著作権表示と OFL、krilla と ICC の許諾ファイルを入れた。展開時の欄は deb 内の通常ファイル長の合計で、アイコン・desktop エントリー・同梱 GStreamer プラグイン等を含む。[Tauri の外部バイナリ](https://v2.tauri.app/develop/sidecar/)・[Debian バンドル](https://v2.tauri.app/distribute/debian/)

| 同梱する実行体 | ELF 入力合計 B | deb 展開時 B | 配布する .deb B | 字体の組数 |
|---|---:|---:|---:|---:|
| GUI のみ（現行） | 22,835,368 | 23,030,681 | 7,142,950 | 0 |
| GUI＋MCP＋inspect | 141,408,296 | 141,639,958 | 91,073,962 | 1 |
| GUI＋MCP＋inspect＋PDF CLI | 242,975,224 | 243,206,886 | 169,023,390 | 2 |

PDF CLI の追加でダウンロードは 77,949,428 B 増えた。4実行体をそのまま提供し字体だけを1組にした場合、ELF と共有原本を合わせた素のデータ量の目安は 154,815,732 B。deb の依存欄は GTK 3 と WebKitGTK 4.1 を指定しており、これらを初めて導入する容量は別にかかる。macOS の DMG、Windows の MSI/NSIS、Linux の AppImage は収録物や圧縮が異なる。署名済みインストーラーと自動更新差分のサイズも、各配布対象での実測が残る。[Tauri の配布形式](https://v2.tauri.app/distribute/)・[AppImage の依存同梱](https://v2.tauri.app/distribute/appimage/)

現行 GUI の deb に入った通常ファイルは実行体、GStreamer プラグイン、アイコン、desktop エントリーの4点で、独立したライセンス本文は見当たらなかった。D-001 の正式配布では、受取人に Apache-2.0 の写しを渡す方法も確認する必要がある。字体を含む2構成では同梱した許諾ファイルを展開一覧で確認した。[Apache-2.0 第4条](https://www.apache.org/licenses/LICENSE-2.0)

同じ2本の CLI のまま字体を共有した試算も行った。元の ELF を MCP → PDF の順に連結すると 211,670,984 B、gzip レベル6で 157,977,807 B。両 ELF から5本の完全一致区間をメモリ上で除き、末尾に同じ OTF をファイル名順に1組加えると 123,511,492 B、同じ gzip で 85,004,691 B だった。差は展開時 88,159,492 B、gzip では 72,973,116 B。後者は圧縮条件をそろえたデータ列の実測で、共有ローダー、リンク時の配置、インストーラーの形式・圧縮方式によって配布時の削減量は変わる。

削減の前提は、両 CLI の `include_bytes!` を共通資源の読込に替えること。現行の両バイナリに `bundle.resources` で原本を追加するだけなら、字体は3組、264,478,476 B に増える。[現行の請求書用資産](../crates/office-pdf/src/renderer.rs)・[CJK 4書体の埋め込み箇所](../crates/office-pdf/src/typography.rs)

## Git 履歴と clone

指示書のハッシュを HTTPS で指定し、タグを除いた main の到達可能履歴を新しいディレクトリに clone した。全履歴から見つかった字体は表の5つの blob だけだった。JP 版は `fe712c3`、ほか4本は `79e6911` で加わり、この時点まで異なる版の追加はない。全履歴 pack 72,722,962 B のうち字体は 70,188,724 B（96.52%）。同じ版を参照するコミットが増えても blob は1個である。JP 版は CJK Regular に対するデルタで格納されており、原本サイズは `git cat-file -s`、pack 内占有は `git verify-pack -v` の第4欄を使った。[Git の pack 検証](https://git-scm.com/docs/git-verify-pack)

| 新規 clone の条件 | 受信後の .pack 合計 B | .git 内の通常ファイル合計 B | 経過秒 |
|---|---:|---:|---:|
| 全履歴、checkout 前 | 72,722,962 | 72,828,872 | 7.88 |
| 深さ1、checkout 前 | 71,729,122 | 71,770,753 | 11.25 |
| 全履歴・blob 取得を遅延、checkout 前 | 164,209 | 236,394 | 4.83 |
| 全履歴・同じ遅延設定、通常の初回 checkout 込み | 71,889,926 | 72,044,053 | 63.55 |

同じ HEAD の追跡ファイルは展開時 93,127,204 B、そのうち字体が 88,159,492 B。深さ1でも現行の全5本が必要になる。blob の遅延は文書・履歴だけを調べる段階で効き、全 checkout で 71,725,717 B の pack が加わった。pack はプロトコルのヘッダーなどを除いた受信オブジェクト量。時間は各条件1回の参考値で、ネットワーク・サーバー再圧縮・並行負荷を含む。通常ファイル合計とファイルシステムの割当量には差があり、全履歴の新規 .git の `du -s -B1` は 58,985,984 B。既設の古い .git は論理 101,885,536 B、本バッチの作業クローンは指示書 push 後に 72,873,894 B だった。[Git の浅い clone と partial clone](https://git-scm.com/docs/git-clone)

Git LFS 3.7.1 の隔離リポジトリで同じ5本を `clean` に通すと、pointer は 132 B が1本、133 B が4本で計 **664 B**。ローカル LFS ストアに入った実体は **88,159,492 B**、`smudge` で戻した5本の SHA-256 はすべて一致した。通常のビルドには実体が要り、初回取得を省く利用者だけが pointer のまま作業できる。完全 checkout ではキャッシュと作業ファイルの両方に容量を見込む。先端だけ LFS に移しても既存の Git blob は履歴から到達可能で、全履歴 clone の既存負担は残る。過去も移すと判定記録を含むコミット ID が変わる。LFS サーバーの転送・保存枠、CI での取得と検証、オフラインビルド用の事前キャッシュが加わる。現時点の配布 ELF の削減は **0 B**。[Git LFS の pointer と checkout](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-git-large-file-storage)・[履歴移行の動作](https://github.com/git-lfs/git-lfs/blob/main/docs/man/git-lfs-migrate.adoc)・[GitHub の LFS 課金単位](https://docs.github.com/en/billing/concepts/product-billing/git-lfs)

## PDF ごとのサブセットと配布前のサブセット

krilla 0.8.2 は shaping 後の glyph ID を集めて PDF に埋め込む。現行 release から既存の3形式を `--archive` で出力した。Poppler の `pdffonts` では計7行がすべて埋め込み・サブセット・Unicode 対応（`emb/sub/uni = yes`）。表のストリーム長はページ間で同じ PDF オブジェクトを1回だけ数えた圧縮後の値である。[krilla の CID 字体生成](https://github.com/LaurenzV/krilla/blob/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/src/text/cid.rs)

| 保存版の入力 | ページ | PDF 全体 B | 字体ストリーム数 | 字体ストリーム合計 B | veraPDF 1.30.4 / 2b |
|---|---:|---:|---:|---:|---|
| invoice.jsheet | 2 | 17,602 | 1 | 7,935 | 適合 |
| weekly-report.jmd | 1 | 39,344 | 4 | 26,110 | 適合 |
| proposal.jslide | 2 | 15,968 | 2 | 6,014 | 適合 |

対照の通常版請求書は 11,638 B、同じ検証器で不適合だった。PDF/A-2b では描画する字形が埋め込みフォントに実在することや字幅の整合などが問われる。文書単位のサブセットでこの条件は満たせる。反対に、固定集合から削った字形を後段の PDF サブセットで復元することはできない。現行は必要な字形が無ければ描画をエラーにする。将来資産を分離する時も、同じ5原本の版・ハッシュを検証し、不足時のエラー、本文抽出、字幅・改ページ、保存版・確定版の適合を確認するのが前提となる。[veraPDF の PDF/A-2 規則 6.2.11](https://github.com/veraPDF/veraPDF-validation-profiles/wiki/PDFA-Parts-2-and-3-rules)・[字形の検査](../crates/office-pdf/src/typography.rs)

事前サブセットは、JIS X 0208 の割当済み 6,879 文字（Python の `iso2022_jp` で94×94の区点を復号）、印字可能 ASCII 95文字、半角句読点・カナ U+FF61–FF9F の63文字の和集合で試した。計7,037符号位置のうち U+2252 は当初から5本の既定 cmap に無く、各書体で残るのは7,036。fontTools 4.60.1 にレイアウト機能の閉包を取らせ、name レコードを保持してメモリ上に保存し、再度読み込んで数えた。cmap 件数は単独の Unicode 符号位置であり、合字・縦用字形等を含む総 glyph 数とは異なる。[fontTools 公式のサブセット仕様](https://fonttools.readthedocs.io/en/stable/subset/)

| 書体 | 元の cmap 件数 | 残った件数 | 失った件数 | サブセット B |
|---|---:|---:|---:|---:|
| Sans JP Regular | 16,732 | 7,036 | 9,696 | 2,106,216 |
| Sans CJK JP Regular | 44,810 | 7,036 | 37,774 | 4,290,312 |
| Sans CJK JP Bold | 44,810 | 7,036 | 37,774 | 4,421,812 |
| Serif CJK JP Regular | 44,777 | 7,036 | 37,741 | 6,008,912 |
| Serif CJK JP Bold | 44,777 | 7,036 | 37,741 | 6,231,356 |
| **5本合計** | | | | **23,058,608** |

原本1組と比べた削減は 65,100,884 B（73.8%）。5本とも元の cmap にあった「髙」「𠮷」「﨑」がすべて落ちる。format 14 の異体字シーケンス（基底文字とセレクターの組）は各書体 14,787 組から0組になった。元の Sans CJK Regular は JP Regular の既定 cmap を包含し、さらに 28,078 符号位置を持つが、収録範囲だけでは字形・メトリクスの同一性は保証できない。定型の請求書・試料文書だけで集合を決めると、利用者が入力する氏名や地名を保つ根拠がさらに乏しくなる。

## 配布許諾と方式の比較

D-001 に基づく製品コードは Apache-2.0、字体の再配布には SIL OFL 1.1 が適用される。Sans2.004 のリポジトリ直下と Serif2.003 の Serif ディレクトリの許諾本文は、手元の `OFL-1.1.txt` と全バイト一致した。OTF の name ID 0 には Sans が © 2014–2021 Adobe、Serif が © 2017–2024 Adobe と記録されている。配布パッケージには読み取れる著作権表示と OFL 本文を添える。字体単体での販売には制限があり、再配布用の改変字体にも OFL を継承し、予約名が指定されていれば書面の許可または改名が必要になる。PDF 内の埋め込みは OFL FAQ 1.11–1.13 の扱いで、生成文書のライセンスは利用者が選べる。[Apache-2.0 原文](https://www.apache.org/licenses/LICENSE-2.0)・[Sans の固定版許諾](https://github.com/notofonts/noto-cjk/blob/523d033d6cb47f4a80c58a35753646f5c3608a78/LICENSE)・[Serif の固定版許諾](https://github.com/notofonts/noto-cjk/blob/9b0f1436e455d902de067a2501422e5dc71ad16b/Serif/LICENSE)・[OFL 条件](https://openfontlicense.org/open-font-license-official-text/)・[OFL FAQ](https://openfontlicense.org/ofl-faq/)

| 方式 | 効果が出る場所 | 許諾・オフライン・純 Rust 描画 | PDF/A・文字範囲・保守と判断材料 |
|---|---|---|---|
| 全5原本を各実行体に内蔵（現状） | 単体 CLI は外部の字体ファイルを探さずに描画できる。MCP＋PDF CLI では字体が計 176,318,984 B | 原本の OFL 表示を同梱。実行時の取得・OS 字体は不要 | 現行範囲・字幅を維持。更新は再ビルド。描画実行体が1本なら最少の変更で済む |
| 出力時に使った字形だけ動的に埋め込む（稼働中） | 今回の PDF 内の字体は 6,014–26,110 B。実行体への追加の削減は0 B | PDF 埋め込みの許諾を利用。krilla 内で完結 | 3形式で 2b 適合を確認。入力には全原本が必要で、配布物の重複は解消しない |
| JIS X 0208 等で事前サブセット | 固定した5ファイル自体を小さくできる | 改変版の OFL・表示・予約名を確認。オフライン生成可能で、fontTools はビルド側だけの Python 依存 | 使用字形が揃う文書は 2b になり得る。氏名・異体字・多言語の収録が減る。集合、ツール版、書体ごとの shaping の再検証が必要 |
| 配布物内で5原本を共有 | 両 CLI がある場合に1組分。実行体単独では純削減0 B | Tauri resources に原本と表示を置き、Rust からローカル読込。実行時のネット接続・システムフォントは不要 | 同じバイトと書体選択を使える。OS 別の資源探索、単体 CLI の同梱方法、版ずれ・欠損時の検出、更新時の一括入替が追加作業 |
| 原本を Git LFS へ移す | Git 側に pointer。配布物と PDF に入る字体の内容・容量は同じ | 原本の OFL は継続。Rust 製品に依存は増えず、ビルド前に LFS 実体が必要 | 実体が同じなら文字・2b への影響はない。現時点では履歴書換えの負担と、オフラインで旧版を再構築する運用が大きい |

共有案の採否を左右するのは、独立した PDF CLI を MCP と同じインストーラーで提供する必要性である。両方を提供する場合は、GUI が Tauri の `BaseDirectory::Resource` から解決した資源ディレクトリを sidecar に渡す構成が考えられる。単体 CLI にはインストール先からの相対位置に同じ5原本とライセンスを添え、両経路で同じ内容ハッシュを使う。OS 字体への暗黙の代替を避けることで、同じ入力をオフラインで再描画できる。監督側が方式を採択した後の実装・独立判定に引き継ぐ。[Tauri の同梱資源と Resource ディレクトリ](https://v2.tauri.app/develop/resources/)・[再測定手順と回帰記録](../WORKLOG.md#第68バッチの再測定手順)
