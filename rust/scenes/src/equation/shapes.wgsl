
// Every shape, one instanced quad each, blended premultiplied over what is below.

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) kind: u32,
    @location(1) @interpolate(flat) s0: vec4<f32>,
    @location(2) @interpolate(flat) s1: vec4<f32>,
    @location(3) @interpolate(flat) s2: vec4<f32>,
    @location(4) @interpolate(flat) c0: vec4<f32>,
    @location(5) @interpolate(flat) c1: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    let pr = prims[i];
    let corner = vec2(f32(v == 1u || v == 3u || v == 4u), f32(v == 2u || v == 4u || v == 5u));
    let p = mix(pr.bbox.xy, pr.bbox.zw, corner);
    let at = p / g.size.xy * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    return Out(vec4(at, 0.0, 1.0), pr.kind.x, pr.s0, pr.s1, pr.s2, pr.c0, pr.c1);
}

// Chalk of this cover: solid where pressed hard, broken by the board's tooth where not and at its edges.
fn chalk(cover: f32, tooth: f32, press: f32) -> f32 {
    return cover * smoothstep(-0.12, 0.42, cover * press - tooth * 0.62);
}

// What is left of a chalk mark `gone` of the way through its crumbling.
fn left_of(gone: f32, b: vec4<f32>) -> f32 {
    return smoothstep(gone * 1.25 - 0.25, gone * 1.25, 0.55 * b.x + 0.45 * b.y);
}

// Light: `a` alpha of a color laid on, always at least as opaque as it is bright.
fn shine(c: vec3<f32>) -> vec4<f32> {
    let m = max(c.r, max(c.g, c.b));
    let k = min(1.0, 1.0 / max(m, 1e-4));
    return vec4(c * k, min(m, 1.0));
}

fn on(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> {
    return top + under * (1.0 - top.a);
}

fn texel(rect: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    return textureLoad(atlas, vec2<i32>(rect.xy + clamp(at, vec2(0.0), rect.zw - 1.0)), 0);
}

fn smoothed(rect: vec4<f32>, src: vec2<f32>) -> vec4<f32> {
    let q = src - 0.5;
    let f = fract(q);
    let b = floor(q);
    let top = mix(texel(rect, b), texel(rect, b + vec2(1.0, 0.0)), f.x);
    return mix(top, mix(texel(rect, b + vec2(0.0, 1.0)), texel(rect, b + 1.0), f.x), f.y);
}

fn seg_dist(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    return distance(p, a + ab * clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0));
}

// A chalk line at distance d: its core and the glow round it.
fn line(d: f32, half: f32, reach: f32, p: vec2<f32>, core: vec4<f32>, glow: vec4<f32>) -> vec4<f32> {
    let b = board(p + g.grain.zw);
    let cover = clamp(half + 0.5 - d, 0.0, 1.0) * min(1.0, half * 2.0);
    let far = clamp(1.0 - d / max(reach, 0.01), 0.0, 1.0);
    return on(vec4(core.rgb, 1.0) * core.a * chalk(cover, b.x, 0.8 + 0.4 * b.y), shine(glow.rgb * glow.a * far * far));
}

// s2: how far the hand has got (x), its feather, how far crumbled, whether it is still writing.
fn formula(in: Out, p: vec2<f32>) -> vec4<f32> {
    let m = textureLoad(atlas, vec2<i32>(p - in.s0.xy + in.s1.xy), 0);
    let b = board(p + g.grain.zw);
    let there = clamp((in.s2.x - p.x) / in.s2.y, 0.0, 1.0);
    let stay = left_of(in.s2.z, b);
    let warm = lit(p);
    let fresh = in.s2.w * exp(-max(in.s2.x - p.x, 0.0) / (34.0 * g.size.z));
    let letter = max(m.r, m.g);
    let solid = chalk(letter, b.x, 0.98 + 0.35 * b.y);
    var ink = mix(mix(INK, in.c1.rgb, m.g / max(letter, 1e-3)), in.c0.rgb, 0.12);
    ink = mix(ink, vec3(1.0, 0.95, 0.96), clamp(0.5 * warm + 0.6 * fresh, 0.0, 0.8));
    let gone = 1.0 - in.s2.z;
    // The glow is gone by the picture's own edge.
    let rim = clamp(min(min(p.x - in.s0.x, in.s0.x + in.s0.z - p.x), min(p.y - in.s0.y, in.s0.y + in.s0.w - p.y))
        / (7.0 * g.size.z), 0.0, 1.0);
    let glow = in.c0.rgb * rim * m.b * (0.72 + 0.5 * fresh + 0.55 * warm) * gone * in.c1.a;
    let smear = INK * m.a * (0.1 + 0.16 * b.w) * gone * (0.4 + 0.7 * b.y) * smoothstep(0.0, 40.0 * g.size.z, in.s0.x
        + in.s0.z - p.x);
    let dust = smoothstep(0.5, 0.95, b.x) * smoothstep(0.1, 0.8, m.b) * 0.42;
    return on(vec4(ink, 1.0) * max(solid * 0.97, dust) * stay, shine(glow + smear)) * there * in.c0.a;
}

