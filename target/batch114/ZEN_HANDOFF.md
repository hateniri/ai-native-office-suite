# R2 配置の引き渡し（第114-A、ZEN 宛て）

- 置くファイル: dev-01 の `/tank/userdata/projects/ai-native-office-suite/target/batch114/dist/` の5ファイル（それ以外は置かない）
- ファイルの一覧・大きさ・SHA-256・ヘッダー: 同じ場所の `dist.manifest.json`（`objects` の5件）
- 版: `0.1.0-beta.1`、コミット `7927c1c5217e739b8fc73600c2b9ec1457729140`、Actions 実行 `50473618266`

## 決まっていること（Neon 決定4、指示書第4節）

- バケット: 新規 `datavault-public-downloads`（`uphash-public-downloads` は使わない）。`r2.dev` の公開 URL は無効のまま。
- 公開ドメイン: `dl.datavault.co.jp` を R2 のカスタムドメインとして接続。
- キー: `jkoffice/0.1.0-beta.1/<ファイル名>`
- ヘッダー（`dist.manifest.json` の `content_type`・`content_disposition`・`cache_control` と同じ）:

| ファイル | Content-Type | Content-Disposition |
|---|---|---|
| `.exe` | `application/vnd.microsoft.portable-executable` | `attachment; filename="<名前>"` |
| `.dmg` | `application/x-apple-diskimage` | `attachment; filename="<名前>"` |
| `.deb` | `application/vnd.debian.binary-package` | `attachment; filename="<名前>"` |
| `.AppImage` | `application/octet-stream` | `attachment; filename="<名前>"` |
| `SHA256SUMS.txt` | `text/plain; charset=utf-8` | 付けない |

  5件とも `Cache-Control: public, max-age=31536000, immutable`。
- 一度置いた版のキーは上書きしない。直すときは版を `0.1.0-beta.2` に上げて新しいパスに置く。

## 置いた後に記録してほしいこと（`target/batch114/` に追記）

1. 5つの URL への `curl -fsSI` の結果（状態・`content-length`・`content-type`・`content-disposition`）。`content-length` は `dist.manifest.json` の `bytes` と一致すること。
2. 5つを公開 URL からダウンロードし直して `sha256sum -c SHA256SUMS.txt` が4件 OK、`SHA256SUMS.txt` が4行であること。
3. 終わったら DVT へ「疎通確認済み」と伝える（DVT はその後に本番反映する）。
