# 第96バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `7789d8aaf75af72937e36349484fbc3c9ef8d1b2`（第96バッチ実装）
  - 起点は第95独立判定 OK の記録 `b2cbc6bc73ef5be355176f95d6815d56282b93e3`
- 物差し:
  - 監督側の指示書 `target/batch96/INSTRUCTIONS.md`（共有ツリー）
  - 第95判定書 `docs/REVIEW_BATCH95.md` の留意1
  - 判定指示書 `target/batch96/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch96/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**検証ツールの終了値を整えたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `b2cbc6b` は `7789d8a` の親。差分は主張どおり3ファイル（WORKLOG +57/−0、手順書 +1/−0、ツール +18/−3）。製品コード・依存・ビルド設定・索引の変更は0件。第95節までの WORKLOG 1,109,963 B は SHA-256 `07d73738…9d76` のままバイト不変 |
| 2. 留意1の修正 | **満たす** | 検証先そのもの（`chmod 000`・`311`）、サブディレクトリ（`native/`・`crates/` を `000`、`native/` を `311`）、改変との重なり（2通り）、空のサブディレクトリを `000` にした場合の8件は、いずれも終了2・traceback 0・理由1行。修正前の `b2cbc6b` の本体では同じ条件で1だった。0を返す例はなかった。権限は各実測の直後に戻し、残りがないことも確認した |
| 3. 終了値区分の維持 | **満たす** | 第92ステージ・ZIP 展開先・NSIS 展開先は0（23/23）。1バイト改変・欠落・余分・空ディレクトリは1。索引の欠落・読めない・壊れた JSON・空・項目不正・重複、検証先の欠落・ファイル・読めないファイルは2。`regenerate` は一致で0（23/23）、改変索引で1。traceback はすべて0 |
| 4. 手順書 | **満たす** | 追記1行（「検証するディレクトリそのもの、またはその下のサブディレクトリを読めない（`chmod 000` など）」→ 2）は実挙動と一致した |
| 5. 回帰 | **満たす** | 497件すべて成功（失敗0・無視0）。テスト名は第95判定側・第96実装側の実行と一致。fmt は3構成で差分0 B、clippy は6構成（Windows GNU 2構成を含む）で警告・エラー0。HTTP スモークは4文書で通過。19段階すべて終了0 |
| 6. 記録と push | **満たす** | WORKLOG 第96節の数字は判定側の実測と一致した。対象外の項目と第95判定の留意2は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §8 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/projects/ai-native-office-suite-checker96`
  - GitHub main から新規に作成した。既存の checker96 クローン、判定側出力先、`docs/REVIEW_BATCH96.md` はいずれもなかった。
- 開始時（2026-12-11T12:37:25Z、1分負荷7.83）: `git ls-remote`、fetch 後の `origin/main`、クローンの `HEAD` はいずれも `7789d8aaf75af72937e36349484fbc3c9ef8d1b2`。作業ツリーの変更0件（`checker96-out/start.txt`）。
- `7789d8a^` = `b2cbc6bc73ef5be355176f95d6815d56282b93e3`。`merge-base --is-ancestor` も終了0。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを実行していない。`target/batch96/` と `target/batch92/packaging/` は読むだけにした。
- 環境: `CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`。`TMPDIR` とキャッシュは checker96 専用領域。sudo・システム全体への導入・ライセンスへの同意・秘密情報の使用はなし。
- 差分（`checker96-doc/step-diff.log`）は3ファイルで、全件読んだ。
  - `Cargo.toml`・`Cargo.lock`（ワークスペースと各 crate）と索引 `docs/THIRD_PARTY_NOTICES_INDEX.json` は変わっていない。
  - WORKLOG の削除行は0。`b2cbc6b` の版は 1,109,963 B・`07d737385dafa03e9c84b8463343edd3639a07dca8afd1691d2588b36c8b9d76`。新しい版の先頭 1,109,963 B も同じ SHA-256。新しい版は 1,116,850 B・`9c9cbfd6…1812`。
  - ツール: 8,764 B・`92abcc292918ccc61a8586a8f757615093f0f0c6dd56d4f47ea98736b6495883`。手順書: 45,371 B・`5c8ea2aa765e65cc34127021c963cf7fd161737d04e6762bdf3330d2d7c04610`。いずれも WORKLOG の記載と一致した。

## 2. 留意1の修正（読めないディレクトリ）

コードの確認:

- `compare` のファイル一覧は、`Path.rglob("*")` から新しい `list_files` に変わった。
- `list_files` は `os.walk(directory, onerror=raise_walk_error)` で走査する。一覧を取れないディレクトリ（検証先そのもの、またはその下）で起きた `OSError` は、そのまま送出される。
- 送出された例外は、第95で入れた `run_verify` の例外処理で `verify failed: 型: 理由` の1行になり、終了値2になる。`regenerate` も最後に同じ `compare` を通る。
- ファイルとして数える条件（`is_file()`）と、ディレクトリのシンボリックリンクをたどらない点は、`rglob` と同じ。
- 0を返すのは、従来どおり差分0件のときだけ。

