# 第65バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の HEAD `bd39e5f56a8002b5de8283c2f5b3f2d99b07d073`（第65バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 起点：第64バッチ判定記録 `8a459f8a8d80346389056528eef34ccbf437061d`
- 指示書 `63c39e6eb5dd6097dbe097b1554486c1ddbefa08`
- 実装 `d00ed7de2667019a0034989184714cc496fc77bc`（Recheck ICC profiles at finalization and stabilize deadline tests）
- 反映記録 `bd39e5f`

`git ls-remote`・fetch 後の `origin/main`・作業クローン `target/batch65/main` の HEAD は、判定の開始時（2026-12-07T02:59Z ごろ）と記録の直前（04:52:47Z）のどちらもこのハッシュだった。作業ツリーに追跡差分は無い（未追跡は `CONSULT_*.md` 3件だけ）。

判定は [第65バッチ指示書](BATCH65_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。D-013 の物差しは、仕様適合、往復保持、テストの実在と全件成功、書式・警告ゼロ、D-010 の綺麗さである。実装者の作業ツリーと `target/batch65/` の自己申告は根拠にせず、照合の相手として読むだけにとどめた。

結果の要約:

- **確定時の ICC 再検査：**
  - 起動時と同じ `PdfAssets::validate_srgb_file` を、確定時にも通るようになった。検査内容は、指定先と開いたファイルの両方が通常ファイルか、480 B を超えないか、同梱版と全バイト一致するか。
  - 判定側で確定時に差し替えた13種類は、どれも明確なエラー（`pdf_generation_failed`、`retryable=true`、パスと理由つき）で失敗した。そのとき正本と公開 PDF は0件のままだった。
    - 試験にある5種：書き手のいない FIFO、480 B の反転、短い、長い、ディレクトリ
    - 判定側の追加8種：`/dev/zero`、`/dev/null`、1 GiB の疎ファイル、FIFO への symlink、宛先の無い symlink、権限なし、空ファイル、Ghostscript の ICC
  - どのケースでも、修復後に同じ承認キーで PDF 1件（39,544 B）を確定できた。
  - 第64バッチ版は、確定時の FIFO で60秒以内に応答しなかった。
- **起動エラーの文脈：** 起動エラーに、対象のパスが付くようになった。対象は、存在しないワークスペース（絶対パス・相対パス）、ワークスペースに指定した通常ファイル、資格情報ファイル、読めない子ディレクトリ。既存の文言の核と OS の英語表示はそのまま残っている。
- **空文字列の ICC：** README に明記され、新規試験 `empty_icc_stops_startup` で固定された。
- **期限試験：**
  - 署名期限と描画中の期限の試験は、`cfg(test)` の試験用時計を使う Rust のサーバー試験に移った。試験用時計は、試験スレッドごとに時刻を固定する。
  - 本番の時刻取得と期限比較は変わっていない。選んだ方法と根拠は WORKLOG に記録されている。
- **テスト（判定側の実行）：** すべて全件成功で、失敗0・無視0だった。
  - 製品 release は253件。第64バッチの246件は名前ですべて残り、7件が加わった。
  - デスクトップは GUI 有効・無効とも6件。サービスは39件、共同編集は79件。HTTP スモークも成功した。
  - fmt の差分と Clippy の警告は、すべて0だった。

判定を変えない留意を末尾に4件挙げる。

## 判定の方法

- **作業環境：**
  - GitHub の main を `target/checker65/repo` に新しくクローンし、`bd39e5f` を取り出して全試験を走らせた。
  - デスクトップは、同じハッシュの2つ目のクローン（セッションの一時領域）でビルドした。
  - Cargo の依存キャッシュは過去の判定のものを共用した（`--locked --offline`）。追加された `rustix` は以前から `Cargo.lock` にあった版で、取得し直しは不要だった。
- **製品の全件試験の条件：** `RUST_TEST_THREADS=2`、一時領域は ZFS 上の `target/checker65/own-tmp`。この機の load average は判定中おおむね90〜110だった。
- **自作プローブ：**
  - `target/checker65/work/startup_probe.py`：起動時に21ケース。標準入力を開いたまま何も送らずに最大10秒待ち、生きていれば initialize を送る。
  - `target/checker65/work/finalize_probe.py`：確定時に8ケース。製品の試験ハーネス `finalize_stdio.py` の部品を使う。正常な ICC で起動し、起動後に指定先を差し替えて承認する。承認には60秒の見張りを付け、そのあと修復して同じ承認キーで再送する。
- **負の対照：** 新しい確定時試験を、第64バッチ版の release バイナリ（`target/checker64/bin-new/office-mcp`）に当てた。
- **新版バイナリ：** `office-mcp` の SHA-256 は `4dc3cd61961524b9dc8bb883a27a78759cbb313f6c2f8d97e6b4ace1c9d8b57b`。

## 受け入れ条件ごとの確認

### 1. 差分の範囲と綺麗さ

`8a459f8..d00ed7d` の変更は15ファイルで、指示書を加えると16ファイル（+645/−172）になる。`docs/DECISIONS.md` の差分は0、デスクトップと共同編集実験の変更も無い。

**ICC の検査（`crates/office-pdf/src/renderer.rs`）：**
- `validate_srgb_file` は次の順に検査する。
  1. パスの metadata が通常ファイルか確かめる。
  2. Unix では `O_NONBLOCK` で開く。検査と open の間に FIFO に差し替わっても、open で止まらないようにするため。
  3. 開いたファイルを fstat して、もう一度通常ファイルか確かめる。
  4. 480 B を超えていれば拒否する。
  5. 481 B までに絞って読み、同梱版とのバイト一致を確かめる。
- 起動時と確定時は、この同じ関数を呼ぶ（`crates/office-mcp/src/workspace.rs` の `Workspace::new` と `render_archive`）。
- 確定時は検査に通ったあと、同梱プロファイルで描画する。指定ファイルのバイト列は同梱版と同一と確かめ済みなので、出力は従来と同じである。

**起動エラーのパス（`workspace.rs`・`actor.rs`）：**
- `path_error` が `"{パス}: {元のエラー}"` の形でパスを添える。元の文言と OS の表示は変えずに残る。
- 走査で失敗した場合は、失敗したディレクトリまたは項目のパスを返す。
- ツール呼び出し側の `files`・`state_files` は、従来どおり `Problem::invalid("/path", 元のエラー)` を返す。ここにはパスを足していないので、MCP の応答は変わらない。

**試験用時計（`crates/office-mcp/src/main.rs`）：**
- `now()` は、`cfg(test)` のときだけ thread_local の `TEST_TIME` を見る。それ以外は `SystemTime::now()` を返す。
- 署名と承認の `now()` の重複定義は、これに一本化された。
- 本番ビルドでは `TEST_TIME` と `after_render` フックはコンパイルされない。期限比較のコードにも変更は無い。
- 残る `SystemTime::now()` は、監査時刻、確認トークンの照合、プラグイン登録の3か所である。どれも期限の判定には使われていない。

**`crates/office-mcp/src/server/tests.rs` の新設：** ツール呼び出しを、tokio を介さずに試験スレッド上で直接行う。そのため thread_local の時計は確実に効く。試験は 2030 年の固定時刻で動くので、実時間が注入時刻を上書きしていれば期限に届かず失敗する。つまり、時計の注入が効いていることを試験自体が確かめている。

### 2. 確定時の特殊ファイル・不正な ICC（実測）

**製品の試験（全件実行の中で成功）：**
- `finalize_rejects_a_writerless_fifo_and_retries_the_same_approval`
- `finalize_rejects_invalid_profiles_and_retries_the_same_approval`
- 既存の `converter_retry`（ファイル欠落）

**判定側の追加プローブ（release バイナリ、実 stdio、実 SQLite）：** 時間は、承認要求を送ってからエラー応答を受け取るまで。

| 起動後の指定先 | 応答まで | 応答の理由 | 正本／PDF | 同じキー `repair` で再送 |
|---|---:|---|---:|---|
| `/dev/zero` への symlink | 2.511 s | 通常の ICC ファイルを指定してください。 | 0／0 | 正本1・PDF 1（39,544 B） |
| `/dev/null` への symlink | 19.960 s | 通常の ICC ファイルを指定してください。 | 0／0 | 同上 |
| 1 GiB の疎ファイル | 3.570 s | 保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。 | 0／0 | 同上 |
| 書き手のいない FIFO への symlink | 14.437 s | 通常の ICC ファイルを指定してください。 | 0／0 | 同上 |
| 宛先の無い symlink | 4.772 s | No such file or directory (os error 2) | 0／0 | 同上 |
| 読み取り権限の無い同梱版コピー | 7.515 s | Permission denied (os error 13) | 0／0 | 同上 |
| 空ファイル | 4.455 s | 保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。 | 0／0 | 同上 |
| Ghostscript の `srgb.icc` への symlink | 7.014 s | 同上 | 0／0 | 同上 |

- 応答はどれも `pdf_generation_failed`・`retryable=true`・`step_id=pdf_finalize` だった。メッセージは `sRGB ICC プロファイル <パス>: <理由>` の形で、試験ハーネスで完全一致を確かめた。
- 応答までの時間のばらつきは、load 約100の負荷と SQLite の処理によるもので、どれも60秒の見張りより十分短い。
- `/dev/zero` も1 GiB の疎ファイルも、読み込みに入る前に拒否された。旧実装の `fs::read` なら、読み続けるかメモリを使い切るおそれがあった。

**負の対照（第64バッチ版の release バイナリ）：**
- `fifo_at_finalize` は `AssertionError: FIFO: no finalization response within 60s` で失敗した（89秒）。旧版では確定処理が止まっていたことになる。
- `invalid_icc_at_finalize` も失敗した。旧版のメッセージにはパスが無く、`sRGB ICC プロファイル <パス>: …` の完全一致を満たさないため。

新しい試験は、それぞれの欠陥を検出できる。

### 3. 起動エラーへのパスの付加（実測）

新版で、要求を送らずに終了を待った結果を次に示す。どの行も終了コード1、標準出力0バイトで、状態 DB は作られなかった。

| 条件 | 終了まで | 標準エラー（判定側の一時ディレクトリ部分は省略） |
|---|---:|---|
| 存在しないワークスペース（絶対パス） | 0.499 s | `/nonexistent-ck64: No such file or directory (os error 2)` |
| 存在しないワークスペース（相対パス） | 0.430 s | `no-such-ck65-dir: No such file or directory (os error 2)` |
| 通常ファイルをワークスペースに指定 | 0.663 s | `…/tests/fixtures/weekly-report.jmd: ワークスペースのディレクトリを指定してください。` |
| 資格情報ファイルが無い状態でトークンを指定 | 0.024 s | `…/ws/.office-actors.json: 接続資格情報を確認できません。` |
| 読めない子ディレクトリ | 0.386 s | `…/ws/locked: Permission denied (os error 13)` |

第64バッチ判定時の存在しないワークスペースのエラーは `No such file or directory (os error 2)` だけで、パスが無かった。

既存の文言は変わっていない。

- ICC の不一致・FIFO・ディレクトリ・権限なし・存在しないファイルの9種は、第64バッチ判定時と同じ本文で、終了コード1、0.04〜1.8秒で止まった。
- legacy・未知の経路・引数なしは、第64バッチと完全に同じ本文だった。
- 同一コピー・symlink・未指定は、起動して initialize に応答した。
- OS 由来の英語表示は翻訳されていない。

固定する試験として、`workspace_startup_errors_identify_the_requested_path` と `credential_startup_error_identifies_the_account_file` が追加された。どちらも標準エラーの完全一致を検査する。

### 4. 空文字列の ICC

- **README：** 確定処理の段落に「空文字列を指定した場合（`OFFICE_PDFA_SRGB_ICC=`）も起動を中止します。」と明記された。
- **試験：** 新規の `empty_icc_stops_startup` が、終了コード1・標準出力が空・診断の完全一致・ワークスペースが空のままであることを固定している。
- **実測：** `OFFICE_PDFA_SRGB_ICC (): No such file or directory (os error 2)`、終了コード1。

### 5. 期限試験の負荷耐性

**移した2件：** 実時間に依存していた2件は、同名で Rust の `server::tests` に移された。

- `expired_signatures_are_rejected_without_mutating_verification`
  - 確認トークン付きの送信は、期限の1マイクロ秒前に行う。検証と署名は期限ちょうどに行う。
  - 次の点を検査する。
    - 検証の前後で署名状態の保存内容が変わらない
    - 署名は `/expires_at` で拒否される
    - 署名者とワークフローが失効する
    - 失効イベントは1件だけ
  - 旧 stdio 版の検査項目は、すべて引き継がれている。
- `finalize_rechecks_external_changes_and_deadline_at_publication`
  - 旧版は、確定時の ICC 読み取り中の FIFO を同期点にしていた。新版は、描画が成功した直後で、公開前の再検査に戻る直前の試験用コールバックを同期点にする。
  - そこで原稿の書き換え・原本への復元・時計の進行を行い、`revision_conflict` 2回と失効1回を確かめる。どの場合も正本と PDF は0件である。

**追加の境界試験：**
- `signatures_completed_before_the_deadline_remain_valid_at_expiry`：期限の1マイクロ秒前に署名を完了し、期限ちょうどでも完了状態と証跡が有効なことを確かめる。
- `signing_requests_already_expired_when_prepared_cannot_be_sent`（stdio）：過去の固定期限で作った依頼は送信できず、証跡は有効なままであることを確かめる。

**判定側の観察：**
- 本番の期限判定は、`now()` の本番側の実装が従来の `SystemTime::now().into()` と同一で、比較のコードも変わっていない。したがって意味は変わっていない。
- 方法と根拠は、WORKLOG の「描画直後の原稿変更と署名期限」節に書かれている。
- 判定側の全件実行は load 約90〜110、ZFS 上の一時領域、2並列だった。この条件でも4件はすべて成功した。第64バッチ判定の留意4で挙げた、実時間4秒の窓への依存は解消された。

### 6. テストの実在と全件成功、書式・警告

| 対象 | 実行 | 結果 |
|---|---|---|
| 製品 fmt | `cargo fmt --all --check` | 出力0バイト |
| 製品 Clippy | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 警告0 |
| 製品 release 全件 | `RUST_TEST_THREADS=2 cargo test --release --locked --offline --workspace --no-fail-fast`、03:00:45Z〜04:51:21Z | **253件成功・失敗0・無視0** |
| 試験名の照合 | 第64バッチ判定時の `--list` 246件と、末尾の名前で比較 | 欠落0、追加7件 |
| デスクトップ fmt | `--manifest-path crates/office-desktop/Cargo.toml` | 出力0バイト |
| デスクトップ Clippy | GUI 無効・有効 | 警告0・0 |
| デスクトップ試験 | GUI 無効・有効 | 6件・6件成功 |
| 共同編集実験 | fmt・Clippy・test | 0バイト・警告0・79件成功 |
| サービス回帰 | 新版 `office-mcp`・`office-inspect`、03:42:56Z〜04:18:15Z | `Ran 39 tests in 2028.771s`、`OK` |
| HTTP スモーク | `crates/office-web/tests/smoke.py` | 成功（終了0） |

追加された7件は次のとおり。

- `credential_startup_error_identifies_the_account_file`
- `empty_icc_stops_startup`
- `finalize_rejects_a_writerless_fifo_and_retries_the_same_approval`
- `finalize_rejects_invalid_profiles_and_retries_the_same_approval`
- `signatures_completed_before_the_deadline_remain_valid_at_expiry`
- `signing_requests_already_expired_when_prepared_cannot_be_sent`
- `workspace_startup_errors_identify_the_requested_path`

実装者の申告（製品253、デスクトップ6＋6、サービス39、共同編集79、fmt・Clippy 0）とすべて一致した。

### 7. WORKLOG との照合と再現性

- WORKLOG の確定時の表（FIFO・反転・短い・長い・ディレクトリの5種）と起動時の表（6種）は、理由の文言・終了コード・副作用（正本／PDF 0、状態 DB なし）・修復後の再送結果（39,544 B）がすべて判定側の実測と一致した。所要時間は負荷が違うので一致しないが、どれも見張りの時間内に応答した。
- 「再測定」節のコマンド（`finalize_stdio.py` の各ケース、`cargo test` の全件、fmt、clippy、デスクトップ、共同編集、サービス）は、Cargo・Poppler・WebKitGTK の場所とビルド出力先を判定側の環境に置き換えて、そのまま再現できた。
- 実装者が開示している製品の先行実行の扱いも、最終表とは区別して記録されている。先行実行は252件成功で、新規の境界試験を加える前のバイナリだった。

## 指摘（留意、判定を変えないもの）

1. **描画中の競合を、出荷バイナリの stdio では試験しなくなった。**
   - 原稿の書き換えと期限到達の競合は、`cfg(test)` のコールバックによるプロセス内の試験に移った。実 stdio・別プロセス・実時間での確認は無くなっている。
   - 指示書が求めた「代替の同期手段」として妥当で、検査項目も引き継がれている。
   - 将来、ツール呼び出しの経路（tokio の `spawn_blocking`）と描画の間に別の処理が入ると、この試験は検出できない。stdio 側にも、描画後の再検査を通す最小限の試験を1本残すかどうかは、監督側の判断事項とする。
2. **試験用時計は thread_local である。** 描画や署名の処理が将来、別スレッドで動くようになると、`TEST_TIME` が効かずに実時間が使われる。その場合は試験が 2030 年の期限に届かずに失敗するので、黙って壊れることは無い。ただ、時計の注入方法の前提として WORKLOG かコメントに一言あるとよい。
3. **確定時の失敗応答は、負荷のもとで最長約20秒かかった。** 判定側の実測（load 約100）で `/dev/null` は19.96秒、FIFO への symlink は14.4秒だった。ICC の検査そのものは即時で、残りは負荷のもとでの SQLite とプロセスのスケジューリングとみられる。無期限に止まらないという受け入れ条件は満たしている。
4. **判定側の段取りの開示。**
   - 製品の全件、デスクトップ、サービス回帰、確定時プローブ、負の対照を、高負荷の機で一部並行させた。
   - 起動プローブの初回は、新版バイナリのコピーが終わる前に起動して `Text file busy` で中断した。コピーの完了（SHA-256 照合）を待って再実行し、上表はその値である。
   - 依頼文で「待っていた release ビルドは完了」と伝えられたのは実装者側のビルドと判断した。判定には自分の複製でビルドしたものだけを使った。

## 判定側の成果物（Git管理外）

`target/checker65/` に次のものを置いた。

- `repo/`：判定用のクローン
- `work/`：実行スクリプト、`startup_probe.py`、`finalize_probe.py`
- `out/startup-new.json`：起動プローブの全記録
- `out/names64.txt`・`out/names65.txt`：試験名の一覧
- `out/logs/`：各実行のログ、終了コード、開始・終了時刻、`bin-new.sha256`、`finalize-probe.log`、`old64-*.log`

デスクトップの2つ目のクローンは、セッションの一時領域に置いた。
