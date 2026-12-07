# 第66バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の `7dd9018cc0781dc6ccb229a7e1689c56748aa3ba`（第66バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 起点：第65バッチ判定記録 `a7642668705716d8a6331b74be0342a116609459`
- 指示書 `1f707931256b3c9b9c53e406c0d57136a9906a23`
- 実装 `3eb1ce50333327385a824c13e01544574818ee69`（Test post-render revision conflicts over stdio）
- 反映記録 `7dd9018cc0781dc6ccb229a7e1689c56748aa3ba`

判定の開始時（2026-12-07T06:16Z ごろ）、`git ls-remote` と fetch 後の `origin/main` はどちらも `7dd9018` だった。判定用のクローンは、このハッシュを取り出して追跡差分0件の状態から始めた。判定中に、`7dd9018` を親とする `fb61c95e95941edc77b6a442dedbb773c528ffbb`（Record batch 66 publication hash and verification time）が main に加わった。この変更は `WORKLOG.md` だけで（+3/−1）、`7dd9018` の push と三者一致を記録する文章である。製品コード、試験、指示書には差分が無いので、判定の対象と結果には影響しない。この判定記録は `fb61c95` の上にコミットする。

判定は [第66バッチ指示書](BATCH66_INSTRUCTIONS.md) の受け入れ条件と D-013 の物差しに照らして行った。D-013 の物差しは、仕様適合、往復保持、テストの実在と全件成功、書式・警告ゼロ、D-010 の綺麗さである。実装者の作業ツリーと `target/batch66/` の自己申告は根拠にせず、照合の相手として読むだけにとどめた。

結果の要約:

- **出荷バイナリの実 stdio 試験：** 新規試験 `finalize_rejects_an_external_edit_after_rendering_over_stdio` が実在し、判定側の全件実行の中で成功した。同じケースを判定側の release バイナリに直接4回当てると、4回とも `revision_conflict`、再承認待ちは revision 2、DB 正本0件・公開 PDF 0件だった。
- **負の対照：** 判定側でも、`match snap.ensure_current()` を `match Ok(())` に置き換える1行の変異を作った。変異版は差し替え後も旧原稿の revision 1 で確定し、DB 正本1件（`published=1`）・公開 PDF 1件（39,544 B）になった。試験はその成功応答の箇所で失敗した。この PDF の本文は旧題「開発チーム週次報告」で、新題は含まれていなかった。原稿の差し替えが描画の後に入ったことが、成果物から確かめられる。
- **同期の仕掛け：** FIFO と TZ によって、試験ハーネスと一時 DB の中だけで描画後に止める。本番ソースの差分はコメント2行だけで、試験専用のフックも環境変数も増えていない。
- **試験用時計の前提：** コメントは `crates/office-mcp/src/main.rs` に実在し、WORKLOG の記述と一致する。`now()` と期限比較は変わっていない。
- **テスト（判定側の実行）：** すべて全件成功で、失敗0・無視0だった。
  - 製品 release は254件。第65バッチの253件は名前ですべて残り、1件が加わった。
  - デスクトップは GUI 有効・無効とも6件。サービスは39件、共同編集は79件。HTTP スモークも成功した。
  - fmt の差分と Clippy の警告は、すべて0だった。

判定を変えない留意を末尾に4件挙げる。

## 判定の方法

- **作業環境：**
  - GitHub の main を `target/checker66/repo` に新しくクローンし、`7dd9018` を取り出して全試験を走らせた。
  - デスクトップは、このクローンから作った同じハッシュの2つ目のクローン（セッションの一時領域）でビルドした。
  - Cargo のビルド出力は、第65バッチ判定のものを reflink で複製して使った（`target/checker66/target-{product,desktop,dev}`）。依存は `--locked --offline` で、取得し直しは不要だった。
- **製品の全件試験の条件：** `RUST_TEST_THREADS=2`、一時領域は ZFS 上の `target/checker66/own-tmp`。この機の 1分 load average は判定中おおむね60〜145だった。
- **変異版：** 判定用クローンの `7dd9018` から別クローンを作り、WORKLOG と同じ Python の置換で1行だけ変えて release ビルドした（ビルド警告0件）。差分は `target/checker66/out/mutant-single-line.patch`。
  - 実装者は変異版を指示書コミット `1f70793` から作った。`1f70793` と `7dd9018` の製品ソースの差は、コメント2行と試験ファイルだけなので、同じ欠陥の再現として等価である。
