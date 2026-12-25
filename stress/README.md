# 第115-A　異常入力台帳と耐久試験

旧第115（一般配布）は D-047 により廃止。第115を耐久試験に再割り当てした。
[第1段階](REPORT.md) で台帳と生成バイトの再現性を確認した。[第2段階](REPORT_STAGE2.md) の製品への接続、反復と競合の試験は [office/](office/) にまとめた。

第115-B の事前計測は [B-0 報告書](REPORT_B0.md) と [測定記録・入力台帳](b0/) を参照。第1段階の列集計の修正と大画像のPDF計測は [F1・F2・B-1 報告書](REPORT_B115_STAGE1.md) と [記録](b115_stage1/) にまとめた。

## 台帳の読み方

| 台帳 | 件数 | 入口と内容 |
|---|---:|---|
| [formats.toml](cases/formats.toml) | 24 | `core.jmd`、`core.jsheet`、`core.jslide` で各8件 |
| [structure.toml](cases/structure.toml) | 24 | 文字コード、YAML、JSON、極端な長さ・深さ、拡張、数式 |
| [package.toml](cases/package.toml) | 16 | `core.package` で文書 ZIP の目録、パス、検査値、展開上限を確認 |
| [pack.toml](cases/pack.toml) | 12 | `pack.import` で `example.choba-pack` を取り込む |
| [http.toml](cases/http.toml) | 12 | `http.document` と `http.pack` で本文とヘッダーを確認 |

各 `[[case]]` の `id` は一意。`generator`、`seed`、`params` で入力を決定し、`sha256` で全バイトを照合する。HTTP では要求行、ヘッダー、空行、本文をすべて含む。`entry` は入口、`check` は狙いと保持対象を示す。

- `expected = "reject"` は理由付きの拒否。文書と文書 ZIP は `office_core::load` が行・列（1以上）、位置、理由を持つ `LoadError` を返す。業種パックでは `Registry::import` が `Pack::read` の位置と理由（`path`、`reason`）を返す。HTTP では `http_status` に指定した 4xx と空でない JSON の `error` が必要。メッセージの完全一致は求めない。
- `expected = "accept_preserve"` は保存と再読込を経ても元の内容・ID・拡張や指定の生バイトを保つこと。正規化による末尾改行の補完は許容する。数式3件は式自体を保持し、`evaluation = "reject"` として `Evaluator::layout_cell` で A1 の評価だけが位置と理由付きで停止することを期待する。
- `guard = "existing"` は現行経路の回帰（拒否または保持）。`new` は新しいガードの候補。いずれもソースを読んで決めた事前分類で、製品の実行結果は未取得。
- `timeout_seconds` は各5秒。`rss_limit_mib` はプロセスのピーク RSS の上限（1 MiB = 1,048,576 B）。異常入力の具体的な RSS 値は指示書にないため、通常は 512 MiB、512 MiB の本文を扱う HTTP パック3件は読み込みバッファの余裕を含め 1,280 MiB を判定用の案とした。第115-B の基準とは独立。
- 全件で panic、5xx、ハング、既存ファイルや DB の破損を認めない。上限は製品に入力する際の基準。生成器の照合時間は含めない。

### 入力の境界

基本8種は 0 バイト、乱数、ZIP マジック偽装、先頭 10・25・50・90%（小数点以下切り捨て）、末尾1バイト欠損。3形式とも種の最後は LF。0 バイトは入口別に3件で、形式の自動判別に渡すバイトは同一。

- 文書 ZIP は同名メンバー、manifest 1 MiB・本文 64 MiB・合計 256 MiB の各上限超過を回帰として分けた。合計には目録も含む。各超過は実際の展開長でちょうど1バイト。ローカルヘッダーと中央目録の名前・圧縮方式の不一致は、業種パックにある照合を文書 ZIP でも求める候補2件。
- 深さ 512 の JSON 配列と XML 風の文字列は別扱い。スライド内の文字列はテキストとして保持する。表計算は 1 MiB + 1 バイトのセル、自己参照、括弧64段と65段を含む。数式の既存上限は深さ64。
- HTTP はローカルの `127.0.0.1:3000` を Host とし、種の `document.jmd` を開いた状態を前提とする。生成器は通信しない。各上限の −1、ちょうど、+1 バイトの本文を生成する。

| POST 先 | 本文上限 | −1 / ちょうど | +1 |
|---|---:|---|---|
| `/api/document` | 8 MiB | 種バイトの SHA-256 を基準版にした無編集 JSON と空白。200 で原本不変 | 413 |
| `/api/templates/packs/example.choba-pack` | 512 MiB | 0 埋め。転送を通過し、パック形式の検査で 422 | 413 |

## 第1段階の再現手順

Linux、Rust（edition 2024）、cargo-nextest **0.9.131**、台帳照合用の Python 3.11 以上（標準ライブラリのみ）を使う。ルートの通常回帰・CI とは別の Cargo ワークスペース。試験ターゲット `catalog` は feature `stress` が必要で、無視指定は使わない。

1. `/proc/loadavg` の1分負荷が16未満であることを5分間隔で2回連続確認する。24超なら次の重い作業へ進まず、16未満への回復を待つ。独立判定側も同条件。
2. 固定版の `cargo-nextest` を PATH またはリポジトリ直下の `target/batch115a/tools/bin/` に置く。
3. リポジトリ直下で `./stress/run.sh` を実行する。前後の負荷を記録し、記録を欠く測定は合否に使わない。版違いは実行前に停止する。

[run.sh](run.sh) は `stress/` で次の固定条件を使う。[設定](.config/nextest.toml) でも再試行を無効化した。

```sh
export CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=1
cargo nextest run --locked --cargo-profile release --profile stress \
    -p stress-gen --features stress --test catalog \
    --retries=0 --flaky-result fail --test-threads=1 --stress-count 1
```

