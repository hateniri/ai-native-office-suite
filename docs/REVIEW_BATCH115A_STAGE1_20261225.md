# 第115-A 第1段階（異常入力の台帳と耐久試験の器）独立判定（D-013 チェッカー）

## 判定（2026-12-25 20:14 JST）: **OK**

9項目すべてを満たした。条件付きの合格ではない。製品の修正と、第2段階（反復・競合の試験実装）へ進んでよい。

- 対象: `850ef1243734018ff8a18f945d84cbd1a83c65a2`（Batch 115-A stage 1: inventory 88 abnormal inputs and isolate the stress generator）
- 親: `99a93ae3fb62ffdf4de0d25fbe55a01b136bb795`
- 判定の指示書: `BATCH115A_STAGE1_REVIEW_INSTRUCTIONS_20261225.md`
- 実装の指示書: `BATCH115A_INSTRUCTIONS_20261225.md`（第1段階だけが対象）

## 方法

- リモートの実物を正とした。GitHub から新しいクローンを取り、そこで判定した（`/tank/userdata/codex-tmp/batch115a-stage1-review`）。
  - 判定の開始時、`git ls-remote origin refs/heads/main` は `850ef12…` だった。
  - 実装者の作業フォルダと報告は、照合の相手にだけ使った。
- **cargo-nextest は自分で取得した。**
  - 取得元: GitHub のリリース `cargo-nextest-0.9.131` の `x86_64-unknown-linux-gnu` のアーカイブ。
  - SHA-256 は `8e38b16299864c9f597c9a1e2caf25b7e8b598ffc659ec014c2c735a9befd8fa`。同じリリースの公開 `.sha256` 資産と、REPORT の記載の両方に一致した。
  - 展開したバイナリ（SHA-256 `c0a20ebe…dd5a`）は、実装者が置いたものとバイト一致した。`cargo nextest --version` は `0.9.131 (af40d2e87 2026-03-18)`。
- **負荷ゲート**: 1分負荷を5分間隔で読み、11:07:50 UTC に 3.52、11:12:55 UTC に 3.98 で、2回とも16未満だった。実行の前後は 3.68 → 3.71。独立の照合の前後は 5.37 → 5.34。
- 環境: rustc / cargo 1.100.0、Python 3.14.4。

## 項目ごとの実測

| # | 項目 | 結論 | 実測 |
|---|---|---|---|
| 1 | 変更は `stress/` の下だけ | 満たす | `git show --stat 850ef12` は24ファイル・2,216行の追加で、すべて `stress/` の下。`git diff --name-only 99a93ae 850ef12 \| grep -v '^stress/'` は0件。製品・通常の試験・CI・ルートの Cargo 設定に差分なし |
| 2 | 台帳が60件以上 | 満たす | `stress/cases/*.toml` を判定側の Python（`tomllib`）で読んだ。formats 24、structure 24、package 16、pack 12、http 12 で、**合計88件**。ID の重複0 |
| 3 | 1件ごとに10項目がそろう | 満たす | 88件すべてに `id`、`generator`、`seed`（整数）、`params`（表）、`sha256`（64桁の16進）、`expected`（`reject` / `accept_preserve`）、`timeout_seconds`（全件5）、`rss_limit_mib`（512 が85件、1,280 が3件）、`entry`、`guard`（`existing` / `new`）がある。欠け0、値の形式違反0。ほかに `check`（88件）、`http_status`（12件）、`evaluation`（3件）がある |
| 4 | 入口の網羅 | 満たす | 3形式の読み込みは `core.jmd` 16件、`core.jsheet` 19件、`core.jslide` 13件。ZIP は `core.package` 16件、`.choba-pack` は `pack.import` 12件。HTTP は `http.document` 9件と `http.pack` 3件で、本文の境界は 8,388,607 / 8,388,608 / 8,388,609 B と 536,870,911 / 536,870,912 / 536,870,913 B の6件 |
| 5 | 内訳 | 満たす | 下の「内訳の照合」 |
| 6 | 生成器の独立と再現性 | 満たす | 下の「生成器の照合」 |
| 7 | 通常の回帰から隔離 | 満たす | 下の「隔離の照合」 |
| 8 | REPORT の記載 | 満たす | 下の「REPORT の照合」 |
| 9 | 専用チェックが通る | 満たす | 下の「専用チェックの実行」 |

### 内訳の照合（項目5）

- **3形式×8種の24件**: 3形式とも、`empty`、`random`（4,096 B）、`magic`（`PK\x03\x04` で始まる 256 B）、`cut`（10・25・50・90%）、`drop_last` がそろう。
- **共通の異常構造は64件で、20種以上**。設計確認（`STRESS_DESIGN_CLAUDE_20261225.md`）が挙げた種類は、すべて入っている。
  - 展開上限の超過（ZIP 爆弾）: `zip-manifest-limit`、`zip-main-limit`、`zip-total-limit`（圧縮後 2,594,733 B が展開後 256 MiB + 1 B）、`pack-manifest-limit`、`pack-payload-limit`
  - パストラバーサル: `zip-parent`、`pack-path`
  - 不正な UTF-8: `jmd-utf8`、`zip-bad-utf8`
  - 512段の入れ子: `jsheet-depth`、`jslide-xml`
  - 1 MiB 超の文字列: `jsheet-long`
  - 数式: 循環参照の `formula-cycle`、深さの `formula-depth` と `formula-over`
  - ZIP 名の重複: `zip-duplicate`
- **回帰と新しいガードを分けて数えている。** `guard` の値で分けて実測した。
  - 既存の拒否 73件、既存の保持 13件、新しい拒否の候補 2件（`zip-local-name`、`zip-local-method`）。
  - REPORT の表の 73 / 13 / 2 / 88 と一致した。
