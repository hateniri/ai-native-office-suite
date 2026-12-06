# 第63バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の HEAD `deaad498c200afe7f5a3985d66642643e111cb4e`（第63バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 指示書 `abc810dda629e3a48dfed37c4f3df42d28650b32`
- 実装 `79e69117248a5b876533bafbcfff51116a026e43`（Replace the legacy PDF backend with searchable krilla output for all formats）
- 反映記録 `deaad49`

起点は第62バッチ判定記録 `cd7b7327a7d6336f514f5d2e73e726b436ff352d`。作業クローン `target/batch63/main` の HEAD、`origin/main`、`git ls-remote` の値はどれもこのハッシュで、作業ツリーに追跡差分は無い（未追跡は `CONSULT_*.md` 3件だけ）。

本バッチは D-030 の順序の締めで、旧 PDF 経路（Cairo／Pango／Ghostscript）を撤去し、krilla 経路に一本化した。判定は [第63バッチ指示書](BATCH63_INSTRUCTIONS.md) の受け入れ条件と、D-013 の物差し（仕様適合、往復保持、テストの実在と全件成功、書式・警告ゼロ、D-010 の綺麗さ）に照らして行った。実装者の作業ツリーと `target/batch63/` の自己申告は根拠にせず、照合の相手として読むだけにとどめた。

結果の要約:

- **旧経路の撤去：**
  - `legacy`・`legacy-pdf` 機能、旧モジュール5件と `ghostscript.py` は、ソースとマニフェストから消えている。
  - 製品の各クレートに、Cairo・Pango・Ghostscript・fontconfig・外部コマンドの呼び出しは無い。
  - release 版の office-pdf・office-mcp・office-inspect がリンクするのは libc・libm・libgcc_s だけだった。起点の office-pdf・office-mcp は、Cairo・Pango・GLib・libgs など9件をリンクしていた。
  - strace で見ると、CLI と MCP のどちらも自分以外を実行せず、システムの字体や ICC を開かず、外部への接続も無かった。
- **全形式が新経路で出る：** 3形式・7原稿が、既定の経路で通常版と保存版（PDF/A-2b）の両方とも出力できた。既定の出力は `--backend krilla` を明示した出力と全バイト一致した。
- **移行前後の照合：**
  - 起点 cd7b732 と HEAD を自分でビルドし、WORKLOG の手順で7原稿を作って両方の CLI に通した。ページ数・Title・Subject・Creator は7原稿すべて一致した。
  - 抽出本文は、そのまま一致が3原稿（週報・Package・CJK）、空白の正規化で一致が3原稿（明細単独・請求書・有効な請求書）だった。提案スライドは空白を除けば一致するが、ページ番号が `1 / 2` から `1/2` に変わっている。
  - 原稿・旧 PDF・新 PDF の21ファイルは、実装者の測定物とすべて全バイト一致した。
- **PDF/A-2b：** 14本すべてが適合した（veraPDF 1.30.4、失敗ルール0・失敗チェック0、成功チェック30,828）。内訳は単独保存版7、旧 MCP の確定値で新レンダラーを再生したもの3、新 MCP の実ワークフローの確定版3、L1 証跡1。対照として、通常版（旧・新）は不適合と判定された。
- **署名済み正本の再公開：**
  - 旧 MCP で確定し、L1 サインまで完了させた。その SQLite を新 MCP で開き、公開コピーを消してから同じキーで再送した。
  - 元の 252,693 B が全バイト同一で戻り、SHA-256 も一致した。中身は旧生成器（Ghostscript）のバイト列のままである。
  - 署名状態は completed のまま変わらず、`signing_verify` も前後とも valid だった。
- **テスト：**
  - 製品の release 全件は **243件**成功、失敗0・無視0。第62バッチの239件は名前ごとすべて残り、4件が追加された。
  - デスクトップは6件（GUI 有り・無しの両構成）、共同編集実験は79件、サービス回帰は39件、HTTP スモークは3形式で、すべて成功した。
  - fmt の差分は0、Clippy の警告は0（製品、デスクトップ両構成、共同編集の各全ターゲット）。
  - 件数は、いずれも実装者の申告と一致した。

