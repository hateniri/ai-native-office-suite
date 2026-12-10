# 第92バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `0c79142a558c76e1fe9fc5826db512025b748de8`（第92バッチ実装）
- 物差し:
  - 監督側の指示書 `docs/BATCH92_INSTRUCTIONS.md` の受け入れ条件1〜7
  - 判定指示書 `target/batch92/REVIEW_INSTRUCTIONS.md`
  - 決定台帳の D-010・D-013
- 実装側の記録（`target/batch92/`）は照合だけに使った。数字は判定側の別クローン・別出力先で測り直した。
- 本判定は事実の確認と未解決点の切り分けだけを評価する。配布してよいかの法的な最終判断は出さない。「表示を整えた」ことは「送付してよい」ことを意味しない。

| 受け入れ条件 | 結論 | 判定側の実測の要点 |
|---|---|---|
| 1. 3件の許諾本文の補完 | **満たす** | 配布 `.crate` の中身（BSD-3 / CC0 / MIT）を確認した。補完した標準原文3本は、判定側の取得で SHA-256 が一致した。生成物の補完区間も、判定側の取得物とバイト一致した |
| 2. 45件の台帳 | **満たす** | 台帳は45件で、内訳は1＋4＋40。40件を判定側で全件走査し、明示の権利者表示を検出しなかった（台帳と整合）。winnow と構成部分4件の同梱表示は、原資料とバイト一致した |
| 3. MPL・静的ランタイム | **満たす** | MPL 5件は HTTP 200 で、SHA-256 が lockfile と一致した。全65ファイルは第89の展開物と差分0。Cephes の cbrt（437 B）と GCC の unwind-seh（1,531 B）は、4本の EXE で再現できた。Wine の IDL はバイト一致した。残点は「送付前の要確認」として分けて書かれている |
| 4. 再生成の照合 | **満たす** | 空キャッシュ2組×2回で、15ファイルすべてがバイト一致した。ZIP 28件、NSIS 31件、`licenses/` 23件は同梱品と一致した。判定側の ZIP は本体ハッシュまで一致した。破損キャッシュでは停止することも再現した |
| 5. 回帰 | **満たす** | 497/497 成功、失敗・無視0。試験名は一致した。fmt は3構成とも 0 B。clippy は Linux 4構成と Windows GNU 2構成で警告0。HTTP スモーク4文書は成功した |
| 6. WORKLOG・手順書 | **満たす** | 第92節を追加し、過去節（1,077,774 B）は不変。「送付前の要対応」は事実と要確認の表に更新された |
| 7. push の三者一致 | **満たす** | `0c79142` で三者一致した（判定開始時と判定書作成前の2回） |

## 1. 作業条件・起点・差分

- 判定用クローン: `/tank/userdata/projects/ai-native-office-suite-checker92`
  - GitHub main から新規に作成した。既存のクローンや `docs/REVIEW_BATCH92.md` はなかった。
- 開始時の状態（2026-12-10T17:17:28Z、`/tank/userdata/codex-tmp/checker92-start.txt`）:
  - `ls-remote`・fetch 後の `origin/main`・HEAD は、いずれも `0c79142…`。
  - 作業ツリーの差分は0件。負荷は 3.36。
- 共有ツリーの Git 状態は変えていない。実装側の `target/batch92/` は読み取りだけに使った。
- 祖先関係は `d71818c` → `2b6a0de`（`docs/BATCH92_INSTRUCTIONS.md` の1ファイルだけ）→ `0c79142`。
- `git diff --stat 2b6a0de 0c79142` は主張どおりの7ファイル。
  - WORKLOG.md
  - docs/BATCH92_ARTIFACTS.json
  - docs/BATCH92_NATIVE_AUDIT.json
  - docs/BATCH92_NOTICE_AUDIT.json
  - docs/WINDOWS_CROSS_BUILD.md
  - tools/windows_native_notices.py
  - tools/windows_notices.py
- 製品コード・依存・ビルド設定の変更は0件。`git diff 2b6a0de 0c79142 -- Cargo.lock Cargo.toml crates experiments services` は0行だった。
- WORKLOG の既存部分は変わっていない。
  - 先頭 1,077,774 B の SHA-256 は `ae7f12ef5539b16a35a16f2bfff839bdb7ba9a53f2fe66c6f1525dd96afc79d3` で、`d71818c` の WORKLOG と一致した。
  - WORKLOG の差分に削除行はない。
