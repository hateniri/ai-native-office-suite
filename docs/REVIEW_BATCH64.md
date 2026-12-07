# 第64バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の HEAD `0fa618cbc1962202e4a77ae1e0489189039b2c67`（第64バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 第63バッチ判定記録 `505959754faf70399db8eeebd62a0b27f7abfedd`（本バッチの起点）
- 指示書 `f31573743fee1d7c185497a2e5dc47953e77ae3b`
- 実装 `ff3ab796ceecdd0586fd463c405f6aa60160abbe`（Validate the PDF/A color profile at MCP startup）
- 反映記録 `0fa618c`

作業クローン `target/batch64/main` の HEAD、`origin/main`、`git ls-remote` の値は、判定の開始時（2026-12-06T23:19Z ごろ）と終了時（2026-12-07T01:19Z）のどちらもこのハッシュだった。作業ツリーに追跡差分は無い（未追跡は `CONSULT_*.md` 3件だけ）。

本バッチは、第63バッチ判定の留意7件のうち、留意1（ICC の起動時検査）・留意4（起動エラーの表示）・留意6（Poppler の明記）を手当てする小さなバッチである。判定は [第64バッチ指示書](BATCH64_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。D-013 の物差しは、仕様適合、往復保持、テストの実在と全件成功、書式・警告ゼロ、D-010 の綺麗さである。留意2（字体の配布方法）と留意3（見た目の受け入れ）は、依頼どおり判定の対象外とした。実装者の作業ツリーと `target/batch64/` の自己申告は根拠にせず、照合の相手として読むだけにとどめた。

結果の要約:

- **異なる ICC での起動停止：**
  - 新版の release バイナリでは、不正な指定9種（下の表）がどれも MCP の要求を1件も受け取らずに止まった。終了コードは1、所要時間は0.02〜1.05秒で、標準出力は0バイトだった。
  - そのときワークスペースには何も作られなかった。状態 DB `.office-state.sqlite3` も作られていない。
  - 承認や確定に進む余地はない。
  - 第63バッチ版は、同じ9種のどれでも起動して initialize に応答した。
- **起動エラーの表示：** 起動エラーは5種とも、標準エラーへの本文1行になった。第63バッチ版は `Error: Custom { kind: InvalidInput, error: "…" }` などのデバッグ表示だった。文言そのものは変わっていない。
- **妥当な指定と未指定：** 同梱版のコピー・同梱版への symlink・未指定の3件は、従来どおり起動して応答した。同一コピーと未指定は、承認から確定まで成功した。
- **テスト：** すべて全件成功で、失敗0・無視0だった。
  - 製品 release は246件。第63バッチの243件は名前ごとすべて残り、3件が加わった。
  - デスクトップは GUI 有効・無効とも6件。
  - サービスは39件、共同編集は79件。HTTP スモークも成功した。
  - fmt の差分と Clippy の警告は、すべて0だった。
- **文書：** CONTRIBUTING の「ビルドとテスト」に、Python 3 と Poppler の `pdftotext` が必要だと追記されている。

判定を変えない留意を末尾に5件挙げる。

## 判定の方法

- **作業環境：**
  - GitHub の main を `target/checker64/repo` に新しくクローンし、`0fa618c` を取り出して全試験を走らせた。
  - デスクトップは、入れ子のワークスペース問題を避けるため、同じハッシュの2つ目のクローンでビルドした（第62バッチ判定の留意2と同じ事情）。
  - Cargo の依存キャッシュは第63バッチ判定のものを共用した。ビルド出力は `target/checker64/` 配下に新しく作った。
- **起動時の観測：**
  - 自作プローブ `target/checker64/work/startup_probe.py` を使った。プローブは各ケースで MCP を起動し、標準入力を開いたまま何も送らずに最大10秒待つ。
  - その間に終了したら、終了コード・所要時間・標準出力・標準エラー・ワークスペースの中身を記録する。生きていれば MCP initialize を送り、応答を確かめる。
  - 同じプローブを、第63バッチ判定でビルドした旧版 release（`deaad49`、`office-mcp` SHA-256 `f0e33ea1…`）と、今回ビルドした新版（`office-mcp` SHA-256 `31a9328d…`）の両方に当てた。
- **新しい試験の負の対照：** 新規の Python 試験3件を、旧版バイナリに当てた。
- **負荷：** 判定中のこの機の load average は68〜113だった。

## 受け入れ条件ごとの確認

### 1. 差分の範囲

`deaad49..0fa618c` の変更は12ファイルだった。

- **製品コード（3ファイル）：** `office-mcp/src/main.rs`・`workspace.rs`、`office-pdf/src/renderer.rs`。
- **試験（4ファイル）：** `stdio.rs`・`finalize_stdio.py`・`composite_stdio.py`、サービスの `test_workflow.py`。
- **文書：** README、CONTRIBUTING、WORKLOG、指示書、第63バッチ判定記録。
- **変更が無いもの：** `docs/DECISIONS.md`、`Cargo.lock`、デスクトップ、共同編集実験。

`OFFICE_PDFA_SRGB_ICC` を読む製品コードは `crates/office-mcp/src/workspace.rs` の `Workspace::new` の1か所だけだった。全ソースを grep し、office-pdf の CLI・office-web・デスクトップには該当が無いことを確かめた。そのため、指示書の「同じ変数を読む他の入口があれば全て」は、この1か所で満たされる。

検査は `Server::new` の先頭で呼ばれる `Workspace::new` の中にある。つまりアクターの接続（状態 DB の作成）、初期スナップショット、確定処理の復旧、MCP の初期化よりも前に行われる（`crates/office-mcp/src/server.rs:103`）。照合処理 `validate_srgb_profile` は、起動時と描画時で共用されている。

### 2. 異なる ICC で起動時点に止まること（実測）

新版の結果を次の表に示す。どの行も標準入力を開いたまま、要求を1件も送っていない。

| 指定 | 終了コード | 要求なしで終了するまで | 標準出力 | 標準エラー（パス部分は省略） | ワークスペース |
|---|---:|---:|---:|---|---|
| 同梱版の末尾1バイトを反転（480 B） | 1 | 0.081 s | 0 B | `OFFICE_PDFA_SRGB_ICC (…): 保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。` | 原稿のみ |
| 同梱版に1バイト追加（481 B） | 1 | 0.530 s | 0 B | 同上 | 原稿のみ |
| 同梱版の末尾1バイトを削除（479 B） | 1 | 0.635 s | 0 B | 同上 | 原稿のみ |
| 旧来のシステム ICC（Ghostscript の `srgb.icc`、2,576 B） | 1 | 0.023 s | 0 B | 同上 | 原稿のみ |
| 存在しないファイル | 1 | 0.627 s | 0 B | `OFFICE_PDFA_SRGB_ICC (…): No such file or directory (os error 2)` | 原稿のみ |
| 書き手のいない FIFO | 1 | 1.048 s | 0 B | `OFFICE_PDFA_SRGB_ICC (…): 通常の ICC ファイルを指定してください。` | 原稿のみ |
| ディレクトリ | 1 | 0.356 s | 0 B | 同上 | 原稿のみ |
| 読み取り権限の無い同梱版コピー | 1 | 0.111 s | 0 B | `OFFICE_PDFA_SRGB_ICC (…): Permission denied (os error 13)` | 原稿のみ |
| 空文字列 | 1 | 0.074 s | 0 B | `OFFICE_PDFA_SRGB_ICC (): No such file or directory (os error 2)` | 原稿のみ |
| 同梱版のコピー | 起動・initialize 応答 | — | — | 空 | 原稿＋状態 DB |
| 同梱版への symlink | 起動・initialize 応答 | — | — | 空 | 原稿＋状態 DB |
| 未指定 | 起動・initialize 応答 | — | — | 空 | 原稿＋状態 DB |

第63バッチ版に同じ12ケースを当てると、12ケースすべてが起動を続けて initialize に応答し、ワークスペースに状態 DB を作った。旧版では、不正な ICC は承認後の確定まで気づけなかったことになる。その挙動は第63バッチ判定の留意1で実測済みである。新版では、異なる ICC を指定した MCP が要求を受け付ける前に止まるので、ワークフローの開始・承認・確定のどれにも進めない。

FIFO は「通常ファイルか」の検査で先に拒否され、読み取りで待ち続けることは無かった。読み取る量は、同梱版のサイズに1を足した481バイトまでに絞られている。

### 3. 起動エラーの表示

| 起動エラー | 第63バッチ版の標準エラー | 新版の標準エラー |
|---|---|---|
| `OFFICE_PDF_BACKEND=legacy` | `Error: Custom { kind: InvalidInput, error: "legacy PDF 経路は廃止されました。krilla を指定してください。" }` | `legacy PDF 経路は廃止されました。krilla を指定してください。` |
| 未知の経路（`cairo`） | `Error: Custom { kind: InvalidInput, error: "PDF 経路には krilla を指定してください。" }` | `PDF 経路には krilla を指定してください。` |
| 引数なし | `Error: "使い方: office-mcp <ワークスペース> または office-mcp --print-registry"` | `使い方: office-mcp <ワークスペース> または office-mcp --print-registry` |
| 存在しないワークスペース | `Error: Os { code: 2, kind: NotFound, message: "No such file or directory" }` | `No such file or directory (os error 2)` |
| `legacy` と不正 ICC の同時指定 | legacy のデバッグ表示 | legacy の本文（経路の検査が先） |

新版ではどれも終了コード1で、標準出力は0バイト、ワークスペースには何も作られなかった。共通経路 `main` が `run()` のエラーを `{error}`（Display）で1回だけ出す形になり、文言は変わっていない。`retired_pdf_backend_is_rejected_before_serving_the_workspace` は、標準エラーの完全一致・終了コード1・標準出力が空であることまで検査するよう強められている。

### 4. 追加試験の実在と、検出力（負の対照）

`crates/office-mcp/tests/stdio.rs` に3件が追加され、`finalize_stdio.py` の同名シナリオを実 stdio で動かす。

- `mismatched_icc_fails_before_mcp_initialization`：末尾1バイトを変えた ICC で起動する。initialize を送らずに10秒以内の終了を待ち、次の4点を検査する。
  - 終了コード1
  - 標準出力が空
  - 診断の完全一致
  - ワークスペースが原稿1件のまま
- `matching_icc_starts_and_finalizes`：同梱版のコピーを指定して、週報の承認・確定までを確かめる。
- `unset_icc_starts_and_finalizes`：変数を消して同じことを確かめる。

旧版バイナリに当てた負の対照の結果は次のとおり。

- **不一致試験：** 10秒で `TimeoutExpired` になり、失敗した（終了コード1、15.9秒）。この試験は、検査が無いことを検出できる。
- **同一コピーと未指定：** 旧版でも成功した（どちらも 39,544 B の PDF を確定）。従来の動作を確かめる試験として妥当である。
- **表示の試験：** 旧版の legacy 表示はデバッグ形式なので、強めた完全一致の検査は旧版では成り立たない。この点は上の表から明らかである。

### 5. 同期点の両立

従来の試験は、ICC 変数を FIFO や存在しないパスに向け、確定時の失敗や描画中の同期点に使っていた。起動時検査を入れるとそのままでは起動できない。そこで、正常なコピーで起動を通し、その後にファイルを削除するか FIFO に差し替える形に直されている。対象は `during_render`・`converter_retry`・`composite/renderer`・サービスの `test_real_pdf_failure_retries_same_child`。

確定時にもう一度読む挙動（ファイルを直せば同じ承認キーで再試行できる）は残っている。上の4試験は、どれも今回の全件実行で成功した。理由は WORKLOG の「設定の読み取りと確定時の再検査」節に書かれている。

### 6. テストの実在と全件成功、書式・警告

| 対象 | 実行 | 結果 |
|---|---|---|
| 製品 fmt | `cargo fmt --all --check` | 出力0バイト |
| 製品 Clippy | `--workspace --all-targets -D warnings` | 警告0 |
| 製品 release 全件 | `RUST_TEST_THREADS=2`、一時領域は `/tank` 上（`target/checker64/own-tmp`）、23:25:32Z〜01:18:56Z | **246件成功・失敗0・無視0** |
| 試験名の照合 | 第63バッチ判定時の `--list` 243件と比較 | 欠落0、追加3件（上記） |
| デスクトップ fmt | `--manifest-path crates/office-desktop/Cargo.toml` | 出力0バイト |
| デスクトップ Clippy | GUI 無効・有効の両構成 | 警告0・0 |
| デスクトップ試験 | GUI 無効・有効 | 6件・6件成功 |
| 共同編集実験 | fmt・Clippy・test | 0バイト・警告0・79件成功（2+14+31+10+10+12） |
| サービス回帰 | 新版 `office-mcp`・`office-inspect` を指定、00:14:41Z〜00:52:24Z | `Ran 39 tests in 2196.174s`、`OK` |
| HTTP スモーク | `crates/office-web/tests/smoke.py` | 成功（終了0） |

実装者は WORKLOG で、署名期限試験 `expired_signatures_are_rejected_without_mutating_verification` が負荷のもとで初回に1件失敗したと開示していた。製品欄の最終値は、tmpfs と `RUST_TEST_THREADS=1` で全件を再実行したものである。判定側はそれより厳しい条件で走らせた。一時領域は ZFS 上、並列は2、load は約70〜113である。それでもこの試験を含む246件がすべて1回目で成功した。

### 7. 文書（留意6）

- **CONTRIBUTING：** 「ビルドとテスト」の冒頭に、`cargo test` の前に Python 3 と Poppler の `pdftotext`（`poppler-utils`）を用意することと、その理由が追記された。CONTRIBUTING には「提出前確認」という名前の節が無い。そのため、`cargo test`・fmt・clippy の提出前コマンドが並ぶこの節に置いたのは、指示書の意図に合っている。
- **README：** 確定処理の段落で、`OFFICE_PDFA_SRGB_ICC` が起動時に照合され、不一致なら起動を中止すると改められた。
- **CI：** `poppler-utils` を導入する既存の設定と食い違いは無い。

### 8. WORKLOG からの再現

WORKLOG 第64バッチ節の「再測定するコマンド」を判定側の環境に置き換えて実行し、上記の結果を得た。置き換えたのは Cargo・Poppler・WebKitGTK の場所、ビルド出力先、サービス用の Python である。WORKLOG の起動時実測表（5種、終了コード1、標準出力0、ワークスペースのファイル0）とは、診断の内容・終了コード・副作用がすべて一致した。所要時間は負荷が違うので値は一致しないが、どれも数十ミリ秒〜約1秒で、要求を待たずに終了した点は同じである。

## 指摘（留意、判定を変えないもの）

1. **起動時と確定時の検査範囲がそろっていない。**
   - 起動時は「通常ファイル・481バイトまで」を検査するが、確定時の `render_archive` は指定パスを `fs::read` でそのまま読む。
   - 起動後に差し替えた FIFO で待つ挙動は、試験の同期点として意図的に使われているので、現状は妥当である。
   - ただ運用で起動後にファイルが置き換わると、確定が FIFO で止まる余地は残る。実害の報告は無く、指示書の範囲でもない。
2. **OS 由来のエラーは英語の原因表示になる。**
   - 存在しない ICC・権限なし・存在しないワークスペースは、`No such file or directory (os error 2)` などの英語になる。
   - ICC には変数名とパスが添えられるので運用者は特定できる。一方、ワークスペースの不在はパスを含まない。
   - 「文言自体は変えない」という指示に沿った結果なので、改善するかどうかは監督側の判断事項とする。
3. **変数が空文字列のときも起動を止める。** `OFFICE_PDFA_SRGB_ICC=`（空）を「未指定」としては扱わず、起動を止める（表のとおり）。以前も確定時に失敗していたので後退ではない。ただ README には書かれていない。
4. **期限試験は依然として負荷に弱い。** 判定側の実行では成功したが、実装者の初回失敗のとおり、`expired_signatures_are_rejected_without_mutating_verification` は実時間4秒の期限に依存している。第61バッチ判定の留意1（期限試験の窓、または試験用の時計）と同じ系統として、範囲外の別バッチでの対処を引き続き勧める。
5. **判定側の段取りの開示。**
   - 製品の全件、デスクトップ、サービス回帰を、この負荷の高い機で一部並行させた。
   - 起動プローブの初回は、私のスクリプトが symlink を相対パスで作っていたため、symlink ケースが「存在しない」と誤判定された。リンク先を絶対パスに直して再実行し、上表の値はその再実行のものである。その他の16ケースは初回と再実行で同じ結果だった。
   - 依存キャッシュは第63バッチ判定のものを共用した（`--locked --offline`、`Cargo.lock` に差分なし）。

## 判定側の成果物（Git管理外）

`target/checker64/` に次のものを置いた。

- `repo/`：判定用のクローン
- `work/`：実行スクリプトと `startup_probe.py`
- `out/startup-new.json`・`out/startup-old.json`：起動プローブの全記録
- `out/names63.txt`・`out/names64.txt`：試験名の一覧
- `out/logs/`：各実行のログ、終了コード、開始・終了時刻、`bin-new.sha256`

デスクトップの2つ目のクローンは、セッションの一時領域に置いた。
