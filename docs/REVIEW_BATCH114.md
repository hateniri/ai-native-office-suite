# 第114-Aバッチ 独立判定（D-013 チェッカー）

## 判定（2026-12-19 20:00 JST）: **OK**

| 部分 | 担当 | 結論 | 根拠（判定側の実測） |
|---|---|---|---|
| 実装分（指示書第3節の範囲1〜9） | Claude Code | **合格** | CI 実行、配布物4つのバイト・SHA-256・メタデータ、案内文と引き渡し書 |
| R2 配置と `dl.datavault.co.jp` の疎通 | ZEN | **合格** | 5つの URL の `curl -fsSI` と、公開 URL から取り直した5ファイルの `sha256sum -c` |
| 製品ページの掲載 | DVT | **合格** | 本番 HTML の取得と、固定検証 A6 |

- **判定の範囲**: 指示書第5節の受け入れ条件は、Neon 決定書 第2層A の1〜7に A2〜A5・A8・A9 の補足を足したもの。
  - A3（R2 のヘッダー）と A6（製品ページ）を含むので、R2 と製品ページの結果も 114-A 全体の合否に入る。作業そのものは第3層の対象外で、ここでは結果だけを見た。
  - 判定時点（2026-12-19 10:52〜10:58 UTC）には、R2 も製品ページも本番に出ていた。そのため「R2 疎通待ち」にはせず、全体を判定した。
- **114-B は対象外**: 第113の再判定 OK、mtw061 の現地確認、3OS 実機照合は判定していない。第114-B の門は開いていない。
- **留意**: 実質2件、文言のみ3件。どれも新しいバッチは要らないと判断した。

## 対象と方法

- **判定した版**: origin/main `feab8e75afefa4fb8b50f799306ad5e556bc5b6e`。
  - `7927c1c5217e739b8fc73600c2b9ec1457729140` を含む。
  - 起点は `b6baa91`。
- **クローン**: `/tank/userdata/codex-tmp/batch114-review` を新規取得した。
  - 主クローン `~/projects/ai-native-office-suite` と共有ツリーでは Git を実行していない。
  - 共有ツリーの `target/batch114/` は読み取りだけ。
- **出力の置き場所**:
  - CI と R2 からの取得物は `/tank/userdata/codex-tmp/checker114-ci/`。
  - 判定側のログは `/tank/userdata/codex-tmp/checker114-out/`（負荷の待ち `QUEUE.md`、疎通 `r2-probe.txt`、本番 HTML `page.html`）。
- **負荷**:
  - dev-01 で行ったのは、取得、ハッシュ計算、`dpkg-deb`、小さなファイルだけの取り出し、HTTP の確認。
  - どれも1分負荷が16未満であることを確かめてから始めた。開始時の負荷は 10.20〜15.43。
  - 負荷が16を超えていた 10:41〜10:51 UTC は、待ち行列に置いて待った（`QUEUE.md`、最大 24.89）。
- **全回帰は行っていない**: 指示書の第1層1は、dev-01 でのビルド・全回帰・大きな展開を禁じている。製品の挙動は、CI の Linux ジョブの E2E・オフライン・画面寸法の工程（A9）と、同じコミットの push 実行で確かめた。
- **根拠の扱い**: 実装者の RECORD と、ZEN が共有ツリーに書いた未コミットの追記は照合に使っただけ。判定は上の実測だけで行った。

## 確認点ごとの結果

### (1) CI の実在（A2・A8・A9）

`gh run view` で確かめた。

| 実行 | ワークフロー | 契機 | 結果 | headSha |
|---|---|---|---|---|
| `50473618266` | Desktop | workflow_dispatch | completed / success | `7927c1c5…` |
| `50473616647` | Rust | push | completed / success | `7927c1c5…` |
| `50473616636` | Display and PDF | push | completed / success | `7927c1c5…` |
| `50473616662` | Desktop | push | completed / success | `7927c1c5…` |

- **`50473618266` の3ジョブ**: すべて success。
  - ubuntu-24.04 は18工程すべて成功。
  - macos-15 と windows-2022 は12工程が成功し、6工程は Linux 専用のため skipped。
