# 第62バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

判定対象は main の HEAD `e94c7087b9c602c161d3c2ec93bcc6f929d8d3c7`（第62バッチの反映記録コミット）。この範囲には次のコミットが含まれる。

- 指示書 `cda397c49f20f47fda9b15e1cc0c1b6008c657f5`
- 実装 `4137d6e088def03656b4a904d1b9c43e0218ca83`（Add the Tauri desktop shell for the shared office editor）
- 反映記録 `e94c7087b9c602c161d3c2ec93bcc6f929d8d3c7`（`WORKLOG.md` の8行追記だけ）

起点は第61バッチ判定記録 `e1b8e19e85e0a663d01b84235ab09c0cbde36403`。

本バッチは D-030 の3番目の段階で、Tauri 2 の最小の殻を加えた。判定は [第62バッチ指示書](BATCH62_INSTRUCTIONS.md) の受け入れ条件に照らして行った。あわせて D-013 の物差し（仕様適合、往復保持と未知要素の保持、テストの実在と全件成功、書式・警告ゼロ、D-010 の綺麗さ）と D-029 の UI 品質ゲートを適用した。

結果の要約:

- **構造：** `crates/office-desktop` は UI 資産を持たない。`tauri.conf.json` の `frontendDist` が `../office-web/ui` を直接取り込む。ソース・設定・ロックファイルのどこにも HTTP サーバーや TCP の待受が無い。読み書きは Tauri コマンド3つ（`open_document`・`current_document`・`save_document`）から `office_web::Editor` を直接呼ぶ。実ビルドした実行ファイルを仮想ディスプレイ上で起動して確かめた。プロセス木（起動に使った bubblewrap、本体、WebKit の補助プロセス2つの計4プロセス）が待ち受ける TCP・UDP ソケットは、IPv4・IPv6 とも0件だった。
- **コマンド層：** `crates/office-desktop/tests/documents.rs` の6件が、GUI 依存ありと `--no-default-features` の両構成で全件成功した。3形式すべてについて、開く→編集→保存→新しいセッションでの再読み込みを確かめた。content_hash は WORKLOG の表と一致し、保存後の実バイト数（2,170・3,026・2,043）も一致した。試験が意味論を本当に検査しているかは、変異で確かめた。選択番号の照合を外すと選択保持の試験が落ち、`base_revision` の照合を外すと競合の試験が落ちた。
- **製品：** release の全件実行で239件成功、失敗0・無視0。試験名は第61バッチ時点の239件と完全一致で、削除も名前変更も無い。内訳（office-core 87、office-inspect 2、office-mcp 120、office-pdf 17、office-web 13）も WORKLOG と一致した。前回揺らいだ `composite_expires_parent_and_envelope_together` も今回は成功した。
- **書式・警告：** `cargo fmt --check` の出力は、製品・デスクトップ・共同編集実験ともに0バイトだった。Clippy（`-D warnings`、全ターゲット）は、製品ワークスペースとデスクトップの GUI 有り・無しの両構成で警告0だった。
- **実ビルド：** デスクトップの debug ビルドが自分の環境で成功した（47,154,032 B）。必要な WebKitGTK 系の26パッケージ（と `libsoup-3.0-0`）は、自分で APT のシミュレーションから特定し直した。結果は WORKLOG の一覧と一致した。直接起動すると `WebKitNetworkProcess` が見つからずに終了する阻害要因も、WORKLOG の記述どおり再現した。
- **その他の回帰：** 監査プローブ23件、共同編集実験79件、HTTP 版のスモーク3形式、サービス回帰39件がすべて成功した。件数はいずれも実装者の申告と一致した。

判定を変えない留意を末尾に7件挙げる。特に、README に office-desktop の記載が無い点と、ワークスペース外のため `cargo test --workspace` でデスクトップの試験が走らない点（留意1）は、次のバッチまでに手当てすることを勧める。

