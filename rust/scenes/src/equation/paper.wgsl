// The paper, drawn once at full strength: navy at the edges, graph lines rubbed out over the names, hairs in it and a
// hint of a fold, a chalk-blue light behind the heart and the polar plot. It lies under the button and runs on round
// it. Over the names it is a plain wash: everything that adds to it is kept beside them.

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

// Graph lines across one axis, every fifth stronger and wider, each on whole pixels so that all are as sharp and as even.
fn rule(x: f32, unit: f32) -> f32 {
    let apart = 22.0 * unit;
    let n = round(x / apart);
    let strong = abs(n % 5.0) < 0.5;
    // A strong line is never thinner than two pixels where a point is one or more.
    let wide = select(0.8 * unit, max(ceil(1.1 * unit), 1.0), strong);
    let solid = max(round(wide), 1.0);
    let middle = floor(n * apart - 0.5 * solid + 0.5) + 0.5 * solid;
    return select(0.0, wide / solid * select(0.085, 0.2, strong), abs(x - middle) < 0.5 * solid);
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
    let free = room(p);
    let fine = board(p);
    let slow = board_soft(p * 0.31 / u + vec2(40.0, 90.0)).y;
    let broad = board_soft(p * 0.11 / u + vec2(170.0, 15.0)).y;
    // The wash, a little uneven as a brush leaves it.
    let pool = 1.0 + free * 0.03 * (broad - 0.5);
    let side = 215.0 * u;
    var c = wash(p.y / (0.34 * size.y), 0.84, 0.5, 0.42) * pool;
    c = over(wash(p.x / side, 0.78, 0.45, 0.4) * pool, c);
    c = over(wash((size.x - p.x) / side, 0.78, 0.45, 0.4) * pool, c);
    c = over(wash((size.y - p.y) / (side * 0.8), 0.78, 0.45, 0.4) * pool, c);
    // The graph lines, rubbed out over the names by an oval, whole again under the button, hardly paler where hands have
    // been.
    let oval = 1.0 - clamp((1.0 - length((p - vec2(0.535, 0.565) * size) / (vec2(0.6, 0.5) * size))) / 0.38, 0.0, 1.0);
    let foot = g.button.y + g.button.w;
    let lines = max(oval, 0.9 * smoothstep(foot - 0.3 * g.button.w, foot + 30.0 * u, p.y));
    let worn = 1.0 - free * (0.08 * smoothstep(0.45, 0.85, slow) + 0.05 * fine.x);
    for (var axis = 0; axis < 2; axis++) {
        c = over(vec4(CHALK, 1.0) * rule(p[axis], u) * lines * worn, c);
    }
    c = over(halo(p, vec2(0.873, 0.17), 300.0), c);
    c = over(halo(p, vec2(0.1, 0.14), 240.0), c);
    // Pulp, tooth and slow clouds in the sheet, felt more than seen, and where it was once folded across its middle: a
    // soft ridge, its shadow under it.
    let much = free * smoothstep(0.05, 0.5, c.a);
    let pulp = fine.z + board_soft(p.yx * 0.43 / u + vec2(97.0, 31.0)).z - 1.0 + 0.9 * (slow - 0.5);
    let fold = (p.y - 0.5 * size.y) / u - 3.0 * (broad - 0.5);
    let ridge = exp(-fold * fold / 1.4) * (0.4 + 0.6 * slow);
    c = over(vec4(0.62, 0.78, 0.92, 1.0) * much * clamp(0.003 + 0.006 * pulp + 0.03 * ridge, 0.0, 1.0), c);
    let dark = 0.02 * (fine.x - 0.5) - 0.012 * pulp + 0.07 * exp(-(fold - 2.4) * (fold - 2.4) / 3.0);
    c = over(vec4(0.0, 0.01, 0.03, 1.0) * much * clamp(dark, 0.0, 1.0), c);
    // Thin behind the words over the button, which on the previews stand where the sheet is strong.
    c *= mix(0.25, 1.0, smoothstep(0.0, 44.0 * u, box_dist(p, g.ready.xy, g.ready.xy + g.ready.zw)));
    // Half a step of noise, so that the slow shades never show as bands.
    let noise = (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
    return vec4(clamp(c.rgb + noise * smoothstep(0.0, 0.1, c.a), vec3(0.0), vec3(c.a)), c.a) * off_button(p);
}