判定を変えない留意を末尾に7件挙げる。特に、旧来の `OFFICE_PDFA_SRGB_ICC` の設定が確定のときになって初めて失敗する点（留意1）と、配布サイズ（留意2）は、監督側で扱いを決めることを勧める。

## 判定の方法

- **クローンと Cargo：** GitHub の main を `target/checker63/repo` に新規クローンした（HEAD `deaad49…`、2026-12-06T20:47Z の ls-remote と一致）。`CARGO_HOME`・一時領域は `target/checker63/` の下に新しく作った。依存は `cargo fetch --locked` で取得し、以後の Cargo 操作はすべて `--locked --offline`。ツールチェーンは rustc / cargo 1.100.0。
- **起点のビルド：** 起点は `git archive cd7b732… | tar -x` で `target/checker63/old` に展開し、release でビルドした（office-pdf・office-mcp・office-inspect）。旧経路に必要な Cairo・Pango・libgs・Noto CJK・Ghostscript の sRGB ICC は、この機のシステムにある。
- **Poppler：** システムに `pdftotext` が無いので、`apt-get install -s --no-install-recommends poppler-utils` で不足3パッケージを特定した。`apt-get download` で取得し、`target/checker63/tools/root` に展開した（Poppler 26.01.0）。製品の試験（`read_pdf.py`）もこれを使った。
- **veraPDF：** 第59バッチで導入済みの veraPDF 1.30.4（`target/batch59/verapdf`、`cli-1.30.4.jar` の SHA-256 `61f833f6…`）を使った。検証器が正しく判定できることは、対照で確かめた。非 PDF/A の通常版2本（旧 Cairo 版と新 krilla 版）は不適合、旧 Ghostscript の確定版は適合と出た。
- **デスクトップ：** 第62バッチの留意2と同じ理由（元のプロジェクトの中に入れ子でクローンしたため）で、同じハッシュの2つ目のクローン（Git 管理外の一時領域）でビルドした。WebKitGTK は、第62バッチの判定で自分が展開したもの（`target/checker62/native`）を使った。
- **自作の測定スクリプト**（`target/checker63/work/`）：
  - `compare.py`：7原稿の新旧照合
  - `mcp_check.py`：新旧 MCP の実 stdio による確定、L1 証跡、更新時の再公開
  - `replay/`：旧 MCP の承認値を HEAD の `render_archive` に渡す小さなクレート
  - `mcp_trace.py`・`mcp-strace-wrapper.sh`：MCP の strace
  - `icc_check.py`：旧来の ICC 設定の挙動
- **負荷：** load average は8〜25の間だった。製品の release 全件実行は、起点のビルド・照合・デスクトップと時間が重なった。

## 受け入れ条件ごとの確認

### 1. 差分の範囲

`git diff --stat cd7b732 deaad49` の実測は30ファイル、1,387行追加・1,159行削除。

- 削除・置換されたもの：`archive.rs`・`native.rs`・`text.rs`・`ghostscript.py` は削除。`content.rs`→`document.rs`、`layout.rs`→`flow.rs` は改名と改修。
- 新規：`renderer.rs`・`typography.rs`、同梱字体4件（83,626,464 B）。
- 改修：`invoice.rs`、office-pdf・office-mcp の `Cargo.toml`、`workspace.rs`、試験4件（`export.rs`・`invoice.rs`・`read_pdf.py`・`finalize_stdio.py`）と `stdio.rs`。
- 共同編集の `room/mod.rs`：Clippy の `large_enum_variant` に対応して `Box` に収めただけ。
- その他：CI、`Cargo.lock`（`unicode-linebreak` 0.1.5 の追加だけ）、README、WORKLOG、指示書。
- `docs/DECISIONS.md`、`services/`、`CONSULT_*.md` への差分は0。

範囲外とされた仕事（縦書きの本実装、署名 L2・L3、再現可能ビルドの決定、新しいレイアウト機能）は入っていない。

### 2. 旧経路と外部依存が標準ビルドに無いこと

