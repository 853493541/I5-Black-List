"""Storage of v1.0.1 against 2.0 on Windows: downloads, installed size and size on disk, data folder, what an update
leaves behind, and peak memory. Runs the 2.0 branch's tools/upgrade_check.py (the real v1.0.1 updating itself to 2.0)
and keeps its work folder to measure it, then starts fresh copies of both versions in data folders of their own.

    python tools/storage_check.py <2.0 checkout> --v1-zip ... --app-exe ... --onnxruntime ... --models ... --out ...

Prints the results as GitHub annotations (::notice) and writes out/storage.json.
"""

from __future__ import annotations

import ctypes
import importlib.util
import json
import shutil
import subprocess
import sys
import threading
import time
import types
from ctypes import wintypes
from pathlib import Path

import psutil


def allocated(path: Path) -> int:
    """Bytes the file takes on disk (NTFS clusters; small files kept in the file table take none)."""
    k32 = ctypes.windll.kernel32
    k32.CreateFileW.restype = wintypes.HANDLE
    handle = k32.CreateFileW(str(path), 0x80, 7, None, 3, 0x02000000, None)
    if handle in (None, wintypes.HANDLE(-1).value):
        return path.stat().st_size

    class Info(ctypes.Structure):
        _fields_ = [("alloc", ctypes.c_longlong), ("eof", ctypes.c_longlong), ("links", wintypes.DWORD),
                    ("pending", ctypes.c_ubyte), ("directory", ctypes.c_ubyte)]

    info = Info()
    ok = k32.GetFileInformationByHandleEx(wintypes.HANDLE(handle), 1, ctypes.byref(info), ctypes.sizeof(info))
    k32.CloseHandle(wintypes.HANDLE(handle))
    return info.alloc if ok else path.stat().st_size


def measure(path: Path) -> dict:
    files = [p for p in path.rglob("*") if p.is_file()] if path.exists() else []
    return {"bytes": sum(p.stat().st_size for p in files), "on_disk": sum(allocated(p) for p in files), "files": len(files)}


def biggest(path: Path, n: int = 8) -> list:
    if not path.exists():
        return []
    sizes = {}
    for child in path.iterdir():
        sizes[child.name] = measure(child)["bytes"] if child.is_dir() else child.stat().st_size
    return sorted(([k, round(v / 1e6, 1)] for k, v in sizes.items()), key=lambda kv: -kv[1])[:n]


class Peak:
    """Polls the summed working set and private memory of a set of processes and their children."""

    def __init__(self, find) -> None:  # noqa: ANN001
        self.find, self.rss, self.private, self.stop = find, 0, 0, threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)

    def run(self) -> None:
        while not self.stop.is_set():
            procs = []
            for proc in self.find():
                try:
                    procs += [proc, *proc.children(recursive=True)]
                except psutil.NoSuchProcess:
                    pass
            rss = private = 0
            for proc in procs:
                try:
                    info = proc.memory_info()
                    rss += info.rss
                    private += getattr(info, "private", info.rss)
                except psutil.Error:
                    pass
            self.rss, self.private = max(self.rss, rss), max(self.private, private)
            time.sleep(0.2)

    def __enter__(self) -> Peak:
        self.thread.start()
        return self

    def __exit__(self, *exc: object) -> None:
        self.stop.set()
        self.thread.join()

    def mb(self) -> dict:
        return {"peak_working_set_mb": round(self.rss / 2**20, 1), "peak_private_mb": round(self.private / 2**20, 1)}


V1_CHECK = r'''
import sys, time
from blacklist_detect import pipeline
started = time.monotonic()
for _ in range(3):
    result = pipeline.check_image(sys.argv[1], [])
print("seats", len(getattr(result, "slots", []) or []), "seconds", round(time.monotonic() - started, 2))
'''


