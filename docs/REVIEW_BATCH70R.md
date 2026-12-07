# 第70Rバッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の `e94a5c55681d3925f76b279c29225c9430967042`（Record publication of the batch 70R legacy embed fix）。範囲は次のとおり。

- 起点：第70バッチ判定記録 `be60e34570a8ba7a33c8cc477df02e0367f804dd`（NG）
- 指示書 `b786ef6f3f4ea1a2c94641fb2c9652c9fa22a75e`（docs/BATCH70R_INSTRUCTIONS.md のみ）
- 実装 `2c8539f22f2623349ea64a5914e8e1edfc335a44`（Preserve non-asset embeds in legacy JSlide files）
- 反映記録 `e94a5c55681d3925f76b279c29225c9430967042`（WORKLOG.md のみ）

実装者の記録（`target/batch70r/` の JSON・ログ、WORKLOG の実測値）は照合の相手として読んだだけで、判定の根拠にはしていない。以下はすべて判定側で再実行した実測である。

| 検証項目 | 結果 |
|---|---|
| (1) 5形の旧 embed を含む .jslide が開け、往復で壊れない | 満たす（判定側で作った16ファイル、office-inspect・office-web の双方。起点 b5b0595 と同じ結果に戻り、a50e352 の NG を再現した上で解消を確認） |
| (2) 回帰（製品259・デスクトップ6×2・サービス39・共同編集79、失敗・無視0、fmt0、clippy0） | 満たす |
| (3) 公開スキーマが第70バッチ時点から不変 | 満たす（docs/schemas 6件すべて a50e352 とバイト一致。受理/拒否表も再実行で一致） |
| (4) 差分の範囲が検証器の方針変更・試験・WORKLOG に収まる | 満たす（本番コードは json.rs の1件のみ） |

## 判定の方法

