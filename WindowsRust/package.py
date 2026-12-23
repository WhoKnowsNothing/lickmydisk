"""Build and verify the local lickmydisk Windows x64 distribution."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent
TARGET = "x86_64-pc-windows-msvc"
BUILD = ROOT / "target" / "package"
OUT = ROOT / "artifacts"


def check_image(data, subsystem):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    optional = pe + 24
    if (data[:2] != b"MZ" or data[pe:pe+6] != b"PE\0\0\x64\x86"
            or struct.unpack_from("<H", data, optional)[0] != 0x20B
            or struct.unpack_from("<H", data, optional + 68)[0] != subsystem
            or any(data[optional+224:optional+232])):
        raise RuntimeError("Expected native x64 PE with the correct subsystem and no CLR header")


def notices():
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1",
        "--filter-platform", TARGET,
    ], cwd=ROOT))
    work = set(meta["workspace_members"])
    packages = {p["id"]: p for p in meta["packages"]}
    deps = {node["id"]: node["deps"] for node in meta["resolve"]["nodes"]}
    queue, used = list(work), set()
    while queue:
        current = queue.pop()
        if current not in used:
            used.add(current)
            queue.extend(d["pkg"] for d in deps[current]
                         if any(k["kind"] != "dev" for k in d["dep_kinds"]))
    sections = ["lickmydisk / Windows x64\nRust dependencies and build tools\n"
                "SQLite is bundled via libsqlite3-sys. SQLite is in the public domain."]
    for key in sorted(used - work, key=lambda i: (packages[i]["name"], packages[i]["version"])):
        pkg = packages[key]
        base = Path(pkg["manifest_path"]).parent
        name, version = pkg["name"], pkg["version"]
        license_files = [f for f in base.iterdir() if f.is_file() and
                         f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))]
        if pkg["license_file"]:
            license_files.append(base / pkg["license_file"])
        section = [f"{name} {version}  {pkg['license'] or ''}",
                   f"https://crates.io/crates/{name}/{version}"]
        for f in sorted(set(license_files)):
            section.extend([f.name, f.read_text(encoding="utf-8-sig").strip()])
        sections.append("\n".join(section))
    return ("\n\n" + "-" * 64 + "\n\n").join(sections).encode("utf-8")


def checksums(contents):
    return "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                   for name, data in contents.items()).encode("ascii")


def main():
    if sys.platform != "win32":
        raise SystemExit("Run on Windows with the Rust MSVC toolchain and Windows SDK.")
    subprocess.run(["cargo", "build", "--release", "--workspace", "--locked",
                    "--target", TARGET, "--target-dir", BUILD], cwd=ROOT, check=True)
    bin_dir = BUILD / TARGET / "release"
    version = subprocess.check_output([bin_dir / "lmd.exe", "--version"], text=True).strip()
    filename = f"lickmydisk-{version}-windows-x64.zip"
    files = {"lickmydisk.exe": (bin_dir / "lickmydisk.exe").read_bytes(),
             "lmd.exe": (bin_dir / "lmd.exe").read_bytes(),
             "README.zh-CN.txt": (ROOT / "USAGE.zh-CN.txt").read_bytes(),
             "LICENSE.txt": (ROOT / "LICENSE.txt").read_bytes(),
             "THIRD-PARTY-NOTICES.txt": notices()}
    check_image(files["lickmydisk.exe"], 2)
    check_image(files["lmd.exe"], 3)
    OUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUT, prefix="package-") as stage:
        folder = Path(stage)
        package = folder / filename
        with zipfile.ZipFile(package, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for name, data in files.items():
                archive.writestr(name, data)
            archive.writestr("SHA256SUMS.txt", checksums(files))
        with zipfile.ZipFile(package) as archive:
            if archive.testzip() or any(archive.read(n) != v for n, v in files.items()):
                raise RuntimeError("Archive content mismatch")
            if checksums(files) != archive.read("SHA256SUMS.txt"):
                raise RuntimeError("Archive checksum mismatch")
        for name, data in files.items():
            (folder / name).write_bytes(data)
        files[filename] = package.read_bytes()
        (folder / "SHA256SUMS.txt").write_bytes(checksums(files))
        for f in folder.iterdir():
            f.replace(OUT / f.name)
    print(OUT / filename)
    print(checksums(files).decode(), end="")


if __name__ == "__main__":
    main()
