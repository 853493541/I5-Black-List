"""tools/win10/rust_tests.py and pack_tests.py: what counts as a failure when the Rust crates' tests run on Windows 10."""

import importlib.util
import json
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1] / "tools" / "win10"


def load(name):
    spec = importlib.util.spec_from_file_location(name, TOOLS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


judge = load("rust_tests").judge

GOOD = "test tests::a_skipped_row_stays ... ok\n\ntest result: ok. 3 passed; 0 failed; 1 ignored; 0 measured\n"
FAILED = ("test tests::keys ... FAILED\n\nfailures:\n\n---- tests::keys stdout ----\nassertion failed: taken\n"
          "stack backtrace:\n   0: core\n\nfailures:\n    tests::keys\n\ntest result: FAILED. 2 passed; 1 failed; 0 ignored\n")


def test_a_program_whose_tests_pass_is_no_failure():
    assert judge("win/win", 0, GOOD) == (3, [], [])


@pytest.mark.parametrize(("code", "output", "says"), [
    (101, FAILED, "win/win tests::keys: assertion failed: taken"),
    (0xC0000005, "running 3 tests\n", "0xc0000005 and no result"),
    (None, "running 3 tests\n", "still running after"),
    (0xC0000005, GOOD, "0xc0000005"),
    (0, "skipped the capture: this Windows has no Windows.Graphics.Capture\n" + GOOD, "left out here: skipped the capture"),
])
def test_what_fails(code, output, says):
    _, failures, _ = judge("win/win", code, output)
    assert len(failures) == 1 and says in failures[0]


def test_a_part_left_out_rightly_is_named_with_its_reason():
    _, failures, notes = judge("overlay/parity", 0, "WenQuanYi Zen Hei and Inter not installed: parity skipped\n" + GOOD)
    assert not failures and "Linux's fonts" in notes[0]


def test_only_test_programs_are_packed():
    pack = load("pack_tests")

    def built(name, test):
        return json.dumps({"reason": "compiler-artifact", "target": {"name": name}, "profile": {"test": test},
                           "executable": str(pack.CHECKOUT / "rust/target/debug" / name),
                           "manifest_path": str(pack.CHECKOUT / "rust/win/Cargo.toml")})

    assert pack.programs(["   Compiling win", built("wgc_windows", True), built("an_example", False)]) == [
        {"crate": "win", "name": "wgc_windows", "file": "rust/target/debug/wgc_windows", "cwd": "rust/win"}]


def test_a_scene_that_leaves_no_picture_to_look_at_fails(tmp_path, monkeypatch):
    tests = load("rust_tests")
    monkeypatch.setattr(tests, "LOOKS", {"equation": ("3.9",)})

    def draws(command, **_):
        picture = Path(command[2]) / "t3.9.png"
        picture.parent.mkdir(parents=True)
        picture.write_bytes(b"png")
        return tests.subprocess.CompletedProcess(command, 0, b"")

    monkeypatch.setattr(tests.subprocess, "run", draws)
    assert tests.looks(Path("scene_look.exe"), tmp_path / "drawn", {}) == []
    monkeypatch.setattr(tests.subprocess, "run", lambda command, **_: tests.subprocess.CompletedProcess(command, 1, b"no adapter"))
    assert tests.looks(Path("scene_look.exe"), tmp_path / "none", {}) == ["the look of equation: no picture at ['3.9'] s: no adapter"]
