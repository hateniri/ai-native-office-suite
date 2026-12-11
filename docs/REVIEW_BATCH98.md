# 第98バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `221cece1f39ece74e23e919b03b5fcd634b40680`（第98バッチ実装）
  - 起点は第97独立判定 OK の記録 `8890db3664974f76b0dbed2e38cbbf852033223f`
- 物差し:
  - 判定指示書 `target/batch98/REVIEW_INSTRUCTIONS.md`（共有ツリー）
  - 第97判定書 `docs/REVIEW_BATCH97.md` の留意1・2
  - 決定台帳の D-010・D-013
- 実装は Claude Code の別セッション（office-claude）が行った。本判定は、そのセッションの文脈を持たない独立チェッカーが行った。
- 実装側の記録（共有ツリー `target/batch98/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。**説明文と手順書を実挙動に合わせたことは、送付してよいことを意味しない。** Windows 実機での起動・インストール・操作は、実装側・判定側とも行っていない。動作したとは扱わない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 起点・差分 | **満たす** | `8890db3` は `221cece` の親。差分は3ファイル（WORKLOG +61/−0、手順書 +5/−1、ツール +9/−3）。ツールの差分は冒頭 docstring の中だけで、docstring を除いた構文木（`ast.dump`）は `8890db3` の版と一致。製品コード・依存・ビルド設定・索引の変更は0件。第97節までの WORKLOG 1,125,388 B は SHA-256 `30f6cd7e…c3e6` のままバイト不変 |
| 2. 留意1の明文化と実挙動 | **満たす** | 「たどらない」は検証先の下の項目の規則で、検証先として渡したパスそのものがリンクならリンク先を検証する、と2か所に明記された。実測: 検証先リンク（ZIP 展開先へ相対リンク、第92ステージへ絶対リンク、リンクの連鎖、既存の top-is-link）はすべて終了0・23/23。改変した複製へのリンクは1、壊れたリンクは2。検証先リンクの下にあるリンクは `EXTRA` で1。検証先の下のリンク・FIFO 11種はすべて1 |
| 3. 留意2の明文化と実挙動 | **満たす** | 「ディレクトリはそれ自体を数えず、索引外の空ディレクトリは差分にしない（755 でも 644 でも）」と2か所に明記された。実測: 索引外の空ディレクトリ `755`・`644`・`444`、索引のディレクトリ内の `644` 空ディレクトリ、3段の入れ子の空ディレクトリは、すべて終了0・23/23。空でない余分なディレクトリ内のファイル、索引のディレクトリに足した新しいサブディレクトリ内のファイルは `EXTRA` で1。空ディレクトリ＋1バイト改変は1。権限はすべて戻した |
| 4. 終了値区分の維持 | **満たす** | 第92ステージ・ZIP 展開先・NSIS 展開先は0。1バイト改変・欠落・余分・空の検証先・リンク・FIFO は1。索引の欠落・読めない・壊れた JSON・空・項目不正・重複、検証先の欠落・ファイル、読めないファイル、入れない／読めないディレクトリ（`644`・`444`・`000`・`311`、検証先そのもの・サブディレクトリ・改変との重なり）は2。全62件で traceback 0。同じ62件を `8890db3` の本体でも実行し、終了値は62件すべて一致した |
| 5. 手順書と説明文 | **満たす** | 手順書の検証節とツール冒頭の説明文の全体を読み、実測と照合した。記述は実挙動と一致し、第97判定の留意1・2を挙動の問題として蒸し返す書き方にはなっていない。表現の補足が望ましい2点は留意1・2に分けた |
| 6. 回帰 | **満たす** | 497件成功・失敗0・無視0。試験名は第97判定側・第98実装側と一致。fmt 3構成で差分0 B、clippy 6構成（Windows GNU 2構成を含む）で警告0、HTTP スモーク4文書通過、19段すべて終了値0 |
| 7. 記録と push | **満たす** | WORKLOG 第98節の数字は判定側の実測と一致した。対象外の項目と第97判定の留意3は要確認として残っている。三者一致は判定開始時と判定書作成前に確認した。push 後の確認は §9 |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/codex-tmp/checker98-source`
  - GitHub main から新規に作成した。既存の checker98 クローン、判定側出力先、`docs/REVIEW_BATCH98.md` はいずれもなかった。