判定側の実測（`checker96-doc/exit-tests.log`、各ケースの出力は `checker96-doc/exit/*.{out,err,rc}`。複製は第92 ZIP から `unzip` で取り出した `licenses` から毎回作り直した。Python 3.14.4）:

| ケース | 修正後 | traceback | 標準エラー |
|---|---:|---:|---|
| 検証先そのものを `chmod 000` | 2 | 0 | 1行 `PermissionError` |
| 検証先そのものを `chmod 311` | 2 | 0 | 1行 |
| `native/` を `chmod 000` | 2 | 0 | 1行 |
| `native/` を `chmod 311` | 2 | 0 | 1行 |
| `crates/` を `chmod 000` | 2 | 0 | 1行 |
| `native/gcc-COPYING3` を1バイト改変し、`crates/` を `chmod 000` | 2 | 0 | 1行 |
| `LICENSE` を1バイト改変し、`native/` を `chmod 000` | 2 | 0 | 1行 |
| 索引にない空のサブディレクトリを作って `chmod 000` | 2 | 0 | 1行 |
| 検証先そのものを `chmod 644`（読めるが入れない） | 2 | 0 | 1行（`native` で失敗） |

- 修正前の本体（`b2cbc6b`、`9c46d152…190f`）で同じ複製の `native/` を `chmod 000` にすると、終了1・`11/23`・`MISSING` 12行だった（同ログ末尾）。修正の効果を確認できた。
- 実測のたびに権限を戻し、最後に読めない項目・入れないディレクトリが0件であることを確かめた。
- 例外がある。サブディレクトリが「読めるが入れない」（`chmod 644`・`444`）場合は、まだ終了1になる。下の留意1に分けて書く。

## 3. 終了値区分の維持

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
| 索引が読めない（`chmod 000`） | 2 | 1行 `PermissionError` |
| 索引が途中で切れた JSON | 2 | 1行 `JSONDecodeError` |
| 索引の `files` が空 | 2 | 1行 `no file list` |
| 項目の SHA-256 が不正 | 2 | 1行 `malformed entry` |
| パスの重複 | 2 | 1行 `duplicate path` |
| 検証先が存在しない | 2 | 1行 `NotADirectoryError` |
| 検証先がファイル | 2 | 1行 `NotADirectoryError` |
| 検証先の中に読めないファイル | 2 | 1行 `PermissionError` |

上の各ケースとも、traceback は0件。

`regenerate`（`checker96-doc/regen-reuse.log`）:

- 判定側第95のキャッシュ（Cargo ホームと補足ファイル）の複製を再利用して実行した。2026-12-11T12:40:09Z〜12:40:37Z、負荷12.91〜11.65。
- 一致: 終了0、23/23、traceback 0。
- 索引の1件（`crates/gaps.tsv`）の SHA-256 を0にした改変索引: 終了1、`CHANGED crates/gaps.tsv`、22/23、traceback 0。
- 空キャッシュからのオンライン再生成は、第94判定で実測済み（ツールの生成部分は第94から変わっていない）。今回は省いた。

## 4. 手順書

- 追記は、`docs/WINDOWS_CROSS_BUILD.md` の「検証できない場合は終了値2」の一覧への1行だけ。
  - 内容は「検証するディレクトリそのもの、またはその下のサブディレクトリを読めない（`chmod 000` など。第95までは読み飛ばして `MISSING`・終了値1になっていた）」。
- この1行は、§2 の `chmod 000`・`311` の実測（2）と、修正前の実測（1）の両方と一致する。
- ツール冒頭の説明文も、同じ趣旨に更新された。ただし説明文の「or any file in it」には、下の留意1の例外がある。

## 5. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker96-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker96 専用）。オフライン Cargo キャッシュは判定側第95の複製（`Cargo.toml`・`Cargo.lock` は第95から不変）
- 期間: 2026-12-11T12:38:14Z〜13:31:32Z（クロス clippy を含む）
- 負荷: 各段の開始前に dev-01 の1分負荷を確認する負荷ゲートを通した。各段の開始時負荷は5.50〜11.52で、すべて16未満。待ちは0回（`logs/gate.txt` は作られていない）。終了時の最大は11.52（desktop-gui）。再試行は0回

