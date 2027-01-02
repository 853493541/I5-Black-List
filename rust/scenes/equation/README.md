# 数学公式 on the graphics chip

A blueprint night on which the heart's equations write themselves in chalk. Code in `../src/equation/`, drawn with
wgpu, every pixel shaded in WGSL. It is the Python scene of v1.0.1 place for place and second for second, better made.

| When | What |
|---|---|
| 0.3-3.5 s | the formulas are written stroke by stroke, dust falling from the nib; the cardioid and the spiral are drawn |
| 0.6-2.45 s | the Fourier circles trace the heart, `t` counting along |
| 2.45-3.3 s | the heart fills from its middle out |
| 3.3 s | it beats once (the music's dip), and a line ripples away from it |
| 3.9 s | the climax: the heart's light is at its fullest, still a calm one |
| 4.5-5.0 s | everything crumbles and sinks away as dust; nothing is left at 5.0 s |

- `play_times.rs`: all timing, and the dice (`roll`) of a play. The seed moves the symbols, dust, small time offsets, the
  chalk's grain and which formula on the left comes first; never the maths. Seed 0 is the arrangement of posters and tests.
- `board.rs`: a 256 px square of grain that repeats (tooth, unevenness, fibres, streaks). All chalk and paper reads it.
- `letters.rs`: the strokes of every letter, figure and sign in the formulas, in the order and direction of a hand.
  A letter without an entry is written along its own shape from left to right.
- `formula.rs`, `plate.rs`, `sketch.rs`, `heart.rs`: the pictures made once into the atlas: letters with their glow and when
  the chalk reaches each pixel; the drawings as "how far from the line, when the nib gets here"; the heart's glass.
- Baselines, bars, axes and graph lines stand on whole pixels, so they stay sharp at every size.
- `paper.wgsl` draws the paper once, `equation.wgsl` lays it over the lobby, `shapes.wgsl` draws the rest.
- `beside` and `off_button` in `equation.wgsl` keep the drawings off the twelve players, the title and the button's own
  face. The sheet itself runs on under and beside the button to the bottom, thinner behind the line of 准备就绪.
- `air.rs`: the symbols, each at its own depth. They keep off the players, the button and the marks beside it, and never
  come over each other or a formula, whatever the seed (a test tries 400).
- `Level::Light`: no light of the heart's on the paper, half the dust and symbols.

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
