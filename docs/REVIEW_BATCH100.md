# 第100バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `801fc31589493b0c94e25dfc91f59b35f2fd98dc`（第100バッチ実装）
  - 起点は第99独立判定 OK の記録 `403530387cbef143f7472ba6c5ce25ecdd4be74c`
- 物差し:
  - 判定指示書 `target/batch100/REVIEW_INSTRUCTIONS.md`、第100バッチ指示書 `target/batch100/INSTRUCTIONS.md`（共有ツリー）
  - 決定台帳の D-010・D-013
  - 実物（`target/batch100/packaging/` の配布物2本、`target/batch92/packaging/` の保管品）
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch100/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。配布物は読むだけにし、展開・改変は判定側の出力先の複製に対して行った。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**配布物を作り直して検査値を固定したことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。再ビルドそのものは判定側で再実行していない（指示書で必須ではない）。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `4035303` は `801fc31` の親。差分は3ファイル（WORKLOG +91/−0、`docs/BATCH100_ARTIFACTS.json` 新規 +537、`docs/BETA_READINESS.md` +8/−8）。製品コード・依存・ビルド設定・索引・ツールの変更は0件。第99節までの WORKLOG 1,141,493 B は SHA-256 `00cfd86e…741c` のままバイト不変 |
| 2. 配布物の実物 | **満たす** | ZIP 106,148,870 B・`65a95e9d…1ad0`、NSIS 7,125,561 B・`94e24ad1…2ad8`、`SHA256SUMS` 200 B・`29eea3af…d084` で `sha256sum -c` 終了0。7-Zip の検査・展開は両形式とも終了0、Python `zipfile` の CRC 検査も全件正常。ZIP 28件・NSIS 31件の全メンバーのバイト数・SHA-256（ZIP は CRC-32 も）が `BATCH100_ARTIFACTS.json` と一致。EXE 4本は WORKLOG の表と一致し、ビルド出力とも一致。第92保管品は 106,147,634 B・`b5d0312e…590b`、7,127,645 B・`0f22cbd0…f392` のまま |
| 3. 第三者表示 | **満たす** | 判定側で展開した ZIP・NSIS の `licenses/` に `verify` を実行し、どちらも終了0・23/23。実装側のステージ・2つの展開先も0・23/23。展開先の複製の1バイト改変は、ZIP 由来・NSIS 由来とも終了1（`CHANGED`）。索引は 6,104 B・`b295b0d2…947be` で不変。展開した `licenses/` は第92の保管ステージとバイト一致 |
| 4. 第91修正の含有 | **満たす** | `ea4b233` は `801fc31` と `4035303` の祖先。`plugins/store.rs` の blob は `ea4b233`・`4035303`・`801fc31` で同一（`2ca4e380…`）で、`ea4b233` が `busy_timeout` 30秒の3行を足した。63行目に `db.busy_timeout(std::time::Duration::from_secs(30))`。ビルド用クローンの HEAD は `4035303`、その同ファイルは blob と同じ SHA-256。release の `office-mcp.d` にそのファイルが載り、同じディレクトリの `office-mcp.exe` は ZIP の `office-mcp.exe` とバイト一致。EXE 4本と NSIS スタブの Security Directory・Delay Import Directory はすべて (0, 0) |
| 5. BETA_READINESS.md | **満たす** | 「同梱 EXE の再ビルド」は (a) から消え、(c) に根拠つきで移った（(a) 5行・(b) 3行・(c) 9行）。移動は第100バッチ指示書（監督側）の指示によるもので、実装側の新しい判断ではない。配布物の表は実物と一致。送付可の結論・法務判断はない。NSIS 1回目の失敗と原因は WORKLOG 第100節に残っている。手順書側の不足は留意1に分けた |
| 6. 回帰 | **満たす** | 497件成功・失敗0・無視0。試験名は第99判定側・第100実装側と一致。fmt 3構成で差分0 B、clippy 6構成（Windows GNU 2構成を含む）で警告0、HTTP スモーク4文書通過、19段すべて終了値0 |
| 7. 記録と push | **満たす** | WORKLOG 第100節の数字は判定側の実測と一致した。対象外（署名、Windows 実機確認、送付、製品名等、法務判断、空キャッシュ完全オフライン再生成）は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §9 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/codex-tmp/checker100-source`
  - GitHub main から新規に作成した。既存の checker100 クローン、判定側出力先、`docs/REVIEW_BATCH100.md` はいずれもなかった。
- 開始時（2026-12-11T23:47:14Z、1分負荷5.22）: `git ls-remote`、fetch 後の `origin/main`、クローンの `HEAD` はいずれも `801fc31589493b0c94e25dfc91f59b35f2fd98dc`。作業ツリーの変更0件（`checker100-out/start.txt`）。
- `801fc31^` = `403530387cbef143f7472ba6c5ce25ecdd4be74c`。`merge-base --is-ancestor` も終了0。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを実行していない。`target/batch100/`・`target/batch92/packaging/`・`target/batch89/tools/` は読むだけにした（7-Zip は `target/batch89/tools/mingw/usr/lib/7zip/7z` を実行した）。実装側のビルド用クローン `/tank/userdata/codex-tmp/batch100-build-src` には `git rev-parse` とファイルの読み取りだけを行った。
- 環境: `CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`。`TMPDIR` とキャッシュは checker100 専用領域。sudo・システム全体への導入・ライセンスへの同意・秘密情報の使用はなし。
- 差分は3ファイルで、全件読んだ（`BETA_READINESS.md` の差分は `checker100-doc/step-diff-beta.log`）。
  - `Cargo.toml`・`Cargo.lock`、索引 `docs/THIRD_PARTY_NOTICES_INDEX.json`、`tools/` は `4035303` から変わっていない（`git diff --quiet` 終了0）。
  - `docs/BATCH100_ARTIFACTS.json`（新規）: 19,627 B・`26a909402a6c9edb82c2af146d6f4323c2abfcf2c713d4569a4ac96b663eea4a`。JSON として読める。
  - `docs/BETA_READINESS.md`: 8,833 B・`f1286d374f592b520cdb0872924c441ab0348476c69409f55f914e626115e362`。
  - WORKLOG の削除行は0。`4035303` の版は 1,141,493 B・`00cfd86ede9587bd7448a801abce709be59aa71f01e4449fb929a0dccb54741c`。新しい版の先頭 1,141,493 B も同じ SHA-256。新しい版は 1,153,043 B・`c93bb07276b4d1f68ebfd94f0403e776aa146409eca0688ad892539ca4979fda`。
  - 以上の数字は WORKLOG 第100節の記載と一致した。

## 2. 配布物の実物

測定スクリプトは `checker100-scripts/artifacts.sh`・`members.py`・`cmp92.py`・`pecheck.py`。ログは `checker100-doc/artifacts.log`・`cmp92.log`・`pecheck.log`。

| 配布物（`target/batch100/packaging/`） | バイト数 | SHA-256 | 検査 |
|---|---:|---|---|
| `batch100-windows-x64-unsigned.zip` | 106,148,870 | `65a95e9df65b7b1ca2d7c663d1e8a0d716e1a58f328e4257a791d04d8b5d1ad0` | 7-Zip 検査0・展開0、`zipfile` 28件で CRC 異常なし |
| `Office Editor_0.1.0_x64-setup.exe` | 7,125,561 | `94e24ad12ac3476210c84588e584d14a7af6d4fd98de3c46f2834fcc5d352ad8` | 7-Zip 検査0・展開0、31件 |
| `SHA256SUMS` | 200 | `29eea3af1f98506aa9daf9c82ded1f03803fbdb2e690c323c0a66dec0168d084` | `sha256sum -c` 終了0 |

- 展開した ZIP 28件・NSIS 31件について、`BATCH100_ARTIFACTS.json` の `member_list` と、パス・バイト数・SHA-256 がすべて一致し、余分も欠落もなかった。ZIP は CRC-32 も、中央ディレクトリの値・展開物から計算した値の両方と一致した。展開後の合計は 196,070,261 B・38,415,542 B で、JSON・WORKLOG と一致した。
- 第92の保管品を判定側で展開して比べた（`zip92/`・`nsis92/`）。パスの集合は両形式とも第92と同じ。ZIP は24件が一致し、違うのは EXE 4本だけ。NSIS は30件が一致し、違うのは `office-desktop.exe` だけ。JSON の `same_as_batch92` の件数（24・30）とも一致した。
- EXE 4本（ZIP から展開）:

| ファイル | バイト数 | SHA-256 | サブシステム | Security・Delay Import |
|---|---:|---|---|---|
| `office-mcp.exe` | 124,503,762 | `0c87b401920cddc777c3b574b22bec280bc9fb9fd2157cc0325d7a313e3e93dc` | console | (0,0)・(0,0) |
| `office-inspect.exe` | 16,479,885 | `05050f091cc0ed94465c2969f7cc61dd849af47253af5ce7627d8d83d3f89461` | console | (0,0)・(0,0) |
| `office-web.exe` | 16,987,870 | `df3d859cca058deab203577d9afdb575a8dd669c90f98f278bb3a34c21662375` | console | (0,0)・(0,0) |
| `office-desktop.exe` | 34,152,360 | `fc8be22a15aca66e4e12bd6d857822bdd3e6971a1ec7ec3fa9aed687bd0782b5` | GUI | (0,0)・(0,0) |

  - 4本とも PE32+・x86-64（Machine `0x8664`）。値は WORKLOG 第100節の表と一致し、実装側のビルド出力 `target/batch100/build/cross/x86_64-pc-windows-gnu/release/*.exe` ともバイト一致した。`WebView2Loader.dll` は 160,880 B・`86545b66…96d5` で第92と同じ。
  - NSIS 内の `office-desktop.exe` は、ZIP 内の同名ファイルと3バイトだけ違う（`UNK` と `NSS`）。手順書の「Tauri CLI が…一時的に GUI のバンドル種別を `UNK` から `NSS` に置き換える」のとおりで、第92の保管品でも ZIP と NSIS の間で同じ3バイトが違う。NSIS 内の版も Security・Delay Import は (0,0)。
  - NSIS のスタブ（PE32・Machine `0x14c`）も Security・Delay Import は (0,0)。
- 第92保管品は上書きされていない: `batch92-windows-x64-unsigned.zip` 106,147,634 B・`b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b`、`Office Editor_0.1.0_x64-setup.exe` 7,127,645 B・`0f22cbd0b392ef2d6189b0501ad60a53de0e3ba57e315f57fe5bceb8c62bf392`（第93の検査値と同じ）。展開した第92の `office-mcp.exe` は `cd4d433b…b4a6` のままで、第89の単体品。

## 3. 第三者表示

- 道具は判定側クローンの `tools/check_notices_drift.py`、索引は判定側クローンの `docs/THIRD_PARTY_NOTICES_INDEX.json`（6,104 B・`b295b0d2c9598057674f7f0ef5ffe702745083dc647fa9ae01d5fca1ffd947be`、`4035303` から不変）。スクリプトは `checker100-scripts/verify-tests.sh`、ログは `checker100-doc/verify.log`。

| 検証先 | 終了値 | 結果 |
|---|---:|---|
| 判定側で展開した ZIP の `licenses/` | 0 | 23/23 |
| 判定側で展開した NSIS の `licenses/` | 0 | 23/23 |
| 実装側のステージ `windows-package/stage/licenses` | 0 | 23/23 |
| 実装側の ZIP 展開先・NSIS 展開先 | 0・0 | 23/23 |
| ZIP 由来の複製で `LICENSE` に1バイト追加 | 1 | 22/23、`CHANGED LICENSE` |
| NSIS 由来の複製で `native/gcc-COPYING3` に1バイト追加 | 1 | 22/23、`CHANGED native/gcc-COPYING3` |
| 改変後にもう一度、判定側の ZIP 展開先 | 0 | 23/23（改変は複製だけ） |

- traceback は0件。判定側で展開した2か所の `licenses/` は、第92の保管ステージ `target/batch92/packaging/stage/licenses` と `diff -rq` で一致した。

## 4. 第91修正の含有

ログは `checker100-doc/batch91-fix.log`。

- `ea4b23386b0e8c0db351524fcf96c916a35c5902`（「第91バッチで…プラグイン同時登録のロック待機を修正」）は、`801fc31` と `4035303` の祖先（`merge-base --is-ancestor` 終了0）。
- `crates/office-mcp/src/plugins/store.rs` の blob は、`ea4b233`・`4035303`・`801fc31` のいずれも `2ca4e380a3a597ad997975c2e9a6d31f83021b23`（`ea4b233^` は `a0f01585…`）。`ea4b233` がこのファイルに足したのは、コメント1行と `db.busy_timeout(std::time::Duration::from_secs(30))`・`.map_err(db_error)?;` の3行。判定側クローンでは63行目。
- ビルド用クローン `batch100-build-src` の HEAD は `403530387cbef143f7472ba6c5ce25ecdd4be74c`。そのクローンの同ファイルの SHA-256 は `1f847241754e8c5d513bffb10d31da8a2fe3a43fdad3cd2fba1b48863db4b1af` で、判定側で `git show 4035303:…` した内容と一致した。
- `target/batch100/build/cross/x86_64-pc-windows-gnu/release/office-mcp.d`（Cargo の依存情報）に、ビルド用クローンのこのファイルの絶対パスが1回載っている。同じディレクトリの `office-mcp.exe`（124,503,762 B、2026-12-11T22:22:39）は、ZIP 内の `office-mcp.exe` とバイト一致した。
- 以上から、配布物の `office-mcp.exe` は第91の修正を含むソースからビルドされたと判断できる。主張と実物の食い違いはなかった。

## 5. `docs/BETA_READINESS.md`

- 変更点（差分は全件読んだ）:
  - 冒頭に第100での差し替えを1文追加。配布物の表を第100の保管品2本に差し替え、第92の保管品は残している旨を追加。表の値は §2 の実測と一致する。
  - (a) から「同梱 EXE の再ビルド」の行を削除。(c) に同名の行を追加し、根拠を WORKLOG 第100節・`BATCH100_ARTIFACTS.json`・第92判定書の留意1とした。行の記述（`4035303` から4本を再ビルド、`office-mcp.d` に `store.rs` が載る、`verify` 3か所とも0）は §2〜§4 の実測と一致する。
  - (c) の「配布物の検査値の固定」「全回帰」「独立判定」の範囲を第100・第99まで延ばした。
- 件数は (a) 5行・(b) 3行・(c) 9行。(a) に残るのは、許諾適合と送付可否、製品名・識別子・版番号、署名の要否と証明書、TSA と運営者証明書、MSVC SDK / CRT。(b) は Windows 実機確認、空キャッシュ完全オフライン再生成、MPL ソースの到達性。第100バッチ指示書が残すとした項目と一致する。
- 「同梱 EXE の再ビルド」は、第99では「担当者が再ビルドするかを決める」という判断待ちの行だった。第100バッチ指示書（監督側）が「判断待ちではなく実施で閉じられる項目」として再ビルドを指示しており、実装側が新しい判断を加えたものではない。
- 「この文書は『送付してよい』という結論を含まない」は残っている。送付可の結論、許諾適合の判断、法務判断は加わっていない。リンク9件はすべて存在する。
- NSIS 1回目の失敗の記録: WORKLOG 第100節に、Tauri CLI の `failed to bundle project: cannot find binary path`（終了1）、原因（`makensis` が PATH になかった）、手順書の環境変数3行が飛ばしたブロックにあること、2回目の対処が残っている。実装側の `build/attempt1-nsis-no-makensis/package.log` にも同じエラーがあり、`package.rc` は1。手順書側の不足は留意1に分けた。

## 6. 記録との照合（実装側）

- `target/batch100/push-verification.json` は、`801fc31` での三者一致と作業ツリーがきれいなことを記録している。判定側の開始時の実測とも一致した。
- 回帰ログの `.rc` は19件がすべて0。`regression-summary.json` は 497/0/0 で、第99との試験名の追加・欠落は0件。
- WORKLOG 第100節にある回帰の最初の起動の失敗（ログ用ディレクトリの作成前に起動し、試験は1件も実行されなかった）は、ログ `target/batch100/logs/regress-all-attempt0-no-logdir.log` とともに開示されている。判定には影響しない。

## 7. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker100-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker100 専用）。オフライン Cargo キャッシュは判定側第99の複製（`Cargo.toml`・`Cargo.lock` は第99から不変）
- 期間: 2026-12-11T23:47:48Z〜2026-12-12T00:51:34Z（クロス clippy を含む）
- 負荷: 各段の開始前に dev-01 の1分負荷を確認する負荷ゲートを通した。各段の開始時負荷は6.06〜15.22で、すべて16未満。待ちは1回（`logs/gate.txt`）で、`product-release` の終了時に21.34まで上がっていたため、`product-clippy` の開始を約1分待ち、13.85に下がってから始めた。段の終了時の最大はこの21.34。再試行は0回

| 区分 | 件数 | 結果 | 第99判定側との名前差分 | 第100実装側との名前差分 |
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
- 判定側でビルドした Linux 用実行ファイルの SHA-256（`runtime/SHA256SUMS`、参考値。ベータ配布物の検査値とは別物で、判定の根拠には使っていない）:
  - `office-mcp` `a1b44630174a45a5c85cdae24a9e0331acbef234e3e62b034c442d0e2c197d55`
  - `office-web` `745865145a58e0c0c283d6aa66ecf57ed5e6e8e1a08c77c500a07fbbdcfc38e7`
  - `office-inspect` `df026d795b0e35ce52d2b8ddb57a5299a23c616f338213ea73086f22dad4da4b`
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・判定側第99ログ・第100実装側ログを比較。`vs_checker92` 欄が判定側第99、`vs_impl93` 欄が第100実装側）。

## 8. 記録の照合と判定書作成前の三者一致

- WORKLOG 第100節の次の数字は、判定側の実測と一致した。
  - EXE 4本と `WebView2Loader.dll` のバイト数・SHA-256、第92との一致・不一致、Security・Delay Import (0,0)
  - 第91修正の裏付け（ビルド起点、祖先関係、`store.rs` の SHA-256 と63行目、`office-mcp.d`）
  - ZIP・NSIS・`SHA256SUMS` のバイト数と SHA-256、中身の件数と展開後の合計、第92との差
  - `verify` の3か所0（23/23）、索引のバイト数と SHA-256、第92保管品が不変であること
  - `BATCH100_ARTIFACTS.json`・`BETA_READINESS.md` のバイト数と SHA-256、第99節までの WORKLOG のバイト数と SHA-256
  - 回帰の件数（497、各区分）、fmt 0 B ×3、clippy 0 ×6、HTTP スモーク4文書、19段すべて終了0
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成、第99判定の文言留意の修正
  - `docs/BETA_READINESS.md` の (a)(b) にも同じ項目が、閉じ方とともに残っている
- 第100の追加分に、再ビルドや検査値の固定を「送付してよい」と読み替える記述はない。

- 判定書作成前の三者一致は 2026-12-12T00:51:51Z（負荷9.26）に確認した（`checker100-out/prepush.txt`）。
  - `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `801fc31589493b0c94e25dfc91f59b35f2fd98dc` だった。main は進んでいない。
  - 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH100.md` だけ。リモートの main に `docs/REVIEW_BATCH100.md` はなかった。

## 9. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH100.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker100-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **（手順の不足。文言だけの問題ではない）手順書を配布時の順序どおりに実行すると、NSIS の段で `makensis` が見つからず止まる。**
   - 第93の規定（「配布時は表示を再生成しない」）に従って「lockfile から第三者表示を生成する」ブロック（216行目〜）を飛ばすと、その冒頭にある `export RUSTUP_HOME=…`・`export PATH="$B89/tools/mingw/usr/bin:$PATH"`・`export PYTHONDONTWRITEBYTECODE=1`（221〜223行目）も実行されない。「未署名 NSIS を生成する」ブロック（251行目〜）は `NSISDIR` などを設定するが、`PATH` は設定しない。
   - 実装側の1回目はこのとおり終了1で止まった（`target/batch100/build/attempt1-nsis-no-makensis/`）。止まり方は安全側で、誤った配布物は作られていない。2回目は環境変数の3行だけを実行して通している。
   - 第100バッチ指示書は「手順書と実物が食い違ったら、勝手に直さず記録して止める」としており、実装側が手順書を直さなかったのはその指示どおりである。ただし第100バッチの実装側は、止めずに3行を補って先へ進んでいる。記録は残っているが、厳密には「止める」には当たらない。判定指示書がこの件を「記録として残り、手順書は直されていない」ことの確認と、手順書側の不足を留意に分けることとして扱っているので、本判定でも NG の根拠にはしない。補った3行は手順書の別ブロックにある文字どおりの行で、生成（`cargo fetch`・スクリプト）は実行していないことを WORKLOG が書いている。
   - 直すなら、NSIS ブロックの冒頭に3行の `export` を置くか、配布時に飛ばすブロックの環境変数を別のブロックに分ける。これは手順の挙動に関わる不足なので、監督側の「文言修正は最終」の決定の対象外として、修正の要否を監督側が判断する事項と考える。
2. **（文言のみ。監督側の決定により新バッチの根拠にしない）`BETA_READINESS.md` の (a)「署名の要否と証明書」と (c)「第三者表示の同梱」の根拠は、第89・90節と第92節のままである。**
   - 第100の配布物でも未署名（§2 で (0,0) を実測）で、表示23件も同梱されている（§3）ので、記述は事実と合っている。根拠に第100節を足すと、今の配布物についての記述であることが読み取りやすくなる。
3. 法務判断（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。`docs/BETA_READINESS.md` の (a) の1行目にも、閉じ方とともに載っている。
4. 判定側の作業の記録: 表示の照合を最初に実行した際、環境設定のスクリプトとして第99判定側のもの（`checker99-scripts/env-drift.sh`）を読み込んだため、出力先の変数が第99判定側の領域を指し、展開先が見つからずに終了2となった。このとき第99判定側の出力先に作られた `tamper/` と `v-*` ファイル（第99判定書が参照していないもの）は削除し、第99判定書が列挙するファイルだけが残っていることを確かめた。第100用の環境設定スクリプトを作って実行し直したものが §3 の結果である。共有ツリーと配布物には影響していない。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker100-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker100-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`（判定側第99の複製で、パスだけを checker100 に変えた）。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`、`logs/gate.txt`（負荷ゲートの待ち1回）
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 配布物・表示・第91修正: `/tank/userdata/codex-tmp/checker100-doc/`
  - ログ: `step-diff-beta.log`・`artifacts.log`・`7z-*.log`・`cmp92.log`・`pecheck.log`・`verify.log`（各実行の出力は `v-*.out`・`v-*.err`）・`batch91-fix.log`・`nsis-attempt1.log`
  - 生成物: `zipx/`・`nsisx/`（第100の展開）、`zip92/`・`nsis92/`（第92の展開）、`tamper/`（1バイト改変した複製）
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker100-scripts/`（`artifacts.sh`・`members.py`・`cmp92.py`・`pecheck.py`・`env-drift.sh`・`verify-tests.sh`）。集計は第93判定側の `checker93-scripts/count.py` を使った