| 確認 | 結果 |
|---|---|
| マニフェスト | office-pdf の `[features]`（`default = ["legacy"]`）と、`export` 試験の `required-features` が削除されている。office-mcp の `legacy-pdf` 機能も削除され、office-pdf を既定機能のまま使う |
| ソースの検索 | 製品5クレートの `src` に `cairo`・`pango`・`ghostscript`・`libgs`・`fontconfig`・`fc-match`・`/usr/share` は0件。`Command::new` は既存の `actor.rs` の `whoami` 1件だけ。字体と ICC は `include_bytes!` で同梱 |
| 依存木 | `cargo tree -e normal -p office-pdf -p office-mcp` に Cairo・Pango・GLib・freetype・harfbuzz・Ghostscript 系は無い。lopdf は通常依存に現れない（office-pdf の dev-dependency だけ。WORKLOG に理由あり） |
| `ldd`（release） | office-pdf・office-mcp・office-inspect とも libc・libm・libgcc_s だけ。起点の office-pdf・office-mcp は、Cairo・Pango・GLib・libgs など9件 |
| CLI の strace | `env -i` で `PATH`・`FONTCONFIG_FILE`・`FONTCONFIG_PATH`・`XDG_DATA_DIRS` を存在しない場所に向け、7原稿×通常版・保存版の14回を実行した。execve は CLI 自身の14回だけ。開いたのはローダーのキャッシュ、libc・libm・libgcc_s、`/proc/self/maps`、入力、出力用の一時ファイルだけで、字体・ICC・connect は0件。出力は通常環境の出力と全バイト一致 |
| MCP の strace | `--workspace` を渡した office-mcp を strace 経由で起動し、確定1件と、L1 サインまでの複合フロー（`composite_stdio.happy`）を通した。6プロセスの execve は office-mcp 自身だけで、字体・ICC・`/usr/share` の open と connect はどれも0件 |
| 旧経路の指定 | CLI の `--backend legacy` は「legacy PDF 経路は廃止されました。krilla を指定してください。」で終了2になり、既にあった出力ファイル（`previous`）は保たれた。MCP の `OFFICE_PDF_BACKEND=legacy` は同じ文言で終了1になり、ワークスペースには何も作られなかった。未知の値も終了1 |

同梱字体5件（請求書用の Noto Sans JP と、ゴシック・明朝の標準・太字）の SHA-256 は `assets/README.md` と一致した。git blob のハッシュとサイズも、notofonts/noto-cjk の指定コミット（Sans `523d033`、Serif `9b0f143`）にある同名ファイルと一致した（GitHub API で照合）。許諾本文（OFL 1.1、CC0、krilla の MIT/Apache と NOTICE）も同梱されている。

### 3. 移行前後の出力照合（7原稿）

原稿は WORKLOG の再測定手順どおりに作った（fixture 5件、`table.jsheet`、`cjk.jmd`）。7件とも、実装者の `target/batch63/inputs/` と全バイト一致した。抽出は Poppler 26.01.0 の `pdftotext -layout -enc UTF-8` をページごとに区切ったもの。

| 原稿 | ページ（旧→新） | バイト数（旧→新） | Title・Subject・Creator | 抽出本文 |
|---|---|---|---|---|
| weekly-report.jmd | 1→1 | 248,936→33,786 | 一致 | そのまま一致 |
| table.jsheet | 1→1 | 118,575→12,088 | 一致 | 空白の正規化で一致 |
| invoice.jsheet | 2→2 | 122,010→11,638 | 一致 | 空白の正規化で一致 |
| invoice-valid.jsheet | 2→2 | 136,704→21,661 | 一致 | 空白の正規化で一致 |
| proposal.jslide | 2→2 | 119,952→10,384 | 一致 | 空白を除けば一致（ページ番号 `1 / 2`→`1/2`、`2 / 2`→`2/2`） |
| image.jmd | 1→1 | 106,444→6,023 | 一致 | そのまま一致 |
| cjk.jmd | 1→1 | 171,444→11,702 | 一致 | そのまま一致 |

- Producer は、旧の `cairo 1.18.4 (https://cairographics.org)` から、新では省略に変わった。PDF の版は 1.4 から 1.7 になった。MediaBox は、pdfinfo の表示精度（小数2桁）で差0だった。
- 旧14本・新14本の PDF（通常版7と保存版7）は、実装者の `before/`・`after/` にある同名ファイルとすべて全バイト一致した。別の場所でビルドしても出力が同じになる（決定性）。
- 既定の出力と `--backend krilla` を明示した出力は、通常版・保存版とも7原稿すべてで全バイト一致した。
- 起点で明示した krilla の請求書2原稿（通常版と保存版）は、新しい既定の出力と全バイト一致した。
- 保存版7本の Subject は `document_id=… content_hash=sha256:<正規化主ファイル> source_created_at=… source_updated_at=…`、Producer は省略で、本文は通常版と一致した。

