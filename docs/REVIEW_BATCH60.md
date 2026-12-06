# 第60バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `6fac19ffa97a5329abe927c6a57c9e48929893db`（第60バッチ反映記録コミット）を判定した。この範囲には次のコミットが含まれる。

- 指示書 `7ac397f30e2d0745591c15d2ed70009f58aded6c`
- 実装 `fe712c3afd1b2793023347536587c0fec0c11c6e`
- 反映記録 `6fac19f`

起点は第59バッチ判定記録 `b49d4580f50273449a50e1b46422dc144256091a`。

本バッチは PDF基盤の部分移行（D-030）で、krilla を使う請求書PDF経路を `office-pdf` に新設した。判定は [第60バッチ指示書](BATCH60_INSTRUCTIONS.md) の受け入れ条件と、D-013の物差しに照らして行った。物差しは仕様適合、往復保持、テスト実在と全件成功、書式・警告ゼロ、D-010の綺麗さである。

結果の要約:

- **差分の範囲：** `b49d458..6fac19f` は指示書1件、実装24ファイル、WORKLOGの追記だけだった。`docs/DECISIONS.md` と未追跡の `CONSULT_*.md` への差分は0。旧経路（Cairo/Pango/Ghostscript）は削除されておらず、既定のままである。
- **請求書PDF：** 同じ `invoice.jsheet` から新経路で生成した通常版と保存版は、どちらもA4縦2ページだった。16の指定文字列（1ページ目11件、2ページ目5件）をすべて含み、ページ別に空白を正規化した全文は第59バッチの実測と2ページとも一致した。2回ずつ生成した結果は全バイト一致し、WORKLOGのサイズ・SHA-256とも一致した。経路を指定しない既定CLIの出力は、第59バッチの `current.pdf`（122,010 B）と全バイト一致した。
- **保存版：** PDF/A-2bの要素（XMP の part=2・conformance=B、`/FontFile3`、ToUnicode、`/GTS_PDFA1` の ICC）を1つずつ確認した。ICC は同梱の `sRGB-v4.icc` と全バイト一致した。veraPDF 1.30.4 では、単独保存版、自分の実stdio確定版、実装者の確定版の3件とも失敗0だった。
- **字体の無い環境：** bubblewrap の独立ルートで、字体ファイル0件のまま通常版・保存版を生成できた。`execve` は本体の1件だけで、子プロセス0件、字体パスへのアクセス0件だった。出力は上の2ファイルと全バイト一致した。出荷構成の office-pdf・office-mcp は、直接依存がOS系の4件だけで、描画系の動的依存は0件だった。
- **テストと書式：** 自分の複製で再実行した。製品は seccomp 有効・無効の両方式で226件すべて成功（起点220件から6件増、減少0）。監査プローブ23件、サービス回帰39件（両方式）、共同編集実験79件も全件成功した。fmt の差分0、Clippy の警告0。出荷構成（`--no-default-features`）の Clippy も警告0だった。
- **同梱資産：** 7ファイル（krilla の MIT・Apache・NOTICE、ICC とその CC0、Noto Sans JP とその OFL 1.1）が、上流の固定コミットの Git blob と一致した。依存の増分（office-pdf 135→164、office-mcp 175→204、Cargo.lock 199→247）も再計算で一致した。
- **push照合：** `ls-remote`・`origin/main`・ローカルHEADの三者が `6fac19f…` で一致した。

