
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

// Chalk of this cover: its edge as sharp as it was drawn, and in it the paper's tooth where the chalk did not reach the
// bottom, its own streaks, and places where it was pressed on more.
fn chalk(cover: f32, b: vec4<f32>) -> f32 {
    return cover * (1.0 - 0.17 * smoothstep(0.5, 1.0, b.x) - 0.1 * (b.w - 0.5) - 0.16 * (b.y - 0.5));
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
    return on(vec4(core.rgb, 1.0) * core.a * chalk(cover, b), shine(glow.rgb * glow.a * far * far));
}

// s2: how far along its way the chalk is, 1 over how long a stroke takes to come up, how far crumbled, whether it is
// still being written. The atlas: red the letters, blue how close a stroke is, green and alpha when the chalk gets there,
// with the accent's mark as the highest bit.
fn formula(in: Out, p: vec2<f32>) -> vec4<f32> {
    let m = textureLoad(atlas, vec2<i32>(p - in.s0.xy + in.s1.xy), 0);
    let b = board(p + g.grain.zw);
    let bits = u32(m.g * 255.0 + 0.5) * 256u + u32(m.a * 255.0 + 0.5);
    let when = f32(bits & 32767u) / 32767.0;
    let behind = max((in.s2.x - when) * in.s2.y, 0.0);
    let there = smoothstep(0.0, 1.0, behind);
    // What was written first crumbles first.
    let gone = clamp(1.3 * in.s2.z - 0.3 * when, 0.0, 1.0);
    // Light strokes on a dark sheet look thinner than they are: their edges are laid on a little stronger.
    // The tooth nibbles at them too.
    let letter = chalk(1.0 - pow(1.0 - m.r, 1.95 - 0.4 * b.x), b);
    let ink = mix(mix(INK, in.c0.rgb, 0.15), in.c1.rgb, f32(bits >> 15u));
    // A breath of powder close round the strokes.
    let powder = 0.14 * smoothstep(0.72, 1.0, b.x) * smoothstep(0.25, 0.8, m.b);
    return vec4(ink, 1.0) * max(letter * 0.98, powder) * left_of(gone, b) * there * in.c0.a;
}

fn far16(m: vec4<f32>) -> f32 {
    return (m.r * 65280.0 + m.g * 255.0) / 65535.0;
}

// The letters' glow, with the letters' own s2. The atlas, at half the size: red and green when it comes, blue how strong.
fn halo_of(in: Out, p: vec2<f32>) -> vec4<f32> {
    let m = smoothed(in.s1, (p - in.s0.xy) * in.s1.zw / in.s0.zw);
    let when = far16(m);
    let behind = max((in.s2.x - when) * in.s2.y, 0.0);
    let gone = clamp(1.3 * in.s2.z - 0.3 * when, 0.0, 1.0);
    let fresh = in.s2.w * exp(-0.22 * behind);
    // It is gone by the picture's own edge, and comes up over a letter or two, so that it has no edge of its own.
    let rim = clamp(min(min(p.x - in.s0.x, in.s0.x + in.s0.z - p.x), min(p.y - in.s0.y, in.s0.y + in.s0.w - p.y))
        / (7.0 * g.size.z), 0.0, 1.0);
    let much = rim * m.b * (0.5 + 0.3 * fresh) * (1.0 - gone) * smoothstep(0.0, 1.0, 0.2 * behind);
    return shine(in.c0.rgb * much) * in.c0.a;
}

// s2: how far the nib has got (0..1), the line's length, how far crumbled, the construction lines: their
// strength, or, below 0, drawn as the nib passes. c0: the line's color, or the lines' strength; c1: the line's
// bright middle, 0 alpha when there is no line.
fn trace(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let src = (p - in.s0.xy) * in.s1.zw / in.s0.zw;
    let m = texel(in.s1, floor(src));
    let when = far16(m);
    let b = board(p + g.grain.zw);
    let stay = left_of(in.s2.z, b);
    let seen = select(in.s2.w, smoothstep(0.0, 0.03, in.s2.x - when), in.s2.w < 0.0);
    let guide = m.a * seen * (1.0 - 0.14 * smoothstep(0.55, 1.0, b.x));
    if in.c1.a <= 0.0 {
        return vec4(mix(CHALK, INK, 0.85 * m.b), 1.0) * guide * stay * in.c0.a;
    }
    var c = vec4(CHALK, 1.0) * guide * stay;
    var off = m.b;
    if in.s0.z != in.s1.z {
        off = smoothed(in.s1, src).b;
    }
    let behind = (in.s2.x - when) * in.s2.y;
    let there = clamp(behind / (2.0 * u) + 0.5, 0.0, 1.0);
    let d = off * 14.0 * u;
    let ember = exp(-max(behind, 0.0) / (46.0 * u)) * step(in.s2.x, 0.9999);
    let soft = clamp(1.0 - d / (10.0 * u), 0.0, 1.0);
    c = on(c, shine(in.c0.rgb * soft * soft * (0.27 + 0.18 * ember) * there * (1.0 - in.s2.z)));
    // Pressed hardest along its middle, where it is nearly white; its own color at both sides.
    let hard = smoothstep(1.5 * u, 0.2 * u, d);
    let along = board(vec2(when * in.s2.y * 0.7, 90.0) + g.grain.zw);
    let body = clamp(1.5 * u + 0.5 - d, 0.0, 1.0) * (0.8 + 0.2 * hard) * (0.97 + 0.1 * (along.y - 0.5));
    let powder = 0.12 * smoothstep(0.74, 1.0, b.x) * smoothstep(3.4 * u, 1.2 * u, d);
    let color = mix(in.c0.rgb, in.c1.rgb, hard * (0.82 + 0.18 * ember));
    return on(vec4(color, 1.0) * max(chalk(body, b), powder) * there * stay, c) * in.c0.a;
}

