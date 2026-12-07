# 第67バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の `9f04059c66ab507a9d1fa55a036a767efbc28a8f`（第67バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 起点：第66バッチ判定記録 `ca072e863c5dc580f01e6f7224e165abae4fe95c`
- 指示書 `baf8ecf9cef66c19bf5c6964497e8ead43c0531c`
- 実装 `c8f73aa8124ec4aa282a80f1532de6c6e75df4f1`（Document synchronization assumptions in the stdio race test）
- 反映記録 `9f04059c66ab507a9d1fa55a036a767efbc28a8f`

判定の開始時と終了時のどちらでも、`git ls-remote` と fetch 後の `origin/main` は `9f04059` だった。判定中に main は進んでいない。判定用のクローンは、このハッシュを取り出して追跡差分0件の状態から始めた。

判定は [第67バッチ指示書](BATCH67_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。実装者の作業ツリーと `target/batch67/` の自己申告は根拠にしなかった。照合の相手として読むだけにとどめた。

結果の要約:

- **コメント：** 前提3点と「崩れたら見張りで失敗し、黙って合格しない」旨が、`changed_after_render` の試験コメントと WORKLOG の両方に明記されていた。
- **挙動変更ゼロ：** `baf8ecf..9f04059` で変わったのは、`WORKLOG.md` と試験ファイル1本のコメント行だけだった。判定側では次の3つの方法で確かめた。
  - 試験ファイルの AST が一致した。
  - コメントと空行を除いた字句列が一致した。
  - 判定側で release ビルドした出荷バイナリ2本の SHA-256 が、第66バッチ判定のビルド（`7dd9018`）とバイト単位で一致した。
- **前提が崩れた場合（判定側の負の対照）：** 前提2を崩した版を作った。トリガーから `'localtime'` を外したもので、試験は黙って合格せずに失敗した（rc=1）。
- **テスト（判定側の再実行）：** 失敗0・無視0。製品 release は254件、デスクトップは GUI 有効・無効とも6件、サービスは39件、共同編集は79件。HTTP スモークも成功した。fmt の差分と Clippy の警告は、すべて0だった。製品の試験名254件は、第66バッチ判定の一覧と完全に一致した。

判定を変えない留意を末尾に4件挙げる。

## 判定の方法

- **作業環境：**
  - GitHub の main を `target/checker67/repo` に新しくクローンし、`9f04059` を取り出して試験を走らせた。
  - デスクトップは、外側の作業ツリーの `Cargo.toml` を workspace と誤認しないように、2つ目のクローン（セッションの一時領域、同じハッシュ）でビルドした。
- **ビルド出力の流用：**
  - Cargo のビルド出力は、第66バッチ判定のもの（`target/checker66/target-{product,desktop,dev}`）を reflink で `target/checker67/` に複製した。
  - 実装者は、複製した出力に古い `CARGO_BIN_EXE_*` の絶対パスが残る問題に当たったと記録している。判定側では、複製直後にワークスペースのクレートを `cargo clean -p` で消した。消したのは製品5クレート、collab-proto、office-desktop、office-core である。これで依存だけを再利用した。
  - 試験の後、再ビルドされた release 出力（1 MB 超の実行ファイル）を走査した。`checker66` の文字列を含むものは0件だった。stdio 試験の実行ファイルが参照する `office-mcp` は `target/checker67/target-product/release/office-mcp` だった。
- **依存と実行の条件：**
  - 依存は `--locked --offline` で、`CARGO_HOME` は `target/checker63/cargo`。
  - 一時領域は ZFS 上の `target/checker67/own-tmp`。
  - 製品の全件試験は `RUST_TEST_THREADS=2` で実行した。
  - この機の 1分 load average は、判定中おおむね50〜117だった。
- **スクリプトとログ：** スクリプトは `target/checker67/work/{env,product,service,desktop}.sh`、ログは `target/checker67/out/logs/`。

## 受け入れ条件ごとの確認

### 1. 試験コメントと WORKLOG の記載（目視）

`crates/office-mcp/tests/finalize_stdio.py` の `changed_after_render`（`9f04059` の238〜243行）を読んだ。

```python
# glibc opens the TZ file lazily on its first local time conversion. SQLite's
# 'localtime' modifier in the trigger calls that conversion. The reviewer
# server must not use local time before the trigger fires, so glibc waits
# for the zoneinfo header until we close the FIFO after the edit.
# A missed FIFO rendezvous cannot silently pass. The test fails when the
# 180-second watchdog expires or the vote finishes before a reader arrives.
```

| 指示書の前提 | コメント | WORKLOG 第67バッチ節 |
|---|---|---|
| 1. glibc が TZ ファイルを最初のローカル時刻変換で遅れて開く | 1文目 | 条件1 |
| 2. SQLite の `localtime` がその変換を呼ぶ | 2文目 | 条件2（描画後に発火する一時 DB のトリガー内であることも明記） |
| 3. サーバーがそれより前にローカル時刻を使わない | 3文目 | 条件3 |
| 崩れたら見張りで失敗し、黙って合格しない | 5〜6文目 | 「180秒の見張りで失敗」「投票が先に終わった場合もその場で失敗」「黙って合格することはない」 |

コメントの記述を試験の実コードと突き合わせた。

- 見張りは `deadline = time.monotonic() + 180` で、期限切れの時は `TimeoutError` を投げる。
- FIFO の読み手が現れる前に投票が終わった場合は、`vote.done()` を見て `AssertionError` を投げる。
- 原稿の差し替え後は `vote.result(timeout=180)` で待つ。

コメントの「180秒」「投票が先に終わったら失敗」は、この実装と合っていた。WORKLOG の「読み手を確認する前に投票が終了した場合もその場で失敗する」も、同じ分岐を指している。

**判定側の負の対照（前提2を崩す）：**

- 試験ファイルを `target/checker67/work/probe/` に複製し、トリガー本体の `datetime(0, 'unixepoch', 'localtime')` を `datetime(0, 'unixepoch')` に置き換えた。変えたのはこの1か所だけである。
- この版を判定側の出荷バイナリに当てた。承認者は FIFO で止まらず、revision 1 のまま確定した（`outcome: finalized`）。
- 試験は、投票の応答が期待した `revision_conflict` でないことを示す `AssertionError` で失敗した（rc=1、ログは `out/logs/probe-nolocaltime.log`）。

前提が崩れても試験は黙って合格しない、というコメントの主張を、実行で確かめた。

### 2. 挙動変更ゼロの裏取り

**差分の範囲：**

- `git diff --name-only baf8ecf 9f04059` は2ファイルだった。`WORKLOG.md`（+86）と `crates/office-mcp/tests/finalize_stdio.py`（+6/−2）である。
- 起点 `ca072e8` から指示書 `baf8ecf` までは、`docs/BATCH67_INSTRUCTIONS.md`（+35）の追加だけだった。
- 本番ソース、`stdio.rs` の試験登録（`scenario("finalize/changed_after_render")`）、`docs/DECISIONS.md`、デスクトップ、共同編集、サービスには差分が無い。

**試験ファイルの同一性（判定側の方法、`target/checker67/work/ast_check.py`）：**

| 方法 | 結果 |
|---|---|
| `ast.dump(ast.parse(...))`（属性なし）を前後で比較 | 一致（SHA-256 `eb781f82fac24cee775e127c1a82fdf4cd05a1f539763caefe2d98762acb9396`） |
| `tokenize` の字句列から COMMENT と NL を除いて比較 | 一致 |
| `#` で始まる行を除いたバイト列の SHA-256（WORKLOG の方法の再計算） | 前後とも `6d037454c6ff20bb5968d08638988a77d09e5be808dcf261376db2490f20a28b`。WORKLOG の記載と一致 |
| 差分の `+`/`-` 行のうち、コメントでない行 | 0行 |

**出荷バイナリの同一性：** 判定側で `9f04059` から release ビルドした `office-mcp` と `office-inspect` の SHA-256 は、次のとおりだった。

- `office-mcp`：`61be0fd573d08825060a1e6213a8cfa9263317d0a63d75527e35f9f4a093b267`
- `office-inspect`：`4256357234a221e6ed2f946ac170dde1a67314cb0ec86ed59245f155b21f312d`

どちらも、第66バッチ判定で `7dd9018` からビルドした出荷版の値（[REVIEW_BATCH66](REVIEW_BATCH66.md) に記録）とバイト単位で一致した。製品の挙動が変わっていないことの、最も直接の裏付けである。サービスの試験の前後でも、2本の SHA-256 は変わらなかった（`sha256sum -c` が OK）。

### 3. 回帰の実在

**実装者の記録との照合（`target/batch67/regression-summary.json` とログ）：**

- 採用ログの `test result` 行を判定側で集計し直した。結果は summary と一致した。
  - 製品 release：20バイナリで254件成功・失敗0・無視0。
  - デスクトップ：GUI 有効は4バイナリで6件、GUI 無効は3バイナリで6件。
  - 共同編集：10バイナリで79件。
  - サービス：`Ran 39 tests in 1096.230s` / `OK`。
- 各段の `.rc` はすべて0だった。fmt のログは0バイト、Clippy のログは `Finished` 行だけ（warning は0件）だった。
- 直接試験のログは `post-render edit: revision_conflict revision 2 DB=0 PDF=0`。製品ログにも `finalize_rejects_an_external_edit_after_rendering_over_stdio ... ok` があった。
- `service-bin.check` は2本とも OK だった。

**判定側の再実行（`9f04059`、ログは `target/checker67/out/logs/`）：**

| 対象 | 成功 | 失敗 | 無視 | 実行時刻（12月7日 UTC） |
|---|---:|---:|---:|---|
| 製品 release（20バイナリ） | 254 | 0 | 0 | 10:01:40–10:51:56 |
| デスクトップ GUI 有効（4バイナリ） | 6 | 0 | 0 | 09:39:10–10:01:51 の段内 |
| デスクトップ GUI 無効（3バイナリ） | 6 | 0 | 0 | 同上 |
| サービス | 39 | 0 | 0 | 10:02:35–10:38:23（`Ran 39 tests in 2002.969s`、`OK`） |
| 共同編集（10バイナリ） | 79 | 0 | 0 | 〜11:03:24 |

- **出荷バイナリの直接試験：** `changed_after_render` を判定側の出荷バイナリに3回当てた。3回とも `post-render edit: revision_conflict revision 2 DB=0 PDF=0` だった。
- **試験名：** 製品の実行名254件と `--list` の254件は一致した。第66バッチ判定の一覧（`target/checker66/out/names66.txt`）とも、追加0・欠落0で完全に一致した。
- **fmt：** 製品、デスクトップ、共同編集とも出力0バイト。
- **Clippy（`-D warnings`）：** 製品の全ターゲット、デスクトップの両構成、共同編集の全ターゲットで、いずれも終了0・警告0件。
- **HTTP スモーク：** 成功した（`web-smoke=0`）。

### 4. WORKLOG からの再現性

WORKLOG の「再測定手順」には、次のものがそろっている。

- 実測環境：glibc、Rust、Python、Poppler の版。
- 補助物の所在：Poppler、GTK/WebKitGTK、サービス用 Python、`CARGO_HOME` で、いずれも実在を確かめた。
- そのまま流せるスクリプト：fmt、clippy、release ビルド、直接試験、全件試験、`--list`、HTTP スモーク、サービス、デスクトップの両構成、共同編集。

判定側の実行は、このスクリプトと同じ順序・同じコマンドに、判定側の経路を当てはめたものである。手順の欠落によって再現できない箇所は無かった。差分の確認方法（`git diff --name-only`、`--unified=0`、コメント行を除いたバイト列の SHA-256、`ast.dump`）も、判定側で同じ値を再計算できた。

## 留意（判定は変えない）

1. **実装者の記録で、デスクトップ GUI 有効の `.end` と `.rc` の時刻が他の記録とずれている。**
   - `target/batch67/log/desktop-gui.end` と `.rc` の更新時刻は 09:05:53Z で、反映記録の push（09:03Z）や summary の作成（09:00:48Z）より後だった。
   - 一方、ログ本体は 08:36:05Z のまま変わっていない。summary と WORKLOG の終了時刻は 08:36:06Z である。
   - 計測用シェルの後始末が遅れて書いたものとみられる。`.rc` は0、件数は6件で、内容の矛盾は無い。判定側の再実行でも6件成功しているので、判定には影響しない。
2. **実装者と判定側で、出荷バイナリの SHA-256 が違う。**
   - 実装者の `office-mcp` は `31ecf7c4…`、判定側は `61be0fd5…` だった。
   - ビルドした経路と `CARGO_HOME` が違うためである。比べられるのは同じ環境どうしの値で、判定側は第66バッチ判定と同じ環境でビルドしてバイト一致を得た。
3. **前提3（サーバーがトリガーより前にローカル時刻を使わない）は、コメントでは「must not」と規範として書かれている。**
   - 将来サーバーの起動時などにローカル時刻の変換が入ると、glibc は FIFO を作る前の `TZ`（存在しないパス）で初期化を終えてしまう。その場合、トリガーは止まらない。
   - そのときの試験の振る舞いは、判定側の負の対照と同じ「投票が先に終わって失敗」になる。偽の合格にはならない。偽の失敗の原因を探すときは、このコメントが手がかりになる。指示書の範囲外（同期方式の変更）なので、現状のままでよい。
4. **判定側の段取りの開示。**
   - ビルド出力は第66バッチ判定のものを reflink で流用し、ワークスペースのクレートだけを消して再ビルドした。古いパスの参照は0件であることを確かめた。
   - デスクトップは、外側の作業ツリーの workspace 誤認を避けるため、セッションの一時領域のクローンでビルドした（同じハッシュ）。
   - 判定の間、この機には他の負荷が高く、サービスの所要は 2003 秒だった（実装者は 1096 秒）。
