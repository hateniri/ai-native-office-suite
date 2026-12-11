# 第97バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `35dc7a2a4d640e5c353a84c7eadeeac0f297a671`（第97バッチ実装）
  - 起点は第96独立判定 OK の記録 `2d9fe2800d4264e8c10f2a93e75892f82acdfe18`
- 物差し:
  - 監督側の指示書 `target/batch97/INSTRUCTIONS.md`（共有ツリー）
  - 第96判定書 `docs/REVIEW_BATCH96.md` の留意1・2
  - 判定指示書 `target/batch97/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch97/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**検証ツールの判定を厳しくしたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `2d9fe28` は `35dc7a2` の親。差分は主張どおり3ファイル（WORKLOG +68/−0、手順書 +4/−1、ツール +40/−15）。製品コード・依存・ビルド設定・索引の変更は0件。第96節までの WORKLOG 1,116,850 B は SHA-256 `9c9cbfd6…1812` のままバイト不変 |
| 2. 留意1の修正 | **満たす** | 入れないサブディレクトリ（`native/` を `644`・`444`、`crates/` を `644`、2階層下を `644`）、改変・欠落・リンクとの重なり、検証先そのものを `644`・`444` にした10件は、すべて終了2・traceback 0・理由1行。0を返す例はない。修正前の本体では、サブディレクトリの `644` は1だった。`regenerate` は最後に同じ `compare`（同じ `scan`）を通る。権限は各実測の直後に戻し、残りがないことも確認した |
| 3. 留意2の修正 | **満たす** | 23件そろった複製に置いたディレクトリへのリンク、ファイルへのリンク、壊れたリンク、内部ディレクトリへのリンク、自分を指すリンク、サブディレクトリ内のリンク、FIFO は、すべて `EXTRA` で終了1。索引のファイルをリンクや FIFO に置き換えた場合は `NOTFILE` で終了1。索引のディレクトリ `native` をリンクに置き換えた場合は `EXTRA` と `MISSING` 12件で終了1。修正前の本体で測った同種の4種類は、いずれも終了0だった |
| 4. 終了値区分の維持 | **満たす** | 第92ステージ・ZIP 展開先・NSIS 展開先は0（23/23）。1バイト改変・欠落・余分・空ディレクトリは1。索引の欠落・読めない・壊れた JSON・空・項目不正・重複、検証先の欠落・ファイル、読めないファイル（索引内・索引外）、`000`・`311` のディレクトリ（検証先そのもの・サブディレクトリ・改変との重なり）は2。`regenerate` は一致で0、改変索引で1。traceback はすべて0 |
| 5. 手順書と説明文 | **満たす** | 手順書の追記（入れない→2、リンク・特殊ファイル→`EXTRA`/`NOTFILE` で1）と、ツール冒頭の説明文は実挙動と一致した |
| 6. 回帰 | **満たす** | 497件成功・失敗0・無視0。試験名は第96判定側・第97実装側と一致。fmt 3構成で差分0 B、clippy 6構成（Windows GNU 2構成を含む）で警告0、HTTP スモーク4文書通過、19段すべて終了値0 |
| 7. 記録と push | **満たす** | WORKLOG 第97節の数字は判定側の実測と一致した。対象外の項目と第96判定の留意3は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §9 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/codex-tmp/checker97-source`
  - GitHub main から新規に作成した。既存の checker97 クローン、判定側出力先、`docs/REVIEW_BATCH97.md` はいずれもなかった。
