# 第94バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `4af7911f929fceb40c3c80c8df7b04009e162972`（第94バッチ実装）
  - 起点は第93独立判定 OK の記録 `fdd9b26fe22294943a182b90be61fbdc7bb38f90`
- 物差し:
  - 監督側の指示書 `target/batch94/INSTRUCTIONS.md`（共有ツリー）
  - 第93判定書 `docs/REVIEW_BATCH93.md` の留意1〜3
  - 判定指示書 `target/batch94/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch94/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**表示を検証できる状態に整えたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `fdd9b26` は `4af7911` の親。差分は主張どおり4ファイルで、製品コード・依存・ビルド設定の変更は0件。第93節までの WORKLOG 1,095,136 B は SHA-256 `6d790763…e545` のままバイト不変 |
| 2. 留意1（終了値2） | **満たす** | `cargo` を PATH から外した `regenerate` は終了2、traceback 0。存在しない MinGW・ローダー・作業ディレクトリの親、複製元の欠落、フォント不足、索引ファイル不在も、すべて終了2・traceback 0。改変索引は1。正常系は空キャッシュのオンラインで終了0・23/23 一致。`verify` は差分なしで0、改変で1と差分一覧。誤って0を返す経路はコード上もない |
| 3. 留意2（手順書） | **満たす** | 手順書のコマンド（`NOTICE_CLONE` の取得、`merge-base --is-ancestor 5912cb2 HEAD`、`test -f`、`verify`）を文字どおり実行し、いずれも終了0だった。`0c79142` にはドリフト検知ツールも索引もないことを確認し、手順書の区別は実態と合っている |
| 4. 留意3（索引） | **満たす** | `fdd9b26` と `4af7911` の索引を JSON で比べ、異なるキーは `description` だけ（`--verify`→`verify` の置換のみ）。23件・3,785,504 B・`1767a73d…` は不変。索引は 6,104 B・`b295b0d2…947be`。`verify` で実物3系統と23/23一致した |
| 5. 回帰 | **満たす** | 497件すべて成功（失敗0・無視0）。テスト名は第93判定側・第94実装側の実行と一致。fmt は3構成で差分0 B、clippy は6構成（Windows GNU 2構成を含む）で警告・エラー0。HTTP スモークは4文書で通過。19段階すべて終了0 |
| 6. 記録と push | **満たす** | WORKLOG 第94節の数字は判定側の実測と一致した。対象外の項目と第93留意4は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §8 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/projects/ai-native-office-suite-checker94`
  - GitHub main から新規に作成した。既存の checker94 クローン、判定側出力先、`docs/REVIEW_BATCH94.md` はいずれもなかった。
- 開始時の状態（2026-12-11T02:46:46Z、`/tank/userdata/codex-tmp/checker94-out/start.txt`）:
  - `ls-remote`・fetch 後の `origin/main`・HEAD は、いずれも `4af7911f929fceb40c3c80c8df7b04009e162972`。
  - 作業ツリーの差分は0件。
  - 1分負荷は 16.13 で、上限を超えていた。このため、軽い照合（差分・索引・終了値）を先に進め、重い回帰は負荷ゲートの後に回した（§6）。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを一切実行していない。実装側の `target/batch94/` と第92同梱品 `target/batch92/packaging/` は読み取りだけに使った。
- 祖先関係: `4af7911^` は `fdd9b26fe22294943a182b90be61fbdc7bb38f90`。`git merge-base --is-ancestor` も終了0。
- `git diff --numstat fdd9b26 4af7911` は主張どおり4ファイル。
  - WORKLOG.md +55/−0
  - docs/THIRD_PARTY_NOTICES_INDEX.json +1/−1
  - docs/WINDOWS_CROSS_BUILD.md +21/−4
  - tools/check_notices_drift.py +20/−3
- 4ファイルの差分は全件読んだ。`crates/`・`services/`・`experiments/`・`Cargo.toml`・`Cargo.lock` に差分はない。3つの lockfile は `5912cb2` から不変。
- WORKLOG の前提: `fdd9b26` の WORKLOG.md は 1,095,136 B、SHA-256 `6d790763e22c6cbf1fd247047ba3df8ac2a423033b6b59c7047330086acee545`。`4af7911` の先頭 1,095,136 B は、これと `cmp` でバイト一致した。削除行は0件。
- 修正後の検査値は WORKLOG の記載と一致した。
  - `tools/check_notices_drift.py`: 6,652 B・`fbe36691…714a`
  - 索引: 6,104 B・`b295b0d2…947be`