## 判定の方法

- GitHub の main を `target/checker62/repo` に新規クローンした。HEAD は `e94c7087b9c602c161d3c2ec93bcc6f929d8d3c7` で、2026-12-06T18:28Z の `git ls-remote origin main` と一致した。実装者の作業ツリーや `target/batch62/` の自己申告は判定の根拠にしていない。照合の相手として読んだだけである。
- Cargo のキャッシュ（`CARGO_HOME`）と一時領域は `target/checker62/` の下に新しく作り、依存は `cargo fetch --locked` で取得した。以後の Cargo 操作はすべて `--locked --offline` で行った。ツールチェーンは rustc / cargo 1.100.0。
- **デスクトップは同じハッシュの2つ目のクローンでビルドした。** `target/checker62/repo/crates/office-desktop` で Cargo を動かすと、Cargo は親ディレクトリをさかのぼる。そして、外側にある元のプロジェクトの作業ツリーの `Cargo.toml` をワークスペースの根と誤認して失敗した（元のプロジェクトの中に入れ子でクローンしたことによるもの。留意2）。そこで、`repo` を Git 管理外の一時領域（`scratchpad/desktop-repo`）にもう一度クローンした。HEAD が同じ `e94c708…` であることを確認してから、デスクトップだけをそこでビルドした。成果物は `target/checker62/target-desktop/` に出力した。
- **WebKitGTK は自分で導入した。** この機のシステムには `webkit2gtk-4.1`・`javascriptcoregtk-4.1`・`libsoup-3.0` の開発パッケージが無い（`pkg-config` で失敗することを確認した）。`apt-get install -s --no-install-recommends libwebkit2gtk-4.1-dev` で不足26件を特定した。`apt-get download` で取得し、`dpkg-deb -x` で `target/checker62/native/root` に展開した。WebKitGTK は 2.52.6。`.pc` の `prefix` を展開先に書き換え、`PKG_CONFIG_PATH`・`LIBRARY_PATH`・`LD_LIBRARY_PATH` を向けた。
- **起動の確認には bubblewrap を使った。** 実装者は PRoot を使ったが、この機の PATH には無かった。代わりに bubblewrap 0.11.1 の `--overlay-src /usr/lib/x86_64-linux-gnu --tmp-overlay` を使った。システムの libdir に一時的なオーバーレイを重ね、展開した `webkit2gtk-4.1/` を同じ絶対パスに見せた。そのうえで Xvfb 上で起動した。アプリ本体とシステムは変更していない。
- **UI の生成物は手元で再生成した。** 既存の TypeScript 5.9.3（Node 24.22.1）で `tsc -p crates/office-web/ui` を別の出力先に実行した。strict の型検査は通り、`app.js`・`dom.js`・`sheets.js` の3ファイルが同梱 JS と全バイト一致した（実装者は 6.0.3 を使っているが、出力は同じだった）。
- 負荷：このホストの load average は判定中ずっと39〜63だった。製品の release 全件実行（18:29〜19:10Z）の前半は、デスクトップのビルド（18:31〜18:50Z）と重なった。サービス回帰・共同編集・HTTP スモーク・変異試験は、製品の全件実行が終わってから始めた。

## 受け入れ条件ごとの確認

### 1. 差分の範囲

`git diff --stat e1b8e19 e94c708` の実測は20ファイル、5,593行追加、34行削除だった。

- `cda397c` は `docs/BATCH62_INSTRUCTIONS.md` の1件だけ。
- 実装 `4137d6e` は19ファイル。
  - 新規の `crates/office-desktop/` 11件：`Cargo.toml`、`Cargo.lock`、`.gitignore`、`build.rs`、`tauri.conf.json`、`src/lib.rs`、`src/main.rs`、`tests/documents.rs`、仮アイコン3件
  - ルートの `Cargo.toml`（`exclude = ["crates/office-desktop"]` の1行）
  - office-web の6件：`src/document.rs`、`src/lib.rs`、`ui/app.ts`、生成物の `ui/app.js`、`ui/index.html`、`ui/style.css`
  - `WORKLOG.md`
