# 第22バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第21バッチ判定 `1d097c8`、指示書 `25eb4bb`、実装 `15a56dc`、push 記録 `85405a6`。`git archive 85405a6` を `target/checker22/src` に展開して検証した。Cargo ホームは実装者と別の `target/checker22/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した。以後の検証は `CARGO_NET_OFFLINE=true` で行った。ビルド先も別の `target/checker22/build` とした。比較用に `git archive 1d097c8`（第21バッチ）を `target/checker22/basesrc` に展開し、`target/checker22/basebuild` にビルドした。作業ツリーのビルド成果物は使っていない。[バッチ指示書](BATCH22_INSTRUCTIONS.md)・[結果文書](PLUGIN_HARDENING.md)・[第21バッチ判定](REVIEW_BATCH21.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `1d097c8..85405a6` の差分は10ファイル。内訳は `crates/office-mcp/src/`（`server.rs`・`plugins/mod.rs`・`plugins/manifest.rs`・`plugins/store.rs`）、`crates/office-mcp/tests/`（新規 `plugin_hardening_stdio.py`、`stdio.rs` に8試験追加）、`docs/BATCH22_INSTRUCTIONS.md`・`docs/PLUGIN_HARDENING.md`（いずれも新規）、`docs/PLUGIN_REGISTRY.md`（確認待ちの注意書き1段落と表の1セル）、`WORKLOG.md`（追記23行・削除0行）。`office-core`・`office-inspect`・`office-pdf`・`office-web`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`docs/DECISIONS.md`、`services/` の差分は0。 |
| ビルド | `cargo build --locked --workspace` は展開ツリー・起点ツリーとも成功（終了コード0）。 |
| 製品試験 | `cargo test --locked --workspace`（`RUST_TEST_THREADS=4`）は **191件成功**・失敗0・無視0。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 86、office-pdf 12、office-web 11。新規の `plugin_hardening_*` 8件はすべて成功。183＋8＝191 で、結果文書・WORKLOG の記載と一致する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | `strace -f -e trace=connect,bind` の下で製品試験全件を実行し、`connect`・`bind` は0回だった（後述の留意1の1件を除く190件が完走した回）。単独再実行の `finalize_rechecks_*` と独自プローブ一式も同じ計測で、いずれも0回。 |
| サービス回帰 | 第18バッチの venv（CPython 3.14.4）を使い、展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` は最終製品のチェッカービルド。**39件成功**（test_composite 15、test_recovery 6、test_workflow 18）、失敗・エラー・スキップ0（549.319秒）。複合の通しは成果物 (1, 1, 2, 1, 13)、PDF 252,693 B。 |
| 通信（サービス） | 子プロセスを含めて `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。実装者の記録と回数まで一致した。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と、実 stdio の `file_read_meta`（起点・最終の両バイナリ）で一致した。週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugins`・`plugins_quarantined` のキーはない。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリーと作業ツリーの両方の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、第21バッチと最終の両バイナリに同じ要求を1件ずつ順に送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。6応答（計33,484 B、SHA-256 `48b2d8c956a561bb77aadc20454596c2e8b07d065cbb9f1de994d2cb7d6c324b`）が全バイト一致した。バイト数が実装者の33,478 B と違うのは、パスなど要求の形が異なるためである。登録簿ファイルは作られなかった。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main`、ローカル `HEAD`、`origin/main` はいずれも `85405a6bbe237e2eb9da53f9f7772dea202451b8`。 |

## 独自プローブ