- **自作プローブ：**
  - `target/checker66/work/negative_check.py`：製品の `finalize_stdio.py` の `changed_after_render` を指定のバイナリに当てる。応答、DB 正本の件数と `published`、公開 PDF の件数とサイズ、原稿が差し替わったか、PDF 本文の題名（`read_pdf.py` による抽出）を記録する。
  - `target/checker66/work/hold_probe.py`：同じケースで、原稿の rename の直前に30秒待たせる。待機中に別接続（読み取り専用）で、コミット済みの正本件数と公開 PDF 件数を数える。
- **バイナリの SHA-256：**
  - 出荷版 `office-mcp`（判定側の release ビルド）：`61be0fd573d08825060a1e6213a8cfa9263317d0a63d75527e35f9f4a093b267`
  - 出荷版 `office-inspect`：`4256357234a221e6ed2f946ac170dde1a67314cb0ec86ed59245f155b21f312d`
  - 変異版 `office-mcp`：`188cf452df7ebd74257c5d39937f12b3984de26b3669d330d783f1cfaa448963`

## 受け入れ条件ごとの確認

### 1. 差分の範囲と綺麗さ

`a764266..7dd9018` の変更は5ファイル（+253/−0）である。

| ファイル | 内容 |
|---|---|
| `docs/BATCH66_INSTRUCTIONS.md` | 指示書（+38） |
| `crates/office-mcp/src/main.rs` | `TEST_TIME` の定義に、コメント2行（+2） |
| `crates/office-mcp/tests/finalize_stdio.py` | `changed_after_render` ケースと `errno` の import（+55） |
| `crates/office-mcp/tests/stdio.rs` | 新規試験1本（+6） |
| `WORKLOG.md` | 第66バッチ節（+152） |

- `crates/office-mcp/src` の差分は、コメント2行の追加だけだった（`git diff a764266 7dd9018 -- crates/office-mcp/src` で確認）。
- `docs/DECISIONS.md` の差分は0。デスクトップ、共同編集実験、サービスにも変更は無い。
- 新規試験は `#[cfg(all(target_os = "linux", target_env = "gnu"))]` で、glibc の Linux に限られる（留意1）。

### 2. 出荷バイナリの実 stdio 試験（実測）

**仕組みの読み取り（`finalize_stdio.py` の `changed_after_render` と `workflow/finalize.rs` の `attempt`）：**

1. 承認者 A のサーバープロセスだけを、`TZ=<一時ディレクトリ>/zoneinfo` で起動する。起動した後で、そのパスに FIFO を作る。
2. 一時 DB に、`finalized_pdfs` の `AFTER INSERT` トリガーを置く。挿入された BLOB の先頭が `%PDF-` のときだけ、`datetime(0,'unixepoch','localtime')` を評価する。
3. `attempt` の中で `finalized_pdfs` に INSERT されるのは、`ws.render_archive` が PDF を返した後で、`store::save` とコミット直前の `snap.ensure_current()` より前である。トリガーの中で glibc が TZ ファイル（FIFO）を開いて読もうとするので、承認者プロセスは、描画を終えた後の未コミットの即時トランザクションの中で止まる。
4. 試験側は、FIFO の書き込み用 open が `O_NONBLOCK` で成功する（読み手が居る）まで、50 ms ごとに再試行する。成功したら、原稿を新版に原子的に rename する。そのあと1バイトを書いて閉じる。読み手が居なければ書き込みは失敗するので、承認者がまだ止まっていたことも確かめられる。
5. 承認者は再開し、`ensure_current` で原稿の差し替えを検出して `Ok(None)` を返す。トランザクションは破棄されてロールバックされる。次の試行では、描画の前の照合（承認ハッシュと現行ハッシュの不一致）で再承認待ちに戻り、`revision_conflict` を返す。

この順序なので、`ensure_current` を外すと1回目の試行がそのままコミットされる。試験は描画後の再検査を通っており、描画前の照合だけでは合格できない。読み手が来なければ（例：サーバーが先に localtime を使い、TZ を読み終えていた）、180秒の見張りで失敗する。黙って合格することは無い。

**判定側の実測（出荷版、ZFS 上の一時領域）：**

| 実行 | 経過 | 承認応答 | 再承認待ち | DB 正本 | 公開 PDF | 原稿の差し替え |
|---|---:|---|---|---:|---:|---|
| `negative_check.py` 1回目 | 8.600 s | `revision_conflict` | revision 2 | 0 | 0 | 済み |
| 同 2回目 | 7.830 s | 同上 | revision 2 | 0 | 0 | 済み |
| 同 3回目 | 9.754 s | 同上 | revision 2 | 0 | 0 | 済み |
| `finalize_stdio.py changed_after_render`（WORKLOG の手順） | — | 同上 | revision 2 | 0 | 0 | — |
| `cargo test --release` 全件の中の新規試験 | — | 成功 | — | — | — | — |

