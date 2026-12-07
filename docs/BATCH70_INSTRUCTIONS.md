# 第70バッチ指示書: D-039 切り捨てのスキーマ・Web UI・索引への追随

※監督側で正式化（2026-12-08 進捗点検）。第69バッチの独立判定は OK（docs/REVIEW_BATCH69.md、判定対象 HEAD d2cbffc9525fdbf36dbc10e35343704117f6d805、判定記録コミット b5b059544e5993392532dd126bb3726fa13ddf82 が origin/main）。本バッチは、その判定の「留意」3・4・6（判定は変えないが後続で要るとされた追随作業）と留意2（台帳の空行）を実施する。

## 背景
- 第69バッチで D-039 の切り捨て5件は仕様本文へ反映されたが、判定側の実測で次の旧仕様の名残が確認されている:
  1. `docs/schemas/office-file.json` のブロック種別の列挙に `columns` が残り、`embed` の attrs が制約されていない（シート範囲のライブ埋め込み不可を型で表していない）。
  2. `docs/schemas/document-acl.json` の `inherit` が素の `boolean` のままで、AUTH_SPEC 4.1 の「`inherit` は `true` とする」を型で強制していない。
  3. `crates/office-web/ui/app.ts` に `columns` と `embed` ブロックを描画する分岐が残る。`tests/fixtures/` にも旧表記がある。
  4. `docs/README.md` の索引に `CUT_LIST.md` が載っておらず、COLLAB_SPEC.md の行数表記が古い（120行→現在118行。第69バッチ反映後の実測で再確認すること）。
  5. `docs/DECISIONS.md` の D-031 と D-038 の間に空行が無い。

## 起点
- main の HEAD b5b059544e5993392532dd126bb3726fa13ddf82（第69バッチ判定記録「Record batch 69 independent review OK」）。origin/main・ls-remote・作業クローンの三者一致を確認してから始めること。
- この指示書を docs/BATCH70_INSTRUCTIONS.md として単独コミットして push し、三者一致を確認してから本作業に入る（従来どおり）。

## 仕事
1. **スキーマの追随**（docs/schemas/）:
   - office-file.json: ブロック種別の列挙から `columns` を外す。`embed` はアセット参照（FORMAT_SPEC 1.8 の相対パス参照）の形だけを許すよう attrs を制約し、シート範囲のライブ参照（`embed:sheet`、`view=range` 等）を型で受け付けない形にする。未知のブロック種別は保持する設計（FORMAT_SPEC 1.6）は変えない — スキーマは既知種別の列挙であり、未知種別の保持は読み取り側の振る舞いの規定であることを WORKLOG に明記する。
   - document-acl.json: `inherit` を `true` 固定（const）にする。AUTH_SPEC 4.1 の記述と一致させる。
   - スキーマ変更に追随すべき検証コード・試験がある場合は最小限で直し、変更理由を WORKLOG に残す。
2. **Web UI の追随**（crates/office-web/ui/app.ts）:
   - `columns` ブロックの描画分岐を外す。旧ファイルに `columns` があっても、未知ブロックとしてデータを保持したまま描画しない（または既存の未知ブロックの扱いに揃える）。データを壊さないこと。
   - `embed` はアセット参照の描画だけを残し、シート範囲のライブ参照の描画分岐を外す。シート値は生成時に複写された本文として描かれるのが仕様（FORMAT_SPEC 3.4）であり、UI 側でライブ解決しない。
   - tests/fixtures/ の旧表記は、未知要素の保持を検証する目的のものは残し、現行仕様の例として置かれているものは現行表記へ直す。どちらに該当するか fixture ごとに WORKLOG へ記録する。
3. **索引と台帳の整え**:
   - docs/README.md の索引に CUT_LIST.md を追加し、COLLAB_SPEC.md の行数表記を実測値へ直す（他のファイルの行数表記も実測とずれていればあわせて直し、直した箇所を WORKLOG に列挙する）。
   - docs/DECISIONS.md の D-031 と D-038 の間に空行を1行入れる（文面は変えない）。

## 範囲外
- D-032〜D-037 の台帳収録（第71バッチで扱う。本バッチでは DECISIONS.md へは空行追加のみ）
- 字体配布方式の決定（第68バッチの推奨案は Shota 判断待ち。本バッチでは扱わない）
- 仕様本文（FORMAT_SPEC・REQUIREMENTS・AUTH_SPEC・COLLAB_SPEC）の変更（第69バッチで反映済み。齟齬を見つけたら変更せず WORKLOG の要確認へ記録する）
- 署名・証明書・商標等の外部手続き

## 受け入れ条件
- office-file.json が `columns` をブロック種別として受け付けず、`embed` がアセット参照の形だけを受け付けることが、スキーマの実物と検証結果で示されている。
- document-acl.json の `inherit` が `true` 以外を受け付けない。
- Web UI が `columns` とシート範囲ライブ埋め込みを描画せず、旧形式のファイルを開いてもデータ（未知ブロックを含む）が往復で壊れないことが試験で示されている。
- docs/README.md の索引に CUT_LIST.md が載り、行数表記が実測と一致する。DECISIONS.md の D-031／D-038 間に空行がある。
- 回帰の維持: 製品 release 254件・デスクトップ6件（GUI有効・無効とも）・サービス39件・共同編集79件を下回らず失敗・無視0、fmt差分0、clippy警告0。新規試験を追加した場合は件数の増分を WORKLOG に明記する。
- WORKLOG から手順が再現できる。
