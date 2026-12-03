# 第48バッチ 独立チェッカー判定

**最終判定　OK**（2026-12-03）

## 対象と検証環境

- 起点は第47バッチの判定記録 `67ff7ce`。依頼された対象は HEAD `bedf715`。
  - 指示書 `cb19ed8`（05:55:47 UTC）
  - 結果文書の追記と自己検証 `bedf715`（08:16:00 UTC）
- 判定の途中で push 記録 `46f6b36`（08:25:43 UTC）が追加された。
  - 中身は `WORKLOG.md` への4行の追記（「第48バッチの GitHub 反映」）だけである。
  - 受け入れ条件の「GitHub 反映」に関わるため、本判定の範囲に含めた（後述の留意1）。
- 本バッチの中身は次の4つ。
  - Unix ソケットの宛先を人が確かめる規則。
  - venv を作る位置の明文化。
  - 組み立てコピーの扱いの明文化。
  - 新しいビルド先での直列の再検証。
- 検証の作法は第47バッチ判定と同じ。
  - 作業リポジトリを `git clone --no-local` で `target/checker48/src` に複製し、`bedf715` をチェックアウトした。複製直後に `target/` は存在せず、`git status` は0行だった。
  - 結果文書から次の4つを切り出した。
    - 掲載 `sh` ブロック → `doc-script.sh`。SHA-256 は `217f80ee…` で、第46・47バッチ判定と同じ。
    - 第47バッチのサービス区間 → `service-section.sh`。SHA-256 は `6786e7f6…` で、第47バッチ判定の切り出しと全バイト一致した。
    - 第48バッチの venv 区間 → `venv-section.sh`。SHA-256 は `6db6a4a4…`。
    - 新節の起動コマンド（heredoc `ASSEMBLE48`）→ `launch48.sh`。SHA-256 は `20e31b2f…`。`bash -n` で構文エラーはなかった。
  - 新節の指示どおり、複製のリポジトリルートから起動コマンドを無改変で1回実行した。
    - `OFFICE_AUDIT_WHEELS`・`REPEAT_DOC_REPLAY`・`OBSERVE_STDIO_EOF`・`TMPDIR`・`CARGO_TARGET_DIR` は未設定で起動し、手順の既定値に任せた。
    - venv は事前に作っていない。手順の venv 区間が作成した。
    - 実行用コピー `src/target/plugin-audit.hFDVlNtp` が作られた。`.before` は `before=0`。SHA-256 `c744aff4f7ee226ccd3794079a6d3a7a3fae64eeb4a30062e7b612a3fecd6b98` は、実装者の `plugin-audit.RkLVdSA8` と WORKLOG の記載に一致した。
    - コピーが残った状態でも、複製の `git status --porcelain` は0行だった。
  - 手順の検証ディレクトリは `target/checker48/src/target/batch40-check.cFCstB0X`。
    - ビルド先はその下の `target`。
    - 起点製品はその下の `baseline-target`（`ccbfad0`）。
- 独立性：
  - Cargo ホームは `target/checker48/cargo`。自分の第47バッチ判定用を複写したもの。
  - 一時領域は手順が作る `product-tmp`・`venv-tmp`・`service-tmp/{plain,bpf}` と、判定用の `own-tmp`。すべて /tank の zfs 上にある。
  - 実装者の `target/batch48/` は、ログ・トレース・スクリプトを読んだだけで、ビルド・製品・venv は使っていない。
- ツールチェーンは cargo 1.100.0、rustc 1.100.0、CPython 3.14.4。
- 本判定の開始は 08:17:35 UTC。手順は 08:18:36–10:25:55 UTC で、`run-doc.exit` は `rc=0`。

