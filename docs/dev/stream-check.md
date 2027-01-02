# Checking 直播模式: what viewers see

直播模式 shows its marks in a window of its own, 直播画面 (title 模仿者小工具·直播画面), which the streamer adds to 直播姬 as a
窗口捕获 over the game. 直播姬 is built on OBS, and both ask Windows for the picture (Windows Graphics Capture, WGC).

## What runs by itself

| Check | Where | What it proves |
|---|---|---|
| `rust/app/input_test/stream.py` | rust-input (windows-2022), win10-check `stream` (Windows 10 22H2) | WGC gets 直播画面 with the marks, and the streamer never sees it on the desktop |
| `rust/app/input_test/stream_obs.py` | rust-preview's `viewers` (windows-2022, windows-2025), win10-check `stream` | A real OBS 33.1.0 with the game and 直播画面: clear before a check, marks where the streamer sees them, the 嘉宾 scene moving, clear again after the lobby closes, and back after 直播画面 was minimised |
| `rust/app/input_test/stream_livehime.py` | win10-check `livehime` (only when named) | 直播姬's own `obs.dll`, `libobs-winrt.dll` and `win-capture.dll`, loaded without 直播姬 itself, get the same cases |

windows-2022 (build 20348) captures as Windows 10 does, windows-2025 (build 26100) as Windows 11 24H2.

## What Windows wants of 直播画面 (measured 2027-01-02)

- Windows 11 from build 26100 (24H2) refuses to capture a window that never takes the focus (`WS_EX_NOACTIVATE`), as Windows 10
  does: 0x80070057 wherever it sits, so OBS has no picture at all (stream-probe 53238405630). With the style off it gets every
  mark, also with the window off the screen (53239010059). Taking the taskbar button away needs that style, so there
  直播画面 keeps its button. Both numbers are from Windows Server 2025 (26100). The user's own Windows 11 (26300) takes the window
  without a button (2027-01-02, below), so v1.0.1, which sets the style on every Windows 11, is not broken on every PC from 24H2
  on, only where Windows refuses. 2.0 asks Windows on each PC and does what it answers.
- On build 20348 OBS gets the marks with 直播画面 on the screen or at its edge.
- A minimised window gives no picture on any Windows; the app brings 直播画面 back when a check has something to show.

## The real 直播姬

stream-probe 53240034536 (windows-2022): bilibili's own 8.21.0 (373 MB, signature valid) downloads, installs silently
(`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-`, 55 s) and opens, then stops at its login window. Nothing of it can be used
without a bilibili account, and a player's account has no place on a public test machine. It captures windows with OBS's own
parts (`plugins\win-capture.dll`, `libobs-winrt.dll`, run 53240970837), so what OBS gets there is what it should get. So the last step is on the
user's PC, where 直播姬 is logged in already.

Its own parts were driven without it on windows-2022 (run 53254813152, 22 of 22): its `obs.dll` is OBS 32.0.4. On Windows 10 (19045)
they have not run: bilibili's server answered 403 to every download after that one. Plain OBS 32.0.4 passes there (53255614592, 21 of 21).
These checks ask for 采集方式 2 (Windows Graphics Capture). `win-capture.dll` starts with 0 (自动), which in plain OBS 32.0.4 means BitBlt
for 直播画面: an opaque black window over the game (53257138248). The user's 直播姬 is on 自动 everywhere and shows no black window (below).

### Result on the user's PC, 2027-01-02

直播姬 8.17.1, logged in, every 窗口捕捉 on 自动; Windows 11 build 26300, 3840x2160 at 200 %; 2.0 测试4 in a data folder of its own;
the sample lobby (a picture in a browser window, at the user's word: no real game). Measured in 直播姬's own preview; nothing went live.

| Case | Marks in the preview | Where | After the lobby closes |
|---|---|---|---|
| Lobby full-screen, in a scene made for a small window | yes, but not on the game | misplaced (see The misfit) | gone |
| Lobby in a window, also with a screenshot of the user's | yes | 1 px off at most, in a 2160x1215 preview | not seen: 直播姬 was minimised by then |
| 直播画面 minimised first | yes, it came back by itself | 1 px off at most | gone after 12.0 s |
| 嘉宾 scene (玫瑰花边) | yes, moving for about 4 s | not measured | gone after 1.0 s |

Before the check the game shows through 直播画面. 直播姬's scene file and the player's own data were the same before and after.
直播姬 updated itself from 8.10.0 to 8.17.1 as it opened, so nothing here is about 8.10.0. Its log says why there is no black window:
on 自动 it chooses WGC for 直播画面, where plain OBS chose BitBlt.

The misfit (first written down here as a pass: the marks had been compared with the streamer's screen, not with the game as
viewers see it). Scene 2 was made for a small window; with the game full-screen only 31 % of it is in the picture.
`where_livehime_has_it` (`rust/win/src/livehime/follow.rs`) follows the game only while at least half of it is in the picture, so the
marks are drawn fitted and centred, as if the game filled it: ring, card and glow are not on the game, and the log says so. The user
calls this breaking the app on purpose and expects no fix.

Measured in 直播画面's own window, not in 直播姬 (its capture was gone from Scene 2 by then): on a whole 16:9 game the glow is on all
four edges to the pixel full-screen, and within 6 px in a window; ring and card are within 2 px of the screen's, but for the card's
right edge, which is further left because the stream's card hides the name (玩家一). A cropped lobby picture puts the glow off the
picture's edges: check that on a whole screen (`SCREEN_IN_CROP`).

Not covered: MuMu with the real game, a second screen, sound, and an actual broadcast.

## On the user's PC

What only it can show: 直播姬 itself, MuMu with the real game, a real graphics card, sound, two screens. It is Windows 11 (build
26300), so it proves nothing about Windows 10; the closest real PC for that is the friend's laptop (build 19045).

The user does three things once:
1. Opens 直播姬 and MuMu as for a stream. No need to go live.
2. In the Claude desktop app: Settings, Claude Code, Remote Control, on.
3. Allows the connection when asked, and says "go" in the chat of the session on that PC.

On 2027-01-02 that PC did not lend its folders to a cloud session, but a new session could be started on it.

Then the agent, over that connection, in a data folder of its own (`--data`), never in the player's list, settings or v1.0.1:
1. Unpacks the newest test copy and starts it with 直播模式 on and a made-up list.
2. Looks at 直播姬's scene file (the app's 直播画面 lines in `app.log`) and, if 直播画面 is not among its sources, adds it or asks
   the user to add it as they did for v1.0.1.
3. Shows the sample lobby, presses the hotkey, and takes 直播姬's own window before, during and after
   (`--wgc-grab <window> <file>`): marks on the game, the 嘉宾 scene moving, clear again.
4. Does the same on a real lobby when the user has one open, full-screen and windowed.
5. Closes the test copy, deletes its folder, and reports with the pictures. Those pictures can show the account's name, so they stay
   on the PC and in the chat, never in the repository.

Without Remote Control the same steps can be one file to double-click, which leaves a folder of pictures to send.

The probe behind these numbers (`tools/win10/stream_probe.py`, `stream_where.py`, stream-probe.yml) was temporary: it is in the
history at c6b6ab6.
