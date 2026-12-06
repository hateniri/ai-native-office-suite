# 第61バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は HEAD `5d60aa6e4fcbd6b427d4161cd47db46ca5cb19c6`（第61バッチの実測記録コミット）。この範囲には次のコミットが含まれる。

- 指示書 `4b53474daf67b4cba072cdff525f7392d480210c`
- 実装 `cd25f682a18946b85887e7ea03fed2898015e038`
- 実測記録 `5d60aa6`

起点は第60バッチ判定記録 `2f17f036d03f982cdde2cfc060acc6cd69c18eb1`。

判定中に、実装者が回帰試験の結果と push 照合を記録したコミット `96938be9626c4966e54579a0be00c48435166afc` が main に積まれた。差分は `WORKLOG.md` の23行追記だけで、コードは `5d60aa6` と同一である。そのため、この判定はこのコミットにもそのまま当てはまる。記録内容も下で照合した。

本バッチは D-030 の2番目の段階である。Package 形式でアセット（画像など）の実バイトを保持し、Package を書き出せるようにし、形式移行を登録制の連鎖に作り替えた。判定は [第61バッチ指示書](BATCH61_INSTRUCTIONS.md) の受け入れ条件と、D-013 の物差しに照らして行った。物差しは仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010 の綺麗さである。

結果の要約:

