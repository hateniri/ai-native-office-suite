# 帳場コンバーター検証コーパス

2026-12-06（UTC）の33入力。自作6様式の通常版・再計算版が12件、小樽市の既存様式が3件、CONV-5 で取得した公開様式が18件ある。同じブックの記入例・リスト・非表示シートもブックに含めて数えた。1件は旧 Excel 形式（BIFF）の実物で、拡張子と中身を保って失敗の集計に含める。全入力の元バイトの SHA-256、同梱場所、取得 URL は [inputs.tsv](inputs.tsv) にある。

## 自作12件

作成・収録日は全件2026-12-06。配布主体は本プロジェクト。通常版は自作の生成プログラムから作成し、同じ6冊を LibreOffice で再計算して cached 版を作成した。取得元はこのリポジトリの `c64edd0` で、公開様式の取得件数には含めない。[生成プログラム](../crates/office-convert/tests/fixtures/make_samples.py)

| 帳票 | 通常版（`original/`） | 再計算版（`cached/`） |
| --- | --- | --- |
| 作業日報 | [sample_daily_report.xlsx](../crates/office-convert/tests/fixtures/sample_daily_report.xlsx) | [sample_daily_report.xlsx](../crates/office-convert/tests/fixtures/cached/sample_daily_report.xlsx) |
| 見積書 | [sample_estimate.xlsx](../crates/office-convert/tests/fixtures/sample_estimate.xlsx) | [sample_estimate.xlsx](../crates/office-convert/tests/fixtures/cached/sample_estimate.xlsx) |
| 交付申請書（方眼紙） | [sample_grid_form.xlsx](../crates/office-convert/tests/fixtures/sample_grid_form.xlsx) | [sample_grid_form.xlsx](../crates/office-convert/tests/fixtures/cached/sample_grid_form.xlsx) |
| 点検表 | [sample_inspection.xlsx](../crates/office-convert/tests/fixtures/sample_inspection.xlsx) | [sample_inspection.xlsx](../crates/office-convert/tests/fixtures/cached/sample_inspection.xlsx) |
| 請求書 | [sample_invoice.xlsx](../crates/office-convert/tests/fixtures/sample_invoice.xlsx) | [sample_invoice.xlsx](../crates/office-convert/tests/fixtures/cached/sample_invoice.xlsx) |
| 発注書 | [sample_purchase_order.xlsx](../crates/office-convert/tests/fixtures/sample_purchase_order.xlsx) | [sample_purchase_order.xlsx](../crates/office-convert/tests/fixtures/cached/sample_purchase_order.xlsx) |

## 公開21件の出典

取得日は全件2026-12-06（UTC）。小樽市の3件は `c49486f` で収録した版を公式サイトから再取得し、同梱ファイルとのバイト一致を確認した。入力名はレポートの相対パスに一致する。原本リンクは取得時の配布ページに掲載されていたもの。

