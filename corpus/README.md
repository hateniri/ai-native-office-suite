# 帳場コンバーター検証コーパス

2026-12-10（日本時間）時点の固定入力は40冊。自作6様式の通常版・再計算版が12冊、公式配布様式が28冊（小樽市3冊、CONV-5 で18冊、CONV-16 で7冊）ある。記入例・リスト・非表示シートを含むブックも1冊と数える。旧 Excel 形式（BIFF）の実物1冊は拡張子と中身を保って失敗の集計に含める。原本を同梱する入力は16冊、検証時に取得する入力は24冊。全入力の SHA-256、同梱場所、取得 URL は [inputs.tsv](inputs.tsv) にある。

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

## CONV-5 までの公開21件の出典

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

## CONV-16 の公開7件の出典

取得日は全件2026-12-10（日本時間）。いずれも記入用の XLSX で、配布ページに掲載された Excel 版をそのまま取得した。次の入力名は `field/` からの相対名。直接取得する URL と SHA-256 は [inputs.tsv](inputs.tsv)、40冊の帳票別の区分・手直し候補・数式件数は [全体レポートの実測表](conv16-results.tsv) にある。

| 入力名 | 帳票名 | 配布主体 |
| --- | --- | --- |
| `itabashi_employment.xlsx` | 就労証明書 | 板橋区 子ども家庭部保育サービス課 |
| `itabashi_income.xlsx` | 収入申告書 | 板橋区 子ども家庭部保育サービス課 |
| `setouchi_accounts.xlsx` | 市民活動応援補助金・収支決算書（様式第12号） | 瀬戸内市 成長戦略部地域振興推進課 |
| `setouchi_budget.xlsx` | 市民活動応援補助金・収支予算書（様式第6号） | 瀬戸内市 成長戦略部地域振興推進課 |
| `setouchi_evaluation.xlsx` | 市民活動応援補助金・自己評価シート | 瀬戸内市 成長戦略部地域振興推進課 |
| `toyooka_water_application.xlsx` | 給水装置工事申込書 | 豊岡市 上下水道部水道課 |
| `toyooka_water_inspection.xlsx` | 自社検査チェックシート | 豊岡市 上下水道部水道課 |

