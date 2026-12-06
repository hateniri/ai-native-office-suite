#!/usr/bin/env python3
"""日本の帳票様式を再現した自作サンプル .xlsx 6種を生成する。
各ファイル: 結合セル・罫線・SUM等の数式・A4印刷設定つき。
期待値（数式セルの正解値）は manifest.json に併記する。
openpyxl は数式のキャッシュ値を書けないため、キャッシュ値つき版が必要な場合は
このディレクトリで libreoffice --headless --convert-to xlsx --outdir cached sample_*.xlsx を実行する。
"""
import json
from pathlib import Path
from openpyxl import Workbook, load_workbook
from openpyxl.styles import Font, Border, Side, Alignment, PatternFill
from openpyxl.utils import get_column_letter

OUT = Path(__file__).parent
thin = Side(style="thin")
medium = Side(style="medium")
border_all = Border(left=thin, right=thin, top=thin, bottom=thin)
border_outer = Border(left=medium, right=medium, top=medium, bottom=medium)
title_font = Font(name="Yu Gothic", size=16, bold=True)
head_fill = PatternFill("solid", fgColor="D9E2F3")
manifest = {}


def setup_a4(ws, landscape=False):
    ws.page_setup.paperSize = ws.PAPERSIZE_A4
    ws.page_setup.orientation = "landscape" if landscape else "portrait"
    ws.page_setup.fitToPage = True
    ws.sheet_properties.pageSetUpPr.fitToPage = True
    ws.page_margins.left = ws.page_margins.right = 0.4
    ws.page_margins.top = ws.page_margins.bottom = 0.5


def widths(ws, spec):
    for col, w in spec.items():
        ws.column_dimensions[col].width = w


def invoice():
    wb = Workbook(); ws = wb.active; ws.title = "請求書"
    setup_a4(ws); widths(ws, {"A": 4, "B": 28, "C": 10, "D": 14, "E": 14, "F": 16})
    ws.merge_cells("A1:F1"); c = ws["A1"]; c.value = "請　求　書"; c.font = title_font; c.alignment = Alignment(horizontal="center")
    ws["A2"] = "請求日"; ws["B2"] = "2026年12月5日"; ws["E2"] = "請求番号"; ws["F2"] = "INV-2026-1205"
    ws.merge_cells("A3:C3"); ws["A3"] = "株式会社サンプル建設　御中"
    ws["A3"].font = Font(size=12, bold=True)
    ws.merge_cells("D5:F5"); ws["D5"] = "株式会社見本電設"; ws["D5"].alignment = Alignment(horizontal="right")
    ws.merge_cells("D6:F6"); ws["D6"] = "登録番号 T1234567890123"; ws["D6"].alignment = Alignment(horizontal="right")
    heads = ["No", "品目", "数量", "単価", "税率", "金額"]
    for i, h in enumerate(heads, start=1):
        cell = ws.cell(row=8, column=i, value=h); cell.border = border_all; cell.fill = head_fill
        cell.alignment = Alignment(horizontal="center")
    rows = [("電柱点検作業", 3, 120000, "10%"), ("電線離隔測定", 2, 45000, "10%"), ("交通費", 1, 18400, "10%"), ("軽減税率対象 資材", 4, 2500, "8%")]
    for r, (name, qty, price, tax) in enumerate(rows, start=9):
        ws.cell(row=r, column=1, value=r - 8).border = border_all
        ws.cell(row=r, column=2, value=name).border = border_all
        ws.cell(row=r, column=3, value=qty).border = border_all
        c4 = ws.cell(row=r, column=4, value=price); c4.border = border_all; c4.number_format = "#,##0"
        ws.cell(row=r, column=5, value=tax).border = border_all
        c6 = ws.cell(row=r, column=6, value=f"=C{r}*D{r}"); c6.border = border_all; c6.number_format = "#,##0"
    ws["E13"] = "小計"; ws["F13"] = "=SUM(F9:F12)"; ws["F13"].number_format = "#,##0"
    ws["E14"] = "消費税(10%)"; ws["F14"] = "=ROUNDDOWN(SUMIF(E9:E12,\"10%\",F9:F12)*0.1,0)"; ws["F14"].number_format = "#,##0"
    ws["E15"] = "消費税(8%)"; ws["F15"] = "=ROUNDDOWN(SUMIF(E9:E12,\"8%\",F9:F12)*0.08,0)"; ws["F15"].number_format = "#,##0"
    ws["E16"] = "合計"; ws["F16"] = "=F13+F14+F15"; ws["F16"].number_format = "#,##0"; ws["F16"].font = Font(bold=True)
    for r in (13, 14, 15, 16):
        ws.cell(row=r, column=5).border = border_all; ws.cell(row=r, column=6).border = border_all
    ws.merge_cells("A18:F19"); ws["A18"] = "備考: 振込先 見本銀行 鶴見支店 普通 1234567"
    ws["A18"].alignment = Alignment(vertical="top", wrap_text=True)
    exp = {"F9": 360000, "F10": 90000, "F11": 18400, "F12": 10000, "F13": 478400, "F14": 46840, "F15": 800, "F16": 526040}
    wb.save(OUT / "sample_invoice.xlsx"); manifest["sample_invoice.xlsx"] = exp