- **予想の抜き取り**: 判定側で製品のコードと照らした。
  - HTTP の `read_body` は `length > limit` で 413 を返す。上限ちょうどは通り、+1 で止まるという台帳の予想と合う。
  - 数式は、パーサーの `expression` が `depth >= MAX_DEPTH`（64）で「式の入れ子が深すぎます。」を返す。括弧64段と65段の両方を評価で止めるという予想と合う。

### 生成器の照合（項目6）

- **依存**: `stress/gen/Cargo.toml` の直接依存は `sha2 = "=0.10.9"` と `zip = "=4.6.1"` だけ（`default-features = false`、`deflate-flate2-zlib-rs`）。
  - `stress/Cargo.lock` は24パッケージで、推移依存も固定されている。
  - `office` を含む名前と、パス依存は0件。
- **乱数**: `mutate.rs` に SplitMix64 を crate 内で実装している（定数 `0x9e3779b97f4a7c15`、`0xbf58476d1ce4e5b9`、`0x94d049bb133111eb`、リトルエンディアン）。乱数の crate（`rand`、`getrandom`）は使っていない。
- **大きな生成物はコミットしていない。** 追跡ファイルの最大は 8,672 B（`cases/structure.toml`）。
  - 1 MiB を超える生成物は8件で、最大は `http-pack-over` の 536,871,059 B。どれも生成器から毎回作られ、台帳は SHA-256 だけを持つ。
  - 種のパック `seeds/example.choba-pack`（3,813 B）は、`docs/examples/power-of-attorney.choba-pack` とバイト一致した。

### 隔離の照合（項目7）

- `stress/Cargo.toml` は独自の `[workspace]`（members は `gen` だけ）。
- ルートの `Cargo.toml` の members は `crates/` の5つを名指ししている。`cargo metadata --no-deps` は従来の5パッケージ（`office-core`、`office-inspect`、`office-mcp`、`office-pdf`、`office-web`）だけだった。
- CI の `test.yml` はルートで `cargo test --locked --workspace` を実行する。`stress/` は含まれない。
- 試験ターゲット `catalog` は `required-features = ["stress"]`。`autotests = false`。バイナリは `test = false`。
  - feature を付けない `cargo nextest list -p stress-gen` は、試験を0件と出した。
- `stress/` の `.rs`・`.toml`・`.py` に `ignore` は0件。
- 実行の指定:
  - `stress/.config/nextest.toml` の `[profile.stress]` は `retries = 0`、`test-threads = 1`、`flaky-result = "fail"`。
  - `run.sh` は `RUST_TEST_THREADS=1`、`CARGO_BUILD_JOBS=4` を export し、`--retries=0 --flaky-result fail --test-threads=1` を明示する。nextest の版が 0.9.131 でなければ実行の前に止まる。
- 850ef12 の push で動いた CI（Rust `51773872918`、Display and PDF `51773872908`、Desktop `51773872915`）は、すべて success だった。

### REPORT の照合（項目8）

- **画面の変更**: 「画面の変更はない」と明記している。
- **負荷の記録**: 開始ゲートの2回（6.58、8.81）と、14工程それぞれの直前・直後の1分負荷がある。
- **cargo-nextest の導入版**: 0.9.131（`af40d2e87`）と、アーカイブの SHA-256 がある。
- **RSS 上限の案と根拠**: REPORT からリンクした README の「台帳の読み方」にある。通常は 512 MiB。HTTP のパック3件は、512 MiB の本文を読み込むバッファの余裕を含めて 1,280 MiB とした。根拠の弱さは留意1。

### 専用チェックの実行（項目9）

- **固定コマンド**: `./stress/run.sh` を、判定側で取得した nextest を PATH に置いて実行した。
  - 終了コードは0。release ビルドは 6.86 秒、全体は 9.46 秒。
  - `generated_bytes_and_limits` が PASS（2.158 秒）、`inventory_and_coverage` が PASS（0.083 秒）。**2件中2件成功、失敗0、スキップ0**。
- **判定側の独立の照合**: 実装者の検査スクリプト `catalog.py` は使わず、判定側の別のスクリプトで行った。
  - 台帳を `tomllib` で読み、ビルドした `stress-gen` を各ケースの引数で直接起動し、出力の SHA-256 を計算した。
  - **88件一致、不一致0**（2.9 秒）。

## 留意（判定に影響しない。第2段階で扱う）

1. **RSS 上限の 512 MiB は、根拠が薄い。** 書かれた理由は「指示書に値が無いため」だけ。
   - 第2段階で実測するときは、設計確認の上限超過ガードの値（512 MB）との関係を REPORT 本体に書くこと。
   - そのうえで、実測のピークに対して余裕が大きすぎないかを示すこと。
   - 今回の項目は「案と根拠がある」ことなので、OK とした。
2. **`guard` と `expected` の分類は、ソースを読んで決めた予想で、製品ではまだ実行していない。**
   - 第2段階で実行して予想と食い違ったケースは、静かに台帳を書き換えず、ケースの ID ごとに報告して判定役に確かめさせること。
   - 予想が `existing` で実際には止まらなかったケースは、製品の欠陥として数えること。
3. **台帳の照合は Python 3.11 以上（`tomllib`）に依存する。** 生成器そのものは Rust と2つの crate だけで、移植の制約は満たしている。次版へ写すときは、照合側の前提として Python の版を README に残すこと（現に書かれている）。
4. **新しいガードの候補2件**（ローカルヘッダーと中央目録の名前・圧縮方式の不一致）の扱い。第2段階で製品に足すなら、配布物に入るソースの変更になる。第114-B の第0部（beta.2 の再照合）が要る扱いになる（設計確認の (3)）。
