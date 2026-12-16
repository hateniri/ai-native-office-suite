"""Exercise the installed executable. All files and OS settings belong to this run."""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.parse import quote

from driver import Desktop, until, xdo
from reference import WebReference

ROOT = Path(__file__).resolve().parents[2]
FILES = {
    "document": "report.jmd",
    "sheet": "estimate.jsheet",
    "slides": "proposal.jslide",
    "contract": "contract.jmd",
}


def open_file(d, name, tool):
    d.go("/files/" + quote(name) + "/")
    d.ready(tool)


def save(d):
    d.click("#save")
    d.wait(
        "!document.querySelector('#receipt').hidden && document.querySelector('#status').textContent==='保存済み'"
    )


def sample(d):
    d.ready()
    print("Native entrance", flush=True)
    assert d.js("return document.title") == "JKオフィス"
    assert xdo("getwindowname", d.window()) == "JKオフィス"
    d.click(".tool[data-tool=sheet] a")
    d.ready("sheet")
    d.wait("document.querySelector('.figures').textContent.includes('¥631,702')")
    assert (
        d.js(
            "return [...document.fonts].filter(f=>f.status==='loaded' && f.family.startsWith('Office')).length"
        )
        == 4
    )
    path = d.folder / d.js("return document.querySelector('#filename').textContent")
    before = path.read_bytes()
    xdo("windowactivate", "--sync", d.window())
    xdo("key", "Right")
    xdo("type", "3")
    xdo("key", "Return")
    d.wait(
        "document.querySelector('.grid tr[data-row=\"0\"] td[data-column=\"5\"]').textContent==='¥105,000'"
    )
    assert path.read_bytes() == before
    save(d)
    assert path.read_bytes() != before
    assert d.js(
        "return !document.querySelector('#error').textContent && document.querySelector('.figures').textContent.includes('見積合計')"
    )
    return dict(
        sample=path.name,
        saved_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
        live_total="¥105,000",
    )


def native_item(label, role):
    # GTK accessibility exposes the real native dialog and its actual button labels.
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    def find():
        root = Atspi.get_desktop(0)
        children = lambda node: [
            node.get_child_at_index(i) for i in range(node.get_child_count())
        ]
        stack = children(root)
        while stack:
            item = stack.pop()
            try:
                if (
                    item.get_name() == label
                    and item.get_role() == getattr(Atspi.Role, role)
                    and item.get_state_set().contains(Atspi.StateType.SHOWING)
                ):
                    return item
                if item.get_role() not in (
                    Atspi.Role.DOCUMENT_WEB,
                    Atspi.Role.DOCUMENT_FRAME,
                ):
                    stack.extend(children(item))
            except Exception:
                continue
        return None

    return until(find)


def native_button(label, activate=True):
    button = native_item(label, "PUSH_BUTTON")
    if activate:
        assert button.do_action(0)


def popup_windows():
    tree = subprocess.check_output(["xwininfo", "-root", "-children"], text=True)
    visible = []
    for window in re.findall(r"^\s+(0x[0-9a-fA-F]+)\s+\"", tree, re.M):
        kind = subprocess.check_output(
            ["xprop", "-id", window, "_NET_WM_WINDOW_TYPE"], text=True
        )
        if "MENU" in kind:
            info = subprocess.check_output(["xwininfo", "-id", window], text=True)
            if "Map State: IsViewable" in info:
                visible.append(window)
    return visible


def dirty(d, text):
    if d.js(
        "return document.querySelector('#edit').getAttribute('aria-pressed')!=='true'"
    ):
        d.click("#edit")
    d.fill("#blocks textarea", text)
    d.wait("document.querySelector('#status').dataset.state==='dirty'")


def close_dialog(d, button):
    xdo("windowactivate", "--sync", d.window())
    xdo("key", "alt+F4")
    for label in ("保存して閉じる", "保存せずに閉じる", "キャンセル"):
        native_button(label, False)
    native_button(button)


def api(d, endpoint):
    return d.js(
        "const done=arguments[arguments.length-1];fetch(location.pathname+arguments[0]).then(r=>r.json()).then(done,e=>done(String(e)))",
        endpoint,
        asynchronous=True,
    )


