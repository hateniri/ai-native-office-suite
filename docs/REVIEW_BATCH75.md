# 第75バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

第75バッチ（D-040 への実体要件の補記、Unicode 版数の明記、スキーマ正規表現の Unicode モード明記、空白含み名の JSON／.jmd 差異の明記）は、指示の検証項目1〜7をすべて満たす。根拠は判定側で入力を作って再実行した実測値。実装者の WORKLOG と `target/batch75/` の記録は照合相手として読んだだけで、根拠にはしていない。

| 検証項目 | 結果 |
|---|---|
| (1) 台帳補記 | 満たす（D-040 の末尾に補足1行を追加。第74判定時点（`b7bd1d0`）との差分は追加1行・削除0行で、既存3項と進め方は変わっていない） |
| (2) Unicode 版数 | 満たす（FORMAT_SPEC 1.7 に 17.0 を明記。公式 UCD 17.0.0 から判定側で作った表に対して、公開スキーマと Rust の読み込みはどちらも全1,112,064スカラー値で差異0。フィクスチャの SHA-256 は判定側で作った値と一致。版数を固定する常設試験2件を確認） |
| (3) Unicode モード | 満たす（FORMAT_SPEC 1.7 と公開スキーマのルート `$comment` に明記。スキーマはルートの `$comment` 以外第74と同値。第74判定の行列262件と第73判定の行列84件は、第74判定の出力とバイト単位で一致） |
| (4) 空白含み名 | 満たす（.jmd は6種×3配置の18件すべてが、空白の手前を名前として拒否する。office-inspect と office-web で同じ位置・文言。JSON の6件はスキーマと読み込みの双方で受理し、名前を保持する。第74からの変化なし） |
| (5) 退行確認 | 満たす（Web 往復31件、.jmd 往復81件、行列346件が第74判定の出力とバイト一致。引用 `attrs: {}` は引き続き 422） |
| (6) 回帰 | 満たす（410件が成功し、失敗・無視0。fmt 差分0、clippy 警告0） |
| (7) 差分範囲 | 満たす（9ファイル。製品のソースコード（`crates/*/src`）とサービス・実験・Cargo の差分0。公開スキーマはルートの `$comment` 1行の追加だけ） |

## 1. 作業条件

- GitHub の main を `/tank/userdata/projects/ai-native-office-suite-checker75` に新しくクローンした。HEAD は `1f9cb8af1ac31a2f5f9e327717eb39456b81e5f7`（第75反映記録）。回帰終了後（2026-12-08T11:05Z 過ぎ）の fetch と `ls-remote` でも、origin/main はこのコミットのままだった。
- 回帰には、第74判定のドライバーをこのクローン向けに書き換えた判定側のドライバー `target/checker75/regress75.sh` を使った。共有ツリーから借りたのは依存キャッシュ（`target/checker62/cargo` など）とツールチェーンだけで、`--locked --offline` で実行した。ビルド出力はクローン内に置いた。TMPDIR は `/tank/userdata/codex-tmp/checker75-tmp`。
- 判定側の道具は `target/checker75/tools/` に置いた（追跡外）。
  - `ucd75.py`：公式 UCD 17.0.0 の `DerivedGeneralCategory.txt` から L/N 表を作る。
  - `uni75.cjs`：Node 22.23.4（ICU 78.3、Unicode 17.0）でスキーマのパターンを全数照合する。
  - `unirust/`：office-core に依存する Rust 小プログラムで、読み込み側を全数照合する。
  - `ws75.py`：空白含み名を検査する。
  - 第73・第74判定の `matrix73.py`・`run74.py`・`web73.py`・`jmdweb74.py`：入力・期待値とも変えずに再実行した。
- 入出力とログは `target/checker75/` にある。クローンのソースは、本記録のほかは変更していない（回帰後の `git status` 差分0件）。
- 出荷用 release バイナリ3本の SHA-256（office-mcp `170faf37…`、office-inspect `cf59aeea…`、office-web `e3c4c0c4…`）は、実装者の `regression-summary.json` の値と一致した。回帰の後も `sha256sum -c` で3本とも OK だった。

