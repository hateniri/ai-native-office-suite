# 第59バッチ 独立判定（D-013チェッカー）

## 判定

**OK**

対象HEAD `222f8ada083875aa06286caf4e9d41e67dab4cba`（第59バッチ反映記録コミット）を判定した。この範囲には次のコミットが含まれる。

- 指示書 `6d0529575ed5a737604ee6d873de6e5c2b6b89b4`
- 監督側の決定D-030・D-031 `a278767c94bd45667663f1c3eaf276126f5b2768`
- 調査 `f0daac94115fb1191de90720b3f4dfbab799d2d7`
- 反映記録 `222f8ad`

起点は第58バッチ判定記録 `f607ab362bf079a421b5194bb0a32c8604652a7b`。

本バッチは実装ではなくリサーチである（D-024・D-026・D-030）。判定は [第59バッチ指示書](BATCH59_INSTRUCTIONS.md) の受け入れ条件とD-013の物差しに照らして行った。物差しは仕様適合、往復保持、テスト実在、書式・警告、D-010の綺麗さである。本バッチでは、往復保持・テスト・書式は「製品コードの差分が0であること」の確認に置き換わる。

結果の要約:

- **差分の範囲：** `a278767..222f8ad` は `RESEARCH_PDF_DISTRIBUTION_2026-12.md` の新規追加と `WORKLOG.md` の追記の2件だけだった。起点 `f607ab3` からは、これに指示書と `docs/DECISIONS.md` が加わる。製品コード・テスト・サービス・実験・Cargoへの差分は0行。
- **依存棚卸し：** 母集団（製品5クレート、サービス1件、別ワークスペースの実験1クレート）に漏れはない。引用したファイル:行は起点のソースで全件たどれた。どの行にも許諾の一次資料へのリンクがある。
- **比較表：** 7観点×4方式の28セルすべてにリンクまたは実証節へのアンカーがある。確認できない項目は「未確認」と書かれている（文書全体で21箇所）。
- **スパイクの実測値：** 主張どおりのバイト数・ページ数・ハッシュ・veraPDFの結果・画素差・再現性を、自分で取り直して確認した。prototypeは自分のCargoホームで再ビルドし、再生成したPDFも実装者の生成物と全バイト一致した。
- **push照合：** `ls-remote`・`origin/main`・ローカルHEADの三者が `222f8ad…` で一致した。追跡ファイルの差分は0で、未追跡は着手前からの `CONSULT_*.md` 3件だけだった。

