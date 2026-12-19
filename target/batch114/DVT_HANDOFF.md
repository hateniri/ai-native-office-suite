# 製品ページ掲載の申し送り（第114-A、サイト担当 DVT チャット宛て）

- 対象ページ: https://datavault.co.jp/products/office （Cloudflare Pages `sovereign`）
- 掲載するのは「10 入手とマニュアル」節（`#get`）へのダウンロード導線と、「05 確認中の項目」節の差し替え。
- 前提: ファイルは ZEN 側が R2（`https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/`）へ置く。**ZEN の疎通確認（5つの URL が 200）が済んでから本番へ反映してください。** 先に反映すると、リンク切れのページが公開されます。
- 版: `0.1.0-beta.1`（2026-12-19 作成。Actions 実行 `50473618266`、コミット `7927c1c`）

## 1. 入手節に載せる内容

見出しのすぐ下に、次の一文を必ず入れる（第114-B が終わるまで外さない）。

> ベータ版（0.1.0-beta.1・未署名・検証中）。社内・身内の方向けの試用版です。

表（リンクは完全な URL のまま。独立チェッカーが本番 HTML に完全一致の URL があるかで確かめます）:

| OS | 形式 | ファイル | 大きさ | SHA-256 |
|---|---|---|---|---|
| Windows（64ビット：x64） | インストーラー | [JKOffice-0.1.0-beta.1-windows-x64-setup.exe](https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/JKOffice-0.1.0-beta.1-windows-x64-setup.exe) | 67,168,298 バイト（約 67 MB） | `18bebe698f7f0aa44490d5d3eea1b6ff19ec93e91c6ee26835a155b91c2bc425` |
| Mac（Apple シリコン） | DMG | [JKOffice-0.1.0-beta.1-macos-aarch64.dmg](https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/JKOffice-0.1.0-beta.1-macos-aarch64.dmg) | 84,987,468 バイト（約 85 MB） | `db4a70147a1e5b8712ac73bbbc07162527368eef1c426e343c7b72cce1d9397d` |
| Linux（Ubuntu／Debian 系・推奨） | deb | [JKOffice-0.1.0-beta.1-linux-amd64.deb](https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/JKOffice-0.1.0-beta.1-linux-amd64.deb) | 87,838,612 バイト（約 88 MB） | `d74dd2abccc2a26952ae3e230c89aac5c681504ceb16cabb73912d76c6283a91` |
| Linux（そのほか・補助） | AppImage | [JKOffice-0.1.0-beta.1-linux-x86_64.AppImage](https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/JKOffice-0.1.0-beta.1-linux-x86_64.AppImage) | 162,904,568 バイト（約 163 MB） | `ad7e143712543b737897d8bbc56020fad2944b7a6beb346c87523672ec7620f2` |

- 表の下に「SHA-256 の一覧: [SHA256SUMS.txt](https://dl.datavault.co.jp/jkoffice/0.1.0-beta.1/SHA256SUMS.txt)」を置く。
- AppImage の行か直下に1行: 「AppImage は実行の許可が必要です。ファイルの関連付けは自動では行われません。」

表の下に置く注記（文言はこのまま、または意味を変えずに整えてよい）:

- **署名について**: このベータ版は署名・公証をしていません。Windows では「Windows によって PC が保護されました」、Mac では「開けません」などの警告が最初に出ます。開き方は [ベータ版のご案内](https://github.com/hateniri/ai-native-office-suite/blob/main/docs/BETA_GUIDE.md) に書いています。
- **更新について**: 自動更新はありません。新しい版は原則として金曜にこのページへ載せます（`0.1.0-beta.2`、`0.1.0-beta.3` …）。ページから新しいファイルを取り直してインストールしてください。作った文書はそのまま使えます。
- **ご意見・不具合・質問**: 不具合と要望は [GitHub Issues](https://github.com/hateniri/ai-native-office-suite/issues)、質問と相談は [GitHub Discussions](https://github.com/hateniri/ai-native-office-suite/discussions)、GitHub のアカウントが無い方は既存のメール導線（info@datavault.co.jp）へ。

## 2. 「05 確認中の項目」の差し替え

今の「02 デスクトップ版（第113）の確定」を次に替える（01 の外部ファイル形式はそのまま）。ベータ案内文の同じ節と同じ文です。

1. **外部のファイル形式との互換性**: 既存のオフィス形式の読み書きと、PDF 署名の流れの細部を確認中です。
2. **デスクトップ版の実機での確認**: Mac での日本語入力の変換中の表示と、保存していない文書を閉じるときの確認は、実機での確認を待っています。Windows の実機でのインストールと起動も確認中です。
3. **画面の拡大率が高い環境（高 DPI）での表示**: まだ確認していません。

## 3. 載せないもの

- 「一般公開」「正式版」と読める表現。対象は社内・身内（10人以内）。
- 第113の判定を OK と読める表現（第113は NG のまま）。
- dev-01 などの内部のホスト名・パス。

## 4. 反映後に知らせてほしいこと

反映したコミット（またはデプロイ ID）と時刻。独立チェッカーは本番 HTML を取得して、5つの完全な URL・版番号・注記・受け口3つ・更新方針があるかを確かめます。