## 2. 台帳補記（検証項目1）

- `git diff b7bd1d0 1f9cb8a -- docs/DECISIONS.md` は追加1行・削除0行だった。D-040 の見出し、日付、決定者、内容3項、進め方は第74判定時点とバイト単位で同じ。
- 追加された行は D-040 の最後の項目「補足（2026-12-08、第74バッチで実施）」。補足には、第73指示書の「接頭辞＋実体のある名前」についての監督側の解釈として、`plugin.` または `x-` の後に Unicode の文字（Letter）か数字（Number）を少なくとも1つ含むことが書かれ、第1項の種別名に適用すると明記されている。既存の本文と区別でき、補足だと分かる書き方になっている。指示書（対象1）の例示どおり。
- `docs/BATCH75_INSTRUCTIONS.md` は、支給原本 `target/batch75/INSTRUCTIONS.md` と `cmp` で一致した。

## 3. Unicode 版数（検証項目2）

- FORMAT_SPEC 1.7 には次の2点が明記されている。
  - 判定基準は「Unicode 17.0 の文字（General_Category L）または数字（General_Category N）」であること。
  - 版を上げる際は決定台帳に記録し、全 Unicode スカラー値で再照合すること。
- 公式表：判定側で unicode.org から `DerivedGeneralCategory-17.0.0.txt`（SHA-256 `d62e5bab…`）を取得した。この表から、サロゲートを除く全スカラー値について L/N なら1、それ以外を0とする1バイト列を作った。L/N は147,596件で、SHA-256 は `e982c076…33020` だった。これはフィクスチャ `tests/fixtures/unicode-17.0-letter-number.json` の値と一致し、Node の `/[\p{L}\p{N}]/u` で作った同じ列の SHA-256 とも一致した（ICU と UCD の差異0）。第74判定で Node から作った L/N 表ともバイト一致した。
- 全数照合（公式表を正とする）は次のとおり。

| 照合 | 形 | 差異 |
|---|---|---|
| 公開スキーマ（`else` の接頭辞パターン ∧ `not` パターンの否定、`u` フラグ） | `x-`＋文字、`plugin.`＋文字、`x-:`＋文字＋`.` | 0（受理147,596） |
| office-core の `Block` Serde デコード（判定側 Rust 小プログラム） | 同じ3形 | 0（受理147,596） |

- 常設試験は次の2件で、どちらも全数をハッシュにしてフィクスチャと照合する。
  - `decoded_extension_names_match_unicode_17_0_letters_and_numbers`：Rust。両接頭辞で、実際の Serde デコードの受理・拒否を照合する。
  - `schema-unicode.test.cjs`：Node。公開スキーマのパターンを `new RegExp(…, "u")` でコンパイルして照合する。GitHub Actions の `test.yml` にも追加されている。
- 判定側でも Rust の1件と Node の1件はどちらも成功した。フィクスチャの値が公式表から独立に再現できたため、試験は「現在の挙動どうしの一致」ではなく、Unicode 17.0 そのものとの一致を固定している。

## 4. Unicode モード（検証項目3）

- FORMAT_SPEC 1.7 には「公開スキーマの種別名パターンは ECMA-262 の Unicode モードを前提とする。JavaScript でコンパイルするときは `u` フラグを指定する」とある。
- 公開スキーマでは、ルートの `$comment` に `Block type name patterns require ECMA-262 Unicode mode (the u flag in JavaScript).` が追加された。スキーマ全体を JSON として比べると、このルート `$comment` を除いて第74と完全に同値だった。パターンの意味は変わっていない。
- 判定側で確かめたところ、`not` パターンは `u` なしでは `SyntaxError` になり、`u` ありではコンパイルできた。`else` の接頭辞パターンはどちらでもコンパイルできた。Unicode モードでのコンパイルは、常設の Node 試験でも確認している。
- 受理・拒否範囲が変わっていないことは、行列の再実行で確かめた。第74判定の `run74.py` と、同じ入力の行列262件（JSON 102件、.jmd 160件）を、第75の公開スキーマと出荷用 office-inspect で再実行した。出力は第74判定の `matrix74.out` とバイト単位で一致し、診断の位置と文言も同じだった。第73判定の `matrix73.py` の84件も期待との差異0で、出力は第74判定の再実行出力 `matrix73-rerun.out` とバイト一致した。

