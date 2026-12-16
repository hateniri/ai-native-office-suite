"""Run batch 112's browser measurements against real WebKitGTK DOM nodes."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
import time
from PIL import Image, ImageChops

from check import FILES, ROOT, api, dirty, native_button, native_item, open_file
from driver import Desktop, until, xdo


def original_function(name):
    # The browser acceptance file is an executable. Import its actual function
    # declarations without executing its Playwright runner or editing a 112 test.
    src = (ROOT / "tests/display/browser.cjs").read_text()
    start = re.search(r"^(?:async )?function " + name + r"\(", src, re.M)
    if not start:
        raise ValueError("missing display check " + name)
    return src[start.start() : src.index("\n}", start.end()) + 2]


def measure(d, tool):
    metric = d.js(original_function("measure") + ";return measure(arguments[0]);", tool)
    assert not metric["issue"], metric
    helpers = """
    const engine='webkit';
    const page={locator:selector=>({first(){return this},evaluate(f){return f(document.querySelector(selector))}})};
    const assert={ok:(v,why)=>{if(!v)throw Error(why)},equal:(a,b)=>{if(a!==b)throw Error(a+' != '+b)}};
    """
    face = d.js(
        helpers
        + original_function("physicalFaces")
        + ";const done=arguments[1];physicalFaces(page,arguments[0]).then(done,e=>done({error:String(e)}));",
        metric["font_selector"],
        asynchronous=True,
    )
    assert face["loaded"] and face["distinguishable"], face
    metric["actual"] = face
    if tool == "slides":
        view = api(d, "api/document")
        metric["slides"] = []
        for i in range(len(view["slides"])):
            d.js(
                "document.querySelectorAll('.deck-thumb button')[arguments[0]].click()",
                i,
            )
            result = d.js(
                helpers
                + original_function("board")
                + ";const done=arguments[2];board(page,arguments[0],arguments[1]).then(done,e=>done({error:String(e)}));",
                view,
                i,
                asynchronous=True,
            )
            assert "slots" in result, result
            metric["slides"].append(result)
    return metric


def bounds(w):
    text = subprocess.check_output(["xwininfo", "-id", str(w)], text=True)
    return [
        int(re.search(pattern, text)[1])
        for pattern in (
            r"Absolute upper-left X:\s*(-?\d+)",
            r"Absolute upper-left Y:\s*(-?\d+)",
            r"Width:\s*(\d+)",
            r"Height:\s*(\d+)",
        )
    ]


def shots(d, out, size, revision):
    width, height = size
    listing = []
    d.go("/")
    d.ready()
    main = d.window()
    xdo("windowactivate", "--sync", main)

    def maximized():
        state = subprocess.check_output(
            ["xprop", "-id", main, "_NET_WM_STATE"], text=True
        )
        return all("_NET_WM_STATE_MAXIMIZED_" + axis in state for axis in ("VERT", "HORZ"))

    if not maximized():
        left, top, client_width, _ = bounds(main)
        xdo(
            "mousemove", left + client_width // 2, max(1, top - 8),
            "click", "--repeat", 2, "--delay", 80, 1,
        )
    until(maximized)
    d.wait("innerWidth === arguments[0]", width)

    def snap(name, painted=None):
        time.sleep(0.4)
        path = out / f"{width}x{height}-{name}.png"

        def capture():
            subprocess.run(["scrot", "-o", path], check=True)
            if painted:
                with Image.open(path) as shot:
                    return painted(shot.convert("RGB"))
            if name != "fullscreen":
                return True
            # A WebKitGTK fullscreen transition can finish painting after
            # the DOM reports fullscreen. Both measurement screens are wider
            # than 16:9. Wait for the real player's two dark side margins.
            with Image.open(path) as shot:
                return all(
                    max(shot.convert("RGB").getpixel((x, height // 2))) <= 40
                    for x in (2, width - 4)
                )

        until(capture)
        blob = path.read_bytes()
        assert struct.unpack(">II", blob[16:24]) == (width, height), path
        listing.append(
            dict(
                name=name,
                file=path.name,
                width=width,
                height=height,
                commit=revision,
                viewport=d.js("return [innerWidth,innerHeight]"),
                captured=datetime.now(timezone.utc).isoformat(),
                sha256=hashlib.sha256(blob).hexdigest(),
            )
        )

    # The DOM can resize before WebKit has repainted the newly visible right edge.
    _, top, _, frame_height = bounds(main)
    view_height, band_colour = d.js(
        "return [innerHeight,getComputedStyle(document.querySelector('.appbar')).backgroundColor]"
    )
    rgb = tuple(map(int, re.findall(r"\d+", band_colour)))
    header_y = top + frame_height - view_height + 24
    snap("home", lambda shot: shot.getpixel((width - 24, header_y)) == rgb)
    for tool, name in FILES.items():
        open_file(d, name, tool)
        snap(tool)
    open_file(d, FILES["document"], "document")
    w = d.window()
    left, top, _, _ = bounds(w)
    xdo("mousemove", left + 28, top + 12, "click", 1)
    time.sleep(0.2)
    native_item("開く", "MENU_ITEM")
    snap("native-menu")
    xdo("key", "Escape")
    d.click("#edit")
    d.pointer("#blocks textarea", 3)
    native_item("コピー", "MENU_ITEM")
    snap("edit-context")
    xdo("key", "Escape")
    dirty(d, "閉じる前の入力")
    xdo("key", "alt+F4")
    native_button("保存して閉じる", False)
    snap("close-confirm")
    native_button("キャンセル")
    d.click("#save")
    d.wait("!document.querySelector('#receipt').hidden")
    with tempfile.TemporaryDirectory() as tmp:
        background_path = Path(tmp) / "editor.png"
        subprocess.run(["scrot", "-o", background_path], check=True)
        with Image.open(background_path) as image:
            editor = image.convert("RGB")
    d.click("#export-pdf")

    def chooser_window():
        result = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", "^PDF に書き出す$"],
            capture_output=True, text=True,
        )
        return result.stdout.splitlines()[0] if result.returncode == 0 else None

    left, top, dialog_width, dialog_height = bounds(until(chooser_window))
    # Opening the GTK window maps its frame before its filename and path rows
    # paint. Wait for those rows to replace the editor behind the dialog.
    region = (left + 12, top + 4, left + dialog_width - 12, top + min(96, dialog_height))
    before = editor.crop(region)

    def chooser_painted(shot):
        delta = ImageChops.difference(before, shot.crop(region)).convert("L")
        return sum(delta.histogram()[2:]) > delta.width * delta.height // 4

    snap("pdf-chooser", chooser_painted)
    xdo("key", "Escape")
    until(lambda: not chooser_window())
    open_file(d, FILES["slides"], "slides")
    xdo("windowactivate", "--sync", main)

    def start_player():
        if d.js("return !!document.querySelector('.deck-player[open]')"):
            return True
        d.pointer(".deck-play")
        time.sleep(0.5)
        return d.js("return !!document.querySelector('.deck-player[open]')")

    until(start_player)
    until(
        lambda: (
            "_NET_WM_STATE_FULLSCREEN"
            in subprocess.check_output(
                ["xprop", "-id", main, "_NET_WM_STATE"], text=True
            )
        )
    )
    snap("fullscreen")
    xdo("key", "Escape")
    (out / f"screens-{width}.json").write_text(
        json.dumps(listing, indent=2, ensure_ascii=False) + "\n"
    )
    return listing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--screens", nargs=2, type=int)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        d = Desktop(args.binary, tmp, out)
        d.folder.mkdir(parents=True, exist_ok=True)
        for name in FILES.values():
            shutil.copy2(ROOT / "tests/fixtures/display" / name, d.folder / name)
        try:
            d.start()
            d.ready()
            if args.screens:
                commit = (
                    os.environ.get("JK_PRODUCT_REV")
                    or subprocess.check_output(
                        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
                    ).strip()
                )
                shots(d, out, tuple(args.screens), commit)
            else:
                rows = []
                for width, height in [(1280, 640), (1536, 784)]:
                    d.dimensions(width, height)
                    for tool, name in FILES.items():
                        print(f"Measuring {width}x{height} {tool}", flush=True)
                        open_file(d, name, tool)
                        row = measure(d, tool)
                        assert (row["width"], row["height"]) == (width, height), row
                        rows.append(row)
                (out / "display.json").write_text(
                    json.dumps(rows, ensure_ascii=False, indent=2) + "\n"
                )
                print("8 native views; violations", sum(len(r["issue"]) for r in rows))
        finally:
            d.stop()


if __name__ == "__main__":
    main()
