use super::{FieldKind, Form};

/// Match display labels across Japanese typography without changing stored text.
pub(super) fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            let c = match c {
                '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
                _ => c,
            };
            c.to_ascii_lowercase()
        })
        .collect()
}

pub(super) fn title(label: &str) -> Option<Form> {
    Some(match label {
        "請求書" | "御請求書" => Form::Invoice,
        "見積書" | "御見積書" | "お見積書" => Form::Estimate,
        "発注書" | "注文書" => Form::PurchaseOrder,
        "作業日報" | "業務日報" => Form::DailyReport,
        "点検表" | "電柱・電線点検表" => Form::Inspection,
        "申請書" | "交付申請書" => Form::Application,
        _ => return None,
    })
}

/// Only used for a centered heading in a horizontal merge near the top.
pub(super) fn qualified_title(label: &str) -> Option<Form> {
    if label.contains(['。', '、', ':', '※']) {
        return None;
    }
    // Parenthetical qualifiers may follow the title (自主点検表（個タク）)
    // or be part of it (…（移出・消費）明細書及び還付金額計算書).
    let base = label
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once('('))
        .map_or(label, |(base, _)| base);
    // A 請求書 can also request disclosure of records. Require a payment term
    // before binding the three transaction search fields on a compound title.
    if ["前払請求書", "代金請求書", "支払請求書"]
        .iter()
        .any(|s| base.ends_with(s))
    {
        return Some(Form::Invoice);
    }
    title(base).or_else(|| {
        [
            Form::Application,
            Form::Inspection,
            Form::Notification,
            Form::Declaration,
            Form::Calculation,
            Form::Survey,
            Form::Overview,
        ]
        .into_iter()
        .find(|form| base.ends_with(form.label()))
    })
}

pub(super) fn column(label: &str) -> Option<&'static str> {
    Some(match label {
        "no" | "no." | "行番号" => "line_number",
        "品名" | "品目" | "商品名" | "工事項目" => "item",
        "数量" | "個数" => "quantity",
        "単価" | "単価(円)" => "unit_price",
        "金額" | "金額(円)" => "amount",
        "税率" | "税率(%)" => "tax_rate",
        "型番" => "model",
        "単位" => "unit",
        "日付" => "date",
        "備考" | "摘要" => "notes",
        "作業者" => "worker",
        "現場" => "site",
        "開始" => "start_time",
        "終了" => "end_time",
        "作業内容" => "work_description",
        "電柱番号" | "設備番号" => "asset_number",
        "点検項目" => "inspection_item",
        "基準値" => "standard",
        "判定" => "judgment",
        _ => return None,
    })
}

pub(super) fn tax_rate(label: &str) -> Option<u8> {
    label
        .strip_prefix("消費税(")?
        .strip_suffix("%)")?
        .parse::<u8>()
        .ok()
        .filter(|&r| r <= 100)
}

pub(super) fn field(label: &str) -> Option<FieldKind> {
    use FieldKind::*;
    Some(match label.trim_end_matches(':') {
        "請求日" | "発行日" | "取引年月日" | "取引日" | "見積日" | "発注日" | "注文日" | "日付"
        | "申請日" | "点検日" => IssueDate,
        "有効期限" | "見積有効期限" => ValidUntil,
        "取引先" | "取引先名" | "宛先" | "宛名" | "請求先" | "見積先" | "発注先" | "注文先" => {
            CounterpartyName
        }
        "取引先住所" | "宛先住所" | "請求先住所" | "発注先住所" => {
            CounterpartyAddress
        }
        "自社名" | "自社名称" | "発行者" | "請求者" | "発注者" | "発行元" => {
            IssuerName
        }
        "自社住所" | "発行者住所" | "請求者住所" => IssuerAddress,
        "登録番号" | "適格請求書登録番号" | "適格請求書発行事業者登録番号" => {
            IssuerRegistration
        }
        "申請者" | "申請者名" => ApplicantName,
        "申請者住所" => ApplicantAddress,
        "小計" | "税抜合計" => Subtotal,
        "消費税"
        | "消費税額"
        | "消費税及び地方消費税の額"
        | "消費税及び地方消費税額"
        | "消費税及び地方消費税" => Tax,
        s if tax_rate(s).is_some() => Tax,
        "合計" | "総合計" | "合計金額" | "請求金額" | "ご請求金額" | "見積金額" | "発注金額" => {
            Total
        }
        "請求番号" | "請求書番号" | "見積番号" | "発注番号" | "注文番号" | "文書番号" => {
            DocumentNumber
        }
        "備考" | "特記事項" => Notes,
        _ => return None,
    })
}

pub(super) fn static_label(s: &str) -> bool {
    column(s).is_some()
        || field(s).is_some()
        || matches!(
            s,
            "天候"
                | "作業件数"
                | "点検者"
                | "判定ok件数"
                | "判定ng件数"
                | "住所"
                | "氏名"
                | "事業名"
                | "交付希望額"
                | "自己負担額"
                | "件名"
                | "令和"
                | "平成"
                | "年"
                | "月"
                | "日"
                | "億"
                | "万"
                | "千"
                | "百"
                | "十"
                | "円"
                | "銭"
                | "内訳"
                | "税抜金額"
                | "契約金額"
                | "今回請求金額"
                | "前回までの請求金額"
                | "残額"
                | "8%対象分"
                | "10%対象分"
                | "工事請負の名称"
                | "支払方法"
                | "窓口払"
                | "口座振替払"
                | "隔地払"
                | "請求印"
                | "口座番号"
                | "(〒"
                | "電話番号"
                | "郵便番号"
                | "ふりがな"
                | "口座名義人"
                | "フリガナ"
                | "振込先"
                | "預金の種目"
                | "債権者番号"
                | "検収"
                | "印"
                | "t"
                | "上記のとおり請求します。"
                | "(前金払・部分払・完工払)"
                | "(分割請求第"
                | "回)"
                | "請求書整理"
                | "口座振替の場合"
                | "口座振替払の場合"
                | "銀行･()"
                | "銀行・()"
                | "店"
                | "1普通"
                | "2当座"
                | "令和年月日印"
                | "←希望する支払方法に丸印をつけてください。"
                | "←希望する支払方法に丸印を付けてください"
                | "※軽減税率対象品目は税率欄に※印を記入してください。"
                | "※金額欄の首部に￥を記入してください。"
                | "口座名義人欄は金融機関に登録されているとおり正確に記入してください。"
                | "※金額欄の首部に￥を記入してください。また、口座名義人欄は金融機関に登録されているとおり正確に記入してください。"
        )
}

pub(super) fn date_format(format: &str) -> bool {
    let mut tokens = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                chars.by_ref().find(|&c| c == '"');
            }
            '[' => {
                chars.by_ref().find(|&c| c == ']');
            }
            '\\' | '_' | '*' => {
                chars.next();
            }
            c => tokens.push(c.to_ascii_lowercase()),
        }
    }
    tokens.contains('d') && (tokens.contains('y') || tokens.contains('g') || tokens.contains('m'))
}
