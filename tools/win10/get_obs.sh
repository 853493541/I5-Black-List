#!/usr/bin/env bash
# The portable OBS that stream_obs.py drives, from OBS's own release: get_obs.sh <zip to write>. Needs GH_TOKEN. One
# version, so a check that passed does not start to fail because OBS changed.
set -euo pipefail
gh release download 33.1.0 -R obsproject/obs-studio -p '*Windows-x64.zip' -O "$1" \
  || gh release download 33.1.0 -R obsproject/obs-studio -p '*Windows.zip' -O "$1"
ls -l "$1"
