# XLSX コンバーターの課題記録

## CONV-16　板橋区の就労証明書

2026-12-10 に確認した `field/itabashi_employment.xlsx` の再現結果。元ファイルの SHA-256 は `6c49d8e65622a1fb422236d985c8a31b2e2ba4ccbe7da4b133e7a6ad244afc18`。この2件は後続バッチで扱う。[配布元と取得方法](../corpus/README.md#conv-16-の公開7件の出典)

### プルダウンの年が再計算されない

「プルダウンリスト」シートの C2、D3、E3、F13 はいずれも `YEAR(TODAY())` で、原票の数値キャッシュは2026。検算では外側の `YEAR` が `unsupported` となる。この4セルに直接・間接に依存する215セルも `unevaluated_reference` となる。例えば C3 は `C2+1`（キャッシュ2027）、F2 は `F3+1`（同2037）。219セルすべてで式と元のキャッシュは保存され、再計算値との照合はできない。レポートには未評価219件、そのうち要確認215件と出る。

### 拡張形式の入力規則20件に警告が出ない

「標準的な様式」の `xl/worksheets/sheet1.xml` に通常の `dataValidation` が4件、`extLst` 内の `x14:dataValidation` が20件ある。レポートに出る `data_validation` 警告・手直し候補は通常形式の4件だけ。例えば `T34:U34 T45:U45` の選択肢は原票の `xm:sqref` と `x14:formula1/xm:f` で「プルダウンリスト」の `$I$2:$I$31` を参照するが、この位置は候補に出ない。この20件は入力規則で、上の219件はセル数式である。

### 再現手順

リポジトリ直下で次を実行する。出力先には新規ディレクトリを指定する。

```sh
python3 corpus/prepare.py target/conv16-replay/inputs
cargo build --locked -p office-convert --bin xlsx2report
target/debug/xlsx2report target/conv16-replay/inputs/field/itabashi_employment.xlsx target/conv16-replay/employment-report
```

`employment-report/files/0001/checks.json` の `cells` にセルごとの式・キャッシュ・未評価理由が、`warnings` に入力規則の警告と位置がある。元 XML は入力ブックを ZIP として開いて確認できる。