## 5. 空白含み名（検証項目4）

`ws75.py` で、6種の名前（`plugin. a`、`x- a`、`plugin.`＋TAB＋`a`、`x-`＋U+3000＋`a`、`plugin.  keiri`、`x-`＋U+00A0＋`a`）を判定側で作った。

| 入力 | office-inspect | office-web | 備考 |
|---|---|---|---|
| .jmd 本文直下 `::: 名前` | 6件とも終了1。`line 14, column 1 (/body)` | 6件とも開けず（終了1）。同じ位置 | 文言は `extension block type needs a name after its prefix (at least one letter or number)` |
| .jmd 引用内 `> ::: 名前` | 6件とも終了1。14行3列 | 6件とも開けず。同じ位置 | 同上 |
| .jmd `::: callout` の中 | 6件とも終了1。15行1列 | 6件とも開けず。同じ位置 | 同上 |
| .jmd コードフェンス内 | 6件とも終了0 | 開く。無編集保存200、全バイト一致 | 原文として保持される |
| 対照 `::: plugin.a tag=one`、`::: x-a`＋U+3000＋`b` | 終了0 | 開く。無編集保存200、全バイト一致 | API 上の名前はそれぞれ `plugin.a`、`x-a`。原文全体が `markdown` に保持される |
| JSON（.jslide の本文直下） | 6件とも終了0 | 開く。API に元の名前がそのまま出る。無編集保存200、全バイト一致 | 公開スキーマも6件とも受理 |

- 実挙動は FORMAT_SPEC 1.7 の新しい記述（JSON の `type` は空白を含められる。.jmd は最初の空白で区切られ、`::: plugin. a` は名前 `plugin.` として読み込み時に拒否される）と一致する。
- 常設試験 `json_preserves_whitespace_in_extension_names_while_jmd_reads_the_first_token` は、`plugin. a` と `x-`＋U+3000＋`a` について次を検査し、成功した。
  - JSON：スキーマで受理し、保存と再読込で名前を保持する。
  - .jmd：`/body` を指す位置と文言。
  - 対照：`plugin.a tag=one` の往復。
- 第74からの変化はない。第74判定の .jmd 往復81件（`jmdweb74.py`）は、出力が第74判定とバイト一致した。81件中1件は `plugin. a` の開封時エラーで、これは第74と同じ既知の拒否。

## 6. 退行確認（検証項目5）

- 3経路の種別名判定とエラー文言は、4の行列346件（262件＋84件）で確認した。出力は第74判定とバイト一致した。
- 第73判定の Web 往復入力31件（`legacy` 14件、`prev72` 10件、`web` 7件）を、`web73.py` のまま第75の出荷用バイナリで再実行した。出力は、保存後の SHA-256 も含めて、第74判定の `web-legacy.out`・`web-prev72.out`・`web-web.out` と `cmp` で一致した（31件とも PASS）。
  - 第70R の旧 embed 5形（正規・非正規）、段落 `attrs: {}` の受理（W1〜W3）、不透明保持（W5・W6）は、それぞれ第74判定と同じ結果だった。
  - O1（引用に `attrs: {}`）は、無編集保存が200、実編集が 422（`保存すると項目 /slides/0/blocks/0/items/2/attrs が失われます。`）で、ファイルは全バイト一致のまま。Shota の判断待ちとして WORKLOG の要確認に残されている。

## 7. 回帰（検証項目6）

`target/checker75/regress75.sh` で 2026-12-08T09:17Z から 11:05Z にかけて実行した。全段の終了コードは0。