**確定版（同じ確定情報での再生）**：旧 MCP の実ワークフローで得た承認値（版・原稿ハッシュ・確定 ID・確定日時）を、HEAD の `render_archive` に渡した。

| 原稿 | ページ（旧→新） | バイト数（旧→新） | Title・Subject（7項目の全文）・Creator | 抽出本文 |
|---|---|---|---|---|
| weekly-report.jmd | 1→1 | 252,693→39,544 | 一致 | そのまま一致 |
| invoice-valid.jsheet | 2→2 | 140,851→27,803 | 一致 | 空白の正規化で一致 |
| proposal.jslide | 2→2 | 123,997→16,168 | 一致 | 空白を除けば一致 |

- Producer は、旧の `GPL Ghostscript 10.06.0` から省略に変わった。
- CreationDate は、旧では変換した時刻（確定日時の1〜3秒後）、新では確定日時を秒で切り捨てた値になった（例：確定 21:00:36.350Z → 21:00:36Z）。
- 新 MCP の実ワークフローでの確定版は、3原稿とも上表の新側と同じバイト数（39,544・27,803・16,168）だった。公開 PDF の SHA-256、応答の `pdf_hash`、SQLite の正本は一致した。
- L1 証跡 PDF（新 33,981 B・旧 142,123 B）は、どちらも1ページで、Title「L1 簡易サインの証跡レポート」、Author `service:workflow`、Creator `office-pdf`。新は Producer を省略している。本文は検索できる。

**見た目の差について：** ラスター化した画像での比較（WORKLOG の濃度差の面積比）は、判定側では再測していない（未確認）。受け入れ条件はページ数・メタデータ・テキストの照合で、これは上記のとおり満たしている。見た目の差は WORKLOG に記録されている（範囲外の扱いに沿った申し送り）。

### 4. PDF/A-2b（14本）

`verapdf --format xml --flavour 2b` の結果：

| 区分 | 本数 | 適合 | 失敗ルール・失敗チェック | 成功チェック |
|---|---:|---:|---|---:|
| 単独保存版（7原稿） | 7 | 7 | 0・0 | 12,999 |
| 旧 MCP の確定値で再生 | 3 | 3 | 0・0 | 7,715 |
| 新 MCP の確定版 | 3 | 3 | 0・0 | 7,715 |
| 新 MCP の L1 証跡 | 1 | 1 | 0・0 | 2,399 |
| 合計 | 14 | 14 | 0・0 | 30,828 |

WORKLOG の30,830との差2は、L1 証跡1本だけの差（実装者は2,401、判定側は2,399）。他の13本はファイルごとの成功チェック数が実装者の `veraPDF.xml` と一致した。証跡レポートの本文には実行ごとに変わる ID と時刻が入るので、字形の数が変わる。

### 5. 署名済み正本の再公開（更新時の引き継ぎ）

`mcp_check.py` の upgrade 節で確かめた。

1. 旧 MCP（起点の release）で週報を確定した（252,693 B、`sha256:54b416ac…`）。
2. 同じキーで L1 サインを依頼・確認・合意し、completed にした。
3. クライアントを止め、同じ作業ディレクトリと SQLite を新 MCP で開いた。
4. 公開コピーを削除し、旧承認を同じ冪等キーで再送した。

結果：

- 応答は元の応答と同一だった。
- 公開コピーが元と全バイト同一で戻った（`sha256:54b416ac…`）。中身は旧生成器（Ghostscript）のバイト列のままで、作り直していない。
- 署名状態は、前後とも completed で同一。`signing_verify.valid` も前後とも true。
- 同じワークスペースで新たに確定した別の文書は、新経路（PDF 1.7、Ghostscript 無し）で出力された。

ハッシュの値そのものは WORKLOG の `e56b89f1…` と異なるが、これは確定 ID と時刻が実行ごとに変わるためである。主張の中身（再公開の前後で全バイトとハッシュが同一であること）は再現した。

### 6. テストの実在と全件成功、書式・警告

