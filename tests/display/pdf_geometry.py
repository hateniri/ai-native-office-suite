"""Independently inspect actual PDF glyph positions and all four shipped font cmaps."""
import json
import re

import pymupdf
from fontTools.ttLib import TTFont

from font_package import ASSETS, PINS


def flat(text):
    return re.sub(r"\s+", "", text)


def inspect_pdf(file, source, view):
    deck = json.loads(source.read_text(encoding="utf8"))
    by_layout = {item["name"]: item["placeholders"] for item in view["layouts"]}
    result = []
    with pymupdf.open(file) as pdf:
        assert len(pdf) == len(deck["slides"])
        assert pdf.metadata["title"] == deck["meta"]["title"]
        for index, (page, slide) in enumerate(zip(pdf, deck["slides"])):
            assert abs(page.rect.width / page.rect.height - 16 / 9) < 0.0001
            slots = {}
            for place in by_layout[slide["layout"]]:
                box = place["box"]
                slots[place["role"]] = pymupdf.Rect(
                    box["x"] * page.rect.width / 1920, box["y"] * page.rect.height / 1080,
                    (box["x"] + box["w"]) * page.rect.width / 1920,
                    (box["y"] + box["h"]) * page.rect.height / 1080)
            words = {role: [] for role in slots}
            for block in page.get_text("rawdict")["blocks"]:
                for line in block.get("lines", []):
                    for span in line["spans"]:
                        for char in span["chars"]:
                            bounds = pymupdf.Rect(char["bbox"])
                            roles = [r for r, rect in slots.items() if (rect + (-1, -1, 1, 1)).contains(bounds)]
                            assert len(roles) == 1, (index + 1, char["c"], bounds, slots)
                            words[roles[0]].append(char["c"])
            fields = {role: flat("".join(chars)) for role, chars in words.items()}
            assert flat(slide["title"]) in fields["title"]
            for group in slide["blocks"]:
                if group["role"] not in fields:
                    assert "UNPLACED" not in flat(page.get_text())
                    continue
                for block in group["items"]:
                    body = flat(block["content"][0]["text"])
                    if "ENDMARK" in body:
                        assert "収まり確認0" in fields[group["role"]] and "ENDMARK" not in fields[group["role"]]
                    else:
                        assert body in fields[group["role"]], (index, group["role"], body, fields)
            assert "JK-SECRET" not in page.get_text()
            assert "枠に収まらない文字を省略しています" not in page.get_text()
            result.append({"page": index + 1, "roles": fields, "end_missing": "ENDMARK" in str(slide["blocks"]) and "ENDMARK" not in page.get_text()})
    return result


def check_glyphs(report):
    for name in PINS:
        if "CJK" in name:
            with TTFont(ASSETS / name) as face:
                cmap = face.getBestCmap()
                for ch in report.get("glyphs", {}).get(name, ""):
                    assert ord(ch) in cmap, (name, ch, hex(ord(ch)))
