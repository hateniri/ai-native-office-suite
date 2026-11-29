# 別紙1 ファイルフォーマット詳細定義 v0.1

対象: 日本向けAIネイティブオフィススイート
位置づけ: 要件定義書 第7章の詳細化。制作用AIは本別紙を正としてコアのデータ構造と読み書きを実装する。
未確定として残す点は各節末に「要確認」と明記する。それ以外は本別紙の決定で実装してよい。

---

## 0. 設計原則（再掲と具体化）

1. テキストが正本。人間がエディタで開いて読め、Gitで差分が取れ、AIがそのまま読み書きできる。
2. 意味構造が正本。見た目（フォントサイズ等）はスタイル参照に分離し、本文に直接書かない。
3. 決定的な直列化。同じ内容は常に同じバイト列になる（キー順、改行、空白を規定する）。差分ノイズとハッシュ不一致を防ぐため。
4. 未知の要素で壊れない。読み手は知らないフィールド・ブロックを捨てずに保持し、書き戻す（後述 1.6）。ただし旧版の永続サポートはしない（後述 1.5）。
5. 実行可能コードを含まない。ファイルはデータのみ。数式は専用構文（第4章）で、任意コード実行は禁止。

## 1. 共通規約

### 1.1 文字コードと改行
- 文字コード: UTF-8（BOMなし）
- 改行: LF（U+000A）のみ。読み手はCRLFも受理し、書き出し時にLFへ正規化する
- ファイル末尾: 必ず改行1つで終わる
- 正規化: Unicode NFC で保存する。読み手はNFCでない入力を警告し、書き出し時にNFC化する
- 禁止: 制御文字（タブを除く U+0000–U+0008, U+000B–U+001F）は本文に含めない

### 1.2 識別子（ID）
- 文書ID、ブロックID、列ID、スライドIDなど、すべての永続IDは ULID（26文字、Crockford Base32）とする
- 理由: 時系列でソートでき、UUIDより短く、衝突しにくく、URL・ファイル名に安全
- IDは一度付けたら内容を変えても変えない。コピーで複製された要素は新しいIDを振る
- 人間向けの参照はIDではなく「名前」（後述の名前付き参照）を使う

### 1.3 バージョニング
- すべてのファイルは形式名と形式バージョンを持つ
  - .jmd: フロントマターの `format: jmd` と `format_version: "1.0"`
  - .jsheet / .jslide: ルートの `format` と `format_version`
- バージョンは セマンティックバージョニング（major.minor）
  - minor 追加: 後方互換のある要素追加。旧読み手は未知要素保持（1.6）で読み続けられる
  - major 追加: 互換を切る変更
- サポート方針: 読み手は「現行major」と「直前major」の2世代だけを読む。書き出しは常に現行版のみ
  - 要件の「レガシーの永続サポートはしない」をここで具体化する。2世代を超えた旧ファイルは、変換ツール（プラグイン扱い）で現行版へ移行する
- 移行は一方向（旧→新）のみ。新→旧の書き出しはしない

### 1.4 メタデータ（全形式共通）
すべてのファイルは次のメタデータを持つ。項目名と意味を全形式で統一する。

| 項目 | 型 | 必須 | 意味 |
|---|---|---|---|
| id | ULID | 必須 | 文書の永続ID |
| title | string | 必須 | 題名 |
| description | string | 任意 | 自然言語の説明。AIが文書の目的を掴むための第一情報 |
| ai_notes | string | 任意 | AI向けの補足指示・前提（例: この文書は役員会向け、数値は確定値のみ使う） |
| created_at | RFC3339 | 必須 | 作成日時（タイムゾーン付き） |
| updated_at | RFC3339 | 必須 | 最終更新日時 |
| created_by | string | 任意 | 作成者ID（ユーザーIDまたはAIエージェントID） |
| updated_by | string | 任意 | 最終更新者ID |
| language | string | 必須 | 主言語。既定は `ja-JP` |
| tags | string[] | 任意 | 分類タグ |
| source | object | 任意 | 由来（変換元ファイル名、取り込み元など）。来歴を残すため |

