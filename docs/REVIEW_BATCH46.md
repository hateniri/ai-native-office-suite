# 第46バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-03）

ただし、サービス回帰の「各回全件成功」は、実装者・判定とも1回目では満たせなかった。高負荷のときに既存の時間依存試験がエラーになり、同じ条件で単独に再実行して両方式とも39件成功している。第38バッチ判定と同じ扱いで、判定は変えない。経緯と根拠は留意1・2に記す。

## 対象と検証環境

- 起点は第45バッチの判定記録 `f944310`。対象は次の3コミット。
  - 指示書 `08f2c7d`
  - 結果文書の追記と自己検証 `43d4b96`
  - push 記録 `fcdb3a4`（HEAD）
- 本バッチの中身は、結果文書への1段落の追記と、新しい複製・新しいビルド先・新規 venv での直列の再検証である。
  - 追記は、名前付き `connect` が unfinished／resumed に分かれた実例と、その数え方を述べる。
  - あわせて、高負荷時の締切試験を引き継ぐことを述べる。
- 検証の作法は第45バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker46/src` に複製し、`fcdb3a4` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書の `## 再実行` の sh ブロック（745〜915行）を切り出して `doc-script.sh` とした。
    - SHA-256 は `217f80eedcc683b938ea3847dc197ec6d73d5c529e37dabd5351356ba1429124`。
    - 第45バッチ判定の切り出しと全バイト一致し、実装者の `target/batch46/documented.sh` とも一致した。`bash -n` で構文エラーはなかった。
    - 無改変のまま、`REPEAT_DOC_REPLAY=1`、即時 EOF 観測は既定オフで実行した。
  - 手順の検証ディレクトリは `target/checker46/src/target/batch40-check.f4f9QXES`。
    - ビルド先はその下の `target`（`CARGO_TARGET_DIR`）。
    - 起点製品はその下の `baseline-target`。手順に固定された `ccbfad0` から展開したもの。
- 独立性：
  - Cargo ホームは `target/checker46/cargo`。自分の第45バッチ判定用 Cargo ホームを複写したもので、実装者のものは使っていない。
  - 一時領域は手順が作る `product-tmp`・`service-tmp`、再実行用の `service-retry1/service-tmp`、判定用の `venv-tmp`・`own-tmp`。すべて /tank の zfs 上にある。
  - サービス用 venv は、結果文書の文言どおりに複製の `target/batch18/venv` へ新規に作った。`TMPDIR=target/checker46/venv-tmp` とし、wheel は `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels` を絶対パスで指定した。
  - 実装者の `target/batch46/` は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0。SQLite CLI 3.46.1。CPython 3.14.4（`/usr/bin/python3`）。
- 重い工程は初回から直列だった。
  - venv の作成は手順の開始前、独自比較は全工程の終了後に行った。いずれも軽い工程。
  - 手順の `timeline` は18組で、各 START は直前の END の後にあった（重複0件）。
    - 掲載手順は 22:29:55 UTC（12-02）から 00:31:23 UTC（12-03）まで。
    - 17工程は終了コード0。
    - 18工程目の `service-plain` は終了コード1（留意1）。手順は `set -e` のため、ここで止まった。`service-bpf` と末尾の集計は実行されていない。
  - その後、手順の 149〜160行と同じサービス区間を `svc-retry.sh` で単独に再実行した。
    - 対象は同じ製品・同じ venv で、`TMPDIR` だけを新しい `service-retry1/service-tmp` にした。
    - seccomp 無効 → 有効の順に、00:32:09–01:02:08 UTC。
    - 記録は `service-retry1/timeline`。2組で重複0件、両方とも終了コード0。
- 本判定の開始は 22:28:15 UTC（12-02）。実行中は、他の作業の `rustc`・`codex`・`java` などが動く共有マシンで、負荷は高かった。各工程の開始時の1分 load average は 3.82〜23.39。