def main() -> int:
    src = Path(sys.argv[1]).resolve()
    rest = sys.argv[2:]
    out = Path(rest[rest.index("--out") + 1]).resolve()
    spec = importlib.util.spec_from_file_location("upgrade_check", src / "tools" / "upgrade_check.py")
    uc = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(src))
    spec.loader.exec_module(uc)
    work = out / "work"
    real_rmtree = shutil.rmtree

    def keep_work(path, *args, **kwargs):  # noqa: ANN001, ANN002, ANN003, ANN202
        if Path(path).resolve() == work and (work / "update").exists():
            return None
        return real_rmtree(path, *args, **kwargs)

    uc.shutil = types.SimpleNamespace(**{k: getattr(shutil, k) for k in dir(shutil) if not k.startswith("_")})
    uc.shutil.rmtree = keep_work
    sys.argv = ["upgrade_check.py", *rest]
    code = uc.main()
    report = json.loads((out / "report.json").read_text(encoding="utf-8"))
    res: dict = {"upgrade_check_exit": code, "upgrade_sizes": report.get("sizes_bytes"),
                 "upgrade_mem": {k: {kk: report.get(k, {}).get(kk) for kk in ("shown_s", "working_set_mb", "private_mb")}
                                 for k in ("v1_start", "v2_start", "new_player_start")}}

    v1_zip = Path(rest[rest.index("--v1-zip") + 1])
    full_name = report["sizes_bytes"]["full_name"]
    full = work / "release" / full_name
    upd = work / "release" / report["sizes_bytes"]["update_name"]
    res["downloads"] = {"v1_full_zip": v1_zip.stat().st_size, "v2_full_zip": full.stat().st_size if full.exists() else None,
                        "v2_update_zip": upd.stat().st_size if upd.exists() else report["sizes_bytes"].get("update_zip")}

    # Installed, fresh from each full zip.
    v1_root = work / "v1.0.1-as-released"
    v1_root = next(p.parent for p in v1_root.rglob(uc.LAUNCHER) if (p.parent / uc.APP_EXE).is_file())
    v2_fresh = work / "new" / "模仿者 新" / uc.FOLDER
    res["installed_fresh"] = {"v1": measure(v1_root), "v2": measure(v2_fresh)}
    res["biggest_v1"], res["biggest_v2"] = biggest(v1_root), biggest(v2_fresh)

    # After the 1.0.1 -> 2.0 update: the app folder against a fresh 2.0, and the player's data folder.
    up_root = work / "update" / "模仿者 测试" / uc.FOLDER
    up = measure(up_root)
    fresh_rel = {p.relative_to(v2_fresh).as_posix() for p in v2_fresh.rglob("*") if p.is_file()}
    extra = [p for p in up_root.rglob("*") if p.is_file() and p.relative_to(up_root).as_posix() not in fresh_rel]
    res["after_update"] = {
        "app_folder": up, "leftover_bytes": sum(p.stat().st_size for p in extra), "leftover_files": len(extra),
        "leftover_list": sorted(f"{p.relative_to(up_root).as_posix()} {p.stat().st_size}" for p in extra)[:25],
        "data_folder": measure(work / "update" / "AppData" / uc.FOLDER),
        "data_biggest": biggest(work / "update" / "AppData" / uc.FOLDER),
        "harness_download_folder": measure(work / "downloads"),
        "top": sorted(p.name for p in up_root.iterdir()),
    }
    # Leftovers outside the app and data folders: %TEMP% and %LOCALAPPDATA% entries named after the app.
    stray = []
    for base in (Path(uc.os.environ.get("TEMP", "")), Path(uc.os.environ.get("LOCALAPPDATA", ""))):
        if base.exists():
            stray += [f"{p} {measure(p)['bytes'] if p.is_dir() else p.stat().st_size}" for p in base.iterdir()
                      if any(w in p.name.lower() for w in ("blacklist", "模仿者", "update", "_mei", "onnx"))]
    res["stray_temp"] = stray[:20]

    # Fresh first start of each version, each with an empty data folder: data folder size and peak memory.
    for name, root in (("v1", v1_root), ("v2", v2_fresh)):
        base = out / f"fresh-{name}"
        real_rmtree(base, ignore_errors=True)
        copy = base / uc.FOLDER
        shutil.copytree(root, copy)
        (base / "AppData").mkdir(parents=True)
        env = uc.env_for(base)
        with Peak(lambda copy=copy: uc.app_procs(copy)) as peak:
            start = uc.start_and_measure(copy, env)
        uc.stop_app(copy)
        res[f"first_start_{name}"] = {"shown_s": start.get("shown_s"), "rest_working_set_mb": start.get("working_set_mb"),
                                      "rest_private_mb": start.get("private_mb"), **peak.mb(),
                                      "data_folder": measure(base / "AppData"),
                                      "data_list": sorted(p.relative_to(base / "AppData").as_posix()
                                                          for p in (base / "AppData").rglob("*") if p.is_file())[:20]}
        # One check of the sample lobby, outside the app: 2.0's own `check`, v1.0.1's pipeline in its own runtime.
        if name == "v2":
            command = [str(copy / uc.APP_EXE), "check", str(uc.SAMPLE)]
            child_env = env
        else:
            script = base / "v1_check.py"
            script.write_text(V1_CHECK, encoding="utf-8")
            command = [str(copy / uc.APP_EXE), str(script), str(uc.SAMPLE)]
            child_env = dict(env, PYTHONPATH=str(copy), PYTHONNOUSERSITE="1", PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
        proc = subprocess.Popen(command, cwd=copy, env=child_env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        ps = psutil.Process(proc.pid)
        with Peak(lambda ps=ps: [ps] if ps.is_running() else []) as peak:
            stdout, stderr = proc.communicate(timeout=300)
        lines = stdout.decode("utf-8", "replace").splitlines()
        res[f"check_{name}"] = {"exit": proc.returncode, **peak.mb(), "tail": lines[-3:],
                                "stderr": stderr.decode("utf-8", "replace")[-300:]}

    res["disk"] = {"cluster": "NTFS", "drive_free_gb": round(shutil.disk_usage(out).free / 1e9, 1)}
    (out / "storage.json").write_text(json.dumps(res, ensure_ascii=False, indent=1), encoding="utf-8")
    text = json.dumps(res, ensure_ascii=False)
    for i in range(0, len(text), 3000):
        chunk = text[i:i + 3000].replace("%", "%25").replace("\r", "").replace("\n", "%0A")
        print(f"::notice title=storage {i // 3000}::{chunk}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