実装者の試験の補助関数（`Harness`・`client`・`declaration`・`stage`・`install`・`manifest`・`view`）だけを土台に書き、実 stdio のチェッカービルドに接続した。原文は `target/checker22/probe/probe22.py`（Git 管理外）。**110項目すべて成功**し、通信は0回だった。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| Q1 明示登録 | `abc` の登録後に `ABC`・`Abc`・`aBc`・`abC` を登録すると、すべて `duplicate_plugin` になる。同じIDの再登録も拒否される。ID `ABC` で `plugin.abc.*` を名乗る定義（所有区分の大小不一致）は拒否される。別の人間の接続からの登録も拒否される。拒否の前後で一覧・capabilities・保存行は完全一致し、公開名の小文字化での重複は0、公開綴りは維持された。 | 成功 |
| Q2 同梱取り込み | 同梱 `Bun` の公開後に `bUN` を明示登録すると拒否された。明示登録 `Reg` の後に同梱 `REG` を置くと公開されず、状態は不変。標準エラーに `plugin_rejected`（`REG`・`duplicate_plugin`）が出た。大小違いの同梱2ファイル（`Twin`・`tWIN`）は両方拒否された。隔離中の登録 `Qx` に対し、同梱 `qX` は公開されなかった。人間が解除した同梱ファイルのIDを `sTAY` に変えても、解除状態が保たれた。 | 成功 |
| Q3 一つのマニフェスト内 | `Ab`/`aB`、`a-b`/`A-B`、`x_Y`/`X_y` を含む登録は定義全体が `duplicate_tool` で拒否され、保存行は作られなかった。同梱で `count_blocks`/`COUNT_blocks` を持つ定義も公開されず、標準エラーに `duplicate_tool` が出た。 | 成功 |
| Q4 並行接続 | 6プロセス（2人の人間が交互に担当）が大小違いの6綴りを同時に登録する試行を3回行った。各回とも成功1・`duplicate_plugin` 5で、保存行は1行。さらに、人間の新規接続による同梱取り込みと、既存接続からの大小違いの明示登録を同時に走らせる試行を8回行った（綴りの組み合わせは交互）。各回とも公開されたのは1系統1件で、有効な保存行は1行、隔離表示はなかった。 | 成功（留意3） |
| Q5 隔離 | 健全な同梱1件と登録2件（`Good`・`Bad`）のうち、`Bad` の保存定義を書き換えた。書き換えは4通りで、「将来の規則」を模したコア名 `doc_get`、予約接頭辞、contract 欠落、破壊的宣言。いずれの場合も、一覧はコア34件・`Good`・同梱ツールのまま返り、`Bad` だけが隠れた。週報の `file_read_meta` のハッシュは一致し、同梱ツールの集計は26ブロック。人間の capabilities には `plugins_quarantined` が載り、理由（`core_collision`・`reserved_namespace`・`missing_contract` など）とメッセージが出た。エージェントには載らない。エージェントによる解除は `permission_denied`。別の人間による最初の応答は `confirmation_required` で、`quarantine` 診断と空の `diff.before`/`after` を返し、保存行は変わらない。トークンを返すと `unregistered` になり、その後は隔離表示のない通常状態に戻った。行は `manifest=NULL` で残り、同じIDの再登録もできた。`[]` が2行、数値 `42` が1行の計3行を同時に壊しても、一覧は返り、3行とも隔離・解除できた。 | 成功（留意2） |
| Q5b 同梱行の隔離 | 第21バッチのバイナリでは受理された同梱ファイル（局所名の大小違い重複）を、最終版の人間の接続で開いた。この行は `duplicate_tool` で隔離され、他の公開は維持された。人間は2段階で解除でき、ファイルが無変更のまま残っていても再公開されなかった。 | 成功 |
| Q6 旧登録簿 | 第21バッチのバイナリで `abc`・`ABC`・`Abc` を、挿入順を2通りに変えて登録した。局所名の大小違いを持つ `Pair` も登録した。最終版で開くと、どちらの挿入順でもバイト順で先頭の `ABC` だけが公開された。`Abc`・`abc` は `duplicate_plugin`（`conflicts_with: "ABC"`）、`Pair` は `duplicate_tool` として隔離された。全保存行（id・manifest のバイト・generation・source）は、開く前・開いた後・再起動後で完全一致した。`ABC` を壊すと、次の `Abc` が公開され、`ABC` は `invalid_json`、`abc` は `conflicts_with: "Abc"` になった。人間が `ABC`・`abc`・`Pair` を解除すると `Abc` だけの通常状態に戻り、4行すべてが（うち3行は `manifest=NULL` で）残った。 | 成功 |
| Q7 プラグイン無し | 上記「起点との応答比較」と、34件・キー無し・固定3ハッシュ・登録簿ファイル無し。 | 成功 |