- ログ: `/tank/userdata/codex-tmp/checker94-doc/step-diff.log`

## 2. 留意1: 生成失敗をすべて終了値2に

### コード

- `regenerate()` は `_regenerate()` の全体を `try/except Exception` で包む。`except` 節は、例外を `regeneration failed: <型>: <内容>` の1行（改行は空白に置換）にして標準エラーへ出し、2を返す。
- 外部コマンドの標準エラーは捕捉する。非0終了なら、最後の空でない1行を理由として添えて2を返す。成功したときは、捕捉した標準エラーをそのまま書き出す。
- 0 を返せるのは `compare()` の結果だけで、`compare()` は差分が1件もないときに限って0を返す。例外が起きた経路は2になり、0や1にはならない。`verify` の経路は変わっていない。

### 実測

判定側の実測は `/tank/userdata/codex-tmp/checker94-doc/exit-tests.log` と `exit/*.{out,err,rc}`（スクリプト `checker94-scripts/exit-tests.sh`）。02:48〜02:49Z、負荷 16.9〜20.1。いずれも軽い処理で、ネットワークは crates.io の索引更新だけ。

- 複製元欠落・フォント不足・索引改変の3件は、`git archive 4af7911` で作った判定側のリポジトリ複製で測った。複製内のツールが本体と `cmp` で一致することも確認した。
- 「traceback」は、標準出力と標準エラーに含まれる `Traceback` の行数。

| 実測 | 終了値 | traceback | 出力（要旨） |
|---|---:|---:|---|
| `cargo` を PATH から外す（`env PATH=/usr/bin:/bin`、第93判定の留意1と同じ条件） | **2**（第93は1） | 0 | `regeneration failed: FileNotFoundError: … 'cargo'` |
| 存在しない MinGW を指定 | 2 | 0 | `python3 windows_native_notices.py exited 1: FileNotFoundError: …copyright` |
| 存在しないローダーを指定 | 2 | 0 | `… exited 1: FileNotFoundError: …no-such.dll` |
| 存在しない作業ディレクトリの親 | 2 | 0 | `FileNotFoundError: …no-such-parent/notices-drift-…` |
| 複製から `crates/office-pdf/assets/CC0-1.0.txt` を削除（複製元の欠落） | 2 | 0 | `FileNotFoundError: …CC0-1.0.txt` |
| 複製から `NotoSansCJKjp-Bold.otf` を削除（件数違い） | 2 | 0 | `ValueError: expected 5 fonts, found 4` |
| 存在しない `--index` で `regenerate` | 2 | 0 | `FileNotFoundError: …no-such-index.json` |
| `gaps.tsv` の SHA-256 を改変した索引の複製で `regenerate` | 1 | 0 | `CHANGED crates/gaps.tsv` 1件 |
| `regenerate`（キャッシュ再利用） | 0 | 0 | 23/23 一致 |
| `verify` 第92ステージ／判定側 ZIP 展開／実装側 NSIS 展開 | 0／0／0 | 0 | 各23/23 一致 |
| `verify` 複製の `native/gcc-COPYING3` に1バイト追加 | 1 | 0 | `CHANGED` 1件（35,147→35,148 B） |
| `verify` 複製から `LICENSE` を削除し、`EXTRA.txt` を追加 | 1 | 0 | `EXTRA` と `MISSING` の2件 |

正常系は空キャッシュから再実行した。ログは `checker94-doc/regen-empty.log`、02:47Z ごろ。

- 終了0、23/23 一致、traceback 0。
- Cargo home は crate 522件・791,938,544 B、補完原文は20件・9,140,507 B。第93と同値。
- 再生成物は `checker94-doc/regen-work/notices-drift-xohrla7m/`。

## 3. 留意2: 検証用クローンの明記

ログは `checker94-doc/literal.log`。

- 手順書の「第三者表示の固定索引と配布時の検証（第93）」に、次の4点が明記されている。
  - 検証とドリフト検知には、`tools/check_notices_drift.py` と索引を含むコミット（`5912cb2` 以降）のクローン `NOTICE_CLONE` を使う
  - `0c79142` にはこの2ファイルがない
  - 第92再現手順の `B89_CLONE` は `0c79142` のまま変えない
  - したがって両者は別のクローンにする
