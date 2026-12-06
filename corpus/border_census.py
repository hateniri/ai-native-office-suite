"""Count physical cell edges in the pinned CONV-5 inputs and reconcile xlsx2report."""
import argparse
import csv
import hashlib
import json
import posixpath
import re
import sys
from collections import Counter, defaultdict
from io import BytesIO
from pathlib import Path
from typing import NamedTuple
from xml.etree import ElementTree as ET
from zipfile import ZipFile


MANIFEST = Path(__file__).with_name("inputs.tsv")
SIDES = ("top", "bottom", "left", "right")
NATIVE = {"thin", "medium", "thick", "double"}
EXTENDED = NATIVE | {"hair", "dotted", "dashed"}


class Edge(NamedTuple):
    input: str
    sheet: str
    cell: str
    side: str
    line: str
    color: str
    direction: str
    merge: str
    role: str
    position: str
    print_area: str
    hidden: str
    mapping: str
    first_supported: str


def address(ref):
    match = re.fullmatch(r"\$?([A-Z]+)\$?([1-9][0-9]*)", ref)
    if not match:
        raise ValueError(f"expected an A1 address: {ref!r}")
    col = 0
    for letter in match[1]:
        col = col * 26 + ord(letter) - ord("A") + 1
    return int(match[2]), col


def cell_ref(row, col):
    letters = ""
    while col:
        col, digit = divmod(col - 1, 26)
        letters = chr(ord("A") + digit) + letters
    return f"{letters}{row}"


def rectangle(ref):
    start, _, end = ref.partition(":")
    return (*address(start), *address(end or start))


def relationships(package, part):
    directory, name = posixpath.split(part)
    rels = posixpath.join(directory, "_rels", name + ".rels")
    result = {}
    for rel in ET.fromstring(package.read(rels)):
        if rel.get("TargetMode") != "External":
            target = posixpath.normpath(posixpath.join(directory, rel.attrib["Target"]))
            result[rel.attrib["Id"]] = (rel.attrib["Type"].rsplit("/", 1)[-1], target.lstrip("/"))
    return result


def flag(value):
    return value in ("1", "true")


def read_styles(root):
    borders = []
    for border in root.findall("{*}borders/{*}border"):
        edges = {}
        directions = [d.lower() for d in ("Up", "Down") if flag(border.get("diagonal" + d))]
        diagonal_direction = "unspecified"
        if directions:
            diagonal_direction = "both" if len(directions) == 2 else directions[0]
        for edge in border:
            line = edge.get("style")
            if line in (None, "none"):
                continue
            side = edge.tag.rsplit("}", 1)[-1]
            color = edge.find("{*}color")
            value = "absent"
            if color is not None:
                value = " ".join(f"{k}={v}" for k, v in sorted(color.attrib.items())) or "empty"
            direction = diagonal_direction if side == "diagonal" else ""
            edges[side] = (line, value, direction)
        borders.append(edges)

    def border_id(xf):
        if flag(xf.get("applyBorder", "1")) and "borderId" in xf.attrib:
            return int(xf.attrib["borderId"])
        return None

    bases = [border_id(xf) for xf in root.findall("{*}cellStyleXfs/{*}xf")]
    formats = []
    for xf in root.findall("{*}cellXfs/{*}xf"):
        index = border_id(xf)
        if index is None and bases and "xfId" in xf.attrib:
            index = bases[int(xf.attrib["xfId"])]
        formats.append(borders[index or 0] if borders else {})
    return formats or [{}]


def print_areas(book, sheets):
    areas = defaultdict(list)
    sheet_names = [sheet.attrib["name"] for sheet in sheets]
    for name in book.findall("{*}definedNames/{*}definedName"):
        if name.get("name") != "_xlnm.Print_Area":
            continue
        local = name.get("localSheetId")
        scoped = sheet_names[int(local)] if local is not None else None
        # Split unions only at commas outside quoted worksheet names.
        for item in re.split(r",(?=(?:[^']*'[^']*')*[^']*$)", name.text or ""):
            prefix, sep, ref = item.rpartition("!")
            sheet = prefix if sep else scoped
            if sheet and sheet.startswith("'") and sheet.endswith("'"):
                sheet = sheet[1:-1].replace("''", "'")
            if sheet not in sheet_names:
                raise ValueError(f"unknown sheet in Print_Area: {item!r}")
            if scoped is not None and scoped != sheet:
                raise ValueError(f"conflicting Print_Area scope: {item!r}")
            areas[sheet].append(rectangle(ref))
    return areas


def merge_position(bounds, row, col, side):
    if bounds is None:
        return "unmerged", "unmerged"
    top, left, bottom, right = bounds
    role = "anchor" if (row, col) == (top, left) else "follower"
    if side not in SIDES:
        return role, side
    perimeter = {"top": row == top, "bottom": row == bottom,
                 "left": col == left, "right": col == right}
    return role, "perimeter" if perimeter[side] else "interior"