- **A2（差分の範囲）**: `git diff --stat b6baa91 7927c1c` に出るのは次の6ファイルだけで、許された範囲に収まる。
  - `crates/office-desktop/tauri.conf.json`、`tools/desktop_package.py`、`tools/beta_dist.py`、`tests/desktop/package.py`、`target/batch114/INSTRUCTIONS.md`、`RECORD.md`
  - `7927c1c..feab8e7` も、`WORKLOG.md`・`docs/BETA_GUIDE.md`・`target/batch114/` だけ。
  - `target/batch113/` には一切触れていない。
- **製品への変更**: 配布メタデータの3つ（版、`publisher`、`bundleVersion`）だけ。Cargo の版は `0.1.0` のまま。
- **`feab8e7` の push 実行**: Rust `50475325787`、Display and PDF `50475325765`、Desktop `50475325795` もすべて success。
- **A8（Mac の版）**: 二重に確かめた。
  - macOS ジョブの `python tests/desktop/package.py dist` の工程が success だった。ログでチェックアウトしたのは `7927c1c` で、この版の `package.py` は `CFBundleShortVersionString` と `CFBundleVersion` を assert する。
  - 判定側でも、取得した DMG から `Info.plist` だけを取り出して読んだ。値は `CFBundleShortVersionString` = `0.1.0-beta.1`、`CFBundleVersion` = `0.1.0.1`、`CFBundleIdentifier` = `jp.co.datavault.office`。
- **A9（既存の回帰）**: Linux ジョブの E2E・オフライン・画面寸法の工程は success。判定側で取得した `desktop-linux-evidence` は、共有ツリーの写しと全ファイル一致した。
  - 接続は AF_INET 758件で、すべて 127.0.0.1。外部は0件。
  - PDF 4件は、画面から作ったものと CLI 出力がバイト一致した。

### (2) 配布物・`SHA256SUMS.txt`・manifest の一致（A4）

判定側で `gh run download` した3つの成果物を使った。

| ファイル | バイト | SHA-256 |
|---|---|---|
| JKOffice-0.1.0-beta.1-windows-x64-setup.exe | 67,168,298 | `18bebe698f7f0aa44490d5d3eea1b6ff19ec93e91c6ee26835a155b91c2bc425` |
| JKOffice-0.1.0-beta.1-macos-aarch64.dmg | 84,987,468 | `db4a70147a1e5b8712ac73bbbc07162527368eef1c426e343c7b72cce1d9397d` |
| JKOffice-0.1.0-beta.1-linux-amd64.deb | 87,838,612 | `d74dd2abccc2a26952ae3e230c89aac5c681504ceb16cabb73912d76c6283a91` |
| JKOffice-0.1.0-beta.1-linux-x86_64.AppImage | 162,904,568 | `ad7e143712543b737897d8bbc56020fad2944b7a6beb346c87523672ec7620f2` |

- 4ファイルの大きさと SHA-256 は、各ジョブの `packages.json`、RECORD.md の表、DVT_HANDOFF の表と一致した。共有ツリーの `dist/` の4ファイルとはバイト一致した。
- 判定側で作った SHA256SUMS（4行、430 B、名前順）は、コミットの `target/batch114/SHA256SUMS.txt` と共有ツリーの `dist/SHA256SUMS.txt` にバイト一致した。
  - SHA-256 は `b64793d1…2a57b35`。
  - `sha256sum -c` は4件 OK で、終了コードは0。
- `dist.manifest.json` の5件は、名前・バイト・SHA-256・キー・URL・Content-Type・Content-Disposition・Cache-Control のすべてが、判定側の実測と指示書第4節の表に一致した。
  - `version` は `0.1.0-beta.1`、`commit` は `7927c1c`、`actions_run` は `50473618266`。
  - コミットのものと共有ツリーのものはバイト一致した。

### (3) 版・発行元・旧名（A5）

- **deb**: 判定側で取得した deb の `dpkg-deb --info` は、`Package: jk-office`、`Version: 0.1.0-beta.1`、`Architecture: amd64`、`Maintainer: 株式会社VAULT`。
  - control と md5sums に旧名（文書エディター・Office Editor・org.example）は0件。
  - `.desktop` の Name は「JKオフィス」で、MIME は3形式。