- 開始時（2026-12-11T19:07:45Z、1分負荷8.61）: `git ls-remote`、fetch 後の `origin/main`、クローンの `HEAD` はいずれも `221cece1f39ece74e23e919b03b5fcd634b40680`。作業ツリーの変更0件（`checker98-out/start.txt`）。
- `221cece^` = `8890db3664974f76b0dbed2e38cbbf852033223f`。`merge-base --is-ancestor` も終了0。
- 共有ツリー `~/projects/ai-native-office-suite` では Git コマンドを実行していない。`target/batch98/` と `target/batch92/packaging/` は読むだけにした。
- 環境: `CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`。`TMPDIR` とキャッシュは checker98 専用領域。sudo・システム全体への導入・ライセンスへの同意・秘密情報の使用はなし。
- 差分（`checker98-doc/step-diff.log`）は3ファイルで、全件読んだ。
  - `Cargo.toml`・`Cargo.lock`（ワークスペースと各 crate）と索引 `docs/THIRD_PARTY_NOTICES_INDEX.json`（6,104 B・`b295b0d2…947be`）は変わっていない。
  - ツール: 差分は `-U0` で `@@ -15,3 +15,9 @@` の1か所だけで、冒頭 docstring の中にある。docstring を取り除いた構文木を `8890db3` の版と比べ、一致した（`checker98-doc/ast-compare.log`、`checker98-scripts/astcmp.py`）。docstring の閉じ `"""` 以降の行もバイト一致。旧 10,087 B・`1011a968…71a8` → 新 10,617 B・`4314460bcbd55848deb1a771a253701876d805a71a6ce4461875c19a019473f6`。
  - 手順書: `@@ -384 +384,5 @@` の1か所。旧 46,442 B → 新 47,320 B・`b27248c7176f2057697b57755cca53f63e95be04646d77de0c7e226959a8bdef`。
  - WORKLOG の削除行は0。`8890db3` の版は 1,125,388 B・`30f6cd7e2a4fdea5efd85b444621fd7a61dcef69817a39009bfcc9a74e6dc3e6`。新しい版の先頭 1,125,388 B も同じ SHA-256。新しい版は 1,132,765 B・`e67a24d80454df1a5e57411a34dfbfab511067fc0c1cde026cc866340ef0f6ce`。
  - 以上の数字は WORKLOG 第98節の記載と一致した。

## 2. 終了値の実測の方法

- スクリプト: `checker98-scripts/exit-tests.sh`（第97判定側の試験に、検証先リンク6件と空ディレクトリ10件を足した62件）。環境は `checker98-scripts/env-drift.sh`。
- 複製元は第92の保管 ZIP（`target/batch92/packaging/batch92-windows-x64-unsigned.zip`）から取り出した `licenses/`。各ケースで新しく複製した。
- 修正後の本体（`221cece`）の結果は `checker98-doc/exit/`、`checker98-doc/exit-tests.log`、一覧は `checker98-doc/exit-summary.txt`。
- 修正前の本体（`8890db3`）は `git archive` で取り出したツリー（`checker98-doc/oldrepo/`、索引は `cmp` で同一）から同じ62件を実行した（`checker98-doc/exit/old/`、`exit-tests-oldtool.log`）。
  - 62件すべてで終了値が一致した。出力の違いは、リンク先の絶対パスに作業ディレクトリ名（`exit/` と `exit/old/`）が入る2件だけ。
  - 最初の修正前の実行は、本体だけを別の場所に複写したため、本体の位置から探す既定の索引が見つからず全件2になった。判定には使っていない。本体と索引を元のツリー構成で置き直して実行し直したものを使った。
- 権限を変えたケースは実測の直後に戻した。両方の実行の最後に、読めない項目0件・`x` のないディレクトリ0件を確認した。
- traceback は62件×2回の全出力で0件。

## 3. 留意1の明文化（検証先そのもののリンク）

- 説明文（英語）: 「Symbolic links below the verify directory are never followed」とし、「This rule covers entries below the directory only: when the verify directory given on the command line is itself a symbolic link, the directory it points to is checked」と追記した。
- 手順書: 「検証先ディレクトリの下にあるシンボリックリンクはたどらない」とし、「この『たどらない』は検証先の下の項目についての規則である。`verify` に渡した検証先のパスそのものがシンボリックリンクの場合は…リンク先のディレクトリを検証する」と追記した。

