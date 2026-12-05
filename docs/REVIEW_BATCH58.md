# 第58バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `c108691a914cd7ebe3427633e17f8d94bdc96890` を判定した。この範囲には、指示書 `6b77863ac039cd0bfa1437d8aa2b15ad4615b4ae`、実装 `34b8b073484ca0f5976423001bd65faec97f3171`、反映記録 `c108691` が含まれる。起点は第57バッチ判定記録（NG）`2fad61aea20f1bcceb6483bb87d3877f1e2eb222`。

判定は [第58バッチ指示書](BATCH58_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは、仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

新しい複製で、掲載手順を無改変のまま初回から直列に実行した（1回の試行で、中断も再実行もなし）。その後、サービス回帰だけを各方式でもう1回実行した。結果は次のとおり。

- **サービス回帰（本バッチの中心）：** 両方式とも、初回で39件成功、失敗・エラー・スキップ0。追加の各1回も39件成功で、4試行すべて成功した。失敗した試行はない。
  - 開始時の1分負荷は12.96／14.91／17.62／35.78。最も高い35.78は、seccomp有効の2回目だった。
- **駆動の結果：** 駆動は終了コード0で終わった。
- **そのほかの条件：** すべて満たした。ビルド、fmt、Clippy、製品回帰220件×2、監査プローブ23件、レジストリと固定3原稿、両起点（`ccbfad0`・`2fad61a`）とのバイト一致、文書再実行2組、venvとwheelの三者照合、pip試験、外部接続0回である。

コードの変更は、サービス試験の期限と待ち時間だけだった。試験の削除・スキップ・件数減・主張の弱化は見つからず、主張が1件増えていた。WORKLOGに書かれた変更前後の値と理由は、コードと一致した。実装者の記録を自作の集計で数え直した値も、すべて一致した。

判定を変えない留意が3件ある（[指摘](#指摘留意判定を変えないもの)）。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker58/` に置いた（依頼は `target/checker58/INSTRUCTION.md`）。
  - 開始時（2026-12-05 15:28:14 UTC）に、作業リポジトリのHEAD・`origin/main`・`ls-remote` が `c108691…` で一致していた。作業リポジトリには、判定側のものではない未追跡ファイルが3件あった（`CONSULT_*.md`）。判定では一切扱っていない（`out/01-start.txt`）。
  - 複製は `repo` で、`git clone --no-local` で作った。HEADを `c108691` に固定し（15:28:15 UTC）、ツリーは `857a0059…`、porcelainは0行だった（`out/02-clone.txt`）。
  - 実行後（19:33:08 UTC）もHEADは同じで、porcelainは0行だった（`out/19-end.txt`）。
- **一時領域：**
  - 全コマンドで、次の設定を使った。
    - `CARGO_HOME=target/checker58/cargo`
    - `CLAUDE_CODE_TMPDIR=target/checker58/claude-tmp`
    - `TMPDIR=target/checker58/own-tmp`
    - `PATH` の先頭は `/tank/apps/tools/cargo/bin`
  - 3パスとも `/tank`（zfs）上にあり、`temp-filesystems.txt` と一致した。
  - `command -v` で、cargo・rustc・rustfmt・cargo-clippy の4件とも `/tank/apps/tools/cargo/bin/` に解決した。版は `out/toolchain-check.txt` と同じ（1.100.0／1.11.0／0.1.100）。
  - 掲載手順が作る一時ディレクトリ（`product-tmp`・`service-tmp`・`venv-tmp`）は、すべて実行ディレクトリの中にできた。追加の試行と比較では、`post/` の中だけを使った。
  - この3パス以外の一時領域には、参照・一覧・存在確認を含めて触れていない。
- **雛形：**
  - 手順は [PLUGIN_AUDIT_SPELLING.md](PLUGIN_AUDIT_SPELLING.md) から抜き出した。この文書は162,003バイト、`afd5a167…` で、`2fad61a` から変わっていない。
  - 抜き出した区間と、それぞれのSHA-256は次のとおり。

    | 抜き出し | 行 | SHA-256 |
    |---|---|---|
    | 本体 | 753–923 | `217f80ee…` |
    | 第47バッチのサービス区間 | 933–1042 | `6786e7f6…` |
    | 第48バッチのvenv区間 | 1082–1105 | `6db6a4a4…` |
    | 起動部 | 1111–1138 | `20e31b2f…` |

  - 前回の判定の作業場所は見ていない。集計用の道具（`tools/`）は、今回新しく書いた。
  - 実装者の `target/batch58/` は読むだけにとどめた。そのビルド成果物・venv・Cargoホームは使っていない。
- **実行：**
  - 起動部を `run-doc.sh` で包んで実行した。`run-doc.sh` は環境の固定、開始と終了の記録、TERM・HUPの捕捉だけを行う。
  - 起動部が組み立てた駆動の写し `target/plugin-audit.gAePrztn` は `c744aff4…`（`before=0`）で、実装者の駆動と一致した。
  - fmtの観測には `BASH_ENV` のフックを使った。フックは駆動の写しの中でだけ働き、`label=fmt` のときに5点の時刻を実行ディレクトリの外（`fmt-observation/events.tsv`）へ書く。駆動の写しと `timeline` には何も足していない。
  - 駆動の終了後に、追加の工程を `post.sh` で直列に実行した。
    1. サービス回帰の追加試行。掲載手順のサービス区間と同じvenv・同じ製品バイナリ・同じ `strace` 指定・同じ `summarize_service` を使った。
    2. `2fad61a` との比較。掲載手順の `ccbfad0` 比較と同じ形で行った。
    3. pipの否定試験。

### 起動と終了の記録

| 項目 | 値 | 根拠 |
|---|---|---|
| 呼び出し側の即時戻り値 | Claude Codeのバックグラウンド実行のため、即時の終了コードはない。タスクID `bju1501ty` が 15:28:09.08 UTC に返った | `out/03-launch-caller.txt` |
| 呼び出し側（`setsid -w`）の終了コード | 0（17:57:53.25 UTC） | `out/03-launch-caller.txt` |
| 包みスクリプトのPID・PGID・SID | 914842・914842・914842（PPID 914841） | `run-doc.start` |
| 駆動の終了コード | 0（17:57:53.02 UTC）。起動部の最後のコマンドが `bash "$driver"`（`set -e` 付きのサブシェル内）のため、`run-doc.exit` の `rc=0` が駆動の終了コードに当たる | `run-doc.exit`、`launch48.sh` |
| 駆動本体のPID | **未確認**。直接記録していない。駆動は起動部から `setsid` なしで起動されるので、PGID 914842 を引き継ぐ構成である。ただし、それを直接観測した記録はない | — |
| TERM・HUP | 受けていない（`run-doc.signals` は作られなかった）。捕捉は包みスクリプトにだけ置いた。駆動だけに届いたシグナルは直接は見えないが、駆動は終了コード0で全工程を終えている | `run-doc.signals` |
| 容量・書き込みエラー | なし。`/tank` は開始時・終了時とも使用率6%・inode 1%。`run-doc.log` に No space・EPIPE・Broken pipe はない | `run-doc.start`、`run-doc.exit` |
| 終了時の残存プロセス | 終了直後のPGID 914842には、包みスクリプト自身と記録用の `ps`・`tr` だけがあった。120秒後の再確認で0件、19:33 UTCの確認でも0件。追加工程（PGID 2147443）も終了後0件 | `run-doc.exit`、`out/19-end.txt` |
| 追加工程の終了コード | 0（18:00:02.53 → 19:31:57.64 UTC） | `out/04-post-caller.txt`、`post.log` |

## 本バッチの中身

- **変更ファイル（`2fad61a..c108691`）：** 5件。
  - WORKLOG +172行
  - `BATCH58_INSTRUCTIONS.md` +27行
  - サービス試験3件（+19／−10）
  - `crates/`・`workflow_service/`・`requirements.txt`・`Cargo.*`・`docs/schemas` に変更はない。
  - `git diff --check` は空。WORKLOGは、従来の675,348バイトがそのまま先頭に残る追記のみだった。
  - 追加されたリンクは9件。内部8件はすべて解決した。外部1件はGitHubのコミット `34b8b07` へのリンク（`out/11-links.txt`）。
- **コード差分（`34b8b07`）：**

  | 箇所 | 変更前 | 変更後 |
  |---|---|---|
  | `process_support.py` `BARRIER_TIMEOUT` | 40秒 | 180秒 |
  | `process_support.py` `HTTP_TIMEOUT` | 25秒 | 120秒 |
  | `process_support.py` `PROCESS_EXIT_TIMEOUT`（子プロセスの終了待ち） | 10・15秒 | 60秒 |
  | `test_composite.py` `test_edit_after_pdf_before_envelope_keeps_only_pdf` の `worker.wait` | 20秒 | `PROCESS_EXIT_TIMEOUT` |
  | `test_composite.py` 署名期限の試験 | 12秒 | 2分 |
  | `test_composite.py` 親の締切試験（`finalization_deadline_records_the_parent_stage`） | 18秒 | 5分 |
  | `test_recovery.py` `test_core_closes_race_after_service_hash_check` の `worker.wait` | 15秒 | `PROCESS_EXIT_TIMEOUT` |

  - 署名期限の試験では、`sent["signing_status"] == "sent"` の主張が1件増えた。
  - WORKLOGの変更前後表（値・試験名・理由）は、上の差分と全行一致した。
- **試験が弱められていないことの確認（`out/10-astcmp.txt`）：** `2fad61a` とHEADの試験関数を、構文木で比べた。
  - 試験関数は両方とも39件。削除・追加・スキップ指定はない。
  - 失われた主張は、`worker.wait(timeout=20)` と `worker.wait(timeout=15)` の2件だけである。どちらも、同じ形の `worker.wait(timeout=PROCESS_EXIT_TIMEOUT)` に置き換わっている。
  - 新しい主張は、上の `signing_status` の1件。
  - 期限の2試験は、期限を延ばしたうえで、従来どおり期限が過ぎるまで実際に待ってから、期限切れ後の状態を主張している。

## 受け入れ条件の実測（判定側）

工程は22組で、すべて終了コード0。時刻順で重なりはない。`timeline`（44行）はSTART／ENDの行だけで、駆動の標準出力から抜いた `timeline.raw` と全バイト一致した（`out/14-own-stages.txt`）。

| 条件 | 実測 | 結果 |
|---|---|---|
| ワークスペースのビルド | 360.68秒、`Compiling` 177行。開始前に `target` はなかった（`build-target.before`） | 満たす |
| fmt出力0バイト | `fmt.log` は0バイト、0.98秒 | 満たす |
| Clippy警告0 | 137.46秒、warning・error の行は0 | 満たす |
| 製品回帰（seccomp有効） | 220件成功・失敗0・無視0（`test result` 18行の合計）、2165.03秒、開始時の負荷16.44 | 満たす |
| 製品回帰（seccomp無効） | 220件成功・失敗0・無視0、2533.01秒、開始時の負荷20.13 | 満たす |
| 監査プローブ | 23件成功、205.63秒 | 満たす |
| レジストリと固定3原稿 | レジストリ88,499バイト `48b7f8a7…`。`weekly-report.jmd` `18cc841c…`、`invoice.jsheet` `9ab5073e…`、`proposal.jslide` `bf2d0818…` | 満たす |
| `ccbfad0` とのバイト一致 | `ccbfad0` のビルド331.80秒。固定出力は上と同値。実stdio比較3回とも「6 replies, 34 tools, 3 fixture hashes, 33478 bytes, `cc0f3879…`」 | 満たす |
| `2fad61a` とのバイト一致 | `git archive` から別の `target` でビルドし、418.99秒・`Compiling` 176行・warningなし。レジストリは `cmp` で一致（88,499バイト `48b7f8a7…`）。固定3原稿のハッシュは上と同値。実stdio比較3回とも `cc0f3879…` で同値 | 満たす |
| 文書再実行2組 | 数値判定の4行が両組で一致。SQLの結果は両組で一致し、実装者の2組ともパス接頭辞の正規化後に一致。65ファイル中39件が同一。違いは `.office-actors.json`・`.office-plugin-registry.sqlite3` の2種だけ（時刻・識別子を含む生成物）。SQLの接続元PIDは両組とも18個で各2回（`out/17-replay.txt`） | 満たす |
| venvの新規作成 | 開始前にvenvはなかった。作成5.92秒、導入12.48秒、確認0.72秒（`No broken requirements found.`）。warning 0 | 満たす |
| wheel 46本の三者照合 | 要件ファイルの固定ハッシュ・wheelファイルの再計算sha256・pipの報告ハッシュが46／46で一致。未使用wheel・未導入の固定は0。URLはすべて `target/batch18/wheels` 配下の `file://`（`out/16-wheel-own.txt`） | 満たす |
| pip正規対照 | 終了コード0。報告の46本が三者一致（`out/20-wheel-neg.txt`） | 満たす |
| pipハッシュ改変 | langgraph の固定を `312f…` から `412f…` に変えた。終了コード1、`THESE PACKAGES DO NOT MATCH THE HASHES`。Expected `412f…`・Got `312f…` | 満たす（意図した理由で拒否） |
| pipハッシュ欠落 | idna のハッシュを削った。終了コード1、`Hashes are required in --require-hashes mode` で `idna==3.20` を指摘 | 満たす（意図した理由で拒否） |
| 外部接続0回 | 全27本のトレースで、外部接続0・未解決0（下記） | 満たす |
| サービス回帰（両方式×2回） | 4試行すべて39件成功（下記） | 満たす |

### サービス回帰（全試行）

4試行とも、同じvenv（`target/batch18` のwheelから作ったもの）と同じ製品バイナリを使った。1回目は掲載手順の中で、2回目は駆動の終了後に `post.sh` で実行した。失敗した試行はない。

| 方式 | 回 | 開始時の負荷（1／5／15分） | 工程区間 | unittest | 結果 | `network_ok` | 接続 |
|---|---|---|---|---|---|---|---|
| seccomp無効 | 1 | 12.96／13.89／15.91 | 1278.57秒 | 1275.971秒 | 39成功・失敗0・エラー0・スキップ0 | true | connect 30・bind 22・名前なし0 |
| seccomp有効 | 1 | 14.91／15.06／15.24 | 1582.73秒 | 1580.259秒 | 39成功・失敗0・エラー0・スキップ0 | true | connect 30・bind 22・名前なし0 |
| seccomp無効 | 2 | 17.62／19.95／20.79 | 2699.70秒 | 2693.924秒 | 39成功・失敗0・エラー0・スキップ0 | true | connect 30・bind 22・名前なし0 |
| seccomp有効 | 2 | 35.78／38.65／40.81 | 2308.87秒 | 2291.300秒 | 39成功・失敗0・エラー0・スキップ0 | true | connect 30・bind 22・名前なし0 |

- 宛先は4試行とも同じだった。
  - bind：127.0.0.1 ×4、::1 ×18
  - connect：nscd `ENOENT` ×8、127.0.0.1 `EINPROGRESS` ×22
- 2回目の試行の CPU 最上位プロセスは、`chrome` 375%（無効）と `blender` 270%（有効）だった。第57バッチ判定で失敗した負荷（17〜31）を上回る負荷35.78の下でも、seccomp有効方式は39件成功した。

### 外部接続とトレース

判定側の生トレースは、別名を除いて全27本ある。これらを自作の `tools/traces.py` で数えた（`out/21-own-traces.txt`、`out/own-traces.json`）。対象は、製品2方式・監査プローブ・両起点の固定出力と比較、文書再実行2組、venv 3工程、サービス4試行、pip 3件である。

- **名前付き呼び出し：** connect 192・bind 93。
- **分割された呼び出し：** 0件。
- **名前なし行：** 0件（全27本）。
  - `out/all-unnamed.json` に全ファイルの件数を、方式・回ごとに記録した。行の表は、該当がないので空である。
  - 製品2方式と監査プローブは `out/product-unnamed.json` に分けて記録し、件数0を明記した。これらの件数は合否の値ではない。
- **宛先の集計：**

  | 呼び出し | 宛先 | 戻り値 | 件数 |
  |---|---|---|---|
  | bind | 127.0.0.1 | 0 | 16 |
  | bind | ::1 | 0 | 77 |
  | connect | `AF_UNIX` `/var/run/nscd/socket` | `-1 ENOENT` | 104 |
  | connect | 127.0.0.1 | `-1 EINPROGRESS` | 88 |

  外部の宛先は0件、未解決は0件。
- **`AF_UNIX` の照合：** 生の行で `AF_UNIX` を含むものは104行あり、すべてnscdのソケットだった。どの行も、解析した呼び出しの開始行と1対1で対応した（照合されなかった行0）。
- **駆動自身の集計：** `run-doc.log` 末尾の集計行も、各トレースで判定側の件数と一致した（サービス30／22、SQL 36／0、その他0、名前なし0）。
- **別名：** `service-plain-1.trace`・`service-bpf-1.trace` はそれぞれ `service-attempts/*/1/network.trace` へのシンボリックリンクで、1回だけ数えた。

### fmtの工程区間と記録処理（判定側の同一試行）

`fmt-observation/events.tsv` の5点（`printf 'START`・`rc=0`・`/usr/bin/time`・`printf 'END`・`(( rc ))`）と、`timeline` の端点から10進演算で再計算した（`out/18-fmt.txt`）。

- 工程区間1.001881335秒、コマンド実測0.98秒、差0.021881335秒。
- 差の内訳は次のとおり。合計は差と一致した。

  | 内訳 | 秒 |
  |---|---|
  | 開始記録のうち区間内 | 0.002682096 |
  | 受け渡し | 0.000153 |
  | 中間（`/usr/bin/time` の計測外） | 0.009758 |
  | 終了記録のうち区間内 | 0.009288239 |

- 記録処理の全体は、開始0.013132秒、終了0.012395秒。区間外は、開始側0.010449904秒、終了側0.003106761秒。
- `timeline` に観測の行は混ざっていない。

## 実装者の記録の数え直し

対象は `target/batch58/src/target/batch40-check.M29iVVos` などで、読むだけにとどめた。すべてWORKLOGと一致した。

- **工程と区間（`out/06-impl-stages.txt`）：**
  - `timeline` は32組で、すべて終了コード0、時刻順で重なりはない。
  - WORKLOGの工程表の値は、生の値から再計算した値と全行一致した。
  - `timeline` と `timeline.raw` は64行で全バイト一致した。`timeline.driver.raw`（58行）はその先頭部分と一致した。
- **サービス4試行：** すべて39／0／0／0。開始時の負荷は20.92・37.24・14.40・13.29、工程区間は1336.41・1283.17・1399.69・1165.59秒。
- **駆動：** `run.sh` から観測用の区間（78–108行・317–344行）を除いた全文は `c744aff4…` で、`assembled.sh`・`plugin-audit.uV7ljp17` と一致した。判定側の駆動とも同値である。
- **fmt（`out/07-impl-fmt.txt`）：** 工程区間1.405894597秒、コマンド1.38秒、差0.025894597秒。WORKLOGと一致した。
- **生トレース27本（`out/05-impl-traces.txt`）：**
  - connect 192・bind 93・`AF_UNIX` 104行（すべてnscd）。
  - 名前なしは2行。
    - `product-bpf.trace` 444行目：PID 4023084 の `<detached ...>`。同じPIDの後続行なし。
    - `product-plain.trace` 660行目：PID 154586。661行目が `+++ killed by SIGKILL +++` のSIGKILL型。
  - 分割された connect は2件。`service-attempts/plain/2` の86→88行と87→89行。
  - 別名は4件。
- **wheelとpip（`out/09-wheel-impl.txt`）：** 導入時とpip正規対照の報告は、ともに46／46で三者一致した。pipの終了コードは0／1／1で、拒否理由は判定側と同じ。
- **push記録：** `push-verification.json` に、実装と反映記録の三者一致が記録され、`final_checkout` はクリーンだった。判定開始時に、判定側でも `c108691` の三者一致を確認した。

## 指摘（留意・判定を変えないもの）

1. **記述が古くなった箇所が1件ある。**
   [PLUGIN_AUDIT_BOOL_INT.md](PLUGIN_AUDIT_BOOL_INT.md) の137行目は、`test_finalization_deadline_records_the_parent_stage` が「現在時刻の **18秒後** を締切に設定し」と現在形で述べている。本バッチで5分に変わったので、次に文書を触るときに更新するとよい。
   PLUGIN_AUDIT_SPELLING.md の過去節にある40／12／18／25秒は、各バッチの時点の記録として書かれているので、このままでよい。
2. **期限1秒の試験が変更されずに残っている。**
   `test_workflow.py` の `test_late_response_expires_without_a_job_tick` は、締切を現在から1秒後に置き、開始直後の状態が `waiting` であることを主張している。高負荷で開始処理が1秒を超えると失敗し得る。今回の8試行（判定側4・実装者4、最高負荷37.24）では失敗していない。
   なお、2026-12-06付けの D-029（`af60a2b`、判定中に追加された決定）は、期限延長による対症療法に代えて試験環境を分離する方針を定めている。これは今後の方針で、本バッチの受け入れ条件は変えない。
3. **固定値の根拠はローカルのwheel集合である。**
   配布元の公表値との照合はしていない。変異試験は、pipハッシュの否定試験2件（と対照1件）だけである。

## 保存物（`target/checker58/`）

| 区分 | ファイル |
|---|---|
| 依頼・一時領域の確認 | `INSTRUCTION.md`、`temp-filesystems.txt`、`out/toolchain-check.txt`、`out/01-start.txt` |
| 複製と起動 | `out/02-clone.txt`、`out/03-launch-caller.txt`、`out/04-post-caller.txt`、`out/19-end.txt` |
| 判定側の実行記録 | `run-doc.sh`、`run-doc.start`、`run-doc.log`、`run-doc.exit`、`timeline.raw`、`launch48.sh`・`doc-script.sh`・`service-section.sh`・`venv-section.sh`（抜き出し）、`out/14-own-stages.txt` |
| 追加の試行と比較 | `post.sh`、`post.log`、`post/timeline`、`post/service-extra/{plain,bpf}/2/`、`post/o58/`、`post/neg/` |
| トレースの数え直し | `tools/traces.py`、`out/own-manifest.json`、`out/own-traces.json`、`out/21-own-traces.txt`、`out/all-unnamed.json`、`out/product-unnamed.json` |
| fmtの観測 | `fmt-observe58.sh`、`fmt-observation/events.tsv`、`tools/span.py`、`out/18-fmt.txt`、`out/hooktest/` |
| 差分と試験の比較 | `tools/astcmp.py`、`out/10-astcmp.txt`、`tools/links.py`、`out/11-links.txt` |
| 文書再実行・wheel | `tools/replaycmp.py`、`out/17-replay.txt`、`tools/wheelcheck.py`、`out/16-wheel-own.txt`、`out/20-wheel-neg.txt` |
| 実装者の記録の数え直し | `out/impl-manifest.json`、`out/impl-traces.json`、`out/05-impl-traces.txt`、`out/06-impl-stages.txt`、`out/07-impl-fmt.txt`、`out/09-wheel-impl.txt` |
