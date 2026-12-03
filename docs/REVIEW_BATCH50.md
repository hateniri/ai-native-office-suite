# 第50バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-03）

## 対象と検証環境

- 起点は第49バッチの判定記録 `c759ba4`。依頼された対象 HEAD は `d696612c2fde9063c4035ac18c4e419d63d29f6d`。対象は次の3コミット。
  - 指示書 `4a66bde`（15:09:07 UTC）
  - 結果文書の追記・自己検証 `b2d9afe`（18:45:52 UTC）
  - GitHub 反映記録 `d696612`（18:45:57 UTC）
- 本バッチは、第49バッチ判定の留意1〜3と、判定本文の「独立に再計算していない点」（wheel の SHA-256 照合）への対応を文書に追記し、新しいビルド先で再検証したもの。
- 検証の作法は第49バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker50/src` に複製し、`d696612` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書から4つを切り出した。
    - 掲載 `sh` → `doc-script.sh`（`217f80ee…`）
    - サービス区間 → `service-section.sh`（`6786e7f6…`）
    - venv 区間 → `venv-section.sh`（`6db6a4a4…`）
    - 起動コマンド → `launch48.sh`（`20e31b2f…`、`bash -n` で構文エラーなし）
  - 4本とも、第49バッチ判定の切り出しと全バイト一致した。本バッチの文書追記は、末尾の説明文10行だけである。
  - 複製のリポジトリルートから起動コマンドを無改変で1回実行した。
    - 関係する環境変数は未設定で、venv は事前に作らなかった。
    - 実行用コピー `src/target/plugin-audit.Fp3c3fZf` が作られた。`.before` は `before=0`。SHA-256 は `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98` で、実装者・第48〜49バッチと全バイト一致した。
    - 実行後も、複製の `git status --porcelain` は0行だった。
  - 手順の検証ディレクトリは `target/checker50/src/target/batch40-check.8b0aXhWO`。
- 独立性：
  - Cargo ホームは `target/checker50/cargo`。第49バッチ判定用を複写したもの。
  - 一時領域は、手順が作る `product-tmp`・`venv-tmp`・`service-tmp/{plain,bpf}` と、判定用の `own-tmp`。すべて /tank の zfs 上にある。
  - 実装者の `target/batch50/` は、ログ・トレース・スクリプト・`install.json` を読んだだけで、ビルド・製品・venv は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0、CPython 3.14.4。
- 本判定の開始は 18:56:37 UTC。手順は 18:57:31–20:21:51 UTC で、`run-doc.exit` は `rc=0`。

参照：[バッチ指示書](BATCH50_INSTRUCTIONS.md)・[第50バッチ以降の高負荷時の観測・トレース・最終HEAD照合](PLUGIN_AUDIT_SPELLING.md#第50バッチ以降の高負荷時の観測トレース最終head照合)・[第49バッチ以降の完了報告と検証記録](PLUGIN_AUDIT_SPELLING.md#第49バッチ以降の完了報告と検証記録)・[第49バッチ判定](REVIEW_BATCH49.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `c759ba4..d696612` は3コミット・3ファイルで、追加184行・削除0行。<br>内訳：`WORKLOG.md` +140、`docs/BATCH50_INSTRUCTIONS.md` +34、`docs/PLUGIN_AUDIT_SPELLING.md` +10（末尾の新節）。<br>`crates/`（試験を含む）、`services/`（期限値を含む）、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>削除は0行で、過去の記録・掲載コードは不変。`git diff --check` は空。 |
| 工程の直列性・工程数 | **自分の実行**：`timeline` は START／END 22組。内訳は掲載22（従来19と venv 3）、追加0、合計22。<br>・START と END が交互に並び、時刻は単調増加で、重複0件。全工程の終了コードは0。<br>**実装者の再実行**（`recheck-src/…/batch40-check.NFpj4TbC`）：27組。内訳は掲載22と、追加5（`origin50-build`・`origin50-fixed`・`origin50-compare-1..3`）。<br>・16:55:54.7–18:37:19.3 UTC で、重複0件、全工程の終了コードは0。WORKLOG の内訳表と一致した。<br>追加区間の照合も自分で行った。`run.sh`（330行）から78〜108行目（`origin50-fragment.sh` と全バイト一致）を除くと、`assembled.sh`・掲載コマンドの生成物（`c744aff4…`）と全バイト一致した。<br>実装者の初回の中断は、留意1に記す。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先の事前不在（`absent …/batch40-check.8b0aXhWO/target`、18:57:31 UTC）が記録された。<br>`cargo build --locked --workspace` は開始時 load average 3.57、225.11秒、終了コード0。`Compiling` は177行。<br>起点製品は 194.74秒、終了コード0、`Compiling` 176行。<br>実装者の再実行：事前不在 16:55:53.551、281.23秒、177行。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>Clippy（`--workspace --all-targets -- -D warnings`）は 93.38秒・終了コード0で、`warning`／`error` 行は0。<br>実装者のログも同じ（fmt 0 B・該当行0）。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`、`TMPDIR` は `product-tmp`（/tank）。<br>seccomp あり：開始時 6.35、1,563.60秒、終了コード0。**220件成功**・失敗0・無視0。<br>seccomp なし：開始時 5.08、1,448.92秒、終了コード0。**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査関連の単独実行は **23件成功**。<br>実装者の再実行：あり 220／0／0（1,612.12秒）、なし 220／0／0（1,555.14秒）、監査23件。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、自分・実装者の両方式とも **0回**。<br>名前なし行は方式ごとに別に数えた。<br>・自分：あり0行（1,082行）、なし0行（833行）。<br>・実装者の再実行：あり0行（1,084行）、なし0行（835行）。<br>監査関連の単独実行、固定出力、起点比較3回、独自比較3回も、`connect`・`bind`・名前なし行は0。実装者の `origin50-*` も0。 |
| 文書再実行の工程別通信 | 自分の実行：`replay/` は 19:59:29–20:01:16 UTC、`replay-check/` は 20:01:17–20:03:01 UTC。<br>`flags.trace`・`registries.trace`：両組とも0回。<br>`sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛ての `connect` で、`-1 ENOENT`。2組で **72回**。<br>`bind`・名前なし行・IP 宛ての接続は0。<br>各組で、接続元 PID は18個（各2回）。`CLD_EXITED`（`si_status=0`）の子 PID 集合と一致した。<br>実装者の再実行の2組も、36・36回・同じ宛先・PID 集合一致だった。 |
| 文書再実行の出力 | 実行ごとに生成される状態ファイル（`.office-actors.json`・`.office-plugin-registry.sqlite3`）を除く84個を、パスを正規化して SHA-256 で比較した。<br>次の3つで、一覧のダイジェストが `8209279b…` に一致した。<br>・自分の今回（`8b0aXhWO`）<br>・実装者の再実行（`NFpj4TbC`）<br>・第48〜49バッチの各実行 |
| 新規 venv（標準位置） | 自分の実行：<br>・`replay-check/sql` の END は 20:03:01.060 UTC。<br>・`inputs.log` の不在記録は 20:03:01.085 UTC。<br>・`venv-create` の START は 20:03:02.281 UTC。<br>・サービス初回（20:03:19 UTC）より前。<br>`TMPDIR` は `venv-tmp`（/tank）。wheel は絶対パス `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels`。複製内に wheel は0個。<br>`pip check` は「No broken requirements found.」で、終了コード0。<br>トレース（`connect`／`bind`／名前なし）：作成 0／1／0、導入 0／1／0、確認 0／0／0。`bind` はいずれも `::1`。<br>実装者の再実行：不在記録 18:12:22.485 UTC（`replay-check/sql` の END は 18:12:22.443）、同じ wheel ディレクトリ、`pip check` 合格、同じ内訳。 |
| **wheel の SHA-256（独立再計算）** | 自分の `wheel_sha.py` で再計算した。手順は次のとおり。<br>・`install.json` の各 `download_info.url` が `file://` で、指定の wheel ディレクトリ直下の `.whl` を指すことを確かめる。<br>・そのファイル全体の SHA-256 を計算し、`archive_info.hashes.sha256` と比べる。<br>結果：<br>・自分の実行：**照合46件・一致46件・不一致0件**。重複のない46ファイルで、ファイル名一覧のダイジェストは `43c92aa98cd80537`。<br>・実装者の再実行（`NFpj4TbC`）：**46件・一致46・不一致0**。ファイル名一覧は同一。<br>・遡って第49バッチの実装者（`UnP6JywA`）・判定側（`k3tvd6fE`）：どちらも46件・一致46・不一致0。<br>実装者の `wheel-hashes.json`（8キー）と `sha256sum-check.log`（`OK` 46行）とも一致した。<br>導入46件のパッケージ名・バージョンは、`services/workflow-langgraph/requirements.txt` の固定46件と過不足なく一致した。<br>`requirements.txt` は `--hash` を持たないので、期待値の出所は pip の導入記録である（留意4）。<br>自分の venv の `pip freeze` も46行。 |
| サービス回帰 | 手順の全工程と venv 作成の後に、試行別の駆動で実行した。<br>各試行の `python.log` で確認した値：<br>・`sys.executable` は、複製に新規作成した `target/checker50/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、方式別の `service-tmp/plain`・`service-tmp/bpf`。<br>seccomp なし・試行1（20:03:19 UTC 開始、2.91 / 2.82 / 3.33）：**Ran 39 tests、OK**（568.815秒、strace 込み 570.82秒、終了コード0）。<br>seccomp あり・試行1（20:12:51 UTC 開始、3.52 / 3.30 / 3.31）：**Ran 39 tests、OK**（538.321秒、strace 込み 539.45秒、終了コード0）。<br>両方式とも初回で39件全件成功（失敗・エラー・スキップ0）。**再実行は0回**。<br>`result.json` は両方式とも `ran 39`・`passed 39`・`tests_ok: true`・`network_ok: true`・`external 0`・`unresolved 0`。`unnamed` はなし1・あり0（留意2）。<br>実装者の再実行も両方式とも試行1だけで39件成功し、名前なし0だった（なし 3.50 開始・832.101秒、あり 7.05 開始・638.990秒）。 |
| 通信（サービス） | 自分・実装者の両方式とも同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回。<br>unfinished／resumed に分かれた `connect` は、全試行0組。<br>名前なし行は、自分の seccomp なしで1行（22行目）、ほかの3試行は0行。 |
| Unix ソケット宛先の確認 | 自分・実装者の再実行の各実ファイルで、`AF_UNIX` は **88行**。内訳はサービス16（8＋8）と文書72（36＋36）。<br>すべてが `connect(…{sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` で、それ以外の Unix 宛先は **0件**。<br>全トレースの IP 宛先は `127.0.0.1`（52行）と `::1`（38行）だけ。外部接続は **0回**。<br>実装者の `unix-destinations.tsv` は見出し＋88行で、nscd 以外は0行。<br>実装者の `target/batch50/runner.sock` は、駆動用 tmux の制御ソケットである。どのトレースにも現れない。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` の `content_hash` を直接読んでも一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`<br>実装者の `fixed`・`origin50-fixed` も同じ値だった。 |
| 公開ツール・レジストリ | `--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。<br>全60項目のうち `x_implemented` が真のものは34件。プラグイン無しの `tools/list` も34件。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に、独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じる同期実装）で同じ2バイナリを3回比較した。3回とも `equal=True`、**33,478 B**、SHA-256 同一。トレースの `connect`・`bind`・名前なし行は0。<br>実装者の `compare-1..3`・`origin50-compare-1..3`（指定起点 `c759ba4`）の6本も、すべて同じバイト数と SHA-256 だった。 |
| GitHub 反映（最終 HEAD の三者一致） | 判定開始時（18:56:37 UTC）と全工程の終了後（20:23:29 UTC）のどちらでも、次の3つが `d696612c2fde9063c4035ac18c4e419d63d29f6d` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点とも0行（クリーン、本ファイル作成前）だった。<br>判定中の追加コミットはなかった。<br>実装者の `target/batch50/push-verification.json` も、実装 `b2d9afe`（18:45:57 UTC）と反映 `d696612`（18:46:01 UTC、三者一致、porcelain 空）を記録している。新節の規則どおりである。 |

## 本バッチの中身

### 仕様適合（作業内容1〜5）

追記は結果文書の末尾の新節「第50バッチ以降の高負荷時の観測・トレース・最終HEAD照合」（10行）だけで、既存行の変更・削除はない。

- **作業内容1（高負荷時の観測の位置づけ）**：次のことを書いている。
  - 第49バッチ判定側の 27.09・21.81、実装者の 20.04 を、開始時の標本として引用している。
  - 締切・応答期限の余裕はこれらから求められない。
  - 再実行経路は第47バッチの制御試験でしか確認していない。
  - 40秒・12秒・18秒・25秒を維持する。
  - 値は第49バッチ判定の記載と一致する。`services/`・`crates/` の差分は0行である。
- **作業内容2（名前なし行の新類型）**：第49バッチ実装者の 310行目 `722471 ???( <detached ...>`（同じ PID の行はこれだけ）と、それ以外が0行だったことを正しく引用し、方式ごとの別計数を明記している。
- **作業内容3（最終 HEAD 照合の置き場所）**：次のことを明記している。
  - 最終 HEAD の照合結果は、そのコミットに書き足すと HEAD が変わる。そのため Git 管理外の `push-verification.json` と完了報告に置く。
  - チェッカーは、判定の開始時と終了後に独立に照合する。
  - 本判定もそのとおりに照合した（上表）。
- **作業内容4（wheel ハッシュ照合）**：WORKLOG に、照合46件・一致46件・不一致0件と、その保存先（`wheel-hashes.json`・`sha256sum-check.log`）を記録している。本判定は、これを自分のスクリプトで独立に再計算し、同じ結果を得た。
- **作業内容5（直列の再検証）**：満たしている。実装者は初回が中断したが、新しい複製で全体ビルドから直列にやり直した（留意1）。判定側も満たしている。

### 実装者の自己検証の読み取り

実装者の保存ログを読み、自分の `verify.sh` で数え直した。WORKLOG の数値はすべて一致した。

- 一致した項目：
  - ビルド・製品・監査・サービスの所要秒と開始時負荷
  - トレース22本の計数
  - SQL の PID 集合
  - venv の不在時刻
  - `result.json`
  - 実行用コピー（`plugin-audit.YyLN0PFz`、`before=0`、`c744aff4…`）
  - 追加区間の除外照合
- WORKLOG の「生トレース19本」は、venv の3本を除いた数で、正しい。

## 指摘・留意（判定を変えないもの）

1. **実装者の初回実行が途中で止まり、新しい複製で全体をやり直している。** WORKLOG に経緯が書かれており、保存物で裏づけが取れた。
   - 初回（`target/batch50/src/…/batch40-check.UBujOBYB`）は、START 18・END 17 だった。
     - 終了した17工程（掲載12＋追加5）の終了コードはすべて0。
     - 製品は両方式とも220件成功。`connect`・`bind` は0回、ビルドは 294.13秒。
     - 名前なし行は、seccomp ありの898行目 `3407411 ???( <unfinished ...>` の1行。同じ PID の次の記録は900行目の `SIGKILL`。
   - 18工程目 `replay/registries`（16:39:57 UTC 開始）で、起動セッションが終了コード143で停止した。駆動全体の終了コードは残っていない（`interrupted/session.json`）。
   - この実行の最後の書き込みは 16:40:49 UTC である。再実行用の複製確認（16:48:24 UTC）と全体ビルド開始（16:55:54 UTC）より前で、時間の重なりはない。
   - 再実行は、新規複製（`4a66bde`）・新規ビルド先・`before=0` で、全体ビルドから全27工程を直列に終えている。中断した実行の記録は手を加えずに保存されている。
   - 受け入れ条件は再実行の記録で満たされている。ただし今後は、中断が起きたときに、その原因（外部からのセッション終了か否か）も分かる範囲で記録することが望ましい。
2. **サービスのトレースに名前なし行が1行出た。**
   - 自分の seccomp なし・試行1の22行目 `871118 ???( <unfinished ...>` である。
     - 同じ PID の記録は、21行目の `bind(::1) = 0`（名前付きで計数済み）、この行、25行目の `+++ killed by SIGKILL +++` だけ。
     - 親は26行目で `CLD_KILLED` を受けている。
   - 製品トレースで既出の「`unfinished` の直後に同じ PID の `SIGKILL` だけが続く型」が、サービス側に出たものである。名前付きの `connect`・`bind` ではない。
   - 集計関数は `unnamed: 1` を別計数したうえで `network_ok: true` を返しており、規則どおりである。名前付きの件数（30・22）も変わらない。
3. **再実行の経路は、今回も実地では通っていない。**
   - 今回の自分のサービス開始時負荷は 2.91・3.52 と低かった。実装者の seccomp ありは、1分 7.05・5分 16.97 だった。
   - 第49バッチ判定留意1と新節の記述どおり、高負荷時の締切・応答期限は引き続き後続の確認事項とする。
4. **wheel ハッシュの期待値の出所。**
   - `requirements.txt` は版の固定だけで `--hash` を持たない。照合の期待値は、pip の導入記録（`install.json`）の `archive_info.hashes.sha256` である。
   - 今回の照合は、元ファイルの内容と導入記録の一致、つまり導入時に使われたファイルが変わっていないことを示す。
   - wheel そのものの出所（配布元のハッシュ）との照合は範囲外である。必要なら `requirements.txt` に `--hash` を付ける案を後続で検討できる。
5. **判定側の一時領域の容量。**
   - 判定実行の終了時、Claude Code の一時ディレクトリ（`/tmp/claude-1000`、tmpfs）の容量上限で、背景実行の出力ファイルへの書き込みが失敗した。その結果、背景タスクは終了コード1と報告された。
   - 手順の記録はすべて /tank 上にあり、`run-doc.exit` は `rc=0`、`timeline` の全22工程も終了コード0である。判定結果には影響しない。
   - 以後の集計出力は /tank 上の `target/checker50/*.txt` に置いた。
6. **変異試験・独自プローブは行っていない。**
   - 本バッチは製品コード・試験コードの変更が0行のため。
   - 判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker50/` にある。

- `doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`：結果文書から切り出した掲載 `sh`、サービス区間、venv 区間、起動コマンド。
- `run-doc.sh`：Cargo ホームを指定し、関係する環境変数を外して、`launch48.sh` を複製のリポジトリルートで起動するだけの駆動部。記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `verify.sh`：検証ディレクトリを読み取り専用で数え直す集計スクリプト。第49バッチ判定用と同じものである。自分・実装者の両実行の結果は `verify-own.txt` などに残した。
- `wheel_sha.py`：`install.json` の全 wheel について、URL の範囲を確かめ、SHA-256 を独立に再計算するスクリプト。結果は `wheel-own.txt`。
- `replay-hash.sh`：第46バッチ判定の文書再実行出力の比較スクリプトを、出力先を /tank に変えて複写したもの。
- `src/`：`d696612` の複製。
  - `src/target/batch40-check.8b0aXhWO/` が手順の検証ディレクトリ。
  - `src/target/plugin-audit.Fp3c3fZf` とその `.before` が実行用コピー。
  - `src/target/batch18/venv` が、手順が新規作成した venv。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較。
- `unnamed.txt`：留意2の名前なし行と、同じ PID の全記録の抜き出し。
- `final.txt`・`diag*.txt`：終了後の照合結果と、一時領域の状況の記録。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・作業ツリーの状態と開始時刻。
