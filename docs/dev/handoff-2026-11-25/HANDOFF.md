Read CLAUDE.md and docs/dev/PLANNER.md first. This file is state only. The user's asks, with where each stands, are in
ASKS.md beside it: that list is what "done" means; report against it.

# Update 2026-11-25: PAUSED. The Rust rewrite stops at preview 11月 v3.3, waiting on the user's try of it.

Nothing is running. No agent, no workflow, no build. Nothing is released. Pick up at "Next steps" below.

## 1. Snapshot

- `main` 3c8d990 = `1.x` 3c8d990 (v1.0.1, 2026-10-18). Untouched by the Rust work.
- `feature/rust` 0780228 (2026-11-19 14:17 UTC): the Rust app, every fix so far. This handoff commit sits on top of it
  on `claude/nifty-davinci-i4t25l`.
- `feature/rust-preview` a0fa7eb: `feature/rust` + the preview packaging. It built 11月 v3.3.
- `data/lobby-corpus` 5bede0c: the test corpus, 85 whole 1920x1080 frames (80 模仿者狂欢 lobbies + 5 自由假面 negatives)
  from 19 days of one Bilibili streamer, `tests/lobby_corpus/*.jpg` + `index.json`. Real player names: test-only.
- `claude/ocr-engine-test` fa02116: the Python ONNX route (`blacklist_detect/onnx_ocr.py`, opt-in switch
  `BLACKLIST_DETECT_ENGINE=onnxruntime`), `tools/engine_bench.py`, `tools/lobby_corpus.py`, and the Rust plan
  `docs/dev/research/rust-plan-2026-11-18.md`. Not merged anywhere.
- On the user's PC: v1.0.1 (the real app) plus preview 11月 v3.3 in its own folder and data folder
  (`%APPDATA%\BlackListDetect-RustPreview`). The previews never write to v1.0.1's `%APPDATA%\BlackListDetect`.
- Preview v3.3 download (GitHub Actions artifact, private, kept until 2026-12-03):
  https://github.com/853493541/I5-Black-List/actions/runs/44535648604/artifacts/14537522034 (121 MB zip).