- `e94c708` は `WORKLOG.md` の追記だけ。
- `docs/DECISIONS.md`、`services/`、`CONSULT_*.md` への差分は0。

範囲外の仕事（署名・公証、自動更新、旧 PDF 依存の撤去、MCP の sidecar 化、UI の作り直し）は含まれていない。UI の変更は「開く」ボタン1つ（Web 版では `hidden`）、状態表示の文言、保存経路を Tauri と HTTP で切り替える分岐だけである。既存 UI を再利用するという前提に収まっている。

### 2. 既存 UI 資産の再利用と、loopback サーバーを立てない構造

ソースで確認した。

- `git ls-files crates/office-desktop` に HTML・CSS・JS は無い。`tauri.conf.json` の `"frontendDist": "../office-web/ui"` が、ブラウザー版と同じファイルを組み込み資産として取り込む。`devUrl` の指定は無く、debug ビルドでも組み込み資産を使う。
- `src/main.rs`・`src/lib.rs` に `TcpListener`・`bind`・`http://` は無い。`office_web` の `http` モジュールも使っていない。使うのは `Editor`・`SaveRequest`・`View` だけである。`tauri.conf.json` に現れる `http://ipc.localhost` は、CSP の `connect-src` に書かれた Tauri の IPC 用の名前で、待受ではない。
- Linux の通常依存の木（`cargo tree -e normal -i hyper`）に `hyper` は現れない。ロックファイルにある `hyper` は、`--target all` で見ると `tauri → reqwest → hyper(-util)` という、この機以外のターゲットに限った HTTP クライアント側の依存だった。`tauri-plugin-localhost` は無い。
- 実行時：Xvfb 上で bubblewrap 経由で起動し、25秒後に観測した。本体・`WebKitNetworkProcess`・`WebKitWebProcess` を含むプロセス木の、待受状態のソケット（`ss -ltunp`、TCP・UDP、IPv4・IPv6）は0件だった。画面は既存 UI そのもので、「開く」ボタンと「「開く」で文書を選択してください」の表示を確認した（`target/checker62/out/launch-bwrap/screen.png`）。
- 権限：capability の `permissions` は空である。ダイアログは Rust 側からだけ呼び、JS にはアプリのコマンド3つしか見せていない。CSP は `default-src 'self'` が基本で、`object-src 'none'`・`base-uri 'none'`・`form-action 'none'` を指定している。

### 3. コマンド層の往復と、content_hash・競合検出の意味論

`Documents`（`src/lib.rs`）は GUI に依存しない。`gui` 機能を外した構成でも同じ試験がビルドされ、通ることを確認した。

| 試験 | 確認したこと |
|---|---|
| `edit_and_reopen_report`・`_sheet`・`_slides` | 開いた直後の無編集保存が全バイト一致する。1件編集すると content_hash が期待値になり、revision が変わる。新しいセッションで開き直すと保存直後と同じ見え方になる。再度の無編集保存も全バイト一致する |
| `package_edit_and_revert_restores_every_byte` | 画像入り Package（1,763 B）を編集して ZIP のまま保存する。別セッションで元に戻すと、元の全バイトに戻る |
| `external_byte_change_conflicts_even_if_content_hash_is_unchanged` | 外部から LF を1バイト足すと、content_hash は同じで revision だけが変わる。その状態で古い revision から保存すると拒否され、外部の内容が保持される |
| `failed_opens_keep_the_active_file_and_old_selections_cannot_save` | 存在しないファイルや未対応の拡張子を開こうとしても、開いていた文書は変わらない。同じバイト列の別ファイルについて、古い選択番号からの保存は拒否される |

自分の実測：

