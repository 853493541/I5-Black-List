// 竖琴清风's things: each is a quad, every pixel of it shaded here. One light, from the upper left, falls on all of them,
// and the strings throw their own on what is near when they sound. Everything is premultiplied and never brighter than
// its opacity, since it goes on a window over the game. The air itself is in air.wgsl.

struct Quad {
    m: vec4<f32>,     // a b c d: x' = a x + c y + e, y' = b x + d y + f
    n: vec4<f32>,     // e f, picture width and height (a dot: centre, half width and height; a part: its box)
    color: vec4<f32>, // a dot's color; w: opacity
    kind: vec4<f32>,  // x: 0 picture, 1 dot, 2 part of the screen; y: pixels of room round a picture; z: gloss; w: how strongly the light shapes it
    extra: vec4<f32>, // a line: drawn to, light at, its power; a bird: its face's middle, reach and turn
    more: vec4<f32>,  // a bird: tilt, a wing's bend
};

struct Air {
    screen: vec4<f32>, // width, height, points a design point, seconds
    gap: vec4<f32>,    // the button's: left, top, right, bottom
    wind: vec4<f32>,   // how far the air has come (pixels), the gust's front (0..1 round), its strength, swell
    look: vec4<f32>,   // the green air's opacity, the current drawn to, its opacity, the strings' flash
    lyre: vec4<f32>,   // the strings' middle
    seed: vec4<f32>,
};

@group(0) @binding(0) var<uniform> air: Air;
@group(0) @binding(1) var<storage, read> quads: array<Quad>;
@group(0) @binding(2) var lobby: texture_2d<f32>;
@group(0) @binding(3) var noise: texture_2d<f32>;
@group(0) @binding(4) var tiled: sampler;
@group(0) @binding(5) var held: sampler;
@group(1) @binding(0) var pic: texture_2d<f32>;
@group(1) @binding(1) var beside: texture_2d<f32>;

const LIGHT = vec3<f32>(-0.4499, -0.5562, 0.6953);
const CORE = vec3<f32>(0.957, 1.0, 0.980);
const MINT = vec3<f32>(0.659, 0.925, 0.816);

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
    @location(2) @interpolate(flat) axes: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    let q = quads[i];
    let corner = vec2<f32>(f32(v == 1u || v == 2u || v == 4u), f32(v == 2u || v == 4u || v == 5u));
    var out: Out;
    var p: vec2<f32>;
    if q.kind.x == 2.0 {
        p = mix(q.n.xy, q.n.zw, corner);
        out.at = p;
    } else if q.kind.x == 1.0 {
        out.at = (corner * 2.0 - 1.0) * (1.0 + 1.0 / max(q.n.zw, vec2<f32>(0.5)));
        p = q.n.xy + out.at * q.n.zw;
    } else {
        out.at = corner * (q.n.zw + 2.0 * q.kind.y) - q.kind.y;
        p = q.m.xy * out.at.x + q.m.zw * out.at.y + q.n.xy;
        out.axes = vec4<f32>(q.m.xy / max(length(q.m.xy), 1e-4), q.m.zw / max(length(q.m.zw), 1e-4));
    }
    out.pos = vec4<f32>(p.x / air.screen.x * 2.0 - 1.0, 1.0 - p.y / air.screen.y * 2.0, 0.0, 1.0);
    out.index = i;
    return out;
}

@fragment
fn fs_lobby(in: Out) -> @location(0) vec4<f32> {
    return textureLoad(lobby, vec2<i32>(in.pos.xy), 0);
}

