# PDF の同梱資産

| 配布物 | 固定した版とファイル | SHA-256 | 許諾原本 |
| --- | --- | --- | --- |
| Noto Sans JP Regular | Sans2.004、`Sans/SubsetOTF/JP/NotoSansJP-Regular.otf` | `dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| NotoSansCJKjp-Regular.otf | Sans2.004、`Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf` | `68a3fc98800b2a27b371f2fb79991daf3633bd89309d4ffaa6946fd587f375b5` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| NotoSansCJKjp-Bold.otf | Sans2.004、`Sans/OTF/Japanese/NotoSansCJKjp-Bold.otf` | `e53dcb0dcb2922e45d01aae1ebd2f382bb81d4229b18b6b883bd170678af1f76` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| NotoSerifCJKjp-Regular.otf | Serif2.003、`Serif/OTF/Japanese/NotoSerifCJKjp-Regular.otf` | `d9854c7a8ef170b5a7932558856fd64eb8de0b007cd823fed6f9f514ad2803d3` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| NotoSerifCJKjp-Bold.otf | Serif2.003、`Serif/OTF/Japanese/NotoSerifCJKjp-Bold.otf` | `861a2b2c0e24b23745c262be8c3fdef63f12628f0492fb120ee51aa55c503af8` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| sRGB v4 | krilla 0.8.2 の `icc/sRGB-v4.icc`、480バイト | `c56e1685d888f5edb92fe07f2750f387f8fe8e91b32ff8fb0b56bfbbb9458353` | [CC0 1.0 Universal](CC0-1.0.txt) |
| krilla | 0.8.2、コミット `3ffdf0588cf98050aad6edba51ca70162e1fb5b5` | Cargo.lock に配布 crate のチェックサムを記載 | [MIT](krilla-LICENSE-MIT.txt) または [Apache 2.0](krilla-LICENSE-APACHE.txt)、[NOTICE](krilla-NOTICE.md) |

請求書の Noto Sans JP Regular（© 2014–2021 Adobe）とゴシックの2字体は Sans2.004、明朝の2字体は Serif2.003 の原本です。配布 OTF を同梱し、PDF には使用した字形を埋め込みます。両版の許諾本文は同一です。[Sans2.004 原本](https://github.com/notofonts/noto-cjk/tree/523d033d6cb47f4a80c58a35753646f5c3608a78/Sans)・[Serif2.003 原本](https://github.com/notofonts/noto-cjk/tree/9b0f1436e455d902de067a2501422e5dc71ad16b/Serif)・[字体の許諾](OFL-1.1.txt)

ICC は Compact ICC Profiles 由来です。krilla 0.8.2 は PDF の版から RGB 出力インテントを選ぶため、PDF API は渡された ICC を固定原本と全バイト照合して PDF 1.7 を指定します。保存版の試験で出力インテントが参照するストリームを展開し、同じ原本と照合します。[ICC の出典と許諾](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/icc)・[krilla の配布元](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5)

実行ファイルと一緒に配置するときは、リポジトリのルートで `python3 tools/stage_fonts.py <実行ファイルのフォルダー>/fonts` を実行します。画面と PDF はこのディレクトリを共有します。Cargo で開発するときはこの資産ディレクトリ、Tauri ではアプリのリソース内の `fonts` を使います。