- 3形式の保存後の content_hash は、試験の期待値（`7578a66b…`・`16ab070b…`・`07d3cbc9…`）と一致した。これは WORKLOG の表と同じ値で、HTTP 版のスモークで出た値とも同じである。
- 一時的に計測用の出力を足して保存後のバイト数を測ると、2,170・3,026・2,043 B だった。WORKLOG に記された GUI 保存時の実体と一致する。
- 変異試験（`target/checker62/out/mutation/`）：
  - 改変なし：6件成功
  - `src/lib.rs:63` の選択番号の照合を無効化：`failed_opens_keep_the_active_file_and_old_selections_cannot_save` が失敗
  - `crates/office-web/src/document.rs:127` の `base_revision` の照合を無効化：`external_byte_change_conflicts_even_if_content_hash_is_unchanged` が失敗

  いずれも元に戻し、変異用の複製が清浄であることを確認した。

未対応形式・存在しないファイル・競合は、日本語のエラー文字列で UI に返る。UI ではこれを既存のエラー欄に出す（`showError`）。開くのに失敗した場合やダイアログを取り消した場合は、前の文書と未保存の入力が残る（`openFile` は `null` やエラーのとき `model` を触らない）。

### 4. 実ビルドと起動

| 項目 | 実測 |
|---|---|
| `cargo check --all-targets`（GUI 有り） | 成功 |
| `cargo build`（debug、`CARGO_PROFILE_DEV_DEBUG=0`） | 成功。`target/checker62/target-desktop/debug/office-desktop`、47,154,032 B、SHA-256 `7447aa3a5ae76a58fbcf27ef19ce66055dfcc5fac58734ca807fb433fcaf1fa0` |
| 実装者の成果物との比較 | 47,140,648 B・`6f7cecd2…` と異なる。両方の実行ファイルに、ビルド時の絶対パス（Cargo のキャッシュとソースの場所）を含む文字列がそれぞれ829件埋め込まれている。ビルドした場所の違いによる差と判断した |
| `ldd` | `libwebkit2gtk-4.1.so.0`・`libjavascriptcoregtk-4.1.so.0` はシステムに無い（not found）。展開先を `LD_LIBRARY_PATH` に入れると解決する |
| 直接起動 | `Failed to spawn child process "/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/WebKitNetworkProcess"` で中断した。WORKLOG の記述どおり |
| bubblewrap で補助プロセスを対応付けて起動 | 起動し、25秒後も生存。既存 UI を表示し、待受ソケットは0件 |
| Tauri の版 | ロックファイルで tauri 2.13.0、tauri-build 2.8.0、tauri-plugin-dialog 2.9.0。WORKLOG と一致 |

**未確認として残すもの：** GTK のファイル選択ダイアログから実ファイルを選び、画面上で編集して保存する GUI の一連の操作は、判定側では再現していない。実装者は WebKitWebDriver で操作したログと画面（`target/batch62/gui-smoke.log`・`desktop-saved.png`・`desktop-conflict.png`）を残しているが、自己申告なので判定の根拠にしていない。判定の根拠は次の3つである。

- ダイアログとコマンドの橋渡しのソース（`src/main.rs`）を読んだこと
- コマンド層の試験6件
- 実起動での画面表示

なお、受け入れ条件はコマンド層の往復で示すことを求めており、GUI の一連の操作の再現は条件に含まれていない。クリーンな Windows/macOS での確認は指示書の範囲外である。

### 5. テストの実在と全件成功、書式・警告

