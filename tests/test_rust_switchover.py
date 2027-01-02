"""The Rust switch-over release (build/make_rust_release.py, docs/dev/research/rust-switchover.md)."""

from __future__ import annotations

import argparse
import base64
import importlib.util
import os
import struct
import subprocess
import sys
from pathlib import Path, PurePosixPath

import pytest

from blacklist_detect import __version__, updater

REPO = Path(__file__).resolve().parent.parent


def _load(name: str, path: Path):  # noqa: ANN202
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


release = _load("make_rust_release", REPO / "build" / "make_rust_release.py")


def _pe(dlls: list[str]) -> bytes:
    """A minimal PE32+ file whose import table names dlls."""
    section_rva, raw = 0x1000, 0x200
    descriptors = 20 * (len(dlls) + 1)
    names, offsets = b"", []
    for dll in dlls:
        offsets.append(section_rva + descriptors + len(names))
        names += dll.encode("ascii") + b"\0"
    body = b"".join(struct.pack("<12xI4x", rva) for rva in offsets) + bytes(20) + names
    optional = bytearray(240)
    struct.pack_into("<H", optional, 0, 0x20B)
    struct.pack_into("<II", optional, 112 + 8, section_rva, len(body))
    head = bytearray(b"MZ" + bytes(0x3A) + struct.pack("<I", 0x40))
    head += b"PE\0\0" + struct.pack("<HH12xHH", 0x8664, 1, len(optional), 0x22) + optional
    head += struct.pack("<8sIIII16x", b".idata", len(body), section_rva, len(body), raw)
    return bytes(head.ljust(raw, b"\0")) + body


def test_pe_imports_reads_the_import_table(tmp_path: Path) -> None:
    exe = tmp_path / "app.exe"
    exe.write_bytes(_pe(["KERNEL32.dll", "api-ms-win-crt-runtime-l1-1-0.dll", "VCRUNTIME140.dll", "opencv_world4100.dll"]))
    assert release.pe_imports(exe.read_bytes())[:2] == ["kernel32.dll", "api-ms-win-crt-runtime-l1-1-0.dll"]
    assert release.foreign_imports(exe) == ["opencv_world4100.dll", "vcruntime140.dll"]
    # dcomp.dll: DirectComposition, in Windows since 8; the scenes' see-through window draws through it.
    exe.write_bytes(_pe(["user32.dll", "d3d12.dll", "dcomp.dll"]))
    assert release.foreign_imports(exe) == []
    exe.write_bytes(b"\x7fELF")
    assert release.foreign_imports(exe) is None


def test_every_file_of_the_update_passes_v101s_updater(tmp_path: Path) -> None:
    models = tmp_path / "models" / "PP-OCRv5_mobile_det"
    models.mkdir(parents=True)
    (models / "inference.onnx").write_bytes(b"onnx")
    for name in ("app.exe", "ort.dll"):
        (tmp_path / name).write_bytes(b"MZ")
    args = release.parse(["--version", "v2.0.0", "--app-exe", str(tmp_path / "app.exe"), "--onnxruntime", str(tmp_path / "ort.dll"),
                          "--models", str(tmp_path / "models"), "--launcher", str(tmp_path / "app.exe"), "--notes", "换新"])
    files = release.lay_out(tmp_path / "stage", args)
    release.check_update(files)
    assert release.FILES_LIST in files and release.MARKER in files and release.LAUNCHER in files
    assert "blacklist_detect/ocr/PP-OCRv5_mobile_det/inference.onnx" in files
    assert all(updater._allowed(PurePosixPath(rel)) for rel in files if rel != release.LAUNCHER)
    listed = (tmp_path / "stage" / "BlackListDetect" / release.FILES_LIST).read_text(encoding="utf-8").split()
    assert listed == files
    with pytest.raises(SystemExit):
        release.check_update([*files, "blacklist_detect/models/x/inference.onnx"])


def test_the_release_ships_the_visual_cpp_runtime_beside_onnxruntime(tmp_path: Path) -> None:
    # onnxruntime.dll imports the Visual C++ runtime; on a PC without the redistributable the names could not be read.
    crt = tmp_path / "System32"
    crt.mkdir()
    (crt / "msvcp140.dll").write_bytes(_pe(["kernel32.dll", "VCRUNTIME140.dll", "api-ms-win-crt-heap-l1-1-0.dll"]))
    (crt / "vcruntime140.dll").write_bytes(_pe(["kernel32.dll"]))
    (crt / "vcruntime140_1.dll").write_bytes(_pe(["vcruntime140.dll"]))
    ort = tmp_path / "onnxruntime.dll"
    ort.write_bytes(_pe(["kernel32.dll", "MSVCP140.dll", "VCRUNTIME140_1.dll", "dxgi.dll"]))
    models = tmp_path / "models" / "PP-OCRv5_mobile_det"
    models.mkdir(parents=True)
    (models / "inference.onnx").write_bytes(b"onnx")
    (tmp_path / "app.exe").write_bytes(b"MZ")
    args = release.parse(["--version", "v2.0.0", "--app-exe", str(tmp_path / "app.exe"), "--onnxruntime", str(ort),
                          "--crt-dir", str(crt), "--models", str(tmp_path / "models"), "--notes", "换新"])
    files = release.lay_out(tmp_path / "stage", args)
    release.check_update(files)
    shipped = {rel for rel in files if rel.endswith(".dll")}
    assert shipped == {"blacklist_detect/onnxruntime.dll", "blacklist_detect/msvcp140.dll", "blacklist_detect/vcruntime140.dll",
                       "blacklist_detect/vcruntime140_1.dll"}
    (crt / "vcruntime140.dll").unlink()
    with pytest.raises(SystemExit, match="vcruntime140.dll"):
        release.lay_out(tmp_path / "again", args)