- `description` と `ai_notes` は要件の「メタデータとして自然言語の説明を埋め込める」の実装。AIは文書操作の前に必ずこの2項目を読む前提でツールを設計する（別紙2で規定）
- 機微情報はメタデータに書かない。署名・承認の履歴はファイル本体ではなくワークフロー側の監査ログに持つ（第7章の確定PDF側で固定する）

### 1.5 スタイルの扱い（全形式共通）
- 本文は意味（見出しレベル、強調、列の型など）だけを持つ
- 見た目は「スタイル名」への参照で表す。実体はテーマ（文書内テーマ定義、または外部テーマファイルへの参照）
- フォント指定は抽象名のみ: `gothic`（ゴシック）、`mincho`（明朝）。具体フォントへの解決は表示・PDF生成側が行う（要件 第11章）
- 文書内に直接の数値指定（例: 14pt、#FF0000）を書くことは、例外として表の罫線とセル結合など構造に近いものだけに許す。それ以外はスタイル名を使う

### 1.6 未知要素の保持（ラウンドトリップ保証）
- 読み手は、自分が知らないフィールド、ブロック種別、スタイル属性を「未知要素」として保持する
- 編集対象でない未知要素は、書き戻し時に元の位置・元の内容で復元する
- 未知のブロック種別は、表示上はプレースホルダ（種別名と要約）として見せる。削除はユーザーの明示操作でのみ行う
- これにより、新しいプラグインが足した要素を古いコアが壊さない

### 1.7 拡張名前空間
- プラグインが足すフィールド・ブロックは、名前の先頭にプラグインIDを付ける: 例 `x-invoice:tax_category`、ブロック種別 `plugin.keiri.summary`
- コアの将来の項目名と衝突しないよう、コア側は `x-` 始まりとドット含みの種別名を予約し使わない

### 1.8 パッケージ方式（アセット同梱）
ファイルは2つの姿を取る。拡張子は同じで、先頭バイトで判別する。

1. 単体テキストファイル（アセットなし、または外部参照のみ）
   - .jmd はテキストそのもの、.jsheet / .jslide はJSONテキストそのもの
   - Git管理はこちらを推奨する
2. パッケージ（ZIP形式、アセット同梱時）
   - 先頭が ZIP のマジック（PK\x03\x04）ならパッケージとして開く
   - 内部構成:
     - `manifest.json`（必須）: 形式名、形式バージョン、主ファイル名、収録ファイル一覧と各SHA-256
     - 主ファイル: `document.jmd` / `sheet.jsheet` / `slides.jslide` のいずれか1つ
     - `assets/`（任意）: 画像などの実ファイル。ファイル名は `assets/<ULID>.<拡張子>` とし、本文からはこの相対パスで参照する
     - `meta/`（任意）: サムネイル等の派生物。本文の正本ではない
   - ZIP圧縮: 主ファイルとmanifestは無圧縮（stored）またはDeflate可。読み手は両対応。書き出しの既定は、主ファイル=stored（差分と検査のため）、アセット=stored（既に圧縮済み形式が多いため）
   - パッケージを開いて編集し、アセットが不要になれば単体テキストとして保存し直せる（その逆も可）。両者は等価な表現であり、コア内部では同一の文書モデルに読む

要確認: パッケージの拡張子を分けるか（例 .jmdz）は現時点では分けない。判別はマジックで行う。

---

## 2. 共通ブロックモデル

文書・スライド・帳票は、内部的には共通の「ブロック」列として表す。表計算だけは第4章の独自モデルを使うが、セル内のリッチテキストと帳票の構成要素はこのブロックモデルを再利用する。

