# 第21バッチ 独立チェッカー判定

**最終判定　OK**（2026-11-30）。起点 `2d5ca1c`、実装 `ce47526`、記録 `f448c33`。`git archive f448c33` を `target/checker21/src` に展開し、実装者とは別の Cargo ホーム（`target/checker21/cargo`。crates.io から Cargo.lock のとおり `cargo fetch --locked` で取得。以後の検証は `CARGO_NET_OFFLINE=true`）と別のビルド先（`target/checker21/build`）で検証した。比較用に起点 `2d5ca1c` も同じ方法で `target/checker21/basebuild` にビルドした。製品183件は全件成功・失敗0・無視0。サービス試験39件も展開ツリーとチェッカービルドで全件成功した。これとは別に独自プローブ92項目（P0〜P9）と起点バイナリとの応答バイト比較を作成し、全件成功した。[バッチ指示書](BATCH21_INSTRUCTIONS.md)・[結果文書](PLUGIN_REGISTRY.md)・[別紙2 第8章](MCP_SPEC.md#8-プラグインによるツール追加)・[D-013](DECISIONS.md#d-013-厳しめのチェッカーが門)

## 受け入れ条件の実測

| 検証 | 結果 |
|---|---|
| 差分の範囲 | `2d5ca1c..f448c33` の9ファイルは `crates/office-mcp/src/`（`main.rs`・`server.rs`・`plugins/mod.rs`・`plugins/manifest.rs`、新規 `plugins/store.rs`）、`crates/office-mcp/tests/`（新規 `plugin_registry_stdio.py`、`stdio.rs` に8試験の追加）、`docs/PLUGIN_REGISTRY.md`（新規）、`WORKLOG.md`（追記のみ。削除行0）。`crates/office-core`・`office-inspect`・`office-pdf`・`office-web`、`crates/office-mcp/Cargo.toml`、`Cargo.toml`／`Cargo.lock`、`tests/fixtures`、`docs/schemas`、`docs/DECISIONS.md`、`services/`、`experiments/` の差分は0。 |
| 製品試験 | `cargo test --locked --workspace` は **183件成功**・失敗0・無視0（office-core 77、office-inspect 2、office-mcp 単体3、実 stdio 78、office-pdf 12、office-web 11）。第20バッチの175件から実 stdio の新規8件（`plugin_registry_*`）が増えた。`cargo build --locked --workspace` 成功。 |
| 書式・警告 | `cargo fmt --check` 出力0 B・終了0。`cargo clippy --locked --workspace --all-targets -- -D warnings` 終了0・警告0。 |
| 固定3ハッシュ | `office-inspect` と、起点・今回の両バイナリによる実 stdio の `file_read_meta` で、週報 `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110`、請求書 `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff`、提案書 `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b`。 |
| 公開ツール・レジストリ | プラグイン無しの `tools/list` は34件、capabilities に `plugins` キーなし。`office-mcp --print-registry` は88,499 B、SHA-256 `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。展開ツリーと作業ツリーの `docs/schemas/mcp-tools.json` の両方と `cmp` で全バイト一致。 |
| 起点との応答比較 | 固定3原稿だけの一時ワークスペースに、起点バイナリと今回のバイナリで同じ要求（initialize、tools/list、office_get_capabilities、file_read_meta×3）を送り、6応答計33,478 B が全バイト一致（実装者の記録値と同じバイト数）。今回のバイナリでは、未登録の候補を `.office-plugin-inbox/` に置いた状態でも同じ6応答が一致した。プラグイン操作をしない接続では `.office-plugin-registry.sqlite3` は作られない。 |
| サービス回帰 | 第18バッチの venv（CPython 3.14.4、LangGraph 1.2.24、langgraph-checkpoint 4.3.2、langgraph-checkpoint-sqlite 3.1.3、`pip check` 問題なし）で、展開ツリーの `services/workflow-langgraph` から `OFFICE_MCP_BIN`／`OFFICE_INSPECT_BIN` をチェッカービルドに指定して `python -B -m unittest discover -v -s tests` を実行。**39件成功**（test_composite 15、test_recovery 6、test_workflow 18）・失敗0・エラー0・スキップ0（329.7秒）。複合の通しは成果物 (1, 1, 2, 1, 13)、PDF 252,693 B。 |
| 通信 | 独自プローブ一式と新規8試験（`cargo test ... plugin_registry_`）をそれぞれ `strace -f -e trace=connect,bind` の下で実行。`connect`・`bind` とも両方で0回。外部接続0。 |
| GitHub 反映 | ローカルの `HEAD` と `origin/main` はともに `f448c33`。 |

## 独自プローブ

同梱の `Harness`（一時ワークスペース、固定週報、合成の本人資格）と `client` だけを土台にし、実 stdio のチェッカービルドに接続して書いた。原文は `target/checker21/probe/probe21.py`・`baseline.py`（Git 管理外）。92項目すべて成功。

| プローブ | 確認したこと | 結果 |
|---|---|---|
| P0 空の状態 | 34件、`plugins` キーなし、登録簿ファイルなし。 | 成功 |
| P1 登録と別枠列挙 | 読み取り・変更の2定義を人間が登録。エージェントの別接続で総数36、`capabilities.tools` はコア34のまま、`plugins=[{plugin_id, version, tools, definition_only}]` が別枠で載る。`plugins`・`actor` 以外の capabilities 項目は空の状態と完全一致。変更定義の注釈は `readOnlyHint=false`・`destructiveHint=false`。人間・エージェントの呼び出しはいずれも `unsupported`・`implemented=false`。未登録の `plugin.*` 名と、管理メソッド名を `tools/call` で呼ぶ場合も `unsupported`。`file_list` は受け入れディレクトリ・登録簿を表示しない。 | 成功 |
| P2 解除の2段階確認 | 最初の応答は `confirmation_required` と差分（before＝全ツール名、after＝[]）。再プレビューは同じトークン。別の人間（A）による同トークン使用は `confirmation_mismatch`。エージェント・サービスは確認済みトークンを使っても、トークン取得の段でも `permission_denied`（トークンは返らない）。不正トークン・未知引数を拒否。確認で解除後、同じトークンの再使用は `not_found`、一覧・capabilities は空の状態と全バイト一致。 | 成功 |
| P2b 世代と期限 | 解除後の再登録は成功し、前の世代のトークンは `confirmation_mismatch`。保存された期限を過去に書き換えたトークンも `confirmation_mismatch`、再発行は別トークンで解除できる。 | 成功 |
| P3 命名 | `Plugin.` 大文字接頭辞、`plugin.nm.DOC_x`・`Search_x`（大小無視の予約語）、空白・改行・全角文字、33文字の局所名、`Office_nm`・`n.m`・末尾空白の ID、コア名 `doc_get`・`office_get_capabilities` の12例を拒否し、各拒否の前後で一覧・capabilities が一致。`-`・`_` を含む32文字の局所名は受理。 | 成功（留意1） |
| P4 共通規約・形式 | 破壊的宣言（two_step でも none でも）、contract 欠落・未知キー、`audit≠host`・`errors≠mcp`、読み取りの two_step・base_revision 必須、変更系の `minimum` 0・1.5、`type` 配列、`required` 欠落、`base_revision=none`、受け入れ経路からの同梱実装指定、実行プログラム指定、未知のツールキー、配列ルートのスキーマ、outputSchema・read_only 欠落、空説明、外部 `$ref`、良1＋不良1の混在、未知のマニフェストキー、空版・空ツール一覧・plugin_id 欠落、壊れた JSON、同名ツール重複の計27例をいずれも拒否し、状態は不変。混在例で良い方も公開されない（全件拒否）。 | 成功 |
| P5 衝突と同梱 | 公開中 ID の再登録は `duplicate_plugin`、状態不変。`.office-plugins/` の同梱定義は、エージェントの接続開始では公開されず、人間の接続開始で公開される。受け入れ経路から同梱と同じ ID の登録は `duplicate_plugin`。 | 成功 |
| P6 同時登録 | 6プロセスが同じ ID を別ファイルから同時に登録。成功1・`duplicate_plugin` 5、公開されたのは勝者のツール1件だけ。 | 成功 |
| P7 ロールバック | 登録簿の監査表に挿入を拒否するトリガーを外から付けた状態で、登録・解除プレビュー・確認済み解除はいずれも失敗し、一覧・capabilities は不変、プレビューの確認行も残らない（トークンは返らない）。トリガーを外すと、同じトークンで解除できる。 | 成功 |
| P8 管理監査 | 登録簿の監査に、エージェント・サービスの拒否6件を含む全操作が主体・成否・引数ハッシュで残る。マニフェスト本体は監査に入らない。`DELETE FROM audit` は追記専用トリガーで拒否される。 | 成功 |
| P9 確定内容の保持 | 登録後に受け入れ元ファイルを別定義に書き換えて再接続しても、公開は登録時の定義のまま。 | 成功 |

## 指示書への適合

- 1（受け入れ判定）　マニフェストは第12バッチの `plugin_id / version / tools` 形式に `contract` を足したもので、コア名は静的レジストリと同じ `registry::catalog()` から引くため二重管理がない。決定と理由は結果文書に記録されている。命名規約（`plugin.<id>.<tool>`、8予約接頭辞の拒否、各1〜32文字の ASCII 英数字・`_`・`-`）は `manifest.rs` で機械的に検証され、P3 と同梱試験で固定されている。機械的検証と宣言確認の切り分けは結果文書の表に明記されている。衝突・重複・欠落は構造化エラーで拒否され、公開状態は変わらない（P4・P5・P7）。
- 2（公開と列挙）　プラグインは `plugins` の別枠に入り、`capabilities.tools` はコア34件のまま（P1）。プラグイン無しでは34件・レジストリ全バイト・従来の capabilities が起点と一致する（起点バイナリとの比較）。呼び出しは「構造化した `unsupported` を返す」方式に決め、理由が記録されている。黙った成功はない。
- 3（権限と隔離）　登録・解除は人間の主体だけで、エージェント・サービスはトークン取得の段から拒否される（P2・P5）。読み込み元はワークスペースの `.office-plugin-inbox/` 直下の通常 JSON に限られ、URL・絶対パス・階層移動・リンクは同梱試験で拒否される。外部接続0。差分範囲は office-mcp・試験・結果文書・WORKLOG に限られ、レジストリは無変更。
- 4（試験）　実 stdio の (a)〜(f) を覆う新規8試験が存在し、全件成功する。件数（175＋8＝183）が結果文書と WORKLOG に明記されている。
- 5（要確認）　TSA・L2 運営者証明書、D-011・D-014・D-015、動的コードロード、N2・N3、CRDT、PostgresSaver、第20バッチの留意3件が WORKLOG と結果文書に残っている。

## 指摘・留意（判定を変えないもの）

1. plugin_id の一致判定は大文字小文字を区別するため、`n-m_9` と `N-m_9` のように大小だけが違う ID を別プラグインとして同時に公開できる（P3）。予約接頭辞は大小を無視して拒否しているので、ID についても大小を無視した重複検査を入れるか、小文字に限るかを検討してほしい。AI が取り違えるおそれを減らせる。
2. 公開中の定義は、一覧・capabilities・呼び出しのたびに登録簿から再コンパイルされる。保存された定義が1件でも将来の規則（例: コア名の追加）でコンパイルできなくなると、`tools/list` と `office_get_capabilities` 全体がエラーになる。現在は計画名もコア名に含めているため起こりにくいが、後続で1件ずつ隔離する扱いを検討するとよい。
3. 解除の最初の応答は `ok=false`・`error.code="confirmation_required"` の形で、トークンと差分を最上位に持つ。管理メソッドの戻り値としては結果文書に記載のとおりだが、AI クライアント側は `ok=false` を失敗と誤認しないよう `error.code` で分岐する必要がある。
4. 判定記録のコミットと push は監督側が行う。

以上から、指示書の 1〜5 と受け入れ条件 (a)〜(f)、製品回帰183件・サービス回帰39件・固定3ハッシュ・公開34ツール・レジストリ全バイト一致・外部接続0をすべて満たすと判断し、**OK** とする。
