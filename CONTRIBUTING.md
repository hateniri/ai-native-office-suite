# 参加の手引き

このプロジェクトは、日本向けのAIネイティブなオフィススイートを、ゆっくりと綺麗に作る長期プロジェクトです。短期の進捗量よりも、一年後に本当に使いやすいことと、初めて来た人が迷わず参加できることを優先します。

## 最初に読むもの

1. README.md（全体像）
2. docs/REQUIREMENTS.md（要件）
3. docs/FORMAT_SPEC.md など docs/ の別紙（仕様の正本）
4. docs/DECISIONS.md（決定と理由の台帳）

## 開発の流れ

- 仕様に無いことを作る前に、まず issue で相談してください。仕様と実装が食い違う場合は、どちらが正かを決定台帳で判断します
- 変更は小さく刻み、理由をコミットメッセージと PR に書いてください
- テストは仕様の一部です。読み書きの往復（読んで書いても壊れないこと）と、知らない要素を消さないことが、このプロジェクトの根幹の約束です

## ビルドとテスト

提出前に `cargo test` を実行する環境には、Python 3 と Poppler の `pdftotext`（Debian・Ubuntu では `poppler-utils`）を用意してください。office-pdf の試験で生成した PDF の本文を読み戻すために使います。

    cargo test
    cargo fmt --check
    cargo clippy

## ライセンス

Apache License 2.0