| 対象 | 成功 | 失敗 | 無視 | 備考 |
|---|---:|---:|---:|---|
| 製品 release（`RUST_TEST_THREADS=2 cargo test --release --workspace --no-fail-fast`） | 276 | 0 | 0 | measured・filtered out は0。`--list` も276件。第74判定の一覧との差は新規2件だけで、消えた試験はない |
| デスクトップ GUI 有効 | 6 | 0 | 0 | |
| デスクトップ GUI 無効（`--no-default-features`） | 6 | 0 | 0 | |
| サービス（`unittest discover`、出荷用 office-mcp・office-inspect） | 39 | 0 | 0 | `Ran 39 tests in 1529.677s OK`。skip なし |
| 共同編集 | 79 | 0 | 0 | |
| Chrome 互換（`node --test legacy-blocks.cjs`） | 3 | 0 | 0 | cancelled・skipped・todo は0 |
| 公開スキーマ（`node --test schema-unicode.test.cjs`） | 1 | 0 | 0 | 第75の新規分。cancelled・skipped・todo は0 |
| 合計 | 410 | 0 | 0 | 第74の407件から +3 |

- fmt：製品・デスクトップ・共同編集の3構成とも、終了0で出力0バイト。
- clippy（`--all-targets -- -D warnings`）：製品、デスクトップ GUI 有効・無効、共同編集の4構成とも、終了0で警告0件。
- HTTP スモーク（`smoke.py`）：終了0。

## 8. 差分の範囲（検証項目7）

`git diff --numstat b7bd1d0 1f9cb8a` の変更は9ファイル。

| ファイル | 追加／削除 | 内容 |
|---|---:|---|
| `docs/DECISIONS.md` | 1／0 | D-040 の補足 |
| `docs/FORMAT_SPEC.md` | 4／1 | 1.7 の版数、版更新の手順、`u` フラグ、空白含み名の差異 |
| `docs/schemas/office-file.json` | 1／0 | ルートの `$comment` だけ |
| `crates/office-core/tests/codec.rs` | 46／0 | 新規試験2件（既存試験の変更なし） |
| `crates/office-core/tests/schema-unicode.test.cjs` | 21／0 | 新規 Node 試験 |
| `tests/fixtures/unicode-17.0-letter-number.json` | 5／0 | 基準ハッシュと出典 |
| `.github/workflows/test.yml` | 2／0 | Node 試験の追加 |
| `docs/BATCH75_INSTRUCTIONS.md`、`WORKLOG.md` | 54／0、66／0 | 指示書と作業記録 |

`crates/*/src`、services、experiments、Cargo の各ファイル、ほかのスキーマには差分がない。検証の挙動を変える変更は含まれていない。これは5・6のバイト一致でも裏づけられる。

## 9. 留意（判定には影響しない）

1. **引用等の `attrs: {}`：** 第74判定の留意5を引き継ぐ。段落以外の既知ブロックの空属性は、実編集で 422 になる。Shota の判断待ち（WORKLOG の要確認に記載あり）。
2. **「空白」の範囲：** FORMAT_SPEC は「最初の空白で区切られる」とだけ書いている。実測では、半角空白に加えて TAB、U+3000、U+00A0（ノーブレークスペース）も区切りとして働いた。U+00A0 を区切りとみなすかは利用者の直感と分かれうるため、仕様で「Unicode の空白文字」と明示するかは監督側の判断になる。挙動の変更は求めない。
3. **スキーマ内の注記の並び：** 種別名パターンの近くにある既存の `$comment`（「Unicode property escapes を使えない検証器向けにリテラル範囲へ展開した」）だけを読むと、`u` フラグなしでも動くように受け取れる。実際には補助面の範囲があるため `u` が必須で、これはルートの新しい `$comment` に書かれている。矛盾ではないが、パターン側の注記にも `u` 必須と添えると誤読を防げる。
4. **Python `unicodedata` との差：** 判定に使った Python 3.14 の `unicodedata.unidata_version` は 16.0.0 だった。このため Python の標準機能で L/N を作ると、17.0 で追加された文字の分だけスキーマとずれる（第74判定の実測では4,657件。第74判定の留意2）。第75の常設試験は公式 17.0 表から作った固定ハッシュを使うため、この影響は受けない。