- **作業環境：** GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker70r` に新しくクローンした（HEAD `e94a5c5`、追跡差分0件）。外側の作業ツリーの外に置いたので、デスクトップの cargo が外側の workspace を誤認する事象（第70判定の留意3）は起きなかった。判定の開始時と記録作成前に `git ls-remote origin refs/heads/main` を確認し、どちらも `e94a5c55…` だった。
- **一時領域：** `TMPDIR=/tank/userdata/codex-tmp`。
- **再実行の条件：** `CARGO_HOME=target/checker62/cargo`、`--locked --offline`、`CARGO_NET_OFFLINE=true`。出力先は新しく作った `target/checker70r/target-{product,collab,desktop}`。ビルド出力の流用は無い。
- **比較用の旧版：** 判定クローンから `b5b0595`（第70の起点）と `a50e352`（第70の対象）の worktree を `target/checker70r/old-*` に作り、`office-inspect`・`office-web` をデバッグビルドした（`target-old-*`）。
- スクリプト・ログ・試験ファイルは `target/checker70r/`（外側の作業ツリーの target 配下）にある。

## 1. 旧形式 embed 5形の読み込みと往復

### 試験ファイル（判定側で独自に作成）

実装者の fixture（`tests/fixtures/legacy/embeds.jslide`）とは別に、`tools/make_legacy.py` で `tests/fixtures/proposal.jslide` を元に16ファイルを作った（`target/checker70r/legacy/`）。

- 5形 × 3配置 = 15ファイル。5形は `{"source":"other.jmd"}`、`{"source":"data/集計.jsheet","view":"table"}`、`{"source":"https://example.test/a.png"}`、`{"caption":"x"}`、attrs なし。配置はスライド本文の items 末尾、発表者ノート `notes_blocks`、本文の callout の `children` に入れ子、の3通り。
- `all-five.jslide`：本文に5形、ノートに5形（各ブロックに旧本文 `content` と未知のトップレベル項目 `x-legacy` を追加）の計10個の embed。

### 往復の手順（`tools/web_roundtrip.py`）

各ファイルの複製を `office-web <file> 0` で開き、HTTP API で次を順に行う。

1. 開く（GET `/api/document`）
2. 無編集の保存（edits 空）→ 全バイトが入力と一致すること
3. 隣の段落（本文先頭の paragraph）の文字を編集して保存 → 保存後の JSON が「入力の該当文字だけを置換したもの」と完全一致し、すべての embed が入力と一致し、`office-inspect` が終了0
4. スライド題の編集（SlideTextEdit）で保存 → 同様に完全一致・embed 一致・inspect 終了0
5. 再読み込み

### 結果（`log/legacy-inspect-old.log`、`log/legacy-web-old.log`、`log/legacy-new.log`）

| 版 | office-inspect | office-web 往復 |
|---|---|---|
| 起点 `b5b0595` | 16/16 開ける | 16/16 PASS |
| 第70 `a50e352` | 16/16 **開けない**（3形は `source` のパターン、caption のみは `"source" is a required property`、attrs なしは `"attrs" is a required property`） | 16/16 起動失敗（同じエラー） |
| 第70R `e94a5c5`（判定側 release ビルド） | 16/16 開ける | **16/16 PASS**（全段階で embed 一致・deck 完全一致・inspect 終了0） |

第70判定の NG を再現した上で、第70Rで起点と同じ挙動に戻ったことを確認した。入れ子・ノート・未知項目付きでも保持される。

### Web UI（Chrome）

- `node --test crates/office-web/tests/legacy-blocks.cjs` を判定側の `office-web` と Chrome（`/opt/google/chrome/chrome`）、playwright-core で実行：3件成功・失敗0（`log/web-legacy.log`、51.1秒）。新規の「legacy JSlide embeds remain opaque…」と既存2件（旧段組み・範囲参照・未知属性付きアセットの保持）を含む。
- 判定側の `all-five.jslide` を Chrome で開いた確認（`tools/ui_check.cjs`、`log/ui-check.log`）：閲覧・編集の両モードで「原文を保持 · embed」のプレースホルダが10個。参照先（`example.test` 等）への通信0件、本文に URL の文字列は出ない。

### 実装の確認

`crates/office-core/src/json.rs` の `is_opaque_embed` は「attrs が公開スキーマの `$defs/assetEmbedAttrs` に合わない（attrs 欠落を含む）」なら不透明、という判定になった。読み込み用検証器も、`embed` については assetEmbedAttrs に合うときだけ既知ブロックの検証を掛け、それ以外は `else: true` で通す。ブロック共通の `id`・`type` の検証は残る（新規試験 `only_asset_embeds_require_known_block_content` が不正 ID の拒否を確認。判定側の release 試験でも成功）。

## 2. 回帰（判定側の再実行、対象 HEAD `e94a5c5`）

| 対象 | 結果 | 時刻（2026-12-07 UTC） |
|---|---|---|
| 製品 `cargo fmt --all --check` | 終了0、出力0 | 19:30:23–19:30:44 |
| 製品 `cargo build --release --workspace --bins` | 終了0 | 19:30:44–19:39:18 |
| 製品 `RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast` | 終了0。20結果行の合計：成功**259**・失敗0・無視0・measured 0・filtered 0。新規2件（`legacy_slide_embeds_survive_save_and_neighboring_paragraph_edit`、`only_asset_embeds_require_known_block_content`）を含む | 19:39:23–20:18:54 |
| 製品 `cargo test … -- --list` | `: test` が259件（実行件数と一致） | 20:18:54–20:19:43 |
| 製品 `cargo clippy --workspace --all-targets -D warnings` | 終了0、warning・error 行0 | 20:19:44–20:24:24 |
| Web HTTP スモーク `smoke.py` | 終了0 | 20:24:24–20:27:10 |
| サービス（判定側 release の `office-mcp`・`office-inspect`） | `Ran 39 tests in 1489.247s` / `OK`。2本の SHA-256 は試験前後で一致 | 20:27:11–20:52:50 |
| 共同編集 fmt / test / clippy | 終了0 ／ 10結果行の合計 成功**79**・失敗0・無視0 ／ 警告0 | 20:52:52–20:57:10 |
| デスクトップ fmt | 終了0、出力0 | 20:57:10–20:57:12 |
| デスクトップ GUI 有効 test / clippy | 成功**6**・失敗0・無視0 ／ 警告0 | 20:57:12–21:05:47 |
| デスクトップ GUI 無効 test / clippy | 成功**6**・失敗0・無視0 ／ 警告0 | 21:05:47–21:06:41 |
| Chrome 互換試験（製品件数とは別） | 3成功・失敗0 | 上記1 |

製品の増分 +2（257→259）は WORKLOG の記載と一致する。CLI の `reads_each_fixture_with_its_canonical_digest` は入力が1件増えた（件数は不変）。

## 3. 公開スキーマ

- `docs/schemas/` の6件（agent-scope、document-acl、mcp-tools、office-file、signing-envelope、workflow-state）は、`a50e352`・`be60e34` のいずれとも差分0、SHA-256 もバイト一致（office-file.json `804413f5…6ed76`、document-acl.json `fe468290…304ce`）。
- 第70判定の `schema_check.py` を Python `jsonschema` 4.25.1 で現 HEAD に再実行：FAILS 0（`log/schema-check.log`）。columns 拒否、embed のアセット参照以外の拒否、`inherit` は `true` のみ受理、のいずれも維持。
- 実装者の fixture `legacy/embeds.jslide` は公開スキーマでは不正（`'other.jmd' does not match '^assets/…'`）で、コアの読み込みでは開ける。読み込み（寛容・保持）と書き出し検証（厳格）の分離が意図どおり働いている。

## 4. 差分の範囲

起点 `be60e34` から `e94a5c5` までは7ファイル。`git diff --check` は終了0。

- 指示書：`docs/BATCH70R_INSTRUCTIONS.md`（+42、単独コミット）
- 本番コード：`crates/office-core/src/json.rs`（+8/−18、検証器の方針変更のみ）
- 試験：`crates/office-core/tests/codec.rs`、`crates/office-inspect/tests/inspect.rs`、`crates/office-web/tests/legacy-blocks.cjs`（共通部分の関数化と新規1件）
- 試験原稿：`tests/fixtures/legacy/embeds.jslide`（新規）
- 記録：`WORKLOG.md`（+97/−0、追記のみ）

公開スキーマ、仕様本文、DECISIONS.md、Web UI の本体（app.ts 等）、第70判定記録は不変。WORKLOG には指示どおり、読み込みと書き出しの分離、FORMAT_SPEC 2.1・2.3 への対応方針、1.7・8.1・8.3 との食い違いの「要確認」が残っている。

## 留意（判定は変えない）

1. **`../outside.png` の扱いが「拒否」から「保持」に変わった。** 旧試験の `assert!(load(…"../outside.png"…).is_err())` は、不透明として往復保持する検査に置き換わった。今回の契約（アセット参照に合わない embed は不透明）からの帰結で、WORKLOG にも明記がある。Web はこの形を埋め込みとして描かずプレースホルダにし、参照先への通信も無いこと（Chrome 試験・判定側の UI 確認）から、パスを辿る危険は判定側では見つからなかった。今後、不透明ブロックの attrs を解釈する機能（書き出し・PDF 等）を追加するときは、この形が入ってくる前提で扱う必要がある。
2. **公開スキーマとプラグイン種別・拡張属性の食い違い**（第70判定の留意1）は、指示どおり範囲外として WORKLOG の要確認に残っている。監督側の判断待ち。
3. **比較用 worktree が残っている。** 判定クローンに `target/checker70r/old-b5b0595`・`old-a50e352` の2件がある。追跡差分には影響しない。

## 再現の手順（判定側）

`/tank/userdata/projects/ai-native-office-suite/target/checker70r/` にある。

- `run.sh`：共通の環境設定とログ記録
- `all.sh`：製品の fmt・build・test・list・clippy、スモーク、サービス、共同編集、デスクトップ
- `old-build.sh`：比較用の旧版（b5b0595・a50e352）の office-inspect・office-web
- `tools/make_legacy.py <repo> <outdir>`：判定用の旧形式 .jslide 16件を生成
- `tools/web_roundtrip.py <office-web> <office-inspect> <file>`：開く・無編集保存・隣接編集・題編集・再読み込みの往復
- `tools/ui_check.cjs <office-web> <file>`：Chrome でのプレースホルダ表示と外部通信の確認
- `tools/schema_check.py <repo>`：公開スキーマの受理/拒否表（第70判定のものを再利用）
- `log/`：各コマンドのログと終了コード
