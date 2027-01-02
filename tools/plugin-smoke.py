#!/usr/bin/env python3
import argparse
import json
import os
import queue
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "tools" / "test-plugins.toml"
CACHE = ROOT / ".cache" / "real-plugins"
ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\xa7.")
ERROR = re.compile(
    r"\bERROR\b|\bSEVERE\b|panicked at|Exception\b|\bError:|NoClassDefFoundError|"
    r"NoSuchMethodError|NoSuchFieldError|AbstractMethodError|Could not load|Error occurred"
)
TRACE = re.compile(r"^\s*(at |Caused by:|\.\.\. \d+ more)")


def resolve(spec, entries):
    path = Path(spec)
    if path.suffix == ".jar" and path.is_file():
        return path.resolve()
    for e in entries:
        if e["name"].lower() == spec.lower():
            jar = CACHE / e["file"]
            if not jar.is_file():
                raise SystemExit(f"{jar} is missing, run tools/fetch-test-plugins.py first")
            return jar
    raise SystemExit(f"unknown plugin {spec!r}")


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def config(port):
    return "\n".join([
        "[networking.java]",
        "enabled = true",
        f'address = "127.0.0.1:{port}"',
        "online_mode = false",
        "encryption = false",
        "",
        "[networking.bedrock]",
        "enabled = false",
        "",
        "[telemetry]",
        "enabled = false",
        "",
        "[update_checker]",
        "enabled = false",
        "",
        "[addons.bukkit]",
        "enabled = true",
        "",
    ])


def pump(stream, lines):
    for raw in iter(stream.readline, b""):
        lines.put(ANSI.sub("", raw.decode("utf-8", "replace")).rstrip("\r\n"))
    lines.put(None)


def collect_errors(log):
    errors = []
    open_block = False
    for line in log:
        if open_block and TRACE.match(line):
            errors[-1].append(line)
        elif ERROR.search(line):
            errors.append([line])
            open_block = True
        else:
            open_block = False
    return ["\n".join(block[:40]) for block in errors]


def run(server, jars, timeout, settle, stop_timeout, work):
    plugins = work / "plugins"
    plugins.mkdir()
    for jar in jars:
        shutil.copy2(jar, plugins / jar.name)
    port = free_port()
    (work / "rzmc.toml").write_text(config(port), encoding="utf-8")
    env = dict(os.environ, RZMC_ROOT=str(ROOT))
    env.pop("PUMPKIN_BUKKIT_ROOT", None)
    started_at = time.monotonic()
    process = subprocess.Popen(
        [str(server)], cwd=work, env=env,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    lines = queue.Queue()
    threading.Thread(target=pump, args=(process.stdout, lines), daemon=True).start()
    log = []
    started = None
    closed = False
    deadline = started_at + timeout
    until = deadline
    try:
        while time.monotonic() < until and not closed:
            try:
                line = lines.get(timeout=0.5)
            except queue.Empty:
                continue
            if line is None:
                closed = True
                continue
            log.append(line)
            if started is None and "Started server" in line:
                started = time.monotonic() - started_at
                until = time.monotonic() + settle
        clean = False
        if process.poll() is None:
            try:
                process.stdin.write(b"stop\n")
                process.stdin.flush()
                process.wait(stop_timeout)
                clean = True
            except (OSError, subprocess.TimeoutExpired):
                pass
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(30)
    while True:
        try:
            line = lines.get(timeout=1)
        except queue.Empty:
            break
        if line is None:
            break
        log.append(line)
    missing_file = work / "rzmc-missing.txt"
    missing = missing_file.read_text(encoding="utf-8", errors="replace").splitlines() if missing_file.is_file() else []
    errors = collect_errors(log)
    result = {
        "server": str(server),
        "plugins": [j.name for j in jars],
        "port": port,
        "started": started is not None,
        "startup_seconds": None if started is None else round(started, 2),
        "clean_stop": clean,
        "exit_code": process.returncode,
        "errors": errors,
        "missing": [m for m in missing if m.strip()],
        "ok": started is not None and clean and process.returncode == 0 and not errors,
    }
    return result, log


def main():
    parser = argparse.ArgumentParser(description="Start the server with plugins in a throwaway folder and report errors")
    parser.add_argument("server", type=Path, help="server binary")
    parser.add_argument("plugins", nargs="*", help="names from tools/test-plugins.toml or jar paths")
    parser.add_argument("--all", action="store_true", help="use every plugin in the pinned list")
    parser.add_argument("--timeout", type=float, default=300)
    parser.add_argument("--settle", type=float, default=15)
    parser.add_argument("--stop-timeout", type=float, default=90)
    parser.add_argument("--out", type=Path, default=Path("plugin-smoke.json"))
    parser.add_argument("--log", type=Path)
    parser.add_argument("--keep", action="store_true", help="keep the throwaway folder")
    args = parser.parse_args()
    server = args.server.resolve()
    if not server.is_file():
        raise SystemExit(f"server binary not found: {server}")
    with open(LIST, "rb") as f:
        entries = tomllib.load(f)["plugin"]
    specs = [e["name"] for e in entries] if args.all else args.plugins
    jars = [resolve(s, entries) for s in specs]
    work = Path(tempfile.mkdtemp(prefix="rzmc-smoke-"))
    try:
        result, log = run(server, jars, args.timeout, args.settle, args.stop_timeout, work)
        if args.log:
            args.log.write_text("\n".join(log) + "\n", encoding="utf-8")
        if args.keep:
            result["folder"] = str(work)
        args.out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({k: result[k] for k in ("ok", "started", "startup_seconds", "clean_stop", "exit_code")}))
        return 0 if result["ok"] else 1
    finally:
        if not args.keep:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
