# 第102バッチ 独立判定（D-013 チェッカー）

## 判定

**OK**

- 対象: main の `4ab81bdf986db42066dee8172024efa73c288f94`（第102バッチ実装）。起点は第101独立判定 OK の記録 `cf6005a4a50e6c95b838c8e60b47143a35961d94`
- 物差し: 判定依頼の検証項目(1)〜(6)、WORKLOG 第102節、第102バッチ指示書 `target/batch102/INSTRUCTIONS.md`（共有ツリー）の受け入れ条件
- 実装は別セッション（office-claude）が行った。数字は判定側の新規クローンと別の出力先で測り直し、実装側の記録は照合だけに使った。
- 法的な判断や送付の可否は扱わない。Windows 実機での動作確認は行っていない。

| 検証項目 | 結論 | 判定側の実測の要点 |
|---|---|---|
| (1) 変更範囲 | **満たす** | 差分は `WORKLOG.md`（+66/−0）と `docs/WINDOWS_CROSS_BUILD.md`（+5/−2）だけ。他のパスの差分は0件 |
| (2) ZIP 名と古い説明文 | **満たす** | 番号未設定のとき、修正前は `batch90-…zip` を作って終了0、修正後は梱包先を作る前に終了1。番号102では `batch102-…zip`。再利用経路の説明文は現行手順に直っている |
| (3) 件数と第三者表示 | **満たす** | ZIP 28件・NSIS 31件。`verify` は判定側の展開先・ステージの9か所すべてで終了0・23/23 |
| (4) 回帰 | **満たす** | 497件成功・失敗0・無視0。第101判定側・第102実装側との試験名の追加・欠落0。fmt 3構成で0 B、clippy 6構成で警告0、HTTP スモーク4文書通過、19段すべて終了0 |
| (5) 第92・第100・第101保管品 | **満たす** | 作業の前後で SHA-256 が同じで、過去の判定書・WORKLOG の値とも一致 |
| (6) WORKLOG 過去節 | **満たす** | 先頭 1,163,742 B が `eb351f052c95c8c514fe6029074faea53668f9b1808ad303ec764597c9897e17` のままバイト一致 |

## 1. 起点・差分

- クローン: `/tank/userdata/codex-tmp/checker102-source`（GitHub main から新規作成）。開始時（2026-12-12T06:37:52Z）、`ls-remote`・`origin/main`・`HEAD` はいずれも `4ab81bd…`、親は `cf6005a…`、変更0件、`docs/REVIEW_BATCH102.md` はなかった。
- 共有ツリーでは Git コマンドを実行していない。生成物・キャッシュはすべて `/tank` の下。
- WORKLOG の新版は 1,173,289 B・`d46bc0f6bd16bdbb82c803b6271aceacade58ad3d2b404e8bf1ee934bb3e5612`。
- 手順書は 50,547 B・`8370a4a2…8db6` → 51,957 B・`2e569ac618334459e0bd528c376fe152bbcdb327778520f96c875e84d902b235`。WORKLOG の記載と一致する。
- bash ブロックは修正前後とも14個。変わったのは B6（梱包の冒頭。番号の確認1行を追加）と B12（ZIP。既定値 `90` をやめて必須にした）の2個だけで、他の12個はバイト一致。

## 2. 素の環境での実行

手順書からブロックを抜き出し、`env -i HOME=<新規> PATH=/usr/bin:/bin bash --noprofile --norc -x` で実行した。新規ビルド経路には、第100のビルド出力（読むだけ）と `4035303` のクローンを渡した。表示の再生成は実行していない。

| 実行 | 手順書 | ブロック順 | `WINDOWS_NOTICE_BATCH` | 終了値 | ZIP 名 |
|---|---|---|---|---:|---|
| 新規ビルド経路 | 修正前 | 6,8,9,13,11,12 | 未設定 | 0 | **`batch90-windows-x64-unsigned.zip`** |
| 新規ビルド経路 | 修正後 | 同上 | 未設定 | **1** | なし。B6 で止まり、梱包先 `B90` は未作成 |
| 新規ビルド経路（判定側で追加） | 修正後 | 同上 | 空文字 | **1** | なし。同上 |
| 新規ビルド経路 | 修正後 | 同上 | 102 | 0 | **`batch102-windows-x64-unsigned.zip`** |
| 再利用経路 | 修正後 | 5,6,7,9,13,11,12 | 92（B5 が設定） | 0 | `batch92-windows-x64-unsigned.zip` |
| ZIP ブロック単独（判定側で追加） | 修正前 | 12 | 未設定 | 0 | `batch90-windows-x64-unsigned.zip` |
| ZIP ブロック単独（判定側で追加） | 修正後 | 12 | 未設定 | **1** | なし |

