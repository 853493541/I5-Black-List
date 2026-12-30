
// The paper, drawn once at full strength: navy at the edges, unevenly washed and a little worn, graph lines
// rubbed out over the names, hairs in it, a chalk-blue light behind the heart and the polar plot. Over the names
// it is never stronger than a plain wash: everything that adds to it is kept beside them.

const DEEP = vec3<f32>(0.024, 0.078, 0.165);
const NAVY = vec3<f32>(0.059, 0.141, 0.251);

// Three stops, mixed premultiplied: `a` at 0, `b` at `at`, nothing at 1.
fn wash(k: f32, a: f32, at: f32, b: f32) -> vec4<f32> {
    let first = vec4(DEEP, 1.0) * a;
    let second = vec4(NAVY, 1.0) * b;
    let t = clamp(k, 0.0, 1.0);
    return select(second * (1.0 - (t - at) / (1.0 - at)), mix(first, second, t / at), t < at);
}

fn over(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> {
    return top + under * (1.0 - top.a);
}

// Graph lines `step` apart across one axis: every fifth stronger.
fn rule(x: f32, unit: f32) -> f32 {
    let step = 22.0 * unit;
    let n = round(x / step);
    let strong = abs(n % 5.0) < 0.5;
    let half = select(0.4, 0.55, strong) * unit;
    let d = abs(x - n * step);
    let cover = select(clamp(half + 0.5 - d, 0.0, 1.0), clamp(1.0 - d, 0.0, 1.0) * half * 2.0, half < 0.5);
    return cover * select(0.085, 0.2, strong);
}

fn halo(p: vec2<f32>, at: vec2<f32>, r: f32) -> vec4<f32> {
    let d = distance(p, at * g.size.xy) / (r * g.size.z);
    let a = select(0.112 * clamp((1.0 - d) / 0.65, 0.0, 1.0), mix(0.32, 0.112, d / 0.35), d < 0.35);
    return vec4(0.176, 0.435, 0.659, 1.0) * a;
}

@fragment
fn fs_paper(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy;
    let size = g.size.xy;
    let u = g.size.z;
    let free = beside(p);
    let fine = board(p);
    let slow = board_soft(p * 0.31 / u + vec2(40.0, 90.0)).y;
    let broad = board_soft(p * 0.11 / u + vec2(170.0, 15.0)).y;
    // The wash: pooled darker in places, thin in others. Over the names only the whole sheet thins, evenly.
    let pool = 1.0 + free * (0.16 * broad - 0.06 - 0.3 * slow * broad);
    let thin = 1.0 - (1.0 - free) * 0.3 * slow * broad;
    let side = 215.0 * u;
    var c = wash(p.y / (0.34 * size.y), 0.84, 0.5, 0.42) * pool;
    c = over(wash(p.x / side, 0.78, 0.45, 0.4) * pool, c);
    c = over(wash((size.x - p.x) / side, 0.78, 0.45, 0.4) * pool, c);
    c = over(wash((size.y - p.y) / (side * 0.8), 0.78, 0.45, 0.4) * pool, c);
    // The graph lines, rubbed out over the names by an oval, worn where hands have been.
    let oval = 1.0 - clamp((1.0 - length((p - vec2(0.535, 0.565) * size) / (vec2(0.6, 0.5) * size))) / 0.38, 0.0, 1.0);
    let worn = smoothstep(0.2, 0.62, slow) * (0.72 + 0.28 * fine.w);
    for (var axis = 0; axis < 2; axis++) {
        c = over(vec4(CHALK, 1.0) * rule(p[axis], u) * oval * mix(1.0, 1.35 * worn, free), c);
    }
    c = over(halo(p, vec2(0.873, 0.17), 300.0) * (1.0 - 0.3 * slow * free), c);
    c = over(halo(p, vec2(0.1, 0.14), 240.0) * (1.0 - 0.3 * slow * free), c);
    // Hairs and tooth in the sheet, a fold across its middle, chalk ground into the worn places.
    let much = free * smoothstep(0.05, 0.5, c.a);
    let hair = fine.z * 0.05 + board(p.yx + vec2(97.0, 31.0)).z * 0.03;
    let fold = p.y - 0.5 * size.y - 3.0 * u * (broad - 0.5);
    let ridge = exp(-fold * fold / (1.6 * u * u)) * (0.4 + 0.6 * slow);
    let ground = smoothstep(0.62, 0.95, slow) * (0.03 + 0.05 * fine.x);
    c = over(vec4(0.62, 0.78, 0.92, 1.0) * much * clamp(hair + 0.07 * ridge + ground, 0.0, 1.0), c);
    let dark = 0.16 * (fine.x - 0.5) + 0.16 * exp(-(fold - 2.6 * u) * (fold - 2.6 * u) / (3.0 * u * u));
    c = over(vec4(0.0, 0.01, 0.03, 1.0) * much * clamp(dark, 0.0, 1.0), c);
    // The hole over the button: 12 rounded boxes, each taking 62/255 of what is left, and nothing in its middle.
    for (var s = 0; s < 12; s++) {
        let grow = 40.0 * (1.0 - f32(s) / 11.0);
        let r = 14.0 + grow;
        let d = box_dist(p, g.gap.xy - grow + r, g.gap.xy + g.gap.zw + grow - r) - r;
        c *= 1.0 - 62.0 / 255.0 * clamp(0.5 - d, 0.0, 1.0);
    }
    return c * thin * outside_gap(p);
}
