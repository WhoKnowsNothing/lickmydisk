"""Unpack a local distribution, run the demo renderer and exercise the CLI."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument("zip", type=Path)
p.add_argument("--screens", type=Path, help="New directory for built-in demo PNGs")
p.add_argument("--compare", action="store_true")
p.add_argument("--cache", action="store_true")
p.add_argument("--pnpm", action="store_true")
p.add_argument("--recycle", action="store_true")
args = p.parse_args()

with tempfile.TemporaryDirectory(prefix="lmd-package-") as temp:
    base = Path(temp)
    files = ["lickmydisk.exe", "lmd.exe", "LICENSE.txt", "README.zh-CN.txt",
             "THIRD-PARTY-NOTICES.txt"]
    with zipfile.ZipFile(args.zip) as package:
        if sorted(package.namelist()) != sorted(files + ["SHA256SUMS.txt"]):
            raise RuntimeError("Unexpected archive contents")
        digests = []
        for name in files:
            data = package.read(name)
            (base / name).write_bytes(data)
            digests.append(f"{hashlib.sha256(data).hexdigest()}  {name}\n")
        if sorted(digests) != sorted(package.read("SHA256SUMS.txt").decode("ascii").splitlines(True)):
            raise RuntimeError("Incorrect checksums")
    output = args.screens.resolve() if args.screens else base / "screens"
    output.mkdir(parents=True)
    for page in ("overview", "projects", "preview", "map", "timeline"):
        path = output / f"{page}.png"
        subprocess.run([base / "lickmydisk.exe", "--demo", "--snapshot", page, path],
                       cwd=base, timeout=20, check=True)
        data = path.read_bytes()
        if not data.startswith(b"\x89PNG\r\n\x1a\n") or len(data) < 30000:
            raise RuntimeError(f"Invalid demo frame: {page}")
        print(page, struct.unpack_from(">II", data, 16), len(data), flush=True)
    flags = ["--" + k for k in ("compare", "cache", "pnpm", "recycle") if getattr(args, k)]
    subprocess.run([sys.executable, ROOT / "tests/verify.py", "--exe", base / "lmd.exe",
                    *flags], cwd=base, check=True)