参照：[バッチ指示書](BATCH46_INSTRUCTIONS.md)・[サービス回帰の両方式計測](PLUGIN_AUDIT_SPELLING.md#サービス回帰の両方式計測)・[第45バッチ判定](REVIEW_BATCH45.md)・[第38バッチ判定](REVIEW_BATCH38.md#指摘留意判定を変えないもの)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `f944310..fcdb3a4` は3コミット・3ファイルで、追加169行・削除0行。<br>`08f2c7d` は `docs/BATCH46_INSTRUCTIONS.md` だけ（27行）。<br>`43d4b96` は `docs/PLUGIN_AUDIT_SPELLING.md`（1段落・2行追加）と `WORKLOG.md`（136行）。<br>`fcdb3a4` は `WORKLOG.md` だけ（4行）。<br>`crates/`（試験を含む）、`services/`、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>削除行は0で、過去の記録は書き換えられていない。手順の sh ブロックも不変。`git diff --check` は空。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先が事前に存在しないこと（`absent …/batch40-check.f4f9QXES/target`、22:29:54 UTC）が記録された。<br>`cargo build --locked --workspace` は 22:29:55 UTC 開始（開始時 load average 12.56）、477.18秒、終了コード0。<br>`Compiling` は177行。<br>起点製品も `baseline-target` に新規ビルドした（255.41秒、終了コード0、`Compiling` 176行）。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0（203.64秒）で、`warning`／`error` 行は0。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1` で実行した。<br>seccomp あり（22:41:22 UTC 開始、開始時 load average 21.13、3,108.11秒、終了コード0）：**220件成功**・失敗0・無視0。<br>seccomp なし（23:33:11 UTC 開始、開始時 23.39、1,904.78秒、終了コード0）：**220件成功**・失敗0・無視0。<br>どちらも高負荷のもとで、1回目で全件成功した。件数は18個の `test result` 行の合計。<br>続く監査関連の単独実行（`plugin_row_audit_`）は **23件成功**した（177.68秒）。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。<br>名前なし行は方式ごとに別に数えた。<br>・seccomp あり：1行（1,088行中の445行目 `588513 ???( <detached ...>`）。同じ PID の行はほかになく、名前付きの呼び出しではない。<br>・seccomp なし：0行（835行）。<br>監査関連の単独実行、固定出力、起点比較3回、全工程後の独自比較3回も、`connect`・`bind`・名前なし行は0。 |
| 文書再実行の工程別通信 | 手順どおりの2組を、工程ごとのトレースで数えた。`replay/` は 00:13:04–00:15:22 UTC、`replay-check/` は 00:15:23–00:18:23 UTC。<br>数値判定 `flags.trace`：両組とも0回。<br>登録簿13個の作成 `registries.trace`：両組とも0回。<br>掲載 SQL 18本 `sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛てで `-1 ENOENT`。2組の合計は **72回**。<br>`bind`・名前なし行・IP 宛ての接続は両組・全工程で0で、外部接続は **0回**。<br>各 `sql.trace` で、接続元 PID は18個で各2回。`CLD_EXITED` の子 PID 18個と集合として一致した。 |
| 文書再実行の出力 | 両組の出力ファイルのうち、実行ごとに生成される状態ファイル（`.office-actors.json`・`.office-plugin-registry.sqlite3`）を除く84個を比べた。検証ディレクトリのパスを正規化して SHA-256 で比較し、次の3つですべて一致した。<br>・自分の今回（`f4f9QXES`）<br>・実装者の今回（`7IhmJI3f`）<br>・第45バッチ判定（`HFRBbhiU`） |
| 新規 venv | `TMPDIR=target/checker46/venv-tmp` で `/usr/bin/python3 -m venv src/target/batch18/venv` を実行し、終了コード0。<br>`pip install --no-index --find-links /tank/…/target/batch18/wheels` で導入し、終了コード0。複製内に wheel は存在しなかった。<br>`pip check` は「No broken requirements found.」で終了コード0。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致した。<br>トレース（`connect`／`bind`／名前なし）：<br>・作成は 0／1／1。名前なし行はスレッド終了時の `???() = ?` で、名前付きの呼び出しではない。<br>・導入は 0／1／0。`bind` はいずれも `::1`。 |
| サービス回帰 | 実施時期：手順の全工程（製品・監査・起点比較・文書2組）の終了後。<br>Python の選択先：全回とも `check_tmpdir` の出力で確認した。<br>・`sys.executable` は、複製に新規作成した `target/checker46/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は各回の `service-tmp`（/tank の zfs）。<br>**手順内の1回目**：seccomp なし（00:18:25 UTC 開始、開始時 load average 11.17）は Ran 39、**エラー1**（`FAILED (errors=1)`）。unittest 736.085秒、strace 込み 777.77秒、終了コード1。seccomp ありは未実行。<br>**単独の再実行**（`service-retry1`）：<br>・seccomp なし（00:32:09 UTC 開始、開始時 9.93）：**Ran 39 tests、OK**。unittest 891.166秒、strace 込み 894.66秒、終了コード0。<br>・seccomp あり（00:47:05 UTC 開始、開始時 11.70）：**Ran 39 tests、OK**。unittest 899.538秒、strace 込み 902.97秒、終了コード0。<br>成功した2回は、どちらも test_composite 15、test_recovery 6、test_workflow 18 で、失敗・エラー・スキップは0。 |
| 通信（サービス） | 成功した2回は同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回。<br>名前なし行（方式別）：seccomp なし0行、seccomp あり1行（23行目 `1361073 ???( <unfinished ...>`。24行目で同じ PID が `SIGKILL` により終了）。<br>seccomp ありでは、`connect` が分かれた例が今回も出た（88・89行目の開始行 → 90・91行目の `<... connect resumed>` で `-1 EINPROGRESS`）。これは開始行で1回ずつ数えている。<br>エラーになった1回目（seccomp なし）は、試験が途中で終わったため `connect` 28回（`127.0.0.1` 20、nscd 8）、`bind` 22回、名前なし0行。<br>どの回も、それ以外の宛先は0行で、外部接続は **0回**。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>全工程後に、最終製品の `office-inspect` が出す `content_hash` を直接読んでも一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は **34件**。最終・起点とも、手順と独自比較の両方で確認した。レジストリ全60項目のうち `x_implemented` が真のものも34件だった。<br>`--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。<br>複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0だった。<br>全工程の後に、独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じる同期実装）で同じ2バイナリを3回比較した。3回とも `equal=True` で、6応答 **33,478 B** が全バイト一致し、SHA-256 も同じだった。トレースの `connect`・`bind`・名前なし行は0。 |
| GitHub 反映 | 判定開始時（22:28 UTC）と全工程の終了後（01:03 UTC 頃）のどちらでも、次の3つが `fcdb3a40b44b8b32108738697277306e42197527` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点ともクリーンだった（本ファイル作成前）。 |

## 本バッチの中身

### 仕様適合（作業内容1・2）

追記は「サービス回帰の両方式計測」の節（711行の見出し）の末尾の724〜725行で、`## 再実行`（726行）の直前にある。

- **作業内容1 (a)**：第45バッチ実装者の seccomp 無効時の `service-plain.trace` の例を、次のとおり記述している。
  - 85行目（PID 2962853、fd 4）と86行目（PID 2962852、fd 7）が `127.0.0.1:36377` 宛ての `<unfinished ...>` で始まる。
  - 87・88行目の `<... connect resumed>` で `-1 EINPROGRESS` を返す。
  - 開始行で1回と数え、同じ PID の再開行から戻り値を読む。
- **作業内容1 (b)**：名前なし行とは別に数えること、`connect` 30回・`EINPROGRESS` 22回の集計が正しいことを書いている。
- **作業内容1 (c)**：第45バッチ判定のトレースも同じ85〜88行の形（PID 3395276・3395275、ポート 44717）だと書いている。
- **作業内容2**：第45バッチ判定留意2（load average 2.04〜3.35）を引き継ぎ、高負荷時の締切試験は後続の確認事項としている。高負荷時の確認が取れたとは書いていない。リンク先 `REVIEW_BATCH45.md#指摘留意判定を変えないもの` は実在する見出しを指す。
- 追記として書かれ、既存の段落は書き換えられていない。手順の sh ブロックは不変（SHA-256 一致）。

### 実例の記述と保存トレースの照合

第45バッチのサービス回帰の保存トレース4本を、行番号まで読んで確かめた。

| 保存トレース | seccomp | 分かれた `connect` | 名前付き `connect` | `EINPROGRESS`（再開行を含む） | 名前付き `bind` | 名前なし行 |
|---|---|---:|---:|---:|---:|---:|
| 第45バッチ実装者 `service-plain.trace` | 無効 | 2（85→87、86→88） | 30 | 22 | 22 | 0 |
| 第45バッチ実装者 `service-bpf.trace` | 有効 | 0 | 30 | 22 | 22 | 0 |
| 第45バッチ判定 `HFRBbhiU/service-plain.trace` | 無効 | 2（85→87、86→88） | 30 | 22 | 22 | 0 |
| 第45バッチ判定 `HFRBbhiU/service-bpf.trace` | 有効 | 0 | 30 | 22 | 22 | 0 |

- PID・fd・ポートは、追記のとおりだった。
  - 実装者のトレース：PID 2962853・fd 4 と PID 2962852・fd 7、`127.0.0.1:36377`。
  - 判定のトレース：PID 3395276・3395275、ポート 44717。
- 開始行だけで `EINPROGRESS` を数えると20回になる。再開行の2回を加えると22回で、追記の説明どおりである。
- 第46バッチでも同じ形が出ており、開始行で1回と数える規則と矛盾しない。
  - 実装者の今回：WORKLOG のとおり分割0。
  - 本判定の seccomp ありの再実行：88・89行目 → 90・91行目。

### 実装者の自己検証の読み取り

実装者の保存ログ（`target/batch46/src/target/batch40-check.7IhmJI3f` と `target/batch46/` の駆動スクリプト・終了コード）を読み、WORKLOG の数値と突き合わせた。すべて一致した。

- **ビルド**：事前不在 18:55:44.047 UTC、386.27秒、`Compiling` 177行。fmt 0 B、Clippy の警告0。
- **製品**：seccomp あり 220／0／0（1,441.65秒）、なし 220／0／0（3,094.92秒）。監査関連23件成功。
  - 名前なし行は各1行。あり：704行目、PID 3656193、708行目で `SIGKILL`。なし：658行目、PID 3866922、661行目で `SIGKILL`。
- **サービス**：4回の結果は WORKLOG の記述どおりだった。
  - seccomp なし：39件 OK。
  - seccomp あり初回：37件成功・エラー2、`exit` は1。
  - 再実行1回目：38件成功・エラー1、`retry1.exit` は1。
  - 再実行2回目：39件 OK、`retry2.exit` は0。
  - 各回とも `connect` 30（`127.0.0.1` 22 の `EINPROGRESS`、nscd 8）・`bind` 22・名前なし0・分割0。
  - `sys.executable` は実装者の複製の新規 venv。
- **固定・比較**：`fixed` と指定起点 `origin46-fixed` の3ハッシュが一致した。比較6本はすべて 33,478 B・同じ SHA-256 だった。
- **工程**：`timeline` は START／END 58行（29回）で、重複0件。WORKLOG の負荷標本（最大 26.57、`chrome-headless`・`untwine` が稼働）とも一致する。
- WORKLOG はエラーの試験名・例外・開始時負荷を省かずに書いている。「この標本から負荷と各エラーの因果関係は確定できない」とし、高負荷時の確認が取れたとは書いていない。保存したログは試行別に残っている。

## 指摘・留意（判定を変えないもの）

1. **サービス回帰の「各回全件成功」は、1回目では実装者・判定とも満たせなかった。** 両者とも、同じ条件での単独の再実行で両方式39件成功に至った。
   - **実装者**：seccomp ありの初回（開始時 load average 19.96）は、次の2件がエラーになった。再実行1回目（24.01）は別の1件がエラー、再実行2回目（12.61）で39件成功した。
     - `test_restart_after_product_commits_and_key_replays`：`TimeoutError`。子プロセスが40秒以内に停止地点へ届かなかった。
     - `test_signing_deadline_and_late_agreement`：`TypeError`。`pending` が `None` だった。
     - 再実行1回目でエラーになった1件：`test_finalization_deadline_records_the_parent_stage`（`RuntimeError: Child exited (1)`、子の中で同じ `TypeError`）。
   - **判定**：手順内の seccomp なし（開始時 11.17）で、`test_recovery.RecoveryTests.test_loopback_kill_restart_approve_and_reject` がエラーになった。
     - 原因は、2利用者の同時承認（片方が最終化して PDF を作る）で、`process_support.http` の25秒の読み取り期限が切れたこと（`TimeoutError: timed out`）。
     - その時点では、他の作業の `rustc` 3本がそれぞれ1コアをほぼ使い切っていた（`service-plain.load`）。
     - 同じ製品・venv での単独再実行では、なし（9.93）・あり（11.70）とも39件成功した。
   - **製品の欠陥ではないと判断した根拠**：
     - いずれも既存の時間依存試験で、本バッチの製品・試験コードの差分は0行。
     - `pending` が `None` になる経路はコードで確かめた。期限を過ぎると `graph.py` の `stop_if_due` が `expired` にし、`state.py` が終了時に `pending=None` を設定する。複合の状態取得（`service.py` の `status()`）も期限切れを処理する。試験の準備中に期限（サービス12〜18秒）が来れば、試験側の `p["step_id"]` 参照で `TypeError` になる。
     - 第38バッチ判定（製品の2秒締切が高負荷時に1回目で失敗し、単独再実行で成功）と同じ類型・同じ扱いである。
   - D-013 の「厳しめ」に照らしても、記録の誠実さ・ログの保存・外部接続0回・最終的な全件成功がそろっているため、判定は変えない。
   - ただし、受け入れ条件の文言「各回全件成功」と、再実行で満たす運用との関係は明文化されていない。後続の指示書で、高負荷時の扱いを決めることを勧める。次のどれかが考えられる。
     - 再実行を何回まで認め、何を記録するか。
     - 開始時の負荷の上限を条件にするか。
     - 試験の期限を見直すか。
2. **高負荷時の締切・応答期限試験は、今回は「高負荷で実際に失敗し得る」ことが観測された。** 第26バッチ留意2・第38バッチ判定留意1・第45バッチ判定留意2を引き継ぐ。
   - 実装者と判定を合わせると、load average 11〜24 で4件のエラーを観測した。種類は4件とも異なる：子の到達待ち40秒、署名期限、親期限、HTTP 読み取り25秒。
   - load average 10〜13 程度では、全件成功も両者で観測した。
   - 高負荷時に確実に通ることは確認できていない。この点は後続の確認事項のままである。
   - 判定が観測した `test_loopback_kill_restart_approve_and_reject` の25秒 HTTP 期限は、これまでの留意で名指しされていなかった。同じ類型の追加例として記録する。
3. **手順の `set -e` により、サービスの1方式が失敗すると後続の方式と末尾の集計が実行されない。** 判定の手順実行では `service-bpf` が未実行で終わった。
   - 本判定では、手順の該当区間と同じ内容の `svc-retry.sh` で両方式を改めて実行した。この駆動部だけは、1方式が失敗しても次の方式を実行する。集計には自分の `awk` を使った。
   - 結果文書の手順そのものの不具合ではない。ただし、再実行の手順と記録方法は実装者・判定とも手作りになっている。留意1の明文化とあわせて整えることを勧める。
4. **名前なし行は、今回も seccomp の有無を問わず出た。** どれも名前付きの呼び出しではなく、集計の規則どおり別に数えた。
   - 実装者：製品の両方式で各1行。
   - 判定：製品の seccomp ありで1行（`<detached ...>`）、サービスの seccomp ありで1行（`SIGKILL` で終了）、venv 作成で1行。
5. **変異試験・独自プローブは行っていない。** 本バッチは製品コード・試験コードの変更が0行のため。判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker46/` にある。

- `doc-script.sh`：結果文書から切り出した掲載手順。第45バッチ判定の切り出しと全バイト一致する。
- `run-doc.sh`：掲載手順を Cargo ホームと `REPEAT_DOC_REPLAY=1` を指定して起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=1`、`service-plain` のエラーによる）。
- `svc-retry.sh`：手順のサービス区間（149〜160行）と同じ内容を、新しい `service-tmp` で両方式実行する駆動部。
  - 記録は `svc-retry1.out` と、検証ディレクトリ下の `service-retry1/`（`timeline`、各方式の `.time`・`.load`・`.trace`・ログ、`exit` は `rc=0`）。
- `replay-hash.sh`：文書再実行の出力を、パスを正規化して SHA-256 の一覧にするスクリプト。
- `src/`：`fcdb3a4` の複製。
  - `src/target/batch40-check.f4f9QXES/` が手順の検証ディレクトリ。1回目のサービスのエラーのログ・トレースも、そのまま残してある。
  - `src/target/batch18/venv` が新規作成した venv。
- `venv.log`・`venv-create.trace`・`venv-install.trace`：venv の作成と固定依存の導入の記録。
- `own-compare1..3.log`・`own-compare1..3.trace`：全工程後の `compare39.py` による独自比較の結果とトレース。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・クリーン確認と開始時刻。