| 対象 | コマンド | 結果 |
|---|---|---|
| 製品 fmt | `cargo fmt --all --check` | 出力0バイト |
| 製品 Clippy | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 警告0 |
| 製品 全件 | `CARGO_BUILD_JOBS=6 RUST_TEST_THREADS=2 cargo test --release --locked --offline --workspace --no-fail-fast` | **243件成功**・失敗0・無視0（20:47:57Z〜。stdio 118件は1,280.8秒）。内訳：office-core 87、office-inspect 2、office-mcp 121（単体3・stdio 118）、office-pdf 20（export 15・invoice 5）、office-web 13 |
| 試験名 | `cargo test --release --workspace -- --list` | 第62バッチ判定時の239件はすべて同名で残っている（削除・改名0）。追加は4件：`retired_pdf_backend_is_rejected_before_serving_the_workspace`、`full_cjk_glyphs_survive_in_prose_and_invoice_cells`、`japanese_line_breaks_respect_brackets_across_formatting_boundaries`、`standalone_archives_keep_searchable_pages_and_source_identity_without_an_approval` |
| デスクトップ | fmt、`cargo test`（既定・`--no-default-features`）、`cargo clippy --all-targets -- -D warnings`（両構成） | fmt 0バイト、6件・6件成功、警告0・0 |
| 共同編集実験 | fmt、`cargo clippy --all-targets -- -D warnings`、`cargo test` | fmt 0バイト、警告0、**79件成功**、失敗0・無視0 |
| HTTP 版 | `python3 -B crates/office-web/tests/smoke.py` | 3形式とも、編集の前後とも無編集の保存で全バイト一致。編集後のハッシュは第62バッチと同じ3値 |
| サービス | `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests`（既設 venv、`OFFICE_MCP_BIN`・`OFFICE_INSPECT_BIN` に判定側の release を指定） | `Ran 39 tests in 1525.755s` `OK`（21:22:07Z〜21:48:58Z）。失敗・エラー・スキップ0 |

試験の内容も確かめた。既存の試験は弱められていない。

- **export.rs：** 旧 `legacy` 経路の前提（PDF 1.4、Cairo の Info 辞書）は、lopdf による Info 辞書の Title・Subject・Creator の照合と、Producer などが無いことの確認に置き換わった。
- **invoice.rs：** 旧経路の指定が拒否されることと、それまでの出力が保たれることを確認するようになった。同梱字体に無い字形（🧪）を含む請求書が、黙って化けずに失敗することも確認する。
- **finalize_stdio.py：**
  - 描画中の外部編集・期限切れの試験は、Ghostscript の差し替えラッパーを使う方式から、設定した ICC を FIFO で読む地点で同期する方式に変わった。確定後に原稿と期限を再確認する意味論は引き続き実際のワークフローで検査している。
  - 「請求書以外は未対応」という負例は、krilla で週報を確定できることと、出せない字形があると確定が失敗することの確認に入れ替わった。

### 7. 第62バッチの留意1への手当て

- README に「デスクトップで文書・表・スライドを編集する」の節が加わった。中身は役割、ワークスペースから外している理由、前提パッケージ、GUI 有り・無しの試験コマンドである。
- 節のリンク先 `WORKLOG.md#再現手順` は、WORKLOG 内で唯一の同名見出し（第62バッチ）を指している。
- 指示書は構造を変えないこととしており、ワークスペースから外す構成はそのまま維持されている。

### 8. push照合と作業ツリー

- 判定開始時（2026-12-06T20:47Z）と判定確定前の両方で、`git ls-remote origin refs/heads/main` は `deaad498c200afe7f5a3985d66642643e111cb4e` だった。作業クローン `target/batch63/main` の HEAD・`origin/main` も同じ値。
- 作業ツリー（`core.worktree` で元のディレクトリを共有）の追跡差分は0で、未追跡は `CONSULT_*.md` の3件だけ（この判定記録を置く前の状態）。
- 依頼どおり、この判定記録のコミットと push は行っていない。

## 指摘（留意、判定を変えないもの）

