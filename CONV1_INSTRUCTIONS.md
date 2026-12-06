# CONV-1 指示書　.xlsx → LayoutIR パーサー（Rust）

## 起点
- 対象リポジトリ: hateniri/ai-native-office-suite、作業場所は専用ワークツリー `~/projects/ai-native-office-suite-converter`、ブランチ `converter/conv-1`（起点コミット 6d05295 = 帳場本体第59バッチ指示の記録時点）
- 本指示書を単独でコミットして push し、リモート一致を確認してから実装に入ること
- 正本: FORMAT_SPEC.md v0.1、DECISIONS.md D-025〜D-029、本指示書と同時に置く突き合わせメモ（docs は増やさず、本書末尾の「実測済みの前提」を正とする）

## 実測済みの前提（ZEN が 2026-12-06 に dev-01 で実測）
- クレート構成: office-core / office-inspect / office-pdf / office-mcp / office-web の5つ。xlsx 読み取りは未実装（grep で xlsx 処理コードなし）
- .jsheet の実モデルは office-core `model/sheets.rs`: SheetFile{format, format_version, id, meta, sheets, named_ranges, themes, extra}。フィールド名は `format_version`（値は Version 型で常に現行 "1.0" を直列化）。LayoutSheet{grid{columns, rows, page}, cells[ref, value, style, format, extra], merges/borders = RangeStyle{range, preset, extra}, print}
- 計算エンジン: office-core `operations/formula.rs` の Evaluator（layout_cell / table_cell / computed_rows）。CONV-1 では使わない（CONV-2 で使う）
- Meta には source: Option<Extra> がある（変換の来歴はここへ。CONV-2 で使用）
- office-core は zip クレート 4（deflate）を使用済み。XML パーサー専用クレートは未導入

## 作業内容
1. 新クレート `crates/office-convert` を作り、ワークスペースの members に追加する
   - 依存は最小限に: serde / serde_json / zip（office-core と同じ版・機能）。XML は D-025（自前実装の貫徹）に従い、クレート内に最小の XML イベントリーダーを自前実装する。新しい外部クレートを足す場合は理由を WORKLOG に記録すること
   - office-core への依存は CONV-1 では持たない（LayoutIR は変換専用の中間表現として独立させる。CONV-2 で office-core のモデルへ変換する）
2. LayoutIR の定義（serde で JSON 直列化可能にし、デバッグと照合に使う）
   - Workbook: シート列（名前、表示状態）、ページ設定の既定、warnings
   - Sheet: 名前、寸法（最大行・列）、列幅（列番号→幅、既定幅も）、行高（行番号→高さ）、結合セル範囲列、ページ設定（用紙サイズ・向き・余白・fitToPage）、セル列
   - Cell: A1参照、値（文字列/数値/真偽/エラー文字列/空 の区別）、数式文字列（あれば）、数式セルのキャッシュ値、数値書式文字列、スタイル要約（フォント名・サイズ・太字・斜体、塗り、罫線=辺ごとの線種、配置=横位置・折り返し）
   - A1参照と範囲の表記は FORMAT_SPEC の layout シートと揃える
3. .xlsx パーサー（ZIP+XML の読み取り）
   - 読むパート: [Content_Types].xml、_rels/.rels、xl/workbook.xml（シート名と r:id、シートの表示状態）、xl/_rels/workbook.xml.rels（シートの実ファイル解決）、xl/sharedStrings.xml、xl/styles.xml（numFmts、fonts、fills、borders、cellXfs）、各シート XML（dimension、cols、mergeCells、sheetData の行とセル（t 属性、s 属性、f 要素、v 要素、is 要素）、pageSetup、pageMargins、sheetProperties/pageSetUpPr の fitToPage、印刷範囲 Print_Area（definedNames）、rowBreaks/colBreaks、非表示の行・列）
   - XML リーダーの必須仕様（週次レビュー 2026-12-06 の照合で確定）: ストリーミング読み（DOM 全展開をしない）、名前空間は接頭辞ではなく URI で解決する（Strict OOXML の URI も受ける）、xml:space="preserve" の保持、sharedStrings のリッチテキスト（複数の r/t）の連結（ただし rPh のふりがなは本文に混ぜず除外する）、数値文字参照のデコード、_x000D_ 等のエスケープ制御文字の復元。DTD と外部エンティティはセキュリティのため即エラーで拒否する。UTF-8 以外のエンコーディング宣言は warnings に記録してエラーにする
   - セルの読み取りの必須仕様（同照合で確定）: c 要素と row 要素の r 属性は省略されることがあるため、欠けた場合は位置を数えて補う。セル型 t= は s / str / inlineStr / b / e / d の全てに対応する。パートのパスは固定文字列で書かず [Content_Types].xml と _rels をたどって解決する（絶対パスと相対パスの両対応）。列全体に書式が設定されたファイルでは dimension が全域になるため、走査はセルの実体基準にする。calcChain は信用しない
   - 図形・画像（drawings）: 再現対象外として warnings に記録するだけでなく、埋め込み画像のバイト列のハッシュとアンカー位置（配置セル範囲）は IR に抽出する（角印・社判の画像が日本の帳票で必須のため。描画対応は後段。週次レビュー Claude 指摘 A5-3）
   - セル値の型付け: shared string、inline string、数値、真偽、エラー、日付は「数値＋日付系の数値書式」として IR に書式文字列を併記する（日付への変換確定はしない）
   - 数式は文字列をそのまま保持し、キャッシュ値（v 要素）を別フィールドに保持する。共有数式（t="shared"）は主セルの式から従属セルの式を復元する（相対参照のシフトを含む）。復元は文字列置換では行わず、最小の数式トークナイザーで参照トークンだけをシフトすること（文字列リテラル内の "A1"、シート名、LOG10 等の関数名を誤って書き換えない。週次レビュー 2026-12-06 の照合で確定）。_xlfn. 接頭辞つきの関数（XLOOKUP 等）は未知関数として式を保持し warnings に記録する。配列数式は式を保持して warnings に記録
