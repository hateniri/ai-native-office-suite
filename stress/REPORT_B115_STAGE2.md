# 第115-B 第2段階　資源上限・全規模・境界・Desktop・回帰

2026-12-25 UTC　実装担当の測定記録。独立チェッカーの判定待ち。

**D2 は NG。** 配布物で数値を変えてから計算列が更新されるまでの中央値が、[初回](https://github.com/hateniri/ai-native-office-suite/actions/runs/51803209416)の 4.990766 秒に対し、[回帰時](https://github.com/hateniri/ai-native-office-suite/actions/runs/51809780853)には **6.656143 秒** となった。上限 5 秒を 1.656143 秒超過した。後者も最大1分負荷 3.06 の有効な実行であり、3回すべてが 5 秒を超えた。判定役へ未達を報告した。両実行の値を残し、基準変更、D2 対策の製品修正、仮想スクロール実装は行っていない。

先行ゲートの最大 RSS は **703.57 MB**。S1〜S3 と L1〜L7 はいずれも指定の数値・整合条件に収まった。第113回帰 595 件、第115-A耐久 103 件は全件成功した。画面変更はない。製品変更があるため **第114-B 第0部で beta.2 の再照合が必要**。

## 起点・実施順・計測条件

- P1　着手前に作業クローンを同期し、HEAD、fetch 後の origin/main、`git ls-remote origin refs/heads/main` がすべて `1863759c7b03674d5a1eac753d93414d2f82dd08` で一致した。[第1段階の独立判定](../docs/REVIEW_BATCH115B_STAGE1_20261225.md) は OK。
- P2　[開始ゲート](b115_stage2/records/gate.log) は 14:35:56 の 3.01 と 14:40:56 の 2.38。300秒間隔で連続2回16未満。`yokohama-dev-01`、rustc 1.100.0、cargo-nextest 0.9.131、ビルド並列数2、`RUST_TEST_THREADS=1`。nextest は `--test-threads=1 --retries=0 --flaky-result fail --stress-count 1`。
- P3　[実行ログ](b115_stage2/records/runs.jsonl) に各回の開始、終了、実行中を含む最大負荷、終了値を保存。S・L は約0.25秒ごと、Desktop は約0.1秒ごと、回帰コマンドは約0.5秒ごとにも負荷を採取した。S・L の最大1分負荷は 6.09。測定の無効・再測定は0回。試験一覧の準備で1回、負荷16以上を検出し、除外して取り直した。詳細は C7 に記載。
- P4　B-0 と同じ test プロファイルの `opt-level=1`、debug assertions 有効。各ケースを独立プロセスで3回実行。時間は中央値、各工程の開始時に `/proc/self/clear_refs` に 5 を書いて VmHWM をリセットし、各回の `max(start_rss_bytes, peak_rss_bytes)` の最大値を採った。1 MB は 1,000,000 B、1 MiB は 1,048,576 B。Desktop は別途 D5 のプロセス群を採取した。
- P5　[B-0 の生成器](b0/generate.py)と同じシード `11520261225`。[SHA-256 台帳](b115_stage2/records/inputs.json)に全16条件のサイズ、ハッシュ、画像資産別のハッシュを記録した。生成した原稿・画像・PDF・配布物はコミットしていない。

| 実行順 | コミット | 検査 |
|---|---|---|
| 1 | `9c3591c` | F3 実装後、最初の計測は L4 ちょうど。14:44:34 開始 |
| 2 | `fb3d8e9` | 14:45:27 から S1、S2、S3 |
| 3 | `e513e3b`、`a278532` | 14:48:12 から L1 ちょうど、L1 超過、L2〜L7。L4 ちょうどには先行ゲートの3回を使用 |
| 4 | `809f22b` | 15:06:13 から D1〜D5。実行後にローカル回帰に着手 |
| 5 | `cb50092`、`aeccdc4`、`e6f9903` | 回帰、専用試験、静的検査、release 検査、CI。Desktop 再計測は 16:01:53 開始 |

## F3 の製品変更と制限事項

- [office-core の読み込みガード](../crates/office-core/src/resource_limits.rs) を [lib.rs](../crates/office-core/src/lib.rs) から非公開モジュールとして登録。[json.rs](../crates/office-core/src/json.rs) で1表20,000行、全表の行数×列数と全レイアウトの記録セル数の和400,000、スライド1,000枚を上限とした。
- [package.rs](../crates/office-core/src/package.rs) で、文書・表計算・スライドの画像資産をハッシュ照合後に各1回検査。未参照も対象。PNG IHDR、JPEG SOF、GIF 論理画面、WebP VP8/VP8L/VP8X からデコードせず幅と高さを取り、`u64` で積算する。1枚50,000,000画素、合計400,000,000画素まで。読めない寸法は資産名と理由、超過は種別・実測・上限と該当資産名、合計超過には画像資産数も返す。
- ZIP 展開後の既存の各上限を保持し、サイズ超過エラーに実測と上限を明記。manifest 1 MiB、本体64 MiB、全体256 MiB。HTTP 本文は文書8 MiB、パック512 MiB を維持。[README の制限事項](../README.md#制限事項) に全上限と5,000万画素級の写真、多数の写真について追記した。
- ファイル形式、公開 API、画面の変更は0件。既存の ZIP 正常系試験で使った1バイトの仮データと文字列 `asset` を、既存の実 PNG に置き換えた。試験名、破損時の検査、往復一致条件は維持した。試験フックは通常 release に含めていない。

## 先行ゲート・全規模・境界の実測

各時間は秒。表の最大 RSS はそのケースの全工程、全3回の最大。超過入力の「開く」は理由付き拒否までの時間。ダッシュは測定対象外。一次記録は[工程別117行](b115_stage2/records/measurements.jsonl)、[照合48件](b115_stage2/records/checks.jsonl)、[起動・負荷記録](b115_stage2/records/runs.jsonl)。

| ケース | 開く | 編集 | 保存 | 再読込 | PDF | 最大RSS (MB) | 最大1分負荷 |
|---|---:|---:|---:|---:|---:|---:|---:|
| `l4_exact` | — | — | — | — | 1.698646 | 703.57 | 4.53 |
| `jsheet_100` | 3.367677 | 3.918401 | 8.898122 | 2.511025 | 6.412526 | 587.24 | 4.94 |
| `jslide_100` | 0.521013 | 0.040330 | 0.150586 | 0.024487 | 0.252394 | 305.43 | 6.09 |
| `jmd_100` | 0.545879 | 0.165541 | 0.519630 | 0.077203 | 0.157941 | 386.43 | 5.76 |
| `jsheet_200` | 6.087536 | 7.061083 | 15.736416 | 4.824014 | 10.920320 | 900.13 | 4.30 |
| `l1_over` | 1.466148 | — | — | — | — | 136.00 | 3.58 |
| `l2_over` | 1.969805 | — | — | — | — | 175.86 | 3.65 |
| `jslide_1000` | 0.686002 | 0.420476 | 0.879712 | 0.183451 | 1.632783 | 327.19 | 3.93 |
| `l3_over` | 0.074145 | — | — | — | — | 21.65 | 3.86 |
| `l4_record` | — | — | — | — | 1.119810 | 502.96 | 3.87 |
| `l4_over` | 0.001507 | — | — | — | — | 11.06 | 3.80 |
| `l5_header` | 0.000699 | — | — | — | — | 10.92 | 3.80 |
| `l6_exact` | 0.491397 | — | 0.005418 | 0.006405 | 9.746672 | 711.88 | 3.82 |
| `l6_over` | 0.006312 | — | — | — | — | 14.35 | 3.57 |
| `l6_reuse` | — | — | — | — | 9.949016 | 704.57 | 3.49 |
| `l7_zip` | 0.000994 | — | — | — | — | 10.80 | 3.41 |

### S1〜S3

| 条件 | 照合結果 | 指定値との比較 |
|---|---|---|
| S1　10,000行×20列、計算20,000セル | A列の先頭10セルを100〜109に変更。3回とも再読込後の10セル、先頭行の四則演算 1,860、列 SUM から先頭を引いた 438,228 が独立計算と一致。PDF 1,324頁 | 適合。順に15・8・15・15・30秒以内、983 MB 以内 |
| S2　100枚 | 各スライドのタイトル・段落・線・320×180 PNG を保持。3回とも外部検査で100頁、全頁に1画像、計100画像 | 適合。各2秒以内、609 MB 以内 |
| S3　10万字と4,000×3,000 PNG 4枚 | 3回とも資産4枚の SHA-256 が一致。PDF 62頁、代替テキスト4件、埋め込み画像0枚 | 適合。各2秒以内、757 MB 以内 |

S の全9回で保存した版と再読込後の版・内容・バイト数が一致し、PDF 生成に成功。外部検査には `pdfinfo`、`pdfimages -list`、`pdftotext` を使用した。

### L1〜L7

| 条件 | 上限ちょうど・再利用 | 超過・偽装の読み込み結果 |
|---|---|---|
| L1　行数 | 適合。20,000×20＝400,000セル。開く・保存・再読込が各30秒以内、PDF 60秒以内、1,000 MB 以内。3回とも一致、PDF 2,647頁 | 適合。20,001行を上限20,000行で拒否 |
| L2　セル数 | 400,000セルの受理は L1 で確認 | 適合。行数上限に触れない7行×57,143列＝400,001セルを上限400,000で拒否 |
| L3　スライド枚数 | 適合。1,000枚の開く・保存・再読込が各15秒以内、PDF 45秒以内、1,000 MB 以内。3回とも一致、1,000頁・1,000画像 | 適合。1,001枚を上限1,000枚で拒否 |
| L4　1画像 | 先行ゲート適合。10,000×5,000 PNG 1枚を読み込み、PDF 1頁に当該寸法の1画像。最大 703,569,920 B、上限まで 296,430,080 B | 適合。42,123×1,187＝50,000,001画素を上限50,000,000で拒否。資産末尾 `0104.png` |
| L5　偽装画像 | 対象外 | 適合。20,000×20,000 と記した小さな PNG。400,000,000画素を1画像上限50,000,000で拒否 |
| L6　合計画素数 | 適合。別内容の50,000,000画素×8枚。3回とも400,000,000画素で開く・保存・再読込が通り、スライド内容と全資産が一致。PDF 8頁、全8画像が別オブジェクト（55〜62） | 適合。9枚目の1×1 PNG（末尾 `0144.png`）で「合計画素数 400000001、上限 400000000、画像資産数 9」と資産名を返した |
| L6　使い回し | 適合。50,000,000画素の同一資産1つを8頁で参照。全8頁に10,000×5,000画像、オブジェクト番号は全頁55 | 対象外 |
| L7　ZIP | 対象外 | 適合。展開後合計 268,435,457 B を上限 268,435,456 B で拒否 |

L4・L6 の PDF は45秒以内、1,000 MB 以内。L4、L5、L6 の画像超過はヘッダーで拒否した。超過全7条件で各3回とも理由と値を確認した。拒否まで10秒以内、L1〜L3 は1,000 MB 以内、L4〜L7 は512 MB 以内。S・L の panic、OOM、強制終了、無言の切り捨て、元ファイル破損、一時ファイル残留はいずれも0件。

### 1画像の画素数と PDF のピーク RSS

| データ | 画素数 | PDF 中央値（秒） | 最大 RSS（MB） | 用途 |
|---|---:|---:|---:|---|
| L4 記録 | 25,000,000 | 1.119810 | 502.96 | 比例確認のみ |
| L4 ちょうど | 50,000,000 | 1.698646 | 703.57 | 先行ゲート |
| B-1 1枚 | 99,990,000 | 5.531838 | 1,104.68 | F3 導入前の実測 |

各3回。最大 RSS の増分は最初の2点で 200.61 MB、次の2点で 401.11 MB。両区間とも追加1画素あたり約8 B。[第1段階 B-1](REPORT_B115_STAGE1.md) の4枚条件は 12.868844 秒、1,111.12 MB、1枚との差 6,434,816 B。今回の L6 の別画像8枚と使い回し8頁の差は 7,307,264 B。全画像の展開済み RGBA を同時に保持した場合の増分を下回った。B-1 は [導入前の記録](b115_stage1/b1/measurements.jsonl) を参照した。現在は1画像上限を超える。

## Desktop D1〜D5

[desktop.yml](../.github/workflows/desktop.yml) の ubuntu-24.04 で deb を展開し、既存オフライン E2E に続けて [tauri-driver 試験](b115_stage2/desktop.py) を実行した。両コミットの製品と Desktop 試験は同一。入力は S1 と同じ 6,882,965 B、SHA-256 `2f2833ed57deee28583e01fb15fb6f918fa576c87a84da27a2f4b57ead3bdc90`。各コミットにつき新規プロファイルで3回実行し、中央値を別々に評価した。

| コミット | 回 | D1 入力可（秒） | D2 計算表示（秒） | 保存・再起動（秒） | D5 最大 RSS（MB） | 最大1分負荷 |
|---|---:|---:|---:|---:|---:|---:|
| `809f22b` | 1 | 4.333860 | 4.981220 | 10.772760 | 2,204.70 | 3.20 |
| | 2 | 4.341899 | 4.990766 | 10.656183 | 2,266.05 | 3.11 |
| | 3 | 4.341703 | 5.098997 | 10.707603 | 2,290.01 | 2.80 |
| | 中央値 | 4.341703 | 4.990766 | 10.707603 | — | — |
| `e6f9903` | 1 | 5.818004 | 6.672767 | 22.897570 | 2,169.91 | 3.06 |
| | 2 | 5.804734 | 6.513088 | 14.008761 | 2,248.93 | 2.86 |
| | 3 | 5.856146 | 6.656143 | 13.971496 | 2,287.21 | 2.56 |
| | 中央値 | 5.818004 | **6.656143** | 14.008761 | — | — |

- D1 適合。起動開始から最初のセルの選択と入力欄へのフォーカスを確認するまで。両中央値とも60秒以内。
- **D2 初回は適合、回帰時は NG**。A1 に100を入力して確定し、WebView 内の A1・S1・T2 が `[86, 1692, 437680]` から `[100, 1860, 437694]` に変わり、描画を2フレーム待つまで。S1 は四則演算、T2 は列合計に依存する。前後の中央値を合算していない。差の原因は特定していない。
- D3 適合。保存、アプリ終了、保存ファイルからの新規起動後、各3回とも編集値と独立計算の結果が表示と一致。保存後の SHA-256 は全回 `33c88a9f0350ebdb8175c67aff12286660f1f2a6796898424b0dd8e2be3d18f3`。
- D4 適合。両実行でアプリの panic、WebView クラッシュ、ハング、一時ファイル残留は各0件。回帰時は全3回の保存・再起動・終了後、試験ランナーが D2 超過を検出して終了値1となった。
- D5 記録のみ。約0.1秒間隔で `jk-office` と子孫の VmRSS を同一時点で合計した観測最大値。初回 2,290,008,064 B、回帰時 2,287,214,592 B。いずれも WebKitNetworkProcess と WebKitWebProcess を含む。起動前は対象プロセスが存在しないため開始 RSS は0。共有ページが重複して含まれ得る。

| 証跡 | 一次記録 | 値・SHA-256・ピーク時プロセス |
|---|---|---|
| [初回 CI](https://github.com/hateniri/ai-native-office-suite/actions/runs/51803209416) | [9行](b115_stage2/desktop/measurements.jsonl) | [3回分](b115_stage2/desktop/checks.jsonl) |
| [回帰 CI](https://github.com/hateniri/ai-native-office-suite/actions/runs/51809780853) | [9行](b115_stage2/desktop-ci/measurements.jsonl) | [3回分](b115_stage2/desktop-ci/checks.jsonl) |

## 共通品質・回帰・証跡

| ID | 実測と確認結果 |
|---|---|
| C1 | 適合。第113の `test-names-113.jsonl` と[成功名一覧](b115_stage2/regression/test-names-115b.jsonl)が重複数を含めバイト単位で一致。595件、欠落・改名・失敗・無視すべて0。製品の[総合終了値](b115_stage2/regression/product-release.rc)と[照合終了値](b115_stage2/regression/regression.rc)はともに0 |
| C2 | 適合。第115-A の103件全件成功、274.339秒、[終了値0](b115_stage2/regression/a103.rc)。[8,888行](b115_stage2/regression/measurements.jsonl)を検証し、異常入力88件（既存拒否73・追加拒否2・受理保持13）、反復300回、スレッド競合8,300回、プロセス間競合200回が一致 |
| C3 | 適合。製品416件のうち F1 の4件を名前で分離。F1 4件と F3 4件を専用フィルターでも実行し8件成功。S・L は `stress-hooks` の `stress::b2` 16件を各3回。第115-A のフィルター外30件は通常の6件、B-0 の6件、B-1 の2件、今回の16件。`#[ignore]` 追加0 |
| C4 | 適合。fmt 3構成（製品・共同編集・Desktop）各0バイト。Clippy 6構成（製品・共同編集・Desktop の GUI あり／なし・Windows GNU の製品／Desktop）すべて `-D warnings`、警告0 |
| C5 | **報告書作成時点で3本成功は未達**。`e6f9903` は [Rust](https://github.com/hateniri/ai-native-office-suite/actions/runs/51809780867) と [Display and PDF](https://github.com/hateniri/ai-native-office-suite/actions/runs/51809780819) が success、[Desktop](https://github.com/hateniri/ai-native-office-suite/actions/runs/51809780853) は D2 で failure。報告書を含む最終 SHA の3本と D1〜D5 は push 後に同 SHA の Actions で確認し、実行 URL と結果を完了報告に残す |
| C6 | 適合。通常 release の office-mcp、office-web、office-pdf、office-inspect と、初回 deb 内の jk-office・office-pdf を `nm -C` と `strings -a` で検査。6本ともフックのシンボル・識別子0件 |
| C7 | 適合。S・L 117行、Desktop 18行、耐久8,888行の計9,023行で全10項目が揃った。負荷未記録と16以上の測定採用は0件。試験用ファイル残留0、作業クローンで新規の管理外ファイル残留0 |
| C8 | 本書と、実測値・照合ログ・SHA-256・再現方法・製品変更点・申し送りを収録。最終判定は独立チェッカーに委ねる |

[回帰内訳](b115_stage2/regression/summary.json) は Rust 製品412、Desktop GUI あり11・なし11、共同編集79、ワークフロー39、ブラウザー5、スキーマ・決定台帳2、グリッド12、入口24。製品は `--list` と成功名が一致し、25群で失敗0。第113と今回の試験名一覧の SHA-256 は `a484128d3b9a215ecb56835b1c98a71df3e4ef2f3f3e9e05837b9dbc961a706f`。HTTP の再保存4例もバイト単位で一致した。

[終了値・負荷・コマンド・ログのハッシュ](b115_stage2/regression/commands.jsonl) と [試験名・fmt・Clippy・実行ファイルの検査結果](b115_stage2/regression/checks.json) を参照。`valid` は負荷条件、`accepted` はその条件と終了値0の両方を満たすことを示す。C6 では `stress_hooks`、`OFFICE_STRESS_`、試験モジュール、全停止点の `-enter`、`-checked` 識別子を検索した。

### 除外・再実行と一時ファイル

- S・L、Desktop、103件の実行では負荷無効0、負荷による再測定0。Desktop は両コミットとも有効。S・L の最大負荷6.09、Desktop は3.20と3.06、103件は6.10。
- 回帰準備の `product-list` 初回は最大負荷17.44で無効。再取得時は13.60。`product-release` の最大負荷は15.91。`a103` の初回はオフラインキャッシュに `indexmap 2.15.0` がなく、入力生成器のビルドで終了値101。試験開始前で測定行は0。既存キャッシュの内容を `stress/Cargo.lock` と照合し、生成器をビルドして103件を実行した。
- 初回の [Rust CI](https://github.com/hateniri/ai-native-office-suite/actions/runs/51803209568) では `codec.rs` の正常なパッケージに仮の PNG を入れていた2件が寸法検査で失敗した。`cb50092` で正常用の入力を修正し、製品の拒否条件は維持。後続のローカル回帰と Rust CI の双方で2件の成功を確認した。
- S・L は各回前後に計測用領域と照合用領域を検査し、原稿生成用の一時ディレクトリも削除した。Desktop は各回の専用 TMPDIR とプロファイル削除を確認。耐久試験の専用領域は `rmdir` で空を確認した。ローカルの GUI 試験は専用 D-Bus と XDG 領域で実行。環境の FUSE マウント警告があり、試験終了後に空の一時ディレクトリと専用キャッシュを含むセッション領域を削除した。既存の Git 除外対象の Desktop スキーマ5件は開始時とハッシュが一致した。

## 証跡の再確認

`case`、`phase`、`seconds`、`start_rss_bytes`、`peak_rss_bytes`、`output_bytes`、`load1_before`、`load1_after`、`commit`、`started_at` を検査する。以下の照合は入力を再生成せず、コミット済みの一次記録を読む。`audit.py` は C7 まで照合後、回帰時の D2 超過により終了値1を返す。

```bash
python3 -B stress/b115_stage2/evidence.py
python3 -B stress/b115_stage2/audit.py
```

| データ | 行数・件数 | SHA-256 |
|---|---:|---|
| [入力台帳](b115_stage2/records/inputs.json) | 16 | `99d046ec9a0d7bae3c661fa0d781331efaabb38175d3b4e89a68abd39a90b6d9` |
| [S・L](b115_stage2/records/measurements.jsonl) | 117 | `b63294e9cbaf505e09ac539aa350dec438d9b3330de6ae4e14e7af17b5a87cee` |
| [Desktop 初回](b115_stage2/desktop/measurements.jsonl) | 9 | `5d8c742d9c77da439df76f9872695639d7f2ec73d0c5f31a96c142e7be2e9b8c` |
| [Desktop 回帰時](b115_stage2/desktop-ci/measurements.jsonl) | 9 | `a458097d785ac7dd7866b04fcde5473dda3a662f870a14d8eff8a445afcfdb91` |
| [第115-A 再実行](b115_stage2/regression/measurements.jsonl) | 8,888 | `44c0f7df799b3f0ab0471f42d3086849afaddb9573567f17ec698163af64f107` |

### 再現コマンド

Linux で Python 3.11 以降、Poppler、cargo-nextest 0.9.131 と既存のビルド依存関係を用意する。新しい出力先で順番に実行する。`gate` が開始負荷を2回確認し、L4 のゲート失敗時は L4 記録だけを追加して停止する。

```bash
set -euo pipefail
export CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 RAYON_NUM_THREADS=2
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
unset B0_GATE
results="$PWD/target/b115-stage2"
python3 -B stress/b115_stage2/stage2.py gate "$results"
export B0_GATE="$results/l4_exact/gate.log"
python3 -B stress/b115_stage2/stage2.py full "$results"
python3 -B stress/b115_stage2/boundary.py run "$results"
```

Desktop は同一コミットの [desktop.yml](../.github/workflows/desktop.yml) の Linux ジョブを使用する。展開した deb の `installed/usr/bin/jk-office` に対し、`tests/desktop/run.sh` のオフライン実行内で `/usr/bin/python3 -B stress/b115_stage2/desktop.py installed/usr/bin/jk-office evidence` が起動する。`desktop-linux-evidence` の `b115/` に JSON Lines が入る。通常回帰と静的検査は [コマンド一覧](b115_stage2/regression/commands.jsonl) の各 `cmd` を対応する環境で実行し、ラベルごとに標準出力・標準エラーを `.log`、終了値を `.rc` として保存する。`$base` は第113の記録がある作業フォルダ、`$work` はビルド領域、`$u` は今回の証跡作業領域。`service` は `services/workflow-langgraph` で実行した。

```bash
python3 -B stress/b115_stage2/regression.py "$u/c" "$base/target/batch113/regression/verified/test-names-113.jsonl"
OFFICE_STRESS_DIR="$results/a103" bash stress/run-stage2.sh
cargo nextest run --locked --config-file stress/.config/nextest.toml --profile stress \
  -p office-core --lib --features stress-hooks --test-threads=1 --retries=0 \
  --flaky-result fail --stress-count 1 --no-fail-fast \
  -E 'test(/^resource_limits::tests::/) | test(/^operations::formula::column_aggregate_tests::/)'
```

## 次期版への申し送り

製品変更に伴い、第114-B 第0部で beta.2 の再照合を行う必要がある。文書 PDF の画像埋め込みは今回の範囲外（F4）。現行の代替テキスト出力を維持した。次期版で埋め込みを実装するときは、**画像デコード時のピーク RSS を必ず再計測**する。今回の S3 は画像を展開して埋め込む場合の見積もりには使えない。D2 の未達と併せて判定役に引き継ぐ。
