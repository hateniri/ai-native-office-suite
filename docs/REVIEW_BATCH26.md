# 第26バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第25バッチ判定記録 `632df74`、指示書 `8655cba`、実装 `7f45fd4`、push 記録 `af08a6d`。`git archive af08a6d` を `target/checker26/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker26/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した（終了コード0）。以後の検証は `CARGO_NET_OFFLINE=true` で行った。ビルド先も別の `target/checker26/build` とし、Clippy だけは `target/checker26/clippy` を使った。比較用に `git archive 632df74` を `target/checker26/basesrc` に展開し、`target/checker26/basebuild` にビルドした。作業ツリーのビルド成果物と、第25バッチのチェッカーが作った変異バイナリは使っていない。ツールチェーンは cargo 1.100.0、rustc 1.100.0。[バッチ指示書](BATCH26_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_PATHS_AND_SPEED.md)・[第25バッチ判定](REVIEW_BATCH25.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `632df74..af08a6d` の差分は7ファイル（追加278行・削除29行）。内訳は `docs/BATCH26_INSTRUCTIONS.md`（新規）、`crates/office-mcp/tests/finalize_stdio.py`（`during_render` の再構成）、`crates/office-mcp/tests/plugin_row_stdio.py`（`audit_denied_selectors` を追加）、`crates/office-mcp/tests/stdio.rs`（試験入口1件を追加）、`docs/PLUGIN_AUDIT_PATHS_AND_SPEED.md`（新規）、`docs/PLUGIN_ROW_AUDIT.md`（対応表の差し替え）、`WORKLOG.md`。`crates/*/src`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`services/` の差分は0。製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` は展開ツリー・起点ツリーとも成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `strace -f` の計測下に `cargo test --locked --workspace` を実行した。結果は **201件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 96、office-pdf 12、office-web 11。新規の `plugin_row_audit_records_denied_targets_by_argument_and_reference_format` と、締切試験 `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。既存200件＋新規1件で、200件を下回っていない。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブ、起点比較、負荷下の新旧試験72回、変異4本の実行、生存性プローブ5本も、同じ計測でいずれも0回。 |
| サービス回帰 | 第18バッチの venv を使い、展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN` と `OFFICE_INSPECT_BIN` にはチェッカービルドの製品バイナリを指定した。結果は **39件成功**（test_composite 15、test_recovery 6、test_workflow 18）で、失敗・エラー・スキップは0（551.941秒、終了コード0）。複合の通しでは成果物の組が (1, 1, 2, 1, 13)、PDF が 252,693 B で、週報ハッシュは固定値と一致した。 |
| 通信（サービス） | 子プロセスを含めて `strace` で計測した。IP の `connect` は22回で、すべて `127.0.0.1` 宛て。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。回数は実装者の記録と一致した。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と、実 stdio の `file_read_meta`（起点比較）で一致した。週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugin` を含むキーはなく、ワークスペースには `.office-state.sqlite3` 以外の項目が作られなかった。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で次の3つと全バイト一致した：展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同じファイル、起点ビルドの出力。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点と最終の両バイナリに同じ6要求（initialize、tools/list、office_get_capabilities、file_read_meta×3）を送った。応答は `id` 順に並べて比較した（後述の注意を参照）。6応答は両版とも計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、3回とも全バイト一致した。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `af08a6d4b60f9ce3fd5ab55e763fcf4509f55e15`。検証開始時点の作業ツリーはクリーンだった。push 記録（WORKLOG の「第26バッチの GitHub 反映」）の内容とも一致する。 |

## (a) 監査経路の一覧と実 stdio の再観測

### 読み取り

製品の `plugins/store.rs` では、`manage` が `human_id` の判定を引数の解釈より前に行う。人間でない主体には `details={}` の `permission_denied` を返す。`audit` は監査の `plugin_id` を、応答の `plugin_id`、`quarantine.plugin_id`、`error.details.plugin_id`、引数の `plugin_id` の順に探し、どれも無ければ `null` を記録する。`row_ref` は、応答、`error.details`、引数の順に探す。文字列で、かつ `referenced_rowid` が受け付ける形式（`<10進の行番号>:<64桁の小文字16進>`）のときだけ記録する。したがって、エージェント・サービスの入口拒否では次のようになる。ID指定なら引数のIDが入り、`row_ref` は残らない。形式不正の `row_ref` なら `plugin_id=null` で、`row_ref` も残らない。この読み取りは、文書の対応表と新規試験の期待値に一致する。

### 独自プローブ（`probe26.py`）

