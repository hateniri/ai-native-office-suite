# 記録バッチ2（D-055〜D-059 の登録）独立判定（D-013 チェッカー）

## 総合判定（2026-12-26 03:49 JST）: **OK**

6項目すべてを満たした。条件付きの合格ではない。

- 対象: `514e2a79fc80cc9f856e683fcb6f150aabf7bd61`（Register D-055 to D-059 in docs/DECISIONS.md before the 115-B D2 follow-up）
- 親: `ce0b208a057b3d64ad1850da12e54ecbf1e8a1bc`（第115-B 第2段階の判定コミット。指示書の指定と一致）
- 判定の指示書: `BATCH_DECISIONS_REGISTER2_REVIEW_INSTRUCTIONS_20261226.md`（1,541 B）
- 実装の指示書: `BATCH_DECISIONS_REGISTER2_INSTRUCTIONS_20261226.md`（7,615 B、60行、SHA-256 `436d31280b2710ec4b8137e958056495eddaf194f29ed0a355932dca5ad7967e`）

## 方法

- GitHub から `git fetch` で取得したコミットの実物を比べた。実装者の報告と作業ツリーは根拠にしていない。
- 判定の時点で、`git ls-remote origin refs/heads/main` は `514e2a7…` だった。push は済んでいる。
- 旧版は `git show ce0b208:docs/DECISIONS.md`、新版は `git show 514e2a7:docs/DECISIONS.md` で取り出した。

## 項目ごとの実測

| # | 項目 | 結論 | コマンドと実測 |
|---|---|---|---|
| 1 | 変更ファイルは `docs/DECISIONS.md` だけ | 満たす | `git show --stat 514e2a7` は1件（1 file changed, 38 insertions）。`git diff --name-status ce0b208 514e2a7` も `M docs/DECISIONS.md` の1件 |
| 2 | 追加のみ（38行追加・0行削除） | 満たす | `git diff --numstat ce0b208 514e2a7` は 追加38・削除0。`git diff -U0` の hunk は `@@ -534,0 +535,38 @@` の1つだけで、旧版の末尾の後ろ |
| 3 | 見出し D-001〜D-059 の59件 | 満たす | `grep -oE '^## D-[0-9]+'` で59件、重複0。`seq -f 'D-%03g' 1 59` の出力と `cmp` で一致し、欠番も順序の乱れも無い。旧版は54件 |
| 4 | D-055〜D-059 の本文が登録本文と一致 | 満たす | 追加38行（5,929 B）は、区切りの空行1行と本文37行（5,928 B）。本文は、実装の指示書の24行目から末尾までと `cmp` でバイト一致。両者の SHA-256 は `342fbb4d4f2a947da12e8a43bb16d0f50423a919e18822d49926ef44e82229b0` |
| 5 | D-001〜D-054 の本文に変更が無い | 満たす | 旧版（534行、77,157 B、SHA-256 `f3cdb7526e603eeab580ed15d2053074f582bb88a264219477e4a0ef26eed3fd`）が、新版（572行、83,086 B）の先頭 77,157 B と `cmp` でバイト一致 |
| 6 | 製品コード・テストへの変更が無い | 満たす | `git diff --name-only ce0b208 514e2a7 -- . ':!docs/DECISIONS.md'` は0件 |

## 留意（判定に影響しない）

1. **正本との照合は一段間接。** VM の正本 `DECISIONS.md` は dev-01 に無い。指示書の項目4のとおり、実装の指示書に同梱された登録本文と照合した。同梱の本文が正本の写しとして正しいことは確かめていない。
2. **この判定の範囲は登録の正しさだけ。** D-059 による D2 の緩和が妥当か、D2′ を満たすかは判定していない。第115-B 第2段階の NG は、この OK では変わらない。なお D-059 が引く実測（中央値 4.991／6.656／4.058 秒、9試行中4回が5秒超、最大 6.673 秒）は、`docs/REVIEW_BATCH115B_STAGE2_20261225.md` の表と合っている。