### 2.1 ブロックの基本形（JSON表現、.jslide と帳票で使用）
```json
{
  "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6",
  "type": "paragraph",
  "attrs": { "style": "body" },
  "content": [ /* インライン要素 */ ]
}
```

- `type`: ブロック種別（2.3）
- `attrs`: ブロック属性（スタイル参照、配置など）
- `content`: インライン要素の列（テキストブロックの場合）
- ブロックは入れ子にできるものだけ `children`（ブロック列）を持つ（リスト、引用、表のセル等）

### 2.2 インライン要素
| 種別 | 表現 | 意味 |
|---|---|---|
| text | `{"t":"text","text":"本文","marks":["bold"]}` | 通常テキスト。marks は bold / italic / underline / strike / emphasis（傍点）/ code |
| ruby | `{"t":"ruby","base":"漢字","ruby":"かんじ"}` | ルビ |
| link | `{"t":"link","href":"https://…","content":[…]}` | リンク |
| image | `{"t":"image","src":"assets/….png","alt":"説明"}` | 行内画像 |
| ref | `{"t":"ref","target":"名前またはID","kind":"figure"}` | 図表・節への相互参照。番号は表示時に自動採番 |
| break | `{"t":"break"}` | 改行（段落内） |
| field | `{"t":"field","name":"total_amount"}` | 帳票などで他データ（シート計算結果等）を差し込む差込欄 |

### 2.3 ブロック種別（コア分）
- heading（attrs: level 1–6）
- paragraph
- list（attrs: ordered true/false、children は list_item）
- list_item（children はブロック列）
- quote（children はブロック列）
- table（第3章・第4章と共通の表モデルを使う。要約用途では簡易形も可）
- image（attrs: src, alt, caption）
- code（attrs: language。表示専用で実行しない）
- divider
- callout（attrs: kind = note / warning / decision など。議事録の決定事項などに使う）
- embed（attrs: source = 他ファイルのIDまたはパス、view = 表示形式。シートの一部を文書に埋め込む等）

### 2.4 .jmd との対応
.jmd（第3章）はこのブロックモデルのテキスト表現である。コアは .jmd をパースしてこのモデルにし、.jslide 等とはモデル層で共有する。モデルの正本はこの章であり、.jmd はその糖衣構文として定義する。

---

## 3. .jmd（文章）詳細

### 3.1 全体構造
```
---
<フロントマター（YAML）>
---
<本文（Markdown拡張）>
```

### 3.2 フロントマター
必須項目は 1.4 のメタデータに加え、文書固有の次を持つ。

```yaml
---
format: jmd
format_version: "1.0"
id: 01J9Z3K7Q8M2N4P6R8T0V2X4Y6
title: 週次報告書（2026年11月第4週）
description: 開発チームの週次報告。進捗、課題、翌週の予定を役員向けにまとめたもの。
ai_notes: 数値は確定値のみを書くこと。敬語は「です・ます」調で統一する。
language: ja-JP
writing_mode: horizontal   # horizontal = 横書き / vertical = 縦書き
page:
  size: A4
  orientation: portrait
theme: business-default    # スタイルテーマ名。外部テーマまたは標準テーマ
created_at: 2026-11-28T10:00:00+09:00
updated_at: 2026-11-28T13:30:00+09:00
tags: [報告書, 週次]
---
```

- `writing_mode: vertical` のとき、表示・PDF側は縦書き組版（右から左、禁則処理あり）で描く。本文の記述方法は変わらない
- 実装範囲の限定（DECISIONS.md D-005）: 形式としては `writing_mode` を最初から持ち、値は保持・書き戻しする。ただし v1 の実装は横書きのみを対象とし、縦書きの組版（表示・PDFとも）は後段に回す。v1 で vertical の文書を開いた場合は、値を保持したまま横書きで表示し、その旨を示す。賞状・感謝状のような縦書き定型は、自由編集の縦書きではなく固定レイアウト生成として後段で扱う
- ページ設定は「印刷・PDF時の既定」であり、画面表示はレスポンシブが前提

