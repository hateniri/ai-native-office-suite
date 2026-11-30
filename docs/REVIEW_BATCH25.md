# 第25バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第24バッチ判定記録 `0151cc2`、指示書 `052f35c`、実装 `c9c7b34`、push 記録 `9a91b1b`。`git archive 9a91b1b` を `target/checker25/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker25/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した（終了コード0）。以後の検証は `CARGO_NET_OFFLINE=true` で行った。ビルド先も別の `target/checker25/build` とし、Clippy だけは `target/checker25/clippy` を使った。比較用に `git archive 0151cc2` を `target/checker25/basesrc` に展開し、`target/checker25/basebuild` にビルドした。`0151cc2..052f35c` の差分は `docs/BATCH25_INSTRUCTIONS.md` だけなので、比較用の製品コードと試験は起点と同一である。作業ツリーのビルド成果物は使っていない。ツールチェーンは cargo 1.100.0、rustc 1.100.0。[バッチ指示書](BATCH25_INSTRUCTIONS.md)・[結果文書](PLUGIN_AUDIT_DOCS_AND_DEADLINE.md)・[第24バッチ判定](REVIEW_BATCH24.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `0151cc2..9a91b1b` の差分は6ファイル（追加175行・削除10行）。内訳は `docs/BATCH25_INSTRUCTIONS.md`（新規32行）、`crates/office-mcp/tests/finalize_stdio.py`（`during_render` の書き換え、追加37行・削除9行）、`docs/PLUGIN_AUDIT_DOCS_AND_DEADLINE.md`（新規82行）、`docs/PLUGIN_ROW_AUDIT.md`（1段落追加）、`docs/PLUGIN_ROW_ISOLATION.md`（1段落の書き換え）、`WORKLOG.md`（追記21行・削除0行）。`crates/*/src`（`office-mcp/src` を含む）、`office-core`・`office-inspect`・`office-pdf`・`office-web`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`docs/DECISIONS.md`、`services/` の差分は0。製品コードは変わっていない。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` は展開ツリー・起点ツリーとも成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=4` で `strace -f` の計測下に `cargo test --locked --workspace` を実行した。結果は **200件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 95、office-pdf 12、office-web 11。対象の `finalize_rechecks_external_changes_and_deadline_at_publication` も成功した。この条件は、第22バッチで同じ試験が失敗したときと同じである。件数は既存200件と同じで、下回っていない。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブ一式、負荷下の新旧試験48回、起点比較も、同じ計測でいずれも0回。 |
| サービス回帰 | 第18バッチの venv を使い、展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN` と `OFFICE_INSPECT_BIN` にはチェッカービルドの製品バイナリを指定した。結果は **39件成功**（test_composite 15、test_recovery 6、test_workflow 18）で、失敗・エラー・スキップは0（549.640秒、終了コード0）。複合の通しでは、成果物の組が (1, 1, 2, 1, 13)、PDF が 252,693 B で、週報ハッシュは固定値と一致した。 |
| 通信（サービス） | 子プロセスを含めて `strace` で計測した。IP の `connect` は22回で、すべて `127.0.0.1` 宛てだった。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT` だった。外部接続は **0回**。回数は実装者の記録と一致した。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と、実 stdio の `file_read_meta`（プローブ A の後半）で一致した。週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugins`・`plugins_quarantined` のキーはなく、登録簿ファイルも作られない。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。`cmp` で次の3つと全バイト一致した：展開ツリーの `docs/schemas/mcp-tools.json`、作業ツリーの同じファイル、起点ビルドの出力。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点と最終の両バイナリに同じ6要求を順に送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。6応答は両版とも計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、全バイト一致した。ワークスペースには `team` 以外の項目が作られなかった。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `9a91b1bf5e5900d0824505c3cb07c51b612877e5`。検証開始時点の作業ツリーはクリーンだった。 |

## 締切試験の読み取り

- **製品の構造**（`workflow/finalize.rs`、無変更）　`attempt` は即時トランザクション内で `expire` を呼び、締切を過ぎていれば変換前に終える。その後、照合、変換器呼び出し（`render_archive`）、保存行の挿入、状態保存を行う。コミット直前には `snap.ensure_current()`（原稿の再確認）と `deadline <= now()`（締切の再確認）を行う。どちらかに当たると `Ok(None)` で巻き戻す。`run` は2回目の `attempt` を新しいトランザクションで実行し、失効イベントまたは新しい審査回を保存する。承認ツールの入口（`workflow/mod.rs`）にも、読み込み時の失効判定がある。
- **旧試験の失敗の仕組み**　旧試験は、`workflow_start` より前に「現在から5秒」の締切を決めていた。メタデータ取得、開始、承認要求、変換器の起動までが、すべてこの5秒の中に入る。一方、変換器入口の待ち上限は15秒で、`not result.done()` も条件にしていた。負荷で5秒を使い切ると、承認は入口または変換前の失効判定で終わる。その結果、試験は `converter did not start` で落ち、公開直前の再確認まで到達しない。結果文書のこの説明は、コードと次の再現実測に一致する。
- **新試験**　ラッパーが入口の時刻を書いてリネームする。外部編集の場面で入口までの時間を単調時計で実測し、締切の場面の待ち上限を `max(15, 3×実測)` とする。締切はワークフロー開始の直前に「上限＋1秒」先とする。こうすると、許される最後の入口でも締切より前になる。試験は入口時刻が締切前であることを表明し、UTC が締切に達してから変換器を解放する。したがって、締切超過を捕らえられるのは製品のコミット直前の再確認だけである。開始待ちの上限を超えた場合は、締切の不成立ではなく `timed out waiting for converter entry` として区別して落ちる。単に大きな値へ広げる変更ではなく、待ちの観測と締切の順序を試験側で保証する変更であり、指示書の優先順に沿う。製品コードに時計注入などの変更は無い。

## 独自プローブ

原文は `target/checker25/probe/` にある（Git 管理外）。`probe25.py` の SHA-256 は `f12e8c17b87907d9bcf84eeb772e76a786fb47d7b814e82a93e24d6526e5e3a0`、`probe25a.py` は `a9da7a0d43d6eb23cf2336ea6d3e2aa910ebe31c4317e7759b96061ac32909c2`。実装者の試験の補助関数（`Harness`・`request`・`archive_rows`・`declaration`・`stage`・`view`）だけを土台に新しく書き、実 stdio のチェッカービルドに接続した。**47項目すべて成功**し、通信は0回だった。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| A 入口拒否の監査（受け入れ (a)） | 登録 `Keep` を公開したまま、読めるIDの隔離行を2行追加した：`Gen-A`（世代 BLOB）と `Src_9`（取り込み元 BLOB）。各行について、人間のプレビューと確定の間に、エージェントとサービスが `row_ref` でプレビュー・確定を各1回試みた。拒否4件はすべて `permission_denied` で、応答に `plugin_id` は無かった。監査には、`plugin_id` キーが明示的な `null`、`row_ref` が対象行の参照、`confirmed=false`、引数は `sha256` のみで記録され、確認トークンは監査本文に無かった。人間の成功応答には保存ID（`Gen-A`／`Src_9`）が入った。IDで監査を検索すると人間の2件、`row_ref` で検索すると6件で、結果文書・文書追記の記述と一致した。補足として、文書の主張範囲外の2経路も観測した。エージェントが `plugin_id` 引数で拒否された場合は、引数のIDが記録され `row_ref` は無い。形式不正の `row_ref` は、`plugin_id=null` で `row_ref` も残らない。 | 23項目成功 |
| A' プラグイン無し | 34件、`plugins` 系キー無し、固定3ハッシュ一致、登録簿ファイル無し。 | 6項目成功 |
| D1 対照（期限内） | 締切を180秒先とし、変換器を入口で止めてすぐ解放した。`completed`・`finalized`、保存行1件・PDF 1個、失効イベント0、変換器入口1回。 | 6項目成功 |
| D2 締切後の承認 | 締切を10秒先とした（計測下の `workflow_start` は2.655秒）。締切の200ミリ秒後に承認すると、`validation_failed`（「終端状態のワークフローです。」）が返り、変換器には一度も入らなかった。状態は `expired`、失効イベント1件、保存行0。旧試験の `converter did not start` と同じ経路を、時刻を固定して決定的に再現した。 | 5項目成功 |
| D3 締切超過（試験コードと独立） | 締切を60秒先とし、入口（締切の約49秒前）で止め、締切到達の0.2ミリ秒後に解放した。応答の `details` は `{workflow_id, status:"expired"}`、保存行0・PDF 0、サービス主体の失効イベント1件、`pdf_finalize` イベント無し、変換器入口1回。 | 7項目成功 |

### 検証力（変異）

製品の `finalize.rs` を写しで1か所ずつ壊し、`target/checker25/mutbuild` にビルドした。原本は元に戻してある。どちらの変異も、新試験は正しく失敗した。

| 変異 | 新試験 `during_render` | D3 |
|---|---|---|
| M1 コミット直前の締切再確認（`deadline <= now()`）を削除 | 外部編集の場面は通過する（`edit: converter entry after 3.858s, revision_conflict, zero PDFs`）。締切の場面では、承認が `ok:true`・`completed` で PDF を確定し、`validation_failed` の期待で**失敗**した。 | **失敗**（同じく確定してしまう） |
| M2 コミット直前の原稿再確認（`Conflict => return Ok(None)`）を無効化 | 外部編集の場面で承認が `completed` になり、`revision_conflict` の期待で**失敗**した。 | — |

試験の場面は、締切超過を見逃す製品を締切超過として落とし、外部編集を見逃す製品も落とす。締切の検証力は維持されている。

### 負荷下の再実行

8コア機で、各プロセスとその子を `strace -f -e trace=connect,bind` で計測した。

| 条件 | 旧試験（`basesrc`・起点ビルド） | 新試験（`src`・最終ビルド） |
|---|---|---|
| 4並列×1回（全件試験の実行と重なる時間帯） | 4/4 成功 | — |
| 12並列×1回 | **9/12 成功、3件が `converter did not start` で失敗** | — |
| 12並列×3回 | — | **36/36 成功** |
| 全件試験内（`RUST_TEST_THREADS=4`、strace） | — | 1/1 成功 |

新試験の36回の実測は次のとおり。外部編集の場面の入口までは8.367〜14.740秒、締切の場面の入口までは0.241〜1.017秒、待ち上限は25.102〜44.219秒。入口から締切までは25.793〜44.953秒、締切から解放までは0.109〜0.578ミリ秒。締切の場面の実測は待ち上限の最大3.1%で、余裕は大きい。どの回も入口は締切前、解放は締切後で、締切超過は公開直前の再確認で捕らえられた。旧試験を失敗させた負荷で、新試験は失敗しなかった。指示書の「3回以上」を満たす。

## 文書の読み取り

- `PLUGIN_ROW_AUDIT.md`　表の直下に、入口拒否の段落が加わった。内容は次のとおり。この表は人間の要求で行を照合できた場合に適用する。エージェント・サービスが有効な `row_ref` で試みると、行を読む前に `permission_denied` になり、読めるIDでも監査の `plugin_id` は `null` で、残るのは `row_ref` だけである。ID検索の運用でも、拒否試行は `row_ref` で引く。`manage` が `human_id` 判定を `unregister`（行の照合）より前に行い、`audit` が応答・引数に ID が無ければ `null` を記録する実装と一致し、プローブ A の実測とも一致する。
- `PLUGIN_ROW_ISOLATION.md`　監査の一文は次の内容に改められた。人間の要求で行を照合すると、読める保存IDはその綴りで記録し、文字列にできないIDは `null` とする。エージェント・サービスの `row_ref` 指定は入口で拒否し、`plugin_id` は `null` とする。末尾には `PLUGIN_ROW_AUDIT.md#保存idの扱い` へのリンクが付いた。リンク先の見出し「保存IDの扱い」と、結果文書が参照する `PLUGIN_ROW_ISOLATION.md#人間による解除`・`WORKFLOW_LANGGRAPH_COMPOSITE.md#再実行` は、いずれも実在する。
- 結果文書と WORKLOG には、次の5点が記録されている：文書変更の理由、失敗の仕組み、直し方と根拠、負荷下4並列×4回＋全件内1回の実測、継続事項（要確認の維持一式）。実測値は本判定の再測と矛盾しない（サービスの秒数だけが実行ごとに異なる）。

