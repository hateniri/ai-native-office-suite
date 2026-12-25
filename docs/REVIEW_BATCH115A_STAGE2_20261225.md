# 第115-A 第2段階（製品での異常入力・反復・競合）独立判定（D-013 チェッカー）

## 判定（2026-12-25 21:37 JST）: **OK**

8項目すべてを満たした。注意点として挙がった「通常回帰 product-release の終了値が未保存」の件も、一次記録で裏付けが成立した（下の項目6）。条件付きの合格ではない。

- 対象: 実装 `e1345c6009273ead27899fd92a3fd42498e8fd25`、報告 `b329ae8046456f74a6253a6edd19d6b93008ced9`（`stress/REPORT_STAGE2.md`）
- 親: `e0e0782`（第1段階の判定 OK）
- 判定の指示書: `BATCH115A_STAGE2_REVIEW_INSTRUCTIONS_20261225.md`
- 実装の指示書: `BATCH115A_STAGE2_INSTRUCTIONS_20261225.md`

## 方法

- GitHub から新しいクローンを取って判定した。判定の開始時、`git ls-remote origin refs/heads/main` は `b329ae8…` だった。
- 実装者の記録（dev-01 の `target/batch115a/stage2/`）は、判定側のスクリプトで読み直して数えた。報告書の数字はその照合の相手にだけ使った。
- **耐久試験を判定側でも再実行した。**
  - 負荷ゲート: 12:20:25 UTC に 8.84、12:25:25 UTC に 4.56（5分間隔で2回とも16未満）。
  - 実行条件: cargo-nextest 0.9.131（第1段階で判定側が取得・SHA-256照合したもの）、`CARGO_BUILD_JOBS=4`。判定側のクローンで `stress/run-stage2.sh` を実行し、出力先とビルド先は判定側の一時領域にした。
  - 負荷が24を超えたら止める見張りを付けた。発動はなかった。

## 項目ごとの実測

| # | 項目 | 結論 | 実測 |
|---|---|---|---|
| 1 | 起点と範囲 | 満たす | `e1345c6` の親は `e0e0782`、`b329ae8` の親は `e1345c6`。`git diff --name-only e0e0782 b329ae8 -- stress/cases stress/seeds stress/gen` は0件で、第1段階の台帳・種・生成器は変更なし。変更は `stress/`、`crates/`、`Cargo.lock` だけ。製品の変更は「フック」と「`package.rs` のガード」の2つだけ（下の項目2・5）。第115-B・B-0・第114-B の成果物はない |
| 2 | 異常入力88件 | 満たす | 下の「異常入力の照合」 |
| 3 | 反復 | 満たす | 下の「反復の照合」 |
| 4 | 競合 | 満たす | 下の「競合の照合」 |
| 5 | 振り付けフック | 満たす | 下の「フックの照合」 |
| 6 | 回帰 | 満たす | 下の「回帰の照合」 |
| 7 | 測定出力と留意対応 | 満たす | 下の「測定出力の照合」 |
| 8 | 画面の変更 | 満たす | `REPORT_STAGE2.md` の冒頭に「画面のある変更はない」と明記。差分にも UI のファイルはない |

### 異常入力の照合（項目2）

- **修正前の実行**（`original.jsonl` 88行）: 判定側で `expected` と `observed` を突き合わせた。
  - 不一致は `zip-local-name` と `zip-local-method` の2件だけで、どちらも期待 `reject` に対して `accept_preserve` だった。
  - 台帳は変更されていない（項目1）。報告書は2件を製品の欠陥として ID ごとに記録している。
- **修正後**（`measurements.jsonl` の input 88行）: 88件一致。
  - 5xx は0件、panic は0件。最長は 0.752 秒（`http-pack-below`）で5秒以内。修正前の最長は 0.505 秒。
- **判定側の再実行**: 88件一致、最長 0.700 秒。
- **修正の範囲**: `crates/office-core/src/package.rs` に22行を追加した。
  - 中央目録の後、展開の前に、各メンバーのローカルヘッダーの名前（30バイト目から名前長の分）が中央目録の `name_raw` と一致すること、圧縮方式（ローカル8〜9バイト目と中央10〜11バイト目）が一致することを確かめる。
  - ヘッダーが短ければ `truncated ZIP header` で止める。
  - 指示の範囲（文書 ZIP の新しいガード2件）に収まる。

### 反復の照合（項目3）

実装者の `measurements.jsonl` の repeat 行から、判定側で計算した。

| 形式 | 回数 | 10→100 回目 | 増加率 | 50→100 回目 | FD 10→100 | 一時ファイル残り | PDF |
|---|---:|---:|---:|---:|---|---:|---:|
| jmd | 100 | +626,688 B | +0.201% | +0 B | 4→4（最大4） | 0 | 10 |
| jsheet | 100 | +200,704 B | +0.070% | +0 B | 4→4（最大4） | 0 | 10 |
| jslide | 100 | +200,704 B | +0.070% | +0 B | 4→4（最大4） | 0 | 10 |