### 3.3 本文構文（Markdownからの差分だけを規定する）
標準Markdown（CommonMark + 表拡張）を土台に、次だけを足す。

1. ブロック属性: 直後の行に `{.class #id key=value}` 形式を書ける（Pandoc互換の記法を採用し、学習コストを下げる）
   - 例: 見出しに節IDを付ける、段落にスタイルを指定する
2. ルビ: `{漢字|かんじ}`
3. 傍点: `《《強調したい語》》` ではなく、属性付き記法 `{.emphasis}` を語に適用する形を正とする。要確認: 専用記法を作るかは利用実態を見て minor で追加可
4. ディレクティブブロック: `::: 種別` から `:::` までを1ブロックとする
   - `::: callout kind=decision` （決定事項）
   - `::: quote`、`::: columns`（段組み、childrenを列に割る）など
5. 差込欄: `{{field:total_amount}}`（帳票テンプレート用。第6章）
6. 相互参照: `{{ref:figure:売上推移}}` のように名前で参照し、番号は表示時に採番
7. 埋め込み: `{{embed:sheet=01J… view=range:集計!A1:D8}}`（シートの一部を文書に表示。値は参照であり複写ではない）
8. 脚注: 標準の `[^1]` を採用
9. コメント（人間・AIの覚書、出力には出ない）: `<!-- note: … -->` のHTMLコメント形式をそのまま使う。本文とは別扱いで、AIへの作業指示を本文中に残す用途にも使う

### 3.4 表（文書内）
- 書き方はパイプ表を基本とし、属性行で caption、列の寄せ、列幅の比率を指定できる
- セル結合が必要な表、罫線を細かく制御する表は、文書内に直接書かず .jsheet を embed する。これを推奨運用として明記する（文書表は簡易、帳票表はシート）

### 3.5 禁則・組版に関する宣言
- 禁則処理、句読点の扱いは組版エンジン側の責務とし、ファイルには書かない
- ただし縦書き時の数字の扱い（縦中横）など著者の意図が必要な箇所は、属性 `{.tcy}` で範囲を指定できる

### 3.6 実例（短い報告書）
```markdown
---
format: jmd
format_version: "1.0"
id: 01J9Z3K7Q8M2N4P6R8T0V2X4Y6
title: 週次報告書
description: 開発チームの週次報告。
language: ja-JP
writing_mode: horizontal
created_at: 2026-11-28T10:00:00+09:00
updated_at: 2026-11-28T13:30:00+09:00
---

# 進捗

今週は{点検|てんけん}アプリの計測機能を完了した。

::: callout kind=decision
次週の公開範囲は社内のみとする。
:::

## 課題

- 端末によって計測値にばらつきがある
- 確認は {{ref:figure:計測結果}} を参照

{{embed:sheet=01J9Z8AAAA view=range:集計!A1:D8 caption="計測結果"}}
```

---

## 4. .jsheet（表計算）詳細

### 4.1 モデルの考え方
- 「列に型がある表」が基本単位。自由なセルグリッドではなく、まず列定義ありきで設計する（要件 6.2）
- ただし帳票的な自由配置も必要なので、1ファイルは複数の「シート」を持ち、シート種別を2つ用意する
  - `table` シート: 列型つきの表（データの正本はこちら）
  - `layout` シート: 帳票レイアウト用の自由グリッド（セル結合・罫線・配置が主役。値は table シートや計算結果を参照する）
- 計算は table シートの列式と、layout シートのセル式の両方で書ける

### 4.2 ルート構造
```json
{
  "format": "jsheet",
  "format_version": "1.0",
  "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6",
  "meta": { "title": "請求書 2026-11", "description": "11月分の請求明細と集計", "language": "ja-JP",
            "created_at": "2026-11-28T10:00:00+09:00", "updated_at": "2026-11-28T13:30:00+09:00" },
  "sheets": [ /* 4.3 / 4.4 */ ],
  "named_ranges": [ /* 4.6 */ ],
  "themes": { }
}
```

