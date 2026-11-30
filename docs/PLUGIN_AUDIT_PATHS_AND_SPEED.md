# 第26バッチ　プラグイン解除の監査経路とPDF締切試験の短縮

第25バッチの独立判定 `632df74` と指示書 `8655cba` を起点に、登録解除で記録されるID・行参照を実stdioで確認し、PDF公開時の締切試験を短縮した。変更は試験と文書に限った。[指示書](BATCH26_INSTRUCTIONS.md)・[第25バッチ独立判定](REVIEW_BATCH25.md)

## 対象の指定と監査に残る値

新規の実stdio試験は、保存IDが読めて世代列が壊れた `Gen-A` と、登録されていない `NeverRegistered` を使う。下表は送った解除要求と、登録簿の `audit` から読み戻した23件の内訳である。すべての項目に `plugin_id` キーがある。「省略」は `row_ref` キー自体がないことを示す。[運用文書の対応表](PLUGIN_ROW_AUDIT.md#保存idの扱い)・[実stdio試験](../crates/office-mcp/tests/plugin_row_stdio.py)

| 解除要求 | 監査の結果 | `plugin_id` | `row_ref` | 件数 |
|---|---|---|---|---:|
| エージェント・サービスがIDを指定。各主体がプレビュー・確定を試行 | `permission_denied` | 引数の `Gen-A` 4件、`NeverRegistered` 4件 | 省略 | 8 |
| 同じ主体が有効な行参照を指定 | `permission_denied` | `null` | 引数の参照 | 4 |
| 同じ主体が形式不正の `1:not-a-fingerprint` を指定 | `permission_denied` | `null` | 省略 | 4 |
| 人間が同じ不正な行参照を指定 | `validation_failed`（`invalid_arguments`） | `null` | 省略 | 2 |
| 人間が有効な参照でプレビューし、発行されたトークンで確定 | `confirmation_required`、`success` | 保存ID `Gen-A` | 照合した参照 | 2 |
| 別の人間が同じ参照と他人のトークンで確定を試行 | `confirmation_mismatch` | 保存ID `Gen-A` | 照合した参照 | 1 |
| 解除済みの参照で人間が再照会・再確定 | `not_found`、`confirmation_mismatch` | `null` | 引数の参照 | 2 |

ID指定の入口拒否では引数の綴りが残るため、未登録のIDでも検索に現れる。上の23件を `plugin_id=Gen-A` で検索すると7件、対象の `row_ref` で検索すると9件だった。拒否・確認待ちの間は保存行の全列が一致し、引数欄はダイジェストだけだった。第25バッチのチェッカービルドでも同じ23件を照合した。

人間によるID指定も別途確認した。健全な `Keep` のプレビュー・確定にはIDだけが残り、世代列が壊れた `Gen-A` ではIDと照合した参照が残った。未登録IDの `not_found` には引数のIDだけが残った。ID自体が読めない行の既存試験でも、人間が参照で解除すると明示的な `null` と参照が残った。文書と実測は一致した。

## 締切までの待ち時間

第25バッチでは、最初の変換器起動にかかった時間の3倍（最低15秒）を次の起動待ち上限とし、その1秒先に締切を置いていた。初回起動の費用を含むため、2回目の変換器がすでに入口にいても数十秒待っていた。

今回の試験では、締切を設けずに変換器の入口で原稿を外部編集し、次の変換では同じ入口で元のバイト列に戻す。どちらも異なる版への更新であり、`revision_conflict`、承認待ち、PDF・保存行0件を検査する。2回目のワークフロー開始から変換器入口までの実測を `t` 秒とし、締切場面の起動待ち上限を **`max(5, 4 × t)` 秒**とした。5秒は、第25バッチの12並列で観測した温まった入口までの最大1.017秒に4倍の余裕を取った値を上回る。遅い環境ではその場の実測に従って上限が延びる。[試験コード](../crates/office-mcp/tests/finalize_stdio.py)

実際の開始要求に設定するUTC締切は上限の1秒先である。変換器は入口で単調時計とUTCを同じファイルに記録する。試験は入口が締切前であることを確認し、締切到達後に変換器を解放する。承認応答の `validation_failed`・`status="expired"`、締切以降のサービス主体の失効イベント1件、PDF確定イベント・保存行・出力PDFがすべて0件であることを検査する。[製品の公開直前の再確認](../crates/office-mcp/src/workflow/finalize.rs)

### 1試行の実測時間

2026-11-30 UTC、8コアで各試行に新しい一時ワークスペースを割り当て、同一の製品バイナリを使った。`strace -f` で子プロセスも追跡し、`/usr/bin/time` でPython試験プロセスの起動から終了までを個別に測った。短縮後の数値には、原稿を元に戻す追加の変換も含む。

| 実行条件 | 成功 | 1試行の最短（秒） | 中央値（秒） | 最長（秒） |
|---|---:|---:|---:|---:|
| 短縮前、12並列 | 12/12 | 49.61 | 56.905 | 62.42 |
| 短縮後、12並列 | 12/12 | 27.75 | 30.215 | 31.61 |
| 同じ12並列組で旧版・新版を交互に起動、旧版の6試行 | 6/6 | 62.08 | 62.525 | 64.39 |
| 同じ組の新版の6試行 | 6/6 | 32.20 | 33.050 | 33.96 |
| 短縮後の追加負荷、12並列の2組目 | 12/12 | 37.81 | 42.400 | 46.04 |
| 短縮後の追加負荷、12並列の3組目 | 12/12 | 61.83 | 67.100 | 70.58 |

最初の前後比較では、1試行の中央値を **26.690秒（46.9%）短縮**した。変換器入口から締切までの中央値は34.421秒から5.692秒になった。同じ時刻に混在させた比較でも1試行の中央値は47.1%短くなった。

短縮後の12並列3組では、最初の起動に10.118〜35.072秒、2回目の起動に0.201〜1.851秒を要した。締切場面の上限は5.000〜7.403秒、実際の入口までは0.182〜2.143秒だった。3組目では初回起動に時間を要し、試験全体の中央値も67.100秒になった。**並列試行は新版42/42件成功**（3組の36件と混在組の6件）。別にワークスペース全件のRust試験入口でも成功した。

### 検証力と生存性の上限

第25バッチのチェッカーが作成した2本の変異バイナリに短縮後の試験を実行した。コミット直前の締切再確認を欠く M1 は外部編集・復元を通過し、締切場面で `workflow_approve` が `ok=true`・`completed`・`finalized` を返したため失敗した。原稿再確認を欠く M2 は最初の外部編集を見逃して同じ成功応答を返し、その場面で失敗した。どちらも終了コード1で、誤った公開を検出した。[変異の由来](REVIEW_BATCH25.md#検証力変異)

試験プロセス自体の停止を検出する上限は次の3種類である。補助プローブで承認送信または応答の引き渡しを意図的に停止し、各メッセージで試験が失敗することを確認した。製品の締切超過として成功するには、入口を通過した後の失効応答とイベントが必要になる。

| 待つ箇所 | 上限 | 実測した失敗メッセージ |
|---|---|---|
| 締切なしの変換器入口（初回・復元） | 各60秒 | `edit: timed out waiting for converter entry (60.000s)`（復元時の接頭辞は `restore`） |
| 締切場面の変換器入口 | `max(5, 4 × t)` 秒 | `deadline: timed out waiting for converter entry (5.000s)` |
| 変換器解放後の承認応答 | 各20秒 | `deadline: timed out waiting for vote response after converter release (20s)` |

## 回帰と固定出力

| 検証 | 実測 |
|---|---|
| 製品 | ワークスペースのビルド成功。既存200件＋新規1件で **201件全件成功**（実stdio 96件）、失敗0・無視0。`cargo fmt --check` は出力0 B、全ターゲットの Clippy は警告0。 |
| LangGraphサービス | 最終製品バイナリで **39件全件成功**（529.420秒）、失敗・エラー・スキップ0。 |
| 通信 | 製品全件、短縮前後の並列試行、変異2本は子プロセスを含めて `connect`・`bind` 各0回。サービスのIP接続22回はすべて `127.0.0.1` 宛て。IPの `bind` は `127.0.0.1` に4回、`::1` に18回。ローカルUnixソケットへの試行8回はすべて `ENOENT`。外部接続0回。 |
| プラグイン無し | 公開34ツール。`--print-registry` と `docs/schemas/mcp-tools.json` は **88,499 B全バイト一致**。SHA-256 は `48b7f8a795a23805d2e2c1a7cb7e8c46d7d0d9494939b3bdc0d5370d3ac2882d`。起点の製品と実stdioの6応答（初期化・一覧・capabilities・固定3原稿のメタデータ）も33,478 B全バイト一致、SHA-256 `cc0f387901ac0df6934e116346465a34c8376cca78411c5757b3176a0ad44396`。 |

| 固定原稿 | 実stdioの `file_read_meta` と `office-inspect` で一致した正規化 SHA-256 |
|---|---|
| 週報 `weekly-report.jmd` | `18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110` |
| 請求書 `invoice.jsheet` | `9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff` |
| 提案書 `proposal.jslide` | `bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b` |

### 再実行

リポジトリのルートで実行する。旧試験には起点のスクリプトと固定原稿を使い、両版に同じ `target/debug/office-mcp` を渡す。各試行の秒数と終了コードは `.time`、入口・締切・解放時刻は `.log` に残る。

```sh
export CARGO_NET_OFFLINE=true
cargo build --locked --workspace
trial_dir=$(mktemp -d)
git archive 8655cba | tar -x -C "$trial_dir"
measure() {
  seq 1 12 | xargs -P 12 -I '{}' sh -c '
    out="$3/$1-$4"
    /usr/bin/time -f "%e %x" -o "$out.time" strace -f -qq -e trace=connect,bind \
      -o "$out.trace" python3 -B "$2" during_render target/debug/office-mcp > "$out.log" 2>&1
  ' batch26 "$1" "$2" "$trial_dir" '{}'
}
measure before "$trial_dir/crates/office-mcp/tests/finalize_stdio.py"
measure after crates/office-mcp/tests/finalize_stdio.py
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p office-mcp --test stdio plugin_row_audit_
RUST_TEST_THREADS=4 strace -f -qq -e trace=connect,bind -o "$trial_dir/product.trace" \
  cargo test --locked --workspace
target/debug/office-mcp --print-registry > "$trial_dir/registry.json"
cmp "$trial_dir/registry.json" docs/schemas/mcp-tools.json
wc -c "$trial_dir/registry.json"
sha256sum "$trial_dir/registry.json"
target/debug/office-inspect tests/fixtures/weekly-report.jmd
target/debug/office-inspect tests/fixtures/invoice.jsheet
target/debug/office-inspect tests/fixtures/proposal.jslide
cd services/workflow-langgraph
strace -f -qq -e trace=connect,bind -o "$trial_dir/service.trace" \
  ../../target/batch18/venv/bin/python -B -m unittest discover -v -s tests
```

## 継続事項

- TSA・L2運営者証明書の選定と D-011・D-014・D-015 は本人判断待ち。署名水準は L1。
- プラグインの動的コードロード、CRDTの製品組み込み、PostgresSaver移行は後続。N2（差し戻し票の集約）・N3（原稿消失時の扱い）は継続検討とする。
- 第20バッチの留意3件（サービス開始時の署名者重複検査、空の辞退理由、製品側の子の記録で承認段が二重に見え得る点）を引き継ぐ。[第20バッチ独立判定](REVIEW_BATCH20.md)
- 第22バッチの留意3（同梱取り込みと明示登録の同時競合で、同梱側が先に確定する順序の観測）を引き継ぐ。[第22バッチ独立判定](REVIEW_BATCH22.md)
