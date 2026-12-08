# 第79バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第79バッチ（D-033 の実施。表計算の関数仕様を30個に確定し、追加10関数を実装）は、検証項目1〜6をすべて満たす。根拠は判定側で測り直した値である。実装者の WORKLOG と `target/batch79/` の記録は、照合のために読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 関数仕様の確定 | 満たす。FORMAT_SPEC 4.5 に30関数の表（意味・引数・端数・境界とエラー）を収録。第11章の旧項目4も閉じた。指定の意味論5点は、仕様と実装が一致した |
| (2) 追加10関数の実装 | 満たす。出荷 office-mcp で判定側の95式を評価し、期待と食い違ったものは0件。各関数に通常例と境界例の常設試験がある。未知関数は未評価のまま式を保持し、保存の往復でも壊れない |
| (3) 条件集計の拡張 | 満たす。比較演算子つきの条件は SUMIF・COUNTIF・SUMIFS・COUNTIFS で共通。等値比較の既存の挙動は保たれている |
| (4) IFERROR の循環 | 満たす。相互参照する IFERROR の結果が、単独読みでも範囲読みでも Y1=7、Y2=5 で一致した |
| (5) 回帰 | 満たす。433件すべて成功し、失敗・無視は0。fmt 差分0、clippy 警告0 |
| (6) WORKLOG と push | 満たす。必要な記録がそろっている。ls-remote、origin/main、HEAD の三者が `35d22b1` で一致 |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker79` に新しくクローンした。HEAD は `35d22b1fc03fa8c992d27dd956160edac65199d3`（指示の目安と同じ）で、作業ツリーの差分は0件。実装コミット `5d7c4b4` はこの祖先にある。
- 回帰は判定側ドライバー `target/checker79/step79.sh <段>` を `all79.sh` で段ごとに順に実行した（追跡外）。このドライバーは第78判定の `step78.sh` から作業場所だけを変えたもの。
  - 各段に `timeout` と `stdin=/dev/null` を付けた。
  - 依存キャッシュ（`target/checker62/cargo`）とツールチェーンは共有ツリーのものを使い、`--locked --offline` を付けた。
  - `TMPDIR=/tank/userdata/codex-tmp/checker79-tmp` を指定した。
  - ビルド出力は新しいディレクトリに出した（実装側のキャッシュは使っていない）。
- 実行は 2026-12-08T18:48:32Z〜2026-12-08T19:56:11Z。全段の終了コードは0。
- 関数の実測には、判定側で新しく書いたプローブ（スクラッチ領域の `probe79.py`、リポジトリには入れていない）を使った。プローブは出荷用 office-mcp を stdio で起動し、`sheet_get_range(values="computed")` で式を評価する。

## 2. 関数仕様の確定（検証項目1）

- `docs/FORMAT_SPEC.md` 4.5 に「コア関数（D-033、第79バッチで30個に確定）」の節がある。
  - 表は30行。内訳は、既存の20個（SUM〜LOOKUP と SUMIF / COUNTIF）と、追加の10個（IFERROR / SUMIFS / COUNTIFS / ABS / INT / LEFT / RIGHT / MID / LEN / EOMONTH）。
  - 各行には、引数・結果・端数処理・空とエラーの境界が書かれている。
  - 共通規則として、十進の有理数で正確に計算すること、エラー種別（`invalid_formula`・`type_mismatch`・`unresolved_reference`）、ROUND 系の桁の範囲、文字数を Unicode スカラー値で数えること、条件の書式が明記されている。
- 第11章の旧項目4「数式関数の完全な一覧と各関数の端数・エラー仕様」は削除され、「第79バッチで4.5に確定し、完了とした」という注記がある。
- 未実装の13個（AVERAGE / COUNT / COUNTA / MIN / MAX / AND / OR / NOT / CONCAT / TEXT / DATE / TODAY / LOOKUP）は、各行に「（実装待ち）」と書かれている。冒頭では「現行評価器でこれらを呼んだ時点の応答は `unsupported`」と、仕様と実装待ちの状態を併せて書いている。
- 指定の意味論について、仕様の記述と実装の実測を照らし合わせた。

| 意味論 | 仕様の記述 | 判定側の実測 |
|---|---|---|
| ROUND は 0 から遠い側へ丸める | `ROUND(2.5,0)=3`、`ROUND(-2.5,0)=-3` | 3、-3 |
| ROUNDDOWN は 0 方向、INT は床関数 | `ROUNDDOWN(-1.5,0)=-1`、`INT(-1.5)=-2` | -1、-2（ROUNDUP(-1.1,0)=-2 も一致） |
| SUMIFS / COUNTIFS は AND で、条件の書式は SUMIF / COUNTIF と共通 | 「同じ条件判定を使う」 | 下の3節 |
| IFERROR はエラーのときだけ代替を返す | 0・false・空文字列・null は成功値 | `IFERROR(0,1/0)=0`、`IFERROR(false,9)=false`、`IFERROR("",9)=""`、`IFERROR(1/0,"fb")="fb"` |
| EOMONTH の月末（うるう年を含む） | 2000年2月は29日、1900年2月は28日 | `EOMONTH("2000-02-10",0)=2000-02-29`、`("1900-02-10",0)=1900-02-28`、`("2024-01-31",1)=2024-02-29`、`("2023-02-10",0)=2023-02-28` |
| 未知関数は未評価として保持 | 「未知関数の保持」の段落 | 4節 |

## 3. 追加10関数と条件集計（検証項目2・3）

### 実装前の状態

起点 `46aaa11` の `parser.rs` の関数分岐を読んだ。評価する関数は IF、SUM、COUNTIF、SUMIF、ROUND、ROUNDDOWN、ROUNDUP の7個だけで、ほかの名前は `unsupported` を返す。掲載済み20個のうち13個が未評価という WORKLOG の記録は、この内容と一致する。追加の10個はどれも分岐になかったので、二重実装は起きていない。

### 判定側の実測

出荷用 office-mcp（SHA-256 `066f6941…77fb`）で測った。判定側の表 T（text・number・currency・bool の4列×5行。空セル、負数、小数、空文字列、大文字・小文字違いを含む）と、空の表 U を作った。そこにレイアウトのセル95個を置いて評価し、95式すべてが期待値どおりだった。主な結果は次のとおり。

| 区分 | 式 → 結果 |
|---|---|
| ABS / INT | `ABS(-2.75)=2.75`、`ABS(0)=0`、`INT(3)=3`、`INT(0.999)=0`、`ABS("x")`→type_mismatch、`INT(true)`→type_mismatch、`ABS(1/0)`→div_by_zero |
| IFERROR | `IFERROR(1/0,1/0)`→div_by_zero（代替のエラーは伝播）、`IFERROR(PLUGIN_X(1),2)`→unsupported、`IFERROR(1/0,PLUGIN_X(1))`→unsupported、`IFERROR(ABS("x"),4)=4`、`IFERROR(T.nosuch,4)=4`、小文字の `iferror` も評価される |
| SUMIFS / COUNTIFS | `SUMIFS(T.金,T.数,">=100")=60`、`SUMIFS(T.金,T.数,">=100",T.可,true)=10`、`SUMIFS(T.金,T.数,">=100",T.可,"=false")=50`、`COUNTIFS(T.数,">=99.5")=3`、`COUNTIFS(T.数,">=99.5",T.名,"A")=1`、`COUNTIFS(T.数,">=100",T.数,"<=100")=2`、空の表は `SUMIFS(U.v,U.v,1)=0`、`COUNTIFS(U.v,">0")=0`。条件の不足（`COUNTIFS(T.数)`、`SUMIFS(T.金)`）→invalid_formula、別の表の混在→range_mismatch、文字列の合計列→type_mismatch |
| SUMIF / COUNTIF の既存の等値比較 | `SUMIF(T.数,100,T.金)=60`、`COUNTIF(T.数,100)=2`、`COUNTIF(T.名,"a")=1` と `COUNTIF(T.名,"A")=1`（大文字・小文字を区別）、`COUNTIF(T.名,1)`→type_mismatch、演算子のない `COUNTIF(T.数,"100")`→type_mismatch（従来どおり文字列のまま扱う） |
| 比較演算子の追加 | `COUNTIF(T.数,">=1e2")=2`、`COUNTIF(T.数,"<0")=1`、`COUNTIF(T.数,"=99.5")=1`、`COUNTIF(T.数,"=0.1")=0`、`SUMIF(T.数,">99.4",T.金)=80`、`COUNTIF(T.名,"<>A")=3`（null は不一致）、`COUNTIF(T.名,">=B")=2`、`SUMIF(T.可,"<>false",T.金)=10`、`COUNTIF(T.数,">=abc")`→type_mismatch、`COUNTIF(T.可,">true")`→type_mismatch |
| LEFT / RIGHT / MID / LEN | `LEFT("𠮷野家",1)="𠮷"`、`LEFT("abc")="a"`、`RIGHT("abc")="c"`、`RIGHT("abc",5)="abc"`、`RIGHT("東京都",2)="京都"`、`LEFT("abc",0)=""`、`MID("abcdef",3,2)="cd"`、`MID("abc",5,1)=""`、`MID("abcdef",2.9,1.9)="b"`、`LEN("")=0`、`LEN("𠮷")=1`。`LEFT("abc",-1)`、`MID("abc",0,1)`、`MID("abc",1,-1)`→invalid_argument。`LEN(1)`、`LEN(true)`→type_mismatch。`LEN(1/0)`、`LEFT(1/0,1)`、`MID("abc",1/0,1)`→div_by_zero |
| EOMONTH | `EOMONTH("2024-03-31",-1)=2024-02-29`、`("2023-01-15",-1.9)=2022-12-31`（月数は 0 方向に切り捨て）、`("2023-01-15",13)=2024-02-29`。`("",0)`、`("2023-02-30",0)`、`("2023-1-5",0)`、`("9999-12-01",1)`→invalid_date。`(1,0)`→type_mismatch、`("2024-01-31",1/0)`→div_by_zero |

### 条件集計の妥当性（検証項目3）

- 4つの条件集計は、`aggregate.rs` の `Criterion` を共有する。演算子の解釈・型の検査・比較が同じ1か所にあるので、SUMIF / COUNTIF と SUMIFS / COUNTIFS で条件の意味がずれることはない。
- 演算子のない条件の扱いは、起点の `criterion_type` と `v != *test` と同じ判定になっている。
  - 数値は厳密な等値で比べる。
  - 文字列は完全一致で比べる。
  - null は飛ばす。
  - 型が合わなければ type_mismatch。
- 数値の右辺は十進数として正確に比較される。2進の浮動小数に変換されない（`"=0.1"` が 0.1 以外に一致しない、`">=1e2"` が 100 を含む）。
- 起点で type_mismatch だった `">=100"` 形式が評価されるようになった点は、仕様 4.5「条件の書式」に明記された拡張で、既存の等値比較の結果は変わらない。製品 release の既存283件（SUMIF / COUNTIF の既存試験を含む）もすべて成功した。

### 常設試験

`crates/office-core/tests/forms/formula_functions.rs` に15件が追加された。
- 10件は、各新関数ごとの通常例と境界例。負数（`INT(-1/3)`、`ABS(-9007199254740993.25)`、`COUNTIFS(明細.数量,-2)`）、空セル、`1/0` のエラー伝播、不正な引数を含む。
- 5件は、共通の比較、表の混在、未知関数の往復、表の行内評価、循環を読む順序。
- 製品 release の結果に、15件の `formula_functions::…` がすべて `ok` として出ている。

## 4. 未知関数の保持と IFERROR の循環（検証項目2・4）

- 未知関数: `PLUGIN_X(T.数)` と `AVERAGE(T.数)`（実装待ち）は `unsupported`。`IF(true,1,PLUGIN_X(1))=1` となり、選ばれなかった枝は評価されない。
  - 95式すべてについて、評価の前に保存値を読み、`= 式` のままであることを確かめた。
  - 次に、`sheet_append_rows`（base_revision 1）でファイルを書き直させた。書き直しの後も、保存値・ファイル上のレイアウトのセル（循環用の2セルを含む97セル）が、元の式文字列と全件一致した。
- 循環: `Y1 = IFERROR(Y2, 5)`、`Y2 = IFERROR(Y1, 7) + 0` を置いた。実装者の例とは別の値で、判定側が組んだもの。

| 読み方 | Y1 | Y2 |
|---|---:|---:|
| Y1 だけを読む | 7 | — |
| Y2 だけを読む | — | 5 |
| Y1:Y2 の範囲で読む | 7 | 5 |

  - 各セルから評価したときの期待値は、Y1 → Y2 → Y1 が循環して Y2=7、Y1=7。Y2 → Y1 → Y2 が循環して Y1=5、Y2=5。範囲読みでも、先に計算した Y2=7 が再利用されていない。
  - コードでは、`Evaluator::cell` が根の評価ごとに `saw_cycle` を初期化する。循環を見た評価の後は、成功値をキャッシュしない。循環を見る前に完了したセルの値は循環に依存しないので、キャッシュしても正しい。
  - 修正前のバイナリでの不一致は、判定側では再ビルドして再現していない。修正後の一致と、修正の論理が正しいことを確かめた。

## 5. 回帰（検証項目5）

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 298 | 0 | 0 | 結果行20個の合計。measured と filtered out は0。`--list` も298件。追加の `formula_functions` 15件を含む |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| 共同編集 | 79 | 0 | 0 | |
| ワークフローサービス（`unittest discover`、出荷用 office-mcp と office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 926.690s`、`OK`。skip なし |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 公開スキーマ・台帳（`node --test crates/office-core/tests/*.test.cjs`） | 2 | 0 | 0 | cancelled・skipped・todo は0 |
| 合計 | 433 | 0 | 0 | 第78の418件から +15 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了コード0、出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了コード0、警告0件。
- HTTP スモーク（`smoke.py`）：終了コード0。
- 判定側で新しくビルドした release バイナリ3本の SHA-256 は、実装側の `target/batch79/log/release-bins.sha256` と一致した（office-mcp `066f6941…77fb`、office-inspect `3ca26c27…fb3`、office-web `30d2a3b6…7b2`）。回帰の後の `sha256sum -c` でも3本とも OK だった。
- 実装者の `regression-summary.json`（433件、各内訳）とも一致した。