直列化規約（JSON全般）:
- インデント2スペース、キー順は本別紙の定義順、配列の順序は意味を持つ（シート順、列順、行順）
- 数値はJSON数値で持つ。金額など精度が要るものは「最小単位の整数」か「文字列の十進表記」で持つことを列型ごとに規定する（4.3 currency）
- 空セルは `null`。キー自体を欠落させない（差分の安定のため）

### 4.3 table シート
```json
{
  "id": "01J9…A",
  "kind": "table",
  "name": "明細",
  "columns": [
    { "id": "c_item",  "name": "品目",   "type": "text" },
    { "id": "c_qty",   "name": "数量",   "type": "number", "format": "#,##0" },
    { "id": "c_price", "name": "単価",   "type": "currency", "currency": "JPY" },
    { "id": "c_tax",   "name": "税率区分", "type": "enum", "values": ["10%", "8%（軽減）", "対象外"] },
    { "id": "c_amount","name": "金額",   "type": "currency", "currency": "JPY",
      "formula": "= 数量 * 単価" }
  ],
  "rows": [
    { "id": "01J9…R1", "cells": { "c_item": "点検作業", "c_qty": 3, "c_price": 120000, "c_tax": "10%", "c_amount": null } },
    { "id": "01J9…R2", "cells": { "c_item": "交通費",   "c_qty": 1, "c_price": 18400,  "c_tax": "10%", "c_amount": null } }
  ]
}
```

- 列の型: text / number / currency / date / datetime / bool / enum（選択肢）/ link / attachment（アセット参照）/ formula（式のみの列）
- `formula` のある列のセル値は常に `null` を保存し、値は計算時に導出する（保存値と計算値の二重管理をしない）。表示・PDF化のときだけ計算結果を使う
- currency は最小単位の整数で保存する（円は円そのもの）。端数処理（切り捨て等）は集計式側の関数で明示する
- date は `2026-11-28`（ISO暦日）、datetime はRFC3339文字列
- 行はIDを持つ。並べ替え・フィルタはビュー（保存される表示設定）であり、行の保存順は変えない
- 列の `name` は式から参照できる（4.5）。名前はシート内で一意。名前変更時は式も連動して書き換える（コアの責務）

### 4.4 layout シート（帳票グリッド）
```json
{
  "id": "01J9…B",
  "kind": "layout",
  "name": "請求書",
  "grid": { "columns": 12, "rows": 40, "page": { "size": "A4", "orientation": "portrait" } },
  "cells": [
    { "ref": "A1", "value": "請求書", "style": "title" },
    { "ref": "A3", "value": "= 明細.金額 の合計", "format": "#,##0 円" }
  ],
  "merges": [ { "range": "A1:L1" } ],
  "borders": [ { "range": "A3:L20", "preset": "outer-thick-inner-thin" } ],
  "print": { "fit_to_page": true, "repeat_rows": [1, 2] }
}
```

- セル位置は A1 形式も許すが、これは layout シート内だけ。table シートでは使わない
- 罫線は範囲＋プリセット名が基本: `outer-thick-inner-thin`（外枠太線＋内部細線）、`outer-only`、`all-thin`、`none`。個別辺の上書きも可（top/bottom/left/right × thin/medium/thick/double）
- スタイルは名前参照（1.5）。帳票の定型（見積・請求等）はテーマとテンプレート側に寄せる

### 4.5 数式構文
- 式は `=` で始まる文字列で保存する。保存形は人間が読める形（名前付き参照）とする
- 参照:
  - 列参照（同一 table 内）: 列名そのもの。例 `= 数量 * 単価`
  - 集計: `= 明細.金額 の合計` のような日本語助詞つき表記は採用しない。代わりに英語関数名＋名前参照を正とする: `= SUM(明細.金額)`
  - 理由: 日本語の自然文風構文は曖昧さとパーサ実装の重さが大きく、AIも英語関数名の方が誤りが少ない。読みやすさは列名が日本語であることで確保する
  - セル参照（layout 内）: A1形式。範囲は `A1:D8`
  - 名前付き範囲: 4.6 の名前をそのまま書ける