- 基準は、10回目比で +20% 以内かつ +32 MB 以内、50回目比で +8 MB 以内、FD の増加 +2 以内、一時ファイルの残り0。すべて満たす。
- PDF は10・20…100回目に出力し、3形式で計30回。
- 判定側の再実行でも、同じ増加量（+626,688 / +200,704 / +200,704 B、50回目比 +0）、FD 4→4、残り0、PDF 30回だった。

### 競合の照合（項目4）

**回数と結果**: 実装者の race と process の行を判定側で数えた。

| シナリオ | 回数 | 並列 | 成功1件の回 | 競合エラーの数 | 停止点 | 最長秒 |
|---|---:|---:|---:|---|---|---:|
| plugins | 1,000 | 8 | 1,000 | 7 | plugin-checked | 0.077 |
| workflow | 1,000 | 8 | 1,000 | 7 | workflow-checked | 0.644 |
| signing | 1,000 | 8 | 1,000 | 7 | signing-checked | 0.908 |
| plugins32 / workflow32 / signing32 | 100 ずつ | 32 | 100 ずつ | 31 | 同上 | 0.748 / 1.037 / 1.044 |
| library_copy | 1,000 | 8 | 1,000 | 7 | library-checked | 0.681 |
| library_rename | 1,000 | 8 | 1,000 | 7 | transfer-checked | 0.600 |
| editor_save | 1,000 | 8 | 1,000 | 7 | editor-checked | 0.899 |
| snapshot_publish | 1,000 | 8 | 1,000 | 7 | publish-checked | 0.897 |
| save_pdf_read（書込1・読込7） | 1,000 | 8 | 1,000 | 0（読込は競合しない） | publish-checked | 1.019 |
| process_save（子プロセス） | 200 | 8 | 200 | 7 | editor-checked | 3.273 |

- 反復番号はどのシナリオも1から最後まで重複なくそろう。全体の最長は 3.273 秒で、見張りの10秒以内。
- **判定側の再実行**: 103件すべて成功（`signing` に SLOW の表示が1件、失敗0）。競合の最長は 1.668 秒。

**コードで確かめたこと**（`stress/office/race.rs`、`stores.rs`、`processes.rs`、`measure.rs`）
- **振り付け**:
  - 1つ目のスレッドは、確認の後・確定の前の停止点（`*-checked`）で止まり、段階を1に進めてから段階2を待つ。
  - ほかのスレッドは段階1を待ってから走る。そのどれかが競合の地点（`*-enter`、`committed` など）に着くと、段階が2になって1つ目が放される。
  - 各回の最後に `stage == 2` を assert しているので、振り付けが成立しなかった回は失敗になる。
- **作業フォルダー**: 毎回 `tempfile::tempdir()` で新しく作る。
- **固定シードの遅延**: 0〜5 ms。
- **不変条件**:
  - 成功は `winners.len() == 1` で確かめる。
  - 負けた側は決められたエラーを assert する。プラグインは `validation_failed` の `duplicate_plugin`、ワークフローと署名は `/idempotency_key`、ファイルの経路は 409。
  - 最終状態として、レコード1件、`PRAGMA integrity_check`、勝者の内容（`writer-{winner}`、マニフェスト、ステップ、署名メッセージ）、版2・ダイジェスト・保留0を照合する。
- **勝者・所要時間・完了順は assert していない。** 勝者は結果から取り出し、その内容の照合にだけ使っている。
- **見張り**: `Sample::begin(…, 10)` が別スレッドで10秒を待ち、超えると `process::exit(124)` で試験全体を失敗にする。
- **プロセス間**: 子プロセス8つを起動し、200回、毎回新しい共有フォルダーで同じ文書を保存する。毎回、成功1件と 409 が7件。子は200回を通して同じ8つを使う。

### フックの照合（項目5）

- **コード上の条件**:
  - フックの置き場所 `office_core::stress_hooks` と、製品側の11か所の呼び出しは、すべて `#[cfg(all(feature = "stress-hooks", debug_assertions))]` の下にある。
  - 試験側 `stress/office/mod.rs` の取り込みは `#[cfg(all(test, debug_assertions, feature = "stress-hooks"))]` の下にある。
  - ルートの `Cargo.toml` に `debug-assertions` の上書きはない。そのため通常の release ではフックが作られない。
- **release の実物**: 判定側で、実装者がビルドした release の実行ファイル4本（`office-mcp` `823b72e3…`、`office-web` `04427e70…`、`office-pdf` `8e7fbdbb…`、`office-inspect` `227f6892…`）を調べた。
  - `nm -C` で `stress_hooks` と `stress::` を探した結果は0件（`office-mcp` のシンボルは44,418個で、strip されていない）。
  - `strings` で停止点の識別子11種と `stress_hooks` を探した結果は0件。
  - 実装者の `release-inspect.log` の結果（4本とも `stress hooks absent`）と一致した。
- **Cargo.lock**: `office-mcp` が `office-web` に依存する1行が増えた。これは `stress-hooks` を付けたときだけの optional 依存で、通常のビルドには入らない。

### 回帰の照合（項目6）