def create_templates(d, web):
    d.go("/")
    d.ready()
    created = {}
    parity = {}
    for tool, extension in [
        ("document", "jmd"),
        ("sheet", "jsheet"),
        ("slides", "jslide"),
        ("contract", "jmd"),
    ]:
        title = "現地-" + tool
        d.click(f'.tool[data-tool="{tool}"] .create')
        d.fill("#create-name", title)
        d.click("#create button[type=submit]")
        d.ready(tool)
        assert d.js("return document.title") == title + " ｜ JKオフィス"
        print("Created", tool, flush=True)
        model = api(d, "api/document")
        assert model["header"]["title"] == title
        if tool == "sheet":
            assert [sheet["name"] for sheet in model["sheets"]] == ["明細", "見積書"]
        elif tool == "slides":
            assert [slide["layout"] for slide in model["slides"]] == [
                "title",
                "title-and-body",
                "title-and-body",
                "title-and-body",
            ]
        elif tool == "contract":
            assert "委託業務" in d.js(
                "return document.querySelector('#blocks').innerText"
            )
        else:
            assert len(model["blocks"]) >= 4 and "今週" in d.js(
                "return document.querySelector('#blocks').innerText"
            )
        created[tool] = title + "." + extension
        document = d.folder / created[tool]
        parity[tool] = web.compare_created(tool, title, document)
        before = document.read_bytes()
        save(d)
        assert document.read_bytes() == before
        parity[tool]["unchanged_save"] = True
        d.go("/")
        d.ready()
    return created, parity


def round_trip_pack(d, name, web):
    open_file(d, name, "sheet")
    assert api(d, "api/document")["sheets"]
    d.click("#templates summary")
    d.wait(
        "document.querySelector('#pack-status').textContent.length>0 || document.querySelector('#pack-list').children.length>0"
    )
    fixture = ROOT / "docs/examples/power-of-attorney.choba-pack"
    # The W3C file selection operation supplies the on-disk fixture to the
    # production HTML input and fires its regular change event.
    field = d.call(
        "POST", d.session + "/element", {"using": "css selector", "value": "#pack-file"}
    )
    key = field["element-6066-11e4-a52e-4f735466cecf"]
    d.call("POST", d.session + "/element/" + key + "/value", {"text": str(fixture)})
    d.wait("document.querySelector('#pack-list').textContent.includes('委任状')")
    native = api(d, "api/templates")
    assert "01KBY400000000000000000000" in json.dumps(native)
    same_packs = web.compare_pack(name, fixture, native)
    assert same_packs["packs"]
    for pack in same_packs["packs"]:
        for field in ["name", "version", "publisher", "industry", "license"]:
            assert str(pack[field]) in d.js(
                "return document.querySelector('#pack-list').textContent"
            )
    d.click("#pack-list button")
    d.wait(
        "document.querySelector('#pack-status').textContent.includes('取り外しました')"
    )
    after = api(d, "api/templates")
    assert after == web.remove_pack(name, same_packs["packs"][0]["pack_id"])
    assert after["packs"] == []
    return same_packs


def edit_and_copy(d, name):
    open_file(d, name, "document")
    dirty(d, "第113の保存")
    d.js("document.activeElement.blur()")
    d.click("#undo")
    d.wait("document.querySelector('#redo').disabled===false")
    assert (
        d.js("return document.querySelector('#blocks textarea').value") != "第113の保存"
    )
    d.click("#redo")
    d.wait("document.querySelector('#blocks textarea').value==='第113の保存'")
    save(d)
    d.click("#save-as")
    d.fill("#copy input", "別名の文章")
    d.click("#copy button[type=submit]")
    d.wait("document.querySelector('#filename')?.textContent==='別名の文章.jmd'")
    assert (d.folder / "別名の文章.jmd").is_file()


def compare_pdfs(d, created, control, out):
    for tool, name in created.items():
        open_file(d, name, tool)
        print("Exporting", tool, flush=True)
        chosen = out / (tool + ".pdf")
        control.write_text(str(chosen))
        d.click("#export-pdf")
        d.wait("!document.querySelector('#open-pdf').hidden")
        assert (
            Path(str(control) + ".suggested").read_text()
            == Path(name).with_suffix(".pdf").name
        )
        cli = out / (tool + "-cli.pdf")
        subprocess.run(
            [d.exe.with_name("office-pdf"), d.folder / name, cli], check=True, env=d.env
        )
        assert (
            chosen.read_bytes() == cli.read_bytes()
            and chosen.read_bytes().startswith(b"%PDF-")
        )
    control.unlink()


