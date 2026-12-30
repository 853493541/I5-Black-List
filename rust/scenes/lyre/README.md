# 竖琴清风

A jade wind blows round the frame from a lyre at the top left, carrying feathers, maple leaves and seeds; three wind
birds sit in it. It began as a port of `blacklist_detect/love_scenes/lyre.py` and is a scene of its own since (its marks
still are the port). Code: `../src/lyre/`.

- `score.rs`: the tune. The strings sound on `lyre.wav`'s onsets, small strums at 0.90, 2.24 and 3.12 s, and everything
  builds to 4.02 s: the strings flash, a gust runs round the whole frame, leaves and feathers lift, the birds hop. The
  scene leaves from 4.4 s.
- `air.wgsl`: the green air and the lit current, worked out for every pixel of every frame along the way round the frame,
  from a small tile of noise that repeats (`flow.rs`). Nothing of it is a picture.
- `lyre.wgsl`: everything else is a picture (`art.rs`, made once by `sprites.rs`, `lyre_art.rs`, `wind.rs`, `birds.rs`)
  with the way its surface faces beside it (`lit.rs`), so one light from the upper left falls on it however it turns, and
  the strings light what is near. Lines draw themselves in; birds' faces turn and wings bend in the shader.
- `drift.rs`: a place for each leaf, feather and seed, carried along the edge it is near. `acts.rs`: the birds.
- `paint.rs` lists a frame, `gpu.rs` draws it.

`play.seed` moves the small things along the edges, turns them other ways, picks which bird hops and looks when, and
where in the noise the wind is; 0 is the arrangement the pictures show. `play.level` Light leaves out the mist, the air's
second layer and bends, the points of light, the glow round the strings and half of the far and near things.

Pictures (1920x1080 over the sample lobby, made-up names): `still_t2.7.jpg` and `still_t4.05.jpg`. Remake them from
rust/ with `cargo run --release -p scenes --bin lyre_frames` (it writes PNGs, and prints frame times).

`tests.rs` holds: names, title and button clear at three sizes, both levels and nine seeds; each seed its own play and
always the same; brightest at the climax; nothing pops or leaps; nothing left at 5.0 s; Light draws less.

## Marks and the overlay

lyre.py brings its own marks instead of an entry in ui_overlay.LOOKS. All ported: `LOOK` (the colors the
overlay reads: glow, rim, band, card, edge, ink, flowers, disc, heart, deep, deep_glow), `MARKS_ANIMATED`,
`CARD_TOP`, and in `../src/lyre/marks.rs` the pictures `card_art` (deep-jade glass, mint edge), `ring_art`
(the wind ribbon round the button) with `ring_shimmer` (its opacity and the soft dots running round it at
t), `badge_art` (the lyre on a jade disc) and `lead` (feather / maple before each name, three pixels a
point). Against Python's own pictures (`py_marks.py` writes `mark_*.png`; `tests.rs` holds a 42 dB floor),
PSNR over premultiplied RGBA: card 43.7, ring 48.9, badge 48.4, lead feather 51.7, lead maple 50.5 dB.

How the overlay should hand the seats over: per frame, in screen points, the button's cover rect (ring),
the badge box, and each seat's name rect (card behind it, lead icon of the name height before it, index
0, 1, ... for feather / maple in turn), with the scene's time t; the scene answers with items in the
same `paint::Item` form (pictures with transforms, soft dots), drawn after the scene's own frame.
`../src/lyre/sheen.rs` is the light that passes over the ribbon, the glass card's bevel and the badge's jade and
gold: from the tune's strong notes (0.90, 2.24 and 4.02 s, 1.3 s each), then every 6 s from 10.02 s on. It is made as
数学公式's is (`../equation/README.md`, Marks); the still pictures are as before.

Pictures are keyed on (rect size, sharpness), made once, as lyre.py's `_mark` keeps them.