def estimate():
    wb = Workbook(); ws = wb.active; ws.title = "見積書"
    setup_a4(ws); widths(ws, {"A": 4, "B": 30, "C": 10, "D": 14, "E": 16})
    ws.merge_cells("A1:E1"); c = ws["A1"]; c.value = "御　見　積　書"; c.font = title_font; c.alignment = Alignment(horizontal="center")
    ws["A2"] = "見積日"; ws["B2"] = "2026年12月1日"; ws["D2"] = "有効期限"; ws["E2"] = "2026年12月31日"
    ws.merge_cells("A3:C3"); ws["A3"] = "サンプルインフラ株式会社　御中"; ws["A3"].font = Font(size=12, bold=True)
    heads = ["No", "工事項目", "数量", "単価", "金額"]
    for i, h in enumerate(heads, start=1):
        cell = ws.cell(row=6, column=i, value=h); cell.border = border_all; cell.fill = head_fill
    rows = [("仮設足場設置", 1, 380000), ("配線工事", 12, 28000), ("機器取付", 6, 45000)]
    for r, (name, qty, price) in enumerate(rows, start=7):
        ws.cell(row=r, column=1, value=r - 6).border = border_all
        ws.cell(row=r, column=2, value=name).border = border_all
        ws.cell(row=r, column=3, value=qty).border = border_all
        c4 = ws.cell(row=r, column=4, value=price); c4.border = border_all; c4.number_format = "#,##0"
        c5 = ws.cell(row=r, column=5, value=f"=C{r}*D{r}"); c5.border = border_all; c5.number_format = "#,##0"
    ws["D10"] = "小計"; ws["E10"] = "=SUM(E7:E9)"; ws["E10"].number_format = "#,##0"
    ws["D11"] = "消費税(10%)"; ws["E11"] = "=ROUNDDOWN(E10*0.1,0)"; ws["E11"].number_format = "#,##0"
    ws["D12"] = "合計"; ws["E12"] = "=E10+E11"; ws["E12"].number_format = "#,##0"; ws["E12"].font = Font(bold=True)
    for r in (10, 11, 12):
        ws.cell(row=r, column=4).border = border_all; ws.cell(row=r, column=5).border = border_all
    exp = {"E7": 380000, "E8": 336000, "E9": 270000, "E10": 986000, "E11": 98600, "E12": 1084600}
    wb.save(OUT / "sample_estimate.xlsx"); manifest["sample_estimate.xlsx"] = exp