def signing_display(d, name):
    open_file(d, name, "contract")
    state = api(d, "api/signing")
    src = d.folder / name
    record_dir = d.folder / ".signing"
    record_dir.mkdir(exist_ok=True)
    record = record_dir / (src.name + ".json")
    doc_id = re.search(r"^id: (\S+)", src.read_text(), re.M)[1]
    signers = [
        dict(
            party=i,
            name=p["name"],
            signed_at="2026-12-15T10:00:00+09:00" if i == 0 else None,
        )
        for i, p in enumerate(state["parties"])
    ]
    record.write_text(
        json.dumps(
            dict(
                document_id=doc_id, content_hash=state["content_hash"], signers=signers
            ),
            ensure_ascii=False,
        )
    )
    open_file(d, src.name, "contract")
    d.wait("document.querySelectorAll('.party .seal').length===1")
    assert d.js(
        "return document.querySelector('#sign').hidden && !document.querySelector('#signing button:not([hidden])')"
    )
    result = d.js(
        "const done=arguments[0];fetch(location.pathname+'api/signing',{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'}).then(r=>done(r.status))",
        asynchronous=True,
    )
    assert result == 405
    original = src.read_text()
    assert "空調設備" in original
    src.write_text(original.replace("空調設備", "給排水設備", 1))
    open_file(d, src.name, "contract")
    d.wait("document.querySelector('#signing').textContent.includes('無効')")
    assert not d.js("return !!document.querySelector('.party .seal')")
    return result


def window_lifecycle(d, created):
    open_file(d, created["document"], "document")
    for selector, expected in [(".toolbar", "none"), ("#blocks", "text")]:
        actual = d.js(
            "const s=getComputedStyle(document.querySelector(arguments[0]));return s.getPropertyValue('user-select') || s.getPropertyValue('-webkit-user-select')",
            selector,
        )
        assert actual == expected, (selector, actual)
    assert d.js(
        "return !document.querySelector('.toolbar').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}))"
    )
    assert not popup_windows()
    d.pointer(".toolbar", 3)
    time.sleep(0.35)
    assert not popup_windows(), "unexpected context menu outside an editing control"
    dirty(d, "外部変更との競合")
    (d.folder / created["document"]).open("ab").write(b"\n")
    print("Close conflict", flush=True)
    close_dialog(d, "保存して閉じる")
    d.wait("!document.querySelector('#error').hidden")
    assert "別の操作で更新" in d.js(
        "return document.querySelector('#error').textContent"
    )
    close_dialog(d, "キャンセル")
    d.wait("document.querySelector('#status').dataset.state==='dirty'")
    close_dialog(d, "保存せずに閉じる")
    until(lambda: not visible_app())
    d.stop()
    d.start(str(d.folder / created["slides"]))
    d.ready("slides")
    count = len(visible_app())
    assert count == 1, count
    subprocess.run(
        [d.exe, created["document"]], cwd=d.folder, env=d.env, check=True, timeout=20
    )
    d.ready("document")
    assert len(visible_app()) == 1 and d.js(
        "return document.querySelector('#undo').disabled"
    )
    dirty(d, "再起動の確認")
    close_dialog(d, "保存して閉じる")
    saved = d.folder / created["document"]
    until(lambda: "再起動の確認" in saved.read_text())
    until(lambda: not visible_app())
    d.stop()
    d.start(str(saved))
    d.ready("document")
    d.wait(
        "document.querySelector('#filename').textContent===arguments[0] && document.querySelector('#blocks').innerText.includes('再起動の確認')",
        saved.name,
    )
    assert d.js(
        "return document.querySelector('#undo').disabled && document.querySelector('#redo').disabled"
    )