1. **旧来の `OFFICE_PDFA_SRGB_ICC` の設定が、確定のときになって初めて失敗する。**
   - 起点の README は、この変数にシステムの ICC（既定 `/usr/share/color/icc/ghostscript/srgb.icc`）を指定するよう案内していた。新しい版は、同梱の480バイトと同じバイト列しか受け付けない。
   - 再現手順：その設定のまま新 MCP を起動すると、起動とワークフローの開始は通る。人間が承認した後の確定で `pdf_generation_failed`（retryable、「保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。」）になる（`target/checker63/work/icc_check.py`）。
   - PDF も正本も作られず、設定を直して再送すれば回復できる（`converter_retry` 試験）。黙って化けることは無い。
   - ただ、`OFFICE_PDF_BACKEND=legacy` は起動時に拒否されるのに、こちらは承認の後まで気づけない。その結果、この変数は実質的に「同梱と同じファイルを指す」ことと、試験で同期を取る地点としてしか使われていない。
   - 起動時に検査するか、変数を廃止して試験側は別の方法で同期を取ることを勧める。
2. **配布サイズとリポジトリの肥大。**
   - 同梱字体4件（83.6 MB）が Git 履歴に入った。release 版は office-pdf 101,557,752 B、office-mcp 110,139,440 B（判定側の実測）。
   - 請求書用の Noto Sans JP（4.5 MB）と、ゴシック標準の CJK 版（16.5 MB）を両方持っている。
   - Tauri への同梱（D-025、D-026）や配布の容量、クローンの時間に効く。
   - サブセット化や共有をするかどうかと、Git LFS などの置き方を、署名・配布の前に監督側で決めることを勧める。
3. **見た目の差の申し送り。**
   - スライドのページ番号が `1 / 2` から `1/2` に変わった（抽出本文で確認）。
   - 請求書は、第60バッチの krilla のレイアウト（罫線・余白・列配置）に置き換わった。
   - どちらも WORKLOG に記録されているが、指示書の「見た目が変わる場合は監督側へ申し送る」に沿って、監督側で受け入れるかを明示的に判断するとよい。
   - 画像による差分の比率は判定側では再測していない。
4. **MCP の起動時エラーの表示。** 旧経路を指定したときの出力が `Error: Custom { kind: InvalidInput, error: "legacy PDF 経路は廃止されました。…" }` という Rust のデバッグ表示になっている。文言自体は明確だが、運用者向けには本文だけを出す方が親切である（既存の起動エラーと共通の書き方）。
5. **Producer の扱い。** 新しい出力は通常版・保存版・確定版とも Producer を省略する。第60バッチの留意3の扱いは、測った結果が WORKLOG に記録された。公開メタデータの契約（Title・Subject・Creator）は維持されている。
6. **試験と CI が Poppler に依存するようになった。** office-pdf の試験は `pdftotext` が無いと失敗する。CI は `poppler-utils` を導入するが、手元で試験するには、README の該当節を読んで Poppler を用意する必要がある。CONTRIBUTING の提出前確認にも書き足すとよい。
7. **判定側の段取り（開示）。**
   - 製品の試験名は、最初 `--list` の完了前に照合して9件しか無いように見えた。完了後に照合し直し、上の結果（243件）を得た。
   - veraPDF は第59バッチで導入済みのものを、対照を付けて使った。
   - デスクトップは同じハッシュの別クローンでビルドした。
   - サービス回帰は、HTTP スモークと並行して実行した。

## 判定側の成果物（Git管理外）

- `target/checker63/out/logs/`
  - 製品：`product-*.log`
  - 共同編集：`collab*.log`
  - デスクトップ：`desktop-*.log`
  - サービス：`service.log`
  - HTTP 版：`web-smoke.log`
  - 起点のビルド：`old-build.log`
  - その他：`replay-build.log`・`apt-poppler.log`・`mcp-check.log`、開始・終了時刻と終了コード
- `target/checker63/out/`
  - 新旧照合：`compare/`（`result.json` と全 PDF）
  - MCP：`mcp/`（新旧の確定版・証跡・更新時の再公開、`result.json`）
  - 再生：`replay/`
  - PDF/A：`pdfa/`（veraPDF の XML、対象と対照）
  - strace：`strace/`・`strace-mcp/`
  - 旧経路の指定：`legacy/`
  - 試験名：`repo-tests.txt`
- `target/checker63/work/`：判定用スクリプト一式
- `target/checker63/tools/`：Poppler の deb、その SHA-256、展開先
