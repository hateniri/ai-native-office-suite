# 第114-A バッチ指示書（配布物作成・R2配置準備・製品ページ掲載準備）

- 作成: 2026-12-19、Claude（設計・意思決定側）。Neon 決定書 `target/BATCH114_NEON_20261219.md` を正とし、下の「Neon 決定への補正」だけを加えた。
- 実装担当: Claude Code（Codex 使用不可の期間。Neon 決定5）。判定は別セッションの独立チェッカーが一次証跡だけで行う。
- 第113は判定 NG のまま分離する。第113のファイル・判定・`target/batch113/` には触れない。

## 1. Neon 決定への補正（反論ではなく、実測に合わせた具体化）

Neon 決定の骨格（114-A／114-B の分割、`0.1.0-beta.N`、ファイル名規則、deb 正本＋AppImage 併記、`datavault-public-downloads`＋`dl.datavault.co.jp`、チェッカー分離）はそのまま採る。次の5点だけを補正する。

1. **作る版の起点**: Neon は「チェッカーOK済みの最新版」から作るとしているが、デスクトップ版でチェッカー OK の版は無い（第112はデスクトップ未完成、第113は NG）。
   - 起点は origin/main `b6baa91` とする。製品は第113判定が測った `cd0c81c` と同じで（差分は `docs/` だけ）、判定書は「製品の欠陥は見つかっていない。NG は Mac 現地記録が無いことだけ」としている。
   - 第114-A で製品に入れる変更は、下の2〜4（配布メタデータ）だけ。画面・コア・API には触れない。
2. **版番号は `tauri.conf.json` だけを変える**: `version` を `0.1.0-beta.1` にする。Cargo の版（`0.1.0`）は変えない。利用者に見えず、変えると `Cargo.lock` が動いて `--locked` のビルドに影響するため。
   - **deb の版の並び**: tauri-bundler 2.11.0（tauri-cli 2.13.0 が使う）は deb の `Version:` に版文字列をそのまま書く。dpkg は `0.1.0-beta.1` を「0.1.0 のリビジョン beta.1」と読み、`0.1.0` より新しいと判断する。
   - 規則として、**ベータの後の正式版は `0.1.1` 以上にし、`0.1.0` は使わない**。これで deb・NSIS（semver 比較）・Mac のどれでも新しい版が新しく並ぶ。`beta.2`→`beta.10` の並びは dpkg でも正しい。
3. **Mac の `CFBundleVersion` を数字にする**: tauri-bundler は既定で `CFBundleVersion` にも `0.1.0-beta.1` を書く。Apple の規定は数字と点だけなので、`bundle.macOS.bundleVersion` を `0.1.0.N`（beta.1 なら `0.1.0.1`）にする。表示用の `CFBundleShortVersionString` は `0.1.0-beta.1` のまま。
4. **発行元を設定する（第113判定の留意2）**: `publisher` が無いため deb の `Maintainer` と Windows のアプリ一覧の発行元が「co」になっている。`bundle.publisher` を `株式会社VAULT`（製品ページの会社名）にする。mtw061 の現地確認（114-B）より前に直す必要がある。
5. **Mac の回避手順**: Neon 決定7の「右クリックから開く」は macOS 15 では回避にならない（macOS 15 で廃止）。また判定書の留意1のとおり、配布物はリンカーの ad-hoc 署名だけで、ダウンロードすると「壊れているため開けません」と出る見込みがある。
   - 案内文の手順は、`docs/DESKTOP_CHECK.md`（`b6baa91`）と同じく「システム設定 → プライバシーとセキュリティ →『このまま開く』」を第一とし、それで出ない・「壊れている」と出る場合は `xattr -dr com.apple.quarantine "/Applications/JKオフィス.app"` とする。
   - 114-B の実機照合の手順3も、これに読み替える。

ほかに、Neon 決定の「SHA256SUMS は CI のパッケージング後処理または R2 前処理で作る」は、**3つのジョブの成果物を dev-01 で集めてから作る**に決める（1つのジョブでは4ファイルが揃わないため）。各ジョブの `packages.json`（ジョブ内で計算した大きさと SHA-256）と照合してから書く。