4. 未対応要素は異常終了せず warnings に記録する
   - vbaProject.bin の存在（マクロ）、drawing パート（浮動図形・画像）、ピボットテーブル、条件付き書式、データ検証、外部リンク、未知のパート
   - 壊れた ZIP、XML として読めないパート、存在しないシート参照はエラーとして返す（パニック禁止）
5. CLI バイナリ `xlsx2ir` を作る: 引数の .xlsx を読み、LayoutIR を JSON で標準出力へ出す。終了コードは成功0、読み取りエラーは0以外
6. テストデータを同梱する（配置済み）: `crates/office-convert/tests/fixtures/` の自作サンプル6種
   - 通常版（数式のみ）と cached/ 版（LibreOffice 再計算でキャッシュ値を埋めたもの）、manifest.json（数式セルの期待値）、structure_manifest.json（セル数・数式数・結合数などの構造カウント。「欠落0件」の照合はこちらと突き合わせる）、make_samples.py（再生成用）
   - 6種目として Excel 方眼紙様式（列幅2.2の32列＋多数の結合＋和暦書式の交付申請書）を追加済み。warnings は自由文ではなく、コード・元ファイルの位置・重大度を持つ構造化した形で出すこと（CONV-5 のレポートと集計で使うため）
   - 決定性: 同じ入力からはバイト単位で同じ IR JSON と同じ順序の warnings が出ることをテストする（走査順の揺れ禁止）
   - 阪南コーポレーションの実帳票は使わない（受け取りは本人の判断待ち。自作サンプルで先行する決定済み）

## 受け入れ条件
- サンプル6種（cached/ 版）すべてで、セル値・結合範囲・数式文字列・列幅に欠落0件であることをテストで機械照合する（期待値は fixtures 内の通常版を独立に読んだ結果および manifest.json と突き合わせる）
- 数式セルのキャッシュ値が manifest.json の期待値22件すべてと一致する
- VBA を含む入力、図形を含む入力でも異常終了せず warnings に記録される（テスト用ファイルはテスト側で最小合成する）
- 壊れた ZIP・空ファイル・シート0件の入力でパニックせずエラーになる。あわせて異常系として、エラー値セル（#N/A、#DIV/0!、#REF!）、非表示シート・非表示行列、パスワード保護された（OLE2 暗号化の）ファイル、展開サイズが上限を超える ZIP（展開上限を定数で持ち、超過はエラー）をテストする。巨大シート（5万行規模の合成ファイル）でもメモリが際限なく増えないこと（ストリーミング読みの確認）
- 結合セルの罫線は、左上セルだけでなく従属セルに分散した辺も IR に残ること（結合範囲の右端・下端の罫線が消えないこと）をテストで確認する
- ワークスペース全体の既存テストが従来どおり全件成功（回帰なし）。fmt 出力0、Clippy 警告0
- 結果を WORKLOG.md（クレート内ではなくリポジトリ直下の既存運用に合わせる。無ければ crates/office-convert/WORKLOG.md を作る）に自己検証つきで記録し、コミットして push、ls-remote と HEAD の一致と作業ツリーのクリーンを確認する。独立判定（D-013）は監督側が別途行うので先取りしない

## やらないこと
- .jsheet への変換（CONV-2）、意味推論（CONV-3）、PDF 入力（CONV-4）、UI（CONV-5）
- .jsheet 形式・office-core モデルの変更。必要になった論点は WORKLOG に「論点」として記録して止める（勝手に決めない）
- 帳場本体ライン（第59バッチ進行中）の作業ツリー `~/projects/ai-native-office-suite` には触らない。作業は本ワークツリー内のみ
