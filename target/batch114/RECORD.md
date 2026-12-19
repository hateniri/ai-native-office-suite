# 第114-A 記録（Claude Code、実装担当）

- 2026-12-19 指示書 `target/batch114/INSTRUCTIONS.md` を作成。Neon 決定を正とし、実測に合わせた補正5点（起点 `b6baa91`、版は tauri.conf.json だけ・正式版は 0.1.1 以上、Mac の CFBundleVersion を 0.1.0.1、発行元「株式会社VAULT」、Mac は macOS 15 の開き方）を加えた。
- 2026-12-19 範囲1〜4を専用クローン `/tank/userdata/codex-tmp/batch114-source` で実装。`tools/beta_dist.py` は手元の仮ファイルで、正常時の SHA256SUMS（`sha256sum -c` で4件 OK）、出力先が空でないときの拒否、1ジョブ欠けたときの拒否を確かめた。