参照：[バッチ指示書](BATCH48_INSTRUCTIONS.md)・[第48バッチ以降の再実行](PLUGIN_AUDIT_SPELLING.md#第48バッチ以降の再実行)・[サービス回帰の初回と再実行](PLUGIN_AUDIT_SPELLING.md#サービス回帰の初回と再実行)・[第47バッチ判定](REVIEW_BATCH47.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `67ff7ce..bedf715` は2コミット・3ファイルで、追加229行・削除0行。<br>内訳：`WORKLOG.md` +125、`docs/BATCH48_INSTRUCTIONS.md` +32、`docs/PLUGIN_AUDIT_SPELLING.md` +72。<br>続く `46f6b36` は `WORKLOG.md` の+4行だけ。<br>`crates/`（試験を含む）、`services/`（期限値を含む）、`tests/`、`Cargo.toml`・`Cargo.lock`、`docs/schemas` の差分は0行。<br>削除行は0で、掲載 `sh`・第47バッチの2区間・掲載 SQL は不変。`git diff --check` は空。 |
| 工程の直列性 | **自分の実行**：`timeline` は START／END 22組。<br>・内訳は掲載19（製品・比較・文書2組の17と、サービス2方式）に、venv の作成・導入・確認の3を加えたもの。<br>・START と END が交互に並び、時刻は単調増加で、重複0件。全工程の終了コードは0。<br>**実装者の実行**（`EWyyWoOi`）：27組。<br>・内訳は掲載19、指定起点 `67ff7ce` との比較5、venv 3。<br>・06:05:41.9–08:05:16.8 UTC で、重複0件、全工程の終了コードは0。<br>・`target/batch48/exit` は0。<br>・WORKLOG の「全27工程」と一致した。 |
| 新しいビルド先での全体ビルド | 手順の `build-target.before` に、ビルド先の事前不在（`absent …/batch40-check.cFCstB0X/target`、08:18:35 UTC）が記録された。<br>`cargo build --locked --workspace` は開始時 load average 12.52、322.08秒、終了コード0。`Compiling` は177行。<br>起点製品は 406.45秒、終了コード0、`Compiling` 176行。<br>実装者：事前不在 06:05:40.770、195.48秒、177行。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。<br>`cargo clippy --locked --workspace --all-targets -- -D warnings` は 147.97秒・終了コード0で、`warning`／`error` 行は0。<br>実装者のログも、fmt 0 B・Clippy の該当行0だった。 |
| 製品試験 | `CARGO_BUILD_JOBS=1`・`RUST_TEST_THREADS=1`、`TMPDIR` は `product-tmp`（/tank）。<br>seccomp あり：開始時 8.50、2,438.33秒、終了コード0。**220件成功**・失敗0・無視0。<br>seccomp なし：開始時 13.26、2,132.33秒、終了コード0。**220件成功**・失敗0・無視0。<br>件数は、どちらも18個の `test result` 行の合計。<br>監査関連の単独実行（`plugin_row_audit_`）は **23件成功**。<br>実装者：あり 220／0／0（2,182.58秒）、なし 220／0／0（1,863.38秒）、監査23件。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は、両方式とも **0回**。対象は自分と実装者の両方。<br>名前なし行は方式ごとに別に数えた。<br>・自分の seccomp あり：2行（1,087行中の901行目 `209764 ???( <unfinished ...>`、1020行目 `237713 ???( <unfinished ...>`）。どちらも同じ PID の次の行が `+++ killed by SIGKILL +++` で、その PID の行はほかにない。名前付きの呼び出しではない（第46バッチ判定と同じ型）。<br>・自分の seccomp なし：0行（834行）。<br>・実装者：両方式とも0行。<br>監査関連の単独実行、固定出力、起点比較3回、独自比較3回は、`connect`・`bind`・名前なし行がいずれも0。実装者の指定起点比較（`origin48-*`）も0。 |
| 文書再実行の工程別通信 | 自分の実行：`replay/` は 09:56:17–10:00:22 UTC、`replay-check/` は 10:00:23–10:04:04 UTC。<br>`flags.trace`・`registries.trace`：両組とも0回。<br>`sql.trace`：両組とも **36回**。すべて `AF_UNIX /var/run/nscd/socket` 宛ての `connect` で、`-1 ENOENT`。2組で **72回**。<br>`bind`・名前なし行・IP 宛ての接続は0。<br>各組で、接続元 PID は18個（各2回）。`CLD_EXITED`（`si_status=0`）の子 PID 集合と一致した。<br>実装者の2組も、36・36回・同じ宛先・PID 集合一致だった。 |
| 文書再実行の出力 | 実行ごとに生成される状態ファイル（`.office-actors.json`・`.office-plugin-registry.sqlite3`）を除く84個を、パスを正規化して SHA-256 で比較した。<br>次の3つで、一覧のダイジェストが `8209279b…` に一致した。<br>・自分の今回（`cFCstB0X`）<br>・実装者の今回（`EWyyWoOi`）<br>・第47バッチ判定（`TIebLJ2O`）<br>`flags.log` の4行（`-9223372036854775809` から `1e+400` まで）と、SQL 18本の実行行も両組で揃っていた。 |
| 新規 venv | 手順の venv 区間が、文書2組目の SQL の後に作成した。<br>・`replay-check/sql` の END は 10:04:04.869 UTC。<br>・`venv-setup/inputs.log` の不在記録は 10:04:04.916 UTC。<br>・`venv-create` の START は 10:04:06.175 UTC。<br>・サービス初回（10:04:27 UTC）より前。<br>指示書の標準位置（`replay-check/sql` の後、サービス初回の前）どおりだった。<br>`TMPDIR` は `venv-tmp`（/tank の zfs）。wheel は絶対パス `/tank/userdata/projects/ai-native-office-suite/target/batch18/wheels`。複製内に wheel は0個。<br>`install.json` の導入46件は、すべて上記ディレクトリの `file://` URL だった。<br>`pip check` は「No broken requirements found.」で、終了コード0。<br>`pip freeze` は46行で、共有の `target/batch18/venv` と全行一致した。<br>トレース（`connect`／`bind`／名前なし）：作成 0／1／0、導入 0／1／0、確認 0／0／0。`bind` はいずれも `::1`。<br>実装者：不在記録 07:38:45.19 UTC（`replay-check/sql` の END は 07:38:45.175）、46件すべてが同じ wheel ディレクトリ、`pip check` 合格、トレースは同じ内訳。 |
| サービス回帰 | 手順の全工程と venv 作成の後に、試行別の駆動で実行した。<br>各試行の `python.log` で確認した値：<br>・`sys.executable` は、複製に新規作成した `target/checker48/src/target/batch18/venv/bin/python`。<br>・`tempfile.gettempdir()` は、方式別の `service-tmp/plain`・`service-tmp/bpf`。<br>seccomp なし・試行1（10:04:27 UTC 開始、3.93 / 5.32 / 7.90）：**Ran 39 tests、OK**（unittest 637.001秒、strace 込み 639.50秒、終了コード0）。<br>seccomp あり・試行1（10:15:08 UTC 開始、3.75 / 3.97 / 5.84）：**Ran 39 tests、OK**（unittest 644.972秒、strace 込み 646.52秒、終了コード0）。<br>両方式とも初回で39件全件成功（失敗・エラー・スキップ0）。**再実行は0回**（試行ディレクトリは各方式 `1` のみ）。<br>`result.json` は両方式とも `ran 39`・`passed 39`・`tests_ok: true`・`network_ok: true`・`external 0`・`unresolved 0`・`unnamed 0`。<br>実装者も両方式とも試行1だけで39件成功し、`result.json` は同じ値だった（開始時は plain 4.60 / 5.11 / 5.57、bpf 6.34 / 6.20 / 5.71）。 |
| 通信（サービス） | 自分・実装者の両方式とも同じ内訳だった。<br>名前付き `connect` 30回：`127.0.0.1` 宛て22回（`-1 EINPROGRESS`）、`/var/run/nscd/socket` 宛て8回（`-1 ENOENT`）。<br>名前付き `bind` 22回：`127.0.0.1` 4回、`::1` 18回。<br>名前なし行は、方式ごとに別に数えて全試行0行。<br>unfinished／resumed に分かれた `connect`（いずれも同じ PID で `-1 EINPROGRESS`）は開始行で1回と数えた。<br>・自分 plain：206→208行目の1組。<br>・自分 bpf：85・86→87・88行目の2組。<br>・実装者 bpf：208→210行目（PID 4169029）の1組。 |
| Unix ソケット宛先の確認 | 自分の実行の実ファイル18本（記号リンクは除外）で、`AF_UNIX` は **88行**。内訳はサービス16（8＋8）と文書72（36＋36）。<br>すべてが `connect(…{sun_path="/var/run/nscd/socket"}, 110) = -1 ENOENT` で、それ以外の Unix 宛先は **0件**。<br>全トレースの IP 宛先は `127.0.0.1`（52行）と `::1`（38行）だけ。外部接続は **0回**。<br>実装者の `unix-destinations.tsv` は見出し＋88行で、生トレースを数え直した結果と一致した。nscd 以外の宛先も0件。<br>新規則にある「nscd 以外があれば WORKLOG に記録するまで確定しない」の対象は、両実行とも無かった。 |
| 固定3ハッシュ | 手順の `fixed` 工程が、最終・起点の両方の `office-inspect` で照合した（終了コード0）。<br>手順後に、最終製品の `office-inspect` の `content_hash` を直接読んでも一致した。<br>週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`<br>請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`<br>提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`<br>実装者の `fixed`・`origin48-fixed` も同じ値だった。 |
| 公開ツール・レジストリ | `--print-registry` の出力は、最終・起点とも **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。複製の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。<br>全60項目のうち `x_implemented` が真のものは34件。プラグイン無しの `tools/list` も34件。 |
| 起点との応答比較 | 手順の `compare-1..3` は、3回とも `6 replies, 34 tools, 3 fixture hashes, 33478 bytes`、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`、終了コード0。<br>手順後に、独自の `compare39.py` で同じ2バイナリを3回比較した。3回とも `equal=True`、**33,478 B**、SHA-256 同一。トレースの `connect`・`bind`・名前なし行は0。<br>実装者の `compare-1..3`・`origin48-compare-1..3` の6本も、すべて同じバイト数と SHA-256 だった。 |
| GitHub 反映 | 判定開始時（08:17 UTC）は、`ls-remote`・`origin/main`・HEAD が `bedf715` で一致していた。ただし、作業ツリーには「第48バッチの GitHub 反映」の未コミット追記があった（`target/checker48/dirty-worklog.log`）。<br>その後この追記が `46f6b36` としてコミット・push された。<br>全工程の終了後（10:26 UTC 以降）は、次の3つが `46f6b366986dbfd75d222e730ba101b0de46575a` で一致し、作業ツリーはクリーン（本ファイル作成前）だった。<br>・`git ls-remote origin refs/heads/main`<br>・`origin/main`<br>・ローカル `HEAD`<br>`bedf715..46f6b36` は `WORKLOG.md` の+4行だけで、記載の push 範囲（`cb19ed8..bedf715`）と時刻の記録だった。 |

## 本バッチの中身

### 仕様適合（作業内容1〜4）

結果文書の追記は、末尾に新節「第48バッチ以降の再実行」（1071行）を加えたもの。中身は次の3つ。

- venv 区間（「# 第48バッチのサービス用venv」）。
- 新しい起動コマンド（heredoc `ASSEMBLE48`）。
- 運用規則の文章。

既存行の削除・変更は0行である。

- **作業内容1（AF_UNIX 宛先の人手確認）**：サービス各試行の `destinations` を生トレースと照合し、nscd 以外の Unix 宛先があれば、WORKLOG に記録するまで「外部接続0回」を確定しない、と明記している。
  - 集計関数そのものは第47バッチから変えていない（区間の SHA-256 が一致）。
  - 本判定では、両実行の全 Unix 宛先を自分で数え直した（上表）。
- **作業内容2（venv の作成位置）**：venv 区間は、文書再実行（`REPEAT_DOC_REPLAY=1` の2組目）の後、第47バッチのサービス区間の前に差し込まれる。
  - 作成・導入・確認は、それぞれ `record` 工程（`venv-create`・`venv-install`・`venv-check`）として `timeline` に載る。
  - トレースは `--seccomp-bpf` で採る。
  - 不在の記録と wheel の入力は `venv-setup/inputs.log`、導入記録は `install.json` に残る。
  - 自分の実行で、この順序・記録・既定の wheel 位置（`OFFICE_AUDIT_WHEELS` 未設定時の絶対パス）がそのとおり動くことを確かめた。
- **作業内容3（実行用コピーの扱い）**：起動コマンドは `$driver.before` に作成前の個数（`before=N`）とコピーのパス（`copy=…`）を残す。新しい複製を使うか、個数を記録することを規則にしている。
  - 自分の実行は新規複製で `before=0` だった。コピーは Git 管理外で、`git status` に影響しなかった。
- **作業内容4（新しいビルド先での直列再検証）**：実装者・判定とも満たしている（上表）。

### 実装者の自己検証の読み取り

実装者の保存ログ（`target/batch48/src/target/batch40-check.EWyyWoOi` と `target/batch48/`）を読み、WORKLOG の数値と突き合わせた。すべて一致した。

- **工程**：`timeline` 27組。順序は次のとおりで、重複0件、全工程の終了コードは0。
  - build、fmt、clippy、product-bpf、product-plain、focused
  - baseline-build、fixed、compare-1..3
  - origin48-build、origin48-fixed、origin48-compare-1..3
  - replay／replay-check の各3工程
  - venv 3工程
  - サービス2方式
- **venv**：`pre-venv.log` に 07:37:05 UTC の不在記録、`inputs.log` に 07:38:45.19 UTC の不在記録があった。所要時間は作成 4.10秒・導入 14.74秒・確認 0.44秒。
- **トレース**：自分の `awk` で数え直した。製品・監査・固定・比較・指定起点比較はすべて0／0／0。`sql.trace` は各36、サービスは各 30／22／0、venv は 0／1／0・0／1／0・0／0／0。
- **Unix 宛先**：88行すべてが nscd 宛て・`-1 ENOENT`。`unix-destinations.tsv` とも一致した。
- **実行用コピー**：`plugin-audit.RkLVdSA8`、`.before` は `before=0`。SHA-256 は `c744aff4…` で、自分の組み立て結果と全バイト一致した。
- 本判定で独立に再計算していない点が1つある。WORKLOG の「pip の導入記録にある全 wheel の SHA-256 を元ファイルと照合した」は、実装者の記録を読んだだけである。本判定では、`install.json` の URL が全件固定 wheel ディレクトリであることの確認と、`pip freeze` の全行一致・`pip check` で代えた。

## 指摘・留意（判定を変えないもの）

1. **HEAD `bedf715` の時点では、GitHub 反映の記録がコミットされていなかった。**
   - 受け入れ条件は「WORKLOG.md に自己検証・引き継ぎ・GitHub反映の形で記録し、コミットして push し、ls-remote と HEAD の一致と作業ツリーのクリーンを確認すること」である。
   - 判定開始時（08:17 UTC）の作業ツリーには、反映記録の4行が未コミットのまま残っていた（WORKLOG の mtime は 08:17:36 UTC）。
   - この追記は 08:25:43 UTC に `46f6b36` としてコミット・push された。判定の最終確認時点では、リモート一致・クリーンの条件を満たしている。
   - push 記録のコミットを後に足す形は第47バッチ（`06d083e`）と同じなので、判定は変えない。ただし、依頼時の「対象 HEAD」と最終の HEAD が異なる。判定依頼は push 記録のコミットまで済ませてから出すのが望ましい。
2. **今回も再実行の経路は実地では通っていない。**
   - 実装者・判定とも、両方式が初回で39件成功した。サービス開始時の1分 load average は、実装者が 4.60・6.34、判定が 3.93・3.75 だった。
   - 判定の製品工程は開始時負荷 8.50〜13.26 で通ったが、高負荷下のサービス回帰は確認できていない。
   - 第26バッチ留意2・第38バッチ判定留意1・第46バッチ判定留意1・2・第47バッチ判定留意1の、高負荷時の締切・応答期限は引き続き後続の確認事項である。
3. **製品トレースの名前なし行。**
   - 自分の seccomp ありの製品試験で2行が出た。実装者は0行、第46バッチは1行だった。
   - いずれも `???( <unfinished ...>` の直後に、同じ PID の `killed by SIGKILL` が続くだけの行で、`connect`・`bind` ではない。
   - 試験が子プロセスを強制終了する際の strace 表示であり、従来どおり別計数とした。
4. **工程数の違い。**
   - 実装者の27工程には、指示書の範囲外である指定起点 `67ff7ce` との比較5工程が含まれる。WORKLOG によれば、実行全文からこの区間を除くと掲載コマンドの生成物と全バイト一致する。
   - 判定は掲載どおりの22工程だった。
   - 掲載起点 `ccbfad0` との比較と、出力ダイジェストの一致で同等性は確かめられている。
5. **変異試験・独自プローブは行っていない。**
   - 本バッチは製品コード・試験コードの変更が0行のため。
   - 判定作業でも、製品コード・試験コード・WORKLOG.md には手を加えていない。

## 独自スクリプト・作業ファイル

すべて Git 管理外の `target/checker48/` にある。

- `doc-script.sh`・`service-section.sh`・`venv-section.sh`・`launch48.sh`：結果文書から切り出した掲載 `sh`、サービス区間、venv 区間、起動コマンド。
- `run-doc.sh`：Cargo ホームを指定し、関係する環境変数を外して、`launch48.sh` を複製のリポジトリルートで起動するだけの駆動部。
  - 記録は `run-doc.log`、`run-doc.start`、`run-doc.exit`（`rc=0`）。
- `src/`：`bedf715` の複製。
  - `src/target/batch40-check.cFCstB0X/` が手順の検証ディレクトリ。`timeline`、各工程の記録、`venv-setup/`、`service-attempts/` がある。
  - `src/target/plugin-audit.hFDVlNtp` が組み立てられた実行用コピー。`.before` が添えてある。
  - `src/target/batch18/venv` が、手順が新規作成した venv。
- `own-compare1..3.log`・`own-compare1..3.trace`：手順後の `compare39.py` による独自比較。
- `dirty-worklog.log`：判定開始時の作業リポジトリの未コミット差分（留意1の根拠）。
- `lsremote.start`・`own.start`：判定開始時のリモート一致・作業ツリーの状態と開始時刻。
- 文書再実行の出力比較には、第46バッチ判定の `target/checker46/replay-hash.sh` を使った。
