"""Exercise the packaged CLI using only newly created Windows fixtures."""
import argparse
import _winapi
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid

HERE = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--exe", type=Path, default=HERE / "artifacts" / "lmd.exe")
parser.add_argument("--compare", action="store_true")
parser.add_argument("--cache", action="store_true")
parser.add_argument("--pnpm", action="store_true")
parser.add_argument("--recycle", action="store_true")
options = parser.parse_args()
exe = options.exe.resolve(strict=True)
old = HERE.parent / "Windows" / "artifacts" / "smd.exe"


def invoke(binary, *args, code=0):
    if "--yes" in args:
        if binary != exe or not Path(args[1]).resolve().is_relative_to(root):
            raise ValueError("Refusing a non-fixture command")
    p = subprocess.run([binary, *args, "--json"], env=env, capture_output=True,
                       encoding="utf-8", errors="replace", timeout=180, cwd=area)
    if p.returncode != code:
        raise AssertionError((args, p.returncode, p.stdout, p.stderr))
    return json.loads(p.stdout) if not code else None


def put(rel, length=0):
    dest = root / rel
    dest.parent.mkdir(parents=True, exist_ok=True)
    with dest.open("xb") as f:
        f.truncate(length)
    return dest


def choose(paths, yes=False):
    args = ["reclaim", root]
    for p in paths:
        if not p.resolve().is_relative_to(root):
            raise ValueError("Out of scope")
        args.extend(["--item", p])
    if yes:
        args.append("--yes")
    return invoke(exe, *args)


def normalize(value):
    data = value["report"]
    del data["at"], data["free"]
    value["top"].sort(key=lambda x: x["name"])
    data["items"].sort(key=lambda x: x["path"])
    value["selected"].sort()
    return value


