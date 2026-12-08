# 第79バッチ指示書（監督側）: 表計算の関数仕様の確定と追加10関数の実装（D-033 の実施）

前提: 第78バッチは独立判定 OK で閉じた（docs/REVIEW_BATCH78.md、origin/main = 46aaa11、回帰418件全成功）。本バッチは D-033（表計算の関数は頻出のものだけに絞る、目安30個以内、確定リストは関数仕様のバッチで固定する）の実施バッチである。

## 監督側の確認結果（本バッチの根拠）

- 現行のコア関数（別紙1 FORMAT_SPEC 4.5 と 2.3 の SUMIF / COUNTIF 追加分）: SUM / AVERAGE / COUNT / COUNTA / MIN / MAX / ROUND / ROUNDUP / ROUNDDOWN / IF / AND / OR / NOT / CONCAT / TEXT / DATE / TODAY / LOOKUP / SUMIF / COUNTIF の20個。
- D-033 の追加候補として決定本文に明記されているのは IFERROR、SUMIFS / COUNTIFS。監督側のリサーチ（RESEARCH_FUNCTIONS_BRIEF_2026-12.md と Neon 回答 RESEARCH_FUNCTIONS_NEON_2026-12.md、実務コーパスの頻度実測に基づく）では必須層が47個とされたが、D-033 の目安30個以内を監督側の線引きとして優先し、本バッチでは追加を10個に絞る。残りは次候補として WORKLOG の要確認に理由つきで残す（勝手に広げない）。
- 追加10個の選定理由: IFERROR / SUMIFS / COUNTIFS は D-033 本文の明記候補。ABS / INT は端数処理の正確さ（D-033 の「端数処理とエラーの扱いまで仕様を固定」）に直結する対の関数。LEFT / RIGHT / MID / LEN は商品コード・郵便番号・インボイス番号の分解と OCR 結果の整形に必須の文字列抽出。EOMONTH は日本の「月末締め翌月末払い」の期日計算に直結する。

## 対象

1. 関数仕様の確定（文書）: FORMAT_SPEC の数式関数の節に、確定30関数の完全な一覧と、各関数の意味・引数・端数処理・エラーの扱いを固定して記載する。要確認一覧の残件「数式関数の完全な一覧と各関数の端数・エラー仕様」は本バッチで閉じる。最低限、次の意味論を明記すること:
   - ROUND 系は 0 から離れる方向への四捨五入（ROUND(2.5,0)=3、ROUND(-2.5,0)=-3）。ROUNDDOWN は 0 方向への切り捨てで、負数では INT と異なる（INT(-1.5)=-2、ROUNDDOWN(-1.5,0)=-1）。
   - SUMIFS / COUNTIFS は複数条件の AND。条件の書式（比較演算子つき文字列、数値、文字列の完全一致）は SUMIF / COUNTIF の既存の意味論と一貫させる。
   - IFERROR は第1引数がエラーのときだけ第2引数を返す。エラーでない値はそのまま返す。
   - EOMONTH は月末日を返す（うるう年を含む）。
   - 未知関数は従来どおり「未評価」として式を保持し、ファイルを壊さない（別紙1の既定を維持。再確認して仕様に明記する）。
2. 追加10関数の実装: IFERROR / SUMIFS / COUNTIFS / ABS / INT / LEFT / RIGHT / MID / LEN / EOMONTH。着手前に現行実装を実測し、既に実装済みのものがあれば二重実装せず、仕様照合と試験の追加だけを行う。各関数に通常例・境界例（負数、空、エラー伝播）の試験を付ける。
3. WORKLOG: 確定リスト（30個）と選定・見送りの理由、実装前実測（既存/新規の内訳）、回帰結果を記録する。見送った次候補（VLOOKUP / XLOOKUP / INDEX / MATCH、SUBTOTAL、SUMPRODUCT、VALUE / FIND / SUBSTITUTE / TRIM、YEAR / MONTH / DAY、IFS、ISBLANK / ISNUMBER / ISERROR 等）は、Neon リサーチで必須層とされたが D-033 の30個目安との兼ね合いで本バッチでは入れなかった旨を要確認に残す。LOOKUP の名称・意味論（Excel の LOOKUP と異なる VLOOKUP 相当である点）は仕様変更の判断が要るため本バッチでは変更せず、要確認に残す。

## 対象外

- 確定30関数以外の関数の新規実装（動的配列・スピルを含む）。
- LOOKUP の改名・意味論変更、TEXT の書式仕様の拡張。
- 見出し level 既定値、MCP doc_insert_block の属性補完の2論点（従来どおり判断待ち）。

## 受け入れ条件

1. FORMAT_SPEC に確定30関数の一覧と各関数の端数・エラー仕様が記載され、要確認の該当残件が閉じられている。
2. 追加10関数が仕様どおりに動き、各関数に通常例・境界例の試験がある。未知関数が未評価で保持される既存挙動が壊れていない。
3. 全回帰が第78の418件＋本バッチの追加分すべて成功、失敗・無視 0。fmt 差分 0、clippy 警告 0。
4. commit と push を先に済ませ、push-verification で三者一致（ls-remote / origin/main / ローカル HEAD）を確認している。D-013 独立判定は監督側の手配待ちと明記する。
5. 起点は origin/main の最新（第78独立判定の記録コミット 46aaa11 以降）とする。
