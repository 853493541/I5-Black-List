**Verdict: NOT READY.** Finding 1 should be fixed first. The signature, version, path and store-compatibility checks held up. The weak spots are failed saves, a failed 清空数据, and the rollback around a restart.

I ran a throwaway probe against the real `data` crate (`probe`). The repo is unchanged. "CONFIRMED (probe)" means I ran it. "CONFIRMED (code)" means read end to end but not run on Windows.

## Findings, most severe first

**1. HIGH, CONFIRMED (probe + code): a failed save of 黑名单 / 嘉宾 is never shown or logged.**
- **Where:**
  - `rust/app/src/ui_app.rs:1259, 1272, 1276, 1301, 494, 1152, 1218`: errors go only to `eprintln!`. Release builds have no console (`main.rs:9`), so they vanish.
  - `ui_app.rs` `pump`: `self.list.handle(..).unwrap_or_default()`.
  - `ui_app.rs` `apply`: `.ok()?` on list, guest, player-name and settings actions.
  - `adopt_hotkey`: `let _ = save_settings()`.
- **When:** `blacklist.json` or its `.tmp` cannot be written (antivirus or OneDrive holds it, disk full, read-only).
- **What happens:** the name appears in the list because memory changed, but disk did not. If no later save succeeds before exit, the change is gone at the next start. Probe with the write blocked: `add` returned Err, memory held 3 names, disk held 2.
- **Regression:** in 1.0.1 the OSError is not caught at these UI calls, so it should reach its uncaught-error hook, which logs it.
- **Fix:** one helper for every store `Err` that writes to app.log and shows a "没存上" toast. Retry the rename in `files::atomic_write` (`rust/data/src/store/files.rs`) a few times over about 1 s, and save unsaved lists again at exit.

**2. HIGH, CONFIRMED (probe + code): 清空数据 that fails looks done, then the old names come back.**
- **Where:** `ui_app.rs` `apply`, `crate::settings::apply(..).ok()?`; `ui_wiring.rs:48`; `store/ops.rs` `reset`.
- **What happens:** on Err, `.ok()?` returns None, the same value as "pass to the runner". The runner logs "清空数据: data reset." and turns 开机启动 off. `reset` stops at the first failed file, so 嘉宾, 记录 and settings also stay on disk, while the custom sounds are already deleted. Probe: `reset` Err, 0 names in memory, 2 still on disk at the next open. The old 撤销 is also not dropped.
- **Same result without an error:** a file held at start-up is in `unread`, so `save_list` returns `Ok` without writing (`store/mod.rs:135`). `reset` then reports success and clears `load_warning`.
- **Fix:** handle Err separately (say it failed, do not run the runner side). Attempt all four files and return the first error. Clear `unread` for a reset. Delete sounds last.

**3. MEDIUM, CONFIRMED (code), needs a Windows run: opening the app twice right after an update can roll back a good update.**
- **Where:** `build/launcher/Launcher.cs`, `Updates.Run`, the `File.Exists(pending)` branch. Unlike the staged branch, it has no `RunningHere(root)` check.
- **When:** `update.check` stays until 3 s after the window shows (`CONFIRM_UPDATE_MS`). The first 2.0 start also copies the whole data folder before any window. A player who sees nothing and clicks the icon again hits this.
- **What happens:** the second launcher runs `Restore` under the running 2.0 and says "新版本启动失败，已恢复到之前的版本". If the DLLs are already loaded, deleting them should fail and leave a partial restore. The running 2.0 then confirms and deletes `update.old`.
- **Fix:** if `RunningHere(root)`, return null in that branch. `make_rust_release.py` leaves the launcher out of the update zip, so a fixed one must be added there. 1.0.1's updater accepts launcher names.

**4. MEDIUM, CONFIRMED (probe): the rollback copy is deleted even when `update.check` could not be.**
- **Where:** `rust/data/src/update/stage.rs`, `confirm_started`: `let _ = remove_file(PENDING); let _ = remove_dir_all(BACKUP);`.
- **What happens:** probe returned `confirm=true`, pending left, backup gone. The next launch then falsely says the new version failed. If the backup was only partly deleted, those old files are laid over the new install.
- **Regression:** 1.0.1's `unlink` raises first, so its backup survives.
- **Fix:** delete BACKUP only if removing PENDING succeeded.

**5. MEDIUM, CONFIRMED (code): 正在重启… can stay forever over the app.**
- **Where:** `ui_wiring.rs` `restart_after`. If `restart_into_update` returns false (launcher missing or blocked by antivirus), nothing happens.
- **What happens:** in `State::Restarting` the dialog has no button, and ×, Esc and outside clicks do nothing (`notices/update.rs`). The UPDATE_STUCK case also leaves it there, with only a toast.
- **Fix:** on failure call `dialog.failed(...)`, which brings back 重试 / 跳过, and log it.