実装者の試験の補助関数（`Harness`・`request`・`view`・`stage`・`declaration`・`change`・`saved`）だけを土台に、独自に書いたプローブを実 stdio のチェッカービルドに接続した。登録 `Keep`・`Healthy` に加え、次の2行を直接挿入した：世代列が壊れた `Gen-B`（新規試験の `Gen-A` とは別名）と、IDが BLOB（`X'00ff'`）の行。合計49件の解除要求を送り、要求ごとに監査が1件だけ増えることを確かめた。各件で次の項目を照合した：主体、`status`、`plugin_id` の値と型、`row_ref` の有無と値、`confirmed`、引数欄が `sha256` だけであること。**136項目すべて成功**し、通信は0回だった。

| 経路（文書の行） | 送った要求 | 監査の `plugin_id` | 監査の `row_ref` | 結果 |
|---|---|---|---|---|
| エージェント・サービス、`plugin_id` で入口拒否 | 2主体 × `Gen-B`・`Keep`・未登録 `NoSuchPlugin` × プレビュー／トークン付き（12件） | 引数のID（未登録でも同じ） | 省略 | 一致。応答の `details` は `{}` |
| エージェント・サービス、形式不正の `row_ref` | 2主体 × 7形（`1:not-a-fingerprint`、空文字、`abc`、行番号の先頭0、16進の大文字、63桁、非文字列 `{"value":…}`）（14件） | `null` | 省略 | 一致 |
| エージェント・サービス、形式の正しい `row_ref` | 2主体 × `Gen-B` の参照・BLOB ID 行の参照・存在しない行 `99999:…`（6件） | `null` | 引数の参照 | 一致。存在しない行でも参照が残る |
| 人間、形式不正の `row_ref` | `validation_failed`（`invalid_arguments`） | `null` | 省略 | 一致 |
| 人間、未登録の `plugin_id` | `not_found` | 引数のID | 省略 | 一致 |
| 人間、`plugin_id` で健全な登録行 | プレビュー→確定（`Healthy`） | 保存ID | 省略 | 一致。確定は `confirmed=true` |
| 人間、`plugin_id` で世代列が壊れた行 | プレビュー（`Gen-B`） | 保存ID | 診断の参照 | 一致（文書の「保存列の診断に参照があればその値」） |
| 人間、`row_ref` で照合（読めるID／BLOB ID） | プレビュー→確定 | `Gen-B`／`null` | 照合した参照 | 一致 |
| 人間、他の人間のトークン | 別の人間 `user:alice` が所有者のトークンで確定 | 保存ID | 照合した参照 | 一致（`confirmation_mismatch`） |
| 人間、解除済みの参照 | 再プレビュー `not_found`、再確定 `confirmation_mismatch` | `null` | 引数の参照 | 一致 |

拒否の間、保存行の全列は変わらなかった。監査本文には、確認トークンも形式不正の参照文字列も含まれなかった。`plugin_id=Gen-B` で検索すると9件、`Gen-B` の参照で検索すると11件が該当した。どちらも送った要求の構成から数えた件数と一致する。

文書 `PLUGIN_ROW_AUDIT.md` の対応表の9行は、すべて実測と一致した。指示書の指定2経路も一致した。(a) ID指定の入口拒否では引数のIDが残り、`row_ref` は残らない。(b) 形式不正の `row_ref` では `plugin_id=null` となり、`row_ref` も残らない。製品の公開挙動は不変である（下記「起点との応答比較」と差分の範囲）。

## (b) 締切試験の短縮

### 読み取り

新しい `during_render` は3つの場面を順に実行する：外部編集（上限60秒）、元のバイト列への復元（上限60秒）、締切。締切の場面では、復元の場面で実測した入口までの時間 `t` から、入口待ちの上限を `max(5, 4t)` 秒とする。締切はワークフロー開始の直前に「上限＋1秒」先に置く。入口の記録は単調時計とUTCの組になった。上限は単調時計で照合し、締切との前後関係はUTCで照合する。Linux の `CLOCK_MONOTONIC` はプロセス間で共通なので、ラッパー側と試験側の単調時計は比較できる。`workflow_start` は承認と同じワーカースレッドに移り、`started` はその前に取られる。このため、入口までの時間には開始要求の時間も含まれる。許される最後の入口でも締切の1秒以上前になる構造は、第25バッチから変わっていない。締切超過を捕らえられるのは、製品のコミット直前の再確認だけである。

復元の場面は、締切の上限を測るためだけの空回しではない。2回目の外部編集として `revision_conflict`、承認待ちの維持、PDF・保存行0件を表明しているので、検証項目が1場面増えたことになる。

### 1試行の実測時間（同一バイナリ、8コア、各プロセスとその子を `strace -f`）

旧試験には起点 `632df74` の `finalize_stdio.py` を使った。旧・新どちらにもチェッカービルドの同じ `office-mcp` を渡し、各試行の時間は `/usr/bin/time` で測った。