| 配布主体 | 配布ページ | 利用条件の掲載ページ |
| --- | --- | --- |
| 板橋区 | 申込み手続きに必要な書類一覧（令和9年度） `https://www.city.itabashi.tokyo.jp/kosodate/azukeru/ninka/1064903/1065165.html` | このサイトについて `https://www.city.itabashi.tokyo.jp/kusei/kouhou/about/index.html` |
| 瀬戸内市 | 瀬戸内市市民活動応援補助金（市民活動団体）様式 `https://www.city.setouchi.lg.jp/soshiki/90/3242.html` | リンク・著作権・免責事項 `https://www.city.setouchi.lg.jp/site/userguide/106531.html` |
| 豊岡市 | [給水装置工事関係様式](https://www.city.toyooka.lg.jp/shinseisho/jogesuido/1004098.html) | [リンク・著作権](https://www.city.toyooka.lg.jp/about/1004154.html) |

## 収録の判断

- 板橋区・豊岡市は法令で認められた場合を除く無断複製・転用を、瀬戸内市は掲載物の無断転載・複製を制限している。CONV-16 の7冊は検証時だけ公式 URL から取得し、原本と変換物は作業用の `target/` に置く。リポジトリには来歴・ハッシュ・測定結果を収録する。
- 国土交通省北海道開発局の「営業保証金取戻し公告済届出書」は、第三者の画像等を含まない空欄の届出様式。公共データ利用規約第1.0版に基づき上表に出典を記し、配布時のバイトのまま `tests/fixtures/field/` に収録した。このファイルには配布元の利用条件が適用される。[北海道開発局の利用条件](https://www.hkd.mlit.go.jp/ky/ki/kouhou/ud49g7000000omnw.html)
- CONV-5 で追加した残り17件は検証時に公式配布元から取得する。国の様式には画像・埋め込み部品・記入例を含むものがあり、自治体の掲載物には複製条件がある。入力・中間成果物・全体レポートは作業用 `target/` に保管し、リポジトリには取得情報と測定結果を収録した。[国税庁](https://www.nta.go.jp/chuijiko/copy.htm)・[北海道運輸局](https://wwwtb.mlit.go.jp/hokkaido/menseki/index.html)・[八幡浜市](https://www.city.yawatahama.ehime.jp/doc/2014110400030/)・[所沢市](https://www.city.tokorozawa.saitama.jp/aboutweb/copyrightpolicy.html)
- 小樽市3件は CONV-2 の受入試験から引き継いだ同梱原本を参照する。今回の追加・複製配布は0件。[小樽市の利用条件](https://www.city.otaru.lg.jp/docs/2020110800022/)

## 再検証

リポジトリ直下から実行する。最初のコマンドは同梱分をコピーし、検証専用分をネットワークから取得する。全件のハッシュが一致してから入力フォルダを公開する。配布元が様式を差し替えた場合は異なる版を数えないよう、入力名と不一致を表示して終了する。

CONV-16 実施時は国税庁の既存6件が HTTP 503 を返したため、この6件には前回取得した同じ SHA-256 の配布原本を使った。新規7件は全件、初回と再構築時の公式ダウンロードがバイト一致した。[取得内訳と照合記録](../WORKLOG.md#conv-16)

```sh
python3 corpus/prepare.py target/conv16-replay/inputs
cargo build --locked -p office-convert --bin xlsx2report -p office-inspect --bin office-inspect
python3 -B crates/office-convert/tests/report.py target/debug/xlsx2report corpus target/conv16-replay
```

`report/report.html` が閲覧用、`report/report.json` と `report/files/` が集計と再照合用。最後のコマンドは全40冊の区分と集計を照合し、変換に成功した39冊の再保存時のハッシュを `office-inspect` で確認する。別プロセスで生成した `repeat/` とも全バイトを比較する。CONV-10～14 の差分台帳・原票の数式キャッシュと罫線の従来値・候補の照合には、CONV-10 台帳の入力名で特定した33冊を使う。各バッチの次節以降の手順には、40冊の準備済み入力フォルダをそのまま指定できる。

CONV-9 では316式を評価し、原票にキャッシュがある294式が一致した。自作通常版の22式はキャッシュ欠落を確認し、計算値を標本の期待値と照合する。手直し候補は666件で、罫線は小樽市の物品請求書の斜線18辺。

CONV-5 の測定は修正前が `332220d`（9,511件）、修正後が `215f972`（9,490件）。各コミットの手順と入力台帳で再現できる。帳票別の測定値、制約、両版の `report.json` の SHA-256 は [CONV-5 の作業記録](../WORKLOG.md#conv-5) にある。

## CONV-10 の XML 差分テスト

[差分台帳（TSV）](conv10-differences.tsv) は CONV-10 時点の入力台帳順に33行。32件の XLSX について、公開関数 `read_xlsx` が返す LayoutIR と、テスト専用の quick-xml が ZIP 内のリレーションシップをたどって読んだ結果を比較する。比較項目はシート名・順序・表示状態、空の書式付きセルを含むセル集合、値の型と内容、共有数式を展開した後の式本文、キャッシュの有無と型付き値。スタイルは各セルの罫線（辺・線種・斜線の向き）を対象とする。フォント、塗り、配置、数値書式は今回の台帳の対象外とした。

`match` は全比較項目の一致を表す。`field/tokorozawa_advance.xls` の `unsupported_biff` は OLE ヘッダー、自前側の OLE2 非対応エラー、oracle 側の ZIP 読み取りエラーを確認した結果で、セル数の欄は `-` になる。差分や読込失敗があれば、各行の `differences` に場所・項目・両側の値またはエラー理由を JSON 配列で記録し、試験は失敗する。

全件の再実行はリポジトリ直下で行う。準備済みの入力があれば、2行目の `CONV10_INPUTS` にそのディレクトリを指定できる。各入力の SHA-256 は毎回検証する。

```sh
python3 corpus/prepare.py target/conv10-replay/inputs
CONV10_INPUTS=target/conv10-replay/inputs CONV10_LEDGER=target/conv10-replay/checked.tsv \
  cargo test --locked -p office-convert --test differential
```

`CONV10_LEDGER` は実測台帳の出力先で、省略できる。全件実行では実測台帳を収録済みの台帳とバイト比較する。`CONV10_INPUTS` を省略した通常の `cargo test` でも、同梱の16冊と Strict OOXML の合成入力が走る。

### 合成入力の裁定台帳

コーパス外の `strict.xlsx` の「控」シートで、修正前に生じた差分は次の4セル。いずれも自前側の欠陥で、修正後の両読取結果は右欄に一致した。表中の `\r` は実際の復帰文字（U+000D）を表す。

| セル | 元 XML の条件 | 修正前の LayoutIR | 裁定した値・罫線 |
| --- | --- | --- | --- |
| A2 | 共有文字列の別々の `t` に `_x00` と `0D_` | `\r` | 文字列 `_x000D_` |
| B2 | インライン文字列に同じ2ラン。続く1個の `t` 内ではエスケープを CDATA で分割 | `\r\r` | 文字列 `_x000D_` に復帰文字1個が続く |
| A3 | 行に `s="1" customFormat="0"`。A列に独自の書式 | 行の左 medium・上 thin | 列の右 double |
| A4 | 行に `s="1"`。行の `customFormat` は省略 | 行の左 medium・上 thin | 列の右 double |

文字列のエスケープの単位は個々の `t` 要素。CONV-1 の制御文字復元を各要素内で完結させてから表示本文を連結する。[SpreadsheetML の t](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.text?view=openxml-3.0.1)・[ST_Xstring の規則](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/d34ae755-c53f-4a44-a363-c6dd3ee018a4)

行の書式 `s` は `customFormat` が真のときに適用する。同じ試験の A5 で有効な行書式を、B5 で明示的なセル書式を優先することも確認する。[SpreadsheetML の row 属性](https://c-rex.net/samples/ooxml/e1/Part4/OOXML_P4_DOCX_row_topic_ID0EIKD5.html)

## CONV-11 の XML 差分テスト

固定33入力に続けて、テスト時に生成する `synthetic/strict.xlsx` と `synthetic/layout.xlsx` の実測を収録した。TSV の各行は1入力で、`*_diffs` は従来項目と追加5要素それぞれの差分件数、`differences` はシート・番地または項目と両側の値を含む JSON 配列。`unsupported_biff` の1行は、両側で旧形式の拒否を確認し、比較対象の欄を `-` とした。[CONV-11 差分台帳](conv11-differences.tsv)

| 要素 | 照合する値 | 件数の読み方 |
| --- | --- | --- |
| 結合セル | 正規化した A1 範囲の集合 | 欠落・余分な範囲を1件ずつ数える |
| 列幅・行高 | 基準列幅、既定列幅・行高、列ごとの幅と行ごとの高さ | 列区間は展開する。明示した寸法は値が0でも数え、既定値は各シートで有無も照合する |
| 非表示の行・列 | 非表示列・行、行の既定の非表示状態、その場合の表示例外 | `hidden_columns`、`hidden_rows`、`visible_rows` はシート別の位置の件数 |
| 印刷設定 | シートに属する印刷範囲、行・列それぞれの改ページ ID | 順序を含むリストをシート・項目ごとに照合する。件数欄は各リストの要素数 |
| 数値書式 | 基底・セルの XF と行・列の適用関係を解決した表示書式文字列 | 空の書式付きセルも含む全物理セルを照合する。`non_general_formats` は `General` 以外のセル数 |

数値書式は XML に明示された `formatCode` を優先し、組み込み ID はテスト用の表から解決する。日本語ロケールの和暦、XML 文字参照と `_xHHHH_` を含むユーザー定義書式、ISO 日付セルに付ける表示書式も比較する。[組み込み書式の定義](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.spreadsheet.numberingformat?view=openxml-3.0.1)

```sh
python3 corpus/prepare.py target/conv11-replay/inputs
CONV11_INPUTS=target/conv11-replay/inputs CONV11_LEDGER=target/conv11-replay/checked.tsv \
  cargo test --locked -p office-convert --test differential
```

準備済みの入力フォルダも指定できる。テストは33入力の SHA-256 を照合し、CONV-10・CONV-11 両台帳を再計算して収録値と比較する。入力フォルダの指定を省略すると、同梱16入力と合成2入力を収録行と照合する。`CONV10_INPUTS` と `CONV10_LEDGER` でも従来の手順を再現できる。

### CONV-11 の裁定記録

固定33入力の差分は修正前後とも0件。合成入力では `layout.xlsx` の `O'Brien,!表` シートの `print_areas` に1件あった。非表示の B・C 列をまたぐ結合 `A3:C3` と、列全体、動的な範囲、行全体を同じシートの印刷範囲に指定した。元 XML の第3項目は次の1式である。

```text
OFFSET('O''Brien,!表'!$A$3,0,0,2,IF("a,b!"="a,b!",3,1))
```

旧版は関数引数や文字列内のカンマでも分割し、途中の `!` より前をシート名として捨てた。第3項目が9片になり、印刷範囲全体が12項目になった。CONV-1 の印刷範囲保持の仕様に従い、自前側の欠陥と裁定した。複数の印刷領域は外側のカンマで分け、範囲を返す `OFFSET` は引数を含む式全文で1項目とする。修正後の順序は `A3:C3`、`$F:$G`、上の式、`$9:$10`。この4項目と、別シート「控」の `B2:D4` を固定期待値でも照合する。[回帰試験](../crates/office-convert/tests/differential.rs)・[Excel の複数印刷範囲](https://support.microsoft.com/ja-jp/excel/set-or-clear-a-print-area-on-a-worksheet)・[OFFSET の戻り値](https://support.microsoft.com/ja-jp/excel/functions/offset-function)

自前欠陥1件を修正し、自前仕様を優先した裁定0件、要裁定0件。修正後の全35行で残差は0件。

## CONV-12 の XML 差分テスト

固定33入力と合成5入力を同じバイト列から LayoutIR と quick-xml で別々に読み、1入力1行で記録した。比較する値の表現には LayoutIR の公開型を使い、XML の解釈、書式の選択、画像の参照解決、警告の導出はテスト側で独立に実装した。旧形式の所沢市の1冊は入力ハッシュと両側の拒否理由を照合した。残る固定32冊は40シート・76,451セル、合成5冊は8シート・44セル。各 `*_diffs` に要素別の差分件数、`differences` に位置と両側の値を収録する。[CONV-12 入力別台帳](conv12-differences.tsv)

| 要素 | 比較する単位と値 |
| --- | --- |
| フォント | 全物理セルのフォント名、サイズ、太字、斜体。セル・行・列の XF、基底 XF と適用フラグを解決する |
| 塗り | 全物理セルのパターンと前景・背景それぞれの色属性（RGB・テーマ・索引・自動色・濃淡）。グラデーションは IR が保持する種類を比較する |
| 配置 | 全物理セルの水平・垂直位置、折り返し、インデント。明示のインデント0と属性の省略も区別する |
| 画像アンカー | シートの描画順に、画像部品のパスと元バイトの SHA-256 をアンカーと組にして比較する。2セル形式は両端の A1 番地と各端のオフセット、1セル形式は開始番地・オフセットと幅・高さ、絶対形式は位置と幅・高さ。ネイティブ寸法の単位は EMU。1セル形式の終端や絶対形式のセル範囲は元 XML に指定がないため、座標から推定しない |
| warnings | 成功した読み取りの `Workbook.warnings` を、元の部品・番地とコードでまとめ、重大度・メッセージ・同一警告の出現回数を比較する。診断順の決定性は CLI 出力のバイト比較で確認する |

固定入力の画像5件はすべて `twoCellAnchor editAs="oneCell"` だった。現在の両端の番地とオフセットを照合した。行・列の編集時に画像がどう追随するかを示す `editAs` は LayoutIR の保存項目に含まれない。

書式の差分は1セル・1要素を1件、画像はシート内の1画像を1件、警告は位置とコードの組を1件と数える。`nonempty_fonts`、`nonempty_fills`、`nonempty_alignments` は各書式が IR の空の初期値と異なるセル数。`vertical_cells`、`indent_cells` は属性を保持するセル数で、両方を持つセルは各欄に入る。罫線の色と文字列内のラン単位の書式は CONV-12 の対象外。

合成の `appearance.xlsx` は行・列・個別セルの継承、無効な適用フラグ、パターン塗りの前景と背景、グラデーション2種を含む。B1 には値5と「0より大きいと赤く塗る」条件を設定した。CONV-1 に従い、通常の塗り（索引色13）と `conditional_formatting` 警告を固定期待値にした。`stamps.xlsx` では画像2種類を計4か所に置き、同じ角印の再利用と、画像を持たない図形を含めた。`warnings.xlsx` では未知のセル型・数値書式から読み取りを継続し、共有数式の従属セル、解決できない印刷範囲、未使用の描画部品、グラフシートと重複した入力規則の警告も照合する。[合成原票の生成](../crates/office-convert/tests/acceptance.py)・[固定期待値と差分検出の試験](../crates/office-convert/tests/differential/conv12.rs)

### CONV-12 の裁定記録

修正前の差分は配置だけで、固定29冊の73,847セルと合成1冊の4セル。旧 LayoutIR が省略していた垂直位置とインデントを、今回指定された照合対象として保持するよう修正した。全73,851件について入力・シート・セル番地と正しい属性値を記録した。表の `ranges` は同じ値になるセルを重複のない A1 範囲にまとめたもので、`-` は属性の省略を表す。[配置のセル別裁定台帳](conv12-alignment.tsv)

| 元 XML から追加で保持した属性 | 固定入力 | 合成入力 |
| --- | ---: | ---: |
| 垂直位置のみ | 72,490 | 1 |
| インデントのみ | 8 | 0 |
| 垂直位置・インデントの両方 | 1,349 | 3 |

たとえば `cached/sample_daily_report.xlsx` の「作業日報」B10 は垂直位置 `top`・インデント0。合成「表」A1 は基底 XF の `distributed`・2、B1 と列書式を継承した B2 は `top`・0、C1 は `center`・インデント省略。これらは CONV-1 の水平位置・折り返しに加わる情報であり、該当セルの値・数式・既存書式は修正前後でも照合した。修正後は全5要素で残差0件、要裁定0件。

```sh
python3 corpus/prepare.py target/conv12-replay/inputs
CONV12_INPUTS=target/conv12-replay/inputs CONV12_LEDGER=target/conv12-replay/checked.tsv \
  cargo test --locked -p office-convert --test differential
```

準備済みの33入力を `CONV12_INPUTS` に指定してもよい。ハッシュを検証し、CONV-10・11・12 の各台帳を再生成して収録行と比較する。`CONV12_INPUTS` を含む入力指定がない通常実行は同梱16入力＋合成5入力を照合する。旧版の `CONV10_INPUTS`、`CONV11_INPUTS` と各 `*_LEDGER` の出力形式も再現できる。

## CONV-13 のセル書式の往復照合

差分試験は `xlsx2jsheet` の出力を office-core で読み込み・再保存し、全バイトの一致を確認する。その JSON の `x-xlsx:cell_styles` の範囲を番地に展開し、元 XML を quick-xml で読み直したフォント・塗り・配置と比較する。CONV-10〜12 の台帳も同じコマンドで検証する。準備済みの33入力があれば2行目の `CONV13_INPUTS` にそのディレクトリを指定できる。

```sh
python3 corpus/prepare.py target/conv13-replay/inputs
CONV13_INPUTS=target/conv13-replay/inputs cargo test --locked -p office-convert --test differential
```

CONV-13 時点のレポートには、同じシートの同じ書式につき1件の `unmapped_cell_style` が載る。固定コーパスでは書式781件を含む手直し候補1,447件、区分はそのまま使える0冊・手直しすれば使える32冊・変換不可1冊となる。[保存規則と33入力の内訳](../WORKLOG.md#conv-13)

<a id="conv-14-formatting"></a>

## CONV-14 のフォント属性と列・行の既定書式

固定33入力と合成6入力を同じ quick-xml テストで照合する。属性の件数は、基底 XF とセル・行・列の優先順位を解決した物理セル単位。文字色は RGB・テーマ・索引・自動色と明暗補正を保持する。下線は `<u/>` を `single` として扱い、`none`、取り消し線の偽、字体分類・文字セットの0は明示した値として保持する。列と行はシート別に数える。[属性別・入力別の差分台帳](conv14-differences.tsv)

`.jsheet` の `x-xlsx:font_attributes` の各要素は追加属性の `font` と物理セルの `ranges` を持つ。各セルでは CONV-13 の `x-xlsx:cell_styles` と合わせてフォント全体を復元できる。各拡張の範囲から外れる物理セルには、その拡張の属性がない。`x-xlsx:column_styles` と `x-xlsx:row_styles` は両端を含む1始まりの `first` と `last`、解決した `style`・`number_format` を持つ。追加の配置指定と保護指定は、該当する区間に記録する。セルのない位置では明示した行書式、列書式の順に適用する。各候補の警告には対象位置と拡張配列の添字がある。[列・行の全区間と書式](conv14-defaults.tsv)・[入力別の候補数と既存候補の照合値](conv14-candidates.tsv)

次の手順で、CONV-10〜12 の元の台帳、CONV-13 の保存範囲、CONV-14 の両台帳と読み込み・再保存を照合できる。準備済みの原本があれば `CONV14_INPUTS` にそのディレクトリを指定する。入力指定を省略した実行では同梱16入力と合成6入力を使う。

```sh
python3 corpus/prepare.py target/conv14-replay/inputs
CONV14_INPUTS=target/conv14-replay/inputs \
CONV14_LEDGER=target/conv14-replay/differences.tsv \
CONV14_DEFAULTS_LEDGER=target/conv14-replay/defaults.tsv \
  cargo test --locked -p office-convert --test differential
cargo build --locked -p office-convert -p office-inspect
python3 -B crates/office-convert/tests/report.py target/debug/xlsx2report corpus target/conv14-replay
```

レポート試験は、固定33入力について旧候補を並び順も含めて照合する。台帳の `conv13_candidates_sha256` は CONV-13 の候補配列をキー名順、区切りの空白なし、日本語をエスケープしない UTF-8 JSON で表した SHA-256。追加の3コードは拡張・警告・候補の位置と件数を検証する。合成入力では各コードが単独で「手直しすれば使える」となる場合も確認する。[候補の照合試験](../crates/office-convert/tests/report.py)・[実測と裁定](../WORKLOG.md#conv-14)