with tempfile.TemporaryDirectory(prefix="lmd-verify-") as temp:
    area = Path(temp).resolve()
    root = area / "样本"
    env = os.environ.copy()
    env.update(LMD_HOME=str(area / "profile"), SMD_HOME=str(area / "profile"), NPM_CONFIG_USERCONFIG=str(area / "empty.npmrc"),
               UV_CACHE_DIR=str(root / "test-uv"), PIP_CACHE_DIR=str(root / "test-pip"),
               NPM_CONFIG_CACHE=str(root / "test-npm"), NUGET_PACKAGES=str(root / "test-nuget"),
               DOTNET_CLI_TELEMETRY_OPTOUT="1", DOTNET_NOLOGO="1", NPM_CONFIG_OFFLINE="true")
    (area / "empty.npmrc").touch()
    mb = 1 << 20
    put("工程/package.json")
    put("工程/pnpm-lock.yaml")
    shared = put("工程/node_modules/shared", 2 * mb)
    put("工程/node_modules/own", mb)
    put("rust/Cargo.toml")
    put("rust/target/CACHEDIR.TAG")
    os.link(shared, root / "rust/target/shared")
    os.link(put("rust/target/external", mb), area / "outside")
    put("old/package.json")
    put("old/package-lock.json")
    put("old/node_modules/old", 3 * mb)
    put("py/pyproject.toml")
    put("py/uv.lock")
    put("py/.venv/pyvenv.cfg", 4096)
    put("py/.venv/Lib/blob", mb)
    put(".ollama/models/weights", mb)
    put("OneDrive/private", mb)
    put("rust/.ssh/private", mb)
    put("image.vhdx", 100_000_000)
    put("model.gguf", 100_000_000)
    put("archive.iso", 20_000_000)
    for n in range(300):
        put(f"frame/image-{n:04}.png", 170000)
    deep = "深" * 80
    for n in range(1024):
        put(f"{deep}/{deep}/{deep}/目录项-{n:04}.txt")
    stamp = time.time() - 90 * 86400
    for path in sorted(root.rglob("*"), reverse=True):
        os.utime(path, (stamp, stamp))
    one = root / "工程/node_modules"
    two = root / "rust/target"
    preview = choose([one, two, one])
    assert preview["preview"] and preview["schema"] == 2
    assert preview["estimate"]["additional"] == 2 * mb and preview["estimate"]["immediate"] == 3 * mb
    assert preview["report"]["files"] >= 1330 and preview["report"]["denied"] == 0
    assert shared.exists() and not (area / "profile/history.db").exists()
    invoke(exe, "reclaim", root, "--item", one, "--item", root / "unknown", "--yes", code=1)
    invoke(exe, "scan", root, "--yes", code=2)
    assert shared.exists()
    if options.compare:
        a = normalize(invoke(old, "things", root))
        b = normalize(invoke(exe, "things", root))
        if a != b:
            for key in a["report"]:
                if a["report"][key] != b["report"].get(key):
                    print("Delta", key, a["report"][key], b["report"].get(key))
            raise AssertionError("Report delta")
        print("Windows 0.2.0 parity", b["report"]["files"], b["report"]["allocatedBytes"], b["estimate"])
    assert len(invoke(exe, "hibernate", root / "old")["selected"]) == 1
    assert invoke(exe, "hibernate", root / "old", "--yes")["Completed"] == 1
    assert not (root / "old/node_modules").exists()
    assert invoke(exe, "wake", root / "old")[0]["Restore"] == "npm ci"
    if options.compare:
        assert invoke(old, "wake", root / "old")[0]["Restore"] == "npm ci"
        local = area / "local"
        legacy = local / "SuckMyDisk"
        legacy.mkdir(parents=True)
        (legacy / "history.db").write_bytes((area / "profile/history.db").read_bytes())
        original = env.copy()
        env.pop("LMD_HOME")
        env.pop("SMD_HOME")
        env["LOCALAPPDATA"] = str(local)
        assert invoke(exe, "wake", root / "old")[0]["Restore"] == "npm ci"
        assert not (local / "lickmydisk").exists()
        env = original
    result = choose([one, two], True)
    assert result["Completed"] == 2 and (area / "outside").is_file()
    assert (root / "工程/pnpm-lock.yaml").exists() and not shared.exists()
    print("Project execution and recovery", result["Completed"])
    # Both ends of these junctions are new and inside the temporary directory.
    external = area / "junction-destination"
    external.mkdir()
    sentinel = external / "keep.txt"
    sentinel.write_bytes(b"keep")
    put("links/package.json")
    put("links/package-lock.json")
    put("links/node_modules/file", mb)
    modules = root / "links/node_modules"
    _winapi.CreateJunction(str(external), str(modules / "alias"))
    invoke(exe, "scan", modules / "alias", code=1)
    assert choose([modules], True)["Completed"] == 1
    assert not modules.exists() and sentinel.read_bytes() == b"keep"
    _winapi.CreateJunction(str(external), str(modules))
    invoke(exe, "reclaim", root, "--item", modules, "--yes", code=1)
    assert sentinel.read_bytes() == b"keep"
    modules.rmdir()
    print("Junction target preserved")
    if options.cache:
        examples = [
            put("test-uv/archive-v0/unused/file.bin", 4096),
            put("test-pip/wheels/aa/test/sample-1.0-py3-none-any.whl", 4096),
            put("test-npm/_cacache/index-v5/dummy", 4096),
            put("test-nuget/sample/1.0.0/sample.1.0.0.nupkg", 4096),
        ]
        put("test-uv/CACHEDIR.TAG", 48)
        targets = [root / n for n in ("test-uv", "test-pip", "test-npm", "test-nuget")]
        print([(i["title"],i["warning"], i["action"]) for i in invoke(exe, "things",root)["report"]["items"] if i["kind"] == "Cache"])
        assert set(choose(targets)["selected"]) == set(map(str, targets))
        result = choose(targets, True)
        assert result["Completed"] == 4 and all(not p.exists() for p in examples)
        print("Isolated caches", [e["Action"] for e in result["Entries"]])
        note = put("test-nuget/notes.txt", 1024)
        invoke(exe, "reclaim", root, "--item", targets[-1], "--yes", code=1)
        assert note.exists() and invoke(exe, "journal")[0]["Status"] == "Skipped"
    if options.pnpm:
        original = env
        profile = area / "tool-profile"
        local = root / "tool-local"
        roaming = profile / "roaming"
        rel = Path("npm/node_modules/pnpm/pnpm.exe")
        program = roaming / rel
        program.parent.mkdir(parents=True)
        shutil.copyfile(Path(os.environ["APPDATA"]) / rel, program)
        keep = {"PATH", "SYSTEMROOT", "WINDIR", "COMSPEC", "PROGRAMFILES",
                "PATHEXT", "SYSTEMDRIVE", "LMD_HOME"}
        env = {k: v for k, v in original.items() if k.upper() in keep}
        env.update(LOCALAPPDATA=str(local), APPDATA=str(roaming), HOME=str(profile),
                   USERPROFILE=str(profile), TEMP=str(profile), TMP=str(profile),
                   PNPM_HOME=str(local / "pnpm"), CI="true", NPM_CONFIG_OFFLINE="true")
        actual = subprocess.check_output([program, "store", "path"], cwd=profile, env=env,
                                         timeout=20, encoding="utf-8").strip()
        store = Path(actual)
        if store.parent != local / "pnpm/store" or not store.name.startswith("v"):
            raise RuntimeError("pnpm returned a non-fixture store")
        blob = put(store.relative_to(root) / "files/aa" / ("1" * 126), mb)
        result = choose([store.parent], True)
        assert result["Completed"] == 1 and not blob.exists(), result
        print("Isolated pnpm", result["Entries"][0]["Action"])
        env = original
    if options.recycle:
        sample = put(f"lmd-recycle-test-{uuid.uuid4().hex}.iso", 20_000_000)
        assert choose([sample])["estimate"]["immediate"] == 0
        assert choose([sample], True)["Completed"] == 1
        assert not sample.exists() and not list(root.glob(".lmd-recover-*"))
        print("Recycle receipt", sample.name)

