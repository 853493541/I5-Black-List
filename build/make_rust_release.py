"""Make the Rust app's release: the zips, version.json and its signature.

    python build/make_rust_release.py --version v2.0.0 --app-exe rust/target/release/app.exe \
        --onnxruntime path/onnxruntime.dll --models path/onnx-models --launcher dist/exe/模仿者小工具.exe

The folder keeps the layout v1.0.1's updater and launcher know (docs/dev/research/rust-switchover.md):

    模仿者小工具.exe                     the launcher (unchanged; only in the full zip)
    使用说明.txt
    runtime/模仿者小工具.exe             the Rust app, where the launcher starts the app
    blacklist_detect/__init__.py        a one-line marker v1.0.1's updater insists on
    blacklist_detect/onnxruntime.dll    loaded by path (ort load-dynamic)
    blacklist_detect/msvcp140.dll ...   the Visual C++ runtime onnxruntime.dll imports, beside it, where it
                                        looks first (rust/ocr/src/det.rs); a PC without the redistributable
                                        could not read names otherwise
    blacklist_detect/ocr/<model>/...    inference.onnx and inference.yml per model ("models" is a name
                                        v1.0.1's updater leaves out of an update, so not that)
    blacklist_detect/assets/...         the app's pictures and sounds, when it reads them from disk
    blacklist_detect/files.txt          every file above: the app deletes what is not listed once it
                                        started well (rust/data/src/update/switchover.rs)

Output in dist/release/ (or --out): BlackListDetect-<version>-full.zip, -update.zip, version.json and
version.json.sig. The update zip is checked against v1.0.1's own rules (updater._allowed, the marker,
MAX_SIZE) and the signature against the key the app trusts (updater.PUBLIC_KEY unless --public-key).
"""

from __future__ import annotations

import argparse
import base64
import contextlib
import hashlib
import json
import lzma
import os
import shutil
import struct
import sys
import tempfile
import zipfile
from pathlib import Path, PurePosixPath
from unittest import mock

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO))
from blacklist_detect import __version__, updater  # noqa: E402

FOLDER = updater.FOLDER
LAUNCHER = "模仿者小工具.exe"
APP_EXE = "runtime/模仿者小工具.exe"
GUIDE = "使用说明.txt"
MARKER = "blacklist_detect/__init__.py"
FILES_LIST = "blacklist_detect/files.txt"
ORT = "blacklist_detect/onnxruntime.dll"
OCR = "blacklist_detect/ocr"
ASSETS = "blacklist_detect/assets"
# The DLLs a clean Windows 10 has. The app's exe may import nothing else: the folder it runs from
# (runtime\) holds only the exe once the Python runtime is gone, and v1.0.1's updater cannot put a DLL
# there. So the C runtime is linked in (+crt-static), OpenCV statically, onnxruntime.dll loaded by path.
SYSTEM_DLLS = {
    "combase.dll",
    "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll", "comctl32.dll", "comdlg32.dll", "crypt32.dll",
    "d2d1.dll", "d3d11.dll", "d3d12.dll", "d3dcompiler_47.dll", "dcomp.dll", "dwmapi.dll", "dwrite.dll", "dxgi.dll",
    "gdi32.dll", "gdiplus.dll", "imm32.dll", "kernel32.dll", "ntdll.dll", "ole32.dll", "oleaut32.dll",
    "opengl32.dll", "propsys.dll", "secur32.dll", "setupapi.dll", "shcore.dll", "shell32.dll", "shlwapi.dll",
    "user32.dll", "userenv.dll", "uxtheme.dll", "version.dll", "winmm.dll", "ws2_32.dll", "msimg32.dll",
    "windowscodecs.dll", "winhttp.dll", "wininet.dll", "mfplat.dll", "mfreadwrite.dll", "ksuser.dll",
    "avrt.dll", "mmdevapi.dll", "dbghelp.dll", "powrprof.dll", "iphlpapi.dll", "ncrypt.dll", "msvcrt.dll",
}