## 6. WORKLOG と push（検証項目6）

- WORKLOG の第79バッチの節には、次の記録がそろっている。数値は判定側の実測と矛盾しない。
  - 確定リスト30個と、採用理由の表。
  - Neon 調査の47個に対して、30個枠を優先したこと。
  - 実装前の実測：既存20個のうち7個は値が得られ、13個は `unsupported` だったこと。追加10個は実装済み0・新規10、`">=100"` は type_mismatch だったこと。
  - IFERROR の循環の修正と照合値。
  - 回帰の表（433件、fmt 差分0、clippy 警告0）。
  - 見送った次候補（VLOOKUP / XLOOKUP / INDEX / MATCH、SUBTOTAL / SUMPRODUCT、VALUE / FIND / SUBSTITUTE / TRIM、YEAR / MONTH / DAY、IFS、ISBLANK / ISNUMBER / ISERROR）を、理由つきで要確認に残したこと。
  - LOOKUP の名称・意味論を判断待ちとしたこと。
  - D-013 独立判定を手配待ちとしたこと。
- push の三者一致：判定開始時と、本記録を書く直前に確かめた。`git ls-remote origin refs/heads/main`、`origin/main`、クローンの HEAD が、いずれも `35d22b1fc03fa8c992d27dd956160edac65199d3` だった。

