#!/usr/bin/env python3
import hashlib
import os
import sys
import tomllib
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "tools" / "test-plugins.toml"
DEST = ROOT / ".cache" / "real-plugins"


def load_list():
    with open(LIST, "rb") as f:
        return tomllib.load(f)["plugin"]


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fetch(entry):
    name = entry["file"]
    if Path(name).name != name or not name.endswith(".jar"):
        raise ValueError(f"unsafe file name {name!r}")
    target = DEST / name
    if target.is_file() and digest(target) == entry["sha256"]:
        return "cached"
    url = urllib.parse.quote(entry["url"], safe=":/?&=%+")
    request = urllib.request.Request(url, headers={"User-Agent": "plugin-fetch/1.0"})
    part = target.with_suffix(".part")
    with urllib.request.urlopen(request, timeout=120) as response, open(part, "wb") as out:
        for block in iter(lambda: response.read(1 << 20), b""):
            out.write(block)
    actual = digest(part)
    if actual != entry["sha256"]:
        part.unlink()
        raise ValueError(f"sha256 mismatch: expected {entry['sha256']}, got {actual}")
    os.replace(part, target)
    return "downloaded"


def main():
    wanted = {n.lower() for n in sys.argv[1:]}
    entries = [e for e in load_list() if not wanted or e["name"].lower() in wanted]
    unknown = wanted - {e["name"].lower() for e in entries}
    if unknown:
        print(f"unknown plugins: {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2
    DEST.mkdir(parents=True, exist_ok=True)
    failed = 0
    for e in entries:
        try:
            print(f"{e['name']} {e['version']}: {fetch(e)}")
        except (OSError, ValueError) as error:
            failed += 1
            print(f"{e['name']} {e['version']}: FAILED {error}", file=sys.stderr)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