| ケース（修正後の本体） | 終了値 | 照合 |
|---|---|---|
| 第92 ZIP 展開先への絶対リンク（`top-is-link`） | 0 | 23/23 |
| 同じく相対リンク（`top-link-relative`） | 0 | 23/23 |
| 第92ステージへの絶対リンク（`top-link-to-stage`） | 0 | 23/23 |
| リンクを指すリンク（`top-link-chain`） | 0 | 23/23 |
| 1バイト改変した複製へのリンク（`top-link-to-changed`） | 1 | 22/23、`CHANGED` |
| 壊れたリンク（`top-link-broken`） | 2 | 理由1行 `NotADirectoryError` |
| 検証先リンクの下にリンクがある（`top-link-with-link-below`） | 1 | `EXTRA native/sublink` |

検証先の下のリンク・FIFO（ディレクトリへ・ファイルへ・壊れた・内部ディレクトリへ・自己参照・サブディレクトリ内のリンク、FIFO、索引のファイルをリンク（2種）や FIFO に置き換え、索引のディレクトリをリンクに置き換え）の11件は、従来どおりすべて終了1（`EXTRA`・`NOTFILE`）。記述は実挙動と一致する。

## 4. 留意2の明文化（空ディレクトリ）

- 説明文: 「Directories are not counted on their own. … an empty directory that the index does not list holds no notice text and is not a difference, whatever its permissions (755, or 644 that can be listed but not entered: with nothing in it there is no entry to examine).」
- 手順書: 「ディレクトリはそれ自体を数えない。…索引にない空のディレクトリ…は差分にしない（終了値は変わらない）。権限が `755` でも、名前は読めるが中に入れない `644` でも同じで、中身がなければ調べる項目がないため終了値2にもならない。」

| ケース（23件そろった複製に追加） | 終了値 | 照合 |
|---|---|---|
| 検証先直下の空ディレクトリ `755`（`empty-755-top`・`extra-empty-dir-755`） | 0・0 | 23/23 |
| 同じく `644`（`empty-644-top`・`extra-empty-dir-644`） | 0・0 | 23/23 |
| 同じく `444`（`empty-444-top`） | 0 | 23/23 |
| 索引のディレクトリ `native/` の中の空ディレクトリ `644` | 0 | 23/23 |
| 3段の入れ子の空ディレクトリ `deep/er/est` | 0 | 23/23 |
| 空ディレクトリ `755` ＋ `LICENSE` 1バイト改変 | 1 | 22/23、`CHANGED` |
| 余分なディレクトリにファイル1件（`extra-dir-with-file`） | 1 | `EXTRA dirwithfile/z.txt` |
| 索引のディレクトリに足したサブディレクトリにファイル1件 | 1 | `EXTRA native/newsub/z.txt` |
| （参考）空ディレクトリ `000`・`311` | 2・2 | 理由1行 `PermissionError` |

`755`・`644` が0になることは記述どおり。空でない余分な内容は差分1になる。`000`・`311` の空ディレクトリは名前の一覧を取れないので2になる（留意1）。

## 5. 終了値区分の維持

| 区分 | ケース | 終了値 |
|---|---|---|
| 一致 | 第92ステージ・ZIP 展開先・NSIS 展開先 | 0・0・0（23/23） |
| 差分 | 1バイト改変・欠落・余分なファイル・空の検証先 | 1・1・1・1 |
| 差分 | 検証先の下のリンク・FIFO 11種（§3） | すべて1 |
| 検証不能 | 索引の欠落・読めない・壊れた JSON・空の一覧・項目不正・パス重複 | すべて2 |
| 検証不能 | 検証先の欠落・ファイル、読めないファイル（索引内・索引外） | すべて2 |
| 検証不能 | 入れないディレクトリ: `native/` を `644`・`444`、`crates/` を `644`、2階層下を `644`、検証先を `644`・`444`、`644`＋改変・欠落・リンク、`444`＋改変 | すべて2 |
| 検証不能 | 読めないディレクトリ: 検証先を `000`・`311`、`native/` を `000`・`311`、`000`＋改変 | すべて2 |

traceback は0件。理由は1行。ツールの実行コードは `8890db3` から変わっていないので（§1）、`regenerate` の挙動も第97判定の実測（一致0・改変索引1）から変わらない。本判定では `regenerate` を実行し直していない。

## 6. 手順書と説明文の全体

