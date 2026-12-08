# 第78バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第78バッチ（決定台帳 D-032〜D-037 の収録。第77独立判定 NG の修正バッチ）は、指示の検証項目1〜5をすべて満たす。根拠は判定側の再実測値で、実装者の WORKLOG と `target/batch78/` の記録は照合相手として読んだだけである。第77判定 NG の理由（受け入れ条件2: D-032〜D-037 の欠落）は解消された。

| 検証項目 | 結果 |
|---|---|
| (1) D-032〜D-037 収録の正確さ | 満たす（指示書添付と収録部がともに 8,454 バイト・SHA-256 `563aeb11…5d99` でバイト一致。挿入位置は D-031 の直後・D-038 の直前） |
| (2) 既存部分の不変・差分範囲 | 満たす（先頭〜D-031 末尾 42,509 バイト、D-038〜末尾 4,580 バイトが起点とバイト一致。挿入部を除いた全体は起点の 47,089 バイト・`4c9b9684…7c6e` と一致。製品コード・公開スキーマ・FORMAT_SPEC の差分0件） |
| (3) 台帳整合と常設試験 | 満たす（見出し41件が D-001〜D-041 の連番。判定側の負例5種をすべて検出。CI は `node --test crates/office-core/tests/*.test.cjs`） |
| (4) 回帰 | 満たす（418件すべて成功。失敗・無視0、fmt 差分0、clippy 警告0） |
| (5) WORKLOG の記録・push | 満たす（出所、バイト照合、連番確認、回帰、第77 NG の解消を記録。ls-remote／origin/main／HEAD が `9abc0d0` で一致） |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker78` に新しくクローンした。HEAD は `9abc0d0dea7d10a977d2bf18886702a3de3244b7`（指示の目安と一致）、作業ツリーの差分は0件。
- 回帰は判定側ドライバー `target/checker78/step78.sh <段>`（追跡外、第77判定の `step77.sh` から作業場所と Node 試験の対象を変えたもの）を `all78.sh` で段ごとに順に実行した。各段に `timeout` と `stdin=/dev/null` を付けた。
  - 依存キャッシュ（`target/checker62/cargo`）とツールチェーンは共有ツリーのものを使い、`--locked --offline` を付けた。
  - `TMPDIR=/tank/userdata/codex-tmp/checker78-tmp` を指定した。
- 実行は 2026-12-08T16:10Z〜17:36Z。全段の終了コードは0。
- 台帳照合と負例の道具は判定側で新しく書いた（`ledger.py`、`mut.py`、スクラッチ領域。リポジトリには入れていない）。

## 2. D-032〜D-037 収録の正確さ（検証項目1）

判定側の `ledger.py` が、`git show` でバイト列を直接取り出して比較した。

- 添付本文は、`docs/BATCH78_INSTRUCTIONS.md` の「## D-032 」行の先頭から、ファイル末尾（「## D-038 」は指示書内にないため末尾まで）を切り出した。
- 収録部は、`HEAD:docs/DECISIONS.md` の「## D-032 」行の先頭から「## D-038 」行の直前までを切り出した。

| 比較 | バイト数 | SHA-256 | 一致 |
|---|---:|---|---|
| 指示書添付 | 8,454 | `563aeb11fa30388fce38b6db80f8a94e7fcdc4e713f835b3f32c9005b72d5e99` | — |
| 収録部（D-032〜D-037） | 8,454 | `563aeb11fa30388fce38b6db80f8a94e7fcdc4e713f835b3f32c9005b72d5e99` | 添付とバイト一致 |
| 収録後の台帳全体 | 55,543 | `82a854fc1ff73bbe9d1aabab3900ba388515da515ac2f9d044b359b0b8ebf8b9` | 実装者記録と一致 |

- 添付の値は、指示書に書かれた 8,454 バイト・SHA-256 とも一致した。
- `docs/BATCH78_INSTRUCTIONS.md` は、監督側の支給原本 `target/batch78/INSTRUCTIONS.md` と `cmp` で一致した。
- 実装側の `target/batch78/ledger-verification.json` の値（prefix・insertion・suffix・updated・removed_insertion の各バイト数と SHA-256、`prefix_equal`・`suffix_equal`・`attachment_equal` が true）は、判定側の再計算とすべて一致した。

## 3. 既存部分の不変と差分範囲（検証項目2）

- 起点 `5d1c057:docs/DECISIONS.md`（47,089 バイト・`4c9b9684…7c6e`）を「## D-038 」行の先頭で分けて、収録後と比べた。
  - 先頭〜D-031 末尾：バイト一致。
  - D-038〜ファイル末尾：バイト一致。
  - 収録後から挿入部を除いたもの：起点全体とバイト一致。
- `git diff --name-only 5d1c057 9abc0d0` の変更は5ファイルだった。

| ファイル | 内容 | 範囲内か |
|---|---|---|
| `docs/DECISIONS.md` | 追加55行・削除0行（D-032〜D-037 の挿入だけ） | 範囲内 |
| `WORKLOG.md` | 第78バッチの記録（追加のみ） | 範囲内 |
| `crates/office-core/tests/decisions.test.cjs` | 台帳整合試験の新規追加（14行） | 範囲内 |
| `.github/workflows/test.yml` | Node 試験の実行対象を `schema-unicode.test.cjs` から `*.test.cjs` へ広げた（2行） | 範囲内（CI の試験実行範囲の拡張） |
| `docs/BATCH78_INSTRUCTIONS.md` | 監督側指示書の収録（`24ece7d`） | 範囲内（指示書の記録。製品差分ではない） |

- `crates/` のうち台帳整合試験を除くファイル、`docs/schemas/`、`docs/FORMAT_SPEC.md` の差分は0件。
- release バイナリ3本（office-mcp `78bd84df…`、office-inspect `ea40c47f…`、office-web `9b27d290…`）は第77判定のバイナリと SHA-256 で一致し、製品の挙動が変わっていないことと整合する。回帰の後も `sha256sum -c` で3本とも OK だった。

## 4. 台帳整合と常設試験（検証項目3）

- 収録後の台帳で、行頭 `## D-NNN ` の見出しを数えた。41件で、並びは D-001, D-002, …, D-041 の連番だった。欠落・重複・順序違いはいずれも0件。
- `crates/office-core/tests/decisions.test.cjs` は、台帳の `## D-…` 見出しを掲載順に読む。i 番目の見出しが `D-` + 3桁の i であることを照合し、さらに41件以上あることを要求する。
- 判定側の負例: 一時ディレクトリに試験ファイルと、変異させた台帳を同じ相対配置で置いた。そこで `node --test`（v22.23.4）を実行した結果は次のとおり。

