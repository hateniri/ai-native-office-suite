# 第80バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第80バッチ（実装待ち12関数を実装して確定30関数の評価を完走させ、第79判定の「留意」を文書で是正する）は、検証項目1〜6をすべて満たす。根拠は判定側で測り直した値である。実装者の WORKLOG と `target/batch80/` の記録は照合のために読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 12関数の実装 | 満たす。判定側でビルドした出荷用 office-mcp で158式を評価し、期待と食い違ったものは0件。12関数それぞれに、通常例と境界例の常設試験がある |
| (2) 保持の確認 | 満たす。TEXT と未知関数は `unsupported` のまま式を保持する。保存し直した後も、158式とすべての計算列の式文字列が元と一致した |
| (3) 文書是正 | 満たす。4.5 の実装待ちは TEXT のみ。IFERROR の行に構文エラーの扱いを明記し、常設試験で固定している。REQUIREMENTS は閉鎖表記に改め、改訂履歴に第79・第80を追記した。IFERROR の挙動は起点から変わっていない |
| (4) 監督側判断の記録 | 満たす。TODAY の評価日、IFERROR の構文エラー、TEXT を対象外とした理由が WORKLOG にある |
| (5) 回帰 | 満たす。451件すべて成功し、失敗・無視は0。fmt 差分0、clippy 警告0 |
| (6) WORKLOG と push | 満たす。実装前の実測と回帰結果を記録している。ls-remote、origin/main、HEAD の三者が `51070564…` で一致 |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker80` に新しくクローンした。HEAD は `51070564a1e8c9d0f01c418299ebae0857b36496`（指示の目安と同じ）で、作業ツリーの差分は0件。実装コミット `b2c0267` と起点 `433e003` は、いずれもこの祖先にある。
- 回帰は判定側のドライバー `target/checker80/step80.sh <段>` を、`all80.sh` で段ごとに順に実行した（追跡外）。第79判定の `step79.sh` から作業場所だけを変えたもの。
  - 各段に `timeout` と `stdin=/dev/null` を付けた。
  - 依存キャッシュ（`target/checker62/cargo`）とツールチェーンは共有ツリーのものを使い、`--locked --offline` を付けた。
  - `TMPDIR=/tank/userdata/codex-tmp/checker80-tmp` を指定した。
  - ビルド出力は新しいディレクトリに出した。実装側のキャッシュは使っていない。
- 実行期間は 2026-12-08T20:48:13Z〜21:57:31Z で、全段の終了コードは0。
- 関数の実測には、判定側で新しく書いたプローブ `target/checker80/probe80.py`（追跡外）を使った。プローブは出荷用 office-mcp を stdio で起動し、`sheet_get_range(values="computed")` で式を評価する。判定側の表は次の7つで、空セル、負数、小数、2の53乗を超える整数、空文字列、真偽値、計算列（正常とゼロ除算）を含む。
  - T：text・number・currency・bool の4列×5行
  - U：空の表
  - V：全セルが空の数値列、空文字列、0、false
  - W：先頭列が数値の表、循環小数になる平均
  - X / Y：計算列を持つ表
  - N：負数だけの列

## 2. 12関数の実装（検証項目1）

### 実装前の状態と二重実装の有無

- 起点 `433e003` の関数分岐は、評価する関数が17個だった（IF、SUM、COUNTIF、SUMIF、ROUND 系3個、IFERROR、SUMIFS、COUNTIFS、ABS、INT、LEFT、RIGHT、MID、LEN、EOMONTH）。12関数は分岐になく、二重実装は起きていない。
- 第79判定の出荷用 office-mcp（SHA-256 `066f6941…77fb`）でも同じ158式を評価し、第80版の結果と比べた。
  - 結果が変わった144式は、いずれも12関数のどれかを含む式だった。起点ではどれも `unsupported` を返していた。
  - 12関数を含まない式（TEXT、未知関数、IFERROR の対照例など）の結果は、すべて起点と同じだった。

### 判定側の実測

判定側でビルドした出荷用 office-mcp（SHA-256 `bed759da…471c`）で測った。158式すべてが期待値どおりだった。数値は有理数として、それ以外は型まで含めて比べた。主な結果は次のとおり。

| 関数 | 式 → 結果 |
|---|---|
| AVERAGE | `AVERAGE(T.数)=73.625`（空セルは分母に入らない。(100+99.5−5+100)/4）、`AVERAGE(T.金)=30`。`AVERAGE(U.v)`（空の表）と `AVERAGE(V.n)`（全セルが空）は div_by_zero。`AVERAGE(V.z)=0`。`AVERAGE(W.w)`（=4/3）は共通規則どおり unsupported。`ROUND(AVERAGE(W.w),2)=1.33`、`AVERAGE(W.w)*3=4` となり、途中で丸めていない。`AVERAGE(T.名)` は type_mismatch、`AVERAGE(X.f)` は計算列のゼロ除算を伝播して div_by_zero、`AVERAGE(Y.g)=4`（計算列の値）、`AVERAGE(T.数,T.金)` は invalid_formula |
| COUNT | `COUNT(T.数)=4`、`COUNT(T.金)=4`、`COUNT(U.v)=0`、`COUNT(V.n)=0`、`COUNT(V.z)=2`（0も1件） |
| COUNTA | `COUNTA(T.名)=4`（""を含み、null を飛ばす）、`COUNTA(T.可)=4`、`COUNTA(V.t)=2`（"x" と ""）、`COUNTA(V.b)=1`（false は1件、null は飛ばす）、`COUNTA(V.z)=2`（0 は各1件）、`COUNTA(V.n)=0`、`COUNTA(U.v)=0`、`COUNTA(X.f)` は div_by_zero |
| MIN / MAX | `MIN(T.数)=-5`、`MAX(T.数)=100`、`MIN(T.金)=10`、`MAX(T.金)=50`。`MIN(U.v)` と `MAX(V.n)` は null。`MAX(N.x)=-0.5`、`MIN(N.x)=-7`（負数のみで空セルあり）。`MIN(W.p)=9007199254740992`、`MAX(W.p)-9007199254740992=1` で、2の53乗を超える値も元の精度のまま返る。`MIN(T.名)` は type_mismatch |
| AND / OR / NOT | `AND(true,true)=true`、`AND(true,false)=false`、`AND(true)=true`、`OR(false,true)=true`、`OR(false)=false`、`NOT(true)=false`、`AND(1=1,"a"="a")=true`、小文字の `and` も評価される。型違い（type_mismatch）になるのは、`AND(true,1)`、`AND(1)`、`OR(true,"x")`、`NOT(0)`、`NOT("true")`、空セルを渡した `AND(true,Z199)` と `NOT(Z199)`。`OR(true,1/0)` と `AND(false,1/0)` は div_by_zero で、真偽が決まった後の引数のエラーも伝播する。`AND()`、`OR()`、`NOT()`、`NOT(true,false)` は invalid_formula |
| CONCAT | `CONCAT("a","b","c")="abc"`、`CONCAT("東","京")="東京"`、`CONCAT("")=""`、`CONCAT("a",Z199,"b")="ab"`（空セルは空文字列）、`CONCAT(DATE(2024,1,1),"!")="2024-01-01!"`、`CONCAT("𠮷",LEFT("野家",1))="𠮷野"`。`CONCAT("x",1)`、`CONCAT(1)`、`CONCAT("x",true)` は type_mismatch で、数値の暗黙書式化はしない。`CONCAT(1/0,"a")` は div_by_zero、`CONCAT()` は invalid_formula |
| DATE | `DATE(2024,2,29)="2024-02-29"`、`DATE(2000,2,29)="2000-02-29"`、`DATE(9999,12,31)="9999-12-31"`、`DATE(2024.0,1,1)="2024-01-01"`。invalid_date になるのは次のとおり。<br>・実在しない暦日：`DATE(2023,2,29)`、`DATE(1900,2,29)`、`DATE(2024,4,31)`、`DATE(2024,13,1)`、`DATE(2024,0,1)`、`DATE(2024,1,0)`<br>・非整数で、丸めない：`DATE(2024,1.5,1)`、`DATE(2024,1,1.9)`、`DATE(2024.5,1,1)`<br>・4桁の年を外れる：`DATE(10000,1,1)`、`DATE(-1,1,1)`、`DATE(2024,-1,1)`<br>`DATE("2024",1,1)`、`DATE(true,1,1)`、空セルを渡した `DATE(Z199,1,1)` は type_mismatch、`DATE(1/0,1,1)` は div_by_zero、引数の不足・余分は invalid_formula。`EOMONTH(DATE(2024,2,1),0)="2024-02-29"` |
| TODAY | 同じ時刻（2026-12-08T20:53Z）に評価した。<br>・既定の TZ では、`TODAY()` が判定側の Python の `date.today()` と一致した。<br>・`TZ=Pacific/Kiritimati` では `"2026-12-09"`、`TZ=Pacific/Honolulu` では `"2026-12-08"`。評価環境の現地日付を返している。<br>・どの TZ でも `TODAY()=DATE(y,m,d)` は true、`LEN(TODAY())=10`、`TODAY(1)` は invalid_formula。<br>・保存値は `= TODAY()` のままで、評価を読んでもファイルのバイト列は変わらなかった |
| LOOKUP | 先頭列（名）で探す：`LOOKUP("B",T,数)=99.5`、`LOOKUP("A",T,金)=10`、`LOOKUP("A",T,可)=true`、`LOOKUP("",T,数)=100`、`LOOKUP("a",T,数)=-5`（大文字・小文字を区別）。返却セルが空の `LOOKUP("a",T,金)` は null。`LOOKUP(2.50,W,p)=9007199254740992`、`LOOKUP(1,W,p)-9007199254740992=1` で、元の精度を保つ。`LOOKUP(1.0,W,k)=1`、`LOOKUP(3,Y,g)=6`（計算列）、`LOOKUP("A","T","数")=100`。次の場合は unresolved_reference になる。<br>・範囲が存在しない：`LOOKUP("A",NoTable,数)`<br>・範囲が表でない：`LOOKUP("A",L,数)`<br>・返却列が存在しない：`LOOKUP("A",T,nosuch)`<br>・該当行がない：`LOOKUP("Z",T,数)`<br>返却列が計算エラーなら伝播する（`LOOKUP("x",X,f)` は div_by_zero、`LOOKUP("y",X,f)=5`）。`LOOKUP("A",T)` は invalid_formula |

DATE は年 0〜999 も受け付け、0埋めの4桁で返す（`DATE(999,1,1)="0999-01-01"`、`DATE(0,1,1)="0000-01-01"`）。第79判定で承認した EOMONTH の「4桁の年」の範囲（`0..=9999`）と同じなので、仕様違反とはしない（留意2）。

### 常設試験

製品 release の追加18件は次のとおり。いずれも判定側の実行で `ok` だった。
- `formula_functions.rs` に7件：AND、OR、NOT、CONCAT、DATE、TODAY、IFERROR の構文エラー。
- `column_functions.rs` に9件：AVERAGE、COUNT、COUNTA、MIN、MAX、列の検証とエラー伝播、LOOKUP 2件、表のみの評価。
- TEXT の保持試験が1件。
- `formula.rs` の単体試験が1件：時計を差し替え、TODAY と依存セルが読み直しで日付に追随することを確かめる。

各試験には、空、0件、負数、型違い、`1/0` のエラー伝播、引数の不足・余分といった境界例が含まれる。TODAY の常設試験は、評価日そのものに依存しない。評価前後の現地日付との一致、DATE との整合、長さ10を確かめる。

TODAY の実装では、根の評価ごとに日付を1回だけ取り、TODAY を呼んだ評価の後は値をキャッシュしない。同じ根の中では日付がそろい、後の読取りでは日付が改まる。

## 3. 保持の確認（検証項目2）

- 次の式は、どれも `unsupported` を返した。
  - `TEXT(1,"0.00")`、`TEXT(T.数,"0")`
  - `IFERROR(TEXT(1,"0"),2)`、`IFERROR(PLUGIN_X(1),0)`
  - `PLUGIN_X(1)`、`PLUGIN_X(T.数)`
- 選ばれなかった枝は評価されない（`IF(true,1,TEXT(1,"0"))=1`）。
- 158式すべてについて、評価の前に保存値を読み、`= 式` のままであることを確かめた。158式を読んだ後も、ファイルのバイト列は入力と同じだった。
- 次に、`sheet_append_rows`（base_revision 1）でファイルを書き直させた。書き直しの後も、次の3点が元と全件一致した。
  - 保存値として読める式
  - ファイル上のレイアウトのセル158個
  - 計算列（`= 10 / a`、`= a * 2`）の式

## 4. 文書是正（検証項目3）

- `docs/FORMAT_SPEC.md` 4.5 の冒頭は「確定30関数のうち29関数を評価できる。実装待ちは `TEXT` のみ」になった。表の中で「（実装待ち）」が残るのは TEXT の行だけ（`grep` で確認）。
- IFERROR の行に「第1引数内の構文エラー（`invalid_formula`）と循環参照も代替対象とする」と「`unsupported` は代替せず、未評価のまま返す」が明記された。
- 常設試験 `iferror_recovers_from_syntax_errors_in_its_first_argument` が次の挙動を固定している。
  - `IFERROR(1+,0)=0`、`IFERROR(1,2+)=1`
  - `IFERROR(1+,2+)` と `IFERROR(1)` は invalid_formula
  - `IFERROR(PLUGIN_FUTURE(1),0)` は unsupported
- IFERROR の挙動は変わっていない。
  - `433e003..51070564` の `parser.rs` の差分に、IFERROR の分岐への変更は0件。
  - 起点の出荷用バイナリと第80版で、IFERROR の対照例（`IFERROR(1+,0)=0`、`IFERROR(1)`、`IFERROR((1,0)` は invalid_formula、`IFERROR(PLUGIN_X(1),0)` は unsupported、`IFERROR(0,1/0)=0`、`IFERROR(1/0,1/0)` は div_by_zero）の結果が一致した。
- `docs/REQUIREMENTS.md` 171行は「数式関数の完全仕様は第79バッチで別紙1の4.5に確定し、完了」と改められた。残る要確認の例示からも外れている。
- FORMAT_SPEC の改訂履歴に、第79バッチ（4.5 の確定、第11章の旧項目4の閉鎖と旧項目5の繰り上げ）と第80バッチ（12関数の実装、TODAY の現地日付、IFERROR の構文エラー）の行が追記された。

## 5. 監督側判断の記録（検証項目4）

WORKLOG の第80バッチの節に、次の記録がある。
- 「TODAY の端末間固定は閉鎖」：評価環境の現地日付を使い、計算値は保存しないこと。第79の要確認の行にも閉鎖の注記がある。
- 「IFERROR に関する第79判定の留意1」：構文エラーを代替対象とする監督側判断を明記し、試験で固定したこと。評価分岐が起点とバイト一致すること。
- 「TEXT は書式集合の決定待ち」：4.5 は保持の規則までしか定めず、受理する書式が未決定であること。この理由で TEXT を対象外としたこと。

## 6. 回帰（検証項目5）

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 316 | 0 | 0 | 結果行20個の合計。measured・filtered out は0。`--list` も316件。追加18件をすべて含む |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| 共同編集 | 79 | 0 | 0 | |
| ワークフローサービス（`unittest discover`、出荷用 office-mcp と office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1742.217s`、`OK`。skip なし |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 公開スキーマ・台帳（`node --test crates/office-core/tests/*.test.cjs`） | 2 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 451 | 0 | 0 | 第79の433件から +18 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了コード0、出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了コード0、警告0件。
- HTTP スモーク（`smoke.py`）：終了コード0。
- release バイナリ3本：判定側で新しくビルドし、SHA-256 は実装側の `target/batch80/log-final/release-bins.sha256` と一致した（office-mcp `bed759da…471c`、office-inspect `2f89a53c…64be`、office-web `f7177a65…a983`）。回帰の後の `sha256sum -c` でも3本とも OK。
- 実装者の `regression-summary.json`（451件、各内訳、追加18件の名前）とも一致した。

## 7. WORKLOG と push（検証項目6）

- WORKLOG の第80バッチの節に、次の記録がある。数値は判定側の実測と矛盾しない。
  - 実装前の実測：12関数は既存0・新規12で、起点ではすべて `unsupported`。評価できる関数は17個から29個になった。
  - 回帰の表：451件、fmt 差分0、clippy 警告0。
  - D-013 独立判定が手配待ちであること。
- push の三者一致：判定開始時と、本記録を書く直前に確かめた。`git ls-remote origin refs/heads/main`、`origin/main`、クローンの HEAD が、いずれも `51070564a1e8c9d0f01c418299ebae0857b36496` だった。

## 8. 留意（判定には影響しない）

1. **LOOKUP で該当行がない場合と、キーの型が違う場合：** 該当行がないと `unresolved_reference` を返す（`LOOKUP("Z",T,数)`）。キーの型が先頭列と違う場合（`LOOKUP(1,T,数)`、先頭列は text）も、型違いではなく該当なしの `unresolved_reference` になる。4.5 は「範囲・返却列を解決できなければ参照エラー」とだけ書いていて、該当なしと型の不一致の扱いは個別に書いていない。WORKLOG は、該当なしとキー重複を要確認に残している。LOOKUP の意味論見直しと併せて、型の不一致も明記するとよい。
2. **DATE と EOMONTH の年 0〜999：** `DATE(999,1,1)="0999-01-01"`、`DATE(0,1,1)="0000-01-01"` を返す。「4桁の年」を 0000〜9999 と読む解釈で、EOMONTH と一致する。Excel の DATE は 1900 未満の年に 1900 を足すので、利用者の予想とずれうる。範囲を 4.3 か 4.5 に数値で書いておくとよい。
3. **比較演算子は `=` だけ：** `AND(2>1)` と `IF(2>1,1,0)` は type_mismatch を返す。4.5 の式の文法が等値比較 `=` だけを定めているためで、起点から変わらない既存の挙動である（`>=` などは条件集計の条件文字列の中だけで使える）。AND / OR / NOT を評価できるようになったので、大小比較を式に書けないことが目につきやすくなる。構文エラーとして invalid_formula を返すか、比較演算子を追加するかは、今後の判断事項になる。
4. **TODAY を含む評価のキャッシュ：** 根の評価の中で TODAY を一度でも呼ぶと、その評価が終わるまで、後続のセルの値もキャッシュしない。正しさには影響しないが、大きな表で再計算の量が増えうる（第79の留意4と同じ種類）。
5. **対象外の確認：** TEXT の実装と書式集合、LOOKUP の改名・意味論、確定30関数以外の関数、見出し level の既定値、MCP `doc_insert_block` の属性補完は、指示どおり判定の対象にしていない。いずれも WORKLOG の要確認に判断待ちとして残っていることを確かめた。