/// The picture at a place in it (its own pixels), nothing outside.
fn taken(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let edge = clamp(min(at, size - at) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return textureSampleLevel(pic, held, at / size, 0.0) * edge.x * edge.y;
}

/// Picture colour c, facing `turned` on the screen, under the light and the strings' flash.
fn lit(c: vec4<f32>, turned: vec2<f32>, p: vec2<f32>, gloss: f32, firm: f32) -> vec4<f32> {
    var rgb = c.rgb * (1.0 + firm * dot(turned, LIGHT.xy));
    let up = sqrt(max(1.0 - dot(turned, turned), 0.0));
    let to = air.lyre.xy - p;
    let far = length(to);
    let flash = air.look.w;
    let reach = flash * (1.0 - smoothstep(0.0, 520.0 * air.screen.z, far));
    rgb += vec3<f32>(0.62, 0.96, 0.88) * c.a * reach * (0.12 + 0.75 * max(dot(turned, to) / max(far, 1.0), 0.0));
    // The gloss slides across as the strings flash.
    let half_way = normalize(vec3<f32>(LIGHT.xy + vec2<f32>(0.9, 0.5) * flash, LIGHT.z + 1.0));
    let shine = pow(max(dot(vec3<f32>(turned, up), half_way), 0.0), 30.0) * gloss * (0.10 + 0.6 * flash);
    rgb += vec3<f32>(1.0, 0.97, 0.86) * c.a * shine * smoothstep(0.02, 0.2, dot(turned, turned));
    return vec4<f32>(min(rgb, vec3<f32>(c.a)), c.a);
}

@fragment
fn fs_pic(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.index];
    return taken(in.at, q.n.zw) * q.color.w;
}

@fragment
fn fs_lit(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.index];
    let c = taken(in.at, q.n.zw);
    if c.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let face = textureSampleLevel(beside, held, in.at / q.n.zw, 0.0).rg * 2.0 - 1.0;
    return lit(c, in.axes.xy * face.x + in.axes.zw * face.y, in.pos.xy, q.kind.z, q.kind.w) * q.color.w;
}

/// A bird: its face slides round inside its outline as its head turns, its wing bends behind the beat.
@fragment
fn fs_bird(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.index];
    let size = q.n.zw;
    var at = in.at;
    if q.extra.z > 0.0 {
        let away = (at / size - q.extra.xy) / vec2<f32>(q.extra.z, q.extra.z * size.x / size.y);
        let k = max(1.0 - dot(away, away), 0.0);
        let w = smoothstep(0.0, 1.0, k * 1.5);
        let a = -q.more.x * w;
        let middle = q.extra.xy * size;
        let rel = at - middle;
        at = middle + vec2<f32>(rel.x * cos(a) - rel.y * sin(a), rel.x * sin(a) + rel.y * cos(a));
        at.x -= q.extra.w * size.x * w;
    }
    let out_along = clamp(1.0 - at.y / size.y, 0.0, 1.2);
    at.x -= q.more.y * size.x * out_along * out_along;
    let c = taken(at, size);
    if c.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let face = textureSampleLevel(beside, held, at / size, 0.0).rg * 2.0 - 1.0;
    return lit(c, in.axes.xy * face.x + in.axes.zw * face.y, in.pos.xy, 0.3, 0.62) * q.color.w;
}

/// A line drawing itself in, with a light running along it.
@fragment
fn fs_thread(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.index];
    let c = taken(in.at, q.n.zw);
    if c.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let along = textureSampleLevel(beside, held, in.at / q.n.zw, 0.0).r;
    // Its ends melt into what it leaves and where it goes.
    let ends = smoothstep(0.0, 0.07, along) * (1.0 - smoothstep(0.90, 1.0, along));
    let shown = ends * (1.0 - smoothstep(q.extra.x - 0.08, q.extra.x, along));
    let d = along - q.extra.y;
    let run = exp(-d * d * select(18.0, 90.0, d > 0.0)) * q.extra.z;
    // Brighter and wider where the light is: what was a faint halo fills in.
    let rgb = c.rgb * (1.0 + 0.5 * run) + CORE * c.a * c.a * 0.35 * run;
    let a = min(c.a * (1.0 + 0.35 * run), 1.0);
    return vec4<f32>(min(rgb, vec3<f32>(a)), a) * shown * q.color.w;
}

@fragment
fn fs_dot(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.index];
    let k = max(1.0 - dot(in.at, in.at), 0.0);
    let a = q.color.w * k * k * (0.35 + 0.65 * k);
    return vec4<f32>(q.color.rgb * a, a);
}