- Sessions: master `session_011xQ3VGxgfBBWEgF3DvbJF2` (this one). The Rust coordinator "Rust shrink"
  `session_011xQ3VLP7fzvfPxKrTGKX3R` is ARCHIVED; a new coordinator is needed to resume. Kept, idle: the corpus
  collector `session_011xQ3VGUAvJsXLdim9yBjgy`; "Rust UI: make the 6 differing dialogs match v1.0.1"
  `session_011xQ3VHQXgGaWBh5sdRJh6G` (blocked on the user's own "go", at df45eb9 on `feature/rust-ui-dialog-match`).
- Cloud environment `i5-black-list` (`env_01Ey5aJnk23dgw2UrYP6k3ww`): allows www/api.bilibili.com, the Bilibili video
  CDN hosts, huggingface.co, paddle-model-ecology.bj.bcebos.com.

## 2. Asks

See ASKS.md. 16 asks: 11 done, 3 open, 2 waiting on the user.

## 3. Packages

| Package | Asks it closes | State | Branch / commit |
|---|---|---|---|
| ONNX engine proof (Paddle vs ORT/OpenVINO, same models) | A1, A2 | merged to its branch, proven | claude/ocr-engine-test fa02116 |
| Lobby corpus from Bilibili | A3 | done | data/lobby-corpus 5bede0c |
| Rust rewrite, waves 1-2 (39 packages) | A4 | merged | feature/rust |
| Size work (Vorbis, exe trims, three models kept) | A6 | merged | feature/rust |
| Real-input / check-visible / scenes-real P0 fixes | A9-A13 | merged, CI green | feature/rust 0780228 |
| Preview builds v1, v2, v3.0-v3.3 | A7, A8 | v3.3 built | feature/rust-preview a0fa7eb |
| 6 dialogs to match v1.0.1 | A15 | blocked on the user's "go" | feature/rust-ui-dialog-match df45eb9 |

## 4. Waiting on

1. The user: try preview v3.3 on the real PC and say what still fails (stuck marks, clicks, scene, 125 %, hybrid GPU).
   If something fails, the log: 设置 > 帮助 > 导出 writes `模仿者小工具_日志_<time>.txt` on the Desktop.
2. The user: "go" in session `session_011xQ3VHQXgGaWBh5sdRJh6G` for the dialog round (or a new session takes it).
3. The user, later: the release (one big Rust release, no in-between ONNX-Python release, the user's call 2026-11-18).

## 5. Next steps

1. Get the user's verdict on v3.3. Any failure: read the user's exported log first (the log has every check step,
   the stage path, the adapter, the DPI awareness line), reproduce on the Windows runner, fix with a CI check that
   would have caught it, build the next preview as v3.4 (never reuse a version name).
2. Start a new coordinator session on `feature/rust` (the old one is archived). It owns the rest of the list below.
3. Open work, in order: the 6 dialogs that differ from v1.0.1 (我的场景, 场景管理, 添加/编辑嘉宾, 添加组合, 直播模式说明);
   the 21 v1.0.1 screens with no Rust screenshot (cards, notices, 设置 帮助/关于); 撤销 after a 嘉宾 delete; 场景管理's
   配乐 wiring; the 添加组合 one-guest tip (sent but not shown); the reduced ONNX Runtime (source not downloadable
   from the cloud, parked).
4. Before any release: the switch-over from v1.0.1 on a clean Windows 10 (only proven on the runner with the real
   launcher), real-PC 125 % and hybrid-GPU checks, the dark theme, the multi-agent release check (CLAUDE.md Testing).
5. Merge the 1.x player fixes made since 2026-11-18 into `feature/rust` (none so far: 1.x is still 3c8d990).

## 6. New facts not yet in a doc

- Accuracy: PP-OCRv6_medium_rec + PP-OCRv5_mobile_det/rec on ONNX Runtime read 924/924 names identical to Paddle on
  the 85-frame corpus (confidence within 2e-5). The Rust OCR reads 936/936 names and 2308/2308 lines identical.
  Windows runner, v1.0.1 vs Rust v3: 77/77 shared lobbies, 921/921 seats, 85/85 frames mark the same seats.
  Source: claude/ocr-engine-test reports, runs 44406627064 and 44439672583.
- Size: v1.0.1 zip 324 MB, about 770 MB unpacked. Rust v3.x zip about 121 MB (exe 54 MiB, onnxruntime.dll 22 MB,
  models about 95 MB, sounds 0.6 MB as Vorbis). Memory at rest 514 MB -> about 50 MB. Start 0.62 s -> 0.06 s.
- CPU per check (run 44442897253, 5 rounds, windows-2022): v1 2.01 s, v2 2.85 s, v3 2.02 s. Dropping the v5 rec
  model (v2) cost +42-65 % CPU: three models stay.
- Dead ends, do not repeat: FP16 model storage (names change); tract pure-Rust engine (4.2x slower); Paddle Lite
  (phone-only, no Windows, no v6); OpenVINO cannot read the PIR inference.json models; opt-level 3 (no gain over z);
  two models (CPU cost above).
- Root causes found on the user's real PC (from the user's app.log, 2026-11-18): models looked up in the current
  directory, not next to the exe (startup.rs, fixed); hotkey registered without a window, dropped by winit (fixed);
  check failures hidden in 完整模式 (fixed); 导出's `explorer /select,` passed as one argument (fixed); scenes drawn on
  the RTX 3050, which has no monitor on the hybrid laptop (display adapter first now, fixed); the screen glance
  stopped every scene (fixed); a second launch opened a second full copy, whose marks stuck (single-instance fixed);
  every dialog a framed native window (frameless now); console window (GUI subsystem now).
- Lesson: "confirmed" on the runner meant OCR parity, not that a player could use the app. Every preview now needs
  the real-input CI (`rust-input.yml`, `rust-scenes-real.yml`, the check-visible job): real SendInput clicks, the
  hotkey with another window in front, the packaged exe from a nested Chinese/space folder with another cwd.
- The user's PC (her laptop): Windows 10 Home China 22H2 build 19045, i5-11400H, RTX 3050 Laptop + Intel UHD,
  1920x1080 at 125 % (docs/dev/research/test-pc-like-hers-2026-10-18.md:34). GitHub has no Windows 10 runner;
  windows-2022 is the closest.
- Agent spend on the rewrite: about $127 for the coordinator, $210 for the last five fixers/builders, plus waves.

## 7. Temporary deviations

- Agents of the Rust work ran on Opus at effort medium (the user's rule of 2026-11-18: "Opus Medium is our maximum,
  for now"), not high as CLAUDE.md says. Up to 30 cloud sessions at once were allowed by the user for the rewrite.
- The user asked that their own PC is not driven by agents (they are away); Windows checks run on GitHub runners.
- Preview names: "模仿者小工具 Rust 预览 11月 vX.Y", a new number for every build.

Start line for the next session: you are the master. Read CLAUDE.md, docs/dev/PLANNER.md, then
docs/dev/handoff-2026-11-25/HANDOFF.md (top block) and ASKS.md, and continue at next step 1.