- 道具2本の差分は全部読んだ。
  - 追加されたのは、版固定 URL と SHA-256 を持つ補完（標準原文3本、winnow の COPYRIGHT、構成部分4件、Cephes）と、索引の `scope` 欄。
  - 取得物は従来と同じ `fetch_text_or_archive`（SHA-256 照合つき）を通る。

## 2. 受け入れ条件1: 3件の許諾本文

- 配布 `.crate` を判定側で展開した（第91判定の空キャッシュから取得したもの）。
  - brotli-decompressor 6.4.2
    - `LICENSE` は BSD-3-Clause（Dropbox）。manifest の許諾式は `BSD-3-Clause/MIT`。
    - `src/context.rs` は Google の表示と MIT を明記している。
  - dunce 1.0.5
    - `LICENSE` は CC0 1.0。manifest は `CC0-1.0 OR MIT-0 OR Apache-2.0`。
  - ident_case 1.0.1
    - `LICENSE` は MIT。manifest は `MIT/Apache-2.0`。
    - `src/lib.rs` は Serde Developers と Apache/MIT を明記している。
  - 台帳 `docs/BATCH92_NOTICE_AUDIT.json` の `missing_texts` の記述と一致した。
- 判定側で取得した標準原文（2026-12-10 17:19 UTC、`/tank/userdata/codex-tmp/checker92-audit/std/`）:
  - SPDX `8a04f03…/text/MIT.txt` は `6d7c9e9d…` で一致。
  - SPDX `MIT-0.txt` は `59746d62…` で一致。
  - `https://www.apache.org/licenses/LICENSE-2.0.txt` は `cfc7749b…` で一致。
  - 同じコミットの `licenses.json` の `licenseListVersion` は 3.26.0 で、記述どおり。
- 生成した `index.json` で該当4区間を確認した（brotli の MIT、dunce の MIT-0・Apache、ident_case の Apache）。
  - いずれも上記の判定側取得物とバイト一致した。
  - `scope` に「Standard … text for the manifest declaration (publisher template)」と記録されている。
- 該当版そのものの本文ではなく、標準原文で補った。その旨（テンプレートの氏名・年は原形のまま、crate の別版の本文を転用していない）は、台帳の `template_scope` と手順書に明記されている。
- `gaps.tsv` の `still unconfirmed` は0件。索引にも未確認の記載はない。

## 3. 受け入れ条件2: 著作権者未特定45件の台帳

- 台帳の `attributions` は45件で、1件ごとに次の項目を持つ。
  - 配布 `.crate`・上流アーカイブの URL・取得時刻・HTTP 状態・SHA-256
  - リビジョン、`crate_explicit_holder`、`package_attribution`、`finding`
- 45件の名前・版は、第90の ZIP の `gaps.tsv` で権利者未特定とされた45件と完全に一致した。
- `attribution_counts` は reviewed 45、内訳は次のとおり。
  - package_level_identified_collectively 1（winnow）
  - component_only 4
  - no_explicit_holder_found 40
- 構成部分4件は、索引の上でも包括的な権利者は「no explicit copyright holder identified」のままである。特定できないものを特定できたようには書いていない。
- 判定側で、40件の `.crate` の全ファイル（`LICENSE*` は除く）を走査した。copyright、©、(c)、all rights reserved を検索した（`/tank/userdata/codex-tmp/checker92-audit/owner-scan.txt`）。
  - 検出は pdf-writer の例題画像・動画の中のバイナリの偶然一致だけで、権利者表示は0件。台帳と整合する。
  - 上流リポジトリ側の全件走査は抜き取りにとどめた。下の原資料の照合で代えた。
- 原資料の照合（判定側の取得。`checker92-audit/up/`）:

| 対象 | URL | SHA-256 | 同梱区間との比較 |
|---|---|---|---|
| winnow 1.0.5 の COPYRIGHT | `winnow-rs/winnow/21b3ab25…/COPYRIGHT` | `472ecdad…` 一致 | バイト一致 |
| unicode-general-category（UCD 16.0.0 ReadMe、© 2024 Unicode®, Inc.） | unicode.org | `14cafa23…` 一致 | バイト一致 |
| unicode-linebreak（UCD 15.0.0 ReadMe、© 2022 Unicode®, Inc.） | unicode.org | `53672c0d…` 一致 | バイト一致 |
| unsafe-libyaml（libyaml License、Ingy döt Net、Kirill Simonov） | `yaml/libyaml/2c891fc7…` | `c4011244…` 一致 | バイト一致 |
| zmij（Victor Zverovich） | `vitaut/zmij/b32688a1…` | `a69b36ad…` 一致 | バイト一致 |

## 4. 受け入れ条件3: MPL の提供先と静的ランタイム

### MPL-2.0 の5件

2026-12-10 17:20 UTC ごろに、判定側で認証なしで GET した（`checker92-audit/mpl/`）。

| crate | HTTP | 台帳の SHA-256 | lockfile の checksum | ファイル数 | 第89の展開物との差分 |
|---|---|---|---|---:|---|
| cssparser 0.38.0 | 200 | 一致 | 一致 | 24 | 0（`.cargo-ok` を除く） |
| cssparser-macros 0.7.1 | 200 | 一致 | 一致 | 6 | 0 |
| dtoa-short 0.3.5 | 200 | 一致 | 一致 | 6 | 0 |
| option-ext 0.2.0 | 200 | 一致 | 一致 | 8 | 0 |
| selectors 0.41.0 | 200 | 一致 | 一致 | 21 | 0 |

合計65ファイルで、主張どおり。

### MinGW-w64 の静的ランタイム（判定側で再計測。`checker92-audit/obj/`）

- **Cephes（cbrt）**
  - 第89の MinGW の `libmsvcrt.a` から `lib64_libmsvcrt_common_a-cbrt.o` を取り出した。
  - `.text` は 496 B。末尾の詰め物を除くと 493 B、再配置14箇所を除くと **437 B**。
  - これを4本の EXE（判定側で第89 ZIP から展開した単体品）で検索した。4本とも1箇所ずつ一致した。
  - Netlib の `cmath.tgz`（`edd15865…`）と `readme`（`82004ae6…`）は、判定側の取得で SHA-256 が一致した。どちらも `www.netlib.org` は 301 で `netlib.org` に転送され、200 で取得した。
  - 同梱の `cephes-cbrt-notice.txt`（100 B）は、Netlib の `cbrt.c` の 782 バイト目からの原文と一致した（「Cephes Math Library Release 2.8 … Copyright 1984, 1991, 2000 by Stephen L. Moshier」）。
- **GCC（unwind-seh）**
  - `13-posix/libgcc_eh.a(unwind-seh.o)` の `.text` は 1,616 B。再配置19箇所と詰め物を除くと **1,531 B**。
  - 4本の EXE で各1箇所に一致した。
- **Wine**
  - MinGW v13.0.0 の `mingw-w64-headers/include/msxml.idl` と Wine 10.8 の `include/msxml.idl` を取得した。
  - 両者は同一（`38440c19…`）で、Mike McCormack、Vijay Kiran Kamuju、LGPL の表示がある。台帳のハッシュとも一致した。
  - 6オブジェクトの採否は、判定側でも再現していない。台帳も未確定として扱っている。

### 事実と要確認の切り分け

- 台帳 `BATCH92_NATIVE_AUDIT.json` の `cephes` / `wine` / `gcc` には、それぞれ `before_sending` があり、人の判断が要る点を分けて書いている。
- 手順書の「送付前の要対応と実機確認」は、「第92で確認した事実」と「送付前の要確認」の2列の表に整理されている。
- 未確定を確定のように書いた箇所は見当たらない。例:
  - Wine は「取り込み元コミット自体は未確定」「採否は決められない」と書いている。
  - GCC は「全工程の条件はこれらのログでは確定しない」と書いている。
- WORKLOG 第92節・手順書の追加部分・台帳 JSON 3本を、「送付してよい／可能／問題ない／解決済／確定した」などの語で検索した。該当は0件だった。
- 残点（許諾の選択、44件の全体帰属、MPL のソース提供、Cephes・Wine の範囲、GCC 例外の条件、製品名等、署名、Windows 実機は未確認）は、WORKLOG 64行と手順書末尾に要確認として残っている。

## 5. 受け入れ条件4: 空キャッシュからの再生成と同梱品の照合