| 入力 | 帳票 | 配布主体・配布ページ | 取得元ファイル | 保管 |
| --- | --- | --- | --- | --- |
| `public/otaru_invoice_construction_invoice.xlsx` | 工事請求書 | [小樽市会計課][otaru] | [excel2new.xlsx](https://www.city.otaru.lg.jp/docs/2021031600029/file_contents/excel2new.xlsx) | 既存 fixture |
| `public/otaru_invoice_goods_invoice.xlsx` | 物品請求書 | [小樽市会計課][otaru] | [excel1new.xlsx](https://www.city.otaru.lg.jp/docs/2021031600029/file_contents/excel1new.xlsx) | 既存 fixture |
| `public/otaru_invoice_services_invoice.xlsx` | 業務委託等請求書 | [小樽市会計課][otaru] | [excel3.xlsx](https://www.city.otaru.lg.jp/docs/2021031600029/file_contents/excel3.xlsx) | 既存 fixture |
| `field/nta_clients.xlsx` | 関与先名簿（初葉） | [国税庁 東京国税局][nta_tokyo] | [kanyo.xlsx](https://www.nta.go.jp/about/organization/tokyo/topics/kanyo_jugyoin/kanyo.xlsx) | 検証のみ |
| `field/nta_tobacco_approval.xlsx` | たばこ税未納税移出先承認申請書 | [国税庁][nta_tobacco] | [VIX708.xlsx](https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/tabako/annai/xls/VIX708.xlsx) | 検証のみ |
| `field/nta_tobacco_goods.xlsx` | たばこ税未納税移入物品等の概況書 | [国税庁][nta_tobacco_start] | [VIX221.xlsx](https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/tabako/annai/xls/VIX221.xlsx) | 検証のみ |
| `field/nta_tobacco_business.xlsx` | たばこ税営業等開始・休止・廃止申告書 | [国税庁][nta_tobacco_start] | [VIX707.xlsx](https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/tabako/annai/xls/VIX707.xlsx) | 検証のみ |
| `field/nta_importer.xlsx` | 石油石炭税承認輸入者承認申請書 | [国税庁][nta_petroleum] | [VIX271.xlsx](https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/sekiyusekitan/annai/xls/VIX271.xlsx) | 検証のみ |
| `field/nta_asphalt_refund.xlsx` | 石油アスファルト等明細書及び還付金額計算書 | [国税庁][nta_asphalt] | [0026007-052_32.xlsx](https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/sekiyusekitan/annai/xls/0026007-052_32.xlsx) | 検証のみ |
| `field/mlit_civil_reissue.xlsx` | 土木施工管理技術検定合格証明書・再交付申請書 | [国土交通省 北海道開発局][mlit_civil] | [k5m5qg0000008wve.xlsx](https://www.hkd.mlit.go.jp/ky/jg/gijyutu/ud49g70000004bxn-att/k5m5qg0000008wve.xlsx) | 検証のみ |
| `field/mlit_civil_amendment.xlsx` | 土木施工管理技術検定合格証明書・書換申請書 | [国土交通省 北海道開発局][mlit_civil] | [k5m5qg0000008ww6.xlsx](https://www.hkd.mlit.go.jp/ky/jg/gijyutu/ud49g70000004bxn-att/k5m5qg0000008ww6.xlsx) | 検証のみ |
| `field/mlit_closure.xlsx` | 宅地建物取引業・廃業等届出書 | [国土交通省 北海道開発局][mlit_realestate] | [k5m5qg0000003h6d.xlsx](https://www.hkd.mlit.go.jp/ky/jg/kensan/u23dsn00000014xk-att/k5m5qg0000003h6d.xlsx) | 検証のみ |
| `field/mlit_deposit.xlsx` | 宅地建物取引業・営業保証金供託済届出書 | [国土交通省 北海道開発局][mlit_realestate] | [k5m5qg0000003h6g.xlsx](https://www.hkd.mlit.go.jp/ky/jg/kensan/u23dsn00000014xk-att/k5m5qg0000003h6g.xlsx) | 検証のみ |
| `field/mlit_bond_notice.xlsx` | 営業保証金取戻し公告済届出書 | [国土交通省 北海道開発局][mlit_realestate] | [k5m5qg0000003h6m.xlsx](https://www.hkd.mlit.go.jp/ky/jg/kensan/u23dsn00000014xk-att/k5m5qg0000003h6m.xlsx) | 原本同梱 |
| `field/mlit_freight_safety.xlsx` | 貨物軽自動車運送事業安全管理者届出書 | [国土交通省 北海道運輸局札幌運輸支局][mlit_sapporo] | [000346456.xlsx](https://wwwtb.mlit.go.jp/hokkaido/content/000346456.xlsx) | 検証のみ |
| `field/mlit_wheel_survey.xlsx` | 車輪脱落事故等調査票 | [国土交通省 北海道運輸局札幌運輸支局][mlit_sapporo] | [000338878.xlsx](https://wwwtb.mlit.go.jp/hokkaido/content/000338878.xlsx) | 検証のみ |
| `field/mlit_taxi_check.xlsx` | 自主点検表（個人タクシー） | [国土交通省 北海道運輸局札幌運輸支局][mlit_sapporo] | [R07_tenkenhyou2.xlsx](https://wwwtb.mlit.go.jp/hokkaido/sapporo/download/pdf/anzensoutenken/R07_tenkenhyou2.xlsx) | 検証のみ |
| `field/yawatahama_construction.xlsx` | 工事請求書（上下水道事業用） | [八幡浜市総務企画部財政課][yawatahama] | [seikyusyo-kouji.xlsx](https://www.city.yawatahama.ehime.jp/doc/2023083000031/file_contents/seikyusyo-kouji.xlsx) | 検証のみ |
| `field/yawatahama_advance.xlsx` | 工事請負代金一部前払請求書 | [八幡浜市総務企画部財政課][yawatahama] | [seikyusyo_2.xlsx](https://www.city.yawatahama.ehime.jp/doc/2023083000031/file_contents/seikyusyo_2.xlsx) | 検証のみ |
| `field/tokorozawa_goods.xlsx` | 委託・物品用請求書 | [所沢市上下水道局経営課][tokorozawa] | [4.itakubuppin_seikyuusyo.xlsx](https://www.city.tokorozawa.saitama.jp/shiseijoho/jigyo/miz_nyusatukeiyaku/jogesuidokeiyaku/jougesui_seikyuu.files/4.itakubuppin_seikyuusyo.xlsx) | 検証のみ |
| `field/tokorozawa_advance.xls` | 工事・修繕用前金払請求書 | [所沢市上下水道局経営課][tokorozawa] | [2-1.maebarai_seikyuu.xls](https://www.city.tokorozawa.saitama.jp/shiseijoho/jigyo/miz_nyusatukeiyaku/jogesuidokeiyaku/jougesui_seikyuu.files/2-1.maebarai_seikyuu.xls) | 検証のみ |

[otaru]: https://www.city.otaru.lg.jp/docs/2021031600029/
[nta_tokyo]: https://www.nta.go.jp/about/organization/tokyo/topics/kanyo_jugyoin/index.htm
[nta_tobacco]: https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/tabako/annai/23120060.htm
[nta_tobacco_start]: https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/tabako/annai/23120054.htm
[nta_petroleum]: https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/sekiyusekitan/annai/23120173.htm
[nta_asphalt]: https://www.nta.go.jp/taxes/tetsuzuki/shinsei/annai/sekiyusekitan/annai/23120141.htm
[mlit_civil]: https://www.hkd.mlit.go.jp/ky/jg/gijyutu/ud49g70000004bxn.html
[mlit_realestate]: https://www.hkd.mlit.go.jp/ky/jg/kensan/u23dsn00000014xk.html
[mlit_sapporo]: https://wwwtb.mlit.go.jp/hokkaido/sapporo/download/index.htm
[yawatahama]: https://www.city.yawatahama.ehime.jp/doc/2023083000031/
[tokorozawa]: https://www.city.tokorozawa.saitama.jp/shiseijoho/jigyo/miz_nyusatukeiyaku/jogesuidokeiyaku/jougesui_seikyuu.html

### 収録の判断

- 国土交通省北海道開発局の「営業保証金取戻し公告済届出書」は、第三者の画像等を含まない空欄の届出様式。公共データ利用規約第1.0版に基づき上表に出典を記し、配布時のバイトのまま `tests/fixtures/field/` に収録した。このファイルには配布元の利用条件が適用される。[北海道開発局の利用条件](https://www.hkd.mlit.go.jp/ky/ki/kouhou/ud49g7000000omnw.html)
- そのほかの新規17件は検証時に公式配布元から取得する。国の様式には画像・埋め込み部品・記入例を含むものがあり、自治体の掲載物には複製条件がある。入力・中間成果物・全体レポートは作業用 `target/` に保管し、リポジトリには取得情報と測定結果を収録した。[国税庁](https://www.nta.go.jp/chuijiko/copy.htm)・[北海道運輸局](https://wwwtb.mlit.go.jp/hokkaido/menseki/index.html)・[八幡浜市](https://www.city.yawatahama.ehime.jp/doc/2014110400030/)・[所沢市](https://www.city.tokorozawa.saitama.jp/aboutweb/copyrightpolicy.html)
- 小樽市3件は CONV-2 の受入試験から引き継いだ同梱原本を参照する。今回の追加・複製配布は0件。[小樽市の利用条件](https://www.city.otaru.lg.jp/docs/2020110800022/)

## 再検証

リポジトリ直下から実行する。最初のコマンドは同梱分をコピーし、検証専用分をネットワークから取得する。全件のハッシュが一致してから入力フォルダを公開する。配布元が様式を差し替えた場合は異なる版を数えないよう、入力名と不一致を表示して終了する。

```sh
python3 corpus/prepare.py target/conv9-replay/inputs
cargo build --locked -p office-convert --bin xlsx2report -p office-inspect --bin office-inspect
python3 -B crates/office-convert/tests/report.py target/debug/xlsx2report corpus target/conv9-replay
```

`report/report.html` が閲覧用、`report/report.json` と `report/files/` が集計と再照合用。最後のコマンドは原票の数式キャッシュと罫線をセル単位で照合し、`office-inspect` で各帳票の再保存時のハッシュを確認する。別プロセスで生成した `repeat/` とも全バイトを比較する。CONV-9 では316式を評価し、原票にキャッシュがある294式が一致した。自作通常版の22式はキャッシュ欠落を確認し、計算値を標本の期待値と照合する。手直し候補は666件で、罫線は小樽市の物品請求書の斜線18辺。

CONV-5 の測定は修正前が `332220d`（9,511件）、修正後が `215f972`（9,490件）。各コミットの手順と入力台帳で再現できる。帳票別の測定値、制約、両版の `report.json` の SHA-256 は [CONV-5 の作業記録](../WORKLOG.md#conv-5) にある。
