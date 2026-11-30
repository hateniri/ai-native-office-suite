# 第23バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第22バッチ判定の書式修正 `e958023`、指示書 `e5a957a`、実装 `121ecd9`、push 記録 `107237e`。`git archive 107237e` を `target/checker23/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker23/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した。以後の検証は `CARGO_NET_OFFLINE=true` で行った。ビルド先も別の `target/checker23/build` とし、Clippy だけは `target/checker23/clippy` を使った。比較用に `git archive 16d1aaf` を `target/checker23/basesrc` に展開し、`target/checker23/basebuild` にビルドした。`16d1aaf..e958023` の差分は `WORKLOG.md` だけなので、製品コードは起点と同一である。作業ツリーのビルド成果物は使っていない。[バッチ指示書](BATCH23_INSTRUCTIONS.md)・[結果文書](PLUGIN_ROW_ISOLATION.md)・[第22バッチ判定](REVIEW_BATCH22.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `e958023..107237e` の差分は9ファイル。内訳は `docs/BATCH23_INSTRUCTIONS.md`（新規）、`crates/office-mcp/src/plugins/`（新規 `row.rs`、`mod.rs`・`store.rs`）、`crates/office-mcp/tests/`（新規 `plugin_row_stdio.py`、`stdio.rs` に6試験追加）、`docs/PLUGIN_HARDENING.md`（1段落追加）、`docs/PLUGIN_ROW_ISOLATION.md`（新規）、`WORKLOG.md`（追記22行・削除0行）。`office-core`・`office-inspect`・`office-pdf`・`office-web`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`docs/DECISIONS.md`、`services/` の差分は0。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` は展開ツリー・起点ツリーとも成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=2` で `strace -f` の計測下に `cargo test --locked --workspace` を実行し、**197件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 92、office-pdf 12、office-web 11。新規の `plugin_row_isolation_*` 6件はすべて成功。191＋6＝197 で、結果文書・WORKLOG の記載と一致する。今回は第22バッチ留意1の時間依存の失敗は出なかった。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブ一式と起点比較も、同じ計測でいずれも0回。 |
| サービス回帰 | 第18バッチの venv を使い、展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` は最終製品のチェッカービルド。**39件成功**（test_composite 15、test_recovery 6、test_workflow 18）、失敗・エラー・スキップ0（627.564秒）。複合の通しは成果物 (1, 1, 2, 1, 13)、PDF 252,693 B。 |
| 通信（サービス） | 子プロセスを含めて `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。回数は実装者の記録と一致した。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と、実 stdio の `file_read_meta`（起点・最終の両バイナリ）で一致した。週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugins`・`plugins_quarantined` のキーはない。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリーと作業ツリーの両方の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点と最終の両バイナリに同じ要求を1件ずつ順に送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。6応答は計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、全バイト一致した。この値は実装者の記録と同じである。登録簿ファイルは作られなかった。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `107237e001f043db49323e151533218316df22bc`。検証開始時点の作業ツリーはクリーンだった。 |

## 独自プローブ

実装者の試験の補助関数（`Harness`・`client`・`declaration`・`stage`・`install`・`manifest`・`view`・`request`）だけを土台に書き、実 stdio のチェッカービルドに接続した。原文は `target/checker23/probe/probe23.py`（Git 管理外）。**69項目すべて成功**し、通信は0回だった。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| P1 同時に複数の壊れ方 | 健全な同梱1件と登録 `Good` を置いた状態で、SQL の直接操作で5行を追加した。内訳は BLOB 型ID（`X'426164'`）、非UTF-8 の TEXT 型ID、NULL ID、BLOB 型の世代（ID `Gen`）、BLOB 型の取り込み元（ID `Src`）。新しい人間の接続では、一覧と、隔離を除いた capabilities が基準と完全一致した。`plugins_quarantined` には5行すべてが `unreadable_column` として載った。各項目には `column`（id×3・generation・source）、メッセージ、`row_ref` が付き、`plugin_id` は読める2行だけに出た。週報の `file_read_meta` のハッシュは一致し、同梱ツールの集計は26ブロック。`Good` には定義のみの通常応答が返った。隔離中の `plugin.Gen.outline` は未対応ツールとして扱われ、公開されなかった。エージェントとサービスの新規接続では、一覧が人間と同じで、隔離表示はない。5行すべての `row_ref` プレビューは `permission_denied` になった。ここまで全行の型と値は完全一致した。続いて人間が1行ずつ2段階で解除した。各回、プレビューの `quarantine` は表示と一致し、`diff.before`/`after` は空だった。人間のトークンを持たせたエージェント・サービスは `permission_denied`、別の人間（`user:alice`）は `confirmation_mismatch`。確定は `unregistered` で、対象行は `manifest` だけが NULL になり、他の行は変わらなかった。同じトークンの再利用は `confirmation_mismatch`、同じ参照の再照会は `not_found`。最後は基準状態に戻った。監査には `confirmed=true` が5件あり、すべて所有者の操作。全監査項目で、引数は `sha256` だけを記録していた。 | 成功（留意1） |
| P1 補足 同梱元を持つ解除済み行 | `Src` 行（取り込み元が BLOB `z.json`、該当ファイル無し）は、解除後の次の人間の接続で行ごと削除された。結果文書「人間による解除」3 に書かれた整理の動作で、解除まではデータを保持していた。消えたのはこの1行だけだった。 | 成功（仕様どおり） |
| P2 参照と引数 | `row_ref` の次の変形はすべて `validation_failed` または `not_found` になった：先頭0、`+`／`-` 符号、大文字の16進、63桁、i64 を超える行番号、ハッシュ無し、空文字、余分な `:x`。指紋が違う参照と、健全な行の行番号を指す参照は `not_found`。`row_ref` と `plugin_id` の同時指定、どちらも無い指定、未知フィールドは `invalid_arguments`。`row_ref` のプレビューで得たトークンを `plugin_id: "Keep"` に流用しても `confirmation_mismatch` になり、`Keep` は公開のまま残った。VACUUM の後も参照は変わらず（行番号は維持された）、元のトークンで解除できた。 | 成功 |
| P3 再起動と同じ綴り | `Keep` を登録してから ID を BLOB に変えた。再起動の前後で `row_ref` は同じで、全列が一致した。この状態で同じ綴りの TEXT ID `Keep` を新たに登録すると受理され、BLOB 行は隔離のまま全列が保たれた。 | 成功（留意2） |
| P4 プラグイン無し | 34件、`plugins` 系キー無し、固定3ハッシュ一致、登録簿ファイル無し。 | 成功 |

## 実装の読み取り

- `row.rs` は行を `ValueRef` のまま読み、`id`・`generation` は UTF-8 の TEXT、`source` は UTF-8 の TEXT または NULL として、行ごとに検証する。`manifest` は TEXT・BLOB・NULL を受け付ける。列が TEXT 型宣言なので、INTEGER や REAL は格納時に TEXT に変換され、実際に問題になるのは BLOB・非UTF-8・NULL である。`StoredRow::read` が失敗するのは列番号の誤りだけで、SQLite がクエリを継続できない場合は従来どおり `registry_storage` になる。指示書 1 の「行単位で読み出しに失敗する行」は、この実装ではSQLite型と UTF-8 の失敗として扱われており、結果文書にもその範囲が明記されている。
- `row_ref` は `rowid:sha256(4列の保存型と値)`。確定時には `prepare_removal` が同じ書き込みトランザクション（`BEGIN IMMEDIATE` とセーブポイント）の中で行を引き直し、参照を再計算して照合する。確認トークンは操作、主体、指定方法、参照に束縛される。キーは `row:` で始まり、`:` を含む保存IDには `id:` を付けるので、通常IDの確認と衝突しない。更新は `WHERE rowid=?` で1行に限り、変更行数が1でなければ失敗する。監査はセーブポイント確定の後に同じトランザクションで追記され、監査に失敗すると全体が巻き戻る（実装者試験の `fail_audit` トリガーで確認済み）。
- エージェント・サービスの拒否は `manage` の入口の `human_id` 判定で行う。プレビューと確定のどちらも拒否される経路で、従来から変わっていない。
- `sync_bundled` は読めない同梱行の ID・ファイル名を保留し、その行を上書きしない。解除済みでファイルの無い行だけを削除する。実装者試験と P1 補足で、両方の動作を確認した。
- コードは小さな `row.rs` と、`RemovalTarget`・`Removal`・`prepare_removal` に分けて整理されている。旧来の `plugin_id` 経路、既存トークンのキー、プレビューの宣言順も維持されている。コメントは理由を述べる最小限のもので、D-010 の基準で問題はない。

## 指摘・留意（判定を変えないもの）

1. **読めるIDの行を `row_ref` で解除すると、監査の `plugin_id` が null になる**　世代や取り込み元だけが読めない行（P1 の `Gen`・`Src`）は、隔離一覧に `plugin_id` が表示される。それでも `row_ref` で解除すると、監査項目と成功応答の `plugin_id` は null になった。監査は `result`・`error.details`・引数の `plugin_id` しか見ないためである。結果文書は「文字列にできないIDは `plugin_id=null`」と書いており、読めるIDなら記録されると読める。`row_ref` には行番号が含まれ、行も残るので追跡はできる。ただし、監査を ID で検索すると漏れる。後続で、読める場合は `quarantine.plugin_id` を応答と監査に含めるとよい。
2. **同じ綴りの TEXT ID と BLOB ID は共存できる**　BLOB 型IDの行が隔離されている間も、同じ綴りの TEXT ID を新たに登録できる。SQLite の比較では保存型の違う値は等しくならず、`has_case_variant` もこの行を競合とみなさない。BLOB 行は公開されず、TEXT と BLOB を区別するという結果文書の方針とも整合するので、問題とはしない。ただし、利用者が「同じプラグインが隔離と公開の両方にある」と見える状態になり得る。`PLUGIN_ROW_ISOLATION.md` に一文添えるとよい。
3. **`PLUGIN_HARDENING.md` の既存文言**　`plugins_quarantined` の項目に「正確な保存ID」を載せるという既存の段落は、今回から `plugin_id` が無い場合があることを反映していない。追記した段落からのリンクで補えているが、後続で文言を合わせるとよい。
4. 判定記録のコミットと push は監督側が行う。

以上から、次のすべてを満たすと判断し、**OK** とする：指示書の作業内容1〜4、受け入れ条件 (a)〜(e)、製品試験197件の全件成功（既存191件を下回らない）、fmt 出力0、Clippy 警告0、サービス回帰39件、固定3ハッシュ、公開34ツール、レジストリ88,499 B の全バイト一致、外部接続0。