判定側の出力先は `/tank/userdata/codex-tmp/checker92-doc/`。

### 手順書どおりの実行

- 手順書の Bash ブロック5・6・7・9・11・10を正規表現でそのまま抜き出し、1本のスクリプト（`run.sh`）として `env -i` で実行した。
  - ブロック5は新設の「第92を既設の道具で再現する」。
  - ブロック6・7は梱包先の作成と第89 ZIP の取り出し。
  - ブロック9は表示の生成、11は ZIP、10は NSIS。
- 差し替えたのは `B89_CLONE`・`B90`・`BUNDLE_TREE` の3つの値だけで、判定側の空ディレクトリを指す。
- 実行時間と終了状態: 17:18:29〜17:19:46 UTC、**終了0**（`run.log`、`start.txt`、`rc.txt`）。
- 生成直前の状態: `BEFORE_GEN cargo=0 blobs=0`。
- ブロック9の中の2回生成も、`diff -r` で差分0だった。

### 独立した2組目

- 別の空の `CARGO_HOME` と `blobs` で、`cargo fetch`（2 manifest）と生成を2回行った（`gen2/`、終了0）。
- 合計4回の生成結果（`pkg/stage/licenses`、`pkg/repeat`、`gen2/out1`、`gen2/out2`）は、crate 3ファイルと native 12ファイルのすべてで `diff -r` の差分0だった。

### 索引の検証

- 331パッケージ、**622区間**について、`THIRD-PARTY-NOTICES.txt` の該当位置の SHA-256 を検証した。不一致は0。
- crate の中のファイルを出典とする603区間は、配布 `.crate` の該当メンバーとバイト一致した。
- 補完の19区間は、標準原文・winnow・構成部分4件について、判定側の取得物と一致した（2・3章）。

### 同梱品との照合

- 実装側の保管物（`target/batch92/packaging/`）:
  - ZIP は 106,147,634 B、SHA-256 `b5d0312e…`。
  - NSIS は 7,127,645 B、SHA-256 `0f22cbd0…`。
  - どちらも主張どおり。
- 判定側で7-Zip で展開して比べた結果:
  - 判定側ステージ 28件と実装 ZIP 28件: 差分0
  - 判定側の NSIS 展開 31件と実装 NSIS 31件: 差分0
  - 判定側の ZIP 展開と実装 ZIP: 差分0
  - `licenses/` 23件: 一致
- 判定側で作った ZIP も 106,147,634 B、SHA-256 `b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b` で、本体まで一致した。
- 第90 ZIP と比べると、一致22件、更新4件（`THIRD-PARTY-NOTICES.txt`、`index.json`、`gaps.tsv`、`native/sources.json`）、追加2件（`cephes-cbrt-notice.txt`、`cephes-readme.txt`）、削除0件で、主張どおり。

### 破損キャッシュでの停止

- `blobs` を複製し、MIT-0 と Cephes の2件の末尾に1バイトを追加した。
- その状態で両方の道具を実行した（`corrupt/`）。
  - どちらも `ValueError: SHA-256 mismatch: …` で終了1になった。
  - `out/crates`・`out/native` は作られなかった。親の `out/` だけが空で残った。
  - 破損した取得物は、黙って再取得・上書きされることはなかった。

## 6. 受け入れ条件5: 回帰

判定側の実行は 17:18:01〜18:05:01 UTC、全段が終了0（`/tank/userdata/codex-tmp/checker92-out/all.log`、`logs/`）。

- 実行の条件: Cargo は同時2ジョブ、`RUST_TEST_THREADS=2`。
- 負荷による待機: 各段の開始前に1分負荷を確認し、16以上なら待機した（`logs/gate.txt`）。
  - product-release の終わりに負荷が21.80まで上がった。
  - そのため、product-clippy の開始を 17:38:50〜17:43:51 の5回分待機させた。

| 構成 | 成功 | 失敗 | 無視 |
|---|---:|---:|---:|
| 製品 release | 360 | 0 | 0 |
| デスクトップ GUI 有効 | 6 | 0 | 0 |
| デスクトップ GUI 無効 | 6 | 0 | 0 |
| 共同編集 | 79 | 0 | 0 |
| ワークフローサービス（`Ran 39 tests in 637.923s` / `OK`） | 39 | 0 | 0 |
| ブラウザー | 5 | 0 | 0 |
| 公開スキーマ・決定台帳 | 2 | 0 | 0 |
| **合計** | **497** | **0** | **0** |