- **test-names**: 第113の原本 `target/batch113/regression/verified/test-names-113.jsonl`（2026-12-16、67,285 B、SHA-256 `a484128d…706f`）は、今回の `test-names-115.jsonl` とバイト一致した。
  - 内訳は product-release 412、collab-test 79、service 39、entrance 24、sheet-grid 12、desktop-gui 11、desktop-nogui 11、browser 5、schema-js 2。
- **product-release の終了値が未保存の件の扱い**: 次の一次記録で、25群すべての成功と、試験名での欠落0・改名0が成り立つと判断した。
  - `product-release.log`（38,427 B）を判定側で読んだ。`test result:` は25行あり、すべて `ok`。
    - 合計は 412 passed、0 failed、0 ignored、0 filtered out。
    - 最後の3群は Doc-tests（office_core、office_pdf、office_web）。これは cargo test が全バイナリを通し終えたことを示す。
    - `error`、`test failed`、`could not compile` の行はない。
  - このログから判定側で試験名を取り出し、第113の product-release 412件と（対象、試験名）の組で比べた。**欠落0、余分0**。
  - `product-verification` の終了値は0で、ログには「25/25 libtest suites and 412/412 tests matched」とある。
  - 同じ製品コードを含む `b329ae8` の push で動いた CI（Rust `51783140499`、Display and PDF `51783140646`、Desktop `51783140620`）は、すべて success。Rust の CI はルートで `cargo test --locked --workspace` を実行する。
  - 終了値は記録されていない。それでも、このログ・名前の照合・CI の3つで、合否に必要な事実（全群成功、失敗0、名前の一致）は裏付けられる。終了値の代わりにこの裏付けで扱ったことを、ここに明記する。
- **その他の群**: collab-test、service、entrance、sheet-grid、desktop-gui、desktop-nogui、browser、schema-js、http-smoke、release-inspect、feature-release は、`.rc` がすべて0。
- **fmt と Clippy**: fmt 3構成と Clippy 6構成（product、desktop-gui、desktop-nogui、collab、cross-product、cross-desktop）、それに adapter-clippy は、`.rc` がすべて0で、ログに `warning`・`error` の行は0件。
  - 各群の開始・終了の1分負荷はすべて16未満（最大は collab-clippy の開始時 15.48）。
- **追加分**: 103件（異常入力88、反復3、スレッド競合11、プロセス間1）は、`stress::` のフィルターで別に実行され、第113の595件とは別に数えている。

### 測定出力の照合（項目7）

- **`measurements.jsonl`**:
  - 8,888行、SHA-256 `20d317e7…0991`（報告と一致）。
  - 必須の9項目が欠けている行は0。
  - `commit` は8,888行すべて `e1345c6…`。
  - `load1_before` と `load1_after` は全行で記録され、最大 15.12。16以上の行は0。
  - 内訳は input 88、repeat 300、race 8,300、process 200。
- **照合器**: 判定側で `stress/office/verify.py` をこの記録に実行し、終了値0だった。
  - 照合器は、欠け・重複・負荷16以上・時間超過・RSS 超過を拒否する。そのことは判定側の再実行で偶然実証された。判定側の実行中、外部の負荷で `signing` の1行（反復787、後の負荷 16.64）が16を超え、照合器はその記録を拒否して終了値1を返した。
  - このため、判定側の再実行は「103件が通る」ことと増加量などの再現の確認にだけ使った。合否の数字は実装者の記録（全行16未満）を判定側で数え直したものによる。
- **留意への対応**:
  - 報告書は、台帳の 512 MiB（536,870,912 B）が第115-B の上限超過ガード案 512 MB（512,000,000 B）より 24,870,912 B 大きいこと、通常85件の実測最大 299,790,336 B がどちらも下回ることを書いている。
  - HTTP パック境界3件（最大 824,913,920 B）は 512 MB を超えるが、別に定めた 1,280 MiB の範囲内にある。報告書は、これを第115-B の合否に使わないとも書いている。
  - 「第114-B 第0部で beta.2 の再照合が必要」と太字で明記している。

## 留意（判定に影響しない）

1. **第114-B 第0部は必須。** `package.rs` のガードは配布物に入るソースの変更なので、第114-B の最初に `0.1.0-beta.2` へ第114-A と同じ照合手順を当てること。フックは release に入らないが、ソースの変更としては数える。
2. **記録の `successes` と `conflicts` は、測った値ではなく書き込んだ定数。** 実際の保証は assert によっている（勝者1件、負けた側は決められたエラー）。assert が通らなければ記録は書かれないので、今回の判定には影響しない。次版へ引き継ぐときは、数えた値を記録するよう直すとよい。
3. **計測シェルの壊れ方。** 今回の product-release のように、総合の終了値が欠ける実行の仕方は、次回から避けること。実行と記録を分け、`.rc` が必ず残るようにする。
4. **dev-01 の負荷。** 判定側の実行中にも負荷が16を超えた時間があった。第115-B の B-0 計測は時間と RSS が合否に直結するので、ほかの重い作業と時間帯を分けること。