標準出力は、どれも `post-render edit: revision_conflict revision 2 DB=0 PDF=0` だった。試験は、エラーに載ったハッシュと再承認対象のハッシュが一致し、旧ハッシュと異なることも検査している。

**30秒の保持（`hold_probe.py`、開始時の load average 57）：**
- 承認者が描画後に止まっている間、原稿の rename の前に30.053秒待たせた。
- 待機中に別接続で数えた結果は、コミット済みの正本0件・公開 PDF 0件で、原稿は旧版のままだった。
- 待機の後で差し替えると、`revision_conflict`（revision 2）・DB 0・PDF 0になった。
- 競合を差し込める時間の幅は FIFO で止めている間ずっと続き、実時間の短い窓には依存していない。WORKLOG が書く20秒の保持の結果とも合っている。

### 3. 負の対照（実測）

変異版（`match snap.ensure_current()` → `match Ok(())`、1行）の結果：

| 実行 | 経過 | 承認応答 | DB 正本 | 公開 PDF | PDF 本文の題名 | 終了コード |
|---|---:|---|---:|---:|---|---:|
| `negative_check.py` | 13.399 s | `completed` / `outcome: finalized`、revision 1 | 1（`published=1`） | 1（39,544 B） | 旧題のみ（新題なし） | 1 |
| WORKLOG の負の対照スクリプトをそのまま実行 | — | `'outcome': 'finalized'` を検出 | 1 | 1（39,544 B） | — | 非0（期待どおり） |

試験は、`workflow_approve` が `revision_conflict` ではなく成功を返した箇所の `AssertionError` で失敗した。実装者の申告（DB=1・PDF=1・39,544 B・試験失敗）と一致する。

**変異が他の検査を弱めていないこと：**
- `ensure_current`（`crates/office-core/src/snapshot.rs:436`）は、原稿ファイルを読んでスナップショットのバイト列と比べるだけの関数で、副作用が無い。外しても、ほかの状態変化は起きない。
- 置き換えたのは `finalize.rs` の1か所の呼び出しだけである。次のものは元のままで、変異版のビルド警告も0件だった。
  - 描画前の照合（`approved_hash`・revision の比較）
  - 期限判定（`deadline <= now()`）
  - コミットと公開
  - `composite.rs`・`workflow/mod.rs` の `ensure_current` 呼び出し（4か所）
- 変異は判定側の一時クローンにだけあり、製品コードには残っていない（判定対象の `finalize.rs:353` は `match snap.ensure_current() {`）。

### 4. 同期の仕掛けが試験側に閉じていること

- FIFO、`TZ`、トリガーは、すべて `finalize_stdio.py` の中で、試験の一時ディレクトリと一時 DB に対して作られる。`TZ` は `patch.dict(os.environ)` で、承認者のプロセスを起動するときだけ与える。
- 本番コードの差分はコメント2行だけで、新しい環境変数の読み取りも、フックも、`cfg` 分岐も無い。既存の `#[cfg(test)] after_render` は第65バッチからのもので、本番ビルドには含まれない。
- 製品のソース（`office-mcp`・`office-core`・`office-pdf`）には、`chrono::Local` も `localtime` も使われていない（`git grep` で確認）。TZ が評価されるのは、試験が置いたトリガーの中だけである。

### 5. 試験用時計の前提

`crates/office-mcp/src/main.rs:12-13`：

```rust
    // Deadline tests set the clock on the thread that runs the operation.
    // Moving it to another thread uses real time and makes those tests fail.
```

WORKLOG の「試験用時計のスレッド前提」節の内容（設定したスレッドで処理を直接実行する。別スレッドに移ると実時間が使われ、期限試験が失敗して気づける）と一致する。`now()` の本体（`cfg(test)` のときだけ `TEST_TIME` を見て、それ以外は `SystemTime::now().into()`）と、期限比較のコードは変わっていない。

### 6. テストの実在と全件成功、書式・警告

| 対象 | 実行 | 結果 |
|---|---|---|
| 製品 fmt | `cargo fmt --all --check` | 出力0バイト |
| 製品 Clippy | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 警告0 |
| 製品 release 全件 | `RUST_TEST_THREADS=2 cargo test --release --locked --offline --workspace --no-fail-fast`（fmt・Clippy を含め 06:27:21Z〜07:34:05Z） | **254件成功・失敗0・無視0** |
| 試験名の照合 | `--list` の254件と、第65バッチ判定時の253件を末尾の名前で比較 | 欠落0、追加1件（`finalize_rejects_an_external_edit_after_rendering_over_stdio`） |
| デスクトップ fmt | `--manifest-path crates/office-desktop/Cargo.toml` | 出力0バイト |
| デスクトップ Clippy | GUI 無効・有効 | 警告0・0 |
| デスクトップ試験 | GUI 無効・有効（06:29:07Z〜06:45:57Z） | 6件・6件成功 |
| 共同編集実験 | fmt・Clippy・test（〜07:47:03Z） | 0バイト・警告0・79件成功 |
| サービス回帰 | 判定側の `office-mcp`・`office-inspect`、07:36:29Z〜08:05:33Z | `Ran 39 tests in 1658.018s`、`OK` |
| HTTP スモーク | `crates/office-web/tests/smoke.py` | 成功（終了0） |