- 関数（コア初期セット）: SUM / AVERAGE / COUNT / COUNTA / MIN / MAX / ROUND / ROUNDUP / ROUNDDOWN / IF / AND / OR / NOT / CONCAT / TEXT / DATE / TODAY / VLOOKUP相当は `LOOKUP(値, 範囲, 列名)` として用意
  - 関数の追加はプラグイン可。未知関数は計算エラーではなく「未評価」として保持し、値を壊さない
- 計算結果は保存しない（4.3）。ただし確定PDF化の時点では値を固定してPDF側に埋め込む
- 循環参照は検出してエラー表示。ファイル自体は保存できる（編集中の一時状態を許す）
- エラー値: `#DIV/0!` のようなExcel式の記号は使わず、構造化エラー `{ "error": "div_by_zero" }` を計算結果として返す（ファイルには保存されない）

### 4.6 名前付き範囲・名前付き値
```json
"named_ranges": [
  { "name": "請求合計", "target": { "sheet": "請求書", "range": "A30" } },
  { "name": "消費税率_標準", "value": 0.1 }
]
```
- 名前はファイル内で一意。文書（.jmd）の差込欄や他シートから、この名前で参照できる

---

## 5. .jslide（プレゼンテーション）詳細

### 5.1 ルート構造
```json
{
  "format": "jslide",
  "format_version": "1.0",
  "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6",
  "meta": { "title": "事業計画の説明", "description": "役員会向け。現状、計画、依頼事項の順。",
            "language": "ja-JP", "created_at": "2026-11-28T10:00:00+09:00", "updated_at": "2026-11-28T13:30:00+09:00" },
  "size": { "width": 1920, "height": 1080 },
  "theme": "business-default",
  "layouts": [ /* 5.2 */ ],
  "slides": [ /* 5.3 */ ]
}
```

- サイズは論理ピクセルで持つ（16:9 = 1920×1080、4:3 = 1440×1080）。印刷・PDF時はA4等へ換算

### 5.2 レイアウト
- レイアウトは「プレースホルダの配置定義」。スライドはレイアウト名を参照し、内容だけを持つ（内容とレイアウトの分離、要件 6.3）
```json
{ "name": "title-and-body", "placeholders": [
  { "role": "title", "box": { "x": 80, "y": 60, "w": 1760, "h": 120 } },
  { "role": "body",  "box": { "x": 80, "y": 220, "w": 1760, "h": 760 } }
] }
```
- 標準レイアウト（title / title-and-body / two-column / image-full / section / blank）はコア同梱。追加はテーマ・プラグインで

### 5.3 スライド
```json
{
  "id": "01J9…S1",
  "layout": "title-and-body",
  "title": "現状",
  "blocks": [ /* 第2章のブロック列。role ごとに割り当てる */
    { "role": "body", "items": [ /* ブロック */ ] }
  ],
  "notes": "このスライドでは数値を先に言う。質問は次スライドの後で受ける。",
  "notes_blocks": [ /* ノートもブロック列で持てる。単純な場合は notes 文字列のみでよい */ ],
  "hidden": false
}
```

- 発表者ノートを重視する（要件 6.3）ため、`notes` は必須項目として扱う（空文字は許すが、項目自体は常に書く）
- スライド遷移・アニメーションは v1.0 では持たない。必要になれば minor で `transition` を追加する（後発の利点として、最初から作り込まない）

---

## 6. 帳票（見積書・請求書等）の表現

帳票は新しい形式を作らず、組み合わせで表す。これを原則とする。