def order():
    wb = Workbook(); ws = wb.active; ws.title = "発注書"
    setup_a4(ws, landscape=True); widths(ws, {"A": 4, "B": 26, "C": 12, "D": 10, "E": 14, "F": 16})
    ws.merge_cells("A1:F1"); c = ws["A1"]; c.value = "発　注　書"; c.font = title_font; c.alignment = Alignment(horizontal="center")
    ws["A2"] = "発注日"; ws["B2"] = "2026年12月3日"; ws["E2"] = "発注番号"; ws["F2"] = "PO-2026-045"
    heads = ["No", "品名", "型番", "数量", "単価", "金額"]
    for i, h in enumerate(heads, start=1):
        cell = ws.cell(row=5, column=i, value=h); cell.border = border_all; cell.fill = head_fill
    rows = [("絶縁手袋", "IG-500", 20, 3800), ("検電器", "VD-200", 5, 12500), ("安全帯", "SB-90", 8, 15800)]
    for r, (name, model, qty, price) in enumerate(rows, start=6):
        ws.cell(row=r, column=1, value=r - 5).border = border_all
        ws.cell(row=r, column=2, value=name).border = border_all
        ws.cell(row=r, column=3, value=model).border = border_all
        ws.cell(row=r, column=4, value=qty).border = border_all
        c5 = ws.cell(row=r, column=5, value=price); c5.border = border_all; c5.number_format = "#,##0"
        c6 = ws.cell(row=r, column=6, value=f"=D{r}*E{r}"); c6.border = border_all; c6.number_format = "#,##0"
    ws["E9"] = "合計"; ws["F9"] = "=SUM(F6:F8)"; ws["F9"].number_format = "#,##0"; ws["F9"].font = Font(bold=True)
    ws.cell(row=9, column=5).border = border_all; ws.cell(row=9, column=6).border = border_all
    exp = {"F6": 76000, "F7": 62500, "F8": 126400, "F9": 264900}
    wb.save(OUT / "sample_purchase_order.xlsx"); manifest["sample_purchase_order.xlsx"] = exp


def daily_report():
    wb = Workbook(); ws = wb.active; ws.title = "作業日報"
    setup_a4(ws); widths(ws, {"A": 14, "B": 22, "C": 12, "D": 12, "E": 24})
    ws.merge_cells("A1:E1"); c = ws["A1"]; c.value = "作　業　日　報"; c.font = title_font; c.alignment = Alignment(horizontal="center")
    ws["A2"] = "日付"; ws["B2"] = "2026年12月5日"; ws["C2"] = "天候"; ws["D2"] = "晴れ"
    heads = ["作業者", "現場", "開始", "終了", "作業内容"]
    for i, h in enumerate(heads, start=1):
        cell = ws.cell(row=4, column=i, value=h); cell.border = border_all; cell.fill = head_fill
    rows = [("山田", "鶴見中央3丁目", "08:30", "12:00", "電柱12本の目視点検"), ("佐藤", "鶴見中央3丁目", "08:30", "17:00", "離隔測定と写真記録"), ("鈴木", "市場東中町", "13:00", "17:00", "報告書作成")]
    for r, row in enumerate(rows, start=5):
        for i, v in enumerate(row, start=1):
            ws.cell(row=r, column=i, value=v).border = border_all
    ws["A9"] = "作業件数"; ws["B9"] = "=COUNTA(A5:A7)"; ws["B9"].border = border_all
    ws["A10"] = "特記事項"; ws.merge_cells("B10:E11"); ws["B10"] = "異常なし。次回は変圧器まわりを確認する。"
    ws["B10"].alignment = Alignment(vertical="top", wrap_text=True)
    exp = {"B9": 3}
    wb.save(OUT / "sample_daily_report.xlsx"); manifest["sample_daily_report.xlsx"] = exp