**6. MEDIUM-LOW, CONFIRMED (code): moving a 嘉宾 to 黑名单 can lose the name.**
- **Where:** `ui_app.rs:1257-1273`. `remove_like` is saved first, then `add`.
- **What happens:** if the second save fails, the name is on neither list on disk, and no 撤销 is offered.
- **Fix:** add first, then remove.

**7. LOW-MEDIUM, PLAUSIBLE: a power cut after staging can install damaged files.**
- **Where:** `stage.rs` `unpack` never calls `sync_all`, though `atomic_write` does for exactly this reason. Staged files are not hashed again.
- **What happens:** a damaged exe gets rolled back. A damaged model or DLL still lets the window open, so the update is confirmed and the old runtime is swept.
- **Fix:** `sync_all` each file and `.version` before the rename.

**8. LOW-MEDIUM, PLAUSIBLE: an update counts as good even if recognition cannot start.**
- **Where:** `main.rs`, the block calling `confirm_update` / `after_good_start`. It depends only on the 3 s timer.
- **What happens:** with missing models or a quarantined `onnxruntime.dll`, `update.old` and the whole Python runtime are still deleted, so there is no local way back.
- **Fix:** confirm, or at least sweep, only once the recognition worker has warmed up.

**9. LOW, CONFIRMED (code): a failed unpack leaves the zip and gives the wrong reason.**
- **Where:** `wiring/updates.rs` `install`: the `?` after `stage` skips `remove_file(&zip)`.
- **What happens:** up to 100 MB stays in `updates/`, and nothing I read clears zips of older versions. A full disk while unpacking shows as "更新包坏了，再试一次".
- **Fix:** always remove the zip, and return `UpdateError::Io` for write errors.

**10. LOW, PLAUSIBLE: two quick first starts can spoil each other's pre-2.0 copy.**
- **Where:** `wiring/startup.rs:181` runs `pre2::keep` before the one-copy check, and `keep` deletes any existing `.part` folder.
- **What happens:** both copies can fail. The later retry then copies files 2.0 has already changed.
- **Fix:** run it after the single-instance claim, before the store opens.

**11. LOW, CONFIRMED (code): a cut-off daily backup blocks that day's backup.**
- **Where:** `files.rs` `daily_backup` writes straight to the target and later skips it because it exists. 1.0.1 does the same.
- **Fix:** write to a temporary name, then rename.

**12. LOW, CONFIRMED (code): 清空数据 leaves `*.unreadable-*.json` in the data folder, and these hold names.**
- CLAUDE.md exempts only `backups/`, and the row says it deletes 黑名单、嘉宾、记录. I found no cleanup of them in 1.0.1's `reset` as far as I read.
- **Fix:** delete them in `reset`.

**13. LOW, PLAUSIBLE: one out-of-date proxy can hide updates.**
- **Where:** `update/fetch.rs` `fetch_release`. The proxy that worked last is tried first, and its answer is final. If it caches an old `version.json`, the app keeps saying it is up to date. 1.0.1 behaves the same.
- **Fix:** when an answer is not newer, ask one more address.

## Tried and could not break (by reading)
- **Update acceptance:** Ed25519 signature on the manifest; size and SHA-256 on the zip; downgrades refused; redirects and proxies trusted with nothing; `..`, absolute, drive and stream paths refused; cut downloads rejected.
- **1.0.1 and 2.0 reading each other's files:** same field names and limits, BOM and CRLF fine, numbers accepted as names. UTF-16, empty or half JSON is set aside, not overwritten. Going back to 1.0.1 drops only the two new settings (游戏词, 直播画面).
- **Bounds:** 记录 stops at 40, daily backups at 7 per list, the pre-2.0 copy is made once. The clean-up only touches `runtime\` and `blacklist_detect\`.
- **Private names:** the export summary holds only counts. A grep of the app's log calls found none that write a player name.

## Read
- `rust/data/src`: `store/`, `update/`, `logs/`, `diag/summary.rs`, most of `export.rs`.
- `rust/app/src`: `update_port.rs`, `notices/update.rs`, `wiring/{startup,updates,export}.rs`, and the relevant parts of `runner.rs`, `life.rs`, `main.rs`, `ui_wiring.rs`, `ui_app.rs`.
- `build/launcher/Launcher.cs`, `build/make_rust_release.py`, and Python `storage.py` / `updater.py` for comparison.

## Not covered
- Anything run on real Windows: held files, the launcher, OneDrive, paths over 260 characters. Findings 3 and 5 need that.
- `rust/data/src/import/`, `rust/win` (single instance, settle, autostart), `build/install_local.py`, and how `main.rs` reports a data folder that cannot be created.
- Whether a crash message could carry a name into `crash.log`.
- Timing with 10,000 names. I ran no existing tests.
