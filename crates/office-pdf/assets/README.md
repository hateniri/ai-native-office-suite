# 請求書 PDF の同梱資産

| 配布物 | 固定した版とファイル | SHA-256 | 許諾原本 |
| --- | --- | --- | --- |
| Noto Sans JP Regular | Sans2.004、`Sans/SubsetOTF/JP/NotoSansJP-Regular.otf` | `dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073` | [SIL Open Font License 1.1](OFL-1.1.txt) |
| sRGB v4 | krilla 0.8.2 の `icc/sRGB-v4.icc`、480バイト | `c56e1685d888f5edb92fe07f2750f387f8fe8e91b32ff8fb0b56bfbbb9458353` | [CC0 1.0 Universal](CC0-1.0.txt) |
| krilla | 0.8.2、コミット `3ffdf0588cf98050aad6edba51ca70162e1fb5b5` | Cargo.lock に配布 crate のチェックサムを記載 | [MIT](krilla-LICENSE-MIT.txt) または [Apache 2.0](krilla-LICENSE-APACHE.txt)、[NOTICE](krilla-NOTICE.md) |

字体は © 2014–2021 Adobe、版 2.004 です。配布 OTF をそのまま同梱し、PDF には使った字形を埋め込みます。[字体の原本](https://github.com/notofonts/noto-cjk/blob/523d033d6cb47f4a80c58a35753646f5c3608a78/Sans/SubsetOTF/JP/NotoSansJP-Regular.otf)・[字体の許諾原本](https://github.com/notofonts/noto-cjk/blob/523d033d6cb47f4a80c58a35753646f5c3608a78/LICENSE)

ICC は Compact ICC Profiles 由来です。krilla 0.8.2 は PDF の版から RGB 出力インテントを選ぶため、請求書 API は渡された ICC を固定原本と全バイト照合して PDF 1.7 を指定します。保存版の試験で出力インテントが参照するストリームを展開し、同じ原本と照合します。[ICC の出典と許諾](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5/crates/krilla/icc)・[krilla の配布元](https://github.com/LaurenzV/krilla/tree/3ffdf0588cf98050aad6edba51ca70162e1fb5b5)
