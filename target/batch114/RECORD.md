# 第114-A 記録（Claude Code、実装担当）

- 2026-12-19 指示書 `target/batch114/INSTRUCTIONS.md` を作成。Neon 決定を正とし、実測に合わせた補正5点（起点 `b6baa91`、版は tauri.conf.json だけ・正式版は 0.1.1 以上、Mac の CFBundleVersion を 0.1.0.1、発行元「株式会社VAULT」、Mac は macOS 15 の開き方）を加えた。
- 2026-12-19 範囲1〜4を専用クローン `/tank/userdata/codex-tmp/batch114-source` で実装。`tools/beta_dist.py` は手元の仮ファイルで、正常時の SHA256SUMS（`sha256sum -c` で4件 OK）、出力先が空でないときの拒否、1ジョブ欠けたときの拒否を確かめた。
- 2026-12-19 10:00 UTC コミット `7927c1c` を main へ push。Desktop を `workflow_dispatch` で実行（`50473618266`）。3ジョブとも success（Linux は E2E・オフライン・画面寸法まで全工程 success）。同じコミットの push 実行 Rust `50473616647`・Display and PDF `50473616636`・Desktop `50473616662` も success。
- 2026-12-19 10:16 UTC 1分負荷 15.75 を確かめてから、成果物を dev-01 に取得し `tools/beta_dist.py` で `target/batch114/dist/` に揃えた（取得は負荷 14.63、集約は負荷 19.6 で一度止めて16未満まで待った）。
  - `sha256sum -c SHA256SUMS.txt` は4件 OK、`SHA256SUMS.txt` は4行。各ジョブの `packages.json` と大きさ・SHA-256 が一致。
  - `dpkg-deb --info`: `Package: jk-office`、`Version: 0.1.0-beta.1`、`Architecture: amd64`、`Maintainer: 株式会社VAULT`。
  - Mac の版（`CFBundleShortVersionString` 0.1.0-beta.1、`CFBundleVersion` 0.1.0.1）は macOS ジョブの `tests/desktop/package.py` の成功で確認。
  - 4配布物とも旧名（文書エディター・Office Editor・org.example）0件（各 `installed.json`）。
- 2026-12-19 `docs/BETA_GUIDE.md`、`target/batch114/DVT_HANDOFF.md`、`target/batch114/ZEN_HANDOFF.md` を作成。

| ファイル | バイト | SHA-256 |
|---|---|---|
| JKOffice-0.1.0-beta.1-windows-x64-setup.exe | 67,168,298 | 18bebe698f7f0aa44490d5d3eea1b6ff19ec93e91c6ee26835a155b91c2bc425 |
| JKOffice-0.1.0-beta.1-macos-aarch64.dmg | 84,987,468 | db4a70147a1e5b8712ac73bbbc07162527368eef1c426e343c7b72cce1d9397d |
| JKOffice-0.1.0-beta.1-linux-amd64.deb | 87,838,612 | d74dd2abccc2a26952ae3e230c89aac5c681504ceb16cabb73912d76c6283a91 |
| JKOffice-0.1.0-beta.1-linux-x86_64.AppImage | 162,904,568 | ad7e143712543b737897d8bbc56020fad2944b7a6beb346c87523672ec7620f2 |

## 状態（2026-12-19）
- Claude Code 担当分（指示書第3節の範囲1〜9）は完了。
- 残り: ZEN の R2 配置と疎通確認 → DVT の製品ページ反映 → 独立チェッカーの 114-A 判定。
- 114-B（実機照合・配布開始）は、第113の再判定 OK と mtw061 の現地確認待ち。