## 2. 分担

| 作業 | 担当 |
|---|---|
| リポジトリの整備（1の2〜4、正規ファイル名、SHA256SUMS の仕組み） | Claude Code |
| Desktop workflow の `workflow_dispatch` 実行と成功確認 | Claude Code |
| 成果物の dev-01 への取得と実測（大きさ・SHA-256・deb のメタデータ）、`target/batch114/dist/` に正規名で揃える | Claude Code |
| ベータ案内文（`docs/BETA_GUIDE.md`） | Claude Code |
| 製品ページ掲載のための DVT 向け申し送り（`target/batch114/DVT_HANDOFF.md`） | Claude Code |
| R2 バケット作成、`dl.datavault.co.jp` の接続、5ファイルのアップロードとヘッダー設定、公開 URL の疎通確認 | ZEN（Muse、Cloudflare トークンを持つ側） |
| 製品ページの編集と本番反映 | サイト担当 DVT チャット |
| 114-A の判定 | 独立チェッカー（別セッション） |
| mtw061 の現地確認、第113残件2項目 | 翔太さん（114-B） |

## 3. 範囲（第114-A、上から順に）

1. **配布メタデータ**: `crates/office-desktop/tauri.conf.json` に、版 `0.1.0-beta.1`、`bundle.publisher` `株式会社VAULT`、`bundle.macOS.bundleVersion` `0.1.0.1` を入れる。
2. **正規ファイル名**: `tools/desktop_package.py` が次の名前で出力する。規則 `JKOffice-<version>-<os>-<arch>[-setup].<ext>`。対応の無いホストや形式では失敗させる。
   - `x86_64-pc-windows-msvc` の nsis → `JKOffice-<v>-windows-x64-setup.exe`
   - `aarch64-apple-darwin` の dmg → `JKOffice-<v>-macos-aarch64.dmg`
   - `x86_64-unknown-linux-gnu` の deb → `JKOffice-<v>-linux-amd64.deb`、appimage → `JKOffice-<v>-linux-x86_64.AppImage`
3. **配布物の検査を足す**: `tests/desktop/package.py` で、deb の `Version` が `tauri.conf.json` の版と一致し、`Maintainer` が `株式会社VAULT` であること、Mac の `CFBundleShortVersionString`・`CFBundleVersion` が上の値であることを確かめる。
4. **集約の道具**: `tools/beta_dist.py` を新設する。3つの成果物フォルダーから4ファイルを集め、各 `packages.json` の大きさと SHA-256 と照合し、名前が規則どおりの4つちょうどであることを確かめてから、出力先に次を書く。
   - 4ファイル（正規名）
   - `SHA256SUMS.txt`（`sha256sum` の標準形式 `<hash>␣␣<name>`、4行、名前順）
   - 出力先の隣に `<出力先名>.manifest.json`（R2 に置く5ファイルと混ざらないよう、出力先の外に書く。版・起点コミット・Actions の実行 ID・各ファイルの名前・大きさ・SHA-256・R2 に付ける `Content-Type` と `Content-Disposition`・公開 URL）
5. **CI**: 変更を main に push し、Desktop workflow を `workflow_dispatch` で実行する。3ジョブとも success であること。
6. **取得と実測**: 成果物を dev-01 に取得し、`tools/beta_dist.py` で `target/batch114/dist/` に揃える。`sha256sum -c`、`dpkg-deb --info`、大きさを記録する。
7. **ベータ案内文**: `docs/BETA_GUIDE.md`。必須の節は「入手URL」「Windows の SmartScreen の通し方」「macOS の開き方（1の5）」「Linux のインストール」「SHA-256 の確かめ方（3OS）」「確認中の項目」「受け口3つ」「更新のしかた」「既知の制約（署名なし・自動更新なし・Mac は Apple Silicon のみ・Windows は x64 のみ）」。
   - 「確認中の項目」は、DVT 申し送りで製品ページに載せる文と同じ文にする。