def projections(border):
    lines = {side: border[side][0] for side in SIDES if side in border}
    preset = "override"
    if len(lines) == 4:
        if set(lines.values()) == {"thin"}:
            preset = "all-thin"
        elif set(lines.values()) == {"thick"}:
            preset = "outer-thick-inner-thin"
    # Proposal A may override an all-hair cell with existing side values.
    all_hair_fits = len(lines) == 4 and set(lines.values()) <= NATIVE | {"hair"}
    for side, (line, color, direction) in sorted(border.items()):
        mapping = "unsupported"
        if side in SIDES and line in NATIVE:
            mapping, first = preset, "current"
        elif side in SIDES and line == "hair" and all_hair_fits:
            first = "A"
        elif side in SIDES and line in EXTENDED:
            first = "B"
        elif side == "diagonal" and line in EXTENDED and direction in ("up", "down", "both"):
            first = "C"
        else:
            first = "unrepresented"
        yield side, line, color, direction, mapping, first


def scan_sheet(input_name, sheet, xml, formats, areas, stats):
    merges = defaultdict(list)
    for merge in xml.findall("{*}mergeCells/{*}mergeCell"):
        ref = merge.attrib["ref"]
        bounds = rectangle(ref)
        for row in range(bounds[0], bounds[2] + 1):
            merges[row].append((ref, bounds))
        stats["merges"] += 1

    column_styles = {}
    hidden_cols = set()
    for column in xml.findall("{*}cols/{*}col"):
        span = range(int(column.attrib["min"]), int(column.attrib["max"]) + 1)
        if "style" in column.attrib:
            style = int(column.attrib["style"])
            column_styles.update(dict.fromkeys(span, style))
            stats["bordered_column_defaults"] += bool(formats[style])
        if flag(column.get("hidden")):
            hidden_cols.update(span)
    props = xml.find("{*}sheetFormatPr")
    default_hidden = props.get("zeroHeight", "0") if props is not None else "0"
    sheet_hidden = sheet.get("state", "visible") != "visible"
    stats["sheets"] += 1
    stats["sheets_with_print_area"] += bool(areas)
    row_num = 0
    for row in xml.findall("{*}sheetData/{*}row"):
        row_num = int(row.get("r", row_num + 1))
        row_hidden = flag(row.get("hidden", default_hidden))
        if "s" in row.attrib:
            stats["bordered_row_defaults"] += bool(formats[int(row.attrib["s"])])
        col = 0
        for cell in row.findall("{*}c"):
            ref = cell.get("r") or cell_ref(row_num, col + 1)
            r, col = address(ref)
            stats["cells"] += 1
            style = int(cell.get("s", row.get("s", column_styles.get(col, 0))))
            border = formats[style]
            if not border:
                continue
            stats["border_cells"] += 1
            merge, bounds = next(((merged_ref, rect) for merged_ref, rect in merges[r]
                                  if rect[1] <= col <= rect[3]), ("", None))
            area = "unspecified"
            if areas:
                inside = any(top <= r <= bottom and left <= col <= right
                             for top, left, bottom, right in areas)
                area = "inside" if inside else "outside"
            hidden = "+".join(label for label, active in (
                ("sheet", sheet_hidden), ("row", row_hidden), ("column", col in hidden_cols)
            ) if active) or "visible"
            for side, line, color, direction, mapping, first in projections(border):
                role, position = merge_position(bounds, r, col, side)
                yield Edge(input_name, sheet.attrib["name"], ref, side, line, color, direction,
                           merge, role, position, area, hidden, mapping, first)


def scan_book(data, name):
    stats = dict.fromkeys(("sheets", "sheets_with_print_area", "cells", "border_cells", "merges",
                           "bordered_column_defaults", "bordered_row_defaults"), 0)
    edges = []
    with ZipFile(BytesIO(data)) as package:
        book_part, = [p for kind, p in relationships(package, "").values() if kind == "officeDocument"]
        rels = relationships(package, book_part)
        styles_part, = [p for kind, p in rels.values() if kind == "styles"]
        styles = ET.fromstring(package.read(styles_part))
        formats = read_styles(styles)
        stats["bordered_default_xf"] = int(bool(formats[0]))
        stats["dxf_borders"] = len(styles.findall("{*}dxfs/{*}dxf/{*}border"))
        book = ET.fromstring(package.read(book_part))
        sheets = book.findall("{*}sheets/{*}sheet")
        areas = print_areas(book, sheets)
        for sheet in sheets:
            rid, = [v for k, v in sheet.attrib.items() if k.endswith("}id")]
            kind, part = rels[rid]
            if kind != "worksheet":
                raise ValueError(f"unexpected sheet type: {name} {part}")
            xml = ET.fromstring(package.read(part))
            edges.extend(scan_sheet(name, sheet, xml, formats, areas[sheet.attrib["name"]], stats))
    return stats, edges