def test_an_exe_made_for_a_private_test_feed_is_not_released(tmp_path: Path) -> None:
    # tools/self_update_check.py overwrites the release key in a copy of the exe: released, it could never update again.
    exe = tmp_path / "app.exe"
    args = ["--version", "v2.0.0", "--app-exe", str(exe), "--onnxruntime", str(exe), "--models", str(tmp_path), "--out", str(tmp_path / "out")]
    exe.write_bytes(_pe(["kernel32.dll"]) + b"\0v2.0.0\0" + b"A" * 43 + b"=")
    with pytest.raises(SystemExit, match="does not trust the release key"):
        release.main(args)
    exe.write_bytes(exe.read_bytes() + updater.PUBLIC_KEY.encode())
    assert release.trusts_release_key(exe)


def test_a_release_whose_exe_reports_another_version_is_refused(tmp_path: Path) -> None:
    # An exe that said 0.1.0 offered its own release as 发现新版本 on every start.
    exe = tmp_path / "app.exe"
    exe.write_bytes(_pe(["kernel32.dll"]) + b"\0v1.0.1\0")
    assert release.reports_version(exe, "v1.0.1")
    assert not release.reports_version(exe, "v2.0.0")
    assert release.parse(["--app-exe", str(exe), "--onnxruntime", str(exe), "--models", str(tmp_path)]).version == __version__
    with pytest.raises(SystemExit, match="does not report v2.0.0"):
        release.main(["--version", "v2.0.0", "--app-exe", str(exe), "--onnxruntime", str(exe), "--models", str(tmp_path),
                      "--out", str(tmp_path / "out")])


def _probe() -> Path | None:
    name = "switchover_probe.exe" if os.name == "nt" else "switchover_probe"
    path = REPO / "rust" / "target" / "debug" / "examples" / name
    return path if path.is_file() else None


@pytest.mark.skipif(_probe() is None, reason="cargo build -p data --example switchover_probe first")
def test_v101_takes_the_rust_release_end_to_end() -> None:
    has_tag = subprocess.run(["git", "rev-parse", "-q", "--verify", "refs/tags/v1.0.1"], cwd=REPO, capture_output=True).returncode == 0
    if not has_tag:
        pytest.skip("git fetch origin tag v1.0.1 --no-tags first")
    result = subprocess.run([sys.executable, str(REPO / "tools" / "rust_golden_switchover.py"), "--probe", str(_probe())],
                            cwd=REPO, capture_output=True, text=True, timeout=240)
    assert result.returncode == 0, result.stdout[-3000:] + result.stderr[-3000:]