## 指摘・留意（判定を変えないもの）

1. **起動待ちの上限は、引き続き時間による生存性の上限**　締切の判定自体は決定的になった。残る時間依存は、次の3つの生存性の上限で、どれかを超えると締切とは別の文言で失敗する：最初の入口待ち60秒、締切の場面の入口待ち `max(15, 3×実測)` 秒、解放後の応答待ち20秒。本判定の12並列では、最初の入口が最大14.7秒、締切の場面の入口が最大1.0秒で、どちらも上限に十分な余裕があった。
2. **試験時間の増加**　締切の場面は、締切まで実時間で待つ。このため、負荷下では1回あたり25〜45秒程度かかる。待ち上限を最初の変換の実測（初回起動の費用を含む）から決めているためで、正しさには影響しない。短縮が要る場合は、締切の場面の上限を2回目の起動の実測から決める余地がある。
3. **文書の主張範囲外の監査経路**（プローブ A の補足）　エージェントが `plugin_id` 引数で拒否された場合は、引数のIDが監査に入る。形式不正の `row_ref` は `row_ref` も残らない。どちらも既存挙動で、今回の文書の主張（有効な `row_ref` の拒否）とは矛盾しない。運用文書で網羅する場合の候補である。
4. 判定記録のコミットと push は監督側が行う。

以上から、次のすべてを満たすと判断し、**OK** とする：

- 指示書の作業内容1〜4
- 受け入れ条件 (a)〜(c)。(d) の push と push 記録は `9a91b1b` で確認済み。
- 製品試験200件の全件成功（既存200件を下回らない）、fmt 出力0、Clippy 警告0
- サービス回帰39件の全件成功
- 固定3ハッシュの一致、公開34ツール、レジストリ88,499 B の全バイト一致
- 外部接続0
- 締切試験の負荷下での決定性（36/36）と検証力（変異 M1・M2 の検出）