- ツール冒頭の説明文の全体（コマンド2つの説明、終了値0・1・2、リンク、ディレクトリ）を読み、§3〜§5 の実測と照合した。食い違いはなかった。
- 手順書の検証節（`NOTICE_CLONE`、複製手順、`EXTRA`・`MISSING`・`CHANGED`、終了値2の5項目、リンクの段落、空ディレクトリの段落）を読み、実測と照合した。食い違いはなかった。
- 新しい2段落は、第97判定の留意1・2を「挙動として正しい範囲」として書いており、挙動の欠陥として蒸し返す書き方ではない。挙動の変更もしていない（§1）。
- 補足が望ましい表現は2点ある（留意1・2）。どちらも記述の範囲外で起きることで、記述そのものは誤りではない。誤って0を返す方向の食い違いでもない。

## 7. 回帰

- 実行: `bash /tank/userdata/codex-tmp/checker98-out/all.sh`（`CARGO_BUILD_JOBS=2`、`RUST_TEST_THREADS=2`、`TMPDIR` と各キャッシュは checker98 専用）。オフライン Cargo キャッシュは判定側第97の複製（`Cargo.toml`・`Cargo.lock` は第97から不変）
- 期間: 2026-12-11T19:08:25Z〜20:05:50Z（クロス clippy を含む）
- 負荷: 各段の開始前に dev-01 の1分負荷を確認する負荷ゲートを通した。各段の開始時負荷は5.33〜10.43で、すべて16未満。待ちは0回（`logs/gate.txt` は作られていない）。終了時の最大は10.43。再試行は0回

| 区分 | 件数 | 結果 | 第97判定側との名前差分 | 第98実装側との名前差分 |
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
  - `office-mcp` `304d5f67e4a760255e89dcb5d148fbb3db1946df89a5f3c2f6bb42325fa5f798`
  - `office-web` `85ce932bdf43b1a7dd63abfad8668d1627851acb6219027331e1526dd96aeaaa`
  - `office-inspect` `332ecfb2c7447d2a7acf05848a69e047b3efe6fbadb03f2beb25b4452b08f52a`
- 集計: `count.json`（第93判定側の `count.py` で、判定側ログ・判定側第97ログ・第98実装側ログを比較。`vs_checker92` 欄が判定側第97、`vs_impl93` 欄が第98実装側）。各段の開始・終了時刻と負荷は `logs/*.start`・`*.end`・`*.load-start`・`*.load-end`。

## 8. 記録の照合と判定書作成前の三者一致

- WORKLOG 第98節の次の数字は、判定側の実測と一致した。
  - 差分の位置（`@@ -15,3 +15,9 @@`・`@@ -384 +384,5 @@`）、構文木の一致
  - ツール・手順書・索引のバイト数と SHA-256、第97節までの WORKLOG のバイト数と SHA-256
  - 終了値表の各行（判定側の62件に同じケースが含まれ、値も一致）
  - 回帰の件数（497、各区分）、fmt 0 B ×3、clippy 0 ×6、HTTP スモーク4文書、19段すべて終了0
- 実装側の記録:
  - `target/batch98/push-verification.json` は、`221cece` での三者一致と作業ツリーがきれいなことを記録している。判定側の開始時の実測とも一致した。
  - `drift/before.out`・`after.out` は各36件（0が7、1が10、2が19）。名前・終了値・traceback 数は前後で一致し、traceback は0件。
  - 回帰ログの `.rc` は19件がすべて0。`regression-summary.json` は 497/0/0 で、第97との試験名の追加は0件。
- 対象外の項目は、未実施・要確認として残っている。
  - WORKLOG「変更範囲」: 署名、Windows 実機確認、ベータ送付、製品名・識別子・版番号の確定、法務判断、空キャッシュ完全オフライン再生成、検証先リンク・空ディレクトリの挙動変更
  - 第97判定の留意3（表示内容の許諾適合・送付可否）は、担当者・法務の確認事項として本バッチの対象外と明記されている
- 第98の追加分に、説明文の明文化を「送付してよい」と読み替える記述はない。

- 判定書作成前の三者一致は 2026-12-11T20:06:01Z（負荷6.87）に確認した（`checker98-out/prepush.txt`）。
  - `git ls-remote origin refs/heads/main`、fetch 後の `origin/main`、判定側クローンの `HEAD` は、いずれも `221cece1f39ece74e23e919b03b5fcd634b40680` だった。main は進んでいない。
  - 作業ツリーの変更は未追跡の `docs/REVIEW_BATCH98.md` だけ。リモートの main に `docs/REVIEW_BATCH98.md` はなかった。