def _v101_updater(tmp_path: Path):  # noqa: ANN202
    """updater.py exactly as v1.0.1 shipped it (commit 3c8d990), not this checkout's."""
    shown = subprocess.run(["git", "show", "3c8d990:blacklist_detect/updater.py"], cwd=REPO, capture_output=True)
    if shown.returncode != 0:
        pytest.skip("v1.0.1's commit 3c8d990 is not in this clone")
    path = tmp_path / "updater_v101.py"
    path.write_bytes(shown.stdout)
    spec = importlib.util.spec_from_file_location("updater_v101", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules["updater_v101"] = module  # its dataclasses look their module up there
    spec.loader.exec_module(module)
    return module


class _Answer:
    def __init__(self, body: bytes) -> None:
        self.status_code, self.content, self.text = 200, body, body.decode("utf-8")

    def raise_for_status(self) -> None:
        pass


def test_v101_offers_the_rust_release_as_an_update(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A v1.0.1 player sees v2.0.0 as newer and takes it in the app: the version compares above, version.json as
    make_rust_release signs it reads, and it needs no full download."""
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    old = _v101_updater(tmp_path)
    assert old.parse_version("v2.0.0") > old.parse_version("v1.0.1")
    assert old.parse_version("2.0.0") > old.parse_version("v1.0.1")
    # A version with a suffix reads as none at all: v1.0.1 would refuse the release, so it must be plain numbers.
    assert old.parse_version("v2.0.0-beta") == ()
    key = Ed25519PrivateKey.generate()
    (tmp_path / "key.pem").write_bytes(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                                         serialization.NoEncryption()))
    public = base64.b64encode(key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)).decode()
    update = tmp_path / "BlackListDetect-v2.0.0-update.zip"
    update.write_bytes(b"zip" * 1000)
    args = argparse.Namespace(version="v2.0.0", base="v1.0.1", notes=["换新"], key=tmp_path / "key.pem", public_key=public)
    manifest, signature = release.sign(update, args)
    monkeypatch.setattr(old, "PUBLIC_KEY", public)
    monkeypatch.setenv("APPDATA", str(tmp_path / "appdata"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "appdata"))

    class Session:
        def get(self, url: str, timeout=None) -> _Answer:  # noqa: ANN001
            assert url.endswith(("/releases/latest/download/version.json", "/releases/latest/download/version.json.sig"))
            return _Answer(signature.encode() if url.endswith(".sig") else manifest)

    offered = old.fetch_release(Session(), current="v1.0.1")
    assert offered is not None and offered.version == "v2.0.0"
    assert not offered.needs_full("v1.0.1")
    assert offered.url == f"{old.DOWNLOADS}v2.0.0/{update.name}" and offered.size <= old.MAX_SIZE
    assert old.fetch_release(Session(), current="v2.0.0") is None


def test_v101_unpacks_the_lzma_update_zip(tmp_path: Path) -> None:
    """The update laid over v1.0.1 is packed with LZMA, to fit its 100 MB; v1.0.1's own stage() unpacks every file
    byte for byte. Later updates (base 2.x, read by the Rust updater) and full zips (opened in Explorer) stay deflate."""
    import zipfile

    old = _v101_updater(tmp_path)
    models = tmp_path / "models" / "PP-OCRv6_medium_rec"
    models.mkdir(parents=True)
    (models / "inference.onnx").write_bytes(os.urandom(4096) + b"weights" * 4096)
    (models / "inference.yml").write_text("名字: 示例坏人\n", encoding="utf-8")
    for name in ("app.exe", "ort.dll"):
        (tmp_path / name).write_bytes(b"MZ" + os.urandom(1024))
    args = release.parse(["--version", "v2.0.0", "--app-exe", str(tmp_path / "app.exe"), "--onnxruntime", str(tmp_path / "ort.dll"),
                          "--models", str(tmp_path / "models"), "--notes", "换新"])
    files = release.lay_out(tmp_path / "stage", args)
    top = tmp_path / "stage" / "BlackListDetect"
    update = tmp_path / "update.zip"
    release.write_zip(top, files, update, release.update_method(args.base))
    with zipfile.ZipFile(update) as packed:
        assert {item.compress_type for item in packed.infolist()} == {zipfile.ZIP_LZMA}
        # The entry's LZMA header: byte 4 is (pb * 5 + lp) * 9 + lc, 108 for the weights' lc=0 lp=2 pb=2, 93 otherwise.
        raw = update.read_bytes()
        header = {}
        for item in packed.infolist():
            name, extra = struct.unpack_from("<HH", raw, item.header_offset + 26)
            header[item.filename.rsplit("/", 1)[-1]] = raw[item.header_offset + 30 + name + extra + 4]
        assert header["inference.onnx"] == 108 and header["模仿者小工具.exe"] == 93
    root = tmp_path / "install"
    root.mkdir()
    staged = old.stage(update, root, "v2.0.0")
    for rel in files:
        assert (staged / rel).read_bytes() == (top / rel).read_bytes(), rel
    assert release.update_method("v2.0.0") == zipfile.ZIP_DEFLATED


def test_the_release_ships_the_pictures_the_previews_and_scenes_read(tmp_path: Path) -> None:
    """2.0 reads its posters, sample lobby, 演说家遇袭's pictures and the scene tunes from disk: without them a preview
    starts black over no lobby and those scenes cannot be made. The tunes go as the committed .ogg, not the .wav."""
    for name in ("app.exe", "ort.dll"):
        (tmp_path / name).write_bytes(b"MZ")
    (tmp_path / "models").mkdir()
    base = ["--version", "v2.0.0", "--app-exe", str(tmp_path / "app.exe"), "--onnxruntime", str(tmp_path / "ort.dll"),
            "--models", str(tmp_path / "models"), "--notes", "换新"]
    files = release.lay_out(tmp_path / "stage", release.parse(base))
    assets = release.ASSETS
    for rel in ("posters/lyre.jpg", "posters/equation.jpg", "sample-lobby.jpg", "birds/perch.png", "role_conductor.png",
                "orator_paper.png", "wedding-canon.ogg", "lyre.ogg"):
        assert f"{assets}/{rel}" in files, rel
    assert not [rel for rel in files if rel.startswith(assets) and rel.endswith(".wav") and "/" not in rel[len(assets) + 1:]
                and (REPO / "rust" / "assets" / "sounds" / (Path(rel).stem + ".ogg")).is_file()]
    release.check_update(files)
    bare = release.lay_out(tmp_path / "bare", release.parse([*base, "--no-assets"]))
    assert not [rel for rel in bare if rel.startswith(assets)]
