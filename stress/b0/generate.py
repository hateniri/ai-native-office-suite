"""Seeded, product-independent B-0 inputs. Only the two pilot scales exist."""
from hashlib import sha256, shake_256
from io import BytesIO
import json
from pathlib import Path
from struct import pack
from zipfile import ZipFile, ZipInfo
import zlib

SEED = 115_20261225
META = dict(title="配送計画", language="ja-JP", created_at="2026-12-25T00:00:00Z",
            updated_at="2026-12-25T00:00:00Z")


def uid(n):
    return f"01KBY40000{n:016d}"


def stream(tag, length):
    return shake_256(f"{SEED}/{tag}".encode()).digest(length)


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode()


def digest(data):
    return sha256(data).hexdigest()


def png(width, height, index):
    """Byte-stable RGBA scanlines. The large images have 320 dense rows each."""
    def chunk(key, data):
        return pack(">I", len(data)) + key + data + pack(">I", zlib.crc32(key + data))

    compressor = zlib.compressobj(level=6)
    body = BytesIO()
    color = stream(f"color/{index}", 3) + b"\xff"
    for y in range(height):
        if width == 4000 and y < 320:
            pixels = stream(f"photo/{index}/{y}", width * 4)
        else:
            edge = (y * 3 + index * 5) % width
            pixels = color * edge + b"\xe8\xf2\xf8\xff" * (width - edge)
        body.write(compressor.compress(b"\0" + pixels))
    body.write(compressor.flush())
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", body.getvalue()) + chunk(b"IEND", b""))


def package(main, source, assets):
    entries = {main: source, **assets}
    manifest = dict(format=main.split(".")[1], format_version="1.0", main=main,
                    files=[dict(path=k, sha256=digest(v)) for k, v in entries.items()])
    buf = BytesIO()
    with ZipFile(buf, "w") as archive:
        for name, data in {"manifest.json": encode(manifest), **entries}.items():
            entry = ZipInfo(name, date_time=(2026, 12, 25, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, data)
    return buf.getvalue()


def sheet(n):
    columns = [dict(id=uid(100 + j), name=f"月{j:02d}", type="number") for j in range(18)]
    columns += [
        dict(id=uid(118), name="調整", type="number", formula="= (月00 + 月01 - 月02) * 月03 / 2"),
        dict(id=uid(119), name="他拠点", type="number", formula="= SUM(配送.月00) - 月00"),
    ]
    rows = []
    for i in range(n):
        data = stream(f"row/{i}", 18)
        values = [1 + b % 90 for b in data] + [None, None]
        rows.append(dict(id=uid(1000 + i), cells={c["id"]: v for c, v in zip(columns, values, strict=True)}))
    table = dict(id=uid(2), kind="table", name="配送", columns=columns, rows=rows)
    return encode(dict(format="jsheet", format_version="1.0", id=uid(1), meta=META, sheets=[table]))


def slides(n, *, pixels=(320, 180), body_width=1760):
    layout = dict(name="report", placeholders=[
        dict(role="title", box=dict(x=80, y=50, w=1760, h=130)),
        dict(role="body", box=dict(x=80, y=210, w=body_width, h=800)),
    ])
    assets, pages = {}, []
    for i in range(n):
        k = 100 + 5 * i
        name = f"assets/{uid(k + 4)}.png"
        assets[name] = png(*pixels, i)
        # Divider is the native line shape, drawn by Flow::rule.
        items = [dict(id=uid(k + 1), type="paragraph", content=[dict(t="text", text=f"配送先 {i + 1} の計画")]),
                 dict(id=uid(k + 2), type="divider"),
                 dict(id=uid(k + 3), type="image", attrs=dict(src=name, alt=f"経路図 {i + 1}"))]
        pages.append(dict(id=uid(k), layout="report", title=f"月次報告 {i + 1}",
                          blocks=[dict(role="body", items=items)], notes=""))
    doc = dict(format="jslide", format_version="1.0", id=uid(1), meta=META,
               size=dict(width=1920, height=1080), layouts=[layout], slides=pages)
    return package("slides.jslide", encode(doc), assets), assets


def document(n, assets):
    parts = []
    for i in range(n):
        phrase = f"第{i + 1}地区の配送予定と到着実績を確認し、翌日の車両と担当者を記録する。"
        body = (phrase * 40)[:1000]
        assert len(body) == 1000
        parts.extend(body[j:j+200] for j in range(0, 1000, 200))
    parts += [f"![配送図{i + 1}]({name})" for i, name in enumerate(assets)]
    header = ["---", "format: jmd", 'format_version: "1.0"', f"id: {uid(1)}"]
    header += [f"{k}: {v}" for k, v in META.items()]
    header += ["x-office:block_ids:"] + [f"- {uid(100+i)}" for i in range(len(parts))] + ["---", ""]
    text = "\n".join(header) + "\n" + "\n\n".join(parts) + "\n"
    return package("document.jmd", text.encode(), assets)


def generate(folder):
    folder = Path(folder)
    assets = {f"assets/{uid(10000+i)}.png": png(4000, 3000, i) for i in range(4)}
    entries = []
    for scale in (10, 50):
        deck, pictures = slides(scale)
        for ext, data, info in [
            ("jsheet", sheet(100 * scale), dict(rows=100*scale, columns=20, formulas=200*scale)),
            ("jslide", deck, dict(slides=scale, lines=scale, images=len(pictures), pixels=[320, 180])),
            ("jmd", document(scale, assets), dict(characters=1000*scale, images=4, pixels=[4000, 3000])),
        ]:
            name = f"{ext}_{scale}"
            target = folder / f"{name}.{ext}"
            target.write_bytes(data)
            entries.append(dict(case=name, scale_percent=scale, seed=SEED, **info,
                                input_bytes=len(data), sha256=digest(data)))
    return dict(cases=entries, document_png=[
        dict(path=k, bytes=len(v), sha256=digest(v)) for k, v in assets.items()])
