# 第1バッチ実装指示書: 形式と読み書きコア（Rust）

発行: ZEN（設計・検証） / 実装: Codex（dev-01 の見える tmux） / レビュー・テスト: Claude Code
正の文書: FORMAT_SPEC.md（別紙1）が規範。この指示書と別紙が食い違う場合は別紙が勝ち、食い違いは作業報告に書くこと。

## ゴール

.jmd／.jsheet／.jslide の3形式について、「ファイルを読み、モデルに載せ、決定的に書き戻す」が実際に動く Rust ライブラリを作る。UI も MCP もこのバッチには入れない。縦に薄く、読み書きだけを本物にする。

## 成果物

- GitHub リポジトリ（Private で開始）: hateniri/ai-native-office-suite
  - ローカル配置: dev-01 の ~/projects/ai-native-office-suite（実体は /tank 側になる既存の作法どおり）
- Cargo ワークスペース
  - crates/office-core: ライブラリ本体
  - crates/office-inspect: 動作確認用の小さな CLI（ファイルパスを受け取り、形式、題名、ID、content_hash、ブロック数などを表示する）
- LICENSE: プロジェクトフォルダにある Apache License 2.0 のテキストをそのまま置く
- README.md: 概要、ビルドとテストの方法、形式の簡単な説明
- .github/workflows/test.yml: cargo test と cargo fmt --check と clippy を回す最小の CI

## 実装範囲（FORMAT_SPEC の該当節）

1. 共通モデル（9.1）
   - Meta、Block、Inline を別紙の構造で定義する
   - 未知要素の保持は必須: 各構造体に #[serde(flatten)] の extra を持たせ、未知ブロックは生の値を保持する型で受ける。読んで書いたら未知要素が消えないこと
   - ID は ULID（ulid クレート。生成は単調になる形を使う）
2. .jsheet／.jslide（JSON 形式）
   - load: JSON を読み、format、format_version、id の基本検査を行う。不正な入力には位置の分かるエラーを返す
   - save: 決定的直列化。フィールドの並びは構造体の定義順で固定し、serde_json の preserve_order は有効にしない。同じモデルからは常に同じバイト列が出ること
   - format_version の扱い: 現行と直前 major は読める。それより古いもの、未知の新しい major は明確なエラーにする
3. .jmd（Markdown 形式）
   - フロントマター（YAML）を Meta として読む
   - 本文は comrak を土台にし、別紙 3.3 の拡張（ブロック属性 {.class #id key=value}、ルビ {漢字|かんじ}、カスタムディレクティブ :::）を AST の後処理でブロックモデルに載せる。フルスクラッチのパーサは書かない
   - 対応する構文は、見出し、段落、箇条書き、表、引用、コードブロック、脚注まで。範囲外の構文はエラーにせず、未知ブロックとして生のまま保持する
   - 書き戻し: 対応構文については決定的に出力する。ユーザーの元の .jmd を comrak で再直列化して上書きする形にはしない（モデル経由の自前シリアライザで出す）
4. パッケージ判別（1.8）
   - バイト列の先頭を見て、単体テキストか ZIP パッケージかを判別する。ZIP の場合は中の主ファイルを読んで同じモデルに載せる。書き出しは単体テキストのみでよい（パッケージ書き出しは次バッチ）
5. API（9.2 の最小面）
   - load(bytes)、save(doc, mode)、content_hash(doc)（正規化バイト列の SHA-256）、validate(doc)（基本検査: 必須項目、ID の重複、シートの列定義と行の整合。Issue は位置つきで返す）
   - migrate は「直前 major からの移行」の枠だけ作り、中身は現行同士の無変換でよい
6. テストとフィクスチャ
   - tests/fixtures に、別紙の例から作った .jmd／.jsheet／.jslide のサンプルを置く（日本語の実文で作ること。週次報告書、請求書のシート、提案スライド相当）
   - 往復テスト: load → save → load → save で、2回目の save が1回目とバイト一致すること
   - 未知要素テスト: 未知の項目と未知ブロックを含む入力が、往復で欠落しないこと
   - ハッシュ安定テスト: 同じ入力からは常に同じ content_hash が出ること
   - エラーテスト: 壊れた JSON、版が古すぎるファイル、format 不一致が、位置の分かるエラーになること

## 使うクレートの指定（RESEARCH_2026-11.md の結論）

- serde / serde_json（preserve_order は使わない）、ulid、sha2、zip、comrak、yaml 系は comrak のフロントマター機能か serde_yaml 系で統一する
- バージョンは Cargo.lock をコミットして固定する。新しいクレートを足す場合は理由を作業報告に1行書く

## 進め方

- 小さいコミットで進め、区切りごとに push する。作業の進みは repo 内の WORKLOG.md に、日時、やったこと、テスト結果の数字を追記する
- 途中で別紙の規定が不足・矛盾していたら、勝手に決めず WORKLOG.md の「要確認」に書いて先へ進める（止まらないこと）
- 完了条件は下の受け入れ条件の全てを満たし、ZEN の検証で再現できること

## 受け入れ条件（ZEN が検証する）

1. cargo test が全件通る（件数を報告すること）
2. cargo fmt --check と cargo clippy が警告なしで通る
3. office-inspect で3形式のフィクスチャ全てが読め、形式・題名・ID・content_hash が表示される
4. 往復テストでバイト一致が成立している（テストで担保）
5. 未知要素が往復で保持される（テストで担保）
6. GitHub に push 済みで、CI が通っている
