# 記録バッチ（D-043〜D-054 の登録）独立判定（D-013 チェッカー）

## 判定（2026-12-25 19:38 JST）: **OK**

6項目すべてを満たした。条件付きの合格ではない。

- 対象: `4cccf6a2c9595573b0e2517fc31c78fcbe4fa498`（Register D-043 to D-054 in docs/DECISIONS.md (prerequisite for batch 115-A)、2026-12-25 10:28:33 UTC）
- 親: `114fda95341f09b6c183ce1e4fee614839eb5000`
- 判定の指示書: `BATCH_DECISIONS_REGISTER_REVIEW_INSTRUCTIONS_20261225.md`（1,583 B）
- 実装の指示書: `BATCH_DECISIONS_REGISTER_INSTRUCTIONS_20261225.md`（21,806 B、139行、SHA-256 `e98fcfb94c021df2b45d12e6356a42788f1c09b38c403c71fc9efbe1b4c82331`）

## 方法

- リモートの実物を正とした。GitHub から新しいクローンを取り、そこで判定した（`/tank/userdata/codex-tmp/decisions-register-review`）。実装者の作業ツリーと報告は根拠にしていない。
- 判定の時点で、`git ls-remote origin refs/heads/main` は `4cccf6a…` だった。`git branch -r --contains 4cccf6a` は `origin/main` で、push は済んでいる。
- 旧版は `git show 114fda9:docs/DECISIONS.md`、新版は `git show 4cccf6a:docs/DECISIONS.md` で取り出して比べた。

## 項目ごとの実測

| # | 項目 | 結論 | 実測 |
|---|---|---|---|
| 1 | 変更ファイルは `docs/DECISIONS.md` だけ | 満たす | `git show --stat 4cccf6a` は `docs/DECISIONS.md` の1件で、118行の追加（1 file changed, 118 insertions）。`git diff --name-only 114fda9 4cccf6a` も同じ1件 |
| 2 | 追加のみ（118行追加・0行削除） | 満たす | `git diff --numstat 114fda9 4cccf6a` は 追加118・削除0。hunk は `@@ -416,0 +417,118 @@` の1つだけで、旧ファイル416行の末尾の後ろに入っている |
| 3 | 見出し D-001〜D-054 の54件 | 満たす | `^## D-[0-9]{3} ` の行の先頭の番号を数えた。新版は54件、重複0、`D-001`〜`D-054` の連番と完全一致。旧版は42件で、`D-042` まで連番 |
| 4 | D-043〜D-054 の本文が正本と一致 | 満たす | 下の「本文の照合」 |
| 5 | D-001〜D-042 の本文に変更が無い | 満たす | 旧版（57,233 B、SHA-256 `7e5599c505dedb02e1775473bb6cbf17954db92ee2a77cddb56cb63ad6031b45`、末尾は改行）が、新版（77,157 B、534行）の先頭 57,233 B とバイト単位で一致した（`cmp`）。既存部分は1バイトも変わっていない |
| 6 | 製品コード・試験への変更が無い | 満たす | 変更は項目1の1ファイルだけ。`crates/`、`tests/`、`Cargo.*`、`.github/` に差分は無い |

### 本文の照合（項目4）

- **正本**: 判定の指示書がいう VM の正本 `~/workspace/projects/ai-native-office-suite/DECISIONS.md` は、dev-01 に無い（`No such file or directory`）。指示書のとおり、実装の指示書に同梱された登録本文を正本として使った。範囲は「登録本文（正本 DECISIONS.md からそのまま）」の節の、23行目から末尾まで。117行・19,923 B で、見出しは `D-043`〜`D-054` の12件。
- **追加分**: 新版の417行目から末尾までの118行・19,924 B。内訳は次の2つ。
  - 先頭の空行1行。旧版の最後の決定と、D-043 の見出しとの区切り。
  - 続く117行。同梱の登録本文と**バイト単位で一致**した（`cmp`、差分0）。
- 要約、言い換え、項目の省略は無い。

## 留意（判定に影響しない）

1. **正本の照合は一段間接。** VM の正本は dev-01 で読めない。そのため、同梱の登録本文が VM の正本の写しとして正しいことは確かめていない。指示書はこの代わりを認めている。
2. **作業フォルダが `4cccf6a` に追いついていない。** `~/projects/ai-native-office-suite` では、HEAD が `114fda9` のまま、`docs/DECISIONS.md` が未コミットの変更として残っている（118行追加・0行削除）。その内容は `4cccf6a` の版とバイト一致した。失われた変更は無い。ただし次のバッチの前に、このフォルダを `origin/main` に合わせること。判定側は、このフォルダに触れていない。
3. **第115-A の前提。** これで、D-047（現行版の出し切り）と D-052（第113の記録クローズ）が `docs/DECISIONS.md` に登録された。耐久バッチの設計確認（`STRESS_DESIGN_CLAUDE_20261225.md`）で求めた前提の登録は、この版で満たされた。