def pe_imports(data: bytes) -> list[str] | None:
    """The DLLs a Windows exe imports (lower case), or None when data is not a PE file."""
    if data[:2] != b"MZ" or len(data) < 64:
        return None
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\0\0":
        return None
    sections, optional_size = struct.unpack_from("<H12xH", data, pe + 6)
    optional = pe + 24
    magic = struct.unpack_from("<H", data, optional)[0]
    directories = optional + (112 if magic == 0x20B else 96)
    import_rva = struct.unpack_from("<I", data, directories + 8)[0]
    table = optional + optional_size
    spans = [struct.unpack_from("<8xIIII", data, table + 40 * index) for index in range(sections)]

    def offset(rva: int) -> int:
        for size, address, raw_size, raw in spans:
            if address <= rva < address + max(size, raw_size):
                return rva - address + raw
        raise ValueError(f"RVA {rva:#x} outside every section")

    names = []
    at = offset(import_rva) if import_rva else None
    while at is not None:
        name_rva = struct.unpack_from("<I", data, at + 12)[0]
        if name_rva == 0:
            break
        start = offset(name_rva)
        names.append(data[start : data.index(b"\0", start)].decode("ascii").lower())
        at += 20
    return names


def foreign_imports(exe: Path) -> list[str] | None:
    """The DLLs exe imports that a clean Windows 10 does not have; None when exe is not a PE file."""
    names = pe_imports(exe.read_bytes())
    if names is None:
        return None
    return sorted(name for name in names if name not in SYSTEM_DLLS and not name.startswith(("api-ms-win-", "ext-ms-")))


def runtime_dlls(library: Path, source: Path | None) -> dict[str, Path]:
    """The Visual C++ runtime DLLs library needs that a clean Windows 10 lacks, and what they need in turn, each found in
    source (System32 of the PC that makes the release, where the redistributable put them). Empty when library is a
    stand-in that is not a PE file (tests on Linux)."""
    wanted = foreign_imports(library)
    if wanted is None:
        return {}
    if source is None:
        raise SystemExit(f"{library.name} needs {wanted}: give --crt-dir, the folder that has them.")
    found: dict[str, Path] = {}
    while wanted:
        name = wanted.pop()
        if name in found:
            continue
        path = source / name
        if not path.is_file():
            raise SystemExit(f"{library.name} needs {name}, which {source} lacks: install the Visual C++ redistributable.")
        found[name] = path
        wanted += foreign_imports(path) or []
    return dict(sorted(found.items()))


def reports_version(exe: Path, version: str) -> bool:
    """The exe carries version as its own (rust/app/build.rs bakes blacklist_detect.__version__ into it)."""
    return version.encode("utf-8") in exe.read_bytes()


def trusts_release_key(exe: Path) -> bool:
    """The exe's updater trusts the release key: an exe made to read a private test feed (tools/self_update_check.py) does not."""
    return updater.PUBLIC_KEY.encode("ascii") in exe.read_bytes()


def lay_out(stage: Path, args: argparse.Namespace) -> list[str]:
    """Copy the release into stage/BlackListDetect; returns the folder-relative files, sorted."""
    top = stage / FOLDER

    def put(rel: str, source: Path) -> None:
        target = top / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)

    put(APP_EXE, args.app_exe)
    put(ORT, args.onnxruntime)
    for name, source in runtime_dlls(args.onnxruntime, args.crt_dir).items():
        put(f"{PurePosixPath(ORT).parent}/{name}", source)
    for model in sorted(path for path in args.models.iterdir() if path.is_dir()):
        for item in sorted(model.rglob("*")):
            if item.is_file():
                put(f"{OCR}/{model.name}/{item.relative_to(model).as_posix()}", item)
    for rel, item in shipped_assets(args.assets, default=not args.no_assets):
        put(f"{ASSETS}/{rel}", item)
    if args.launcher is not None:
        put(LAUNCHER, args.launcher)
    guide = (REPO / "build" / GUIDE).read_text(encoding="utf-8").replace("{version}", args.version)
    (top / GUIDE).write_text(guide, encoding="utf-8-sig", newline="\r\n")
    (top / MARKER).write_text(
        f'"""The Rust app\'s folder; v1.0.1\'s updater takes only an update that has this file."""\n'
        f'__version__ = "{args.version}"\n',
        encoding="utf-8",
    )
    files = sorted({path.relative_to(top).as_posix() for path in top.rglob("*") if path.is_file()} | {FILES_LIST})
    (top / FILES_LIST).write_text("\n".join(files) + "\n", encoding="utf-8")
    return files