// s2: how far the nib has got (0..1), the line's length, how far crumbled, the construction lines: their
// strength, or, below 0, drawn as the nib passes. c1: the line's own color, 0 alpha when there is no line.
fn trace(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let src = (p - in.s0.xy) * in.s1.zw / in.s0.zw;
    let m = texel(in.s1, floor(src));
    var off = m.b;
    if in.s0.z != in.s1.z {
        off = smoothed(in.s1, src).b;
    }
    let when = (m.r * 65280.0 + m.g * 255.0) / 65535.0;
    let b = board(p + g.grain.zw);
    let behind = (in.s2.x - when) * in.s2.y;
    let there = clamp(behind / (2.0 * u) + 0.5, 0.0, 1.0);
    let stay = left_of(in.s2.z, b);
    let warm = lit(p);
    let seen = select(in.s2.w, smoothstep(0.0, 0.03, in.s2.x - when), in.s2.w < 0.0);
    let guide = m.a * seen * (0.6 + 0.6 * b.w) * smoothstep(-0.2, 0.5, 1.0 - b.x);
    var c = vec4(mix(CHALK, INK, 0.35 * warm), 1.0) * min(guide * (1.0 + 0.5 * warm), 1.0) * stay;
    if in.c1.a > 0.0 {
        let along = board(vec2(when * in.s2.y * 0.6, off * 30.0 + 90.0) + g.grain.zw);
        let d = abs(off * 14.0 * u) + (along.w - 0.5) * 0.3 * u;
        let far = clamp(1.0 - d / (13.0 * u), 0.0, 1.0);
        let ember = exp(-max(behind, 0.0) / (70.0 * u)) * step(in.s2.x, 0.9999);
        let shining = far * far * far * (0.3 + 0.65 * ember + 0.6 * warm) * in.c1.a + far * far * 0.14;
        c = on(c, shine(in.c0.rgb * shining * there * (1.0 - in.s2.z)));
        let press = 0.72 + 0.5 * along.y + 0.4 * ember;
        let solid = chalk(clamp(1.5 * u + 0.5 - d, 0.0, 1.0), 0.6 * b.x + 0.6 * along.w, press);
        let dust = smoothstep(0.42, 0.95, b.x) * smoothstep(4.6 * u, 1.0 * u, d) * 0.55;
        c = on(vec4(mix(in.c1.rgb, vec3(1.0), clamp(ember + 0.5 * warm, 0.0, 1.0) * 0.6), 1.0) * max(solid, dust)
        * there * stay, c);
    }
    return c * in.c0.a;
}

// The heart's glass. The atlas has its slope, its height and how far out a pixel is (1 on the line).
// s2: how far it has filled, how far crumbled, the ripple's place and strength.
fn glass(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let src = (p - in.s0.xy) * in.s1.zw / in.s0.zw;
    let m = smoothed(in.s1, src);
    let out = m.a * 1.6;
    let b = board(p + g.grain.zw);
    let power = g.heart.z;
    let edge = clamp((1.0 - out) * 88.0 * u + 0.5, 0.0, 1.0);
    let full = edge * smoothstep(out - 0.03, out + 0.05, in.s2.x) * left_of(in.s2.y, b);
    let n = vec3((m.rg - 0.5) * 2.0, 0.0);
    let up = sqrt(max(1.0 - dot(n, n), 0.0));
    let slope = vec3(n.xy, up);
    let toward = normalize(vec3(-0.5, -0.62, 0.6));
    let key = pow(max(dot(slope, normalize(toward + vec3(0.0, 0.0, 1.0))), 0.0), 60.0);
    let window = pow(max(dot(slope, normalize(vec3(-0.36, -0.5, 0.9))), 0.0), 240.0);
    let through = pow(max(dot(slope, normalize(vec3(0.5, 0.6, 0.45))), 0.0), 5.0);
    let rim = pow(1.0 - up, 1.6);
    let deep = m.b * m.b;
    var c = ROSE * (0.2 + 0.2 * m.b) + mix(ROSE, PINK, 0.4) * through * (0.3 + 0.5 * power);
    c += mix(PINK, vec3(1.0, 0.86, 0.84), deep) * power * power * (0.1 + 0.62 * deep * deep);
    c += vec3(1.0, 0.74, 0.76) * power * power * exp(-out * out * 3.2) * 0.42;
    c += PINK * rim * (0.35 + 0.45 * power);
    c += vec3(1.0, 0.95, 0.97) * (0.34 * key + 0.75 * window) * (0.6 + 0.4 * power);
    c *= 0.93 + 0.14 * b.y;
    let front = exp(-pow((out - in.s2.x) / 0.05, 2.0)) * edge * step(in.s2.x, 1.05);
    c += vec3(1.0, 0.82, 0.88) * front * 0.5;
    let body = clamp(0.4 + 0.3 * rim + 0.56 * power, 0.0, 0.96);
    var all = vec4(min(c, vec3(1.0)), 1.0);
    all = vec4(all.rgb, 1.0) * full * max(body, max(all.r, max(all.g, all.b)) * 0.8);
    // Its glow on what is round it, and one ripple in chalk.
    let away = max(out - 1.0, 0.0);
    let soft = room(p);
    let halo = (exp(-away * 9.0) * 0.5 + exp(-away * 3.2) * 0.22) * (1.0 - edge) * smoothstep(1.58, 1.25, out)
        * soft * (0.08 + power) * (1.0 - in.s2.y) * smoothstep(0.6, 1.0, in.s2.x);
    let ring = exp(-pow((out - in.s2.z) / 0.026, 2.0)) * (1.0 - edge) * in.s2.w * (1.0 - 0.6 * b.x) * soft;
    return on(all, shine(mix(ROSE, PINK, 0.45) * halo + vec3(1.0, 0.85, 0.91) * ring)) * in.c0.a;
}