- 開始時（2026-12-11T14:59:18Z、1分負荷9.64）: `git ls-remote`、fetch 後の `origin/main`、クローンの `HEAD` はいずれも `35dc7a2a4d640e5c353a84c7eadeeac0f297a671`。作業ツリーの変更0件（`checker97-out/start.txt`）。
- `35dc7a2^` = `2d9fe2800d4264e8c10f2a93e75892f82acdfe18`。`merge-base --is-ancestor` も終了0。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを実行していない。`target/batch97/` と `target/batch92/packaging/` は読むだけにした。
- 環境: `CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`。`TMPDIR` とキャッシュは checker97 専用領域。sudo・システム全体への導入・ライセンスへの同意・秘密情報の使用はなし。
- 差分（`checker97-doc/step-diff.log`）は3ファイルで、全件読んだ。
  - `Cargo.toml`・`Cargo.lock`（ワークスペースと各 crate）と索引 `docs/THIRD_PARTY_NOTICES_INDEX.json`（6,104 B）は変わっていない。
  - WORKLOG の削除行は0。`2d9fe28` の版は 1,116,850 B・`9c9cbfd61effda2e0a353840bae26a818177df74658e911828bd6f4f06031812`。新しい版の先頭 1,116,850 B も同じ SHA-256。新しい版は 1,125,388 B・`30f6cd7e…e6dc3e6`。
  - ツール: 10,087 B・`1011a968f4c095ba73f021dc14e77c0ecb40d5aa034ec9d89104609a34bb71a8`。手順書: 46,442 B・`e2f98191e38574a7c7534875a2cd5c2ae6d6c12d1a05087654ab09d6689282b2`。いずれも WORKLOG の記載と一致した。

## 2. コードの確認

- 第96の `list_files`（`os.walk` と `Path.is_file()`）は `scan` に置き換えられた。
- `scan` の動き:
  - `os.walk(directory, onerror=raise_walk_error)` で走査する。`followlinks` は既定の False で、リンク先のディレクトリには入らない。
  - 各階層のディレクトリ名とファイル名のすべてを `os.lstat` で調べる。`OSError` は飲み込まない。
  - 種類は `stat.S_ISLNK`・`S_ISREG`・`S_ISDIR` で判定する。リンクと、通常ファイルでもディレクトリでもない項目は `others` に、通常ファイルは `files` に入る。
- 入れないディレクトリ（`644`・`444`）の場合: 名前の一覧は取れるが、中の項目の `os.lstat` が `PermissionError` を出す。`run_verify` の例外処理で1行の理由と終了値2になる。一覧を取れないディレクトリ（`000`・`311`）は、従来どおり `onerror` で2になる。
- `compare` の動き:
  - `others` にあるパスを先に判定する。索引にあれば `NOTFILE`、なければ `EXTRA` として差分に数える。リンク先は読まない。
  - 一致件数 `matched` は、実際にバイト数と SHA-256 が一致した件数だけを数えるように変わった（従来は差分行から逆算していた）。
- 0を返すのは差分0件のときだけで、索引の全件（1件以上）が通常ファイルとして一致し、リンク・特殊ファイル・余分なファイルがない場合に限られる。
- `regenerate` も最後に同じ `compare` を通る。生成先は新しく作る作業ディレクトリなので、権限やリンクの異常は通常は起きない。異常があっても、同じ `scan` が同じ区分を返す。

## 3. 留意1の修正（入れないディレクトリ）

判定側の実測（`checker97-doc/exit-tests.log`、各ケースの出力は `checker97-doc/exit/*.{out,err,rc}`）。

- 複製は、判定側が第92 ZIP から `unzip` で取り出した `licenses` から毎回作り直した。
- Python 3.14.4。

| ケース | 終了値 | traceback | 標準エラー |
|---|---:|---:|---|
| `native/` を `chmod 644` | 2 | 0 | 1行 `PermissionError: … native/mingw-COPYING` |
| `native/` を `chmod 444` | 2 | 0 | 1行 |
| `crates/` を `chmod 644` | 2 | 0 | 1行 |
| `LICENSE` を1バイト改変し、`native/` を `644` | 2 | 0 | 1行 |
| `native/gcc-COPYING3` を1バイト改変し、`crates/` を `444` | 2 | 0 | 1行 |
| `LICENSE` を削除し、`native/` を `644` | 2 | 0 | 1行 |
| `native/` にリンクを置き、`native/` を `644` | 2 | 0 | 1行 |
| `native/deep/`（索引外のファイル入り）を `644` | 2 | 0 | 1行 |
| 検証先そのものを `644` | 2 | 0 | 1行 |
| 検証先そのものを `444` | 2 | 0 | 1行 |

