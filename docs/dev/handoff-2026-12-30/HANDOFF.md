Read CLAUDE.md and docs/dev/PLANNER.md first. This file is state only. The user's asks, with where each stands, are in
ASKS.md beside it: that list is what "done" means; report against it.

# Update 2026-12-30 05:10 UTC: 2.0 has its two scenes and 批量导入; the bug fixes are being collected. Not released.

## 1. Snapshot

- `main` 3c8d990 = `1.x` 3c8d990 (v1.0.1, 2026-10-18), the latest release. Untouched.
- 2.0 (Rust) is on `claude/clever-goodall-1o8x9b`; this file is on the same branch. It is the only branch this session may push.
- Last commit with every Windows check green, a Chinese Windows 10 22H2 included (win10-check run 52653071333): 1e34df8.
- c58d659 (批量导入 and the marks' light): Windows 840 passed, 0 failed (run 52677287030). Two reds, see section 6.
- Test copy for the user: `12月 2.0 测试2`, built from 9b59062 (artifact 18195458817 of run 52639043157, gone on 2027-01-13).
  It has none of this session's work. The next one is `测试3` (`build_label!` in `rust/app/src/preview.rs`).
- Agents running: seven fixers, told at 05:00 UTC to commit and hand back (section 3).

## 2. Asks

See ASKS.md. 10 asks: 6 done, 2 standing rules (B5, B7), 2 open (B8, B9).

## 3. Packages

| Package | Asks it closes | State | Branch / commit |
|---|---|---|---|
| 批量导入 redesign, its scroll mark | B8 | merged | c58d659, db7b2d3 |
| 数学公式, 竖琴清风, the moving light on their marks | B8 | merged | 188289d, bd4f491, 41a1a4a |
| Clean-up of Python-style code | B4 | merged | 1e34df8 |
| Bug hunt, six reports | B9 | done | `refs/bugs_*.md` |
| 清空数据 / 使用声明, main window usable behind a dialog, Alt+F4, day change | B9 | building | local `fix/dialogs-hold-main` |
| Lost graphics device, WARP, scenes at 33 ms, `LATE_S` | B9 | building | local `worktree-agent-a7eee5222d12f82e2` |
| Several screens, sound device, corner message, black picture, upload freeze | B9 | building | local `fix/screens-sound-focus` |
| Unnatural and untrue wording | B9 | building | local `fix/wording` |
| Layout and contrast | B9 | building | local `fix/looks` |
| List keys and dragging, right-click menus, column widths | B9 | building | local `fix/lists-keys-menus` |
| Failed saves, 清空数据's result, update and rollback | B9 | building | local `fix/data-safety` |
| Strange input thrown at the app | B9 | done, 11 findings, none fixed | `refs/bugs_strange_input.md` |

"Local" branches exist only in this session's container and are lost with it. `refs/unfinished/<name>.patch` is each one
as it stood at 05:20 UTC, against 675c2bb, not all of it built or tested; delete that folder once they are merged. `wording.patch` leaves
out `rust/win/tests/golden/livehime.json` (its expected texts change with the app's).

## 4. Waiting on

1. The user: trying the test copy in a real game (the ten steps in `refs/bugs_compare.md`, section d), once 测试3 exists.
2. The user: the word to release ("Don't release anything until I say so"). Signing needs the release key on the user's PC.

## 5. Next steps

1. Fix the strange-input findings, the two that close the app first: a cut-short webm and an 8-bit WAV from a pipe
   (`rust/sound/src/decode.rs:20`, `wav.rs:43`). Finding 3 (a stranger whose name starts the same is marked) is on purpose
   since v1.0.1: leave it.
2. Merge the fixers' branches by cherry-pick. They overlap in `ui_app.rs`, `ui_wiring.rs`, `main.rs`, `list/page.slint`,
   `guests/page.slint` and `batch.slint`. Fix again from `refs/bugs_*.md` whatever did not make it.
3. Look at every changed picture; show the user the old and new wording, 使用声明 first.
4. Run the whole suite once on the merged code, plus clippy (Linux, and the Windows target with 1.101).
5. Redraw the posters `blacklist_detect/assets/posters/{equation,lyre}.jpg`: they still show the old scenes, and
   `build/theme_posters.py` draws the Python ones.
6. Label 测试3, push, then dispatch `rust-preview` and `rust-input`, `upgrade-check` with the `rust` run's id, and
   `win10-check` with both of theirs. Send the user the link and the ten steps.

## 6. New facts not yet in a doc

- `rust-input` on c58d659 (run 52677286134): 37 passed, 1 failed, "windowed: Windows captures 直播画面" (no red seen in the
  captured window from 13.1 to 13.4 s). It passed on 1e34df8 (run 52646088815). Not looked into: chance or a real break is unknown.
- `rust-input`'s `shipped-v1` job fails because the artifact it downloads has expired, not because of the app.
- The Linux `rust` job failed on `the_hotkey_note_is_muted_and_underlined`: Slint draws no underline with DejaVu.
  675c2bb installs `fonts-noto-cjk` there; 221 app tests passed here with those fonts, GitHub has not run it yet.
- The app's test target is `--bin blacklist-detect`. Its Windows code cannot be compiled on Linux (OpenCV): only CI does.
- No CI test compares name reading with v1.0.1, and 批量导入's 导入 is never pressed on a real Windows (`refs/bugs_compare.md`, c).

## 7. Temporary deviations

- Helpers run at medium effort (the user's ask B5), not CLAUDE.md's "high".
- `LATE_S` in `rust/scenes/src/play.rs` is too low (every PC counts as slow, so scenes play their lighter level) until the
  graphics fix is merged.

Start line for the next session: you are the master. Read CLAUDE.md, docs/dev/PLANNER.md, then
docs/dev/handoff-2026-12-30/HANDOFF.md (top block) and ASKS.md, and continue at next step 1.
