#!/usr/bin/env bash
# bilibili's public 直播姬 installer, one fixed version, for the part livehime: get_livehime.sh <file to write>. A plain
# request; where their server refuses it, this says so and ends (now and then it serves one network and not the next).
set -euo pipefail
url=https://dl.hdslb.com/bili/bililive/win/Livehime-Win-beta-8.21.0.11860-x64.exe
sum=07b225b341ab8f76b0f138b6da6bcb21  # bilibili's own, from its version page
if [ ! -f "$1" ]; then
  curl -sSfL -o "$1.part" "$url" \
    || { echo "::error::bilibili did not give 直播姬 8.21.0.11860 ($url): refused here, or that version is gone"; exit 1; }
  mv "$1.part" "$1"
fi
echo "$sum  $1" | md5sum -c || { echo "::error::$1 is not the installer this check was written for"; rm -f "$1"; exit 1; }