- **Windows の発行元**: NSIS のヘッダーを判定側で展開して確かめた。
  - アンインストール情報の `Publisher` に「株式会社VAULT」が入っている。
  - 「co」だけの文字列は0件。旧名も0件。
  - 第113の留意2は解消した。
- **Mac**: (1) の A8 に書いたとおり。
- **旧名**: CI の `installed.json` でも、4配布物とも旧名3種は0件。
- **dpkg の版の並び**: 指示書の主張を `dpkg --compare-versions` で確かめた。
  - `0.1.0-beta.1` は `0.1.0` より新しく、`0.1.1` は `0.1.0-beta.1` より新しく、`beta.10` は `beta.2` より新しい。
  - 「正式版は `0.1.1` 以上」という規則は正しい。

### (4) BETA_GUIDE・ZEN_HANDOFF・DVT_HANDOFF と指示書第3・4節（A7）

- **`docs/BETA_GUIDE.md`**: 第3節7の必須節がすべてある。
  - 入手URL、Windows の通し方、macOS の開き方、Linux のインストール、3OS の SHA-256 の確かめ方。
  - 確認中の項目、受け口3つ、更新のしかた。
  - 既知の制約: 署名なし、自動更新なし、Intel Mac・ARM は対象外。
- **macOS の開き方**: 指示書1の5のとおり。
  - 第一は「プライバシーとセキュリティ」→「このまま開く」。
  - 出ない場合や「壊れている」と出た場合は `xattr -dr com.apple.quarantine "/Applications/JKオフィス.app"`。
  - 「右クリックで開く」は macOS 15 では使えない、と明記している。
  - 第113の留意1は、案内文の側で解消した。
- **確認中の項目**: 案内文の3項目は、DVT_HANDOFF の差し替え文と一字一句同じ。
- **ZEN_HANDOFF**: 第3節9と第4節に一致する。
  - 5ファイル、キー `jkoffice/0.1.0-beta.1/<name>`、ヘッダー表、Cache-Control、上書き禁止、疎通の記録の依頼がある。
- **DVT_HANDOFF**: 第3節8に一致する。
  - 表（OS・形式・ファイル名・URL・大きさ・SHA-256）、SHA256SUMS へのリンク、「ベータ版（0.1.0-beta.1・未署名・検証中）」の文がある。
  - 未署名の注記と案内文へのリンク、受け口3つ、更新方針、確認中の項目の差し替え文がある。
  - 「載せないもの」の節（一般公開・正式版の表現、第113を OK と読める表現、内部ホスト名）もある。
- **矛盾**: 指示書との矛盾は見つからなかった。
- **WORKLOG**: 過去節（起点 `b6baa91` の 1,321,281 B）は、`feab8e7` の先頭とバイト一致した。第114-A 節が末尾に足されただけ。

### R2 と製品ページ（A3・A4・A6、ZEN と DVT の結果）

- **A3**（2026-12-19 10:52 UTC、`r2-probe.txt`）: 5つの URL が `HTTP/2 200` を返した。
  - バイナリ4件の `content-length` は、上の表と1バイト単位で一致した。
  - Content-Type と Content-Disposition（`attachment; filename="<名前>"`）は、第4節の表と完全一致した。
  - `SHA256SUMS.txt` は `text/plain; charset=utf-8`、430 B で、Content-Disposition は無い。
  - 5件とも `Cache-Control: public, max-age=31536000, immutable`。
- **A4**: 公開 URL から5ファイルを取り直した。
  - `sha256sum -c SHA256SUMS.txt` は4件 OK で、終了コードは0。`SHA256SUMS.txt` は4行。
  - 4ファイルは、CI の成果物とバイト一致した。
  - 公開版の `SHA256SUMS.txt` は、コミットのものとバイト一致した。
  - 公開 URL から取った deb の `dpkg-deb --info` も、上の (3) と同じ値だった。
