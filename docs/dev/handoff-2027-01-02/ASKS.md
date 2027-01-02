# Asks, 2027-01-02 (fixing 2.0's bugs)

The user's words; a status each. Done means proven, with the evidence named. Older asks:
`docs/dev/handoff-2026-12-30/ASKS.md` (B5, Opus helpers at medium effort, and B7, no release until the user says so, still stand).

| # | Ask (the user's words) | Status |
|---|---|---|
| C1 | "What was the latest progress on this project?" | Done, in chat |
| C2 | "Explain the bugs to me." | Done, in chat |
| C3 | "Rank them by critical or to non-critical, and spin up subagents to fix those." | Merged, all nine rows; the Windows runs on the result pass |
| C4 | "keep fixing" | Two more bugs found by the Windows 10 check, fixed (HANDOFF.md, section 2) |
| C5 | "come up with a way to check with all featrues work correctly in windows 10" | Done: all five parts pass on Windows 10 22H2 (HANDOFF.md, section 3) |
| C6 | "look into ooutdated CI tests" | Merged (77645b7); rust-switchover and tests green |
| C7 | "about the stream part, come up with a plan, possiblity of downlading that on win 10 of your mahicnes and test? if not, a plan to check on my pc?" | Done in part: 直播姬 installs on GitHub's Windows but needs a login, so OBS, which it is built on, stands in; two bugs found and fixed; the plan for the user's PC is in `docs/dev/stream-check.md` |
| C8 | "Come up with a thing about running the stream thing on your PC ... my Windows is actually Windows 11 ... It doesn't really match" | Done with a real OBS on Windows 10; 直播姬's own parts pass on Windows Server only, its installer is refused now |
| C9 | "You can connect to my PC. You can test it right now." | Done: windowed, minimised and a 嘉宾 scene pass in the real 直播姬, with a picture of a lobby; full-screen in a scene made for a small window misplaces the marks, which the user does not want fixed (stream-check.md) |
| C10 | "save the picture that you used to my desktop so I can manually check" | Done: `lobby-test-picture.png` on the user's desktop; their own look is open |
| C11 | "can we release one version that does both ... The first step is something backup ... come up with a release plan?" | Written: `docs/dev/release-plan-2.0.md`; waits for the user's yes |
| C12 | 竖琴清风 and 数学公式: "we still haven't fixed the problem where the bottom button related part is uncovered ... we need a better new version ... two Opus extra high agent ... I want it to be good" | Building: branches `claude-tmp/scene-lyre` and `claude-tmp/scene-equation` (local) |
| C13 | The first new versions: "a little bit too shiny"; "the green border is too strong ... the birds being a little more animated ... moving correctly"; "the pink heart is taking too big of size ... the scene is towards blue ... it focuses on the big thing rather than improving the smaller things" | In C12 |
| C14 | "The goal of this is improving general quality ... not one big enhancement or making into another scene. It still feels exactly like before, but everything is better quality." | The rule for C12: v1.0.1's scene, place for place, every part better made, and the bottom closed |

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