// The heart's light on the sheet: it catches the hairs, the ground-in chalk and the graph lines.
fn light(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let far = clamp(1.0 - distance(p, g.heart.xy) / in.s0.x, 0.0, 1.0);
    let b = board(p);
    let step = 22.0 * u;
    let d = abs(p - round(p / step) * step);
    let rule = clamp(1.0 - min(d.x, d.y), 0.0, 1.0);
    let sheet = 0.5 + 0.4 * b.y + 0.3 * b.x + 0.2 * b.z + 0.7 * rule;
    return shine(in.c0.rgb * in.c0.a * far * far * sheet * room(p));
}

// Chalk dust hanging near the window's sides, in two sheets that drift past each other.
fn haze(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let t = g.heart.w;
    let edge = clamp(1.0 - min(p.x / in.s0.x, (g.size.x - p.x) / (0.48 * in.s0.x)), 0.0, 1.0);
    let a = board_soft(p * vec2(0.17, 0.24) / u + vec2(t * 5.0, t * -3.0) + g.grain.zw).y;
    let b = board_soft(p * vec2(0.33, 0.46) / u + vec2(t * -7.0, t * -6.0)).y;
    return shine(in.c0.rgb * in.c0.a * smoothstep(0.25, 1.1, a + 0.5 * b) * edge * (2.0 - edge) * room(p));
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = in.pos.xy;
    var c = vec4(0.0);
    switch in.kind {
        case 0u: {
            let k = clamp(1.0 - distance(p, in.s0.xy) / in.s0.z, 0.0, 1.0);
            c = shine(in.c0.rgb * in.c0.a * k * k * (0.35 + 0.65 * k));
        }
        case 1u: {
            let r = in.s0.z;
            let d = distance(p, in.s0.xy);
            let small = min(1.0, r * r * 2.0);
            c = vec4(in.c0.rgb, 1.0) * in.c0.a * small * (1.0 - smoothstep(max(r
        * (1.0 - in.s0.w) - 0.5, 0.0), max(r, 0.6) + 0.5, d));
        }
        case 2u: {
            let first = u32(in.s0.x);
            var d = 1e9;
            for (var i = first; i + 1u < first + u32(in.s0.y); i++) {
                d = min(d, seg_dist(p, points[i], points[i + 1u]));
            }
            c = line(d, in.s0.z, in.s0.w, p, in.c0, in.c1);
        }
        case 3u: { c = line(abs(distance(p, in.s0.xy) - in.s0.z), in.s0.w, in.s1.x, p, in.c0, in.c1); }
        case 4u: { c = formula(in, p); }
        case 5u: { c = trace(in, p); }
        case 6u: { c = glass(in, p); }
        case 7u: {
            // A symbol: crisp chalk, its glow and itself out of focus; s2.x from one to the other.
            let m = smoothed(in.s1, (p - in.s0.xy) * in.s1.zw / in.s0.zw);
            let b = board(p - in.s0.xy + g.grain.zw);
            let near = chalk(m.r, b.x, 1.1) * 0.95 + m.g * 0.75;
            c = shine(in.c0.rgb * in.c0.a * mix(near, m.b * 1.7, in.s2.x) * (1.0 + 0.8 * lit(p)));
        }
        case 8u: { c = light(in, p); }
        case 9u: { c = haze(in, p); }
        default: {}
    }
    return c * beside(p) * outside_gap(p);
}