| 対象 | コマンド | 結果 |
|---|---|---|
| 製品 fmt | `cargo fmt --all --check` | 出力0バイト |
| 製品 Clippy | `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | 警告0 |
| 製品 全件 | `CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=2 cargo test --release --locked --offline --workspace --no-fail-fast` | **239件成功**、失敗0、無視0。内訳：office-core 87（単体9・codec 46・edit 5・forms 9・model 3・package 9・structured_edit 6）、office-inspect 2、office-mcp 120（単体3・stdio 117）、office-pdf 17（export 12・invoice 5）、office-web 13 |
| 試験名の照合 | `cargo test --release --workspace -- --list` | 239件の名前が第61バッチ判定時のテスト関数名と完全一致した（追加・削除・改名0）。第61バッチ側の一覧だけにある `archive` と `contains` は、試験ではない補助関数の名前で、当時の一覧に混じっていたもの |
| 監査プローブ | 上の全件実行の内数（`plugin_row_audit_` で始まる試験） | 23件成功 |
| デスクトップ fmt | `cargo fmt --manifest-path crates/office-desktop/Cargo.toml --all --check` | 出力0バイト |
| デスクトップ試験（GUI 無し） | `cargo test --locked --offline --manifest-path crates/office-desktop/Cargo.toml --no-default-features` | 6件成功 |
| デスクトップ試験（既定） | `cargo test --locked --offline --manifest-path crates/office-desktop/Cargo.toml` | 6件成功 |
| デスクトップ Clippy | `cargo clippy … --all-targets -- -D warnings`（既定と `--no-default-features` の両方） | 警告0 |
| 共同編集実験 | `cargo fmt --check` と `cargo test --locked --offline --manifest-path experiments/collab-proto/Cargo.toml` | fmt 0バイト、**79件成功**、失敗0、無視0 |
| HTTP 版 | `python3 -B crates/office-web/tests/smoke.py` | 3形式とも loopback で GET・POST が200。無編集保存は編集の前後とも全バイト一致し、編集後のハッシュはデスクトップと同じ3値 |
| サービス | `services/workflow-langgraph` で `python -B -m unittest discover -v -s tests`（既設 venv の CPython 3.14.4。`OFFICE_MCP_BIN`・`OFFICE_INSPECT_BIN` に判定側でビルドした release の実行ファイルを指定） | `Ran 39 tests in 1064.020s` `OK`（19:10:56Z〜19:29:15Z）。失敗・エラー・スキップ0 |

製品の release 全件は 2026-12-06T18:29:49Z〜19:10:22Z（fmt・Clippy を含む）、デスクトップ一式は 18:31:14Z〜18:50:41Z に実行した。

WORKLOG の自己申告（製品239件・監査23件・サービス39件・共同編集79件・デスクトップ6件、fmt・Clippy ゼロ）は、すべて判定の実測と一致した。

### 6. D-024（リサーチ）と D-029（UI 品質ゲート）

- D-024：Tauri の殻は D-024 の適用例に挙がっている。調査記録 `RESEARCH_PDF_DISTRIBUTION_2026-12.md` に「62 · Tauriの最小の殻」の節がある。本バッチはそのうち、Linux でできる範囲（最小の殻と既存 UI の再利用）に絞っている。字体や許諾を resources に同梱することと、実機での配布確認は、指示書で範囲外・申し送りとされている。調査の結論と矛盾する選択は無い。
- D-029：UI 品質ゲート（項目2）の対象は、グリッド・キャンバス・サイン画面の実装である。本バッチの UI 変更は既存ヘッダーへのボタン1つと状態の文言だけで、新しい画面も入力方式の変更も無い。そのため、Playwright のスクリーンショット差分や IME の試験を必須とする対象には当たらないと判断した。代わりに次の3点を確かめた。
  - TypeScript を strict で再生成すると同梱 JS と全バイト一致すること
  - HTTP 版のスモークで回帰が無いこと
  - 実 WebView で画面が表示されること

  人間による5分間の実機チェックは本人の担当で、判定側の範囲外である。
- D-010：ルートのワークスペースから外した理由（GUI のプラットフォーム依存と Cargo の機能統合の切り離し）、専用ロックファイル、仮の識別子 `org.example.office-editor`、正式決定の申し送りは、WORKLOG に残っている。コマンド層は約70行で、選択番号を照合する理由もコメントに書かれている。ただし、README と参加の入口に関する留意がある（留意1）。

### 7. WORKLOG の数字の照合

| WORKLOG の記述 | 判定の実測 |
|---|---|
| 不足する pkg-config 3件、APT が選ぶ26パッケージ、WebKitGTK・JavaScriptCoreGTK 2.52.6、libsoup 3.6.6 | 一致（パッケージ名の一覧も一致し、追加で必要になるのが `libsoup-3.0-0` である点も同じ） |
| 直接起動で `WebKitNetworkProcess` が見つからない | 再現 |
| 3形式の保存後の content_hash | 一致（試験と HTTP スモークの両方） |
| GUI 保存時の実体 2,170・3,026・2,043 B、Package 1,763 B | コマンド層で同じ編集を保存したバイト数が一致。フィクスチャは 1,763 B |
| デスクトップ6件（両構成） | 一致 |
| 製品239件と内訳、監査23件、共同編集79件、サービス39件 | 一致 |
| 同梱 JS 3ファイルが tsc の出力と全バイト一致 | 一致（SHA-256 `fb91d28b…`・`48f4d7dc…`・`272e7b2c…`） |
| 実行ファイル 47,140,648 B・`6f7cecd2…` | 判定側のビルドは 47,154,032 B・`7447aa3a…`。埋め込まれたビルド時のパスが違うため、照合の対象外 |

### 8. push照合

- 判定開始時（2026-12-06T18:28Z）と判定確定前（2026-12-06T19:29:34Z、`git fetch origin` の後）の両方で、`git ls-remote origin refs/heads/main`・`origin/main`・判定用クローンの HEAD の3つが `e94c7087b9c602c161d3c2ec93bcc6f929d8d3c7` で一致した。親は `4137d6e`。判定中に main は動いていない。
- 判定用クローンの作業ツリーに、追跡ファイルの差分は無かった（未追跡はこの判定記録だけ）。
- 実装者の `target/batch62/push-verification.json`（18:31:14Z）にも、`e94c708…` での三者一致と `tracked_clean: true` が記録されている。
- 元の作業ディレクトリ（`~/projects/ai-native-office-suite`）は判定に使っていない。その Git 参照は `e1b8e19` のままで、作業ツリーには本バッチの変更が未コミットとして見えている。これは実装者が別の `.git`（`target/batch62/main`）から `core.worktree` で同じ作業ツリーを使った結果で、WORKLOG に記載がある。判定記録は判定用クローンからコミットして push した。

## 指摘（留意、判定を変えないもの）

1. **README と既定の試験経路にデスクトップが現れない。** README は office-web の起動手順を詳しく書いているが、`office-desktop` には触れていない。ビルド手順と前提パッケージは WORKLOG にしか無い。しかも、このクレートはルートのワークスペースから外れているので、`cargo test --workspace`・`cargo clippy --workspace`・`cargo fmt --all` のどれも、デスクトップの6件の試験と書式を対象にしない。除外する理由は妥当で、指示書もワークスペースに入れないことを認めている。それでも、「README とアーキテクチャ概要だけで全体像を掴む」という D-010 の基準と、初めて来た人が既定の試験経路だけで回帰に気づけることのために、次の手当てを勧める。
   - README に、デスクトップ版の節（前提パッケージ、`--manifest-path crates/office-desktop/Cargo.toml` による試験・ビルド、GUI 無しの試験構成）を加える。
   - CONTRIBUTING に、提出前の確認コマンドとしてこれを加える。
2. **`crates/office-desktop/Cargo.toml` に空の `[workspace]` が無い。** リポジトリが別の Cargo ワークスペースの下に置かれると、Cargo はさかのぼって外側の `Cargo.toml` を根と誤認し、ビルドが失敗する。判定側の入れ子クローンで実際に起きた（`cargo fetch --manifest-path crates/office-desktop/Cargo.toml` が終了101、「this may be fixable by adding … to the workspace.members」）。通常の単独クローンでは起きない。ただ、Cargo の案内どおりクレート側に空の `[workspace]` を置けば、置き場所に依らず独立して動く。
3. **この機での再現手順に、`.pc` の書き換えが書かれていない。** WORKLOG は「`. target/batch62/env.sh` で pkg-config、リンカー、ローダーを展開先に向ける」とする。しかし `dpkg-deb -x` で展開しただけの `.pc` は `prefix=/usr` のままで、`-I/usr/include/webkitgtk-4.1` を返すのでビルドできない。実装者の展開先の `.pc` は `prefix=…/target/batch62/native/usr` に書き換えられていたが、その手順は WORKLOG にも `env.sh` にも無い。システムにパッケージを導入する通常の手順には影響しない。この機で再測定する人のために、一行書き足しておくとよい。
4. **使われていない公開の再エクスポート。** `crates/office-web/src/lib.rs:4` の `Error as EditorError` は、リポジトリ内のどこからも参照されていない。デスクトップはエラーを文字列に変換して返しているので、不要なら外し、残すなら用途を書くとよい。
5. **空の状態のボタンの見え方。** デスクトップ版は文書を開かない状態で起動する。このとき「閲覧」「編集」「保存」は `disabled` だが、`style.css` の無効表示は `cursor: wait` だけなので、見た目は有効なボタンと同じである（画面の実物で確認した）。以前からある体裁だが、Web 版では常に文書がある状態で始まるため目立たなかった。新しい画面の追加ではないので D-029 のゲートの対象ではない。グリッド化などの UI バッチで、無効状態の見た目を合わせて整えることを勧める。
6. **期限試験は今回は成功した。** 第61バッチで挙げた `composite_expires_parent_and_envelope_together` は、今回の判定の全件実行（load average 約40〜60）では成功した。実装者の初回の debug 実行では失敗していて、負荷に弱い状態は変わっていない。第61バッチの留意1（窓を広げるか、試験用の時計を差し込めるようにする）を引き続き勧める。
7. **判定側の段取り（開示）。**
   - デスクトップは、同じハッシュの2つ目のクローンでビルドした（判定の方法を参照）。
   - 共同編集実験の初回実行は、判定側の Cargo キャッシュにこの実験の依存を取得し忘れて、`--offline` の解決エラーで終了101になった。取得後に再実行し、79件成功した（初回のログは `collab-first-nofetch.log`）。
   - サービス回帰には、判定側でビルドした release の office-mcp・office-inspect を使った。
   - サービス回帰は、共同編集実験・HTTP スモーク・変異試験と並行して実行した。

## 判定側の成果物（Git管理外）

- `target/checker62/out/logs/`
  - 製品：`product-fmt.log`・`product-clippy.log`・`product-release.log`・`product-list.log`
  - デスクトップ：`desktop-*.log`
  - 共同編集：`collab*.log`
  - HTTP 版：`web-smoke.log`
  - サービス：`service.log`
  - 依存の取得：`fetch-*.log`・`apt-download.log`
  - 開始・終了時刻と終了コード：`*.start`・`*.end`・`*.rc`
- `target/checker62/out/`
  - `repo-tests.txt`（試験名239件）
  - `tsc-ui/`（再生成した JS）
  - `launch-plain/`（直接起動の失敗）
  - `launch-bwrap/`（起動の観測と `screen.png`）
  - `mutation/`（変異試験）
- `target/checker62/native/`（取得した deb、その SHA-256、展開先）
- `target/checker62/work/`
  - `env.sh`・`desktop-env.sh`
  - `product.sh`・`desktop.sh`・`regress.sh`・`mutate.sh`・`launch.sh`・`observe.sh`
- `target/checker62/target-product/`・`target-desktop/`（ビルド成果物）
