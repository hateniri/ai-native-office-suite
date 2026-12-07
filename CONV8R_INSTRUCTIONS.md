# CONV-8R 指示書: 独立チェック NG の修正（版の扱いを本体の共通版モデルに揃える）

CONV-8（コミット 221717a）の独立チェックは **NG** だった。ブランチ単体の実装（移行の完全性、全コーパスの数値、決定性）は全項目合格だが、本体（origin/main）との競合に実害のある欠陥が2件ある。本バッチはその修正だけを行う。新機能は追加しない。

## チェッカーの再現した欠陥（正本はリポジトリ外の CONV8_CHECK_REPORT_2026-12-07.md、要旨は以下）

**欠陥1: main に取り込むと、パッケージ（ZIP）保存した .jsheet が自分で読み戻せなくなる**
- CONV-8 はシート本体の書き出しだけを `write_sheet_version` で "1.1" に固定し、全形式共通の `Version` の書き出しと `CURRENT_VERSION` は "1.0" のままにした
- main の `package::write` は manifest の format_version を共通の `Version` から書くため "1.0" になり、本体の "1.1" と食い違う
- 再現: `git merge-tree --write-tree HEAD bd39e5f` で合成（衝突3ファイルは main 側を採用）し、`invoice.jsheet` を `SaveMode::Package` で保存して load すると `format or version differs from manifest` で失敗する。検証用テストは dev-01 の `target/conv8-check/merge/crates/office-core/tests/zz_merge_probe.rs` にある

**欠陥2: 本体と同じ関数への変更が報告されず、新しい文字上の衝突が3件できた**
- 対象: `crates/office-core/src/lib.rs`（migrate）、`src/edit/structured.rs`（checked_json_model / checked_json_save）、`tests/codec.rs`
- main は migrate を `migration.rs` に移し、「新しい minor から旧い版へは移行しない」＋共通の CURRENT_VERSION を前提に設計している。着手前確認でこの設計を把握していたなら、同じ関数の変更は競合として報告すべきだった

**あわせて直す既存の不整合**: このブランチの migrate は、新しい minor（例 1.42）のファイルを 1.1 に下げてしまう。main はこれを禁止している

## 修正の方針
1. **版は全形式共通の単一の版に統一する**: `CURRENT_VERSION` を "1.1" とし、シート本体・共通の Version の書き出し・パッケージの manifest がすべて同じ値を使う形にする。`write_sheet_version` のような形式ごとの特別扱いは廃止する。.jmd・.jslide も共通版に従う（内容の変更ではなく版の表示の統一）
2. **移行規則を本体に合わせる**: 自分より新しい版のファイルは移行で下げない（本体の migration.rs の規則と同じにする）。移行処理の置き場所と形も、本体と無用な文字上の衝突が減るよう、本体の構成に寄せる
3. **structured.rs と codec.rs の重なり**: 本体側の変更と意味が衝突しないか1件ずつ確認し、結果を報告する。意味の衝突があれば無理に進めず報告して止まる

## 受入基準
- チェッカーの再現手順（merge-tree 合成＋パッケージ保存→読込）が成功する。自分でも同等の再現テストを作って確認すること
- CONV-8 の受入基準がすべて維持される: 全コーパスの数値（922件など）が不変、移行の完全性（旧保存版の全項目一致と往復バイト一致）、新しい出力に暫定キー0件、決定性（98ファイルのバイト一致）
- 1.0 で書かれた既存ファイルが読め、再保存で共通版 1.1 になること。新しい版（例 1.42）のファイルを移行で下げないこと（エラーになること）をテストで固定する
- テスト全件成功（office-mcp の期限テストの負荷性の失敗は、単独再実行で成功を確認すれば可とし、その旨を記録する）。fmt 差分0、Clippy 警告0
- WORKLOG に、欠陥1・2の内容と、着手前確認で本体の移行設計を把握しながら報告しなかった経緯を、正直に記録すること
- 作業はこの worktree の中だけ。本体側の作業ツリーには触らない

## 進め方
- 完了したら、再現テストの結果と受入基準の照合結果を報告し、WORKLOG.md への記録と、コミットと push まで行う