- 試験名の照合:
  - 製品の `--list` は360件。
  - 製品・デスクトップ有効/無効・共同編集の成功名は、第91判定側の実行と完全に一致した。
- fmt は3構成とも終了0で、出力は 0 B。
- clippy は `-D warnings` で、全構成が終了0・`warning` を含む行0。
  - Linux 4構成: 製品、デスクトップ GUI 有効・無効、共同編集
  - Windows GNU 2構成: 製品3本（18:05:12〜18:07:49）、デスクトップ（18:07:49〜18:10:27）。`cross.sh`、`logs/cross-clippy-*.log` に記録した。
- HTTP スモークは終了0で、4文書（開発チーム週次報告・十一月分 点検業務請求書・点検アプリ導入提案×2）。

## 7. 受け入れ条件6・7: 記録と push

- WORKLOG 第92節には次の事項が記録されている。
  - 3件・45件・MPL・ランタイムの実測
  - 4回の再生成、ZIP・NSIS の照合、回帰
  - 道具の容量、残点
  - Windows 実機での確認・署名・ベータ送付をしていないこと
- 数字は、判定側の実測（ZIP・NSIS のサイズとハッシュ、28・31・23件、622区間、65ファイル、437 B・1,531 B、497件）と一致した。
- 手順書の「送付前の要対応と実機確認」は、事実と要確認の表に更新された。製品名・識別子・版番号が仮置きであること、Windows 実機での確認をしていないことも明記されている。
- 実装側の照合票 `target/batch92/push-verification.json` は、`ls_remote`・`origin_main`・`head` がすべて `0c79142…`、`three_way_match: true`。
- 判定書作成前（18:10 UTC 過ぎ）にも、判定側で `ls-remote`・fetch 後の `origin/main`・HEAD がいずれも `0c79142…` であることを確認した。

## 範囲外（NG の理由にしていない）

- 署名、製品名等の確定、ベータの送付、Windows 実機での確認そのもの。
- 送付前に人の判断が要る残点そのものの解決。切り分けと明記は満たしている。

## 留意（NG の根拠ではない）

1. 同梱物の EXE 4本は、第89の単体品を再利用している。そのため、第91の製品修正（`plugins/store.rs` の書き込み待機30秒）は、第92のベータ梱包物の `office-mcp.exe` には入っていない。
   - 手順書の新しい節は「第91の製品変更を含む EXE を新規ビルドする場合は…再検査する」と書いており、隠してはいない。
   - 送付前に、第91の修正を含めて再ビルドするかを判断しておくとよい。
   - ブロック7の第92分岐が、ソースの差分照合を manifest・lockfile に限定しているのも、これと整合する。
2. Netlib の版固定 URL（`https://www.netlib.org/cephes/…`）は、現在 301 で `netlib.org` へ転送される。生成道具（urllib）は転送をたどるため問題はない。それでも、送付時に提供先の到達性を確認する際は、転送先も含めて見るとよい。
3. 破損キャッシュの検査では、空の親ディレクトリ `out/` が残る。中身の部分的な出力は作られない。

## 判定側の記録の所在

- 開始時の状態: `/tank/userdata/codex-tmp/checker92-start.txt`
- 回帰: `/tank/userdata/codex-tmp/checker92-out/`（`regress.sh`、`all.sh`、`all.log`、`cross.sh`、`cross.log`、`logs/*.{log,rc,start,end,load-start,load-end}`、`logs/gate.txt`）
- 再生成と照合: `/tank/userdata/codex-tmp/checker92-doc/`（`block*.sh`、`run.sh`、`run.log`、`pkg/`、`gen2/`、`corrupt/`、`impl-zip/`、`impl-nsis/`）
- 一次資料の取得と照合: `/tank/userdata/codex-tmp/checker92-audit/`（`std/`、`up/`、`mpl/`、`obj/`、`wine/`、`owner-scan.txt`）

## push

この判定書だけを1コミットとして `0c79142` の上に作り、force なしで main に push する。push の前に、三者が `0c79142` で一致していることと、`docs/REVIEW_BATCH92.md` が origin に存在しないことを確認した。