def check_update(files: list[str]) -> None:
    """Every file of the update zip passes v1.0.1's updater._allowed, and the marker is there."""
    shipped = [rel for rel in files if rel != LAUNCHER]
    refused = [rel for rel in shipped if not updater._allowed(PurePosixPath(rel))]
    if refused:
        raise SystemExit(f"v1.0.1's updater would leave these out: {refused}")
    if MARKER not in shipped or APP_EXE not in shipped:
        raise SystemExit("The update lacks the marker or the app's exe.")


def update_method(base: str) -> int:
    """How the update zip is packed. One laid over a 1.x folder is unpacked by that version's Python updater, whose
    runtime has _lzma.pyd: LZMA set for the weights (_Lzma) brings it under that updater's 100 MB, where deflate left
    the 2.0.0 zip at 107 MB. The Rust
    updater reads deflate only, and Explorer cannot open LZMA, so later update zips and every full zip are deflate."""
    return zipfile.ZIP_LZMA if updater.parse_version(base) < (2,) else zipfile.ZIP_DEFLATED


class _Lzma(zipfile.LZMACompressor):
    """zipfile's LZMA at its strongest. Model weights are 4-byte floats, and lc=0 lp=2 pb=2 lines the coder up with them
    (the v6 name reader packs to 61 MB against 66 MB); an LZMA reader takes these settings from the entry's own header."""

    def __init__(self, weights: bool) -> None:
        super().__init__()
        self._filter = {"id": lzma.FILTER_LZMA1, "preset": 9 | lzma.PRESET_EXTREME, **({"lc": 0, "lp": 2, "pb": 2} if weights else {})}

    def _init(self) -> bytes:
        props = lzma._encode_filter_properties(self._filter)
        self._comp = lzma.LZMACompressor(lzma.FORMAT_RAW, filters=[self._filter])
        return struct.pack("<BBH", 9, 4, len(props)) + props


@contextlib.contextmanager
def _lzma_for(rel: str):  # noqa: ANN202
    """zipfile packs the next entry with _Lzma, set for weights when rel is a model."""
    with mock.patch.object(zipfile, "_get_compressor", lambda *_: _Lzma(rel.endswith(".onnx"))):
        yield


def write_zip(top: Path, files: list[str], target: Path, method: int = zipfile.ZIP_DEFLATED) -> None:
    target.unlink(missing_ok=True)
    with zipfile.ZipFile(target, "w", method, compresslevel=9 if method == zipfile.ZIP_DEFLATED else None) as archive:
        for rel in files:
            with _lzma_for(rel) if method == zipfile.ZIP_LZMA else contextlib.nullcontext():
                archive.write(top / rel, f"{FOLDER}/{rel}")


def sign(update: Path, args: argparse.Namespace) -> tuple[bytes, str]:
    """version.json for update, and its signature with the key at args.key."""
    from cryptography.hazmat.primitives.serialization import load_pem_private_key

    payload = update.read_bytes()
    manifest = {
        "version": args.version,
        "base": args.base,
        "notes": args.notes,
        "mirrors": [prefix for prefix in updater.MIRRORS if prefix],
        "update": {
            "url": f"{updater.DOWNLOADS}{args.version}/{update.name}",
            "sha256": hashlib.sha256(payload).hexdigest(),
            "size": len(payload),
        },
    }
    data = json.dumps(manifest, ensure_ascii=False, indent=2).encode("utf-8")
    key = load_pem_private_key(args.key.read_bytes(), password=None)
    signature = base64.b64encode(key.sign(data)).decode()
    if not updater.verify(data, signature, args.public_key):
        raise SystemExit("The key does not match the public key the app trusts; the app would refuse this release.")
    release = updater.read_manifest(data)
    if release.needs_full(args.base) or release.size > updater.MAX_SIZE:
        raise SystemExit("The update zip is too big for the app's updater, or base is wrong.")
    return data, signature


def shipped_assets(folder: Path | None, default: bool = True) -> list[tuple[str, Path]]:
    """The pictures and sounds the release ships, as (path under assets/, file): the folder given, else (default) this
    checkout's blacklist_detect/assets with each scene tune as the committed .ogg (rust/assets/sounds) in place of its
    .wav, as rust-preview.yml lays them out. Without them 2.0's previews start black over no sample lobby, 竖琴清风 and
    演说家遇袭 cannot be made and the scenes play no tune."""
    if folder is not None:
        return [(item.relative_to(folder).as_posix(), item) for item in sorted(folder.rglob("*")) if item.is_file()]
    if not default:
        return []
    source = REPO / "blacklist_detect" / "assets"
    oggs = {ogg.stem: ogg for ogg in (REPO / "rust" / "assets" / "sounds").glob("*.ogg")}
    files = []
    for item in sorted(source.rglob("*")):
        if not item.is_file():
            continue
        rel = item.relative_to(source)
        if item.suffix == ".wav" and len(rel.parts) == 1 and item.stem in oggs:
            files.append((f"{item.stem}.ogg", oggs[item.stem]))
        else:
            files.append((rel.as_posix(), item))
    return files


