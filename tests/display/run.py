"""Run one actual display engine against the release executables and independent PDF reader."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from urllib.request import urlopen

from font_package import PINS, inspect
from pdf_geometry import inspect_pdf, check_glyphs
from prepare import ROOT, prepare


def checked_json(url):
    with urlopen(url, timeout=60) as response:
        return json.load(response)


def run(engine, runtime, out):
    out.mkdir(parents=True, exist_ok=True)
    suffix = ".exe" if os.name == "nt" else ""
    web, pdf = (runtime / (name + suffix) for name in ("office-web", "office-pdf"))
    distribution = inspect(runtime)
    with tempfile.TemporaryDirectory(prefix="office-display-") as directory:
        folder = Path(directory)
        prepare(folder)
        server = subprocess.Popen([str(web), "--folder", str(folder), "0"], stdout=subprocess.PIPE,
                                  text=True, encoding="utf8")
        try:
            url = server.stdout.readline().strip().rstrip("/")
            assert url.startswith("http://127.0.0.1:"), url
            for name, checksum in PINS.items():
                if "CJK" in name:
                    with urlopen(url + "/fonts/" + name) as response:
                        assert hashlib.sha256(response.read()).hexdigest() == checksum, name
            geometry = {}
            for source in sorted(folder.glob("*.jslide")):
                base = url + "/files/" + source.name
                view = checked_json(base + "/api/document")
                check = checked_json(base + "/api/pdf/check")
                output = out / (source.stem + ".pdf")
                subprocess.run([str(pdf), str(source), str(output)], check=True, capture_output=True)
                with urlopen(base + "/api/pdf", timeout=120) as response:
                    assert output.read_bytes() == response.read()
                positions = inspect_pdf(output, source, view)
                missing = [p["page"] for p in positions if p["end_missing"]]
                assert check["overflow_slides"] == missing, (source, check, missing)
                geometry[source.name] = {"check": check, "pages": positions}
            for name in ["report.jmd", "contract.jmd", "estimate.jsheet"]:
                assert checked_json(url + "/files/" + name + "/api/pdf/check") == {"overflow_slides": [], "unplaced_content_slides": []}
            contract = folder / "contract.jmd"
            unsigned = out / "contract-cli.pdf"
            subprocess.run([str(pdf), str(contract), str(unsigned)], check=True, capture_output=True)
            import pymupdf
            with pymupdf.open(unsigned) as doc:
                text = "".join(page.get_text() for page in doc)
                compact = "".join(text.split())
                for name in ["甲", "乙", "勅使河原小百合", "長谷川エリカ美咲", "㊞"]:
                    assert name in compact, (name, compact)
                assert "記名押印しました" not in compact
            result = out / (engine + ".json")
            cmd = [os.getenv("DISPLAY_NODE", "node"), str(ROOT / "tests/display/browser.cjs"), engine, url, str(result)]
            if os.getenv("DISPLAY_BROWSER_WRAPPER"):
                cmd = [os.environ["DISPLAY_BROWSER_WRAPPER"], *cmd]
            subprocess.run(cmd, check=True)
            report = json.loads(result.read_text(encoding="utf8"))
            check_glyphs(report)
            assert report["contract_sha256"] == hashlib.sha256(unsigned.read_bytes()).hexdigest()
            signed_cli = out / "contract-after-record.pdf"
            subprocess.run([str(pdf), str(contract), str(signed_cli)], check=True, capture_output=True)
            assert signed_cli.read_bytes() == unsigned.read_bytes()
            changed = out / "stale-contract-cli.pdf"
            subprocess.run([str(pdf), str(folder / "contract-stale.jmd"), str(changed)], check=True, capture_output=True)
            assert hashlib.sha256(changed.read_bytes()).hexdigest() == report["stale_sha256"]
            report.update({"pdf_geometry": geometry, "distribution": distribution})
            result.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
            print(f"{engine}: {len(report['views'])} rooms, {len(geometry)} actual PDFs, 0 failures", flush=True)
        finally:
            server.terminate()
            server.wait(timeout=20)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", choices=["chromium", "edge", "webkit"])
    parser.add_argument("runtime", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    run(args.engine, args.runtime.resolve(), args.output.resolve())