def drag_file(d, path):
    source = subprocess.Popen(
        ["/usr/bin/python3", "-B", ROOT / "tests/desktop/drag_source.py", path],
        env=d.env,
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        main = d.window()

        def source_window():
            matches = subprocess.run(
                [
                    "xdotool",
                    "search",
                    "--onlyvisible",
                    "--name",
                    "^JK file drop fixture$",
                ],
                text=True,
                capture_output=True,
            )
            return matches.stdout.strip()

        button = until(source_window)
        xdo("windowmove", main, 0, 0)
        xdo("windowmove", button, 1390, 180, "windowraise", button)
        xdo("mousemove", "--window", button, 65, 35, "mousedown", 1)
        time.sleep(0.25)
        for x in (1440, 1410, 1300, 1190, 1080, 950, 850, 800):
            xdo("mousemove", x, 275)
            time.sleep(0.12)
        xdo("mouseup", 1)
        output, _ = source.communicate(timeout=15)
        assert source.returncode == 0 and "uri-sent" in output
    finally:
        if source.poll() is None:
            source.terminate()
            source.wait(timeout=5)


def check_drops(d, name):
    other = d.profile / "ドロップの確認"
    other.mkdir()
    target = other / "関連文書.jmd"
    shutil.copyfile(d.folder / name, target)
    drag_file(d, target)
    d.ready("document")
    d.wait(
        "document.querySelector('#filename').textContent===arguments[0]", target.name
    )
    invalid = other / "対象外.txt"
    invalid.write_text("試験ファイル")
    drag_file(d, invalid)
    d.wait(
        "document.querySelector('#error').textContent.includes('この種類のファイルは開けません。')"
    )
    d.go("/")
    d.ready()
    d.wait(
        "document.querySelector('#tools').textContent.includes(arguments[0])",
        target.name,
    )
    d.stop()
    d.start()
    d.ready()
    d.wait(
        "document.querySelector('#tools').textContent.includes(arguments[0])",
        target.name,
    )
    return dict(
        opened=target.name, rejected=invalid.name, parent_restored_after_restart=True
    )


def overview(d, control, out, web):
    created, parity = create_templates(d, web)
    same_packs = round_trip_pack(d, created["sheet"], web)
    edit_and_copy(d, created["document"])
    compare_pdfs(d, created, control, out)
    result = signing_display(d, created["contract"])
    window_lifecycle(d, created)
    return dict(
        created=created,
        template_bytes=parity,
        identical_pack_list=same_packs,
        imported_file_sha256=hashlib.sha256(
            (ROOT / "docs/examples/power-of-attorney.choba-pack").read_bytes()
        ).hexdigest(),
        removed_pack_list=[],
        signing_post=result,
        drops=check_drops(d, created["document"]),
        close_choices=3,
        conflict_stayed_open=True,
        restart_undo_disabled=True,
        pdf={
            tool: hashlib.sha256((out / (tool + ".pdf")).read_bytes()).hexdigest()
            for tool in created
        },
    )


def visible_app():
    result = subprocess.run(
        ["xdotool", "search", "--onlyvisible", "--name", "JKオフィス"],
        capture_output=True,
        text=True,
    )
    return result.stdout.splitlines()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--sample", action="store_true")
    args = p.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    control = out / "pdf-destination"
    with tempfile.TemporaryDirectory(prefix="jk-office-") as profile:
        env = {"JK_TEST_PDF_CHOICE": str(control)}
        if not args.sample:
            shim = out / "choose-pdf.so"
            flags = subprocess.check_output(
                ["pkg-config", "--cflags", "--libs", "gtk+-3.0"], text=True
            ).split()
            subprocess.run(
                [
                    "cc",
                    "-shared",
                    "-fPIC",
                    ROOT / "tests/desktop/choose_pdf.c",
                    "-o",
                    shim,
                    *flags,
                    "-ldl",
                ],
                check=True,
            )
            env["LD_PRELOAD"] = str(shim)
        d = Desktop(args.binary, profile, out, env)
        try:
            d.start()
            result = sample(d)
            if not args.sample:
                web = WebReference(Path(profile) / "web-library")
                try:
                    result.update(overview(d, control, out, web))
                finally:
                    web.close()
            (out / "e2e.json").write_text(
                json.dumps(result, ensure_ascii=False, indent=2) + "\n"
            )
            print(json.dumps(result, ensure_ascii=False), flush=True)
        finally:
            d.stop()


if __name__ == "__main__":
    main()
