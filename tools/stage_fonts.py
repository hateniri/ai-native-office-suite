"""Stage the single font directory shared by the installed Office programs."""
from pathlib import Path
import argparse
import shutil

ASSETS = Path(__file__).resolve().parents[1] / "crates/office-pdf/assets"


def stage(directory):
    directory.mkdir(parents=True, exist_ok=True)
    for source in [*sorted(ASSETS.glob("*.otf")), ASSETS / "OFL-1.1.txt"]:
        shutil.copy2(source, directory / source.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="fonts directory beside the executables")
    stage(parser.parse_args().directory)