- 明細データ: .jsheet の table シート
- 帳票の見た目: .jsheet の layout シート（差込欄と式で table を参照）
- 宛名・挨拶文などの文章部分: layout シートのセル、または .jmd を正とし layout から参照
- テンプレート: 上記の式・配置まで含んだ .jsheet ファイルをテンプレートとして配る（第12章のプラグイン／テンプレート機構）
- インボイス対応の必須項目はテンプレート側で担保し、コアは項目の有無を検証するバリデータをプラグインとして提供する
  - 登録番号（T＋13桁）、税率区分ごとの集計、税率ごとの消費税額、端数処理の方式
  - 集計は「税率区分」列への列式と SUMIF 相当 `SUMIF(明細.税率区分, "10%", 明細.金額)` で表す。SUMIF / COUNTIF をコア関数に追加する

## 7. 確定と完全性（ファイル形式側の規定）

- 編集中のファイル自体には署名を持たせない。「確定」は確定PDF生成の時点で固定する（要件 6.5）
- ただしファイルの同一性確認のため、保存時に内容ハッシュを外部（ワークフローの監査ログ）へ記録できるよう、コアは「正規化バイト列のSHA-256」を計算するAPIを持つ。正規化は 1.1 と 4.2 の直列化規約による
- ファイル内に `hash` 項目は持たない（自己参照で決まらなくなるため）
- 確定PDFの形は2段構え（DECISIONS.md D-004）: 正本はテキストを残し署名とハッシュで固める（検索可能・PDF/A・長期検証を維持）。文字のアウトライン化（ベクター化）は配布用の写しの出力バリエーションとして用意し、正本とはファイル名と文書情報で区別する

---

## 8. JSON Schema（規範）

.jsheet / .jslide の検証は JSON Schema 2020-12 で行う。以下は骨格であり、実装時はこの別紙の各章と矛盾しない完全版を `schemas/` に置く。

### 8.1 共通メタデータ
```json
{
  "$id": "https://example.invalid/schemas/meta.json",
  "type": "object",
  "required": ["title", "language", "created_at", "updated_at"],
  "properties": {
    "title": { "type": "string", "minLength": 1 },
    "description": { "type": "string" },
    "ai_notes": { "type": "string" },
    "language": { "type": "string", "default": "ja-JP" },
    "created_at": { "type": "string", "format": "date-time" },
    "updated_at": { "type": "string", "format": "date-time" },
    "created_by": { "type": "string" },
    "updated_by": { "type": "string" },
    "tags": { "type": "array", "items": { "type": "string" } }
  },
  "additionalProperties": true
}
```
- `additionalProperties: true` を原則とする。未知項目で検証を落とさない（1.6 と対）
- ただし `format` と `format_version`、IDの形式など、同一性に関わる項目は厳密に検証する

### 8.2 .jsheet ルート（骨格）
```json
{
  "$id": "https://example.invalid/schemas/jsheet.json",
  "type": "object",
  "required": ["format", "format_version", "id", "meta", "sheets"],
  "properties": {
    "format": { "const": "jsheet" },
    "format_version": { "type": "string", "pattern": "^[0-9]+\\.[0-9]+$" },
    "id": { "type": "string", "pattern": "^[0-9A-HJKMNP-TV-Z]{26}$" },
    "meta": { "$ref": "meta.json" },
    "sheets": { "type": "array", "minItems": 1, "items": { "$ref": "sheet.json" } },
    "named_ranges": { "type": "array" }
  }
}
```

### 8.3 検証の段階
読み込みは3段階とし、失敗の扱いを分ける。
1. 構文検証: JSON/YAMLとして読めるか、形式名と版が合うか。失敗したら開かない
2. 構造検証: 上記スキーマ。必須欠落・型不一致はエラーとして開かない。未知項目は保持して通す
3. 意味検証: 参照の実在（列名、シート名、名前付き範囲、レイアウト名、アセットの実在）、循環参照、ID重複。失敗は「問題あり」として開けるが、該当箇所を明示し、壊れた参照はプレースホルダ化する