- `regenerate` の例と終了値表も `NOTICE_CLONE` に合わせてある。
- 実態の確認: `git ls-tree 0c79142 tools/` は `windows_native_notices.py`・`windows_notices.py` の2本だけで、`docs/THIRD_PARTY_NOTICES_INDEX.json` もない。`git cat-file -e 0c79142:tools/check_notices_drift.py` は128（存在しない）。手順書の記述と合っている。
- 文字どおりの実行: `NOTICE_CLONE` だけを判定側の領域に置き換え、ほかは手順書のとおりに実行した。結果は次のとおり。
  - `git clone --branch main --single-branch …`: 終了0、HEAD は `4af7911`
  - `merge-base --is-ancestor 5912cb2 HEAD`: 0
  - `test -f …` の2件: 0
  - `cp -a "$source_licenses" "$stage/licenses"`（新しい `stage`）の後の `verify`: 0・23/23 一致
- 第92の再現手順の `B89_CLONE` 固定（`0c79142`）は書き換えられていない（差分で確認）。

## 4. 留意3: 索引の説明文

- `git show fdd9b26:docs/THIRD_PARTY_NOTICES_INDEX.json` と作業ツリーの索引を JSON として比べた。異なるトップレベルのキーは `description` だけだった。
- 旧 `description` の `--verify` を `verify` に置き換えた文字列は、新 `description` と完全一致した。
- `description` を除いた全体（`snapshot_of`・`count`・`total_bytes`・`sha256sums_sha256`・`files` 23件）は等しい。値は23件・3,785,504 B・`1767a73d08bd68ec514bafaf0632b6acd09907aa77e9fe14cc7e7e0306fef707`。
- 索引は 6,104 B・SHA-256 `b295b0d2c9598057674f7f0ef5ffe702745083dc647fa9ae01d5fca1ffd947be`。WORKLOG と一致した。
- 実物との一致は、修正後の索引による `verify` で裏を取った（§2）。第92ステージ、判定側で ZIP から新たに展開した `licenses/`、実装側の NSIS 展開物の3系統で、23/23・終了0。

## 5. 記録の照合

- WORKLOG 第94節の数字は、判定側の実測と照合して一致した。
  - 終了値表の9行
  - ツール・索引のバイトと SHA-256
  - 前提の 1,095,136 B・`6d790763…`
  - 回帰の内訳
- 実装側の記録 `target/batch94/drift/*.rc` も同じ値だった: nocargo 2、bad-mingw 2、bad-work-parent 2、missing-copy 2、font-count 2、regen-match 0、regen-tampered-index 1、verify 3系統 0、verify-tampered 1。
- 回帰ログ19段の rc はすべて0。開始時負荷は 6.92〜15.97、終了時の最大は 19.46。いずれも WORKLOG と一致した。
- 実装側の照合票 `target/batch94/push-verification.json` は、`4af7911` での三者一致を記録している。判定側の開始時の実測とも一致した。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成
  - 第93判定の留意4（表示内容の許諾適合・送付可否）は、担当者・法務の確認事項として残ると明記されている
  - 手順書の「送付前の要対応と実機確認」表と、Windows 実機「いずれも未実施」の記述は変わっていない
- 第94の追加分に、「表示を整えた」ことを「送付してよい」と読み替える記述はない。

## 6. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker94-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker94 専用）
- 期間: 2026-12-11T02:51:06Z〜04:14:27Z（クロス clippy を含む）
- 負荷ゲート: 各段の開始前に dev-01 の1分負荷を確認し、16を超えている間は1分ずつ待った。待ちは計19回（`logs/gate.txt`）。打ち切り（240分）には達していない。各段の開始時負荷は13.41〜15.87で、すべて16以下。終了時の最大は22.19（desktop-gui-clippy）。再試行は0回

