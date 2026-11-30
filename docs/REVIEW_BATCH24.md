# 第24バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点は第23バッチ判定記録 `ab75b0e`、指示書 `7b54e36`、実装 `d17595b`、push 記録 `6db343c`。`git archive 6db343c` を `target/checker24/src` に展開して検証した。Cargo ホームは実装者とは別の `target/checker24/cargo` とし、crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得した（終了コード0）。以後の検証は `CARGO_NET_OFFLINE=true` で行った。ビルド先も別の `target/checker24/build` とし、Clippy だけは `target/checker24/clippy` を使った。比較用に `git archive ab75b0e` を `target/checker24/basesrc` に展開し、`target/checker24/basebuild` にビルドした。`ab75b0e..7b54e36` の差分は `docs/BATCH24_INSTRUCTIONS.md` だけなので、比較用の製品コードは起点と同一である。作業ツリーのビルド成果物は使っていない。ツールチェーンは cargo 1.100.0、rustc 1.100.0。[バッチ指示書](BATCH24_INSTRUCTIONS.md)・[結果文書](PLUGIN_ROW_AUDIT.md)・[第23バッチ判定](REVIEW_BATCH23.md)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `ab75b0e..6db343c` の差分は8ファイル（追加216行・削除3行）。内訳は `docs/BATCH24_INSTRUCTIONS.md`（新規32行）、`crates/office-mcp/src/plugins/store.rs`（追加4行）、`crates/office-mcp/tests/plugin_row_stdio.py`（新規シナリオ3件と既存1件の期待値更新）、`crates/office-mcp/tests/stdio.rs`（3試験追加）、`docs/PLUGIN_HARDENING.md`（2段落の書き換え）、`docs/PLUGIN_ROW_AUDIT.md`（新規）、`docs/PLUGIN_ROW_ISOLATION.md`（1段落追加）、`WORKLOG.md`（追記22行・削除0行）。`office-core`・`office-inspect`・`office-pdf`・`office-web`、`row.rs`・`mod.rs`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`docs/DECISIONS.md`、`services/` の差分は0。`git diff --check` は空。 |
| ビルド | `cargo build --locked --workspace` は展開ツリー・起点ツリーとも成功（終了コード0）。 |
| 製品試験 | `RUST_TEST_THREADS=2` で `strace -f` の計測下に `cargo test --locked --workspace` を実行し、**200件成功**・失敗0・無視0（終了コード0）。内訳は office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 95、office-pdf 12、office-web 11。新規の `plugin_row_audit_*` 3件はすべて成功。197＋3＝200 で、結果文書・WORKLOG の記載と一致する。 |
| 書式・警告 | `cargo fmt --check` は出力0 B・終了コード0。`cargo clippy --locked --workspace --all-targets -- -D warnings` は終了コード0・警告0。 |
| 通信（製品） | 製品試験全件と子プロセスの `connect`・`bind` は **0回**。独自プローブ一式・起点比較・新旧対照も、同じ計測でいずれも0回。 |
| サービス回帰 | 第18バッチの venv を使い、展開ツリーの `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests` を実行した。`OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` は最終製品のチェッカービルド。**39件成功**（test_composite 15、test_recovery 6、test_workflow 18）、失敗・エラー・スキップ0（759.908秒、終了コード0）。複合の通しは成果物 (1, 1, 2, 1, 13)、PDF 252,693 B、週報ハッシュは固定値と一致。 |
| 通信（サービス） | 子プロセスを含めて `strace` で計測した。IP の `connect` 22回はすべて `127.0.0.1` 宛て。IP の `bind` は `127.0.0.1` に4回、`::1` に18回。Unix ソケットの接続試行は `/var/run/nscd/socket` への8回で、すべて `ENOENT`。外部接続は **0回**。回数は実装者の記録と一致した。 |
| 固定3ハッシュ | チェッカービルドの `office-inspect` と、実 stdio の `file_read_meta`（起点・最終の両バイナリ、プローブ R3）で一致した。週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件。capabilities に `plugins`・`plugins_quarantined` のキーはなく、登録簿ファイルも作られない。`office-mcp --print-registry` は **88,499 B**、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリーと作業ツリーの両方の `docs/schemas/mcp-tools.json` と `cmp` で全バイト一致した。 |
| 起点との応答比較 | 固定3原稿を置いた一時ワークスペースで、起点と最終の両バイナリに同じ要求を1件ずつ順に送った（initialize、tools/list、office_get_capabilities、file_read_meta×3）。6応答は両版とも計33,478 B、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396` で、全バイト一致した。実装者の記録と同じ値である。ワークスペースには `team` 以外の項目が作られなかった。 |
| GitHub 反映 | `git ls-remote origin refs/heads/main` とローカル `HEAD` はどちらも `6db343c8274815088a0a1522fa2631844f3032da`。検証開始時点の作業ツリーはクリーンだった。 |

## 独自プローブ

実装者の試験の補助関数（`Harness`・`client`・`declaration`・`stage`・`request`・`view`）だけを土台に新しく書き、実 stdio のチェッカービルドに接続した。原文は `target/checker24/probe/probe24.py`（Git 管理外、SHA-256 `f01f3071025099a927324a7ea156b0cb9020e7871040810cdb8454014dca1cd3`）。**113項目すべて成功**し、通信は0回だった。各解除では共通して次を確かめた：プレビューの `quarantine` が一覧と一致し `diff.before`/`after` が空、エージェント・サービスは確定を `permission_denied`、別の人間（`user:alice`）は `confirmation_mismatch`、確定応答が `{ok:true, status:"unregistered", row_ref, plugin_id}` と完全一致、対象行は `manifest` だけが NULL で他の行は全列・保存型まで不変、所有者の監査はプレビュー（`confirmation_required`・`confirmed=false`）と確定（`success`・`confirmed=true`）の2件で、どちらも期待どおりの `plugin_id` と同じ `row_ref`、全監査項目に `plugin_id` キーがあり引数は `sha256` のみ、確認トークンは監査本文に無い、同じトークンの再利用は `confirmation_mismatch`、同じ参照の再照会は `not_found`。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| R1 読めるID | 登録 `Keep` を公開したまま、マニフェストに `Other` と書いた4行を SQL で追加した：`Gen-A`（世代 BLOB）、`Src_9`（取り込み元 BLOB `bad.json`）、`a:b`（`:` を含むID、世代 BLOB）、`Both`（世代・取り込み元とも BLOB）。公開一覧と隔離を除く capabilities は基準と一致し、隔離一覧の `plugin_id` は4行の保存IDどおり。4行を `row_ref` で順に解除し、成功応答・プレビュー監査・確定監査・別の人間の `confirmation_mismatch`（`error.details` と監査）のすべてに、マニフェストの `Other` ではなく保存ID（`Gen-A`・`Src_9`・`a:b`・`Both`）が入った。`:` を含むIDも同様に記録された。従来の `plugin_id` 指定で読めるIDの隔離行 `ById` を解除した経路も、応答と監査に `ById` が入った。再起動後は基準状態に戻った。 | 成功 |
| R2 読めないID | 公開中の TEXT `Twin` と、同じ綴りの BLOB `Twin` を共存させた。さらに非UTF-8の TEXT ID（世代も BLOB）、NULL ID、BLOB ID `Keep3`（世代・取り込み元も BLOB）を追加した。4行とも `column="id"`、`plugin_id` 無し、`row_ref` はすべて別。4行を順に解除し、成功応答と監査の `plugin_id` は明示的な `null`、監査の `row_ref` は対象行の参照と一致した。BLOB `Twin` の解除後も TEXT `Twin` の公開は続き、再起動後の一覧・capabilities は隔離の無い基準と一致した。 | 成功 |
| R3 プラグイン無し | 34件、`plugins` 系キー無し、固定3ハッシュ一致、登録簿ファイル無し。 | 成功 |
| 新旧対照 | 同じ入力（`Keep` と世代 BLOB の `Gen-A`）を起点と最終のバイナリに送った。隔離診断と `row_ref`（`2:317a87fa…`）は両版で一致。起点は成功応答に `plugin_id` が無く、監査はプレビュー・確定とも `null`。最終版は成功応答に `"plugin_id":"Gen-A"`、監査は両方 `Gen-A`。第23バッチ留意1が解消されたことを確認した。 | 成功 |

プローブ作成中に、解除済みで取り込み元の印を持つ行（`Src_9`・`Both`・`Keep3`）が、次の人間（`user:alice`）の接続時に行ごと削除され、監査に `bundled/remove` が記録されることを観測した。第23バッチ P1 補足と結果文書「人間による解除」3 に書かれた整理の動作で、プローブでは解除済み行を除いて比較した。この整理の監査も、読めるIDでは `plugin_id`（`Both`・`Src_9`）、読めないIDでは `null` を記録していた。

## 実装の読み取り

- 変更は `store.rs` の4行だけである。`unregister` の確定経路で、`prepare_removal` が書き込みトランザクション内で行を引き直して作った `quarantine` 診断の `plugin_id` を、`details["plugin_id"]` に入れる。読めないIDでは `Option::None` が JSON の `null` になる。これが成功応答と `confirmation_mismatch` の `error.details` の両方に入る。プレビューは応答の形を変えず、`audit` が `result["quarantine"]["plugin_id"]` を参照する順序を1つ足した。成功応答の `plugin_id` キーは常にあるため、`null` でも後段の引数側へは落ちない。
- 保存IDの出所は照合済みの行の診断で、マニフェストや引数ではない。R1 でマニフェストに別IDを書いても保存IDが記録されることを確認した。確認トークンの束縛（操作・主体・指定方法・参照）、人間に限る入口判定、`WHERE rowid=?` で1行だけを更新して変更行数を検査する処理、監査失敗時の巻き戻し（実装者試験の `fail_audit` トリガー）はいずれも変更されていない。
- 公開状態（`tools/list`、capabilities、`plugins_quarantined` の項目）の形は変わっていない。変わったのは確定応答と `confirmation_mismatch` の `details` に `plugin_id` キーが加わった点だけで、指示書 1 の「応答と監査」の範囲内である。既存試験 `blob_id` の期待値もこれに合わせて `"plugin_id": None` を足しただけである。
- 文書：`PLUGIN_ROW_ISOLATION.md` に TEXT/BLOB 共存の段落が加わり、BLOB 行は公開されず隔離に現れること、公開と隔離の両方にあるように見え得ること、隔離側の解除後も TEXT 行の公開が続くことが書かれている（R2 で実測と一致）。`PLUGIN_HARDENING.md` の本文から「正確な保存ID」の表現は消え、`plugin_id` は UTF-8 の TEXT として読める場合だけ載り、読めない場合は省略して `row_ref` で特定する、と現行の表示形に一致した。解除手順の段落も `plugin_id` または `row_ref` を渡す形に直っている。リポジトリの文書で「正確な保存ID」の表現が残るのは過去の判定・指示書だけである。読めるID・読めないIDの区別は `PLUGIN_ROW_AUDIT.md` の表に明記されている。

## 指摘・留意（判定を変えないもの）

1. **入口で拒否された要求の監査は、読めるIDでも `plugin_id=null`**　エージェント・サービスが `row_ref` で解除を試みた場合、`human_id` 判定で行を読む前に拒否するため、監査の `plugin_id` は `null` で、`row_ref` だけが残る（R1 の各行で観測）。結果文書の自己検証にも書かれており、行を読まずに拒否する設計として妥当である。ID で監査を検索する運用では、拒否された試行は `row_ref` で引く必要がある。
2. **`PLUGIN_ROW_ISOLATION.md` の監査の一文**　「文字列にできないIDは `plugin_id=null`」はそのまま残っている。現行の挙動と矛盾はしないが、読めるIDは記録されることまでは書いていない。詳細は `PLUGIN_ROW_AUDIT.md` の表にあるので、後続で同文書へのリンクを添えるとよい。
3. 判定記録のコミットと push は監督側が行う。

以上から、次のすべてを満たすと判断し、**OK** とする：指示書の作業内容1〜4、受け入れ条件 (a)〜(c)（(d) の push と push 記録は `6db343c` で確認済み）、製品試験200件の全件成功（既存197件を下回らない）、fmt 出力0、Clippy 警告0、サービス回帰39件、固定3ハッシュ、公開34ツール、レジストリ88,499 B の全バイト一致、外部接続0。