### 生成器の移植

`stress/` を一式で移せる。生成器は Rust の標準ライブラリと `zip = 4.6.1`、`sha2 = 0.10.9` だけを直接使用し、推移依存も [Cargo.lock](Cargo.lock) で固定する。`mutate.rs` にバイト変異と SplitMix64（出力はリトルエンディアン）、`text.rs`、`archive.rs`、`http.rs` に形式ごとの知識を置いた。固定日時の ZIP を生成し、大きな詰め物は 64 KiB ごとに書く。生成物はコミットしない。

CLI は `stress-gen GENERATOR SEED SOURCE [ARG]` で標準出力へ1件分を出す。SOURCE は `params.source`、ARG は残る1項目の値（`bytes`、`percent`、`variant`、`body_bytes` のいずれか）。0バイトと末尾欠損には ARG がない。乱数を使わない操作の seed は 0。次は `stress/` で `jmd-cut-10` の入力だけを再生成する例。

```sh
CARGO_BUILD_JOBS=4 cargo run --quiet --locked --release -p stress-gen -- cut 0 jmd 10 | sha256sum
```

種文書3点は架空の内容で自作。`seeds/example.choba-pack` は本リポジトリの架空の委任状仕様例 `power-of-attorney.choba-pack` と同じバイト。資産のライセンスは本体と同じ Apache-2.0。

## 台帳補記　保存経路と第91の履歴

第91の判定書 `REVIEW_BATCH91.md` §4 とコミット `ea4b233` を照合した。修正は `office-mcp` の `plugins/store.rs` にある `open(write=true)` で SQLite のロック待機を30秒にしたもの。第91の差分に `snapshot.rs` は含まれない。

現行の文書保存は `office-web` の `document.rs` にある `Editor::save`（Web は `save_web`）から `saved_view`、`replace` を経て、`office-core` の `snapshot.rs` にある `Snapshot::open`、`commit`、`publish` へ進む。関連箇所は `directory_lock`、SQLite の `save_receipt`、`Library`（`library.rs` と `library/files.rs`）、MCP の `plugins/store.rs`、`workflow/store.rs`、`signing/store.rs`。第2段階の試験と対応する箇所は下表のとおり。

| 試験名 | 先行処理を止める箇所 | 再開条件 |
|---|---|---|
| plugins | ID の重複検査後、INSERT 前 | 別の登録が書込用 DB を開こうとする |
| workflow | チェックポイントの初回保存、INSERT 前 | 別の開始要求がディレクトリのロックを取りに来る |
| signing | 対象 PDF と要求を検査後、封筒の INSERT 前 | 別の準備要求が署名 DB を開こうとする |
| library_copy | Library の新規書込、ロック取得後 | 別の複製が同じディレクトリをロックしようとする |
| library_rename | 転送先の確認後、リンク前 | 別の改名が同じディレクトリをロックしようとする |
| editor_save | 編集元の版を確認後、置換前 | 競合する保存が成功する |
| snapshot_publish | publish の最終確認後、persist 前 | 別の保存が同じディレクトリをロックしようとする |
| save_pdf_read | publish の最終確認後、persist 前 | PDF 出力担当が完全な版を読み込み、描画に移る |
| process_save | 子の編集元の版を確認後、置換前 | 別の子が保存を確定する |

## 第2段階の再現手順

第1段階と同じ Linux、Python、cargo-nextest と負荷ゲートを使う。ルートの開発用依存とフォントが必要。製品をビルドする前に1分負荷16未満を5分間隔で2回確認する。

```sh
CARGO_BUILD_JOBS=2 ./stress/run-stage2.sh
```

[実行スクリプト](run-stage2.sh) は生成器を別ワークスペースでビルドし、製品側で `office-mcp` の `stress-hooks` を有効にする。試験は debug assertions を有効にした test プロファイル専用。フックにも同じ条件を付け、通常の回帰と release から外す。製品側から接続部を読み込むため、生成器の依存や台帳に製品のパスは入らない。

- nextest 0.9.131 の stress プロファイルで `--retries=0 --flaky-result fail --test-threads=1 --stress-count 1` を使う。回数は試験関数内で固定し、同一プロセスでの増加と毎回新しい場所での競合を区別する。
- 異常入力88件は1件1プロセス。生成と SHA-256 照合を先に行い、製品の読込・拒否または保存と保持検査を計時する。HTTP は実際の要求をファイルから `serve_one` に流す。既存の原本とパック DB は前後のファイル一覧とハッシュを照合する。
- 反復は各形式1プロセスで100回。10回ごとに PDF を出力する。毎回、自プロセスの VmRSS と VmHWM、FD 数、作業フォルダーの残りを記録する。MB は 1,000,000 バイト。
- 競合はバリアとシード115由来の0〜5 msの遅延を併用する。各8並列で1,000回、登録3種はさらに32並列で各100回。プロセス間は独立した子8個を維持し、毎回新しい作業フォルダーと DB を開いて200回。見張りは1回10秒。先行処理がロックを持つ区間では競合側のロック取得開始を待つ。勝者や順序は固定しない。
- 1分負荷が16以上なら計時前に待機する。各回の前後の負荷を含む JSON Lines を `target/batch115a/stage2/measurements.jsonl` に記録する。[集計](office/verify.py) は前後どちらかが16以上の記録、欠番、重複、台帳との不一致、規定値超過で失敗する。再測定時は空の `OFFICE_STRESS_DIR` を指定する。オフラインで Cargo のメタデータを事前に作る場合は、同じ作業ツリーの `cargo metadata --locked --format-version 1 --features office-mcp/stress-hooks` の出力を `OFFICE_STRESS_METADATA` に指定する。