- 修正前の本体（`2d9fe28`、`92abcc29…5883`）で同じ `native/` を `644` にすると、終了1・`11/23`だった（`exit-tests.log` 末尾）。修正の効果を確認できた。
- 実測のたびに権限を戻し、最後に読めない項目・入れないディレクトリが0件であることを確かめた。

## 4. 留意2の修正（リンクと特殊ファイル）

| ケース（23件そろった複製に追加・置換） | 修正後 | 出力 | 修正前（`2d9fe28`） |
|---|---:|---|---:|
| ディレクトリへのリンク `linkdir -> ../../zipx` | 1 | `EXTRA linkdir symbolic link -> ../../zipx`、23/23 | **0** |
| ファイルへのリンク `link-to-license -> LICENSE` | 1 | `EXTRA … symbolic link -> LICENSE` | 1（中身で `EXTRA`） |
| 壊れたリンク `broken -> does-not-exist` | 1 | `EXTRA` | **0** |
| 内部ディレクトリへのリンク `native-alias -> native` | 1 | `EXTRA` | — |
| 自分を指すリンク `selfloop -> .` | 1 | `EXTRA`（循環しない） | — |
| サブディレクトリ内のリンク `native/link-in-sub -> ../LICENSE` | 1 | `EXTRA native/link-in-sub …` | — |
| FIFO | 1 | `EXTRA fifo special file mode=prw-r--r--` | **0** |
| 索引の `LICENSE` を `LICENSE.real` へのリンクに置換 | 1 | `NOTFILE LICENSE …` と `EXTRA LICENSE.real`、22/23 | — |
| 索引の `LICENSE` を、検証先の外にある同じ中身のファイルへのリンクに置換 | 1 | `NOTFILE LICENSE …`、22/23 | **0** |
| 索引の `LICENSE` を FIFO に置換 | 1 | `NOTFILE LICENSE special file …`、22/23 | 1 |
| 索引のディレクトリ `native` を、外にある同じ中身のディレクトリへのリンクに置換 | 1 | `EXTRA native symbolic link -> …` と `MISSING` 12件、11/23 | — |

- 上の各ケースとも traceback は0件。
- 修正前の欄の「—」は、修正前の本体では測っていないもの。
- 判定側が修正前の本体で0を確かめた4種類（ディレクトリへのリンク、壊れたリンク、FIFO、外への同内容リンクへの置換）は、すべて1になった。WORKLOG が挙げるもう1種類（循環するリンク `native/up -> ..`）は修正前を測っていないが、同種の自分を指すリンクは修正後に1になった。
- 検証先として渡したパスそのものがリンクの場合は、たどって検証する（`top-is-link`、終了0・23/23）。下の留意1に書く。

## 5. 終了値区分の維持

同じログの後半から:

