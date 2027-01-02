"""The Windows test programs of some crates, packed to run on another Windows (rust-input.yml's artifact windows-tests,
run by rust_tests.py in win10-check.yml's Windows 10).

    cargo test --no-run -p win ... --message-format=json > cargo.json
    python pack_tests.py <cargo.json> <out folder>

Run from anywhere inside the checkout that was built. In <out folder>: tests.json (the checkout's own path, and each
program's crate, name, file and working folder, and LOOK where it was built) and repo/, the part of the checkout the programs read while they run,
with the programs at the places cargo gave them. A test finds its files by CARGO_MANIFEST_DIR, the path fixed when it
was built, so whoever runs them puts repo/ back at the checkout's own path.
"""

import json
import shutil
import sys
from pathlib import Path

CHECKOUT = Path(__file__).resolve().parents[2]
# What tests read besides their own crate's folder: the pictures, v1.0.1's 批量导入 pastes, the scenes' lobby.
SHARED = ("blacklist_detect/assets", "tests/fixtures/extreme", "rust/scenes/spike/lobby_1920.png")
# The programs with the Windows-only tests: without one of them the run would prove much less and still be green.
WANTED = ("win/win", "win/wgc_windows", "stage/windows_desktop", "stage/windows_overlay", "overlay/window", "data/diag_windows")

# The program that draws the 嘉宾 scenes lettered in Windows' own fonts (rust/scenes/examples/scene_look.rs): elsewhere they are
# drawn in stand-ins.
LOOK = "rust/target/debug/examples/scene_look.exe"


def programs(lines: list[str]) -> list[dict]:
    """The test programs cargo says it built (its examples and libraries left out), in the order of their names."""
    found = []
    for line in lines:
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message.get("executable") or not message["profile"]["test"]:
            continue
        folder = Path(message["manifest_path"]).parent
        found.append({"crate": folder.name, "name": message["target"]["name"],
                      "file": Path(message["executable"]).relative_to(CHECKOUT).as_posix(),
                      "cwd": folder.relative_to(CHECKOUT).as_posix()})
    return sorted(found, key=lambda program: (program["crate"], program["name"]))


def main() -> int:
    built, out = Path(sys.argv[1]), Path(sys.argv[2])
    tests = programs(built.read_text(encoding="utf-8").splitlines())
    missing = [want for want in WANTED if want not in {f"{test['crate']}/{test['name']}" for test in tests}]
    if missing:
        print(f"not built: {missing}; built: {[test['name'] for test in tests]}")
        return 1
    if not (CHECKOUT / LOOK).is_file():
        print(f"not built: {LOOK}")
        return 1
    repo = out / "repo"
    for path in [*sorted({test["cwd"] for test in tests}), *SHARED, LOOK, *(test["file"] for test in tests)]:
        source, target = CHECKOUT / path, repo / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if source.is_dir():
            shutil.copytree(source, target, dirs_exist_ok=True)
        else:
            shutil.copy2(source, target)
    (out / "tests.json").write_text(json.dumps({"checkout": str(CHECKOUT), "wanted": WANTED, "look": LOOK, "tests": tests}, indent=1), encoding="utf-8")
    size = sum(file.stat().st_size for file in out.rglob("*") if file.is_file())
    print(f"{len(tests)} test programs from {CHECKOUT}, {size / 1e6:.0f} MB: " + ", ".join(f"{t['crate']}/{t['name']}" for t in tests))
    return 0


if __name__ == "__main__":
    sys.exit(main())
