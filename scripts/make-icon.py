#!/usr/bin/env python3
"""Package the shared lickmydisk artwork. Use Xcode's ictool for macOS previews."""
import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ICON = ROOT / "App/AppIcon.icon"
ART = ROOT / "branding/lickmydisk.png"
ICTOOL = "/Applications/Xcode.app/Contents/Applications/Icon Composer.app/Contents/Executables/ictool"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preview", nargs="?", type=Path, const=ROOT / "build/icon-preview")
    args = parser.parse_args()
    if sys.platform == "win32":
        if args.preview:
            parser.error("--preview requires macOS and Xcode")
        subprocess.run(["cargo", "run", "--release", "--locked", "-p", "lmd-desktop",
                        "--example", "icons"], cwd=ROOT / "WindowsRust", check=True)
    elif sys.platform == "darwin":
        for size, dest in [(1024, ICON / "Assets/lickmydisk.png"), (256, ROOT / "docs/images/icon.png")]:
            subprocess.run(["sips", "-Z", str(size), ART, "--out", dest], check=True)
        if args.preview:
            args.preview.mkdir(parents=True, exist_ok=True)
            for rendition in ("Default", "Dark"):
                for size in ("16", "32", "64", "1024"):
                    out = args.preview / f"{rendition}-{size}.png"
                    subprocess.run([ICTOOL, ICON, "--export-image", "--output-file", out,
                                    "--platform", "macOS", "--rendition", rendition, "--width",
                                    size, "--height", size, "--scale", "1"], check=True)
    else:
        parser.error("Use Windows or macOS")


if __name__ == "__main__":
    main()