- **A6**: Neon 決定書の固定コマンドを本番 HTML（200、126,175 B）で流した。
  - 5つの完全な URL と版 `0.1.0-beta.1` があり、終了コードは0。
  - 「入手とマニュアル」節には次が載っている。
    - 「ベータ版（0.1.0-beta.1・未署名・検証中）」の文
    - 4つの OS・形式、大きさ（バイト単位）、SHA-256（上の表と一致）、SHA256SUMS.txt へのリンク
    - AppImage の注記、署名の注記と案内文へのリンク
    - 更新方針（自動更新なし、原則金曜、取り直し）
  - 受け口は Issues・Discussions へのリンクとメール導線。案内文へのリンクは 200 を返し、リポジトリは公開で、Issues と Discussions はどちらも有効。
  - 「一般公開」「正式版」「dev-01」「/tank」は0件。
  - 第113は「独立判定は NG」と書かれ、OK とは読めない。

## 留意

### 実質（2件）

1. **ZEN と DVT の作業の記録がコミットに無い。**
   - ZEN の疎通の記録は、共有ツリーの `target/batch114/RECORD.md` に未コミットで追記されているだけ。追記の時刻は 10:46 UTC。
   - DVT の反映のコミット（またはデプロイ ID）と時刻は、どこにも記録されていない。DVT_HANDOFF の4節で頼んでいるもの。
   - 判定は判定側の実測だけで行ったので、合否には影響しない。
   - ただ、後から「どの時点で何が公開されたか」を辿れるように、次の記録コミットで RECORD の追記と DVT の反映 ID を入れることを勧める。
2. **Windows のインストーラーに `NSISdl.dll` が入っている（第113の留意5から継続）。**
   - WebView2 が無い Windows では、インストール時に通信が要る可能性がある。
   - 案内文の「管理者の権限は要りません」と合わせて、114-B の mtw061 で、WebView2 の有無とインストールの通り方を確かめること。

### 文言のみ（3件、新しいバッチは作らない）

1. 案内文に「SmartScreen」という語が無い。
   - Windows の通し方（「詳細情報」→「実行」）は書かれている。
   - 固定コマンド7の `grep -E` は、ほかの語に当たって成功する。
2. 製品ページの「確認中の項目」が、案内文と一字一句は同じでない。
   - 違いは「既存のオフィス形式」→「既存オフィス形式」、「外部のファイル形式との互換性」→「外部ファイル形式の互換性」と、空白の有無。
   - 意味は同じ。
3. 案内文のメールの件名が「帳場」になっている。
   - 製品名は「JKオフィス」。製品ページのメール導線にも、件名「【帳場】…」と「【JKオフィス】…」の2種類がある。

### 以前の留意の行き先

- 第113の留意1（Mac の開き方）は、案内文で解消した。
- 第113の留意2（発行元「co」）は、deb と NSIS の両方で解消した。
- 第113の留意5（`NSISdl.dll`）は、上の実質2のとおり 114-B へ送る。
- 第113そのものは NG（保留）のまま。この判定は第113に触れない。

## 確認していない範囲

- 3OS の実機でのインストールと起動。114-B の範囲で、mtw061、オフィス Mac、Linux 実機が対象。
  - ZEN の Mac・Linux の先行確認は未コミットの記録で、判定の根拠にしていない。
- `r2.dev` の公開 URL が無効であること。判定側はその URL を知らない。
- 製品ページの見た目（ブラウザーでの表示）。HTML の内容だけを確かめた。
- macOS と Windows での SHA-256 の確かめ方の手順そのもの（PowerShell の `Get-FileHash`、`shasum`）。
- dev-01 での全回帰とビルド。指示書第1層1で禁じられている。

## 第114-B の門の状態（判定時点）

**閉じている。** この判定（114-A の OK）で、身内への案内送付と配布開始はまだ認められない。

Neon 決定書の第2層B と第6節では、114-B の通過に次の2つが要る。どちらも判定時点で満たしていない。

1. **第113の再判定 OK**: 第113は NG（保留）のまま（`4d66bad`）。残件2項目（日本語入力の変換中の表示、未保存で閉じるときの確認）の現地記録と、独立再判定が要る。
2. **3OS の実機照合の記録**:
   - mtw061（Windows）は未実施。
   - オフィス Mac と Linux は、ZEN の先行確認が共有ツリーの未コミットの記録にあるだけで、判定の根拠にしていない。

114-B の判定では、上の2つの記録に加えて、留意の実質2（`NSISdl.dll` と WebView2）も見る。
