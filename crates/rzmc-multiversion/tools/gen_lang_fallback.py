import json
import sys
from pathlib import Path

TARGETS = [("776", "26.2", "26.2"), ("775", "26.1.2", "26.1.2"), ("774", "1.21.11", "1.21.11")]
LATEST_EN = "en263.json"
LATEST_DEP = "dep263.json"


def live(src, en_name, dep_name):
    en = json.loads((src / en_name).read_text(encoding="utf-8"))
    dep = json.loads((src / dep_name).read_text(encoding="utf-8"))
    removed = set(dep.get("removed", []))
    renamed = dep.get("renamed", {})
    keys = set(en) - removed - set(renamed) | set(renamed.values())
    return en, keys


def rust_str(s):
    out = ['"']
    for ch in s:
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif ch == "\n":
            out.append("\n")
        elif ch == "\r":
            out.append("\r")
        elif ch == "\t":
            out.append("\t")
        elif ord(ch) < 0x20 or ord(ch) == 0x7F:
            out.append("\\u{%x}" % ord(ch))
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def main():
    src = Path(sys.argv[1])
    dest = Path(sys.argv[2])
    latest_en, latest_keys = live(src, LATEST_EN, LATEST_DEP)
    lines = []
    for protocol, label, stem in TARGETS:
        _, keys = live(src, f"en{stem}.json", f"dep{stem}.json")
        missing = sorted(k for k in latest_keys - keys if k in latest_en)
        lines.append(f"pub static LANG_MISSING_{protocol}: &[(&str, &str)] = &[")
        for k in missing:
            lines.append(f"    ({rust_str(k)}, {rust_str(latest_en[k])}),")
        lines.append("];")
        lines.append("")
        print(protocol, label, len(missing), file=sys.stderr)
    dest.write_text("\n".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
