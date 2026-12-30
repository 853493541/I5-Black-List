# 数学公式 on the graphics chip

A blueprint night on which the heart's equations write themselves in chalk. Code in `../src/equation/`, drawn with
wgpu, every pixel shaded in WGSL. It began as a copy of the Python scene and is now its own.

| When | What |
|---|---|
| 0.3-3.0 s | the formulas, the gold cardioid and spiral are written, dust falling from the nib; Fourier circles trace the heart |
| 3.4 s | the heart's line closes (the music's dip) |
| 3.9 s | the climax: the heart is full, like lit glass, and lights the chalk and paper round it |
| 4.1-5.0 s | everything crumbles to dust; nothing is left at 5.0 s |

- `play_times.rs`: all timing, and the dice (`roll`) of a play. The seed moves the symbols, dust, small time offsets, the
  chalk's grain and which formula on the left comes first; never the maths. Seed 0 is the arrangement of posters and tests.
- `board.rs`: a 256 px square of grain that repeats (tooth, unevenness, fibres, streaks). All chalk and paper reads it.
- `formula.rs`, `plate.rs`, `sketch.rs`, `heart.rs`: the pictures made once into the atlas: letters with their glow and smear; the
  drawings as "how far from the line, when the nib gets here"; the heart's glass as slope, height and distance out.
- `paper.wgsl` draws the paper once, `equation.wgsl` lays it over the lobby, `shapes.wgsl` draws the rest.
- `beside` and `outside_gap` in `equation.wgsl` keep the drawings off the twelve players, the title and the button; `room`
  fades light, haze, wear and dust out long before them, so no edge shows.
- `Level::Light`: no haze, no light on the paper, half the dust and symbols.

Letters: Cambria Math and KaiTi on Windows, FreeSerif and WenQuanYi Zen Hei here (`text.rs`, placed as Qt places them).

Frames and times, from rust/ (over the sample lobby `spike/lobby_1920.png`):

    cargo run --release -p scenes --bin equation_frames    # still_t*.png, seed7_t*.png, light_t*.png here

On llvmpipe (no graphics chip, a shared 4-core machine) a frame takes about a third of the time it did before the rework.

## Marks

`hook.rs` draws the ring, badge, card and leads for the overlay; the still parts are made once per size and
sharpness. `sheen.rs` is the light that passes over them: from the climax (3.9 s, 1.7 s long), then every 6 s from
9.9 s on (2.2 s long, a little weaker). Each picture's lit pixels are listed once, with how far along the light's way they are
and how much they catch (the dial's dome, the chalk's brightness, the paper's grain), so a redraw touches only the
pixels under the light; between passes nothing is added. Under the names it is held to 3 % of their contrast.
`sheen_checks.rs` holds both this scene's light and 竖琴清风's to that, to the times, to today's area and to no
jumps; `cost_of_a_redraw` and `shots` in it are ignored tests, for the numbers and the pictures (BLACKLIST_SHOTS).
