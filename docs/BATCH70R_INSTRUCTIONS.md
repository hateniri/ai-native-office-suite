# 第70Rバッチ指示書: 第70バッチ独立判定 NG の修正（旧形式 embed の読み込み回復）

※監督側で正式化（2026-12-08 進捗点検）。第70バッチの独立判定は NG（docs/REVIEW_BATCH70.md、判定対象 HEAD a50e352d7fbd3d9a08da08531d16543425e73b12、判定記録コミット be60e34570a8ba7a33c8cc477df02e0367f804dd が origin/main）。本バッチは NG の根拠1件だけを直す修正バッチであり、D-013 の再判定で OK が出るまで第71バッチへは進まない。

## NG の根拠（要約。全文は docs/REVIEW_BATCH70.md）

- 第70バッチで `crates/office-core/src/json.rs` の読み込み用検証器が公開スキーマから作られるようになり、旧 `embed` が「不透明（原文のまま保持）」として通るのは列挙された4形（`sheet` キーあり／`source` が裸の ULID／`view` が `range` 系／アセットパス＋未知属性）のときだけになった。それ以外の `embed` は `assetEmbedAttrs`（`source` 必須、`assets/<ULID>.<拡張子>` のみ、追加属性なし）で検証され、合わないとファイル全体が構造検証エラーで開けなくなった。
- 判定側の実測で、起点 b5b0595 で開けた次の5形が a50e352 では開けない: (1) `{"source":"other.jmd"}`（他ファイルのパス。現行 FORMAT_SPEC 2.3 が今も許す形） (2) `{"source":"data/集計.jsheet","view":"table"}` (3) `{"source":"https://example.test/a.png"}` (4) `{"caption":"x"}`（source なし） (5) attrs なし。office-web でも同じ理由で起動しない。
- これは受け入れ条件 (3)「旧形式のファイルを開いてもデータが往復で壊れない」と FORMAT_SPEC 1.6・8.3（知らない要素は保持して通す、壊れた参照はプレースホルダで開く）に反する。D-039 で対象外になったのはシート範囲のライブ埋め込みだけであり、それ以外の旧 embed を読めなくしてよいことにはならない。

## 起点

- main の HEAD be60e34570a8ba7a33c8cc477df02e0367f804dd（第70バッチ判定記録「Record batch 70 independent review NG」）。origin/main・ls-remote・作業クローンの三者一致を確認してから始めること。
- この指示書を docs/BATCH70R_INSTRUCTIONS.md として単独コミットして push し、三者一致を確認してから本作業に入る（従来どおり）。

## 仕事

1. **読み込み用検証器の直し**（`crates/office-core/src/json.rs` が中心。波及先は最小限）:
   - 判定側の提案どおり、旧形を列挙する方式をやめ、「`assetEmbedAttrs` に合わない `embed` はすべて不透明ブロックとして原文のまま保持する」に改める。読み込みでは embed の形を理由にファイル全体を構造検証エラーにしない。
   - 公開スキーマ（`docs/schemas/office-file.json`）は変更しない。正規の書き出しの形と、書き出し・公開スキーマ検証の拒否系（columns 拒否、embed:sheet 拒否等、第70バッチで確定した受理/拒否の表）はそのまま維持する。読み込み（寛容・保持）と書き出し検証（厳格）の分離を WORKLOG に明記する。
   - Web UI（`crates/office-web`）でも同じファイルが開けること（不透明ブロックは既存の未知ブロック表示＝原文保持のプレースホルダになる）を確認する。UI 側の変更が必要なら最小限に留める。
2. **試験の追加**:
   - 上記5形すべてについて、.jslide（JSON 形式）で開けることと、無編集保存および隣接編集後の保存で embed が原文のまま保持される（往復で壊れない）ことを試験に加える。判定側の再現手順は `target/checker70/legacy/` と `target/checker70/log/legacy-inspect.log` にあるので参照してよい（ただし判定側クローンのファイルは変更しない）。
   - 既存の旧形式試験（`legacy-blocks.cjs`、`asset_reference_with_extension_attrs_survives_an_adjacent_edit` 等）が覆う4形も引き続き通ること。
   - 新規試験の件数増分を WORKLOG に明記する。
3. **記録**:
   - FORMAT_SPEC 2.3・2.1 の記載（embed の source は他ファイルのパスも可、attrs は必須でない）と公開スキーマの制約の関係は、本バッチでは仕様本文を変更せず、読み込み側が仕様範囲内の入力を受け入れることで NG 根拠2へ対応した旨を WORKLOG に明記する。
   - 判定の「判定は変えない留意」（公開スキーマがプラグインのブロック種別や embed の x- 属性を拒否し FORMAT_SPEC 8.1・8.3 と食い違う件）は本バッチの範囲外とし、WORKLOG の要確認に残す（消さない）。

## 範囲外

- 公開スキーマそのものの変更、仕様本文（FORMAT_SPEC・REQUIREMENTS・AUTH_SPEC・COLLAB_SPEC）の変更
- D-032〜D-037 の台帳収録（第71バッチで扱う）
- 字体配布方式の決定（Shota 判断待ち）
- 判定側の比較用 worktree（target/checker70/old-repo）の片付け（監督側で扱う）

## 受け入れ条件

- 5形の旧 embed を含む .jslide が office-inspect と office-web の双方で開け、往復保存で原文のまま保持されることが試験で示されている。
- 公開スキーマの受理/拒否（第70バッチ判定の確認表）が変わっていない: columns 拒否、アセット参照以外の正規書き出し形の拒否、document-acl の inherit=true 固定が維持されている。
- 回帰の維持: 製品 release 257件・デスクトップ6件（GUI有効・無効とも）・サービス39件・共同編集79件を下回らず失敗・無視0、fmt差分0、clippy警告0。新規試験の増分は WORKLOG に明記。
- WORKLOG から手順が再現できる。D-013 の再判定は監督側が手配するので、自己判定で完了扱いにしない。