def parse(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", default=__version__, help="the Rust app's version; default blacklist_detect.__version__, "
                        "which the exe reports (rust/app/build.rs)")
    parser.add_argument("--app-exe", type=Path, required=True)
    parser.add_argument("--onnxruntime", type=Path, required=True)
    parser.add_argument("--crt-dir", type=Path, default=Path(os.environ["SystemRoot"], "System32") if os.name == "nt" else None,
                        help="where the Visual C++ runtime onnxruntime.dll imports is; default System32")
    parser.add_argument("--models", type=Path, required=True, help="one folder per model, each with inference.onnx")
    parser.add_argument("--assets", type=Path, help="pictures and sounds the app reads from disk; default this checkout's "
                        "blacklist_detect/assets with the committed rust/assets/sounds/*.ogg in place of their .wav")
    parser.add_argument("--no-assets", action="store_true", help="for tests: ship no pictures or sounds")
    parser.add_argument("--launcher", type=Path, help="the launcher exe; without it no full zip is made")
    parser.add_argument("--base", default="v1.0.1", help="the oldest version the update zip may be laid over")
    parser.add_argument("--notes", nargs="*", help="update notes; default build/notes/<version>.txt")
    parser.add_argument("--key", type=Path, default=Path.home() / ".blacklist-detect" / "release-key.pem")
    parser.add_argument("--public-key", default=updater.PUBLIC_KEY, help="for tests only: a throwaway key's public half")
    parser.add_argument("--out", type=Path, default=REPO / "dist" / "release")
    parser.add_argument("--allow-non-pe", action="store_true", help="for tests on Linux: the app exe may be an ELF stand-in")
    parser.add_argument("--any-version", action="store_true", help="for tests: the app exe is a stand-in that reports no version")
    args = parser.parse_args(argv)
    if args.notes is None:
        notes = REPO / "build" / "notes" / f"{args.version}.txt"
        args.notes = [line.strip() for line in notes.read_text(encoding="utf-8").splitlines() if line.strip()] if notes.is_file() else []
    return args


def main(argv: list[str] | None = None) -> int:
    args = parse(argv)
    foreign = foreign_imports(args.app_exe)
    if foreign is None and not args.allow_non_pe:
        raise SystemExit(f"{args.app_exe} is not a Windows exe.")
    if foreign:
        raise SystemExit(f"The app exe imports DLLs a clean Windows 10 lacks: {foreign}")
    if not (args.allow_non_pe or args.any_version) and not reports_version(args.app_exe, args.version):
        raise SystemExit(f"{args.app_exe} does not report {args.version}: it would offer itself as an update. Build it from the "
                         f"commit whose blacklist_detect/__init__.py says {args.version}.")
    if args.public_key == updater.PUBLIC_KEY and not (args.allow_non_pe or args.any_version) and not trusts_release_key(args.app_exe):
        raise SystemExit(f"{args.app_exe} does not trust the release key: it is a test build, which could never update itself again.")
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        files = lay_out(Path(temp), args)
        check_update(files)
        top = Path(temp) / FOLDER
        update = args.out / f"{FOLDER}-{args.version}-update.zip"
        write_zip(top, [rel for rel in files if rel != LAUNCHER], update, update_method(args.base))
        if args.launcher is not None:
            write_zip(top, files, args.out / f"{FOLDER}-{args.version}-full.zip")
    size = update.stat().st_size
    if size > updater.MAX_SIZE:
        raise SystemExit(f"{update.name} is {size / 1e6:.1f} MB: over the {updater.MAX_SIZE / 1e6:.0f} MB the app's updater takes.")
    data, signature = sign(update, args)
    (args.out / "version.json").write_bytes(data)
    (args.out / "version.json.sig").write_text(signature + "\n", encoding="ascii")
    print(f"{update.name}: {update.stat().st_size / 1e6:.1f} MB, {len(files)} files; signed version.json in {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