実装者の申告（製品254、デスクトップ6＋6、サービス39、共同編集79、fmt・Clippy 0）とすべて一致した。

### 7. WORKLOG との照合と再現性

- WORKLOG の第66バッチ節の記述は、判定側の実測と一致した。
  - 新規試験の名前と仕組み
  - 本番ソースの差分がコメント2行だけであること
  - 出荷版の結果（`revision_conflict`、再承認は revision 2、DB 0・PDF 0）
  - 変異の内容（1行置換）と、変異版の結果（`completed`/`finalized`、revision 1、DB 1・PDF 1、39,544 B、試験失敗）
  - 回帰の件数
- 経過時間は負荷が違うので一致しない。WORKLOG は ZFS で出荷版17.0秒・変異版19.9秒、判定側は7.8〜9.8秒・13.4秒だった。
- 「再測定」節の手順は、Cargo・Poppler・WebKitGTK の場所、ビルド出力先、一時領域を判定側の環境に置き換えて、そのまま再現できた。再現したのは、`finalize_stdio.py changed_after_render`、負の対照のスクリプト（`rg` による確認を含む）、全件の試験、fmt、Clippy、デスクトップ、共同編集、サービスである。
- WORKLOG は、サービスの先行実行中に共通の出力先の `office-mcp` が差し替わった経緯と、固定コピーで再測定したことを開示している。判定側は、自分でビルドしたバイナリだけを使った。

## 指摘（留意、判定を変えないもの）

1. **新規試験は glibc の Linux でしか走らず、実装の細部に依存している。**
   - `cfg(all(target_os = "linux", target_env = "gnu"))` で限定しているため、ほかの環境では製品の試験総数は253件になる。CI は `ubuntu-latest` なので、この試験は回る。
   - 同期は次の3点に依存している。
     - glibc が TZ ファイルを最初のローカル時刻変換のときに遅れて開く
     - SQLite の `localtime` がその変換を呼ぶ
     - サーバーがそれより前にローカル時刻を使わない
   - どれかが崩れると、試験は180秒の見張りで失敗する。黙って合格することは無いが、偽の失敗の原因を探すときの手がかりとして、試験のコメントに3点の前提があると親切である。現状のコメントは、1点目と3点目を短く述べている。
2. **判定中に main が `fb61c95` へ進んだ。** WORKLOG だけの追記（push の記録）で、判定対象の内容は変わらない。依頼文が判定時点の HEAD とした `7dd9018` は、判定開始時には三者一致していた。
3. **変異版の作成元が違う。** 実装者は `1f70793`、判定側は `7dd9018` から作った。製品ソースの差はコメント2行なので、同じ欠陥の再現として扱った。
4. **判定側の段取りの開示。**
   - 製品の全件、デスクトップ、変異版のビルド、サービス回帰、プローブを、高負荷の機（load average 60〜145）で一部並行させた。
   - 変異版の release ビルドは、出力先を新しくしたので47分かかった。
   - 出荷版のプローブとサービス回帰には、製品の全件試験（`cargo test --release --workspace`）で作られた `target-product/release/office-mcp` のコピーを使った。

## 判定側の成果物（Git管理外）

`target/checker66/` に次のものを置いた。

- `repo/`：判定用のクローン
- `work/`：実行スクリプト（`env.sh`、`product.sh`、`desktop.sh`、`desktop-env.sh`、`regress.sh`）、`negative_check.py`、`hold_probe.py`
- `bin-new/`・`bin-mut/`：出荷版・変異版のバイナリのコピー
- `out/mutant-single-line.patch`：変異の差分
- `out/names66.txt`：試験名の一覧
- `out/logs/`：各実行のログ、終了コード、開始・終了時刻、`bin-new.sha256`、`bin-mut.sha256`、`shipped-race-{1,2,3}.log`、`mutant-race.log`、`worklog-negative.log`、`hold-probe.log`、`mutant-build.log`

デスクトップの2つ目のクローンと変異版のソース・ビルド出力は、セッションの一時領域に置いた。
