# Release plan: 2.0, one release

2027-01-02, asked for by the user ("can we release one version that does both", "the first step is something backup"). Not started:
nothing is signed, merged to `1.x` or `main`, or published before the user says so.

One release, v2.0.0. There is no version in between: v1.0.1's own updater and launcher make the whole move
(`docs/dev/research/rust-switchover.md`), and the backup is part of 2.0 itself.

## What a player's update does, in order

1. The player clicks 更新 in v1.0.1, as always. A damaged or unsigned download is refused.
2. The launcher moves the old program into `update.old` and starts 2.0.
3. Before it writes anything, 2.0 copies the whole data folder to `backups/pre-2.0-<date>` (`rust/data/src/store/pre2.rs`). 清空数据
   and the daily backups' clean-up never touch it. If the copy fails (a full disk), 2.0 opens all the same and tries again next time.
4. Same lists, settings, 嘉宾, 组合 and 记录, in the same files.
5. Only once 2.0 is up and can read names does it delete the old program. If it never gets there, the launcher puts v1.0.1 back.

Proven on the release's app code: upgrade-check 53252487521 (the real v1.0.1 on Windows), win10-check 53253846336, part update.

Older than v1.0.1: those copies are sent to the full download once (`--base v1.0.1`); their data folder is the same, so nothing is lost.

## Steps

1. The user's own look at 2.0 with the sample lobby picture.
2. The release check (CLAUDE.md, Testing): full test run, review of the whole change since v1.0.1, rules, light and dark theme.
3. `build/release.py publish` reads the version from `blacklist_detect/__init__.py` (v1.0.1): let it publish what
   `build/make_rust_release.py` made, and as a pre-release.
4. The user says go. Merge to `1.x`, then `main`. Sign on the user's PC, where the release key is.
5. Publish v2.0.0 as a **pre-release**. The app asks GitHub for the latest release, which a pre-release never is, so nobody is
   offered it.
6. The user and one friend on Windows 10 install the full zip from the release page and use it for a day.
7. The user says go again: mark it as the latest release. From then on every copy of v1.0.1 offers it. The user updates first, with
   更新, then `build/release.py check --each` (GitHub and each mirror).

## If something is wrong after step 7

- Mark v2.0.0 as a pre-release again: v1.0.1 is the latest once more, and nobody else is offered 2.0. Takes a minute.
- Those already on 2.0 get v2.0.1 through 更新, or go back with v1.0.1's full zip; `backups/pre-2.0-<date>` holds their data as it was.