def inspection():
    wb = Workbook(); ws = wb.active; ws.title = "点検表"
    setup_a4(ws); widths(ws, {"A": 8, "B": 30, "C": 16, "D": 12, "E": 20})
    ws.merge_cells("A1:E1"); c = ws["A1"]; c.value = "電柱・電線　点　検　表"; c.font = title_font; c.alignment = Alignment(horizontal="center")
    ws["A2"] = "点検日"; ws["B2"] = "2026年12月5日"; ws["C2"] = "点検者"; ws["D2"] = "山田"
    heads = ["電柱番号", "点検項目", "基準値", "判定", "備考"]
    for i, h in enumerate(heads, start=1):
        cell = ws.cell(row=4, column=i, value=h); cell.border = border_all; cell.fill = head_fill
    rows = [("T-1024", "電線の最低地上高 (m)", 6.0, "OK", "実測 6.4m"), ("T-1024", "建物との離隔 (m)", 1.2, "OK", "実測 1.8m"), ("T-1025", "電柱の傾斜 (度)", 3.0, "NG", "実測 4.1度 要対応"), ("T-1025", "支線の張力", "-", "OK", "")]
    for r, row in enumerate(rows, start=5):
        for i, v in enumerate(row, start=1):
            ws.cell(row=r, column=i, value=v).border = border_all
    ws["A10"] = "判定OK件数"; ws["B10"] = "=COUNTIF(D5:D8,\"OK\")"; ws["B10"].border = border_all
    ws["A11"] = "判定NG件数"; ws["B11"] = "=COUNTIF(D5:D8,\"NG\")"; ws["B11"].border = border_all
    exp = {"B10": 3, "B11": 1}
    wb.save(OUT / "sample_inspection.xlsx"); manifest["sample_inspection.xlsx"] = exp


def grid_form():
    wb = Workbook()
    ws = wb.active
    ws.title = "交付申請書"
    ws.page_setup.paperSize = ws.PAPERSIZE_A4
    ws.page_setup.orientation = "portrait"
    ws.sheet_properties.pageSetUpPr.fitToPage = True
    for col in range(1, 33):
        ws.column_dimensions[get_column_letter(col)].width = 2.2
    fields = [
        ("A1:X1", "交　付　申　請　書"),
        ("A2:F2", "申請日"), ("G2:L2", "2026年12月5日"),
        ("M2:R2", "申請者"), ("S2:X2", "見本　太郎"),
        ("A4:F4", "住所"), ("G4:X4", "横浜市鶴見区鶴見中央3-1-1"),
        ("A6:F6", "事業名"), ("G6:X6", "電柱・電線点検のデジタル化事業"),
        ("A8:F8", "交付希望額"), ("G8:L8", 1500000),
        ("M8:R8", "自己負担額"), ("S8:X8", 500000),
        ("A10:F10", "合計"), ("G10:L10", "=G8+S8"),
        ("A12:F12", "備考"), ("G12:X14", "点検対象は市内の電柱120本。成果物は点検表と写真台帳。"),
    ]
    for area, value in fields:
        ws.merge_cells(area)
        for row in ws[area]:
            for cell in row:
                cell.border = border_all
        cell = ws[area.split(":")[0]]
        cell.value = value
        title = cell.coordinate == "A1"
        cell.font = Font(name="Yu Gothic", size=11, bold=title)
        cell.alignment = Alignment(horizontal="center" if title else "left", vertical="center", wrap_text=True)
    ws["G2"].number_format = '[$-ja-JP]ggge"年"m"月"d"日"'
    for ref in ("G8", "S8", "G10"):
        ws[ref].number_format = '#,##0" 円"'
    wb.save(OUT / "sample_grid_form.xlsx")
    manifest["sample_grid_form.xlsx"] = {"G10": 2000000}


def structure_manifest():
    structure = {}
    for name in sorted(manifest):
        wb = load_workbook(OUT / name)
        ws = wb.active
        values = [c for row in ws for c in row if c.value is not None]
        structure[name] = {
            "sheet": ws.title,
            "cells_with_values": len(values),
            "formulas": sum(c.data_type == "f" for c in values),
            "merges": len(ws.merged_cells.ranges),
            "paper": "A4" if str(ws.page_setup.paperSize) == str(ws.PAPERSIZE_A4) else ws.page_setup.paperSize,
            "orientation": ws.page_setup.orientation,
        }
        wb.close()
    return structure


if __name__ == "__main__":
    for make in (invoice, estimate, order, daily_report, inspection, grid_form):
        make()
    for name, data in (("manifest", manifest), ("structure_manifest", structure_manifest())):
        (OUT / f"{name}.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("generated 6 samples and both manifests")
