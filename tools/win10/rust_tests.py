r"""The Rust crates' own tests on this Windows: the programs pack_tests.py packed on the build machine, run one after
another as `cargo test` runs them (rust.yml's Test step: its backtraces, and no limit on test threads).

    python -I rust_tests.py <packed folder> <report folder>

The tests find their files by the checkout's path on the build machine (D:\a\...). This Windows has no such drive, or has
its CD there, so the letter is given to a folder on C: for this sign-in only (DefineDosDevice, what `subst` uses; a
sign-in's own letters come before the machine's).
Each program has a time limit. In the report folder: its whole output (<crate>-<name>.txt) and failures.txt, one FAIL
line per test that failed, program that ended without a result, and test that left part of itself out without a reason
listed here. In looks/: the two lettered 嘉宾 scenes as this Windows draws them, for a person to look at.
"""

import ctypes
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

LIMIT = 15 * 60
# So many more times a failed test is run alone.
AGAIN = 5
# The folder that stands in for the build machine's drive.
STAND_IN = Path(r"C:\i5d")
# Tests this machine cannot run, by their exact name, each with the reason (shown in the report): none so far.
CANNOT_RUN: dict[str, str] = {}
# What a test says when it leaves part of itself out, and why that is right on every Windows.
LEFT_OUT = re.compile(r"skipped|no adapter", re.I)
LEFT_OUT_RIGHTLY = {"parity skipped": "the pictures it compares with were painted with Linux's fonts"}

# The 嘉宾 scenes drawn for a person to look at, and when: the formulas being written, all of them, the end.
LOOKS = {"equation": ("1.3", "3.2", "3.45", "3.9", "4.7"), "lyre": ("3",)}


def put_back(packed: Path, checkout: str) -> Path:
    """The packed part of the repository at the path it was built at."""
    drive, rest = os.path.splitdrive(checkout)
    real = Path(checkout)
    if drive and drive.upper() != "C:":
        real = STAND_IN / rest.lstrip("\\/")
    shutil.copytree(packed / "repo", real, dirs_exist_ok=True)
    if real != Path(checkout):
        if not ctypes.windll.kernel32.DefineDosDeviceW(0, drive, str(STAND_IN)):
            raise OSError(f"{drive} could not be given to {STAND_IN}: error {ctypes.GetLastError()}")
        if not (Path(checkout) / "rust").is_dir():
            raise OSError(f"{drive} was given to {STAND_IN}, but {checkout} is not there: {os.listdir(drive + os.sep)[:10]}")
    return Path(checkout)


def environment() -> dict[str, str]:
    data = tempfile.mkdtemp(prefix="i5-rust-tests-")
    # The screen in its own pixels, as the app sees it: the test programs do not ask, and at 150 % Windows would show
    # them a smaller, blurred copy of the desktop.
    # One test at a time: Windows 10's own Direct3D for PCs without a graphics card can crash with several devices at once,
    # as Linux's does (scene_feed.rs, one_at_a_time; win10-check 53249022139: 0xc0000005). The app makes one.
    return dict(os.environ, RUST_BACKTRACE="1", APPDATA=data, LOCALAPPDATA=data, BLACKLIST_DETECT_SILENT="1",
                RUST_TEST_THREADS="1", __COMPAT_LAYER="HighDpiAware")


def judge(name: str, code: int | None, output: str) -> tuple[int, list[str], list[str]]:
    """How many tests passed, what failed, and what the report says beside them."""
    failures, notes = [], []
    failed = re.findall(r"^test (\S+).*? \.\.\. FAILED", output, re.M)
    failures += [f"{name} {test}: {said(output, test)}" for test in failed]
    result = re.search(r"^test result: .*?(\d+) passed; (\d+) failed", output, re.M)
    tail = " / ".join(output.strip().splitlines()[-6:])[-600:]
    if code is None:
        failures.append(f"{name}: still running after {LIMIT // 60} minutes; ended; its last words: {tail}")
    elif result is None:
        failures.append(f"{name}: ended with {code:#x} and no result; its last words: {tail}")
    elif (code or int(result.group(2))) and not failed:
        failures.append(f"{name}: ended with {code:#x}, {result.group(0)}: {tail}")
    for line in output.splitlines():
        # Not libtest's own lines: a test's name may hold the word.
        if not LEFT_OUT.search(line) or line.startswith("test ") or line.startswith("---- "):
            continue
        why = next((why for words, why in LEFT_OUT_RIGHTLY.items() if words in line), "")
        if why:
            notes.append(f"{name}: {line.strip()} ({why})")
        else:
            failures.append(f"{name}: part of a test was left out here: {line.strip()[:300]}")
    return int(result.group(1)) if result else 0, failures, notes


