# 第57バッチ 独立判定（D-013チェッカー）

## 判定

**NG**

対象HEAD `642310f5348b19bd94c2a3fe3133a581f5783d24` を判定した。この範囲には、指示書 `fd90cf5b298e38962aa1c02b15deb4c83f58922e`、実装 `d3c7fd9a98e585c400c4081dd0fcc608fcc2763e`、反映記録 `642310f` が含まれる。起点は第56バッチ判定記録 `49398153b98b9a17375bf8c7d0774a57afcafd46`。

判定は [第57バッチ指示書](BATCH57_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で、掲載手順を無改変のまま初回から直列に実行した（1回だけの試行で中断なし）。結果は次のとおりで、受け入れ条件のうちサービス回帰の1項目を満たさなかった。

- **満たさなかった条件：** 「サービスは両方式各39件成功・失敗／エラー／スキップ0」。seccomp無効方式は、初回と、掲載手順が許す最大2回の再実行のすべてで失敗した（35／35／35件成功）。seccomp有効方式は、初回が38件成功で失敗し、再実行1回目で39件成功した。
- **駆動の結果：** 駆動本体は終了コード1で終わった。
- **そのほかの条件：** すべて満たした。ビルド、fmt、Clippy、製品回帰220件×2、監査プローブ23件、レジストリ、固定3原稿、両起点との実stdio比較、文書再実行2組、venvとwheel、pip試験、外部接続0回である。

実装者の文書変更そのもの（結果文書とWORKLOGへの追記）には誤りを見つけていない。実装者の記録を自作の集計で数え直した値も、すべて一致した。NGの理由は、判定側の実測で受け入れ条件が成立しなかったことにある。失敗はいずれも、第56バッチ判定の留意3と今回の指示書の留意4で「後続確認事項」とされてきた、高負荷時の期限の余裕に当たる（詳細は[指摘](#指摘ngの理由)）。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker57/` に置いた（依頼は `target/checker57/INSTRUCTION.md`）。
  - 開始時（2026-12-05 06:19:09 UTC）に、作業リポジトリのHEAD・`origin/main`・`ls-remote` が `642310f…` で一致し、porcelainは0行だった（`out/01-start.txt`）。
  - 複製は `src` で、`git clone --no-local` で作った。HEADを `642310f` に固定し（06:20:01 UTC）、ツリーは `e300dece…`。`git diff`・`git diff --cached` は差分0、未追跡ファイルを含めてporcelainは0行で、`target` はなかった（`out/02-clone.txt`）。
  - 実行後（10:45:03 UTC）もHEADは同じで、porcelainは0行だった（`out/19-end.txt`）。
- **一時領域：**
  - セッションの環境変数 `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` は、起動時からそれぞれ `target/checker57/{cargo,claude-tmp,own-tmp}` を指していた。3パスとも `realpath -e` で実在し、`df -PT` で `/tank`（zfs）上にあった。`temp-filesystems.txt` の3パスと一致し、全コマンドがこの設定で動いた。
  - 同じシェルで `command -v cargo rustc rustfmt cargo-clippy` を実行し、4件とも `/tank/apps/tools/cargo/bin/` に解決した。版は `out/toolchain-check.txt` と同じだった。
  - この3パス以外の一時領域には、参照・一覧・存在確認を含めて触れていない。
  - **申告：** 手順の雛形を得るため、判定の冒頭で前回の作業場所 `target/checker56/` の直下を1回一覧し、そこのスクリプトと `tools/` を読んで複写した。この一覧には、前回の一時領域3つ（`cargo`・`claude-tmp`・`own-tmp`）の名前が含まれる。3つの中は開いていない。
  - 留意3の引用を確かめるため、前回判定と第56バッチ実装側の生トレース5本だけを、パスを指定して読んだ（ディレクトリの走査はしていない）。
- **掲載スクリプト：**
  - `docs/PLUGIN_AUDIT_SPELLING.md` の753–923行、933–1042行、1082–1105行、1111–1138行を抜き出した（`doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`）。4本とも、第56バッチ判定の抜き出しとSHA-256が一致した。
  - HEADの結果文書（162,003バイト）は、指定起点の156,032バイトを先頭にそのまま含んでいる。コードフェンスは48行で変わらず、新節にはフェンスがない。
- **駆動：**
  - `run-doc.sh` は第56バッチ判定と同じ構成である。3変数を設定し、関係変数を外したうえで、`launch48.sh` を複製のルートで起動する。PID・PGID・SID、TERM・HUPのトラップ、開始・終了時の `df`、終了コード、終了時のPGIDのプロセス表を記録する。
  - PATHはセッションのものをそのまま使った。第56バッチの1回目に起きた問題は再発していない。
  - fmtの5点は `BASH_ENV=fmt-observe57.sh` で観測し、実行ディレクトリの外の `fmt-observation/boundaries.tsv` に書いた。
  - **起動前の確認（`out/hooktest/`）：** 掲載の `record` を使った模擬駆動を試し、次を確かめた。
    - 5点が記録された。
    - `timeline` はSTART／END行だけだった。
    - 模擬駆動のSHA-256は実行前後で変わらなかった。
    - 名前の違う別のスクリプトでは、フックは何も書かなかった。
  - **生成物：** `plugin-audit.5t1B7VOS`（`before=0`、完了後のコピー数1）のSHA-256は `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98`。実装者の `assembled.sh`・`plugin-audit.xX3RiudE` と一致した。
- **実装者の作業場所：** `target/batch57/` は読むだけにとどめた。ビルド成果、venv、Cargoホームは使っていない。

### 起動と終了の記録

| 項目 | 記録 |
|---|---|
| 呼び出し側 | Claude CodeのBashツールの背景実行で `setsid -w bash run-doc.sh` を起動した（06:20:38.619 UTC）。即時戻り値はタスクID `bkeou0q8g` だけで、終了コードはない。 |
| 駆動本体 | PID・PGID・SID 2137507、PPID 2137506、06:20:38.814 UTC に開始。 |
| 本体の終了コード | `run-doc.exit` は `rc=1`（10:30:00.565 UTC）。`setsid -w` の戻り値も1（10:30:00.735 UTC）。原因はサービス回帰の `service_status=1`（下記）。 |
| TERM・HUPの受信 | なし。`run-doc.log` に `SIGNAL` 行は0。 |
| 容量・書き込みエラー | なし。開始時・終了時とも `/tank` の使用率は6%、inodeは1%。`run-doc.log` と全工程ログに、容量・クォータ・I/O・書き込みエラーの行は0。 |
| 子プロセスの残存 | なし。終了時の `run-doc.exit` に載っているのは、ラッパー自身と、記録用の `ps`・`awk` だけだった。10:32:01 UTC と 10:45:03 UTC の再確認でも、PGID 2137507 のプロセスは0件。 |

- 工程は25組で、すべて開始・終了の対がある。時刻順に並び、重なりはない。
  - 内訳は、掲載の22工程と、サービスの再実行3工程（無効方式2回・有効方式1回）。
  - 非0終了は、サービスの無効1・有効1・無効2・無効3の4工程。
- 指定起点との比較（`o57.sh`、10:31:21〜10:44:10 UTC）と pip の試験（`pipneg.sh`、10:44:10〜10:44:21 UTC）は、駆動の終了後に直列で実行した。どちらも終了コード0だった。

## 本バッチの中身

`4939815..642310f` は3コミット・3ファイル。差分は追加266行・削除0行で、`git diff --check` は空だった。

| コミット | ファイル | 追加 | 削除 |
|---|---|---:|---:|
| `fd90cf5` | `docs/BATCH57_INSTRUCTIONS.md` | 25 | 0 |
| `d3c7fd9`（実装） | `docs/PLUGIN_AUDIT_SPELLING.md`（末尾の新節） | 18 | 0 |
| `642310f` | `WORKLOG.md` | 223 | 0 |

- **変更のないもの：** `crates/`、`services/`（`requirements.txt` と期限値を含む）、`tests/`、`Cargo.*`、`docs/schemas` の差分は0件。
- **既存部分の保持：** 結果文書は指定起点の156,032バイトを、`WORKLOG.md`（675,348バイト）は641,617バイトを、それぞれ先頭にバイト一致で含む。追記だけである。
- **内部リンク：** 追記部分のリンク16本のうち、内部リンク15本はすべて実在するファイルと見出しを指していた。外部リンクは、実装コミットへのGitHubリンク1本だけ（`out/11-links.txt`）。
- **留意1（起動前のツールチェーン確認）：** 新節に、監督側の手順として3項目が書かれている。
  1. `command -v` で解決先を確かめる。
  2. 4ツールの版・終了コード・確認時刻を記録する。
  3. 確認したシェルから起動し、即時戻り値と本体の終了コードを分けて記録する。中断時は元の試行を保存し、3項目を調べる。

  第56バッチの記述（00:50:55開始、00:50:56に127、00:51:24に2回目）は、[第56バッチ判定](REVIEW_BATCH56.md) と一致した。今回の依頼文と `toolchain-check.txt` も、この手順どおりだった。
- **留意2・3（全トレースの名前なし行）：** 新節は、列挙・別名の対応・開始行での計数・分割の再開行・3分類（`<unfinished ...>`／`<detached ...>` の別を保つ）を定めている。
  - 引用された第56バッチ判定側の行は、生トレースで確認した。
    - `network.trace` の217行目 PID 1027478 `???( <unfinished ...>` の次は、218行目の同じPIDの `+++ killed by SIGKILL +++`。
    - `create.trace` の18行目 PID 973714・19行目 PID 973712 は `<unfinished ...>`、20行目 PID 973711 は `<detached ...>`。3行とも、23行目までに同じPIDの後続はない。
  - 製品2方式と監査プローブの名前なし行は、判定側・実装側（`batch40-check.xsjqZuT4`）とも0件だった。名前付き `connect`・`bind` も0件。
- **留意4・5：** 引用値（判定側13.13・16.98、実装側23.48・13.98）は第56バッチ判定と一致した。再実行が実地では未観測であること、期限の余裕が後続確認事項であること、wheelの根拠と変異試験の範囲も、従来どおり書かれている。
- **自己検証の対象：** `source-verification.json` の7ファイルについて、`git show d3c7fd9:<path>` から再計算したSHA-256とバイト数が全件一致した。ツリー `de49e6b2…` も一致した。

## 受け入れ条件の実測（判定側）

ディレクトリは `target/checker57/src/target/batch40-check.FxJtDbon`。実行期間は 06:20:38〜10:30:00 UTC。

ホストは8 CPUで、別の作業（`chrome` が400〜670%）により負荷が高かった。各工程の開始時の1分負荷は13.25〜33.45だった。

| 項目 | 実測 | 判定 |
|---|---|---|
| 組み立て | 組み立て前の複製に `target` はなかった。`before=0` で、完了後のコピーは1個。生成物は `c744aff4…`。 | 適合 |
| 全体ビルド | 事前不在：`absent …/target`（06:20:39.147 UTC）。<br>`cargo build --locked --workspace` は399.41秒・終了コード0、`Compiling` は177行。<br>掲載起点 `ccbfad0` のビルドは504.98秒・終了コード0、176行。 | 適合 |
| 書式・警告 | `cargo fmt --check` の出力は0 B（1.22秒）。<br>Clippy（`--all-targets -D warnings`）は138.68秒・終了コード0で、`warning`／`error` 行は0。 | 適合 |
| 製品回帰 | seccomp有効：開始時 load 13.25、2,841.57秒、**220件成功**・失敗0・無視0。<br>seccomp無効：開始時 33.45、3,339.05秒、**220件成功**・失敗0・無視0。<br>件数は、どちらも `test result` 18行の合計。<br>監査プローブは525.73秒で **23件成功**。 | 適合 |
| レジストリ | プラグインなしで公開34ツール（全60のうち `x_implemented` 34）。<br>88,499バイト、SHA-256 `48b7f8a7…2882d`。<br>今回・`ccbfad0`・`4939815` の3つとも、`docs/schemas/mcp-tools.json` と全バイト一致した。 | 適合 |
| 固定3原稿 | 実stdioと `office-inspect` の双方で、`weekly-report.jmd` `18cc841c…`、`invoice.jsheet` `9ab5073e…`、`proposal.jslide` `bf2d0818…`。<br>両起点の出力も同じ値。 | 適合 |
| `ccbfad0` との実stdio比較 | 3試行とも6応答・34ツール・33,478バイトで全バイト一致（`cc0f3879…`）。<br>`compare_stdio.py` は、6応答をすべて受信してから `stdin.close()` する（65行目）。 | 適合 |
| `4939815` との比較 | `git archive 4939815` を別のビルド先でビルド：704.52秒・終了コード0、176行。<br>レジストリと固定3原稿は一致した。<br>実stdio比較は、3回とも6応答・33,478バイトで全バイト一致（`cc0f3879…`）。 | 適合 |
| 文書再実行2組 | `replay`・`replay-check` とも、数値判定・登録簿作成・SQL 18本がすべて終了コード0。数値判定4行は両組で同一。<br>SQLの接続元PIDは両組とも18個で各2回、計36回。`SIGCHLD` 18行と対応した。<br>実装者の2組とも比べた。登録簿出力65パスのうち39パスが一致した。一致しない26パスは、`.office-plugin-registry.sqlite3`・`.office-actors.json`（各13）だけで、従来どおり。<br>数値判定・SQLの要約値は4組で同一。 | 適合 |
| venv | 事前不在を記録（08:43:36.499 UTC、文書2組目のSQL終了の直後）。<br>`TMPDIR` は `venv-tmp`（/tank）、Pythonは `/usr/bin/python3`（CPython 3.14.4）。<br>作成6.28秒、導入17.97秒、`pip check` 1.79秒で、いずれも終了コード0。結果は `No broken requirements found.`。警告行は0。<br>導入は46件で、URLはすべて `file:///tank/userdata/projects/ai-native-office-suite/target/batch18/wheels/…`。 | 適合 |
| wheelの三者照合 | requirementsの固定46件、元wheel 46個から再計算したSHA-256、判定側 `install.json` のpipの値を突き合わせた。46件すべてで、三者と版・URLが一致した。未使用のwheelはない（`out/16-wheel-own.txt`）。 | 適合 |
| pip試験 | 新規venv（`neg/`）で、オフラインの `--dry-run --ignore-installed` を3通り実行した。<br>・対照（差分0行）：終了コード0で、46件を解決した。<br>・`langgraph` のハッシュ改変（`312f…`→`412f…`）：終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`（Expected `412f…`、Got `312f…`）。<br>・`idna` のハッシュ欠落：終了コード1、`Hashes are required in --require-hashes mode`。<br>否定試験2件とも、意図した理由で拒否された。 | 適合 |
| **サービス回帰** | 無効方式は3試行すべて失敗した。有効方式は2回目で成功した（下表）。 | **不適合** |
| 外部接続 | 製品・サービス・文書とも0回（下記）。 | 適合 |

### サービス回帰（全試行）

| 方式・試行 | 開始時 load（1・5・15分） | strace込み | unittest | 結果 | 失敗・エラーの試験 |
|---|---|---:|---:|---|---|
| seccomp無効・初回 | 16.94／19.58／20.48 | 1,294.06秒 | 1,289.505秒 | 35成功・失敗0・**エラー4**・スキップ0 | composite: `cancel_paused_finalization_and_refuse_agents`、`edit_after_pdf_before_envelope_keeps_only_pdf`、`finalization_deadline_records_the_parent_stage`、`resend_an_interrupted_approval_command` |
| seccomp有効・初回 | 16.76／19.21／20.65 | 1,155.01秒 | 1,139.517秒 | 38成功・失敗0・**エラー1**・スキップ0 | composite: `finalization_deadline_records_the_parent_stage` |
| seccomp無効・再実行1 | 25.54／22.30／21.18 | 1,473.52秒 | 1,432.821秒 | 35成功・失敗0・**エラー4**・スキップ0 | composite: `edit_after_approval_reopens_review`、`finalization_deadline_records_the_parent_stage`、`loopback_confirmation_restart_and_concurrent_agreement`。recovery: `core_closes_race_after_service_hash_check` |
| seccomp有効・再実行1 | 30.82／29.80／26.88 | 1,159.03秒 | 1,127.996秒 | **39成功**・失敗／エラー／スキップ0 | — |
| seccomp無効・再実行2 | 17.88／21.38／24.06 | 1,260.88秒 | 1,248.027秒 | 35成功・**失敗1**・**エラー3**・スキップ0 | composite: `finalization_deadline_records_the_parent_stage`、`signing_deadline_and_late_agreement`（FAIL）。recovery: `loopback_kill_restart_approve_and_reject`、`restart_after_closing_stale_child_reopens_review` |

- 各試行の `sys.executable` は、複製内の新規venv（`target/checker57/src/target/batch18/venv/bin/python`）だった。`tempfile.gettempdir()` は方式別の `service-tmp/{plain,bpf}`（/tank）。
- 例外の内訳は次のとおり（`tests.log`）。
  - `RuntimeError: Child exited (1)`：4試行（1回目の無効・有効、2回目の無効、3回目の無効）。いずれも `finalization_deadline_records_the_parent_stage` で起きた。
    - 子の `crash_worker.py` 50行目で `p = service.status(...)["pending"]` が `None` になり、`TypeError: 'NoneType' object is not subscriptable` で終了した。
    - この試験は、期限を18秒後に置いた複合ワークフローを作り、`paused` で子を起動する。期限内に子が保留中の段階を読めなかった、つまり高負荷で18秒を使い切ったと読める。
  - `TimeoutError: Child did not reach the test barrier`（子の到達待ち40秒）：無効方式の初回3件、再実行1で3件、再実行2で1件。
  - `TimeoutError: timed out`（HTTP読み取り25秒）：無効方式の再実行2で1件（`http/client.py` の `getresponse`）。
  - `AssertionError: 'validation_failed' != 'confirmation_required'`（署名期限12秒の試験）：無効方式の再実行2で1件。
- `result.json` は全5試行で `network_ok: true`・`external: 0`・`unresolved: 0`・`unnamed: 0`。通信の観点での不適合はない。

### 外部接続とトレース

- **列挙した生トレース：** 判定側の28本（掲載手順21本、`o57/` 4本、`neg/` 3本）。サービスの別名5件（`service-{plain-1,plain-2,plain-3,bpf-1,bpf-2}.trace`）は、`service-attempts/<方式>/<試行>/network.trace` へのシンボリックリンクで、実体を1本として数えた。
- **`AF_UNIX`：** 生の行は110行（サービス5試行で8＋6＋8＋8＋8、文書36＋36）。自作集計が解釈した宛先110件と一致した。
  - すべて `connect(…sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` で、nscd以外の宛先は0。人手で特定すべき宛先はなかった。
- **IPの宛先：** `127.0.0.1`（`connect` `-1 EINPROGRESS` 101件、`bind` 0 19件）と `::1`（`bind` 0 95件。venv作成・導入・pip試験の各1件を含む）だけだった。
- **分割呼び出し：** サービス5試行とも、分割された `connect` は0件。
- 製品・サービス・文書とも、外部接続は0回。

### 全トレースの名前付き呼び出しと名前なし行（判定側）

自作の `tools/tracecount.py`・`tools/allunnamed.py` で集計した。名前付き呼び出しは開始行で数え、分割は同じPIDの再開行と結ぶ。名前なし行は、別PIDの行を飛ばして、同じPIDの最初の後続行で分類する。分類の規則は合成トレースで確かめた（`<unfinished ...>`＋SIGKILL、後続なし2形、ほかの後続の4例）。

全行・根拠は `out/all-unnamed.json` に、製品両方式と監査プローブは `out/product-unnamed.json` にも保存した。

| 対象 | 方式 | 試行 | 生トレース | 行数 | 名前付き `connect` | 名前付き `bind` | 名前なし | SIGKILL型 | その他 | 後続なし |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 製品回帰 | seccomp有効 | 1 | `product-bpf.trace` | 1,086 | 0 | 0 | 0 | 0 | 0 | 0 |
| 製品回帰 | seccomp無効 | 1 | `product-plain.trace` | 838 | 0 | 0 | 0 | 0 | 0 | 0 |
| 監査プローブ | seccomp有効 | 1 | `focused.trace` | 91 | 0 | 0 | 0 | 0 | 0 | 0 |
| ccbfad0・固定出力 | seccomp無効 | 1 | `fixed.trace` | 8 | 0 | 0 | 0 | 0 | 0 | 0 |
| ccbfad0・実stdio比較 | seccomp有効 | 1 | `compare-1.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| ccbfad0・実stdio比較 | seccomp有効 | 2 | `compare-2.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| ccbfad0・実stdio比較 | seccomp有効 | 3 | `compare-3.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| 4939815・固定出力 | seccomp無効 | 1 | `o57/origin-fixed.trace` | 4 | 0 | 0 | 0 | 0 | 0 | 0 |
| 4939815・実stdio比較 | seccomp有効 | 1 | `o57/origin-compare-1.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| 4939815・実stdio比較 | seccomp有効 | 2 | `o57/origin-compare-2.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| 4939815・実stdio比較 | seccomp有効 | 3 | `o57/origin-compare-3.trace` | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| 文書・数値判定 | seccomp無効 | 1 | `replay/flags.trace` | 6 | 0 | 0 | 0 | 0 | 0 | 0 |
| 文書・登録簿作成 | seccomp無効 | 1 | `replay/registries.trace` | 39 | 0 | 0 | 0 | 0 | 0 | 0 |
| 文書・SQL | seccomp無効 | 1 | `replay/sql.trace` | 54 | 36 | 0 | 0 | 0 | 0 | 0 |
| 文書・数値判定 | seccomp無効 | 2 | `replay-check/flags.trace` | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| 文書・登録簿作成 | seccomp無効 | 2 | `replay-check/registries.trace` | 39 | 0 | 0 | 0 | 0 | 0 | 0 |
| 文書・SQL | seccomp無効 | 2 | `replay-check/sql.trace` | 54 | 36 | 0 | 0 | 0 | 0 | 0 |
| venv・作成 | seccomp有効 | 1 | `venv-setup/create.trace` | 21 | 0 | 1 | 0 | 0 | 0 | 0 |
| venv・導入 | seccomp有効 | 1 | `venv-setup/install.trace` | 18 | 0 | 1 | 0 | 0 | 0 | 0 |
| venv・依存確認 | seccomp有効 | 1 | `venv-setup/check.trace` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| サービス | seccomp無効 | 1 | `service-attempts/plain/1/network.trace` | 270 | 30 | 22 | 0 | 0 | 0 | 0 |
| サービス | seccomp無効 | 2 | `service-attempts/plain/2/network.trace` | 253 | 21 | 21 | 0 | 0 | 0 | 0 |
| サービス | seccomp無効 | 3 | `service-attempts/plain/3/network.trace` | 274 | 28 | 22 | 0 | 0 | 0 | 0 |
| サービス | seccomp有効 | 1 | `service-attempts/bpf/1/network.trace` | 283 | 30 | 22 | 0 | 0 | 0 | 0 |
| サービス | seccomp有効 | 2 | `service-attempts/bpf/2/network.trace` | 284 | 30 | 22 | 0 | 0 | 0 | 0 |
| pip・正規対照 | seccomp有効 | 1 | `neg/original.trace` | 18 | 0 | 1 | 0 | 0 | 0 | 0 |
| pip・ハッシュ改変 | seccomp有効 | 1 | `neg/flipped.trace` | 18 | 0 | 1 | 0 | 0 | 0 | 0 |
| pip・ハッシュ欠落 | seccomp有効 | 1 | `neg/missing.trace` | 18 | 0 | 1 | 0 | 0 | 0 | 0 |
| **合計** | | | **28本** | | 211 | 114 | 0 | 0 | 0 | 0 |

判定側では、今回は全28本で名前なし行が0件だった（製品両方式・監査プローブも0件）。件数は観測値であり、合否値にはしていない。

- サービスの無効方式で、再実行1・2の件数が初回より少ない（`connect` 21・28）。エラーになった試験が途中で止まり、そのぶん通信まで進まなかったためである。
- 掲載手順末尾の `awk` 集計（`run-doc.log`）も、各トレースで同じ件数を示した。

### fmtの工程区間と記録処理（判定側の同一試行）

`timeline` の値は `START fmt 06:27:21.177487718`、`END fmt 0 06:27:22.423169629` UTC。工程区間は **1.245681911秒**、`fmt.time` は **1.22秒**（終了コード0）で、差は **0.025681911秒**。`fmt.log` は0バイト。

5点の観測時刻と端点は、記録順に並んでいた（`tools/span.py`・`out/18-fmt.txt`）。

| 区間 | 全区間（秒） | 工程区間に含む分（秒） |
|---|---:|---:|
| 開始行の記録 | 0.013581 | 0.002953282 |
| 記録後〜`/usr/bin/time` の直前 | 0.000197 | 0.000197 |
| `/usr/bin/time` の直前〜終了行の記録直前（実測1.22秒を引いた残り） | 1.233669（0.013669） | 0.013669 |
| 終了行の記録 | 0.015731 | 0.008862629 |

- 4項の和は0.025681911秒で、差と一致した。区間外は、開始記録の冒頭0.010627718秒と、終了記録の末尾0.006868371秒。
- 第53バッチ実装側の約5秒差は、今回も再現しなかった。
- `timeline` はSTART／END行だけで、それ以外の行は0。観測値は実行ディレクトリの外にある。

## 実装者の記録の数え直し

対象は `target/batch57/src/target/batch40-check.vaEHQNBs` で、読むだけにとどめた。すべてWORKLOGと一致した。

- **工程と区間（`out/06-impl-stages.txt`）：**
  - `timeline` は30組で、すべて終了コード0、時刻順で重なりはない。
  - WORKLOGの工程表30行（開始・終了・工程区間・コマンド実測・終了コード・load・CPU最上位プロセス）は、生の値から再計算した値と全行一致した。
  - `timeline` と `timeline.raw` は60行で全バイト一致し、START／END以外の行は0。
- **駆動：**
  - `run.sh` の78–108行は、`origin57-fragment.sh` と一致した。
  - この区間を除いた全文は `c744aff4…` で、`assembled.sh`・`plugin-audit.xX3RiudE`（`before=0`）と一致した。
  - `run.sh` と `driver-without-observer.sh` は、ともに `a112e3c4…`。
- **fmt：** `boundaries.tsv` の5点と `timeline` の端点から、10進演算で再計算した。工程区間1.215198583秒、差0.025198583秒。内訳は0.012708800／0.000202／0.004682／0.007605783、区間外は0.008044200／0.003379217で、`measure.json`・WORKLOGと一致した。
- **生トレース25本（`out/05-impl-traces.txt`）：**
  - 名前付き `connect` 132・`bind` 49、名前なし0（全25本）。
  - 分割された `connect` は1件だった。`service-attempts/plain/1/network.trace` の208行目で、PID 2017632 が開始し、210行目で同じPIDが `-1 EINPROGRESS` を返している。
  - 別名は2件。
  - 実装者の `all-unnamed.json` の25本・`product-unnamed.json` の3件と、件数が全件一致した。
  - `AF_UNIX` の生の行は88行で、すべてnscdの `ENOENT`。`unix-destinations.tsv`（88件）と `unix-raw-check.json`（88／88、ほかの宛先0）とも一致した。
- **製品・サービス：**
  - 製品は両方式とも220／0／0（`test result` 18行の合計）、監査プローブは23。
  - サービスは両方式とも初回で39件成功し、`network_ok: true`・`external: 0`・`unnamed: 0`。
  - SQLの接続元PIDは、両組とも18個で各2回。
- **wheelとpip（`out/09-wheel-impl.txt`）：**
  - `install.json` と `pip-hash/original/report.json` は、ともに46／46で三者が一致した。
  - `pip-hash/{original,flipped,missing}` の終了コードは0／1／1で、拒否理由は判定側と同じ。
- **起動の記録：**
  - `lifecycle/caller.json` は tmux の即時戻り値0（PID・PGID 1361372）。
  - `launcher-wait.json` の `wait_rc` は0。
  - `signals.tsv` は0行で、`launcher.log` にTERM・HUPはない。
- **push記録：** `push-verification.json` に、実装 `d3c7fd9`（03:16:18 UTC）と反映記録 `642310f`（06:16:07 UTC）のそれぞれについて、三者一致・porcelain空・`push_rc` 0が記録されている。判定開始時に、判定側でも `642310f` の三者一致を確認した。

## 指摘（NGの理由）

1. **サービス回帰の受け入れ条件が、判定側の実測で成立しなかった。**
   seccomp無効方式は、初回と掲載手順が許す最大2回の再実行のすべてで、39件成功に届かなかった（35／35／35）。seccomp有効方式も、初回はエラー1で、再実行1回目で39件成功した。掲載駆動は終了コード1で終わった。
   - 失敗はコード差分によるものではない。製品・サービス・試験のコードは第56バッチから変わっていない。
   - 失敗は、高負荷（8 CPUで1分負荷17〜31、`chrome` 400〜670%）の下で、試験の期限を使い切ったことによる。4種の期限すべてで起きた。
     - 親の期限18秒：`finalization_deadline_records_the_parent_stage` が4試行で `Child exited (1)`。
     - 子の到達待ち40秒：計7件。
     - HTTP読み取り25秒：1件。
     - 署名期限12秒の試験：1件の FAIL。
   - これは、第56バッチ判定の留意3と今回の指示書の留意4で「後続確認事項」とされてきた、高負荷時の余裕が足りないことの実地の観測である。失敗方式だけの再実行の経路は、今回はじめて実地で動いた（無効2回・有効1回）。その結果、無効方式は再実行でも回復しなかった。
   - 実装者の実行（同程度の負荷16.53・14.52）と第56バッチ（23.48・13.13・16.98）では初回で成功していた。サービス試験の合否は負荷に左右され、受け入れ条件が再現しないことが今回の実測で示された。
   - **求める対応：** 次のバッチで、少なくとも次のいずれかを行い、判定側の実測で39件成功を両方式で得られるようにする。
     - 期限・到達待ちを、負荷に耐える設計に改める。例：期限の起点を子の準備完了後に置く、試験の期限値を負荷に応じて設定する。
     - 判定の実行条件（ホストの占有状況）を、手順として固定する。
2. **（留意・判定を変えないもの）前回の作業場所の直下を一覧した。**
   判定の冒頭で、雛形を得るために `target/checker56/` の直下を1回一覧した。その出力に、前回の一時領域3つの名前が含まれていた。中は開いておらず、判定の値には使っていない。今後は、前回の判定手順の雛形を一時領域の外（例：リポジトリ内の手順文書）から得るようにするとよい。
3. **（留意・判定を変えないもの）固定値の根拠はローカルのwheel集合。** 配布元の公表値との照合はしていない。変異試験は、pipハッシュの否定試験2件（と対照1件）だけである。

## 保存物（`target/checker57/`）

| 区分 | ファイル |
|---|---|
| 依頼・一時領域の確認 | `INSTRUCTION.md`、`temp-filesystems.txt`、`out/toolchain-check.txt`、`out/01-start.txt` |
| 複製と起動 | `out/02-clone.txt`、`out/03-launch-caller.txt`、`out/19-end.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.start`、`run-doc.log`、`run-doc.exit`、`launch48.sh`・`doc-script.sh`・`service-section.sh`・`venv-section.sh`（抜き出し）、`out/14-own-stages.txt`、`out/15-own-traces.txt`、`out/own-traces.json` |
| 全トレースの名前なし行 | `tools/tracecount.py`、`tools/allunnamed.py`、`out/all-unnamed.json`、`out/product-unnamed.json`、`out/20-all-unnamed.md`、`out/o57-traces.json`、`out/neg-traces.json` |
| fmt観測 | `fmt-observe57.sh`、`fmt-observation/boundaries.tsv`、`out/hooktest/`、`tools/span.py`、`out/18-fmt.txt` |
| 指定起点との比較 | `o57.sh`、`o57/`、`out/12-o57.txt` |
| wheel照合と否定試験 | `tools/wheelcheck.py`、`out/16-wheel-own.txt`、`out/09-wheel-impl.txt`、`pipneg.sh`、`neg/`、`out/13-pipneg.txt` |
| 数え直し | `tools/stagetable.py`、`tools/replaycmp.py`、`tools/sqlpids.py`、`tools/links.py`、`out/05-impl-traces.txt`、`out/06-impl-stages.txt`、`out/11-links.txt`、`out/17-replay.txt`、`out/impl-traces.json` |
