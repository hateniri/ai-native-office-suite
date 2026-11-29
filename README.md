# AI Native Office Suite (working title)

日本向けAIネイティブオフィススイート。Microsoft Office に依存せず、MCP を境界に人間と AI が同じコアを操作する、完全無料のオープンソースソフトウェア。

仕様と決定は docs/ を参照（要件: docs/REQUIREMENTS.md、形式: docs/FORMAT_SPEC.md、決定台帳: docs/DECISIONS.md）。

ライセンス: Apache License 2.0

## 第1バッチの読み書きコア

`office-core` はバイト列から形式を判別し、文書を編集可能な Rust のモデルに読み込みます。出力は UTF-8、NFC、LF の単体テキストで、末尾に改行を1つ置きます。`content_hash` はこの出力の SHA-256 です。

| 拡張子 | 内容 | サンプル |
|---|---|---|
| .jmd | YAML フロントマターと Markdown 本文。ルビ、ブロック属性、ディレクティブを含む週次報告 | [週次報告書](tests/fixtures/weekly-report.jmd) |
| .jsheet | 列型付きの明細表と帳票レイアウト。式は文字列、式列の保存値は null | [請求書](tests/fixtures/invoice.jsheet) |
| .jslide | レイアウト、役割ごとのブロック、発表者ノートを持つスライド | [導入提案](tests/fixtures/proposal.jslide) |

### コードをたどる順番

1. [コアの入口](crates/office-core/src/lib.rs) に `load`、`save`、`content_hash`、`migrate` が集まっています。ZIP の場合はマニフェストとハッシュを照合し、主ファイルを単体テキストと同じ読み込み処理に渡します。
2. [共有モデル](crates/office-core/src/model/mod.rs) の `Document` から各形式の型に進めます。JSON の既知フィールドは構造体の宣言順で出力し、未定義のフィールドは同じオブジェクトの `extra` に保持します。
3. [Markdown の変換](crates/office-core/src/markdown/mod.rs) はフロントマターと本文を分けます。本文の入力は comrak の AST からブロックへ変換し、出力はブロックをたどって組み立てます。
4. [意味検査](crates/office-core/src/validation.rs) はモデルを読んで `Issue` を返します。たとえば列の型を追加する場合はここのセル検査と [読み書きテスト](crates/office-core/tests/codec.rs) を対にして変更します。

### ビルドと検証

Rust の stable ツールチェーンと rustfmt、Clippy を使います。リポジトリのルートで実行してください。

```sh
rustup component add rustfmt clippy
cargo build --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

```sh
cargo run --locked -p office-inspect -- tests/fixtures/weekly-report.jmd
cargo run --locked -p office-inspect -- tests/fixtures/invoice.jsheet
cargo run --locked -p office-inspect -- tests/fixtures/proposal.jslide
```

CLI は形式、題名、文書 ID、内容ハッシュと件数を表示します。構文・構造エラーでは行と列を標準エラーに出し、失敗終了します。ID 重複やセルの不整合は、ファイルを開いた上で問題箇所を表示します。

### ライブラリから使う

```rust
use office_core::{load, save, validate, content_hash, SaveMode};

fn rename(input: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut doc = load(input)?;
    for issue in validate(&doc) {
        eprintln!("{} {} {}", issue.code, issue.location, issue.message);
    }
    doc.meta_mut().title = "十一月の報告".into();
    let _digest = content_hash(&doc)?;
    Ok(save(&doc, SaveMode::SingleText)?)
}
```

ZIP は先頭のマジックで判別します。`manifest.json` の `format`、`format_version`、`main` と `files` を読みます。`files` は主ファイル・アセット・派生物について `path` と SHA-256 の16進表記 `sha256` を持つ配列です。主ファイルは `document.jmd`、`sheet.jsheet`、`slides.jslide` のいずれかです。単体テキストに保存すると、アセットへの参照パスが本文に残ります。画像を利用する場合は同じ相対パスに実体を配置してください。

JSON の構造検証には同梱の [JSON Schema 2020-12](docs/schemas/office-file.json) を使います。形式 0.x と 1.x を読み、保存時は 1.0 に揃えます。JMD の手書き文書には初回読み込みで再現可能なブロック ID を割り当てます。保存後は表のセルや箇条書き内部の段落も同じ ID で再編集できます。仕様の補足と実測結果は [作業記録](WORKLOG.md) にあります。