| 区分 | 件数 | 結果 | 第93判定側との名前差分 | 第94実装側との名前差分 |
|---|---|---|---|---|
| product（release テスト） | 360 | 成功360 | 0 | 0 |
| desktop（GUI あり） | 6 | 成功6 | 0 | 0 |
| desktop（GUI なし） | 6 | 成功6 | 0 | 0 |
| collab | 79 | 成功79 | 0 | 0 |
| service（Python unittest） | 39 | `Ran 39`・`OK`、失敗・エラー・skip 0 | 0 | 0 |
| browser（node） | 5 | 成功5 | 0 | 0 |
| schema-js（node） | 2 | 成功2 | 0 | 0 |
| **合計** | **497** | **成功497・失敗0・無視0** | | |

- `product-list` が数えたテストは360件で、release 実行の360件と一致した。
- fmt: product・desktop・collab の `cargo fmt --check` はいずれも終了0、出力0 B。
- clippy（`-D warnings`）: product・desktop GUI あり・desktop GUI なし・collab・Windows GNU クロスの product と desktop の6構成で、いずれも終了0、警告・エラー0。
- HTTP スモーク: `weekly-report.jmd`・`invoice.jsheet`・`proposal.jslide`・`empty-notes.jslide` の4文書で、編集後の取得が200、内容が不変。
- 判定側でビルドした実行ファイルの SHA-256（`runtime/SHA256SUMS`、参考値）:
  - `office-mcp` `02944c33145f16618d43b847fc05ad3561a22a086440e87dfbce235dba143690`
  - `office-web` `354ac00462587387333ba7df6ba15d2b2d7560b440570f9eb50c0f3ad494056f`
  - `office-inspect` `d8035ff948393dce17173ad9c370aff35161466bdec643fd7ec8962903b71167`
  - 実装側の値とは異なる。ビルド環境のパスなどが入るためで、ベータ配布物の検査値（第93判定で照合済み）とは別物。本判定の根拠には使っていない。
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・第93判定側ログ・第94実装側ログを比較）。各段の開始・終了時刻と負荷は `logs/*.start`・`*.end`・`*.load-start`・`*.load-end`。

## 7. 判定書作成前の三者一致

- 2026-12-11T04:15:03Z（負荷18.24）に確認した（`checker94-out/prepush.txt`）。
- `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `4af7911f929fceb40c3c80c8df7b04009e162972` だった。
- 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH94.md` だけ。リモートの main に `docs/REVIEW_BATCH94.md` はなかった。

## 8. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH94.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker94-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **`verify` の入力異常は、まだ traceback・終了1になる。**
   - 第94の修正対象は `regenerate` で、`verify` は対象外だった。
   - 再現: `python3 -B tools/check_notices_drift.py --index /存在しない.json verify DIR` は `FileNotFoundError` の traceback を出し、終了1になる（`checker94-doc/exit/verify-index-missing.*`）。
   - この場合、「差分あり」の1と区別できない。ただし0を返すことはなく、配布時の検証が誤って通る経路ではない。
   - `verify` 側でも、索引の読み込み失敗を2（または別の値）に分けることを勧める。
2. **配布時検証の `cp -a "$source_licenses" "$stage/licenses"` は、文字どおりには追えない場合がある。** 第93からの既存の記述で、留意2の修正範囲外。
   - `$source_licenses` は手順書のどこでも定義されていない。直前の文章で「第92の保管個体（ZIP の `licenses/`、または `target/batch92/packaging/stage/licenses`）」と説明されるだけ。
   - 梱包手順（手順書196行）は `$stage/licenses` を先に作る。その後でこの `cp -a` を実行すると、`$stage/licenses/licenses/` に入れ子で複製される。
   - 判定側の再現（`checker94-doc/literal.log` の case B）: `verify` は `0/23`・46件の差分で終了1。結果は安全側に倒れる（誤って通らない）。
   - `source_licenses` の定義例と、複製先が空であることの前提（または `cp -a "$source_licenses/." "$stage/licenses/"`）を書き足すことを勧める。
3. 第93判定の留意4（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker94-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker94-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`、`logs/gate.txt`
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 差分・終了値・手順書・索引: `/tank/userdata/codex-tmp/checker94-doc/`
  - ログ: `step-diff.log`・`regen-empty.log`・`exit-tests.log`・`literal.log`
  - 生成物: `exit/`・`regen-work/`・`literal/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker94-scripts/`（`env-drift.sh`・`regen-empty.sh`・`exit-tests.sh`）。集計は第93判定側の `checker93-scripts/count.py` を使った