| 条件 | 成功 | 最短（秒） | 中央値（秒） | 最長（秒） | 入口→締切の中央値（秒） | 締切→解放 |
|---|---:|---:|---:|---:|---:|---|
| 短縮前、12並列 | 12/12 | 50.93 | 58.030 | 65.99 | 33.980 | 0.164〜1.739 ms |
| 短縮後、12並列 1組目 | 12/12 | 29.16 | 31.935 | 32.94 | 5.626 | 0.143〜0.816 ms |
| 短縮後、12並列 2組目 | 12/12 | 26.67 | 29.630 | 31.32 | 5.663 | 0.135〜0.212 ms |
| 短縮後、12並列 3組目 | 12/12 | 28.81 | 31.655 | 33.06 | 5.642 | 0.143〜0.336 ms |
| 短縮後、**24並列**（追加の高負荷） | 24/24 | 49.27 | 57.940 | 59.94 | 5.595 | 0.079〜7.563 ms |
| 全件試験内（`RUST_TEST_THREADS=4`、strace） | 1/1 | — | — | — | — | — |

直前の前後比較では、1試行の中央値が58.030秒から31.935秒になり、**26.095秒（45.0%）短縮**した。結果文書の46.9%とほぼ同じである。**新試験は負荷下で61/61件成功**した（12並列3組の36件、24並列の24件、全件内の1件）。

各場面の実測は次のとおり。
- 12並列：外部編集の入口まで10.118〜17.223秒、復元の入口まで0.204〜0.946秒、締切の場面の入口まで0.183〜0.704秒。上限はすべて5.000秒。
- 24並列：外部編集の入口まで18.163〜30.232秒、復元の入口まで0.317〜2.442秒、締切の場面の入口まで0.223〜1.772秒。上限は5.000〜9.768秒。
- 入口までの時間が上限に占める割合は、最大でも27.6%だった。

どの回も入口は締切前、解放は締切後だった。応答は `validation_failed`／`expired`、サービス主体の失効イベントは1件、PDF・保存行は0件だった。単に上限を小さくして不安定にした変更ではないと判断する。

### 検証力（変異、チェッカーが独自に作成）

`finalize.rs` の写し（`target/checker26/mutsrc`）を1か所ずつ壊し、`target/checker26/mutbuild` にビルドした。展開ツリーの原本は変えていない。各変異に短縮後の試験 `during_render` を実行した。

| 変異 | 内容 | 結果 |
|---|---|---|
| M1 | コミット直前の締切再確認（`deadline <= now()`）を削除 | 外部編集・復元の場面は通過した（入口9.593秒・0.376秒）。締切の場面で承認が `ok:true`・`completed`・`finalized` を返し、**失敗**（終了コード1） |
| M2 | コミット直前の原稿再確認（`Conflict => return Ok(None)`）を無効化 | 最初の外部編集の場面で承認が `completed` を返し、**失敗** |
| M3（新規） | 締切の再確認に、試行開始時の時刻 `at` を使う（変換後の現在時刻ではなく古い時刻で判定） | 外部編集・復元の場面は通過した。締切の場面で PDF を確定してしまい、**失敗** |
| M4（新規） | 締切の再確認に2秒の猶予を持たせる（`deadline + 2s <= now()`） | 外部編集・復元の場面は通過した。締切の場面で PDF を確定してしまい、**失敗** |

締切の検証力は維持されている。古い時刻で判定する誤りや、わずかな猶予を持たせた誤りも、締切超過として落とせる。外部編集を見逃す製品も落とせる。

### 生存性の上限（独自の遅延注入プローブ）

試験の写し（`probe/live/finalize_live.py`）を作り、変換器ラッパーにだけ遅延を加えた。遅延は、N回目の入口の記録の前（`LIVE_PRE=N:秒`）、または解放の後（`LIVE_POST=N:秒`）に入る。試験の本体は同一である。

| 注入 | 結果の文言 |
|---|---|
| 1回目の入口を70秒遅らせる | `edit: timed out waiting for converter entry (60.000s)` |
| 2回目（復元）の入口を70秒遅らせる | `restore: timed out waiting for converter entry (60.000s)` |
| 3回目（締切）の入口を9秒遅らせる（上限5.000秒） | `deadline: timed out waiting for converter entry (5.000s)` |
| 3回目の解放後に30秒止める | `deadline: timed out waiting for vote response after converter release (20s)` |
| 対照：3回目の入口を3秒遅らせる（上限内） | 成功（入口まで3.135秒、上限5.000秒、失効1件・PDF 0） |

3つの上限はいずれも、締切の不成立とは別の文言で失敗した。結果文書の表と一致する。

## 文書の読み取り

