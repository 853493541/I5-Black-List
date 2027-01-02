# Asks, 2027-01-02 (fixing 2.0's bugs)

The user's words; a status each. Done means proven, with the evidence named. Older asks:
`docs/dev/handoff-2026-12-30/ASKS.md` (B5, Opus helpers at medium effort, and B7, no release until the user says so, still stand).

| # | Ask (the user's words) | Status |
|---|---|---|
| C1 | "What was the latest progress on this project?" | Done, in chat |
| C2 | "Explain the bugs to me." | Done, in chat |
| C3 | "Rank them by critical or to non-critical, and spin up subagents to fix those." | Building: the ranking is below |
| C4 | "keep fixing" | Building |
| C5 | "come up with a way to check with all featrues work correctly in windows 10" | Building: win10-check widened (fix/win10-wide, fix/win10-clicks, fix/win10-self-update) |
| C6 | "look into ooutdated CI tests" | Building: fix/ci-outdated |
| C7 | "about the stream part, come up with a plan, possiblity of downlading that on win 10 of your mahicnes and test? if not, a plan to check on my pc?" | Building: stream-probe.yml tries the real 直播姬 and OBS; `stream_obs.py` checks what viewers get |

## The ranking (C3)

Bug numbers are those of `docs/dev/handoff-2026-12-30/refs/bugs_<report>.md`. Base of every fix branch: 7da7e77.

| Rank | What the player sees | Bugs | Branch |
|---|---|---|---|
| 1 critical | After 清空数据 no check runs; 编辑 changes the wrong person; Alt+F4 on a dialog blocks checks | logic 1, 2, 3, 5 | fix/dialogs |
| 1 critical | Names lost when a save fails; 清空数据 that fails looks done; a good update undone | data 1-13, strange 11 | fix/saves |
| 1 critical | A graphics driver reset closes the app | windows 1, 6, logic 4 | fix/graphics |
| 1 critical | A damaged sound or video file closes the app; no sound after a headset comes back | strange 1, 2, 9, windows 3, 4, compare a4 | fix/sound |
| 2 serious | Two screens: 自动 never fires, marks vanish; the corner message takes the focus | windows 2, 5, 7, 8 | fix/screens |
| 2 serious | 批量导入 makes people out of headings, merges two people, doubles the 原因 | strange 4-8, 10 | fix/import |
| 3 minor | Lists and keys: 嘉宾 does not scroll, no right-click menu, PageUp / Home | compare a1-a3, a5, a6 | fix/lists |
| 3 minor | Looks: the wave over the song's name, unreadable buttons in 深色, uneven lines | looks 1-25 | fix/looks |
| 3 minor | Wording: untrue and translated lines | wording A-C, compare b | fix/lists |
