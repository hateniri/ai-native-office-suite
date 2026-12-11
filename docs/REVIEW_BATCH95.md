# 第95バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `a4287e7413de2b4b48c0bfac6b240eaa1cfc54b6`（第95バッチ実装）
  - 起点は第94独立判定 OK の記録 `2c2347ad6d910a15bc64d86f3baec3dc608ef024`
- 物差し:
  - 監督側の指示書 `target/batch95/INSTRUCTIONS.md`（共有ツリー）
  - 第94判定書 `docs/REVIEW_BATCH94.md` の留意1・2
  - 判定指示書 `target/batch95/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch95/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**検証手順を整えたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `2c2347a` は `a4287e7` の親。差分は主張どおり3ファイルで、製品コード・依存・ビルド設定・索引の変更は0件。第94節までの WORKLOG 1,101,108 B は SHA-256 `7f269f0c…1d42` のままバイト不変、削除行0 |
| 2. 留意1（verify 終了値2） | **満たす** | 存在しない `--index` の `verify` は終了2、traceback 0、理由1行。読めない・壊れた JSON・UTF-8 でない・一覧でない・空・項目不正・重複・ディレクトリの索引、存在しない・ファイルである検証先、読めないファイルも、すべて終了2・traceback 0・1行。正常な `verify` は0（23/23）、1バイト改変で1と `CHANGED` 行。`regenerate` も同じ `load_index` で、索引が使えなければ作業ディレクトリを作る前に2。コード上、0を返すのは差分0件のときだけ |
| 3. 留意2（手順書の冪等性） | **満たす** | 手順書のコードブロックを抜き出し（実装側と同一、SHA-256 `6c8586b0…dd41`）、文字どおり2回続けて実行した。`$stage/licenses` の事前作成あり・なし、同一シェルでの2回、ZIP からの取り出し経路のすべてで、2回とも終了0・23件・入れ子なし |
| 4. 回帰 | **満たす** | 497件すべて成功（失敗0・無視0）。テスト名は第94判定側・第95実装側の実行と一致。fmt は3構成で差分0 B、clippy は6構成（Windows GNU 2構成を含む）で警告・エラー0。HTTP スモークは4文書で通過。19段階すべて終了0 |
| 5. 記録と push | **満たす** | WORKLOG 第95節の数字は判定側の実測と一致した。対象外の項目と第94判定の留意3は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §7 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/projects/ai-native-office-suite-checker95`
  - GitHub main から新規に作成した。既存の checker95 クローン、判定側出力先、`docs/REVIEW_BATCH95.md` はいずれもなかった。
- 開始時（2026-12-11T07:26:40Z、1分負荷6.80）: `git ls-remote`、fetch 後の `origin/main`、クローンの `HEAD` はいずれも `a4287e7`。作業ツリーの変更0件（`checker95-out/start.txt`）。
- `a4287e7^` = `2c2347ad6d910a15bc64d86f3baec3dc608ef024`。`merge-base --is-ancestor` も終了0。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを実行していない。`target/batch95/` と `target/batch92/packaging/` は読むだけにした。
- 環境: `CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`。`TMPDIR` とキャッシュは checker95 専用領域。sudo・システム全体への導入・ライセンスへの同意・秘密情報の使用はなし。
- 差分（`checker95-doc/step-diff.log`）:

| ファイル | 追加 | 削除 |
|---|---:|---:|
| `WORKLOG.md` | 70 | 0 |
| `docs/WINDOWS_CROSS_BUILD.md` | 24 | 5 |
| `tools/check_notices_drift.py` | 43 | 9 |

- 3ファイルの差分は全件読んだ。ほかのファイルの変更は0件。`Cargo.toml`・`Cargo.lock` と索引 `docs/THIRD_PARTY_NOTICES_INDEX.json`（6,104 B、`b295b0d2…947be`）は変わっていない。
- WORKLOG: `2c2347a` の版は 1,101,108 B・`7f269f0c719965f472c94adad01d71073dfbe8b3f682f1b76d4a46225c1f1d42`。新しい版の先頭 1,101,108 B も同じ SHA-256。新しい版は 1,109,963 B・`07d73738…9d76`。
- ツール: 8,196 B・`9c46d152b27c381901aaa638483481953476ad542c13fdf623b9b7947dea190f`（第94は `fbe36691…714a`）。手順書: 45,163 B・`af79b2c9…05e2`（第94は 43,182 B）。いずれも WORKLOG の記載と一致した。