fn out_at(in: Out, p: vec2<f32>) -> f32 {
    return far16(smoothed(in.s1, (p - in.s0.xy) * in.s1.zw / in.s0.zw)) * 1.6;
}

// The heart's thin rose glass: clear in its middle, where the graph lines show through, deeper toward its edge, its upper
// left flank in the light. The atlas: red and green how far out a pixel is (1 on the line), blue how thick the glass is,
// alpha its light. s2: how far it has grown, how far crumbled, the ripple's place and strength.
fn glass(in: Out, p: vec2<f32>) -> vec4<f32> {
    let u = g.size.z;
    let m = smoothed(in.s1, (p - in.s0.xy) * in.s1.zw / in.s0.zw);
    let out = far16(m) * 1.6;
    let slope = max(length(vec2(out_at(in, p + vec2(1.0, 0.0)), out_at(in, p + vec2(0.0, 1.0))) - out), 1e-4);
    let b = board(p + g.grain.zw);
    let power = g.heart.z;
    let edge = clamp((1.0 - out) / slope + 0.5, 0.0, 1.0);
    // At the end it pales as much as it crumbles.
    let stay = smoothstep(in.s2.y * 2.4 - 1.4, in.s2.y * 2.4, 0.15 * b.x + 0.85 * b.y);
    let grown = smoothstep(out - 0.04, out + 0.05, in.s2.x) * stay;
    let rim = pow(1.0 - m.b, 1.7);
    var rose = mix(vec3(0.60, 0.27, 0.46), vec3(0.98, 0.56, 0.72), smoothstep(0.0, 0.75, rim));
    rose = mix(rose, vec3(1.0, 0.84, 0.90), clamp(1.1 * (m.a - 0.4), 0.0, 0.5)) * (1.0 - 0.35 * clamp(0.4 - m.a, 0.0, 0.4) / 0.4);
    let thick = (0.145 + 0.42 * rim + 0.26 * clamp(m.a - 0.4, 0.0, 0.6) + 0.235 * power) * (0.97 + 0.06 * b.y)
        * (1.0 - 0.05 * b.x);
    // Growing, its front is a fine lighter line.
    let front = 0.4 * exp(-pow((out - in.s2.x) / 0.03, 2.0)) * (1.0 - smoothstep(0.75, 1.0, in.s2.x));
    let body = vec4(rose, 1.0) * clamp(thick + front, 0.0, 1.0) * edge * grown;
    let soft = beside(p);
    let halo = 0.16 * exp(-max(out - 1.0, 0.0) * 8.0) * (1.0 - edge) * (0.4 + 0.6 * power) * (1.0 - in.s2.y)
        * smoothstep(0.7, 1.0, in.s2.x) * smoothstep(1.55, 1.2, out);
    let ring = clamp(0.6 * u + 0.5 - abs(out - in.s2.z) / slope, 0.0, 1.0) * (1.0 - edge) * in.s2.w;
    return on(body, on(vec4(vec3(1.0, 0.86, 0.92), 1.0) * chalk(ring, b), shine(vec3(0.94, 0.45, 0.62) * halo))) * soft * in.c0.a;
}

// The heart's light on the sheet: it catches the hairs and the graph lines.
fn light(in: Out, p: vec2<f32>) -> vec4<f32> {
    let far = clamp(1.0 - distance(p, g.heart.xy) / in.s0.x, 0.0, 1.0);
    let b = board(p);
    let sheet = 0.6 + 0.4 * b.y + 0.2 * b.z + 2.0 * max(rule(p.x, g.size.z), rule(p.y, g.size.z));
    return shine(in.c0.rgb * in.c0.a * far * far * sheet * room(p));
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
            // A symbol: crisp chalk, its glow and itself a little out of focus; s2.x from one to the other.
            let m = smoothed(in.s1, (p - in.s0.xy) * in.s1.zw / in.s0.zw);
            let b = board(p - in.s0.xy + g.grain.zw);
            c = shine(in.c0.rgb * in.c0.a * (mix(chalk(m.r, b), 1.25 * m.b, in.s2.x) + 0.5 * m.g));
        }
        case 8u: { c = light(in, p); }
        case 9u: { c = halo_of(in, p); }
        default: {}
    }
    return c * beside(p) * off_button(p);
}