- `PLUGIN_ROW_AUDIT.md`　旧来の2行の表を、主体と対象指定ごとの9行の一覧に差し替えた。各行には応答、監査の `plugin_id`、監査の `row_ref` が並ぶ。`null` と「省略」の区別も明記した。続く段落には運用上の注意を書いている：ID指定の拒否で残るIDは要求者の綴りであり、行の存在は確認されていないこと。不正な参照では、主体・操作・時刻・結果で監査を絞り込むこと。人間の照合経路の説明は維持された。結果文書へのリンクと `#保存idの扱い` の見出しは実在する。
- `PLUGIN_AUDIT_PATHS_AND_SPEED.md`　監査23件の内訳、ID検索7件・参照検索9件、短縮の方法、前後の所要時間、変異、生存性上限3種、回帰・固定出力、再実行手順、継続事項を記録している。数値は本判定の再測と矛盾しない（秒数だけが実行ごとに異なる）。変異は第25バッチのチェッカーのバイナリを流用しているが、本判定では独自に作り直して再確認した。`REVIEW_BATCH25.md#検証力変異` へのリンクは実在する見出しを指す。
- `WORKLOG.md`　第26バッチの節と GitHub 反映の記録が追記されている。要確認の維持一式（TSA・L2、D-011・D-014・D-015、動的コードロード、N2・N3、CRDT、PostgresSaver、第20バッチ留意3件、第22バッチ留意3）が引き継がれている。

## 指摘・留意（判定を変えないもの）

1. **文書の一覧に無い入力形の監査**（プローブの EDGE 項目、既存挙動）　対応表は「文字列の `plugin_id` または `row_ref` の一方」を前提にしており、次の3つの形は載っていない。
   - エージェントが数値 `42` を `plugin_id` に指定すると、`permission_denied` の監査に数値 `42` がそのまま残る。監査の `plugin_id` は文字列か `null` だという前提で集計すると外れる。
   - 両方の指定子を同時に送ると、エージェントの拒否でも人間の `validation_failed` でも、`plugin_id` に引数のID、`row_ref` に引数の参照が両方残る。
   - 負の行番号の参照 `-5:<64桁>` は「形式の正しい参照」として扱われ、`row_ref` に記録される。
   
   どれも監査に情報を多く残す方向で、秘密は漏れない。受け入れ条件 (a) の2経路とも矛盾しない。運用文書で網羅するなら候補になる。
2. **締切の場面の最小上限5秒**　24並列でも入口までは最大1.772秒で、上限比は最大27.6%だった。遅延注入では、入口まで3.135秒の場面も成功した。ただし、復元の場面が速く、締切の場面だけが5秒を超えて遅れると、試験は `deadline: timed out waiting for converter entry` で落ちる。この場合は締切の不成立と区別でき、誤った合格にはならない。本判定の負荷条件では一度も起きていない。
3. **応答の順序**（試験と無関係の観測）　1本の stdio に複数の `tools/call` を続けて送ると、応答が `id` 順で返らないことがある。本判定の起点比較では、最初は配列位置で照合してしまい、固定3ハッシュの対応がずれた。`id` で並べ直すと、全バイト一致・ハッシュ一致になった。JSON-RPC として正しい挙動であり、新旧の差ではない。今後のチェッカーが生の応答列を比較するときは、`id` で並べる必要がある。
4. 判定記録のコミットと push は監督側が行う。

## 独自プローブ・作業ファイル

すべて `target/checker26/` 配下にあり、Git 管理外である。

| ファイル | SHA-256 | 用途 |
|---|---|---|
| `probe/probe26.py` | `afc32418742d2955a46742d9dc81c270c81ff5a36f6d58dbac241974759a0472` | 監査経路の再観測（136項目） |
| `probe/compare26.py` | `d8ab4419c0f246d334ee7e22724cab9e8eb109c360da27640f7c3b40cc640e4e` | 起点との6応答の全バイト比較 |
| `probe/load26.sh` | `50b42dd5873c73e0c3ac7a9b63189393edb06cdc9587e93091c434d5e646aa09` | 並列の新旧試験の時間計測 |
| `probe/live/finalize_live.py` | `9442091cfe9a4f8248f9376b5e16fcec127dea9b1b2d148039404c214d302b30` | 生存性上限の遅延注入 |

変異の差分は `m1.diff`〜`m4.diff`、各実行の記録は `load/`・`live/`・`m*-run.log` にある。

以上から、次のすべてを満たすと判断し、**OK** とする：

- 指示書の作業内容1〜4
- 受け入れ条件 (a)〜(c)。(d) の push と push 記録は `af08a6d` で確認済み。
- 製品試験201件の全件成功（既存200件を下回らない）、fmt 出力0、Clippy 警告0
- サービス回帰39件の全件成功
- 固定3ハッシュの一致、公開34ツール、レジストリ88,499 B の全バイト一致
- 外部接続0
- 締切試験の短縮（中央値で45.0%）、負荷下での決定性（61/61）、検証力（変異 M1〜M4 をすべて検出）