## 実装の読み取り

- 大小の同一視は ASCII 英字に限られる。ID と局所名の文字集合は ASCII 英数字・`_`・`-` だけなので、これで十分である。完全修飾名は `plugin.<id>.<tool>` で、所有区分は ID との完全一致を要求する。そのため、ID の大小無視の一意性とマニフェスト内の大小無視の重複検査があれば、公開名同士が大小違いで重なることはない。公開名は `plugin.` で始まるので、コア名と大小違いで重なることもない。
- 明示登録（`manage`）と同梱取り込み（`sync_bundled`）は、どちらも `BEGIN IMMEDIATE` の中で `has_case_variant` を検査する。索引 `plugin_id_nocase` は非一意で、衝突行を持つ旧登録簿も開ける。
- 一覧・capabilities・呼び出し・解除プレビューは、同じ `read_publication` で判定する。この関数は保存行を `ORDER BY id COLLATE BINARY` の1回の SELECT で読む。解除の確認束縛には隔離診断と次の公開ID（`successor`）を含めるので、プレビュー後に公開状態が変わると古いトークンは無効になる。
- 判断の理由（既存の受理済み綴りと呼び出し側を壊さないため、小文字限定ではなく大小無視の重複検査を採ったこと）、旧データの扱い、隔離の提示形式は、`PLUGIN_HARDENING.md` に記録されている。留意3（確認待ちの `ok=false`）のクライアント向け注意書きは `PLUGIN_REGISTRY.md` に追記されている。

## 指摘・留意（判定を変えないもの）

1. **時間依存の既存試験の不安定さ**　最初の全件実行は `strace -f` の計測下で、`RUST_TEST_THREADS=4` だった。この回に `finalize_rechecks_external_changes_and_deadline_at_publication`（第22バッチで無変更の `finalize_stdio.py`）が1件失敗した。失敗は5秒の締切を使う場面の `converter did not start` で、残る190件は成功し、`connect`・`bind` は0回だった。計測なしの全件再実行では191件すべて成功した。同じ試験だけを `strace` 下で単独に再実行しても成功した。負荷で締切が先に来る試験側の時間依存と判断し、本バッチの変更とは無関係とする。後続で締切に余裕を持たせるか、時計を注入して決定的にするとよい。
2. **保存行の列型の改ざんは隔離の対象外**　登録簿を直接書き換え、`id` 列に BLOB 型の値を入れると、行の読み出しの段で `registry_storage`（JSON-RPC `-32603`）になる。この場合は `tools/list` 全体が失敗し、コア34件も一覧できなくなる。ID が文字列でないため、`unregister` でも除去できない。マニフェストの内容の破損（不正な JSON、非 UTF-8、配列以外、現行規則違反など）はすべて行単位で隔離されることを確認している。また、TEXT 型の主キー列に BLOB を入れられるのは SQL の直接操作だけである。このため、指示書の「保存定義」の範囲外と判断した。後続で、`typeof(id)<>'text'` の行も隔離として表示するか、行の読み出し失敗も行単位で扱うことを検討してほしい。
3. **同梱取り込みと明示登録の競合**　8回の同時実行では、毎回明示登録が先に確定し、同梱が後から拒否された。逆の順序は同時実行では観測できなかった。逐次では両方向（Q2）とも拒否を確認した。両経路が同じ `BEGIN IMMEDIATE` の中で検査することはコードでも確認しており、問題とはしない。
4. **同梱行の自己修復**　同梱ファイルが無変更で残っている場合、壊れた保存行は次の人間の接続でファイルから書き戻される。ファイルを削除すると、その行は既存の仕様どおり削除される。このため、同梱行が隔離として人間に見えるのは、ファイル自体が現行規則に合わなくなった場合（Q5b）に限られる。動作として妥当だが、結果文書に一文添えると利用者に分かりやすい。
5. 判定記録のコミットと push は監督側が行う。

以上から、指示書の作業内容1〜4と受け入れ条件 (a)〜(e)、製品回帰191件、サービス回帰39件、固定3ハッシュ、公開34ツール、レジストリ88,499 B の全バイト一致、外部接続0をすべて満たすと判断し、**OK** とする。