## 7. 留意（判定には影響しない）

1. **IFERROR が構文エラーも代替する：** `IFERROR(1+,0)` は 0 を返した。一方、`IFERROR(1)`（引数の不足）は invalid_formula を返す。第1引数の中で起きた構文エラー（`invalid_formula`）も、`formula_error` の一種として代替値に置き換わる。仕様 4.5 は IFERROR を「計算エラーのとき」としていて、invalid_formula を計算エラーに含めるかは書いていない。Excel は、この種の式を入力の時点で受け付けない。式の書き誤りが IFERROR に隠れないように、構文エラーは代替の対象から外すか、仕様に明記するかを検討するとよい。
2. **REQUIREMENTS.md の要確認一覧が古い：** `docs/REQUIREMENTS.md` 171行は、別紙1 第11章の残件として「数式関数の完全仕様」をまだ挙げている。本バッチで閉じた残件なので、表記の更新が必要。また FORMAT_SPEC の改訂履歴は v0.1 のままで、4.5 の確定と第11章の番号の振り直し（旧5 → 4）が記録されていない。
3. **空セルの扱いが関数ごとに違う：** ABS / INT は空セルに `null` を返し、ROUND 系は空セルを型違いにする。LEN は空セルを 0 とし、EOMONTH は空セルを型違いにする。いずれも仕様の表に明記されたとおりの挙動だが、関数ごとの違いを利用者向けの説明で示すとよい。
4. **循環を見た後のキャッシュ停止：** 根の評価で一度でも循環を検出すると、その評価が終わるまで後続のセルの値もキャッシュしない。正しさには影響しないが、大きな表で循環が残っていると、再計算の量が増えうる。
5. **対象外の確認：** 掲載済み13個の未実装、LOOKUP の改名、TEXT の書式、見出し level の既定値、MCP `doc_insert_block` の属性補完、見送った次候補は、指示どおり判定の対象にしていない。いずれも WORKLOG の要確認に残っていることを確かめた。
