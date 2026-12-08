"""tools/extreme_lists.py: the extreme 批量导入 pastes on disk are the ones it makes, and they hold what they say."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import extreme_lists  # noqa: E402

from blacklist_detect.importing import plan_import  # noqa: E402


def test_files_on_disk_are_what_the_tool_makes():
    for name, text in extreme_lists.build().items():
        assert (ROOT / "tests" / "fixtures" / "extreme" / name).read_bytes() == b"\xef\xbb\xbf" + text.encode("utf-8"), name


def test_two_thousand_people_in_the_friends_way():
    text = extreme_lists.build()[extreme_lists.FILES[0]]
    rows = plan_import(text, [])
    assert len(rows) == 2000 and all(row.checked for row in rows)
    assert not extreme_lists.REAL & {row.name for row in rows}
    # Her shape: 名字（原因）, names sharing one 原因, and 原因 the notes app broke onto the next line.
    assert "，" in text.split("（")[0] or any("，" in line.split("（")[0] for line in text.splitlines())
    assert sum(1 for line in text.splitlines() if "（" in line and "）" not in line) > 50