- 止まるときは「梱包する配布物のバッチ番号を…設定する」と理由が出る。
- 対話シェル（`bash -i`）に B6 を流した場合も終了1で止まり、`B90` は作られず、後のコマンドは実行されなかった。
- 実行開始時の1分負荷は15.04〜15.93で、すべて16未満。
- 手順書の文字列から変えた点: 出力先とクローン先のパス、`CARGO_BUILD_JOBS` の3→2（依頼の上限。コンパイルは走らない）。clone の URL は、資格情報を使わないよう判定側クローンに読み替えた。

**古い説明文**: 再利用経路の説明から「表示の生成ブロックで必要な crate を取得する」「許諾文・SDK の配布元への接続が要る」は消え、表示は再生成せず、第93の節で第92の保管品を複製・照合すると書かれている。「ネットワークを使うのはリポジトリのクローンの取得だけ」という記述も、実行したコマンド列（`cargo fetch`・生成スクリプトの実行0件）と矛盾しない。

## 3. 生成物の中身

| 生成物 | バイト数 | SHA-256 | 中身 | 比較 |
|---|---:|---|---|---|
| 修正前 ZIP（`batch90-…`） | 106,148,870 | `65a95e9df65b7b1ca2d7c663d1e8a0d716e1a58f328e4257a791d04d8b5d1ad0` | 28件 | 下の行とバイト一致（名前だけが違う） |
| 修正後 ZIP（`batch102-…`） | 106,148,870 | 同上 | 28件 | 第100保管 ZIP とバイト一致 |
| 修正前 NSIS | 7,124,749 | `29f6abc67f9b7e995f6b04ba0a09c43fdb5b9f5ce5ca3303a63904776ec495e2` | 31件・38,415,542 B | 展開物が第100保管 NSIS と全件一致 |
| 修正後 NSIS | 7,124,799 | `397f933b431a9b9cf5ac1ccb222740cfc1b4f8f38b1041cf52b447093f306330` | 31件・38,415,542 B | 展開物が第100保管 NSIS と全件一致 |
| 再利用経路 ZIP | 106,147,634 | `b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b` | 28件 | 第92保管 ZIP とバイト一致 |
| 再利用経路 NSIS | 7,125,107 | `4e78a3ddcfa1ae6e793e0c8fc88fd53bb273d70730ad8a8439cf7e98ee095ce7` | 31件・38,413,305 B | 展開物が第92・第101の NSIS と全件一致 |

- 7-Zip の検査・展開はすべて終了0。NSIS 3本の Security Directory は (0,0)（未署名）。NSIS 本体のバイトが試行ごとに変わることは手順書に記載済み。
- `verify` は、3回の実行それぞれの NSIS 展開先・ZIP 展開先・ステージで終了0・23/23。複製の `LICENSE` に1バイト足すと終了1（`CHANGED`、22/23）。traceback は0件。
- 実装側の `before`・`after`・`reuse-after` の各3か所も、判定側の `verify` で23/23。ZIP 名・件数・バイト数・終了値は WORKLOG 第102節と一致した。

## 4. 回帰

- 実行: `checker102-out/all.sh`（`CARGO_BUILD_JOBS=2`・`RUST_TEST_THREADS=2`）。ビルド先は新規。オフライン Cargo キャッシュは第101判定側の複製で、`Cargo.toml`・`Cargo.lock` は第101から不変。
- 期間: 2026-12-12T07:06:36Z〜10:23:53Z。再試行0回。
- 負荷: 各段の開始時は8.14〜15.65で、すべて16未満。16以上のときは1分ごとに確かめて待った（`logs/gate.txt` に134行。最長は `collab-clippy` の前の約1時間53分）。段の終了時の最大は26.49。

