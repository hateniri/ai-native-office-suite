"""Construct isolated test inputs, including clearly overfull saved decks."""
import copy
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests/fixtures/display"


def prepare(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for source in FIXTURES.iterdir():
        shutil.copyfile(source, folder / source.name)
    shutil.copyfile(FIXTURES / "contract.jmd", folder / "contract-stale.jmd")
    for count, unplaced in [(1, False), (2, False), (7, True), (1, True)]:
        deck = json.loads((FIXTURES / "proposal.jslide").read_text(encoding="utf8"))
        template = deck["slides"][-1]
        deck["slides"] = []
        for idx in range(count):
            slide = copy.deepcopy(template)
            slide["id"] = f"01KCD1000000000000000W{idx:04d}"
            slide["hidden"] = idx == 5
            items = slide["blocks"][0]["items"]
            del items[1:]
            items[0]["id"] = f"01KCD1000000000000000X{idx:04d}"
            lines = ["収まり確認" + str(n) for n in range(18)] + ["ENDMARK"]
            items[0]["content"][0]["text"] = "\n".join(lines) if count != 1 or not unplaced else "収まる文章"
            if unplaced:
                block = copy.deepcopy(items[0])
                block["id"] = f"01KCD1000000000000000Z{idx:04d}"
                block["content"][0]["text"] = "UNPLACED"
                slide["blocks"].append({"role": "手元資料", "items": [block]})
            deck["slides"].append(slide)
        name = f"overflow-{count}" + ("-unplaced" if unplaced else "") + ".jslide"
        (folder / name).write_text(json.dumps(deck, ensure_ascii=False), encoding="utf8")


if __name__ == "__main__":
    import sys
    prepare(Path(sys.argv[1]))