## 2. 留意1: `verify` の入力・読み取り失敗

コードの確認:

- `load_index` は、索引が辞書で `files` が空でない一覧であること、各項目のパス（空でない文字列）・バイト数（0以上の整数）・SHA-256（64桁の小文字16進）を検査し、重複パスも拒否する。違反は `ValueError`。
- `run_verify` は `compare` 全体を `except Exception` で包み、`failed()` で `verify failed: 型: 理由` の1行を標準エラーに出して2を返す。`regenerate` 側も同じ `failed()` を使うので、終了値と出力の形がそろった。
- `compare` は、検証先がディレクトリでなければ `NotADirectoryError` を出す。0を返すのは、索引の全件（1件以上）が実物とバイト数・SHA-256 で一致し、余分なファイルもないときだけ。
- `_regenerate` は先頭で `load_index` を呼ぶ。そのため、索引が使えない場合は作業ディレクトリ作成とダウンロードの前に2で止まる。

判定側の実測（`checker95-doc/exit-tests.log`、各ケースの出力は `checker95-doc/exit/*.{out,err,rc}`。ツールは判定側クローン `a4287e7` のもの。Python 3.14.4）:

| ケース | 終了値 | traceback | 標準エラー |
|---|---:|---:|---|
| `verify` 第92ステージ | 0 | 0 | 23/23 |
| `verify` 第92 ZIP から `unzip` で取り出した `licenses` | 0 | 0 | 23/23 |
| 1バイト追加（`native/gcc-COPYING3`） | 1 | 0 | `CHANGED` 1行、22/23 |
| `LICENSE` 欠落と `EXTRA.txt` 追加 | 1 | 0 | `MISSING`・`EXTRA`、22/23 |
| 空ディレクトリ | 1 | 0 | `MISSING` 23行、0/23 |
| `--index` に存在しないファイル | **2** | 0 | 1行 `FileNotFoundError` |
| 索引が読めない（`chmod 000`） | 2 | 0 | 1行 `PermissionError` |
| 索引が途中で切れた JSON | 2 | 0 | 1行 `JSONDecodeError` |
| 索引が UTF-8 でない | 2 | 0 | 1行 `UnicodeDecodeError` |
| 索引が JSON の配列 | 2 | 0 | 1行 `no file list` |
| 索引の `files` が空 | 2 | 0 | 1行 `no file list` |
| 項目の SHA-256 が短い | 2 | 0 | 1行 `malformed entry` |
| 項目のバイト数が文字列 | 2 | 0 | 1行 `malformed entry` |
| パスの重複 | 2 | 0 | 1行 `duplicate path` |
| `--index` がディレクトリ | 2 | 0 | 1行 `IsADirectoryError` |
| 検証先が存在しない | 2 | 0 | 1行 `NotADirectoryError` |
| 検証先がファイル | 2 | 0 | 1行 `NotADirectoryError` |
| 検証先の中に読めないファイル | 2 | 0 | 1行 `PermissionError` |
| `regenerate --index` に存在しないファイル | 2 | 0 | 1行。作業ディレクトリは作られていない（0件） |
| `regenerate --index` に壊れた JSON | 2 | 0 | 1行。同上 |
| `regenerate`、`cargo` が PATH にない | 2 | 0 | 1行 |
| `regenerate`（判定側第94のキャッシュの複製を再利用） | 0 | 0 | 23/23（`checker95-doc/regen-reuse.log`） |
| 同上で、索引の1件の SHA-256 を0にした改変索引 | 1 | 0 | `CHANGED crates/gaps.tsv`、22/23 |
| サブコマンドなし（引数の誤り） | 2 | 0 | argparse の使い方表示2行 |

- 監督側指示の必須の実測（存在しない `--index` で2・traceback なし、正常0、改変1）はすべて満たした。
- 誤って0を返す経路は、コード上も実測上も見つからなかった。
- 読めないディレクトリの扱いは、主張と一部ずれがある。下の留意1に分けて書く。