def reconcile(name, stats, edges, report, report_dir):
    measured = Counter((f"{e.sheet}!{e.cell}/{e.side}", f"No layout border for {e.side}={e.line}.")
                       for e in edges if e.mapping == "unsupported")
    reported = Counter((c["location"], c["reason"]) for c in report["repair_candidates"]
                       if c["code"] == "unsupported_border")
    if measured != reported:
        raise ValueError(f"{name}: unsupported_border difference: "
                         f"{(measured - reported).most_common(1)}, {(reported - measured).most_common(1)}")
    for key in ("cells", "merges"):
        if stats[key] != report["structure"][key]:
            raise ValueError(f"{name}: {key} differs from xlsx2report")

    expected = {}
    for edge in edges:
        border = expected.setdefault((edge.sheet, edge.cell), {"range": edge.cell, "preset": "none"})
        if edge.mapping == "unsupported":
            border.setdefault("x-xlsx:unmapped_edges", {})[edge.side] = edge.line
            if edge.direction and edge.direction != "unspecified":
                border["x-xlsx:diagonal_direction"] = edge.direction
        elif edge.mapping == "override":
            border[edge.side] = edge.line
        else:
            border["preset"] = edge.mapping
    document = json.loads((report_dir / report["artifacts"]["jsheet"]).read_bytes())
    for sheet in document["sheets"]:
        for border in sheet.get("borders", []):
            key = (sheet["name"], border["range"])
            if expected.pop(key, None) != border:
                raise ValueError(f"{name}: .jsheet border differs at {key}")
    if expected:
        raise ValueError(f"{name}: .jsheet is missing {len(expected)} cell borders")


def estimates(edges):
    counts = Counter(e.first_supported for e in edges)
    remaining = len(edges) - counts["current"]
    result = {"current": remaining}
    for option in ("A", "B", "C"):
        remaining -= counts[option]
        result[option] = remaining
    return result


def breakdown(edges, *fields):
    totals, unsupported = Counter(), Counter()
    for edge in edges:
        key = tuple(getattr(edge, field) for field in fields)
        totals[key] += 1
        if edge.mapping == "unsupported":
            unsupported[key] += 1
    return [dict(zip(fields, key), edges=n, unsupported=unsupported[key])
            for key, n in sorted(totals.items())]


def census(inputs, report_path, edge_path):
    with MANIFEST.open(encoding="utf-8") as manifest:
        catalog = list(csv.DictReader(manifest, delimiter="\t"))
    report = json.loads(report_path.read_bytes())
    reported = {f["input"]: f for f in report["files"]}
    names = {item["input"] for item in catalog}
    if names != set(reported) or len(names) != len(catalog) or len(names) != len(report["files"]):
        raise ValueError("manifest and report file lists differ")
    candidates = sum(len(f.get("repair_candidates", [])) for f in reported.values())
    if candidates != report["summary"]["repair_candidates"]:
        raise ValueError("report summary and individual repair candidates differ")
    files, edges = [], []
    for item in sorted(catalog, key=lambda item: item["input"]):
        name = item["input"]
        path = inputs / name
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != item["sha256"]:
            raise ValueError(f"{name}: SHA-256 mismatch")
        entry = reported[name]
        if path.suffix == ".xls":
            if entry["status"] != "failed" or not any(
                e["code"] == "unsupported_format" for e in entry["diagnostics"]["errors"]
            ):
                raise ValueError(f"{name}: expected legacy XLS failure")
            files.append({"input": name, "status": "legacy_xls"})
            continue
        if entry["status"] != "success" or entry["source_sha256"] != item["sha256"]:
            raise ValueError(f"{name}: expected report from the pinned XLSX")
        stats, rows = scan_book(data, name)
        reconcile(name, stats, rows, entry, report_path.parent)
        files.append({"input": name, "status": "xlsx", **stats, "edges": len(rows),
                      "remaining": estimates(rows)})
        edges.extend(rows)

    if edge_path:
        with edge_path.open("w", encoding="utf-8", newline="") as output:
            writer = csv.writer(output, delimiter="\t", lineterminator="\n")
            writer.writerow(Edge._fields)
            writer.writerows(edges)
    return {
        "files": files, "edges": len(edges), "remaining": estimates(edges),
        "all_repair_candidates": candidates,
        "by_line_side": breakdown(edges, "line", "side"),
        "by_mapping": breakdown(edges, "mapping"),
        "by_color": breakdown(edges, "color"),
        "by_direction": breakdown((e for e in edges if e.side == "diagonal"), "direction"),
        "by_placement": breakdown(edges, "position", "role", "print_area", "hidden"),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("report", type=Path, help="xlsx2report report.json for the same inputs")
    parser.add_argument("--edges", type=Path, help="write the full physical-edge ledger as UTF-8 TSV")
    args = parser.parse_args()
    result = census(args.inputs, args.report, args.edges)
    sys.stdout.buffer.write((json.dumps(result, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode())