- **差分の範囲：** `2f17f03..96938be` は28ファイル（追加5、変更23）。内訳は指示書1件、実装26件、`WORKLOG.md` である。`docs/DECISIONS.md`・`services/`・未追跡の `CONSULT_*.md` への差分は0だった。範囲外の仕事（Tauri、旧PDF依存の撤去、画像の生成・変換、共同編集へのアセット同期）は含まれていない。
- **アセット保持と決定的な書き出し：** 画像入りフィクスチャ `tests/fixtures/package/image.jmd`（1,763 B）を Python 標準ライブラリだけで独立に検査した。収録順、stored、1980-01-01、モード 100644、manifest の各 SHA-256、PNG の各チャンクの CRC と画素列を確かめ、WORKLOG の表とすべて一致した。モデルからの2回生成、load→save(Package) の往復、フィクスチャの全バイトが一致することは、試験で固定されている。
- **SingleText ↔ Package：** 3形式とも両方向で全バイトが一致すること、改変したアセットが SHA-256 不一致として検出されること、参照先の欠落が `validate` の `missing_asset` で位置付きで検出されることが、試験として実在する。既存の読み側の負例試験は削除・弱化されていない。
- **migrate：** 0.x→1.0 の登録段1つを順に適用する形になった。ID・未知ブロック・拡張項目・同梱ファイルが保持されることと、範囲外の版・不正な表記・版不一致が `/format_version` の明示エラーになることが試験されている。
- **テストと書式：** fmt の差分0、Clippy の警告0。製品は seccomp 有効方式の全件実行で239件すべて成功した（起点226件から13件増、削除0、名前変更1）。サービス回帰39件、共同編集実験79件、監査プローブ23件も全件成功した。件数はいずれも実装者の申告と一致した。
- **監督側で出た `composite_expires_parent_and_envelope_together` の失敗：** 自分の複製でも高負荷時に再現した（load average 50〜90で計7回失敗）。ただし起点 `2f17f03` のビルドも同じ条件で4回とも同じ形で失敗した。負荷が下がった時間帯の seccomp 有効の全件実行では成功した。この試験と、試験が通るコードは本バッチで変わっていない。以上から、**本バッチによる後退ではなく、負荷による時間依存の揺らぎ**と判定した（[第7節](#7-composite_expires_parent_and_envelope_together-の失敗の切り分け)）。
- **push照合：** `ls-remote`・`origin/main`・ローカル HEAD の三者が `96938be…` で一致した。

判定を変えない留意が5件ある（[指摘](#指摘留意判定を変えないもの)）。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker61/` に置いた。
  - 複製は2つ作った。`repo/` は判定対象の `5d60aa6` に固定した。`base/` は起点の `2f17f03` で、テスト関数の比較と期限試験の対照に使った。
  - 自作スクリプトは `work/`、出力は `out/` に置いた。
- **環境：**
  - 全コマンドで `work/env.sh` を読み込んだ。中身は `CARGO_HOME`・`CLAUDE_CODE_TMPDIR`・`TMPDIR` を `target/checker61/` の下に向ける設定と、PATH の先頭に `/tank/apps/tools/cargo/bin` を置く設定である。
  - ツールチェーンは cargo 1.100.0・rustc 1.100.0・rustfmt 1.11.0・clippy 0.1.100。
  - 依存は判定用のCargoホームに `cargo fetch --locked` で取得した（`out/fetch.log`、共同編集実験の分も含む）。ビルドとテストはすべて `--locked --offline` で行った。
  - 試験は `RUST_TEST_THREADS=1` で実行した。サービス試験には既設の `target/batch18/venv` を読み取りで使った。
- **実装者の `target/batch61/` の扱い：** 証拠ファイルの読み取りと照合だけに使った。そのビルド成果物や Cargo ホームは使っていない。
- **ホストの負荷（開示）：** 判定の間、ホストは8コアに対して load average 37〜120が続いた。監督側と実装者の試験、他のプロジェクトが同時に動いていた。製品の stdio スイートは1回の実行に約2時間17分（8,212秒）かかった。
- **判定作業の段取り変更（開示）：**
  - 最初の直列実行は、seccomp 無効方式の製品で期限試験が失敗して終了101になった。`cargo test --workspace` は失敗で止まるため、後ろの office-pdf・office-web が実行されなかった。
  - そこで、走り出した直後の監査プローブを止めた（`out/runs/probes-stopped.*`）。製品は `--no-fail-fast` を付けて組み直し、期限試験の単独実行5回を先頭に置いて再開した。
  - 時間短縮のため、次の3つは途中で並行実行に切り替えた。止めた時刻は `out/runs/timeline.jsonl` にある。
    - seccomp 無効方式の残り（office-pdf・office-web）は、別の target ディレクトリ（`target/checker61/target-plain`）で実行した。
    - 共同編集実験。
    - サービス回帰（seccomp 無効方式の1回だけ）。
  - seccomp 有効方式の製品は、親の順番待ちを止めた後もそのまま完走させた。そのため終了コードは timeline ではなくログの最終行で読んだ。
  - 監督側の確認の時点で「実行中」と表示されていた判定側のシェルのうち、待機用のものは試験本体ではない。最初の1件は `tail -F | grep -m1`、後の2件は `pgrep -f` が自分自身のコマンド行に一致するという作りの不備で、待つ対象が終わった後も抜けられなかった。いずれも止めた。試験本体はハングしておらず、終了時刻はログで確かめた。

## 受け入れ条件ごとの確認

### 1. 差分の範囲

`git diff --name-status 2f17f03 96938be` の実測は28ファイルだった。

- `2f17f03..4b53474` は `docs/BATCH61_INSTRUCTIONS.md` の1件だけ。
- 実装 `cd25f68` は26ファイル。
  - office-core のソース13件（新規の `migration.rs`・`package/references.rs` を含む）と試験2件（新規の `tests/package.rs`、`tests/codec.rs`）
  - office-mcp の3件（`server.rs`、`signing/reports.rs`、試験2件のうち `stdio.py`・`stdio.rs`）
  - office-web の2件、collab-proto の2件
  - `README.md`、新規フィクスチャ `tests/fixtures/package/image.jmd`
- `5d60aa6` と `96938be` は、どちらも `WORKLOG.md` の追記だけ（27行・23行）。
- `docs/DECISIONS.md`、`services/`、`CONSULT_*.md` への差分は0。

入口の変更（`operations::prepare`・`generate_from_template`・office-web の `decode` にあった「Package は読み取り専用」という拒否を外したこと）は、指示書の仕事5「既存の入口で Package の読み書きが使える範囲を確認し、壊れている箇所を直す」の範囲と判断した。新しいツールは追加されていない（`--print-registry` の公開34件・登録60件・88,499 B が既存と一致したことは、実装者の実測による）。

### 2. アセットの保持と Package 書き出し（仕様1.8）

**モデル：** `PackageContents` は `BTreeMap<String, Arc<[u8]>>` で、パスをキーにして実バイトを保持する。あわせて manifest と各ファイル項目の未知キーも保持する。3形式の文書型が `package: Option<PackageContents>` を持つ。本文から参照されないファイルも、読み込み時にすべて取り込まれる。内容は `package_mut()` による明示操作でしか変わらない。

**書き出し（`package::write_with_limits`）：**
- 順序は `manifest.json`、主ファイル、残りをパスの昇順。
- 全項目が `CompressionMethod::Stored`、日時は `zip::DateTime::default()`（1980-01-01 00:00:00）、モードは `0o644`。
- manifest は構造体の宣言順（`format`、`format_version`、`main`、`files`）に未知キーを続け、`to_vec_pretty` で書いて末尾に LF を1個付ける。
- 書き出し側も、読み側と同じパス検査（`permitted_sidecar`）と展開サイズ上限（manifest 1 MiB、主ファイル 64 MiB、合計 256 MiB）を通す。
- 書き出す主ファイルは `load_text` で読み直して形式を照合し、参照先の欠けたアセットがあれば保存を拒否する。

**フィクスチャの独立検査：** 自作の `work/fixture_check.py` は Python 標準ライブラリだけを使う。結果は `out/fixture-check.json` にある。

| 項目 | 実測 | WORKLOG |
|---|---|---|
| Package 全体 | 1,763 B、`475ff241…` | 一致 |
| manifest.json | 651 B、`8cd1ca07…`、キー順 `format`・`format_version`・`main`・`files`、末尾LF1個 | 一致 |
| document.jmd | 394 B、`e869356d…`。本文の参照は `![四色](<assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png>)` | 一致 |
| PNG | 75 B、`7f2538a6…`。2×2・8bit・RGBA。IHDR・IDAT・IEND の CRC はすべて正しく、画素は赤・緑／青・白 | 一致 |
| 未参照 .bin | 4 B、`edc81f7e…` | 一致 |
| meta/preview/info | 5 B、`d3e82415…` | 一致 |

5項目とも stored・1980-01-01 00:00:00・`0o100644` で、収録順は manifest、主ファイル、パスの昇順だった。manifest の SHA-256 は4件とも ZIP の実バイトと一致し、manifest にあって ZIP に無い項目は0件だった。

### 3. 往復と等価性

`crates/office-core/tests/package.rs`（新規9件）と単体試験1件の中身を読み、受け入れ条件と対応付けた。

| 受け入れ条件 | 試験 | 検査内容 |
|---|---|---|
| 画像入り Package の往復で全バイト一致、アセット無変更 | `independent_png_fixture_matches_two_writes_and_a_reopened_package_byte_for_byte` | 主ファイルから組み立てたモデルの2回生成がともにフィクスチャと全バイト一致。load→save(Package) も一致。PNG の先頭8バイトと SHA-256、.bin・meta のバイト列。ZIP の順序・stored・モード・日時。未参照ファイルを差し替えても content_hash が変わらず、元の文書は影響を受けない |
| SingleText ↔ Package の両方向 | `empty_packages_and_single_text_have_the_same_canonical_main_in_both_directions` | 3形式とも、アセット無しの Package は2ファイルだけ。主ファイルは SingleText と同一で、再読込→SingleText 保存も同一。主ファイルを取り出して Package にし直すと同一。content_hash も同一 |
| 書き出し後に改変したアセットの検出 | `altered_asset_with_valid_zip_crc_fails_manifest_digest` | ZIP の CRC を正しく作り直しても、manifest の SHA-256 不一致として PNG の位置でエラーになる |
| 参照先の欠落の検出 | `missing_package_image_is_located_and_external_single_text_can_still_open` | 欠落した Package は開ける。`validate` が `missing_asset` を1件、位置 `/blocks/1/content/0/src` で返し、Package の保存は拒否する。SingleText は外部参照のまま開ける |
| 参照の走査範囲 | `checking_references_covers_slide_notes_attachments_and_rich_cells` | スライドのノート、添付列、帳票セルのリッチテキスト、リンク内の画像 |
| 危険なパス（書き出し側） | `writer_and_reader_only_accept_permitted_file_paths` | `../`、`assets/` の非 ULID 名、`meta/a/../b`、バックスラッシュ、主ファイル名・manifest 名の衝突を拒否。読み側は `meta/../` のディレクトリ項目を拒否 |
| 上限（書き出し側） | `writer_obeys_reader_size_limits_including_manifest_bytes`（単体） | manifest・主ファイル・合計の各上限をちょうど1バイト下回ると失敗し、ちょうどなら成功。書き出したものを同じ上限の読み手で読める |
| 未知キーの保持 | `extensions_in_the_manifest_and_its_files_survive_repacking` | manifest と各項目の `x-` キーが再保存後も一致し、2回目の再保存で全バイト一致 |
| 既存の読み側の負例 | `zip_checks_manifest_main_identity_and_all_member_hashes`、`zip_requires_a_manifest_with_each_file_listed_once`、`manifest_main_and_aggregate_limits_are_enforced`、`member_names_require_package_relative_paths_and_asset_ids` | 本バッチでは変更されておらず、全件成功した |

`codec.rs` の `zip_stored_and_deflated_open_as_the_same_three_documents` は、「Package 保存はエラー」という期待を「書き出したものの再保存が全バイト一致」に置き換えている。仕様変更に沿った修正で、検査の弱化ではない。

読み側は、従来は黙って無視していた ZIP のディレクトリ項目を、`assets/`・`meta/` 配下以外はエラーにするようになった。これは検査の強化である。

### 4. 形式移行（仕様1.3）

`migration.rs` には `Migration { from_major, apply }` の登録表があり、現在の登録は 0→1 の1段だけ。`migrate` の動作は次のとおり。

- 版の表記を解析し、文書の版と照合する。不一致はエラー。
- 現行版（1.0）はそのまま返す。
- 直前の major（0）以外はエラー。新しい minor（例 1.42）からの逆向きも含む。
- 登録された段を順に適用し、適用のたびに major がちょうど1つ進んだことを検査する。

2世代以上前と未来の major（2.0）は、`Version` の解析の時点で `/format_version` のエラーになる。新→旧の書き出しは無い。

試験 `forward_migration_preserves_ids_unknown_blocks_and_package_contents` は、0.17 のスライドに未知ブロック（`plugin.example.diagram` と `x-payload`）、ルートの `x-plugin`、同梱ファイルを入れて移行し、次のことを検査している。

- 文書 ID、`extra`、`slides`（ブロック ID・未知ブロック）、同梱ファイルが一致する
- 移行後の版が 1.0
- Package に書いて読み戻すと同一モデル
- 版不一致・2.0・`1.0.1`・`-1.0` がいずれも `/format_version` のエラー

`codec.rs` の `current_previous_and_unsupported_majors` は、0.7 だけが移行でき、1.x の旧 minor は「previous major」のエラーになることを固定している。

### 5. 入口の接続と公開メタデータ契約

- **公開ハッシュ：** office-mcp の編集・生成応答の `content_hash` は `snapshot::saved_content_hash` に変わった。これは Package なら主ファイルの、SingleText ならそのもののSHA-256 である。書き出される主ファイルは正規化済みの SingleText と同一なので、契約（SingleText 基準）は変わらない。
- **実 stdio：** 新規試験 `editing_and_generating_packages_publish_the_canonical_main_hash` が、Package の題名変更（版1→2）、冪等な再送、ID による再読込、テンプレート生成（別 ID・版1）で、応答ハッシュと主ファイルから独立に計算した SHA-256、`office-inspect` のハッシュ、同梱ファイルが一致することを検査している。
- **Web：** `editing_a_package_keeps_the_container_assets_and_original_block_id`（未編集保存でフィクスチャと全バイト一致、編集後もブロック ID と同梱ファイルを保持）と、`sheet_and_slide_edits_repack_the_original_sidecars` が追加された。
- **JSON 編集の保護：** 明示された項目が失われる書き込みの検出は、Package 内の元の主ファイルに対しても働く（`packaged_json_edits_check_explicit_source_members_before_replacing_the_file`）。

### 6. テストの実在と全件成功、書式・警告

**テスト関数の比較。** 起点 `2f17f03` と HEAD の `#[test]` 関数名を比べた（`out/base-tests.txt`・`out/repo-tests.txt`）。追加は13件、削除は0件、名前変更が1件だった。名前変更は `extension_and_content_must_match_and_packages_stay_untouched` → `…_invalid_packages_stay_untouched` で、Package が編集可能になったことに合わせて、対象を不正な ZIP に絞ったものである。

追加13件の内訳は次のとおりで、WORKLOG の内訳と一致する。

- `tests/package.rs` の Package 統合試験9件
- 書き出し上限の単体試験1件
- 実 stdio 1件
- Web 2件

**実行結果。** 自分の複製で実行した。開始・終了・負荷・終了コードは `out/runs/timeline.jsonl` にある。

| 対象 | コマンド | 結果 |
|---|---|---|
| fmt | `cargo fmt --all --check` | 終了0、出力0バイト |
| Clippy | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 終了0、warning・error 0行 |
| 製品（seccomp 無効） | `strace -f -e trace=connect,bind cargo test --locked --offline --workspace`（11:33:52開始、load 58） | 終了101。stdio より前の92件成功、実 stdio は116件成功・1件失敗（`composite_expires_parent_and_envelope_together`、第7節）。失敗で止まったため、office-pdf・office-web は下の行で補った |
| 製品（seccomp 無効、残り） | `cargo test … -p office-pdf -p office-web --no-fail-fast`（別 target ディレクトリ） | 終了0、30件成功（office-pdf 17、office-web 13） |
| 製品（seccomp 有効） | `strace -f --seccomp-bpf … cargo test --locked --offline --workspace --no-fail-fast`（14:43:19開始） | 失敗0。20スイートで **239件成功**、失敗・無視0（16:27:54終了、約6,275秒）。`error` 行なし。期限試験も成功 |
| 監査プローブ | `cargo test -p office-mcp --test stdio plugin_row_audit_`（seccomp 有効） | 終了0、23件成功 |
| 共同編集実験 | `cargo test --manifest-path experiments/collab-proto/Cargo.toml` | 終了0、10スイートで79件成功 |
| サービス回帰 | `python -m unittest discover -v -s tests`（seccomp 無効、製品と並行） | 終了0、`Ran 39 tests` `OK`（3,476秒） |

**件数の照合。** seccomp 無効方式の件数は、92件＋117件＋30件で **239件** になり、実装者の申告（239件、起点226件から13件増）と一致した。そのうち失敗は期限試験の1件だけである。seccomp 有効方式では、1回の全件実行で **239件すべて成功** し、件数も一致した。

**通信。** 製品（両方式）・監査プローブ・office-pdf/web のトレースで、connect・bind の呼び出しは0回だった。サービスの通信先は `127.0.0.1`（26回）と、存在しない nscd ソケット（8回）だけだった。

**実装者の記録との照合。** `96938be` の WORKLOG 表は、製品239件・監査プローブ23件・サービス39件・共同編集79件、fmt 出力0、Clippy 警告0としている。上表のとおり、件数はすべて自分の実測と一致した。実装者の回帰試験の初回が実行環境の切り替えで終了143になり、集計から外されたことは、`target/batch61/interruption.json` と WORKLOG に開示されている。

### 7. `composite_expires_parent_and_envelope_together` の失敗の切り分け

**監督側の失敗。** `target/batch61/supervisor-test.log` では、この試験が `FAILED` と表示されていた。ただしログは失敗の詳細が出る前で途切れていた。このログは並列実行（既定のスレッド数）によるものである。

**試験の仕組み。** `composite_stdio.py` の `expiry` は、3つのセッションを開いた後に「現在＋30秒」を親の期限に設定する。その30秒の中で `workflow_start`、承認者の `workflow_approve`、署名依頼の確認までを終え、期限を過ぎてから状態を確かめる。期限の時刻は実時計で固定されているので、呼び出しが遅いと、投票の前か途中で親が期限切れになる。

**自分の複製での再現。** 失敗の中身は毎回同じ型だった。投票時に `validation_failed`「終端状態のワークフローです。」が返るか、`workflow_start` の応答の時点で既に `pending` が None になっている。

| 実行 | 条件 | 結果 |
|---|---|---|
| 製品全件（seccomp 無効） | 直列、load 50〜100 | 失敗（投票時に終端状態） |
| 単独実行5回（`--exact`） | 直列、load 49〜74（自分の起点ビルドと並行） | 5回とも失敗（4回は投票時に終端状態、1回は開始応答の時点で期限切れ） |
| 計測付きの単独実行（HEAD） | load 70 | 失敗。`workflow_start` 11.2秒、`workflow_approve` 20.5秒で、投票中に期限を越えた |
| 製品全件（seccomp 有効） | 直列、load 約40〜60 | **成功** |

**起点との対照。** 自作の `work/expiry_timing.py` は、試験の `Harness.call` と `session` を包んで、呼び出しごとの開始と所要時間を記録するだけのものである（判定対象のコードは変えていない）。これを使い、起点 `2f17f03` と HEAD の office-mcp を交互に4回ずつ、同じ `expiry` で走らせた（`out/timing/ab-*.json`）。

| ビルド | 回 | 開始時 load | `workflow_start` | `workflow_approve` | 結果 |
|---|---|---:|---:|---:|---|
| 起点 | 1 | 84 | 13.0秒 | 26.7秒 | 失敗 |
| HEAD | 1 | 80 | 10.7秒 | 27.5秒 | 失敗 |
| 起点 | 2 | 74 | 5.1秒 | 26.1秒 | 失敗 |
| HEAD | 2 | 70 | 12.3秒 | 29.2秒 | 失敗 |
| 起点 | 3 | 65 | 19.1秒 | 24.2秒 | 失敗 |
| HEAD | 3 | 66 | 9.6秒 | 22.4秒 | 失敗 |
| 起点 | 4 | 76 | 10.4秒 | 26.3秒 | 失敗 |
| HEAD | 4 | 90 | 12.8秒 | 37.0秒 | 失敗 |

起点も HEAD も、同じ負荷で同じように遅くなり、同じ箇所で失敗した。呼び出しの所要時間に、ビルドによる系統的な差は見られなかった。

**変更の有無。** `composite_stdio.py`・`signing_stdio.py`・`workflow_stdio.py` と、`office-mcp/src/workflow`・`src/signing` は、本バッチで変わっていない。唯一の差分は `signing/reports.rs` の構造体リテラルに `package: None` を1行足したことだけである。この試験の最終変更は `aa14124`（2026-11-29）。

**過去の判定。** 第38バッチの判定（`docs/REVIEW_BATCH38.md` 留意1）でも、高負荷時に同じ試験が同じ形（30秒の親期限の前に投票が間に合わない）で1回失敗し、再実行で成功している。

**結論。** この失敗は**負荷による時間依存の揺らぎで、本バッチの後退ではない**。高負荷（load average がおおむね50以上、1呼び出しが10秒を超える状態）では、起点でもほぼ確実に再現する。負荷が下がった時間帯の seccomp 有効の全件実行では成功し、実装者の全件実行（239件成功）でも成功している。受け入れ条件の全件成功は、seccomp 有効方式の全件実行（239件すべて成功、この試験を含む）で満たした。seccomp 無効方式での1件の失敗は、上の対照により本バッチと無関係であることを確かめた。

### 8. push照合

- 判定開始時（2026-12-06T11:15Z頃）の main は `5d60aa6…` で、ls-remote・origin/main・ローカル HEAD が一致していた。
- 2026-12-06T14:37:24Z に `git fetch origin` した後、`git ls-remote origin refs/heads/main`・`origin/main`・ローカル HEAD の3つが `96938be9626c4966e54579a0be00c48435166afc` で一致した。親は `5d60aa6`。
- `git status --porcelain` は未追跡の `CONSULT_*.md` 3行だけで、追跡ファイルの差分は0だった。この3件は判定では内容を読まず扱ってもいない。
- 実装者の `target/batch61/push-verification.json`（12:32:25Z）にも、`96938be…` での三者一致、`tracked_clean: true`、未追跡3件が記録されている。

## 指摘（留意、判定を変えないもの）

1. **期限試験の負荷耐性。** `composite_expires_parent_and_envelope_together` は、30秒の実時計の窓の中で複数の stdio 呼び出しを終える前提になっている。そのため、このホストのような高負荷（load average 50以上）では、起点でもほぼ確実に失敗する。第38バッチに続いて2度目の判定上の揺らぎで、判定作業と監督側の全体テストの両方の時間を奪っている。範囲外の別バッチで、窓を広げる（例：期限を120秒にし、投票後に期限まで待つ）か、試験用の時計を差し込めるようにすることを勧める。
2. **最初の実測記録コミットには回帰試験の結果が無かった。** `5d60aa6` の WORKLOG には試験件数・fmt・Clippy・push 照合が無く、push 時点では実装者の全件実行がまだ途中だった。その後の `96938be` で補われ、件数は判定の実測と一致したので、結論は変わらない。ただし手順としては、全件実行の終了0を確認してから記録コミットを作るほうが望ましい。
3. **外部で作られた Package は、初回保存で正規化される。** Deflate の ZIP、別の収録順、ディレクトリ項目、manifest の `main_file` 表記は、最初の save(Package) でこの実装の正規形に書き換わる。全バイトの往復保持が成り立つのは正規形の Package についてである。WORKLOG に明記されており、仕様1.8（読み手は両対応、書き出しは既定 stored）とも矛盾しない。ただし利用者向けには「初回保存で ZIP の表現が変わる」ことを案内しておくとよい。
4. **Package 読み込み時のメモリ。** 読み側は、従来ストリームで計算していた SHA-256 をやめ、全項目の実バイトをメモリに保持するようになった（上限は合計 256 MiB）。アセット保持のために必要な変更で、上限も維持されている。ただし大きな画像を同梱した文書を同時に多数開くサーバー用途では、`Arc` で共有されていても常駐量が増える点に注意が必要である。
5. **判定側の段取り変更（開示）。** 判定の方法の節に書いたとおり、製品の seccomp 無効方式は、全件の一括実行と office-pdf・office-web の補完実行の2つに分かれた。サービス回帰は時間短縮のため1方式だけで、製品と並行して実行した。本バッチは `services/` を変更していない。

## 判定側の成果物（Git管理外）

- `target/checker61/out/`
  - `fixture-check.json`（フィクスチャの独立検査）
  - `timing/`（期限試験の呼び出し別所要時間。`ab-base-*`・`ab-repo-*`・`repo-1`）
  - `base-tests.txt`・`repo-tests.txt`（テスト関数名）
  - `fetch.log`・`base-build.log`
  - `runs/`（fmt・Clippy・ビルド・製品・単独の期限試験・プローブ・共同編集・サービスのログとトレース、`timeline.jsonl`、止めた試行の `probes-stopped.*`）
- `target/checker61/work/`
  - `env.sh`・`run_checks.py`・`fixture_check.py`・`expiry_timing.py`