## 3. 留意2: 手順書の `$source_licenses` と冪等な複製

- 手順書（`docs/WINDOWS_CROSS_BUILD.md` の配布時検証）は次のようになった。
  - `source_licenses` を既定値つきで定義した。既定値は第92の保管ステージの `licenses`。
  - ZIP から取り出す場合の2行をコメントで示した。
  - `test -f "$source_licenses/crates/THIRD-PARTY-NOTICES.txt"` で、`licenses` ディレクトリそのものを指しているかを確かめる。
  - 複製を `mkdir -p "$stage/licenses"` と `cp -a "$source_licenses/." "$stage/licenses/"` に変えた。
  - `NOTICE_CLONE` は、すでに `.git` があれば clone を省く。
- 判定側で、コードブロックを手順書から機械的に抜き出した（`checker95-doc/literal/block.sh`、16行）。SHA-256 は `6c8586b0a904f291c4c32c0ab6095ffbf66a5928788a5a00c895cdda898bdd41` で、実装側の `target/batch95/literal/block.sh` とバイト一致した。
- 抜き出したブロックを手を加えずに実行した（`checker95-doc/literal.log`、スクリプトは `checker95-scripts/literal.sh`）。`stage`・`NOTICE_CLONE`・`source_licenses` は環境変数で渡した。`NOTICE_CLONE` は、実装側の既定の場所を使わず判定側の領域に置いた。

| 条件 | 1回目 | 2回目 |
|---|---|---|
| A: `NOTICE_CLONE` を新規 clone（GitHub main、`a4287e7`）、`$stage/licenses` が事前に存在 | 終了0、23/23、ファイル23件、入れ子なし | 終了0（clone 省略）、23/23、23件、入れ子なし |
| B: `NOTICE_CLONE` に判定側クローン、`$stage/licenses` なし | 終了0、23/23、23件、入れ子なし | 終了0、23/23、23件、入れ子なし |
| S: 1つの bash でブロックを2回続けて `source` | 終了0、23/23 | 終了0、23/23、23件、入れ子なし |
| Z: 手順書のコメントどおり第92 ZIP から第89の 7-Zip で `licenses/*` を取り出して `source_licenses` に指定 | 終了0、23/23、23件、入れ子なし | 終了0、23/23、23件、入れ子なし |

対照の実測:

- `$stage/licenses` に前の残りファイルがある: `EXTRA` 1件で終了1（手順書の追記どおり）
- `stage` 未設定: 2行目の `${stage:?…}` で止まり終了1
- `source_licenses` が1つ上の階層を指す: `test -f` で止まり終了1。`$stage` は作られない

## 4. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker95-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker95 専用）。オフライン Cargo キャッシュは判定側第94の複製（`Cargo.toml`・`Cargo.lock` は第94から不変）
- 期間: 2026-12-11T07:27:39Z〜11:11:31Z（クロス clippy を含む）
- 最初の起動（07:27:24Z）は、判定側の準備ミス（`logs/` ディレクトリ未作成）で、どの段も実行されずに終わった。ログを書けずに各段が開始前に失敗しただけで、テストは1件も走っていない（`all-attempt0-nologsdir.log`）。ディレクトリを作って 07:27:39Z に起動し直したものが上の実行で、テストの再試行ではない
- 負荷ゲート: 各段の開始前に dev-01 の1分負荷を確認し、16以上の間は1分ずつ待った。待ちは計152回（`logs/gate.txt`）で、打ち切り（240分）には達していない。各段の開始時負荷は7.14〜15.97で、すべて16未満。終了時の最大は33.82（product-clippy）。再試行は0回

| 区分 | 件数 | 結果 | 第94判定側との名前差分 | 第95実装側との名前差分 |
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
  - `office-mcp` `145c26f36dfc39baeebf7f94bc92b615515d8bfea3231cd631ca7c19669b3570`
  - `office-web` `1d46af92b4de2e21bdacbe882fc2de02ee0b7c2d9782a312bcca990a44bc3b2a`
  - `office-inspect` `a5ca85557f877d253064a02e79e935487ecb8e229b4cc604a077df78396f8fad`
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・判定側第94ログ・第95実装側ログを比較。`vs_checker92` 欄が判定側第94、`vs_impl93` 欄が第95実装側）。各段の開始・終了時刻と負荷は `logs/*.start`・`*.end`・`*.load-start`・`*.load-end`。

