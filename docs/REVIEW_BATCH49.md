# 第49バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-03）

## 対象と検証環境

- 起点は第48バッチの判定記録 `de70805`。依頼された対象 HEAD は `949b65af56b5d5dbac7a279392a1fef5f6fa80fd`。対象は次の3コミット。
  - 指示書 `f9783d1`（10:36:26 UTC）
  - 結果文書の追記と自己検証 `4f7aa3a`（12:45:53 UTC）
  - GitHub 反映記録 `949b65a`（12:45:57 UTC）
- 本バッチは、第48バッチ判定の留意1〜4への対応を文書に追記し、新しいビルド先で再検証したもの。
- 検証の作法は第48バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker49/src` に複製し、`949b65a` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書から4つを切り出した。
    - 掲載 `sh` ブロック → `doc-script.sh`（SHA-256 `217f80ee…`）
    - 第47バッチのサービス区間 → `service-section.sh`（`6786e7f6…`）
    - 第48バッチの venv 区間 → `venv-section.sh`（`6db6a4a4…`）
    - 起動コマンド → `launch48.sh`（`20e31b2f…`、`bash -n` で構文エラーなし）
  - 4本とも、第48バッチ判定の切り出しと全バイト一致した。本バッチの文書追記は、末尾の説明文だけである。
  - 複製のリポジトリルートから起動コマンドを無改変で1回実行した。
    - `CARGO_TARGET_DIR`・`TMPDIR`・`REPEAT_DOC_REPLAY`・`OBSERVE_STDIO_EOF`・`OFFICE_AUDIT_WHEELS` は未設定で、手順の既定値に任せた。
    - venv は事前に作らず、手順の venv 区間が作成した。
    - 実行用コピー `src/target/plugin-audit.IlPYxMBT` が作られた。`.before` は `before=0`。SHA-256 `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98` は、実装者の `plugin-audit.eowz2DdN`・第48バッチの両実行と全バイト一致した。
    - 実行後も、複製の `git status --porcelain` は0行だった。
  - 手順の検証ディレクトリは `target/checker49/src/target/batch40-check.k3tvd6fE`。
    - ビルド先はその下の `target`。
    - 起点製品はその下の `baseline-target`（`ccbfad0`）。
- 独立性：
  - Cargo ホームは `target/checker49/cargo`。第48バッチ判定用を複写したもの。
  - 一時領域は、手順が作る `product-tmp`・`venv-tmp`・`service-tmp/{plain,bpf}` と、判定用の `own-tmp`。すべて /tank の zfs 上にある。
  - 実装者の `target/batch49/` は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0、CPython 3.14.4。
- 本判定の開始は 12:47:41 UTC。手順は 12:48:50–14:48:50 UTC で、`run-doc.exit` は `rc=0`。

参照：[バッチ指示書](BATCH49_INSTRUCTIONS.md)・[第49バッチ以降の完了報告と検証記録](PLUGIN_AUDIT_SPELLING.md#第49バッチ以降の完了報告と検証記録)・[第48バッチ以降の再実行](PLUGIN_AUDIT_SPELLING.md#第48バッチ以降の再実行)・[第48バッチ判定](REVIEW_BATCH48.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `de70805..949b65a` は3コミット・3ファイルで、追加186行・削除0行。<br>内訳：`WORKLOG.md` +137（`4f7aa3a` で131、`949b65a` で6）、`docs/BATCH49_INSTRUCTIONS.md` +35、`docs/PLUGIN_AUDIT_SPELLING.md` +14（末尾の新節「第49バッチ以降の完了報告と検証記録」）。<br>`crates/`（試験を含む）、`services/`（期限値を含む）、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>削除は0行で、過去の記録・掲載 `sh`・Bash 区間・掲載 SQL は不変。`git diff --check` は空。 |
| 工程の直列性・工程数 | **自分の実行**：`timeline` は START／END 22組。内訳は掲載22（従来19と venv 3）、追加0、合計22。<br>・START と END が交互に並び、時刻は単調増加で、重複0件。全工程の終了コードは0。<br>**実装者の実行**（`UnP6JywA`）：27組。内訳は掲載22と、追加5（`origin49-build`・`origin49-fixed`・`origin49-compare-1..3`）。<br>・10:45:39.7–12:38:36.3 UTC で、重複0件、全工程の終了コードは0。WORKLOG の内訳表と一致した。<br>追加区間の照合も自分で行った。実装者の `run.sh`（330行）から78〜108行目（31行で、`origin49-fragment.sh` と全バイト一致）を除くと、`assembled.sh`・掲載コマンドの生成物（`c744aff4…`）と全バイト一致した。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先の事前不在（`absent …/batch40-check.k3tvd6fE/target`、12:48:49 UTC）が記録された。<br>`cargo build --locked --workspace` は開始時 load average 12.06、320.30秒、終了コード0。`Compiling` は177行。<br>起点製品は 429.14秒、終了コード0、`Compiling` 176行。<br>実装者：事前不在 10:45:38.572、209.97秒、177行。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は 142.10秒・終了コード0で、`warning`／`error` 行は0。<br>実装者のログも、fmt 0 B・Clippy の該当行0だった。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`、`TMPDIR` は `product-tmp`（/tank）。<br>seccomp あり：開始時 12.29、1,455.65秒、終了コード0。**220件成功**・失敗0・無視0。<br>seccomp なし：開始時 2.81、2,173.03秒、終了コード0。**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査関連の単独実行（`plugin_row_audit_`）は **23件成功**（開始時 17.32）。<br>実装者：あり 220／0／0（1,470.27秒）、なし 220／0／0（2,207.36秒）、監査23件。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、自分・実装者の両方式とも **0回**。<br>名前なし行は方式ごとに別に数えた。<br>・自分：seccomp あり0行（1,085行）、なし0行（836行）。<br>・実装者：seccomp あり1行（310行目 `722471 ???( <detached ...>`、同じ PID の行はほかにない）、なし0行。名前付きの呼び出しではない。<br>監査関連の単独実行、固定出力、起点比較3回、独自比較3回も、`connect`・`bind`・名前なし行は0。実装者の `origin49-*` も0。 |
| 文書再実行の工程別通信 | 自分の実行：`replay/` は 14:11:58–14:14:47 UTC、`replay-check/` は 14:14:48–14:17:40 UTC。<br>`flags.trace`・`registries.trace`：両組とも0回。<br>`sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛ての `connect` で、`-1 ENOENT`。2組で **72回**。<br>`bind`・名前なし行・IP 宛ての接続は0。<br>各組で、接続元 PID は18個（各2回）。`CLD_EXITED`（`si_status=0`）の子 PID 集合と一致した。<br>実装者の2組も、36・36回・同じ宛先・PID 集合一致だった。 |
| 文書再実行の出力 | 実行ごとに生成される状態ファイル（`.office-actors.json`・`.office-plugin-registry.sqlite3`）を除く84個を、パスを正規化して SHA-256 で比較した。<br>次の3つで、一覧のダイジェストが `8209279b…` に一致した。<br>・自分の今回（`k3tvd6fE`）<br>・実装者の今回（`UnP6JywA`）<br>・第48バッチ判定（`cFCstB0X`）<br>`flags.log` の4行と、SQL 18本の実行行も両組で揃っていた。 |
| 新規 venv（標準位置） | 自分の実行：<br>・`replay-check/sql` の END は 14:17:40.079 UTC。<br>・`venv-setup/inputs.log` の不在記録は 14:17:40.167 UTC。<br>・`venv-create` の START は 14:17:41.651 UTC。<br>・サービス初回（14:18:08 UTC）より前。<br>`TMPDIR` は `venv-tmp`（/tank の zfs）。wheel は絶対パス `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels`。複製内に wheel は0個。<br>`install.json` の導入46件は、すべて上記ディレクトリの `file://` URL だった。<br>`pip check` は「No broken requirements found.」で、終了コード0。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致した。<br>トレース（`connect`／`bind`／名前なし）：作成 0／1／0、導入 0／1／0、確認 0／0／0。`bind` はいずれも `::1`。<br>実装者：不在記録 12:08:27.656 UTC（`replay-check/sql` の END は 12:08:27.627）、46件すべてが同じ wheel ディレクトリ、`pip check` 合格、トレースは同じ内訳。 |
| サービス回帰 | 手順の全工程と venv 作成の後に、試行別の駆動で実行した。<br>各試行の `python.log` で確認した値：<br>・`sys.executable` は、複製に新規作成した `target/checker49/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、方式別の `service-tmp/plain`・`service-tmp/bpf`。<br>seccomp なし・試行1（14:18:08 UTC 開始、**27.09 / 25.53 / 21.80**）：**Ran 39 tests、OK**（unittest 851.429秒、strace 込み 854.56秒、終了コード0）。<br>seccomp あり・試行1（14:32:24 UTC 開始、**21.81 / 22.62 / 24.78**）：**Ran 39 tests、OK**（unittest 982.129秒、strace 込み 984.93秒、終了コード0）。<br>両方式とも初回で39件全件成功（失敗・エラー・スキップ0）。**再実行は0回**（試行ディレクトリは各方式 `1` のみ）。<br>`result.json` は両方式とも `ran 39`・`passed 39`・`tests_ok: true`・`network_ok: true`・`external 0`・`unresolved 0`・`unnamed 0`。<br>実装者も両方式とも試行1だけで39件成功した（plain 開始時 2.81、815.039秒。bpf 開始時 20.04、967.964秒）。`result.json` は同じ値だった。 |
| 通信（サービス） | 自分・実装者の両方式とも同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回。<br>名前なし行は、方式ごとに別に数えて全試行0行。<br>unfinished／resumed に分かれた呼び出しは、全試行0組。<br>自分の seccomp ありのトレースは284行で、ほかの3本（282行）より2行多い。差は子の `SIGKILL` 終了の記録（`+++ killed by SIGKILL +++` 35行、なしは33行）で、名前付き呼び出しの件数は変わらない。 |
| Unix ソケット宛先の確認 | 自分・実装者の各実ファイル（記号リンクは除外）で、`AF_UNIX` は **88行**。内訳はサービス16（8＋8）と文書72（36＋36）。<br>すべてが `connect(…{sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` で、それ以外の Unix 宛先は **0件**。<br>全トレースの IP 宛先は `127.0.0.1`（52行）と `::1`（38行）だけ。外部接続は **0回**。<br>実装者の `unix-destinations.tsv` は見出し＋88行で、nscd 以外は0行。生トレースを数え直した結果と一致した。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` の `content_hash` を直接読んでも一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`<br>実装者の `fixed`・`origin49-fixed` も同じ値だった。 |
| 公開ツール・レジストリ | `--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。<br>全60項目のうち `x_implemented` が真のものは34件。プラグイン無しの `tools/list` も34件。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に、独自の `compare39.py`（ID 2〜6 がそろってから stdin を閉じる同期実装）で同じ2バイナリを3回比較した。3回とも `equal=True`、**33,478 B**、SHA-256 同一。トレースの `connect`・`bind`・名前なし行は0。<br>実装者の `compare-1..3`・`origin49-compare-1..3`（指定起点 `de70805`）の6本も、すべて同じバイト数と SHA-256 だった。 |
| GitHub 反映 | 判定開始時（12:47:41 UTC）と全工程の終了後（14:51:27 UTC）のどちらでも、次の3つが `949b65af56b5d5dbac7a279392a1fef5f6fa80fd` で一致した。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>作業ツリーは両時点とも0行（クリーン、本ファイル作成前）だった。<br>依頼の対象 HEAD は反映記録コミットを含む最終 HEAD で、判定中の追加コミットはなかった。新規則の (a)〜(c) どおりである。<br>実装者の `target/batch49/push-verification.json` も、実装 `4f7aa3a`（12:45:57 UTC）と反映 `949b65a`（12:46:00 UTC、三者一致、porcelain 空）を記録している。 |

## 本バッチの中身

### 仕様適合（作業内容1〜4）

追記は結果文書の末尾の新節「第49バッチ以降の完了報告と検証記録」（14行）だけで、既存行の変更・削除はない。

- **作業内容1（判定依頼前の GitHub 反映の完結）**：次の順序を明記している。
  1. 実装をコミット・push する。
  2. 反映記録を別コミットにして push する。
  3. 三者の完全ハッシュ一致と porcelain 0行を確かめてから判定を依頼する。対象には反映記録を含む最終 HEAD を記す。
  - 本バッチ自身もこの順で締めており、判定開始時点で三者一致・クリーンだった（上表）。
- **作業内容2（工程数の内訳）**：同じ工程名の START／END を1組と数え、掲載・追加・合計を分け、追加区間を除いた全文が掲載コマンドの生成物と一致するかを記録する、と明記している。
  - 文書中の第48バッチの数値（判定側22＝19＋3、実装者27＝22＋5、除外後の全バイト一致）は、第48バッチ判定の実測と一致する。
  - 本バッチの WORKLOG も、22＋5＝27の表で記録している。照合結果は上表のとおり、自分の再計算で一致した。
- **作業内容3（高負荷時の確認状況の引き継ぎ）**：
  - (a) 再実行経路は第47バッチの制御試験でしか確認していない、と書いている。高負荷下で確認できたとは書いていない。
  - (b) 第48バッチ判定の名前なし2行（901・1020行目、それぞれ904・1022行目の `SIGKILL` 終了）を正しく引用し、方式ごとの別計数を続けるとしている。
  - (c) 40秒・12秒・18秒・25秒の期限値を維持すると書いている。`services/`・`crates/` の差分も0行である。
- **作業内容4（直列の再検証）**：実装者・判定とも満たしている（上表）。
  - 実装者は新規複製で `before=0` を記録した。
  - venv は標準位置で作成された。
  - Unix 宛先88件をすべて控え、nscd 以外は0件だった。

### 実装者の自己検証の読み取り

実装者の保存ログ（`target/batch49/src/target/batch40-check.UnP6JywA` と `target/batch49/`）を読み、自分の `verify.sh` で数え直した。WORKLOG の数値はすべて一致した。

- 一致した項目：
  - ビルド・製品・監査・サービスの所要秒と開始時負荷
  - トレース22本の `connect`／`bind`／名前なし
  - 名前なし1行の位置（310行目、PID 722471）
  - SQL の PID 集合
  - venv の不在時刻
  - `result.json`
  - 実行用コピーのハッシュ
- WORKLOG の「生トレース19本」は、venv の3本を除いた数で、正しい。
- 実装者の複製は `f9783d1` のままである。起動コマンドは作業リポジトリ側の文書から切り出したと記録されている。
  - 複製と最終 HEAD の差は、文書末尾の説明文と WORKLOG だけである。
  - 切り出した4本が全バイト同一であることは本判定で確認したので、結果に影響はない。
- 本判定で独立に再計算していない点が1つある。「pip の記録にある全 wheel の SHA-256 を元ファイルと照合した」は、実装者の記録を読んだだけである。本判定では、`install.json` の URL が全件固定 wheel ディレクトリであることの確認と、`pip freeze` の全行一致・`pip check` で代えた。

## 指摘・留意（判定を変えないもの）

1. **判定側のサービス回帰は、高い負荷の下で両方式とも初回で通った。ただし、再実行経路は今回も実地では通っていない。**
   - 判定の開始時1分 load average は、seccomp なし 27.09、あり 21.81 だった（15分値は 21.80・24.78）。実装者の seccomp ありは 20.04 だった。
   - これは高負荷時に通った観測例を1つずつ加えるものである。開始時の標本にすぎず、締切・応答期限の余裕を示すものではない。
   - 第26バッチ留意2・第38バッチ判定留意1・第46〜48バッチ判定の高負荷時の確認は、引き続き後続の確認事項とする。
   - 失敗後の方式別再実行は、依然として第47バッチの制御試験でしか確認されていない。
2. **製品トレースの名前なし行。**
   - 今回は、実装者の seccomp ありに `???( <detached ...>` が1行あった（同じ PID の行はほかにない）。判定側は両方式とも0行だった。
   - 型は第46バッチと同じで、名前付きの `connect`・`bind` ではない。従来どおり別計数とした。
3. **最終 HEAD の照合結果は、性質上その HEAD のコミットには入らない。**
   - `949b65a` の反映欄は、実装コミット `4f7aa3a` の照合を記すものである。最終 HEAD 自体の三者一致は、Git 管理外の `push-verification.json` と完了報告に置かれている。
   - 規則の文面どおりであり、本判定も開始時・終了後に同じ一致を確かめたので、判定は変えない。
4. **変異試験・独自プローブは行っていない。**
   - 本バッチは製品コード・試験コードの変更が0行のため。
   - 判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker49/` にある。

- `doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`：結果文書から切り出した掲載 `sh`、サービス区間、venv 区間、起動コマンド。
- `run-doc.sh`：Cargo ホームを指定し、関係する環境変数を外して、`launch48.sh` を複製のリポジトリルートで起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `verify.sh`：検証ディレクトリを読み取り専用で数え直す集計スクリプト。自分と実装者の両実行に使った。
  - 数える項目：工程の対、ビルド・試験件数、トレースの各計数、宛先、`result.json`、SQL の PID、venv、固定出力・比較。
- `src/`：`949b65a` の複製。
  - `src/target/batch40-check.k3tvd6fE/` が手順の検証ディレクトリ。
  - `src/target/plugin-audit.IlPYxMBT` とその `.before` が実行用コピー。
  - `src/target/batch18/venv` が、手順が新規作成した venv。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・作業ツリーの状態と開始時刻。
- 文書再実行の出力比較には、第46バッチ判定の `target/checker46/replay-hash.sh` を使った。