判定を変えない留意が4件ある（[指摘](#指摘留意判定を変えないもの)）。

## 判定の方法

- **作業場所：**
  - 判定作業はすべて `target/checker59/` に置いた。依頼は `target/checker59/INSTRUCTION.md` にある。
  - 自作スクリプトは `work/`、出力は `out/` に置いた。
  - 本バッチには製品のビルド・テストが無い。そのため複製は作らず、作業リポジトリのHEAD `222f8ad` を対象とした。判定中にHEADは動いておらず、追跡ファイルの差分も0だった。ソースの行番号は、起点 `6d05295` の内容を `git show` で読んで照合した。
- **一時領域と環境：**
  - 全コマンドで次を設定した。
    - `CARGO_HOME=…/target/checker59/cargo`
    - `CLAUDE_CODE_TMPDIR=…/target/checker59/claude-tmp`
    - `TMPDIR=…/target/checker59/own-tmp`
    - PATHの先頭に `/tank/apps/tools/cargo/bin`
  - Javaには `-Djava.io.tmpdir` と `-Duser.home` で `target/checker59/` 内の場所を渡した。
  - 起動前の確認は `temp-filesystems.txt` と `out/toolchain-check.txt` にある。3パスともzfsで、cargo 1.100.0・rustc 1.100.0・rustfmt 1.11.0・clippy 0.1.100である。
- **実装者の `target/batch59/` の扱い：**
  - 読み取り、ハッシュ照合、サイズ照合だけに使った。
  - そのビルド成果物（`build/`）とCargoホームは使っていない。
  - veraPDF 1.30.4のJARとJREはビルド成果物ではないため、検証器として読み取りで起動した。JARのSHA-256は報告値 `61f833f6…` と一致した。

## 受け入れ条件ごとの確認

### 1. 差分の範囲（製品コード・テスト・既存文書の無変更）

`git diff --stat a278767 222f8ad` の実測:

```
 RESEARCH_PDF_DISTRIBUTION_2026-12.md | 254 +++
 WORKLOG.md                           |  26 ++++
 2 files changed, 280 insertions(+)
```

- 起点からの `git diff --stat f607ab3 222f8ad` は4ファイルだった。上の2件に、指示書 `docs/BATCH59_INSTRUCTIONS.md`（+22）と、監督側の `docs/DECISIONS.md`（+17、`a278767` のみ）が加わる。
- `git diff --name-status f607ab3 222f8ad -- crates services Cargo.toml Cargo.lock tests experiments` は0行だった。
- WORKLOGの追記は既存節の後ろへの追加だけで、既存行の変更は無い。
- WORKLOGの記録内容も確認した。
  - fmt/clippy/testを実行対象外とした旨がある。
  - ステージ済み差分の実測（`A RESEARCH…`、`M WORKLOG.md`）がある。
  - 調査コミットのpush後の三者一致と作業ツリー状態がある。
  - 最終HEADを取り出す式 `git rev-list --first-parent --reverse f0daac9..main | head -n 1` がある。この式は実測で `222f8ad…` を返した。

### 2. 依存棚卸し

**母集団。** `Cargo.toml:2` の members は5クレートだった。`office-core`、`office-inspect`、`office-web`、`office-pdf`、`office-mcp` である。そのほかに `git ls-files` で見つかったのは次の2件で、いずれも報告の母集団に入っている。

- `experiments/collab-proto/Cargo.toml`（独立ワークスペース）
- `services/workflow-langgraph/requirements.txt`

**実行時依存の再探索。** 起点 `6d05295` のソースを自分でgrepした。対象は子プロセス起動、FFI（`extern "C"`・`link`）、`CDLL`・`find_library`、環境変数の参照である。テスト以外のヒットは、次のとおりすべて表のいずれかの行に収録されていた。

| ヒット | 収録された行 |
|---|---|
| `archive.rs:42`・`:75`・`:77` | 保存用PDF、Python経由、sRGBの各行 |
| `ghostscript.py:9`・`:12` | Python経由の行 |
| `native.rs` のextern/link群 | Cairo・Pango・GLibの各行 |
| `actor.rs:39`・`:52` | MCP認証の行 |
| `mcp.py:30`・`:34` | サービスの行 |
| collab-protoの環境変数 | 実験の行（行番号は留意2） |

テスト側のヒット（`read_pdf.py` などのPython/GS）は、報告どおり「出荷要件から外せる」側に区分されていた。

**引用行の照合。** 表の全行に引用されたファイル:行約120箇所を、起点の内容で1件ずつ表示して突き合わせた。

- 主要な依存の行は内容と一致した。
  - `native.rs:25` `libcairo.so.2`
  - `:27` `link(name="cairo")`
  - `:73` `libpango-1.0.so.0`
  - `:96`・`:104` GObject/GLib
  - `text.rs:111`・`:112` Noto Sans/Serifの選択
  - `archive.rs:44` `/usr/share/color/icc/ghostscript/srgb.icc`
  - `archive.rs:75` `gs`、`:77` `python3 -I -c`
  - `ghostscript.py:9`・`:12` `find_library`・`CDLL`
  - `actor.rs:52` `whoami`
  - `service.py:5`・`:41` `fcntl`
  - `state.py:15` `parents[3]/docs/schemas/…`
  - `finalize.rs:290`・`reports.rs:58` `render_archive`
  - `requirements.txt` の5・9・12・52行
- 一部の行番号は精度が低いが、内容は表の記述と一致している（留意1・2）。

**許諾の出典。** 表の13行すべてに一次資料へのリンクがある。対象は配布元の許諾文書、上流のCOPYING・LICENSE、Microsoftの条件などである。

**付録の数え直し。** 付録の行数を自分で数え直した。

- wheelの付録表は46行だった。
- `requirements.txt` のピン留め（`==`）も46件で、直接依存5件（5〜9行）と残り41件（12〜52行）に分かれる。`evidence/wheels.json` も46件だった。
- OS部品の付録表は61行で、報告の「61ソースパッケージ」と一致した。

**ELFの直接依存。** 既存ビルドの実行ファイルを `readelf -d` で数え直した。結果は office-pdf 9件、office-mcp 9件、office-web 4件、office-inspect 4件で、報告と `evidence/elf.json` に一致した。

**Ghostscript（AGPL）の扱い。** 慎重に書かれていた。別プロセス化だけでは再配布条件が確定しないこと、jbig2dec・JBIG-KITの別許諾があること、商用契約の額・範囲が未確認であることを明記している。ICCプロファイルの再配布条件も「根拠は未確認」とし、断定していない。

### 3. 代替方式の比較表

- 7観点×4方式の28セルをセル単位で機械的に検査した。全セルに、一次情報へのリンク（docs.rs固定版、krillaの固定コミット `3ffdf05…`、typst.app、Tauriの公式文書など）か、実証節へのアンカーがある。
- 実測と主張の切り分けは適切だった。
  - krillaの「帳票・印影・PDF/A」セルは、実証節の実測に結びついている。
  - Typst・pdf-writerの組版一致、縦書き・禁則、両OSでの配布は「未確認」と明記されている。
- 工数セル（16〜30人日など）は実測できない値である。表の直後（本文52行）で「設計見積もりで、実装所要日数の実測ではない」と断り、根拠の規模（対象5ファイル計1,408行、3形式、2入口、2OS）を示している。
- 推奨の「部分移行（krilla）」と、第60〜63バッチの段階案・受け入れ条件の草案がある。D-030の順序とD-031の署名範囲（v1はL1＋認定TSA）に合わせてあり、DECISIONS.mdは変更していない。

### 4. スパイクの実測値の照合

実装者の主張を、生成物そのものと自分の再実行で照合した。

| 主張 | 照合方法 | 結果 |
|---|---|---|
| 現行CLI 122,010 B、試作 16,942 B、印影版 17,513 B | `stat` | 一致 |
| SHA-256（`ce0baab3…`・`bd8bfd60…`・`4461a33b…`） | `sha256sum` | 一致 |
| 入力 `invoice.jsheet`、`spike/src/main.rs`、`Cargo.lock`、PNG、Notoフォントのハッシュ | `sha256sum` | すべて報告値と一致 |
| いずれもA4縦2ページ | 自作パーサ（`work/check.py`）で `/Type /Page` と MediaBox を確認 | 3出力とも2ページ。A4縦（595.28×841.89 pt） |
| PDF/A-2bの構造 | 同パーサでFlate展開後に照合 | 試作と印影版で、`pdfaid:part=2`・`conformance=B`、`/GTS_PDFA1`、`/FontFile3`・`/ToUnicode` 各1、RGB ICC 480 B（SHA-256 `c56e1685…`、`acsp` あり）を確認。印影版は画像XObject（本体＋SMask）を持つ |
| veraPDF 1.30.4 PDF/A-2bで失敗0 | 同じJARを判定領域で再実行（`out/verapdf.xml`、終了0） | spike 144規則・1,699チェック合格・失敗0。stamp 144・1,766・失敗0。対照の `current-archive.pdf` 144・6,013・失敗0 |
| 既存試験の16文字列と、ページ別に正規化した全文の一致 | `export.rs:91` の11＋5文字列を、リポジトリの `read_pdf.py` で自分が抽出した文字列に照合（`out/text-check.txt`） | 3出力とも欠落0。`未評価` は無い。正規化した全文は3出力で一致。生テキストは不一致（報告どおり）。抽出結果は `evidence/*.txt.json` と同一 |
| 印影の画素差：指定矩形内534、矩形外0 | 2ページ目をlibgsで `ppmraw -r72` に自分で描画し、差分を自作で計算 | 描画は595×842で、`evidence/*.ppm` と全バイト一致。差は534画素、外接範囲 x=432..463・y=212..244。指定矩形 `(430,210)` 36×36 ptの外の差は0 |
| 試作2回の全バイト一致 | 既存の `spike.pdf`・`repeat.pdf`・`traced.pdf` を `cmp` で比較。加えて判定領域で独立に再ビルド・再生成 | 既存3ファイルは同一。自分のCargoホームで `cargo fetch --locked`（終了0）→ `cargo build --offline --locked`（終了0）を行い、2回生成した結果も `bd8bfd60…` で同一。印影版も `4461a33b…` で同一。実装者の生成物と全バイト一致した |
| 試作の直接共有依存はOS系4件、`links` 宣言0、外部75パッケージ | 再ビルドしたバイナリの `readelf -d`、`cargo metadata` | NEEDEDは `libgcc_s`・`libm`・`libc`・`ld-linux` の4件。外部75件、`links` 0件。許諾はMIT/Apache系、Zlib、BSD、Unicode-3.0などで、コピーレフトは無い |
| 追加の子プロセス0 | `evidence/spike.trace` を読んだ | `execve` は本体の1件だけ。開いたのは原稿、フォント、出力、ローダー関連 |
| MCP確定入口の対照（140,851 B） | サイズ・SHA-256・埋込ICC・veraPDF | `c3df0345…` で一致。埋込ICCは2,576 B・`eddaf344…` で、報告値と一致した |

**失敗した試行の記録。** 「成功扱いにしない」条件を満たしていた。

- 最小請求書は確定入口で業務検証により終了1だった。報告はこれを現行保存PDFの対照として扱っていない。
- `cargo fetch` の初回失敗（DNS）と `strace` の初回失敗（ptrace制限）は、終了コード101→0、1→0として記録されていた。

**`check-report.py`。** 再実行すると、52行目の `git diff --cached` の検査で AssertionError（終了1）になる。この検査はコミット前のステージ済み差分を前提にしているので、push後に失敗するのは想定どおりであり、依頼に従って失敗扱いにしない。それより前の検査（51行目の `6d05295..a278767` が `docs/DECISIONS.md` のみであることなど）は、例外なく通過した。他の主張は上表のとおり自分で照合した。

### 5. push照合（判定開始時、2026-12-05T20:46:12Z）

- `git ls-remote origin refs/heads/main`、`origin/main`（fetch後）、ローカルHEADの3つが、いずれも `222f8ada083875aa06286caf4e9d41e67dab4cba` だった。
- `git status --porcelain` は次の3行だけで、追跡ファイルの差分は0。この3件は着手前からある無関係なファイルで、判定では内容を読まず扱ってもいない。
  - `?? CONSULT_2026-12-05.md`
  - `?? CONSULT_ADVICE_CLAUDE_2026-12-05.md`
  - `?? CONSULT_ADVICE_CODEX_2026-12-05.md`
- 実装者の `target/batch59/push-verification.json`（20:31:49Z）にも、同じ三者一致と未追跡3件が記録されている。

## 指摘（留意、判定を変えないもの）

1. **引用行の精度。** 次の引用は、指している要素の閉じ括弧や空行の行を指している。内容の記述は正しく、近くの行をたどれば対象に着く。
   - office-pdf通常出力の行の `src/lib.rs:27`・`:66`（`}` の行）
   - 実験クレートの行の `experiments/collab-proto/Cargo.toml:19`（空行。`[dependencies]` は20行目）

   次回以降の棚卸しでは、宣言・呼び出しそのものの行を引用するのが望ましい。
2. **環境変数参照の引用漏れ。** 次の2件は、行としては引用されていない。前者は同じトークンの扱いがMCP認証の行（`actor.rs:39`）に記載されており、後者は製品外の実験なので、配布判断への影響は無い。
   - サービス `workflow_service/__main__.py:84` の `OFFICE_MCP_TOKEN` 読み取り
   - 実験 `collab-trial-inject.rs:19` の `COLLAB_TRIAL_TOKEN` 読み取り（表は隣の20行を引用）
3. **`check-report.py` のステージ済み差分依存。** 上記のとおり、push後に再実行すると必ず失敗する。後続バッチで同種の自己検証スクリプトを残す場合は、`git diff --name-status <親> <対象>` のようにコミット間で比べる形にすると、判定時にも再実行できる。
4. **工数は見積もりである。** 比較表の工数セルは実測ではない。報告自身がそう断っているので問題としないが、第60バッチ以降の計画では見積もりとして扱う必要がある。

## 判定側の成果物（Git管理外）

- `target/checker59/out/`
  - `pdf-check.json`（自作パーサの構造照合）
  - `text-check.txt`（文字列・全文の照合）
  - `verapdf.xml`（veraPDF再実行）
  - `spike-build.log`（独立再ビルド）
  - `check-report.txt`（上記の想定どおりの失敗）
- `target/checker59/work/`
  - `check.py`・`text.py`・`render.py`
  - 再生成したPDF・PPM
  - 試作ソースの複製と、そのビルド