def said(output: str, test: str) -> str:
    """What a failed test printed, on one line."""
    block = re.search(rf"^---- {re.escape(test)} stdout ----\n(.*?)(?=^---- |^failures:|\Z)", output, re.M | re.S)
    return " / ".join(block.group(1).split("stack backtrace:")[0].split("\n")).strip(" /")[:600] if block else "nothing printed"


def again(program: dict, checkout: Path, env: dict[str, str], output: str) -> list[str]:
    """Each failed test alone, AGAIN times more: how often it fails tells a fault from a graphics driver's slip. It stays a
    failure either way."""
    lines = []
    for test in re.findall(r"^test (\S+).*? \.\.\. FAILED", output, re.M):
        codes = []
        for _ in range(AGAIN):
            try:
                codes.append(subprocess.run([str(checkout / program["file"]), test, "--exact"], cwd=checkout / program["cwd"], env=env,
                                            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                            timeout=60, check=False).returncode)
            except subprocess.TimeoutExpired:
                codes.append(None)
                break
        lines.append(f"AGAIN {test}: failed {sum(code != 0 for code in codes)} of {len(codes)} more times alone ({codes})")
    return lines


def run(program: dict, checkout: Path, env: dict[str, str]) -> tuple[int | None, str]:
    command = [str(checkout / program["file"]), "--show-output"]
    for test in CANNOT_RUN:
        command += ["--skip", test]
    if CANNOT_RUN:
        command.append("--exact")
    try:
        done = subprocess.run(command, cwd=checkout / program["cwd"], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, timeout=LIMIT, check=False)
        return done.returncode, done.stdout.decode("utf-8", "replace").replace("\r\n", "\n")
    except subprocess.TimeoutExpired as late:
        return None, (late.stdout or b"").decode("utf-8", "replace").replace("\r\n", "\n")


def looks(program: Path, report: Path, env: dict[str, str]) -> list[str]:
    """The scenes drawn with this Windows' own fonts into <report>/looks; what went wrong."""
    failures = []
    for scene, times in LOOKS.items():
        folder = report / "looks" / scene
        try:
            done = subprocess.run([str(program), scene, str(folder), "screen", "width=1769", *times], env=env, stdin=subprocess.DEVNULL,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300, check=False)
            words = done.stdout.decode("utf-8", "replace").strip()[-300:]
        except (OSError, subprocess.TimeoutExpired) as error:
            words = str(error)
        if missing := [at for at in times if not (folder / f"t{at}.png").is_file()]:
            failures.append(f"the look of {scene}: no picture at {missing} s: {words}")
    return failures


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    packed, report = Path(sys.argv[1]), Path(sys.argv[2])
    report.mkdir(parents=True, exist_ok=True)
    told = json.loads((packed / "tests.json").read_text(encoding="utf-8"))
    passed, failures = 0, []
    try:
        checkout = put_back(packed, told["checkout"])
        env = environment()
        for test, why in CANNOT_RUN.items():
            print(f"SKIPPED  {test}: {why}")
        for program in told["tests"]:
            name = f"{program['crate']}/{program['name']}"
            began = time.monotonic()
            try:
                code, output = run(program, checkout, env)
            except OSError as error:
                failures.append(f"{name}: would not start: {error}")
                print(f"FAIL  {failures[-1]}", flush=True)
                continue
            (report / f"{program['crate']}-{program['name']}.txt").write_text(output, encoding="utf-8")
            good, bad, notes = judge(name, code, output)
            if not good and name in told["wanted"]:
                bad.append(f"{name}: none of its tests passed here, and it holds Windows-only ones")
            passed, failures = passed + good, failures + bad
            result = next((line for line in output.splitlines() if line.startswith("test result:")), "no result")
            print(f"{'FAIL' if bad else 'PASS'}  {name} ({time.monotonic() - began:.0f} s): {result}", flush=True)
            # Which adapter and screen the scenes were drawn on, and how much of each reached the desktop.
            for line in [*bad, *notes, *again(program, checkout, env, output), *re.findall(r"^(?:SCENES?|STAGE) .*", output, re.M)]:
                print(f"    {line}", flush=True)
        for bad in (unseen := looks(checkout / told["look"], report, env)):
            print(f"FAIL  {bad}", flush=True)
        failures += unseen
    except OSError as error:
        failures.append(f"the packed tests: {error}")
        print(f"FAIL  {failures[-1]}", flush=True)
    summary = f"{passed} passed, {len(failures)} failed"
    print(summary)
    (report / "failures.txt").write_text("\n".join([summary, *(f"FAIL {line}" for line in failures)]) + "\n", encoding="utf-8")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