## 9. push 後の三者一致

- 本書は、判定側クローンから `docs/REVIEW_BATCH98.md` の1ファイルだけをコミットし、`origin/main` へ通常の push（強制なし）で載せた。
- push 後の三者一致（本書のコミットを指す）は、本書の中には書けない。`/tank/userdata/codex-tmp/checker98-out/postpush.txt` に記録した。

## 留意（判定範囲外・NG の根拠にしない）

1. **説明文の「whatever its permissions」は、`000`・`311` の空ディレクトリには当てはまらない。**
   - 再現（`checker98-doc/exit/empty-000-top-observe.*`・`empty-311-top-observe.*`）: 23件そろった複製に索引外の空ディレクトリを置き、`chmod 000` か `311` にすると、終了2（`PermissionError`、理由1行）。
   - 名前の一覧を取れないので中身が空かどうか確かめられず、終了2は「読めないディレクトリは2」の規則どおりで、安全側の挙動である。英語の文も「is not a difference」（差分1ではない）とは合っており、括弧内の例は `755`・`644` に限られている。手順書は「`755` でも…`644` でも」と書いており、正確である。
   - ただし「whatever its permissions」だけを読むと、どの権限でも終了0と誤解しうる。「(755 or 644; a directory that cannot be listed, such as 000 or 311, is still exit 2)」のように補うと誤解がなくなる。
2. **`$stage/licenses` が既にシンボリックリンクだと、手順は実ディレクトリを作らない。**
   - 手順書は「上の手順の `$stage/licenses` は `mkdir -p` で作る実ディレクトリなので、配布時の手順ではこの場合（検証先そのものがリンク）は起きない」と書く。また「梱包手順が `$stage/licenses` を先に作っていても…よい」とも書く。
   - 再現（`checker98-doc/stagelink.log`）: `$stage/licenses` をほかのディレクトリへのリンクとして先に作っておき、手順書の `mkdir -p` → `cp -a` → `verify` を実行すると、`mkdir -p` は終了0でリンクを残し、23件はリンク先に複製され、`verify` はリンクをたどって終了0・23/23。梱包先 `$stage` の中には実体が入らない。
   - 現在の梱包手順ではリンクは作らないので、配布物には影響しない。表示の検証は正しく通っており、誤って0を返しているわけでもない。ただし「実ディレクトリなので起きない」は「手順が実ディレクトリを作った場合は」と限定するか、手順に `test ! -L "$stage/licenses"` を足すと確実になる。
   - なお、第97判定書の留意1にも「`mkdir -p` で作る実ディレクトリなので、配布時の手順では起きない」と書いた。本判定の実測から、これも同じ限定が必要だった。
3. 第97判定の留意3（表示内容の許諾適合・送付可否）は、引き続き担当者・法務の確認事項。

## 判定側のログと生成物の所在

いずれも `/tank` 配下の判定側専用領域にあり、Git には入れていない。

- 開始時の状態: `/tank/userdata/codex-tmp/checker98-out/start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker98-out/`
  - スクリプト: `env.sh`・`regress.sh`・`all.sh`・`cross.sh`（判定側第97の複製で、パスだけを checker98 に変えた）。負荷ゲートは最長240分で打ち切る
  - ログ: `all.log`、`logs/*.{log,rc,start,end,load-start,load-end}`（負荷ゲートの待ちがなかったため `logs/gate.txt` はない）
  - 集計: `count.json`
  - 照合票: `prepush.txt`・`postpush.txt`
- 差分・終了値: `/tank/userdata/codex-tmp/checker98-doc/`
  - ログ: `step-diff.log`・`ast-compare.log`・`exit-tests.log`・`exit-tests-oldtool.log`・`exit-summary.txt`・`stagelink.log`
  - 生成物: `exit/`（修正前の本体は `exit/old/`）・`oldrepo/`・`old-tool.py`・`new-tool.py`・`stagelink/`
- 判定側スクリプト: `/tank/userdata/codex-tmp/checker98-scripts/`（`env-drift.sh`・`exit-tests.sh`・`astcmp.py`）。集計は第93判定側の `checker93-scripts/count.py` を使った
