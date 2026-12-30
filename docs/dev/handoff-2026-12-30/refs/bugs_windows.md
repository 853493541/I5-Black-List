**Verdict: NOT READY.** Findings 1, 2 and 3 should be fixed before 2.0. I read code only: nothing Windows-only was run, and no tests were run. "CONFIRMED" means every step is visible in our code or in the exact dependency version in `Cargo.lock`. "PLAUSIBLE" means one step rests on Windows behaviour I could not test here. The repo was not changed.

Paths are under `rust`.

**1. HIGH, CONFIRMED: a lost graphics device closes the whole app**
- **Where:** `app/src/wiring/scenes.rs:117` (`open_gpu` keeps `self.gpu` for the session), `app/src/wiring/preview_play.rs:76` (same), `stage/src/paint.rs:51` and `:394`.
- **Situation:** a scene or preview has played once. Then the driver updates or resets, or the chip is removed or switched. A later scene plays, or one is playing at that moment.
- **What happens:**
  - Nothing in the repo sets `on_uncaptured_error`, an error scope or a device-lost callback.
  - In wgpu 25.0.2, `handle_error_inner` turns every error except out-of-memory, device loss included, into `Error::Validation`. The default handler then panics. `get_mapped_range` and `poll` panic too.
  - The panic is on the window's 50 ms timer, which has no `catch_unwind`. winit 0.30.13 catches it, then `event_loop.rs:425` calls `resume_unwind`, so it leaves `main` and the process ends.
  - The existing fallbacks (Layered, WARP) only handle a returned `Err`, so they are never reached.
- **Should:** drop the GPU, reopen it, and skip that one scene at worst.
- **Smallest fix:** in `Gpu::new`, set a non-panicking `on_uncaptured_error` and a device-lost callback that set a `lost` flag. In `open_gpu` and `ScenePreview::start`, when the flag is set, drop `gpu`, `ahead`, `warming` and `off`, then reopen. `Offscreen::read` must return an error instead of calling `get_mapped_range` after a failed map. Wrapping the scene tick in `uncaught::catching` is a useful second net.

**2. HIGH, CONFIRMED (arithmetic): with one screen above another, 自动检查 never fires and the marks vanish at once**
- **Where:** `win/src/frame.rs:4`, `win/src/capture.rs` (`capture_top_band`), `app/src/wiring/flow.rs:405`.
- **Situation:** the glance copies the top 40 % of the whole virtual desktop, not of the game's screen. The title 推演成功 sits at 7.4 to 18.7 % of the game's height. My calculation for a full-screen 1080p game:

| Layout | Band covers rows | Title at rows | Seen? |
|---|---|---|---|
| Lower of two 1080p screens | 0-864 | 1160-1282 | no |
| 1080p laptop screen under a 1440p | 0-1008 | 1520-1642 | no |
| 1080p bottom-aligned beside a 4K | 0-864 | 1160-1282 | no |
| 1080p bottom-aligned beside a portrait 1080x1920 | 0-768 | 920-1042 | no |
| 1080p bottom-aligned beside a 1440p | 0-576 | 440-562 | yes |

- **What happens:** 自动检查 does nothing, with no message. After a hotkey check, the next glance (400 ms timer, or once the scene ends) says "no longer seen" and takes the marks down.
- **Inherited:** v1.0.1 has the same constant (`../blacklist_detect/capture.py:36`), so this is not a regression.
- **Smallest fix:** copy the top 40 % of each monitor and glance at each. While marks are up, use only the monitor holding `last_game`.