8. **DVT 申し送り**: `target/batch114/DVT_HANDOFF.md`。入手節に載せる表（OS・形式・ファイル名・URL・大きさ・SHA-256）、`SHA256SUMS.txt` へのリンク、版と「ベータ版（0.1.0-beta.1・未署名・検証中）」の明記、未署名の注記と案内文へのリンク、受け口3つ、更新方針、確認中の項目の差し替え文。
9. **ZEN への引き渡し**: `target/batch114/ZEN_HANDOFF.md`。`target/batch114/dist/` の5ファイル、R2 のキー（`jkoffice/0.1.0-beta.1/<name>`）とヘッダー、上書き禁止の規則、ZEN が実施後に記録してほしい疎通の実測。

## 4. R2 オブジェクトのヘッダー（Neon 決定4を一つに確定）

| ファイル | Content-Type | Content-Disposition |
|---|---|---|
| `.exe` | `application/vnd.microsoft.portable-executable` | `attachment; filename="<name>"` |
| `.dmg` | `application/x-apple-diskimage` | `attachment; filename="<name>"` |
| `.deb` | `application/vnd.debian.binary-package` | `attachment; filename="<name>"` |
| `.AppImage` | `application/octet-stream` | `attachment; filename="<name>"` |
| `SHA256SUMS.txt` | `text/plain; charset=utf-8` | 付けない |

5ファイルとも `Cache-Control: public, max-age=31536000, immutable` を付ける（版ごとのパスは上書きしないため）。

## 5. 受け入れ条件

### 第1層　環境前提
1. ビルドは GitHub Actions の Desktop workflow だけで行う。dev-01 ではビルド・全回帰・大きな展開をしない。dev-01 で行うのは成果物の取得・ハッシュ計算・`dpkg-deb --info`・文書作成だけで、それも1分負荷16以下を確かめてから始める。
2. Cloudflare の作業（R2・DNS）は ZEN 側が行う。製品ページの本番反映は DVT が行う。
3. 3OS とも署名・公証なし。SmartScreen と Gatekeeper の警告は想定どおりで、不合格の理由にしない。
4. 実装は Claude Code、判定は別セッションの独立チェッカー。

### 第2層　固定検証と期待する結果
Neon 決定書 第2層A の1〜7をそのまま使う。次を補う。

- **A2（CI）**: `headSha` は、本書の範囲1〜4を入れた main のコミットと一致すること。そのコミットと `b6baa91` の差分が、`crates/office-desktop/tauri.conf.json`・`tools/`・`tests/desktop/package.py`・`docs/BETA_GUIDE.md`・`WORKLOG.md`・`target/batch114/` に限られることを `git diff --stat b6baa91 <headSha>` で示す。
- **A3（R2 のヘッダー）**: 第4節の表と完全一致すること。
- **A4（SHA-256）**: `SHA256SUMS.txt` の4行が、3ジョブそれぞれの `packages.json` の SHA-256 と一致すること。
- **A5（deb）**: `dpkg-deb --info` の出力が `Package: jk-office`、`Version: 0.1.0-beta.1`、`Architecture: amd64`、`Maintainer: 株式会社VAULT` であること。
- **A8（Mac の版、追加）**: CI の `tests/desktop/package.py` が DMG の `CFBundleShortVersionString` `0.1.0-beta.1` と `CFBundleVersion` `0.1.0.1` を確かめて成功していること（Desktop 実行のログ）。
- **A9（既存の回帰）**: Desktop workflow の Linux ジョブで、既存の E2E・オフライン・画面寸法の工程が成功していること（製品の挙動を変えていない証跡）。

第2層B（114-B）は Neon 決定書のとおり。手順3の Mac は本書1の5に読み替える。

### 第3層　明示的な対象外
Neon 決定書 第3層の1〜6に加えて:
- R2・DNS・製品ページの作業そのもの（ZEN と DVT の担当。114-A の判定では結果だけを見る）。
- Cargo の版の変更、画面・コア・API の変更。
- 第113の残件と第113の記録。
- 耐久・ストレステスト専用バッチ。

## 6. 記録
- 進行と詰まりは `target/batch114/RECORD.md` に時刻つきで書く。
- 完了時は WORKLOG に第114-A 節を足す（過去節は変えない）。