| ケース | 終了値 | 内容 |
|---|---:|---|
| 第92ステージ | 0 | 23/23 |
| 第92 ZIP の展開先（判定側が `unzip` で取り出したもの） | 0 | 23/23 |
| 第92 NSIS の展開先（実装側保管） | 0 | 23/23 |
| 1バイト改変（`native/gcc-COPYING3`） | 1 | `CHANGED` 1行、22/23 |
| `LICENSE` 欠落 | 1 | `MISSING` 1行、22/23 |
| 余分な `EXTRA.txt` | 1 | `EXTRA` 1行、23/23 |
| 空ディレクトリ | 1 | `MISSING` 23行、0/23 |
| `--index` に存在しないファイル | 2 | 1行 `FileNotFoundError` |
| 索引が読めない | 2 | 1行 `PermissionError` |
| 索引が途中で切れた JSON | 2 | 1行 `JSONDecodeError` |
| 索引の `files` が空 | 2 | 1行 |
| 項目の SHA-256 が不正 | 2 | 1行 |
| パスの重複 | 2 | 1行 |
| 検証先が存在しない | 2 | 1行 `NotADirectoryError` |
| 検証先がファイル | 2 | 1行 `NotADirectoryError` |
| 索引内のファイルが読めない（`000`） | 2 | 1行 `PermissionError` |
| 索引外の余分なファイルが読めない（`000`） | 2 | 1行 `PermissionError` |
| 検証先そのものを `000` | 2 | 1行 |
| 検証先そのものを `311` | 2 | 1行 |
| `native/` を `000` | 2 | 1行 |
| `native/` を `311` | 2 | 1行 |
| `LICENSE` を1バイト改変し、`crates/` を `000` | 2 | 1行 |

上の各ケースとも、traceback は0件。

`regenerate`（`checker97-doc/regen-reuse.log`）:

- 判定側第96のキャッシュ（Cargo ホームと補足ファイル）の複製を再利用して実行した。2026-12-11T15:02:15Z〜15:02:52Z、負荷12.12〜11.74。
- 一致: 終了0、23/23、traceback 0。
- 索引の1件（`crates/gaps.tsv`）の SHA-256 を0にした改変索引: 終了1、`CHANGED crates/gaps.tsv`、22/23、traceback 0。
- 空キャッシュからのオンライン再生成は、第94判定で実測済み（ツールの生成部分は第94から変わっていない）。今回は省いた。

## 6. 手順書と説明文

- 手順書（`docs/WINDOWS_CROSS_BUILD.md`）の終了値2の一覧は、次のようになった。
  - 「サブディレクトリの名前は読めるが中に入れない（`chmod 644`・`444` など）」を追加した。§3 の実測（2）と一致する。
  - 「ファイルを読めない」を「ファイルや項目の情報を読めない、ファイルの中身を読めない」に変えた。索引内・索引外の読めないファイル（2）と、入れないディレクトリの中の項目（2）の実測と一致する。
- 手順書に段落が1つ加わった。
  - リンクをたどらないこと、リンク・特殊ファイルを `EXTRA`・`NOTFILE` の差分（1）として数えることを書いている。§4 の実測と一致する。
  - 修正前の挙動として「ディレクトリへのリンクは無視、ファイルへのリンクは指す先の中身で照合」とある。判定側の修正前の実測（それぞれ0、外への同内容リンクで0）とも一致する。
- ツール冒頭の説明文も同じ内容になり、実挙動と一致する。
- ただし「Symbolic links are never followed」と「シンボリックリンクはたどらない」は、検証先の下の項目についての記述である。検証先として渡したパスそのものはたどる（留意1）。

## 7. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker97-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker97 専用）。オフライン Cargo キャッシュは判定側第96の複製（`Cargo.toml`・`Cargo.lock` は第96から不変）
- 期間: 2026-12-11T15:00:16Z〜16:51:22Z（クロス clippy を含む）
- 負荷: 各段の開始前に dev-01 の1分負荷を確認する負荷ゲートを通した。各段の開始時負荷は9.68〜15.51で、すべて16未満。1分負荷が16を超えていたため開始を1分ずつ待ったのは計35回（product-clippy 前4回、http-smoke 前13回、desktop-nogui 前1回、クロス clippy product 前12回、同 desktop 前5回。待ち中の負荷は16.08〜28.99。記録は `logs/gate.txt`）。240分の上限には達していない。終了時の最大は25.63（product-clippy、判定側以外の負荷を含む）。再試行は0回