**3. HIGH, CONFIRMED (regression from v1.0.1's `winsound`): sound stays silent after the same headset is unplugged and plugged back in**
- **Where:** `sound/src/device.rs:17` and `:62`.
- **Situation:** a sound has played. A USB or Bluetooth headset then disconnects and reconnects, or the audio service restarts, with no app sound in between.
- **What happens:** cpal 0.15.3's output thread ends on the first WASAPI error. rodio 0.20.1 only prints it, to a console the release build does not have. `reopen` compares names only, the name is the same, and every later sound goes into the dead stream until the default device changes or the app restarts.
- **Smallest fix:** open a new stream for each sound, which also fixes finding 4. Or build the stream with our own error callback that sets a `dead` flag, and have `reopen` check it.

**4. MEDIUM, PLAUSIBLE: after the first sound, the PC may never go to sleep by itself**
- **Where:** `sound/src/device.rs`, the `open` variable in the sound thread.
- **Situation:** any one sound has played, and the app then sits in the tray.
- **What happens:** the stream is never closed or paused, and rodio keeps writing silence (`unwrap_or(0)`) on a time-critical thread. Windows normally counts a running stream as "An audio stream is currently in use", which blocks idle sleep. It also uses a little CPU all session.
- **Check on Windows:** `powercfg /requests` a minute after a sound.
- **Smallest fix:** drop the stream when the sink is empty (`recv_timeout` plus `sink.empty()`).

**5. MEDIUM, PLAUSIBLE: the corner message can take the focus from the game**
- **Where:** `app/src/corner_port.rs:144` (`window.show()`, then `float()`).
- **Situation:** 基础模式 with the hotkey (检查中 and the result), or 没有找到大厅 in either mode.
- **What happens:**
  - Slint creates the window with winit's default `active = true`, so winit shows it with `SW_SHOW`, which activates it. `WS_EX_NOACTIVATE` is added only afterwards.
  - It repeats every time. winit rewrites the extended style on each hide and show, which strips `NOACTIVATE` and `TOOLWINDOW`.
  - A process that just received `WM_HOTKEY` is normally allowed to take the foreground, so Windows would likely not block it. An exclusive full-screen game would minimise.
- **Smallest fix:** create this window with `with_active(false)`, and keep it from activating on later shows. For example, show it once and then hide and show with `SW_HIDE` / `SW_SHOWNOACTIVATE` through `win::float`, or answer `WM_MOUSEACTIVATE` and set the style before each show.
- **Check on Windows:** log `GetForegroundWindow` before and after a hotkey press in 基础模式.

**6. MEDIUM, CONFIRMED but a rare trigger: the WARP fallback itself panics for 10 of the 11 scenes**
- **Where:** `app/src/wiring/scenes.rs:252-253`, `scenes/src/render/mod.rs:60`.
- **Situation:** the first frame on the hardware chip returns an error, such as a surface timeout or loss.
- **What happens:** `self.gpu` is replaced by the software device, but the same `scene` object is reused, and it was made on the old device (`make_own_on`). `deliver(Out::Copy)` then copies between two devices, which wgpu rejects as a validation error, so it panics as in finding 1. Only `stars` survives.
- **Smallest fix:** after switching to WARP, rebuild the scene with `make_on(key, &inner, new_gpu)`. Also clear `ahead`, whose scenes belong to the old device.

**7. LOW-MEDIUM, CONFIRMED (logic): the marks stop following the game after a resize or a quick drag**
- **Where:** `app/src/wiring/marks.rs:69` and `:194-196`.
- **Situation (a):** the emulator window is resized while marks are up. `moved_by` returns None for any size change, and `tracked` is never refreshed.
- **Situation (b):** the window is dragged so far within 400 ms that the old button point is no longer over it. For example, upwards by more than about 26 % of its height.
- **What happens:** marks and glow stay at the old place until the lobby ends or is checked again.
- **Smallest fix:** remember the game's `HWND` and ask for its rectangle directly. On a size change, hide the marks or check again.

**8. LOW, PLAUSIBLE: a black capture is reported as "no lobby"**
- **Where:** `app/src/wiring/flow.rs:477` and `:549`.
- **Situation:** the game is in exclusive full screen or a protected window, so GDI `BitBlt` returns black.
- **What happens:** the player is told only 没有找到大厅, and in 自动检查 nothing at all. `exclusive_fullscreen()` is asked only after a check has succeeded.
- **Smallest fix:** when no lobby is found and the frame is all one colour or `exclusive_fullscreen()` is true, tell the player to use 窗口 or 无边框 mode.

**Suspected, then cleared**
- **Memory safety:** DIB sizes and row strides, WGC row pitch, GDI and handle release, and the tray state's single free all hold.
- **Windows behaviour:** the icon returns after an Explorer restart, the hotkey window works under winit, and `SetIsBorderRequired` is safely ignored on Windows 10.
- **Position and clicks:** negative coordinates and mixed scales are handled for marks, cards and scenes. The marks and scene windows are click-through and never activate.
- **Models:** a missing or damaged model or onnxruntime DLL is caught and shown as 识别还没准备好.
- **Threads and memory:** a panic in the check thread is caught. I found no unbounded cache; `Flow.log` grows by a few short lines per check, which does not matter.

**Read**
- In full, or nearly: `win` capture, frame, settle, global_hotkey, float, process, clipboard, wgc/capture, wgc/mod, livehime/desktop and tray/shell; `overlay/src/window.rs`; `stage` window, paint, seen, scene and scene_own; `sound` device, player, decode and wav; `pipeline` win32 and models.
- In `app/src/wiring`: worker, scenes, marks, area, scene_feed, flow, runner and preview_play.
- In part: `win` instance and machine, `sound/src/music.rs`, `wiring/engine.rs`, `stream_marks.rs`, `stream/mirror.rs`, `corner_port.rs`, `main.rs`, and the matching parts of wgpu, cpal, rodio, winit and slint.

**Not reached**
- `ocr/src`, most of `lobby/src`, and `pipeline` check, pixel and spot.
- `win` wgc/diagnose, placement, autostart, theme, file_dialog and the rest of livehime.
- The rest of `overlay` (layout, cards, paint), and `sound` import, level and trim, so 8 / 24 / 32-bit and 5.1 import is not verified.
- The second half of `stream_marks.rs`, and `wiring` startup, envtest and scene_music.
- HDR and 10-bit colours after `BitBlt`, and glance reading on very wide desktops (the band is scaled to 960 px): both need a real PC and the models, which are not on this machine.
