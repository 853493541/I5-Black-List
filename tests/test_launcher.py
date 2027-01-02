"""build/launcher/Launcher.cs, compiled and run: laying an update over the folder, and putting the old version back.

Windows has the C# compiler; elsewhere Mono's (mcs, mono) stands in, and without it these tests are skipped."""

from __future__ import annotations

import importlib.util
import os
import shutil
import subprocess
import time
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
LAUNCHER = "模仿者小工具.exe"
OLD = {"runtime/模仿者小工具.exe": "old app", "blacklist_detect/__init__.py": "v1.0.1", "blacklist_detect/ui.py": "old page",
       "使用说明.txt": "old guide"}
NEW = {"runtime/模仿者小工具.exe": "new app", "blacklist_detect/__init__.py": "v2.0.0", "blacklist_detect/ocr/det.onnx": "model",
       "使用说明.txt": "new guide"}


@pytest.fixture(scope="module")
def launcher(tmp_path_factory: pytest.TempPathFactory) -> Path:
    exe = tmp_path_factory.mktemp("launcher") / "launcher.exe"
    if os.name == "nt":
        spec = importlib.util.spec_from_file_location("build_launcher", REPO / "build" / "build_launcher.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module.build(exe)
    if not (shutil.which("mcs") and shutil.which("mono")):
        pytest.skip("no C# compiler here")
    subprocess.run(["mcs", "-nologo", "-target:winexe", "-r:System.Windows.Forms", "-r:System.Drawing", f"-out:{exe}",
                    str(REPO / "build" / "launcher" / "Launcher.cs")], check=True, capture_output=True)
    return exe


def _write(folder: Path, files: dict[str, str]) -> None:
    for rel, text in files.items():
        (folder / rel).parent.mkdir(parents=True, exist_ok=True)
        (folder / rel).write_text(text, encoding="utf-8")


def _app(root: Path) -> dict[str, str]:
    """The folder's own files: not the launcher, its marks, or what it set aside."""
    files = (path for path in root.rglob("*") if path.is_file() and path.suffix != ".failed")
    found = {path.relative_to(root).as_posix(): path for path in files}
    return {rel: path.read_text(encoding="utf-8") for rel, path in found.items() if rel != LAUNCHER and not rel.startswith("update.")}


@pytest.fixture
def root(tmp_path: Path, launcher: Path) -> Path:
    """The old version with the new one waiting in update.new."""
    root = tmp_path / "app"
    _write(root, OLD)
    shutil.copyfile(launcher, root / LAUNCHER)
    _write(root / "update.new", {**NEW, ".version": "v2.0.0"})
    return root


def _start(root: Path) -> subprocess.Popen:
    command = [str(root / LAUNCHER), "--apply-only"]
    return subprocess.Popen(command if os.name == "nt" else ["mono", *command], cwd=root)


def _click(root: Path) -> int:
    return _start(root).wait(60)


def test_an_update_goes_in_and_one_never_confirmed_goes_back(root: Path) -> None:
    assert _click(root) == 0
    assert _app(root) == {**OLD, **NEW}
    assert (root / "update.check").read_text(encoding="utf-8") == "v2.0.0"
    assert not (root / "update.new").exists()
    assert _click(root) == 2
    assert _app(root) == OLD
    assert not (root / "update.check").exists() and not (root / "update.old").exists()
    assert _click(root) == 0


def test_a_confirmed_update_stays(root: Path) -> None:
    assert _click(root) == 0
    (root / "update.check").rename(root / "update.starting")
    assert _click(root) == 0
    assert _app(root) == {**OLD, **NEW}


@pytest.mark.parametrize("between", [False, True])
def test_an_update_the_power_cut_off_halfway_is_finished_and_can_still_go_back(root: Path, between: bool) -> None:
    # The app's exe is through; the guide is out of the way, and (between) its new one not there yet.
    (root / "update.new" / ".version").rename(root / "update.check")
    for rel in ("runtime/模仿者小工具.exe", "使用说明.txt"):
        (root / "update.old" / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).rename(root / "update.old" / rel)
        if rel != "使用说明.txt" or not between:
            (root / "update.new" / rel).rename(root / rel)
    assert _click(root) == 0
    assert _app(root) == {**OLD, **NEW}
    assert (root / "update.check").read_text(encoding="utf-8") == "v2.0.0"
    assert _click(root) == 2
    assert _app(root) == OLD


@pytest.mark.skipif(os.name == "nt", reason="a running stand-in needs an exe named as the app; the Linux one shows the rule")
def test_clicked_again_while_the_new_version_opens_leaves_it(root: Path) -> None:
    assert _click(root) == 0
    # The older of the two names the launcher looks for: Linux cuts a process name at 15 bytes.
    shutil.copyfile("/bin/sleep", root / "runtime" / "I5黑名单")
    (root / "runtime" / "I5黑名单").chmod(0o755)
    opening = subprocess.Popen([str(root / "runtime" / "I5黑名单"), "60"])
    try:
        time.sleep(0.3)
        assert _click(root) == 0
        assert (root / "runtime/模仿者小工具.exe").read_text(encoding="utf-8") == "new app"
        assert (root / "update.old").is_dir()
    finally:
        opening.kill()
        opening.wait()
    assert _click(root) == 2
