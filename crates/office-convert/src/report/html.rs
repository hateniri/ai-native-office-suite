use super::*;
use crate::semantic::FieldKind;
use std::fmt::Write;

pub(super) const SIGNATURE: &str = "<!doctype html>\n<!-- office-convert/xlsx2report -->\n";

const HEADER: &str = r#"<html lang="ja"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>帳票変換レポート</title><style>
*{box-sizing:border-box}body{margin:0 auto;max-width:78rem;padding:1.5rem clamp(1rem,4vw,3rem) 4rem;color:#182d36;background:#fff;font:1rem/1.6 system-ui,sans-serif}
h1,h2,h3,h4{line-height:1.35}h1{margin-bottom:.6rem}h2{margin-top:2.2rem;border-bottom:2px solid #32635d;padding-bottom:.35rem}h3{margin:1.3rem 0 .4rem}
a{color:#175b76}code,td{overflow-wrap:anywhere}.scroll{overflow-x:auto;margin:.4rem 0 1rem}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
th,td{padding:.4rem .65rem;text-align:left;vertical-align:top;border-bottom:1px solid #cedbd8}th{background:#eaf2ee;white-space:nowrap}tr:nth-child(even) td{background:#f7faf9}
summary{cursor:pointer;font-weight:650}details{margin:.7rem 0}dt{font-weight:700}dd{margin:0 0 .5rem 1em}.error{border-left:.3rem solid #a22a27;background:#fff3f1;padding:.4rem 1rem}
.error h3{color:#841f1c}p{margin:.5rem 0}article{margin-top:2.5rem}a:focus-visible,summary:focus-visible{outline:3px solid #176b83}
</style></head><body><main><h1>帳票変換レポート</h1>"#;

// Dynamic workbook text is inserted only into text nodes. Fragment IDs are numeric.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn table(out: &mut String, headers: &[&str]) {
    out.push_str("<div class=\"scroll\"><table><thead><tr>");
    for h in headers {
        write!(out, "<th scope=\"col\">{h}</th>").unwrap();
    }
    out.push_str("</tr></thead><tbody>");
}

fn row(out: &mut String, cells: &[&str]) {
    out.push_str("<tr>");
    for cell in cells {
        write!(out, "<td>{}</td>", escape(cell)).unwrap();
    }
    out.push_str("</tr>");
}

const END_TABLE: &str = "</tbody></table></div>";

fn checks(out: &mut String, c: &Checks) {
    let s = &c.summary;
    table(
        out,
        &[
            "対象数式",
            "評価済み",
            "未評価",
            "うち要確認",
            "一致",
            "不一致",
            "未照合",
        ],
    );
    row(
        out,
        &[
            &s.total.to_string(),
            &c.evaluated.to_string(),
            &s.unevaluated.to_string(),
            &s.needs_review.to_string(),
            &s.matched.to_string(),
            &s.mismatched.to_string(),
            &c.not_compared.to_string(),
        ],
    );
    out.push_str(END_TABLE);
}

fn warnings(out: &mut String, items: &[Warning]) {
    table(out, &["コード", "位置", "重大度", "理由"]);
    for w in items {
        row(out, &[w.code, &w.location, w.severity, &w.message]);
    }
    out.push_str(END_TABLE);
}

fn diagnostics(out: &mut String, diag: &Diagnostics) {
    out.push_str("<h3>警告</h3><p>");
    for (severity, n) in &diag.counts {
        write!(out, "{} {}件　", escape(severity), n).unwrap();
    }
    out.push_str("</p>");
    if !diag.errors.is_empty() {
        out.push_str("<section class=\"error\"><h3>エラー（error）</h3>");
        warnings(out, &diag.errors);
        out.push_str("</section>");
    }
    if !diag.other.is_empty() {
        write!(
            out,
            "<details><summary>警告の詳細（{}件）</summary>",
            diag.other.len()
        )
        .unwrap();
        warnings(out, &diag.other);
        out.push_str("</details>");
    }
}

fn field_label(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Title => "帳票タイトル",
        FieldKind::IssueDate => "発行日・日付",
        FieldKind::ValidUntil => "有効期限",
        FieldKind::CounterpartyName => "取引先名",
        FieldKind::CounterpartyAddress => "取引先住所",
        FieldKind::IssuerName => "発行者名",
        FieldKind::IssuerAddress => "発行者住所",
        FieldKind::IssuerRegistration => "登録番号",
        FieldKind::ApplicantName => "申請者名",
        FieldKind::ApplicantAddress => "申請者住所",
        FieldKind::LineItems => "明細",
        FieldKind::Subtotal => "小計",
        FieldKind::Tax => "消費税",
        FieldKind::Total => "合計",
        FieldKind::DocumentNumber => "文書番号",
        FieldKind::Notes => "備考",
    }
}

fn fields(out: &mut String, sheet: &ReportSheet) {
    let schema = &sheet.schema;
    write!(
        out,
        "<h3>{} の項目対応</h3><h4>電帳法の検索項目</h4>",
        escape(&sheet.name)
    )
    .unwrap();
    table(out, &["検索項目", "対応状態", "候補ID", "番地"]);
    for (_, label, binding) in search_fields(&schema.search_metadata) {
        match binding {
            Binding::Mapped { field_id } => {
                let range = schema
                    .fields
                    .iter()
                    .find(|f| f.id == *field_id)
                    .map_or("—", |f| f.range.as_str());
                row(out, &[label, "対応あり", field_id, range]);
            }
            Binding::MissingCandidate => row(out, &[label, "候補なし", "—", "—"]),
            Binding::NotApplicable => row(out, &[label, "対象外", "—", "—"]),
        }
    }
    out.push_str(END_TABLE);
    write!(
        out,
        "<details><summary>意味づけの候補（{}件）</summary>",
        schema.fields.len()
    )
    .unwrap();
    table(out, &["候補ID", "項目", "番地・範囲", "確度（100点満点）"]);
    for f in &schema.fields {
        let label = field_label(f.kind);
        let kind = f
            .tax_rate_percent
            .map_or_else(|| label.to_owned(), |rate| format!("{label} {rate}%"));
        row(out, &[&f.id, &kind, &f.range, &f.confidence.to_string()]);
    }
    out.push_str(END_TABLE);
    out.push_str("</details>");
}

fn converted(out: &mut String, data: &Converted) {
    let s = &data.structure;
    out.push_str("<h3>構造</h3>");
    table(out, &["物理セル", "結合範囲", "数式", "幅指定の列"]);
    row(
        out,
        &[
            &s.cells.to_string(),
            &s.merges.to_string(),
            &s.formulas.to_string(),
            &s.column_widths.to_string(),
        ],
    );
    out.push_str(END_TABLE);
    out.push_str("<h3>数式の検算</h3>");
    checks(out, &data.checks);
    if !data.review_cells.is_empty() {
        out.push_str("<h4>要確認セル</h4>");
        table(out, &["シート", "番地", "数式", "要確認の理由"]);
        for cell in &data.review_cells {
            row(
                out,
                &[
                    &cell.sheet,
                    &cell.reference,
                    &cell.formula,
                    &reason_text(&cell.reasons),
                ],
            );
        }
        out.push_str(END_TABLE);
    }
    if !data.repair_candidates.is_empty() {
        write!(
            out,
            "<details><summary>手直し候補（{}件）</summary>",
            data.repair_candidates.len()
        )
        .unwrap();
        table(out, &["コード", "位置", "理由"]);
        for r in &data.repair_candidates {
            row(out, &[r.code, &r.location, &r.reason]);
        }
        out.push_str(END_TABLE);
        out.push_str("</details>");
    }
    for sheet in &data.sheets {
        fields(out, sheet);
    }
    let a = &data.artifacts;
    write!(
        out,
        "<p>中間成果物　<code>{}</code>　<code>{}</code>　<code>{}</code></p>",
        escape(&a.jsheet),
        escape(&a.schema),
        escape(&a.checks)
    )
    .unwrap();
}

fn repair_label(code: &str) -> &str {
    match code {
        "unevaluated_formula" => "未評価の数式",
        "uncompared_formula" => "評価済み・未照合",
        "cache_mismatch" => "検算不一致",
        "unsupported_border" => "対応外の罫線",
        "unmapped_cell_style" => "名前付きスタイルへの未割当",
        "unmapped_font_attributes" => "追加フォント属性の未割当",
        "unmapped_column_style" => "列の既定書式の未割当",
        "unmapped_row_style" => "行の既定書式の未割当",
        "unknown_part" => "未対応の部品",
        "missing_candidate" => "検索項目の候補なし",
        "unknown_form" => "帳票種別不明",
        other => other,
    }
}

pub(super) fn render(report: &BatchReport) -> String {
    let mut out = String::from(SIGNATURE);
    out.push_str(HEADER);
    let s = &report.summary;
    write!(out, "<p>対象 <b>{}</b> 件　変換成功 <b>{}</b> 件　失敗 <b>{}</b> 件　手直し候補 <b>{}</b> 件</p>",
        s.total_files, s.succeeded, s.failed, s.repair_candidates).unwrap();
    write!(
        out,
        "<p>そのまま使える {}件　手直しすれば使える {}件　変換できない {}件</p>",
        s.classifications.ready, s.classifications.needs_repair, s.classifications.unconvertible
    )
    .unwrap();
    out.push_str("<h2>全帳票の検算</h2>");
    checks(&mut out, &s.checks);
    out.push_str("<p>評価済みと未評価は再計算の結果、一致・不一致・未照合は元のキャッシュとの比較結果です。要確認は未評価の数式に依存するセルです。</p><h2>区分の基準</h2><dl>");
    let rules = &report.criteria;
    for (class, rule) in [
        (Classification::Ready, rules.ready),
        (Classification::NeedsRepair, rules.needs_repair),
        (Classification::Unconvertible, rules.unconvertible),
    ] {
        write!(out, "<dt>{}</dt><dd>{}</dd>", class.label(), escape(rule)).unwrap();
    }
    write!(
        out,
        "</dl><p>{}</p><p>{}</p>",
        escape(rules.counting),
        escape(rules.scope)
    )
    .unwrap();
    out.push_str("<h2 id=\"files\">ファイル別の判定</h2>");
    table(
        &mut out,
        &[
            "入力ファイル",
            "成否",
            "区分",
            "手直し候補",
            "判定根拠",
            "エラー",
        ],
    );
    for (i, file) in report.files.iter().enumerate() {
        let (status, repairs, evidence) = match &file.outcome {
            Outcome::Success(data) => {
                let evidence = if data.repair_counts.is_empty() {
                    "手直し候補なし".into()
                } else {
                    data.repair_counts
                        .iter()
                        .map(|(code, n)| format!("{} {n}件", repair_label(code)))
                        .collect::<Vec<_>>()
                        .join("、")
                };
                ("成功", data.repair_candidates.len().to_string(), evidence)
            }
            Outcome::Failed { reason } => ("失敗", "—".into(), reason.clone()),
        };
        write!(out, "<tr><td><a href=\"#file-{i}\">{}</a></td><td>{status}</td><td>{}</td><td>{repairs}</td><td>{}</td><td>{}</td></tr>",
            escape(&file.input), file.classification.label(), escape(&evidence), file.diagnostics.errors.len()).unwrap();
    }
    out.push_str(END_TABLE);
    for (i, file) in report.files.iter().enumerate() {
        write!(
            out,
            "<article id=\"file-{i}\"><h2>{}</h2><p><b>{}</b></p>",
            escape(&file.input),
            file.classification.label()
        )
        .unwrap();
        if let Outcome::Failed { reason } = &file.outcome {
            write!(out, "<p class=\"error\">変換失敗　{}</p>", escape(reason)).unwrap();
        }
        diagnostics(&mut out, &file.diagnostics);
        if let Outcome::Success(data) = &file.outcome {
            converted(&mut out, data);
        }
        out.push_str("<p><a href=\"#files\">ファイル一覧に戻る</a></p></article>");
    }
    out.push_str("</main></body></html>\n");
    out
}
