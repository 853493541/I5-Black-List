Read CLAUDE.md and docs/dev/PLANNER.md first. This file is state only. The user's asks, with where each stands, are in
ASKS.md beside it: that list is what "done" means; report against it.

# State 2027-01-02 03:20 UTC: every known bug of 2.0 is fixed; the Windows checks are running on the result. Not released.

## 1. Snapshot

- `main` and `1.x` 3c8d990 (v1.0.1). Untouched.
- 2.0 (Rust) is on `claude/kind-galileo-08dymi`, the only branch this session may push. No helper branch is left.
- Test copy for the user: `1月 2.0 测试3` (`build_label!` in `rust/app/src/preview.rs`), from the newest green `rust-preview` run.

## 2. What changed since 2026-12-30

- The bug list of C3 (ASKS.md), all nine rows.
- CI: four dead workflows and the `shipped-v1` job gone; checks take the newest green build instead of a fixed, expired
  one; rust-input, rust-preview, upgrade-check and win10-check start by hand only.
- win10-check covers what it left out before (`setups`): real clicks through adding, importing and undo, a song uploaded,
  自动, 开机启动 after a real restart, the Windows-only Rust tests, every result asserted, and a real OBS.
- upgrade-check also lets 2.0 update itself (`self-update`). That found 已更新到 hidden under 环境测试's card; fixed.
- 直播模式: `docs/dev/stream-check.md`. Two bugs found with OBS and fixed: no marks for viewers on Windows 11 24H2
  (v1.0.1 has it too), and none after 直播画面 was minimised.

## 3. Order of the Windows checks

1. Push; `rust` runs by itself. Dispatch `rust-preview` and `rust-input`.
2. `upgrade-check` with `build_run` = the `rust` run: it needs only that run's `app-windows-release`, there about 15 minutes in.
3. `win10-check` with `setups`, `upgrade_kit` and `upgrade` true, `upgrade_run` and `input_run` = the two runs above.
   `app-full-zip` is kept 3 days, `windows-tests` and `app-a11y-preview` 7.

## 4. Waiting on

1. The user: their PC for the real 直播姬 and the real game (`docs/dev/stream-check.md`, last part).
2. The user: the word to release ("Don't release anything until I say so"). Signing needs the release key on the user's PC.

## 5. Known limits, not fixed

- A badly damaged mp4, mov or flac can still close the app when memory is very short. `.mov` with ALAC and `.mkv` with PCM are refused.
- A chat message of two words pasted into 批量导入 reads as a name and its 原因.
- Friends keep v1.0.1's launcher, so a few rare cases of a failed update stay as they are in v1.0.1.
- `使用说明.txt.failed` stays after a failed lay-over; an update made from the tray says 已更新到 to a hidden window.

## 6. Temporary deviations

- Helpers run at medium effort (the user's ask B5), not CLAUDE.md's "high".

Start line for the next session: you are the master. Read CLAUDE.md, docs/dev/PLANNER.md, then
docs/dev/handoff-2027-01-02/HANDOFF.md and ASKS.md, and continue at section 3.