| 区分 | 成功 | 失敗・無視 | 第101判定側との名前差 | 第102実装側との名前差 |
|---|---:|---:|---:|---:|
| product（release） | 360 | 0 | 0 | 0 |
| desktop（GUI あり） | 6 | 0 | 0 | 0 |
| desktop（GUI なし） | 6 | 0 | 0 | 0 |
| collab | 79 | 0 | 0 | 0 |
| service（Python） | 39 | 0 | 0 | 0 |
| browser | 5 | 0 | 0 | 0 |
| schema-js | 2 | 0 | 0 | 0 |
| **合計** | **497** | **0** | **0** | **0** |

- fmt: product・desktop・collab とも終了0・出力0 B。
- clippy（`-D warnings`）: product、desktop GUI あり・なし、collab、Windows GNU の product・desktop の6構成とも終了0・警告0。
- HTTP スモーク: `weekly-report.jmd`・`invoice.jsheet`・`proposal.jslide`・`empty-notes.jslide` の4文書とも通過。

## 5. 保管品

作業の前後で測り、同じ値だった（`keep-before.txt`・`keep-after.txt` が `cmp` で一致）。

| 保管品 | SHA-256 |
|---|---|
| 第92 ZIP | `b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b` |
| 第92 NSIS | `0f22cbd0b392ef2d6189b0501ad60a53de0e3ba57e315f57fe5bceb8c62bf392` |
| 第100 ZIP | `65a95e9df65b7b1ca2d7c663d1e8a0d716e1a58f328e4257a791d04d8b5d1ad0` |
| 第100 NSIS | `94e24ad12ac3476210c84588e584d14a7af6d4fd98de3c46f2834fcc5d352ad8` |
| 第101 ZIP（`target/batch101/after/package`） | `b5d0312ee4a0cc682c6673f1f8e2b1602e78794c54398c9dde0fd276dd05590b` |
| 第101 NSIS（同上） | `f4913ab4a69850ba22902ef063ce5ec9533661defaffe8042f466bcc6261b23a` |

第101には `packaging/` の保管先がないため、WORKLOG 第101節に記録された実測の出力を保管品として扱った。

## 6. 三者一致

- 判定書作成前（2026-12-12T10:24:50Z）: `ls-remote`・`origin/main`・`HEAD` はいずれも `4ab81bd…`。main は進んでおらず、`docs/REVIEW_BATCH102.md` はリモートになかった。
- push 後の結果は本書の中には書けないため、`checker102-out/postpush.txt` に記録する。

## 留意（NG の根拠にしない）

実質の留意はない。

1. **（文言のみ）配布時の順序の一覧に、番号の設定が出てこない。** 「梱包の環境変数」の節にある新規ビルド経路の順序（経路2）は、`export WINDOWS_NOTICE_BATCH=<番号>` に触れていない。必要なことは梱包の冒頭ブロックの直前に書かれており、忘れても梱包先を作る前に理由つきで止まるため、手順は誤らない。監督側の決定により、文言だけの留意は新バッチの根拠にしない。
2. **（確認範囲）** 新規ビルド経路の道具の準備と4本のビルドは、指示書で対象外とされており、実装側・判定側とも第102では実行していない。

## ログの所在（Git には入れていない）

- `/tank/userdata/codex-tmp/checker102-out/`: `start.txt`・`prepush.txt`・`postpush.txt`・`all.log`・`logs/`・`count.json`（`vs_checker92` 欄が第101判定側、`vs_impl93` 欄が第102実装側）
- `/tank/userdata/codex-tmp/checker102-doc/`: `nsis-all.log`・`nsis-gate.txt`・`measure.log`・`keep-before.txt`・`keep-after.txt`・`inter/`（対話シェルの確認）・`x/`（展開物）
- `/tank/userdata/codex-tmp/checker102-nsis/<実行名>/`: `literal.sh`・`run.sh`・`subst.diff`・`run.log`・`rc`・`package/`
- `/tank/userdata/codex-tmp/checker102-scripts/`: `blocks.py`・`nsis-run.sh`・`nsis-all.sh`・`measure.sh`