判定を変えない留意が5件ある（[指摘](#指摘留意判定を変えないもの)）。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker60/` に置いた。依頼は `target/checker60/INSTRUCTION.md` にある。
  - 複製は2つ作った。`repo/` は判定対象のHEAD `6fac19f` に固定した。`base/` は指示書コミット `7ac397f` で、依存の増分とテスト件数の比較に使った。
  - 自作スクリプトは `work/`、出力は `out/` に置いた。
- **一時領域と環境：**
  - 全コマンドで `work/env.sh` を読み込んだ。中身は次のとおり。
    - `CARGO_HOME=…/target/checker60/cargo`
    - `CLAUDE_CODE_TMPDIR=…/target/checker60/claude-tmp`
    - `TMPDIR=…/target/checker60/own-tmp`
    - PATHの先頭に `/tank/apps/tools/cargo/bin`
  - 起動前の確認は `temp-filesystems.txt` と `out/toolchain-check.txt` にある。3パスともzfsで、cargo 1.100.0・rustc 1.100.0・rustfmt 1.11.0・clippy 0.1.100である。
  - 依存は判定用のCargoホームに `cargo fetch --locked` で取得した（`out/fetch.log`）。ビルドとテストはすべて `--locked --offline` で行った。
- **実装者の `target/batch60/` の扱い：**
  - 証拠ファイルの読み取り、ハッシュ照合、サイズ照合だけに使った。
  - そのビルド成果物、Cargoホーム、tmpfs上の複写環境は使っていない。
  - サービス試験のPythonには、既設の `target/batch18/venv`（CPython 3.14.4、LangGraph 1.2.24）を読み取りで使った。veraPDF 1.30.4 のJARとJREは、検証器として読み取りで起動した。
- **判定作業自体の中断（開示）：**
  - 製品回帰の seccomp 有効方式の初回は、183件成功・失敗0の時点で止まった。ホストのメモリ逼迫で、Claude Code の実行環境がバックグラウンドのシェルを回収したためである。
  - 無効方式の初回は、168件成功・失敗0の時点で止まった。原因は systemd ユニットのカーネル OOM kill（最大1.6G）である。
  - どちらの中断も `out/runs/*-stopped.log` と `out/runs/timeline.jsonl` に残した。集計からは除き、最初からやり直した完走分だけを数えた。
  - 共同編集実験の初回は終了101だった。別ワークスペースの依存を判定用のCargoホームへ取得していなかった、判定側の準備漏れである。取得後に再実行した（`collab-nofetch.log`、`collab-fetch.log`）。

## 受け入れ条件ごとの確認

### 1. 差分の範囲

`git diff --name-status b49d458 6fac19f` の実測は25ファイルだった。

- 指示書 `docs/BATCH60_INSTRUCTIONS.md`。`b49d458..7ac397f` はこの1件だけ。
- 実装コミットの24ファイル。内訳は `Cargo.lock`、`README.md`、`WORKLOG.md`、office-mcp の5件（Cargo.toml、`workspace.rs`、`finalize.rs`、`reports.rs`、試験2件）、office-pdf の Cargo.toml・ソース5件・試験1件、`assets/` の8件である。
- `6fac19f` は `WORKLOG.md` の追記16行だけ。
- `docs/DECISIONS.md` と `CONSULT_*.md` への差分は0行。

範囲外の仕事（週報・表・スライドの移行、Package 内の画像、Tauri、旧依存の撤去）は含まれていない。旧経路のモジュール（`archive`・`content`・`layout`・`native`・`text`）は `legacy` 機能の裏に残っている。標準ビルドの既定は `legacy` のままである。

### 2. 新経路の請求書PDF（全文一致と決定的生成）

入力の `tests/fixtures/invoice.jsheet` は SHA-256 `9ab5073e…` で、依頼の値と一致した。自分の debug ビルドで、CLI を別プロセスとして2回ずつ実行した。

| 出力 | バイト | SHA-256 | 2回の比較 | 実装者の証拠との比較 |
|---|---:|---|---|---|
| 通常版（`--backend krilla`） | 11,638 | `20f9ec7b…` | `cmp` 一致 | 一致 |
| 保存版（`--backend krilla --archive`） | 17,602 | `fc9ea1fe…` | `cmp` 一致 | `evidence/archive.pdf`・`archive-repeat.pdf` と一致 |
| 既定（経路指定なし） | 122,010 | `ce0baab3…` | `cmp` 一致 | 第59バッチの `target/batch59/current.pdf` と全バイト一致 |

ページと本文は、自作パーサ `work/pdfcheck.py` で確認した。このパーサは第三者のPDFライブラリを使わず、Flateの展開とオブジェクトの走査を自分で行う。結果は `out/pdf-check.json` にある。

- **ページ：** 両版とも `/Type /Page` は2件で、MediaBox は `0 0 595.2756 841.8898`（A4縦）だった。
- **指定文字列：** 16件を照合した。1ページ目は `export.rs` の11件、2ページ目は5件である。文字列はリポジトリの `read_pdf.py` で抽出した。両版とも欠落は0だった。
- **全文：** ページ別に空白を正規化した全文は、第59バッチの `target/batch59/evidence/current.txt.json` と2ページとも一致した（`text_equals_batch59: [true, true]`）。
- **計算値：** 帳票の計算値（明細 360000、合計 378400）は、既存の `Evaluator::table_cell`・`layout_cell` が返した値をそのまま描いている。数量を変えると値が追従することは、新規試験 `archive_identity_and_changed_evaluator_results_follow_the_supplied_document` で確かめられている（4×120000=480000、合計498400）。

### 3. 通常版の公開メタデータ契約

Info 辞書を旧経路の出力と比べた。

- **旧経路：** `/Producer (cairo …)`、`/Title`、`/Subject (jsheet)`、`/Creator (office-pdf)`
- **新経路の通常版：** `/Title`（旧経路と同じUTF-16のバイト列）、`/Subject (jsheet)`、`/Creator (office-pdf)`

公開されるのは Title・Subject・Creator だけで、旧経路と同じ値になっている。Author・Keywords・日時は出ない。新経路では Producer が出ないが、これは描画系の自己申告なので契約の対象外と判断した。試験 `ordinary_metadata_exposes_only_public_input` は、原稿の非公開項目と更新日時を変えても同一バイトになることを検査している。

保存版の Subject には、`document_id`、`content_hash=sha256:9ab5073e…`（正規化した原稿のSHA-256で、固定入力の値と一致）、原稿の作成・更新日時が入る。CreationDate と ModDate は、原稿の更新日時 `D:20261127073000Z` に固定されている。

### 4. 保存版の PDF/A-2b 要素と veraPDF

`work/pdfcheck.py` で要素を1つずつ確認した。

| 要素 | 単独保存版 | 実stdio確定版（自分で再生成） |
|---|---|---|
| ヘッダ | `%PDF-1.7` | `%PDF-1.7` |
| Type0 字体 | `DMRYOQ+NotoSansJP-Regular-Identity-H` 1件（両ページから参照） | `GSTTRI+NotoSansJP-Regular-Identity-H` 1件 |
| 埋込字体 | `/FontFile3` `/CIDFontType0C`、展開後 8,743 B。`/FontFile`・`/FontFile2` は0件 | `/FontFile3` 18,176 B |
| ToUnicode | 1,362 B、`beginbf…` あり | 2,186 B、`beginbf…` あり |
| 出力インテント | `/GTS_PDFA1` 1件。DestOutputProfile は480 B・`/N 3` で、同梱 `sRGB-v4.icc` と全バイト一致 | 同左 |
| XMP | `pdfaid:part=2`、`pdfaid:conformance=B` | 同左 |

veraPDF 1.30.4 の PDF/A-2b 検査は `out/verapdf.xml` にある。3件とも `isCompliant="true"`、`compliant="3" nonCompliant="0" failedJobs="0"` だった。

- 単独保存版：144規則・1,746チェック合格、失敗0
- 自分の実stdio確定版（`work/stdio-kept/team/01M94X41….pdf`、27,803 B）：144規則・4,285チェック合格、失敗0
- 実装者の `evidence/finalized.pdf`（SHA-256 `0a17a08f…`。WORKLOGの公開ハッシュと一致）：144規則・4,285チェック合格、失敗0

チェック数（1,746、4,285）は WORKLOG の値と一致した。

実stdioの確定は、`finalize_stdio.py krilla_invoice` を `OFFICE_PDF_BACKEND=krilla` で単独実行して確かめた（終了0、`out/runs/timeline.jsonl`）。

- 固定入力の `invoice.jsheet` は業務検査で `validation_failed` となり、PDFは作られなかった。
- 検査を通る `forms/invoice-valid.jsheet` は、承認後に2ページで確定した。
- 週報の確定は `pdf_generation_failed` を返し、理由は「請求書専用」だった。確定PDFの件数は1のまま増えなかった。

新経路で扱えない入力を黙って旧経路へ落とさないこと（指示書の仕事3）は、コードで確認した。

- `Backend::render` は krilla を選ぶと `invoice::render` だけを呼ぶ。
- `invoice_book` は次の入力に明示エラーを返す。
  - JSHEET 以外
  - シート構成が明細表と帳票の各1枚でないもの
  - A4縦・既定余白以外の用紙
  - 字形の欠落
  - 描画幅や行数の超過
  - 構造化セル
  - 同梱版以外のICC
- 旧経路の build で `--archive` を単独で指定すると、明示エラーになる。
- `OFFICE_PDF_BACKEND` に不正な値を入れると、ワークスペースの初期化が失敗する。
- 試験 `unsupported_inputs_and_invalid_assets_fail_without_publishing_an_output` は、エラー時に既存の出力ファイル（`previous`）が上書きされないことまで検査している。

### 5. 字体の無い環境での生成と外部プロセス・動的依存

自分の複製から `cargo build --release --locked --offline --no-default-features -p office-pdf -p office-mcp` で出荷候補を作った（`out/release.log`、終了0）。ルートの準備から計測までは `work/fontless.py` で行い、結果は `out/fontless.json` にある。

- **ルート：** bubblewrap（`--unshare-all --clearenv`）で作った。中には次のものだけを置いた。
  - 請求書と実行ファイル
  - ldd で特定した共有ライブラリ
  - 観測用の strace・BusyBox
  - 空の `/etc/fonts`・`/usr/share/fonts`・`/usr/local/share/fonts`
- **字体ファイル：** ルート内の通常ファイルは13件で、字体ファイルは0件だった（`work/fontless/root-files.txt`）。
- **プロセス：** 通常版・保存版とも終了0だった。`strace -f -e trace=%process,%file` の `execve` は本体の1件だけで、PIDは1つ、clone・fork は0件、`font` を含むパスへのアクセスも0件だった。開いたファイルは、ローダー、libc 系、原稿、出力の一時ファイルだけである。
- **出力：** 通常版 `20f9ec7b…`、保存版 `fc9ea1fe…` で、上の表と全バイト一致した。
- **動的依存：** `readelf -d` の NEEDED は、office-pdf・office-mcp とも `libgcc_s.so.1`・`libm.so.6`・`libc.so.6`・`ld-linux-x86-64.so.2` の4件だった。描画系の依存（cairo・pango・glib・gobject・fontconfig・freetype・harfbuzz・pixman・png・gs）は0件である。実行ファイルの文字列にも `cairo`・`pango` は0件だった。

実装者の `target/batch60/evidence/fontless/` の原本（argv・trace・ldd・dynamic・root-files・result.json）も読み、同じ結論であることを確認した。

### 6. 同梱資産の許諾と依存の影響

**上流との照合。** `crates/office-pdf/assets/` の7ファイルを、上流の固定コミットのファイルと Git blob ハッシュで照合した（`out/upstream-blobs.txt`）。上流は krilla `3ffdf05…` と noto-cjk `523d033…` である。7件すべて一致した。

| 同梱ファイル | 上流 | バイト |
|---|---|---:|
| `krilla-NOTICE.md` | krilla `NOTICE.md` | 1,366 |
| `krilla-LICENSE-MIT.txt` | `LICENSE_MIT` | 1,071 |
| `krilla-LICENSE-APACHE.txt` | `LICENSE_APACHE` | 11,358 |
| `CC0-1.0.txt` | `crates/krilla/icc/LICENSE` | 6,552 |
| `sRGB-v4.icc` | `crates/krilla/icc/sRGB-v4.icc`（SHA-256 `c56e1685…`） | 480 |
| `NotoSansJP-Regular.otf` | `Sans/SubsetOTF/JP/NotoSansJP-Regular.otf`（SHA-256 `dff723ba…`） | 4,533,028 |
| `OFL-1.1.txt` | noto-cjk `LICENSE` | 4,301 |

**許諾の辿り方。** `assets/README.md` から、各資産の版・ハッシュ・許諾原本へリンクがある。`README.md` の「請求書の krilla 出力」節からも辿れる。WORKLOG にもパスと版が記録されている。

**資産の渡し方。** 資産は実行時にシステムを探しに行かない。`InvoiceAssets` に字体と ICC のバイト列として渡す設計で、`bundled()` は `include_bytes!` を使う。

**依存の影響。** `base/`（`7ac397f`）と `repo/`（`6fac19f`）で、`cargo tree -e normal,build` の結果を名前と版で一意化して数え直した。

- office-pdf：135→164（+29、削除0）
- office-mcp：175→204（+29、削除0）
- Cargo.lock：199→247 パッケージ

いずれも WORKLOG と一致した。追加29件の許諾（`cargo metadata`）は、MIT・Apache-2.0・Zlib・BSD-2/3-Clause・0BSD・Unicode-3.0 のいずれかで、コピーレフトは無い。krilla は `=0.8.2` に固定され、Cargo.lock のチェックサムは `27da5931…` で WORKLOG と一致した。`lopdf 0.36` は開発依存だけである。

### 7. テストの実在と全件成功、書式・警告

自分の複製で直列に再実行した。開始・終了・負荷・終了コードは `out/runs/timeline.jsonl` にある。

| 対象 | コマンド | 結果 |
|---|---|---|
| fmt | `cargo fmt --all --check` | 終了0、出力0バイト |
| Clippy（全体） | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 終了0、warning・error 0行 |
| Clippy（出荷構成、追加確認） | `… --no-default-features -p office-pdf -p office-mcp --all-targets -- -D warnings` | 終了0、warning・error 0行 |
| 製品（seccomp 有効） | `strace -f --seccomp-bpf -e trace=connect,bind cargo test --locked --offline --workspace` | 終了0。19スイートで226件成功、失敗・無視0（3,821秒） |
| 製品（seccomp 無効） | 同上、`--seccomp-bpf` なし | 終了0。226件成功、失敗・無視0（2,896秒） |
| 監査プローブ | `cargo test -p office-mcp --test stdio plugin_row_audit_`（seccomp 有効） | 終了0、23件成功 |
| サービス回帰（有効） | `python -m unittest discover -v -s tests` を strace 下で実行 | 終了0、`Ran 39 tests` `OK`（1,380秒） |
| サービス回帰（無効） | 同上 | 終了0、`Ran 39 tests` `OK`（1,249秒） |
| 共同編集実験 | `cargo test --manifest-path experiments/collab-proto/Cargo.toml` | 終了0、10スイートで79件成功 |

**テストの件数と実在。** 起点 `7ac397f` と HEAD の `#[test]` を数えると、220件から226件になった。関数名の差分は追加6件だけで、削除は0件である。

- `both_invoice_outputs_reproduce_the_two_reference_pages_byte_for_byte_on_repeat`
- `ordinary_metadata_exposes_only_public_input`
- `archive_embeds_the_selected_profile_fonts_cmaps_and_pdfa_xmp`
- `archive_identity_and_changed_evaluator_results_follow_the_supplied_document`
- `unsupported_inputs_and_invalid_assets_fail_without_publishing_an_output`
- `krilla_finalizes_approved_invoices_and_reports_unsupported_documents`

これらは指示書が求める新規試験（全文一致、決定的生成、保存版の各埋込要素、不正入力時の明示エラー）に対応している。旧経路の `export` 試験は `required-features = ["legacy"]` になったが、標準ビルドでは従来どおり実行され、成功した。

**通信。** 製品・監査プローブのトレースで、名前付きの connect・bind は0回だった。サービスの通信先は `127.0.0.1`・`::1` と、存在しない nscd ソケットだけだった。

**実装者のサービス試行の中断。** 実装者のサービス試行の中断（plain-1 の SIGHUP、plain-2 の到達待ちタイムアウト10件、bpf-1 の SIGHUP、bpf-2 の OOM kill）は、WORKLOG の試行表と `target/batch60/evidence/*-interruption.json` に開示されていた。どれも集計から除かれている。判定では自分の再実行結果を優先した。上表のとおり、両方式とも39件すべて成功し、到達待ちタイムアウトは再現しなかった。

### 8. push照合（判定開始時、2026-12-06T09:47:47Z）

- `git fetch origin` の後、`git ls-remote origin refs/heads/main`、`origin/main`、ローカルHEADの3つが、いずれも `6fac19ffa97a5329abe927c6a57c9e48929893db` だった。
- `git status --porcelain` は次の3行だけで、追跡ファイルの差分は0だった。この3件は着手前からある無関係なファイルで、判定では内容を読まず扱ってもいない。
  - `?? CONSULT_2026-12-05.md`
  - `?? CONSULT_ADVICE_CLAUDE_2026-12-05.md`
  - `?? CONSULT_ADVICE_CODEX_2026-12-05.md`
- 実装者の `target/batch60/push-verification.json`（05:16:34Z）と `implementation-push.json`（05:16:27Z）にも、それぞれ `6fac19f…`・`fe712c3…` での三者一致と未追跡3件が記録されている。
- WORKLOG の式 `git rev-list --first-parent --reverse fe712c3..main | head -n 1` は、実測で `6fac19f…` を返した。

## 指摘（留意、判定を変えないもの）

1. **請求書かどうかの判定が緩い。** `invoice_book` は、帳票シートの名前が `請求書` であるか、名前付き範囲に `登録番号`・`請求合計` のどちらかがあれば、請求書として受け付ける。明細表と帳票が各1枚という構造の検査は別にあるので、今回のサンプルと試験に問題は無い。ただし、請求書でない2シートの帳票に `請求書` という名前を付けると新経路を通る。第61バッチ以降で対象を広げるときは、`invoice-jp` の業務検査の結果やテンプレート識別子に基づく判定へ寄せるのが望ましい。
2. **出荷候補のバイナリは環境ごとにハッシュが異なる。** 自分のリリースビルドの office-pdf は 17,178,296 B・`931848ea…` で、実装者の 17,157,312 B・`ad1cd0f8…` と一致しない。ビルドパスなどの埋め込みの差と見られ、生成したPDFはどちらも全バイト一致している。出荷物の再現性は本バッチの受け入れ条件ではない。ただし、署名付き配布（第62バッチ以降）の前には、`--remap-path-prefix` などで再現可能ビルドにするかどうかを決めておく必要がある。
3. **通常版の Producer。** 旧経路は `/Producer (cairo …)` を出すが、新経路の通常版は Producer を出さない。公開メタデータ契約（Title・Subject・Creator）は維持されている。ただし Producer の有無に依存する利用者が外部にいる場合は、差として案内が必要になる。
4. **実装者のサービス試験の実行環境。** 後半の試行は、一時DBと venv の複写を `/tmp`・`/dev/shm` の tmpfs に置いて行われた。前半の試行（plain-1、plain-2、bpf-1）では、中断とタイムアウトが続いた。判定側の再実行（既設 venv、`own-tmp`）は両方式とも全件成功したので結論は変わらない。ただし、高負荷時のサービス試験の安定性は第58バッチから続く課題なので、引き続き監視が必要である。
5. **判定側の手順の逸脱（開示）。** 判定開始直後の1回のコマンドで、依頼の3パス以外の一時領域に触れた。`df -h /tmp` で空き容量を表示し、`target/checker60/tmp` という空のディレクトリを作った（直後に削除した）。読み書きした内容は無く、判定結果への影響は無い。

## 判定側の成果物（Git管理外）

- `target/checker60/out/`
  - `pdf-check.json`・`pdf-check-finalized.json`（自作パーサの構造照合）
  - `verapdf.xml`（veraPDF 3件）
  - `fontless.json`（字体の無いルートでの生成、トレース集計、NEEDED）
  - `upstream-blobs.txt`（同梱資産と上流の Git blob の照合）
  - `base-*.deps`・`repo-*.deps`（依存の増分）
  - `release.log`・`build.log`・`fetch.log`
  - `runs/`（fmt・Clippy・製品・プローブ・サービス・共同編集のログとトレース、`timeline.jsonl`、中断した試行の `*-stopped.*`）
- `target/checker60/work/`
  - `pdfcheck.py`・`fontless.py`・`run_checks.py`・`stdio_keep.py`
  - 生成したPDF（`gen/`・`fontless/`・`stdio-kept/`）