| 変異 | 終了コード | 失敗メッセージ |
|---|---:|---|
| 原本のまま（対照） | 0 | — |
| 欠落（D-034 を削除） | 1 | `expected D-034 at decision heading 34, found D-035` |
| 重複（D-005 を2回） | 1 | `expected D-006 at decision heading 6, found D-005` |
| 順序入れ替え（D-036 と D-037） | 1 | `expected D-036 at decision heading 36, found D-037` |
| 末尾欠落（D-041 を削除） | 1 | `the published ledger must include D-041` |
| 番号飛ばし（D-041 を D-042 に） | 1 | `expected D-041 at decision heading 41, found D-042` |

- CI（`.github/workflows/test.yml`）は `node --test crates/office-core/tests/*.test.cjs` を実行する。この glob に一致するのは `decisions.test.cjs` と `schema-unicode.test.cjs` の2本で、判定側の同じコマンドでも2件とも実行・成功した（下の回帰表）。

## 5. 回帰（検証項目4）

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 283 | 0 | 0 | 20個の結果行の合計。measured・filtered out は0。`--list` も283件 |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| 共同編集 | 79 | 0 | 0 | |
| ワークフローサービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1344.783s` `OK`。skip なし |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 公開スキーマ・台帳（`node --test crates/office-core/tests/*.test.cjs`） | 2 | 0 | 0 | 台帳整合1件＋Unicode パターン1件。cancelled・skipped・todo は0 |
| 合計 | 418 | 0 | 0 | 第77の417件から +1 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`smoke.py`）：終了0。
- 実装者の `regression-summary.json` の値（418件、各内訳）とも一致した。

## 6. WORKLOG の記録と push（検証項目5）

- WORKLOG の第78バッチの節には、次の内容がそろっている。
  - 正本の出所：監督側正本 `DECISIONS.md` にある、2026-12-07 の Shota の決定6件を指示書の添付から取得したこと。
  - 挿入のバイト照合：4組のバイト数と SHA-256。添付は 8,454 バイト・`563aeb11…`。
  - 連番の確認：起点は35件で、欠番は D-032〜D-037。収録後は41件で、欠落・重複・順序違いは0件。
  - 常設試験と負例。
  - 回帰の表：418件、fmt 差分0・clippy 警告0。
  - 閉じ方：「第77独立判定 NG の理由である受け入れ条件2の欠落6件は、本バッチで解消した」と明記。D-013 独立判定は監督側の手配待ちと明記。
  
  数値は判定側の実測と一致した。
- push の三者一致：判定開始時点で `git ls-remote origin refs/heads/main`、`origin/main`、クローンの HEAD がいずれも `9abc0d0dea7d10a977d2bf18886702a3de3244b7` だった。

## 7. 留意（判定には影響しない）

1. **REVIEW_BATCH77.md の収録時期：** 判定開始時（HEAD `9abc0d0`）の origin/main には `docs/REVIEW_BATCH77.md` がなかった。このため実装側は、指示書の受け入れ条件5の分岐どおり、第77実装の最終コミット `5d1c057` を起点にした。この判定の回帰終了後に fetch したところ、origin/main は `9d004b2` に進んでいた（`bac9ceb`、`9d004b2` の2コミットで追加されたのは `docs/REVIEW_BATCH77.md` だけ）。本判定記録はこの上に積んでいる。第78の判定対象には影響しない。
2. **台帳整合試験の検出範囲：** 試験は行頭 `## D-` の見出しだけを数える。見出しの階層を誤って書いた決定（例 `### D-042`）が末尾に足された場合、この試験は通る（41件以上・連番は保たれるため）。途中に入れた場合は番号のずれで検出できる。今回の目的（欠落の再発防止）は満たしているが、より厳密にするなら `D-\d+` を含む他の見出し形も拾って拒否するとよい。
3. **見出し level の既定値** と **MCP `doc_insert_block` による .jmd 新規生成時の属性の補い方** は、指示どおり本バッチの対象外。WORKLOG の要確認に残っていることを確認した（第76判定 留意1・2から変わらず）。
4. **D-032〜D-037 の本文内容：** 本文の誤字や内容の適否は判定していない（指示書で内容の変更は対象外）。D-034 が D-032 を訂正する関係などは、本文に書かれたとおりに収録されている。