## 5. 記録の照合

- WORKLOG 第95節の次の数字は、判定側の実測と一致した。
  - 終了値表の各行、ツールと手順書のバイト数・SHA-256、`block.sh` の SHA-256
  - 回帰の件数（497、各区分）、fmt 0 B ×3、clippy 0 ×6、HTTP スモーク4文書
- 実装側の照合票 `target/batch95/push-verification.json` は、`a4287e7` での三者一致と作業ツリーがきれいなことを記録している。判定側の開始時の実測とも一致した。
- 実装側の回帰ログは `.rc` 19件がすべて0。`regression-summary.json` は 497/0/0 で、第94との試験名の追加・欠落は0件。
- 実装側の初回の全回帰は、Cargo キャッシュの複製誤りで無効とされ、ログが分けて保管されている（WORKLOG に経緯あり）。判定側の結論は、判定側の再実行だけに基づく。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成
  - 第94判定の留意3（表示内容の許諾適合・送付可否）は、担当者・法務の確認事項として残ると明記されている
  - 手順書の「送付前の要対応と実機確認」節と、Windows 実機「いずれも未実施」の記述は変わっていない
- 第95の追加分に、検証手順の整備を「送付してよい」と読み替える記述はない。

## 6. 判定書作成前の三者一致

- 2026-12-11T11:11:43Z（負荷17.67）に確認した（`checker95-out/prepush.txt`）。
- `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `a4287e7413de2b4b48c0bfac6b240eaa1cfc54b6` だった。main は進んでいない。
- 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH95.md` だけ。リモートの main に `docs/REVIEW_BATCH95.md` はなかった。
- fetch で main 以外の新しい参照（ブランチ `release/w2026-W50`、タグ `w2026-W50`）が見えた。本判定の対象外で、触っていない。

## 7. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH95.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker95-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **読めないディレクトリは、終了値2ではなく1（`MISSING`）になる。**
   - 再現（`checker95-doc/exit-tests.log` の末尾、`exit/u3.*`）:
     - 検証先ディレクトリ自体を `chmod 000` にすると、終了1・`0/23`・`MISSING` 23行
     - 中の `native/` を `chmod 000` または `311` にすると、終了1・`11/23`・`MISSING` 12行
   - 原因: `Path.rglob` は、読めないディレクトリを例外なく読み飛ばす。そのため、中のファイルは「欠落」として数えられる。
   - ツール冒頭の説明文は「a verify directory that does not exist or cannot be read」を終了2としているが、実際の挙動と合っていない。手順書と WORKLOG は「ディレクトリがない・ディレクトリでない・ファイルを読めない」を2と書いており、こちらは実測と一致する。
   - 0を返すことはないので、配布時の検証が誤って通る経路ではない。ただし「欠落」と表示されるため原因を取り違えうるし、「差分あり」の1と区別できない。
   - NG にしない理由: 監督側指示の必須の実測（存在しない `--index` で2、正常0、改変1、誤って0を返さない）はすべて満たしている。この件は第94判定の留意1の範囲外の、権限異常という例外的な経路である。
   - 次に触る機会に、走査で `os.walk(onerror=…)` を使うか、ディレクトリごとに読み取り可否を確かめて2にすることを勧める。直さない場合は、説明文の「or cannot be read」を実際の挙動に合わせる。
2. 第94判定の留意3（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker95-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker95-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`、`logs/gate.txt`
  - 準備ミスで何も実行されなかった最初の起動の記録: `all-attempt0-nologsdir.log`
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 差分・終了値・手順書: `/tank/userdata/codex-tmp/checker95-doc/`
  - ログ: `step-diff.log`・`exit-tests.log`・`literal.log`・`regen-reuse.log`
  - 生成物: `exit/`・`literal/`・`regen-reuse/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker95-scripts/`（`env-drift.sh`・`exit-tests.sh`・`literal.sh`）。集計は第93判定側の `checker93-scripts/count.py` を使った
