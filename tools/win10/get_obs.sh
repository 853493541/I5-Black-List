#!/usr/bin/env bash
# The portable OBS that stream_obs.py drives, from OBS's own release: get_obs.sh <zip to write> [version]. Needs GH_TOKEN. One
# version, so a check that passed does not start to fail because OBS changed.
set -euo pipefail
version=${2:-33.1.0}
gh release download "$version" -R obsproject/obs-studio -p '*Windows-x64.zip' -O "$1" \
  || gh release download "$version" -R obsproject/obs-studio -p '*Windows.zip' -O "$1"
# OBS needs Microsoft's Visual C++ runtime, which a clean Windows 10 lacks (that is the point of win10-check): beside its
# own exe, where nothing but OBS finds it. From PyPI's msvc-runtime, the same DLLs as in the redistributable.
temp=$(mktemp -d)
python=$(command -v python3 || command -v python)
"$python" -m pip download -q --no-deps --only-binary=:all: --platform win_amd64 --python-version 3.12 --implementation cp \
  -d "$temp" msvc-runtime==14.51.36231
"$python" -I - "$1" "$temp"/msvc_runtime-*.whl <<'PY'
import sys, zipfile
obs, wheel = sys.argv[1:]
with zipfile.ZipFile(obs, "a") as out, zipfile.ZipFile(wheel) as runtime:
    exe = next(name for name in out.namelist() if name.endswith("bin/64bit/obs64.exe"))
    for name in runtime.namelist():
        if "/Scripts/" in name and name.endswith(".dll"):
            out.writestr(exe.replace("obs64.exe", name.rsplit("/", 1)[1]), runtime.read(name), zipfile.ZIP_DEFLATED)
PY
rm -rf "$temp"
ls -l "$1"
