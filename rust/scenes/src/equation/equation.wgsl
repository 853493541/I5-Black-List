// 数学公式, shaded per pixel. This file: what every pass shares (bindings, the board's grain, where nothing may
// be drawn) and the first pass, the lobby with the paper on it. shapes.wgsl: everything chalked on the paper.
// paper.wgsl: the paper, drawn once.

struct Prim {
    kind: vec4<u32>,
    bbox: vec4<f32>,
    s0: vec4<f32>,
    s1: vec4<f32>,
    s2: vec4<f32>,
    c0: vec4<f32>,
    c1: vec4<f32>,
};

struct Globals {
    size: vec4<f32>,  // width, height, unit, how much of the paper
    heart: vec4<f32>, // x, y, how brightly it shines, seconds
    gap: vec4<f32>,   // the button's
    grain: vec4<f32>, // the board's grain in the atlas, this play's shift on it
};

@group(0) @binding(0) var<storage, read> prims: array<Prim>;
@group(0) @binding(1) var<storage, read> points: array<vec2<f32>>;
@group(0) @binding(2) var lobby: texture_2d<f32>;
@group(0) @binding(3) var paper: texture_2d<f32>;
@group(0) @binding(4) var<uniform> g: Globals;
@group(0) @binding(5) var atlas: texture_2d<f32>;

const CHALK = vec3<f32>(0.498, 0.847, 1.0);
const INK = vec3<f32>(0.918, 0.965, 1.0);
const PINK = vec3<f32>(1.0, 0.624, 0.769);
const ROSE = vec3<f32>(0.878, 0.314, 0.498);

@vertex
fn vs_all(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    return vec4(f32(v & 1u) * 4.0 - 1.0, 1.0 - f32(v >> 1u) * 4.0, 0.0, 1.0);
}

@fragment
fn fs_base(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(pos.xy);
    let over = textureLoad(paper, at, 0) * g.size.w;
    return over + textureLoad(lobby, at, 0) * (1.0 - over.a);
}

// The board at a point: x tooth, y slow unevenness, z fibres, w streaks. It repeats every 256.
fn board(p: vec2<f32>) -> vec4<f32> {
    return textureLoad(atlas, vec2<i32>(g.grain.xy) + (vec2<i32>(floor(p)) & vec2(255)), 0);
}

// The same between the grain's own pixels, for grain laid on larger than it is.
fn board_soft(p: vec2<f32>) -> vec4<f32> {
    let q = p - 0.5;
    let f = fract(q);
    let top = mix(board(q), board(q + vec2(1.0, 0.0)), f.x);
    return mix(top, mix(board(q + vec2(0.0, 1.0)), board(q + 1.0), f.x), f.y);
}

fn box_dist(p: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>) -> f32 {
    let q = max(lo - p, p - hi);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
}

// 0 over the twelve names and pictures and over the title, 1 a little way from them.
fn beside(p: vec2<f32>) -> f32 {
    let d = box_dist(p, vec2(0.136, 0.297) * g.size.xy, vec2(0.9365, 0.82) * g.size.xy);
    let title = box_dist(p, vec2(0.395, 0.07) * g.size.xy, vec2(0.668, 0.31) * g.size.xy);
    return smoothstep(0.0, 30.0 * g.size.z, min(d, title));
}

// The same for what only hangs in the air or on the sheet (light, haze, wear): it fades out so far from the names, the
// title and the button that no edge shows where it stops.
fn room(p: vec2<f32>) -> f32 {
    let far = 118.0 * g.size.z;
    let names = box_dist(p, vec2(0.136, 0.297) * g.size.xy, vec2(0.9365, 0.82) * g.size.xy);
    let title = box_dist(p, vec2(0.395, 0.07) * g.size.xy, vec2(0.668, 0.31) * g.size.xy);
    let button = box_dist(p, g.gap.xy, g.gap.xy + g.gap.zw);
    return smoothstep(0.0, far, names) * smoothstep(0.0, far, title) * smoothstep(0.0, far, button);
}

// 0 inside the button's gap.
fn outside_gap(p: vec2<f32>) -> f32 {
    return smoothstep(0.0, 14.0 * g.size.z, box_dist(p, g.gap.xy, g.gap.xy + g.gap.zw));
}

// How much of the heart's light falls here.
fn lit(p: vec2<f32>) -> f32 {
    let d = distance(p, g.heart.xy) / (260.0 * g.size.z);
    return g.heart.z / (1.0 + d * d);
}