## 9. Rustコアへの落とし込み

### 9.1 文書モデル（型の骨格）
```rust
pub enum Document {
    Doc(DocFile),       // .jmd をパースした結果。第2章ブロック列＋メタデータ
    Sheet(SheetFile),   // .jsheet
    Slides(SlidesFile), // .jslide
}

pub struct Meta {
    pub title: String,
    pub description: Option<String>,
    pub ai_notes: Option<String>,
    pub language: String,
    pub created_at: DateTime<FixedOffset>,
    pub updated_at: DateTime<FixedOffset>,
    pub created_by: Option<String>,
    pub updated_by: Option<String>,
    pub tags: Vec<String>,
    pub extra: Map<String, Value>, // 未知項目の保持（flatten）
}

pub struct Block {
    pub id: Ulid,
    pub kind: BlockKind,          // 未知種別は BlockKind::Unknown { raw: Value }
    pub attrs: Map<String, Value>,
    pub content: Vec<Inline>,
    pub children: Vec<Block>,
}
```

- 未知要素保持のため、各構造体は `#[serde(flatten)] extra` を持ち、未知ブロックは生JSONを保持する型で受ける。これを省くと 1.6 が実装できないので必須とする
- 直列化は自前の順序規定で行う。`serde_json` の既定（マップの順序不定）に任せず、構造体フィールド定義順で書き出す

### 9.2 読み書きAPI（コアが提供する最小面）
- `load(bytes) -> Result<Document, LoadError>` : 判別（単体かパッケージか、形式は何か）はバイト列の先頭と内容から自動
- `save(doc, mode) -> bytes` : mode は SingleText / Package。決定的直列化で出す
- `content_hash(doc) -> Sha256` : 正規化バイト列のハッシュ（第7章）
- `validate(doc) -> Vec<Issue>` : 8.3 の第3段階。Issue は位置（ブロックID、列ID、セル参照）と種別を持つ
- `migrate(doc, from_version) -> Result<Document, MigrateError>` : 直前majorからの移行のみ

### 9.3 パーサ方針
- .jmd: CommonMark準拠のパーサを土台に、3.3 の拡張だけを自前で足す。フルスクラッチでMarkdownパーサを書かない
- 数式: 専用の小さいパーサ（式文法は 4.5 の範囲に限定し、拡張可能にする）。eval は自前で、外部コード実行はしない
- エラーは「行番号・列位置つき」で返す。AIがファイルの該当箇所を直せることが目的

## 10. ファイル命名と配置の推奨
- ファイル名は題名から作ってよいが、同一性は中身のIDで判断する（改名でリンクが切れない）
- リポジトリで管理する場合の推奨構成:
  - 文書・シート・スライドは単体テキスト形式で置く
  - アセットが要るものだけパッケージ化するか、アセットを `assets/` フォルダに分けて単体テキストから相対参照する

## 11. 本別紙で決め残した事項（要確認一覧）
1. 傍点の専用記法を作るか（3.3-3）。現状は属性記法で代替
2. パッケージの拡張子を分けるか（1.8）。現状は分けない
3. 共同編集時のブロック競合単位: 本別紙はブロックID単位の保持までを規定し、競合解決方式（CRDT等）は別紙で決める。形式側は「ブロック列＋ID＋更新順序に依存しない構造」であるため、どちらの方式でも載る
4. 数式関数の完全な一覧と各関数の端数・エラー仕様（4.5 は初期セットのみ）。帳票プラグインの要件と合わせて別紙で拡張する
5. スキーマの公開URL（8章の `$id` は仮置き）。プロジェクトの正式ドメイン決定後に差し替える

---
改訂履歴
- v0.1 2026-11-28: 初版。共通規約、共通ブロックモデル、.jmd / .jsheet / .jslide 詳細、帳票の表現、確定と完全性、JSON Schema骨格、Rust実装方針を規定