| 区分 | 件数 | 結果 | 第95判定側との名前差分 | 第96実装側との名前差分 |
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
- 判定側でビルドした実行ファイルの SHA-256（`runtime/SHA256SUMS`、参考値。ビルド環境のパスなどが入るため実装側とは異なり、ベータ配布物の検査値とは別物。判定の根拠には使っていない）:
  - `office-mcp` `309d59b64d4faf1f0ec466bcd29c90cd8923758108807a7941674576cf447e50`
  - `office-web` `f3591dfc8cfcaaeee4101befdec1c2c7f5a4c140a2f117588c1fb25b765b5819`
  - `office-inspect` `662f6ef06dc6e55e6555232e534e7d4dd74ba3fcf0f2aa3d84c3829fd75907be`
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・判定側第95ログ・第96実装側ログを比較。`vs_checker92` 欄が判定側第95、`vs_impl93` 欄が第96実装側）。各段の開始・終了時刻と負荷は `logs/*.start`・`*.end`・`*.load-start`・`*.load-end`。

## 6. 記録の照合

- WORKLOG 第96節の次の数字は、判定側の実測と一致した。
  - 終了値表の各行と、修正前後の比較
  - ツールと手順書のバイト数・SHA-256
  - `regenerate` の0・1
  - 回帰の件数（497、各区分）、fmt 0 B ×3、clippy 0 ×6、HTTP スモーク4文書
- 実装側の照合票 `target/batch96/push-verification.json` は、`7789d8a` での三者一致と作業ツリーがきれいなことを記録している。判定側の開始時の実測とも一致した。
- 実装側の記録:
  - 回帰ログの `.rc` は19件がすべて0。`regression-summary.json` は 497/0/0 で、第95との試験名の追加・欠落は0件。
  - `drift/after/*.rc` は19件で、上の表と同じ区分（2が14件、1が2件、0が3件）。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成
  - 第95判定の留意2（表示内容の許諾適合・送付可否）は、担当者・法務の確認事項として本バッチの対象外と明記されている
- 第96の追加分に、終了値の整備を「送付してよい」と読み替える記述はない。

## 7. 判定書作成前の三者一致

- 2026-12-11T13:31:42Z（負荷7.90）に確認した（`checker96-out/prepush.txt`）。
- `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `7789d8aaf75af72937e36349484fbc3c9ef8d1b2` だった。main は進んでいない。
- 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH96.md` だけ。リモートの main に `docs/REVIEW_BATCH96.md` はなかった。

## 8. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH96.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker96-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **「読めるが入れない」サブディレクトリは、まだ終了値1（`MISSING`）になる。**
   - 再現（`checker96-doc/exit/perm-sub-644.*`・`perm-sub-444.*`）: 複製の `native/` を `chmod 644`（または `444`）にして `verify` すると、終了1・`11/23`・`MISSING` 12行、traceback 0。
   - 原因:
     - 読み取り権限はあるので、`os.walk` は名前の一覧を取れ、`onerror` は呼ばれない。
     - 実行（検索）権限がないので、中のファイルに `stat` できない。`Path.is_file()` はこの `PermissionError` を飲み込んで False を返すため、ファイルが一覧から落ちて「欠落」と数えられる。
   - 修正前の本体（`b2cbc6b`）でも同じ1で、第96による悪化ではない（`exit-tests.log` 末尾）。
   - 検証先そのものを `644` にした場合は、下の階層の一覧で失敗するので2になる。
   - ツール冒頭の説明文は「any file in it」を読めない場合も2としており、この場合と合わない。手順書の「ファイルを読めない」→2 とも合わない。
   - 0を返すことはないので、配布時の検証が誤って通る経路ではない。
   - NG にしない理由: 判定指示の項目2が求める検証先そのもの・サブディレクトリ（`000`・`311`）・改変との重なりは、すべて2になった。この例外は、第95判定の留意1で示した `000`・`311` の範囲の外で、修正前から同じ挙動である。
   - 直し方の例: `os.walk` の各名前について `os.stat` を呼び、`OSError` をそのまま送出する（または `is_file()` の代わりに `stat.S_ISREG(os.stat(p).st_mode)` を使う）。
2. **ディレクトリへのシンボリックリンクは、数えられずに無視される。** これも修正前から同じ挙動。
   - 再現（`checker96-doc/exit/symlink-dir.*`）: 23件がそろった複製の中に、別のディレクトリへのシンボリックリンク `linkdir` を置くと、終了0・`23/23`・差分0。
   - 索引にない内容が配布物に紛れても、それがディレクトリへのリンクの形なら `EXTRA` として検出されない。
   - 実際の ZIP・NSIS の展開ではリンクは作られないので、現在の配布物の検査結果には影響しない。
   - 直すなら、ディレクトリへのリンクを `EXTRA` として数えるか、終了2にする。
3. 第95判定の留意2（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker96-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker96-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`（負荷ゲートの待ちがなかったため `logs/gate.txt` はない）
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 差分・終了値・regenerate: `/tank/userdata/codex-tmp/checker96-doc/`
  - ログ: `step-diff.log`・`exit-tests.log`・`regen-reuse.log`
  - 生成物: `exit/`（修正前の本体は `exit/old/`）・`regen-reuse/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker96-scripts/`（`env-drift.sh`・`exit-tests.sh`）。集計は第93判定側の `checker93-scripts/count.py` を使った
