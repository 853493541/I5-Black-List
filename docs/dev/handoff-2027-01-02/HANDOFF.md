Read CLAUDE.md and docs/dev/PLANNER.md first. This file is state only. The user's asks, with where each stands, are in
ASKS.md beside it: that list is what "done" means; report against it.

# State 2027-01-02 07:50 UTC: 2.0 passes every part of the Windows 10 check, and its marks show in the user's real 直播姬. Not released.

## 1. Snapshot

- `main` and `1.x` 3c8d990 (v1.0.1). Untouched.
- 2.0 (Rust) is on `claude/kind-galileo-08dymi`, the only branch this session may push. No helper branch is left.
- Test copy for the user: `1月 2.0 测试4` (`build_label!` in `rust/app/src/preview.rs`), rust-preview run 53251356216.

## 2. What changed since 2026-12-30

- The bug list of C3 (ASKS.md), all nine rows.
- CI: four dead workflows and the `shipped-v1` job gone; checks take the newest green build instead of a fixed, expired
  one; rust-input, rust-preview, upgrade-check and win10-check start by hand only.
- win10-check covers what it left out before (`setups`): real clicks through adding, importing and undo, a song uploaded,
  自动, 开机启动 after a real restart, the Windows-only Rust tests, every result asserted, and a real OBS.
- upgrade-check also lets 2.0 update itself (`self-update`). That found 已更新到 hidden under 环境测试's card; fixed.
- 直播模式: `docs/dev/stream-check.md`. Two bugs found with OBS and fixed: no marks for viewers on Windows 11 24H2
  (v1.0.1 has it too, where Windows refuses: not on the user's PC), and none after 直播画面 was minimised.

- Found by the Windows 10 check and fixed (c255f42): a first start opened the window partly under the taskbar, and with a
  windowed game every mark sat 10 to 20 px off (2.0 never asked Windows where the game's window is).

## 3. The Windows checks

Results on the app code of c255f42 (Windows 10 Pro 22H2, 19045, Chinese, 150 %):

| Part | Run | |
|---|---|---|
| update, folder, clicks | 53253846336 | pass |
| scenes | 53256472496 | pass (Rust tests 259) |
| stream | 53262059513 | pass (marks 56, stream 38, a real OBS 21) |

Order for a new build: push (`rust` runs by itself); dispatch `rust-preview` and `rust-input`; `upgrade-check` with `build_run` =
the `rust` run; `win10-check` with `upgrade_run` and `input_run` = the two runs above, `parts` empty for all five side by side or
some by name. Artifacts last 3 to 14 days. A part that says "Not through after N minutes" with no check started is the virtual
machine hanging: dispatch that part again.

## 4. Waiting on

1. Nothing more in the real 直播姬: every case of normal use passes there (`docs/dev/stream-check.md`; one misfit in an unusual scene, not to be fixed). The comments in `stream_marks.rs` still say
   every Windows 11 from 26100 on refuses a window without a taskbar button; the user's 26300 does not. Put right with the next change there.
2. 数学公式 once came out 27.7 dB from its preview on Windows 10 without a graphics card (53253846336, limit 40); it passed
   there before and after. Cause unknown; the test now prints which of the two pictures was off.
3. 直播姬's own capture parts on Windows 10: part `livehime`, when bilibili lets its installer be downloaded again.
4. The user: the word to release ("Don't release anything until I say so"). Signing needs the release key on the user's PC. The plan:
   `docs/dev/release-plan-2.0.md`.

## 5. Known limits, not fixed

- A badly damaged mp4, mov or flac can still close the app when memory is very short. `.mov` with ALAC and `.mkv` with PCM are refused.
- A chat message of two words pasted into 批量导入 reads as a name and its 原因.
- Friends keep v1.0.1's launcher, so a few rare cases of a failed update stay as they are in v1.0.1.
- `使用说明.txt.failed` stays after a failed lay-over; an update made from the tray says 已更新到 to a hidden window.

## 6. Temporary deviations

- Helpers run at medium effort (the user's ask B5), not CLAUDE.md's "high".

Start line for the next session: you are the master. Read CLAUDE.md, docs/dev/PLANNER.md, then
docs/dev/handoff-2027-01-02/HANDOFF.md and ASKS.md, and continue at section 3.