| 区分 | 件数 | 結果 | 第96判定側との名前差分 | 第97実装側との名前差分 |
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
- 19段の `.rc` はすべて0。
- 判定側でビルドした実行ファイルの SHA-256（`runtime/SHA256SUMS`、参考値。ビルド環境のパスなどが入るため実装側とは異なり、ベータ配布物の検査値とは別物。判定の根拠には使っていない）:
  - `office-mcp` `2d10cb8b1850bc9ae147ec3600fe754d5846394f027fc9de65106a86d642ab19`
  - `office-web` `a7e3294cf8d3e1ba17879dadcaef8bc3b46bc23fee80ef5854d720a00db2d859`
  - `office-inspect` `b4d1bc3b4dc673e2889964e2a4e038c6abb5f2814e72b54178ca581aea4cbd7f`
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・判定側第96ログ・第97実装側ログを比較。`vs_checker92` 欄が判定側第96、`vs_impl93` 欄が第97実装側）。各段の開始・終了時刻と負荷は `logs/*.start`・`*.end`・`*.load-start`・`*.load-end`。

## 8. 記録の照合と判定書作成前の三者一致

- WORKLOG 第97節の次の数字は、判定側の実測と一致した。
  - 修正前後の終了値表の各行
  - ツールと手順書のバイト数・SHA-256
  - `regenerate` の0・1
  - 回帰の件数（497、各区分）、fmt 0 B ×3、clippy 0 ×6、HTTP スモーク4文書
- 実装側の記録:
  - `target/batch97/push-verification.json` は、`35dc7a2` での三者一致と作業ツリーがきれいなことを記録している。判定側の開始時の実測とも一致した。
  - `drift/after/*.rc` は32件（0が3、1が10、2が19）。traceback は0件。
  - 回帰ログの `.rc` は19件がすべて0。`regression-summary.json` は 497/0/0 で、第96との試験名の追加・欠落は0件。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成
  - 第96判定の留意3（表示内容の許諾適合・送付可否）は、担当者・法務の確認事項として本バッチの対象外と明記されている
- 第97の追加分に、検証の厳格化を「送付してよい」と読み替える記述はない。

- 判定書作成前の三者一致は 2026-12-11T16:52:10Z（負荷15.51）に確認した（`checker97-out/prepush.txt`）。
  - `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `35dc7a2a4d640e5c353a84c7eadeeac0f297a671` だった。main は進んでいない。
  - 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH97.md` だけ。リモートの main に `docs/REVIEW_BATCH97.md` はなかった。

## 9. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH97.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker97-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **検証先として渡したパスそのものがリンクなら、たどって検証する。**
   - 再現（`checker97-doc/exit/top-is-link.*`）: 正しい `licenses` へのリンクを `verify` に渡すと、終了0・23/23。
   - 利用者が明示したパスなので妥当な挙動と考える。ただし説明文の「リンクはたどらない」は、「検証先の下の項目について」と限定して読む必要がある。
   - 手順書の `$stage/licenses` は `mkdir -p` で作る実ディレクトリなので、配布時の手順では起きない。
2. **空のディレクトリは数えない。**
   - 再現（`checker97-doc/exit/extra-empty-dir-*`）: 23件そろった複製に索引外の空ディレクトリを置くと、終了0。権限が `755` でも、名前は読めるが入れない `644` でも同じ（中身がないので `lstat` は呼ばれない）。
   - 索引は通常ファイルだけを固定しており、空ディレクトリには表示の内容がないので、検証の目的上は問題ない。修正前から同じ挙動。
3. 第96判定の留意3（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker97-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker97-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`、`logs/gate.txt`（負荷ゲートの待ち35回の記録）
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 差分・終了値・regenerate: `/tank/userdata/codex-tmp/checker97-doc/`
  - ログ: `step-diff.log`・`exit-tests.log`・`regen-reuse.log`
  - 生成物: `exit/`（修正前の本体は `exit/old/`）・`regen-reuse/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker97-scripts/`（`env-drift.sh`・`exit-tests.sh`）。集計は第93判定側の `checker93-scripts/count.py` を使った
