// The wind of 竖琴清风, worked out for every pixel of every frame (added to lyre.wgsl): the green air blowing round the
// frame, its streaks, wisps and mist, and the lit current along the edge.

const TAU = 6.28318530718;

/// The way round the frame: how far along (pixels, clockwise from the top-left corner's end), how far in from the edge,
/// and which way is in. Corners turn on radius r.
struct Along {
    s: f32,
    n: f32,
    inward: vec2<f32>,
};

fn length_round(r: f32) -> f32 {
    return 2.0 * (air.screen.x + air.screen.y) - 8.0 * r + TAU * r;
}

fn along(p: vec2<f32>, r: f32) -> Along {
    let size = air.screen.xy;
    let across = size.x - 2.0 * r;
    let down = size.y - 2.0 * r;
    let turn = r * TAU / 4.0;
    let c = clamp(p, vec2<f32>(r), size - r);
    let d = p - c;
    if d.x != 0.0 && d.y != 0.0 {
        let far = length(d);
        let a = abs(d) / far;
        // Angles from where each corner begins, going clockwise.
        let first = atan2(a.x, a.y);
        let second = TAU / 4.0 - first;
        var s: f32;
        if d.x > 0.0 && d.y < 0.0 {
            s = across + first * r;
        } else if d.x > 0.0 {
            s = across + turn + down + second * r;
        } else if d.y > 0.0 {
            s = 2.0 * across + 2.0 * turn + down + first * r;
        } else {
            s = 2.0 * across + 3.0 * turn + 2.0 * down + second * r;
        }
        return Along(s, r - far, -d / far);
    }
    if d.y < 0.0 {
        return Along(p.x - r, p.y, vec2<f32>(0.0, 1.0));
    } else if d.x > 0.0 {
        return Along(across + turn + p.y - r, size.x - p.x, vec2<f32>(-1.0, 0.0));
    } else if d.y > 0.0 {
        return Along(across + 2.0 * turn + down + size.x - r - p.x, size.y - p.y, vec2<f32>(0.0, -1.0));
    } else if d.x < 0.0 {
        return Along(2.0 * across + 3.0 * turn + down + size.y - r - p.y, p.x, vec2<f32>(1.0, 0.0));
    }
    // Further in than the air blows.
    return Along(0.0, r, vec2<f32>(0.0));
}

/// 0 over the button's gap, 1 away from it.
fn clear_of_gap(p: vec2<f32>) -> f32 {
    let d = max(max(air.gap.xy - p, p - air.gap.zw), vec2<f32>(0.0));
    return smoothstep(0.0, 46.0 * air.screen.z, length(d));
}

/// How hard the gust blows `at` (0..1) round: its front, then a long tail; it is spent by the time it is back.
fn gust(at: f32) -> f32 {
    let d = air.wind.y - at;
    return smoothstep(0.0, 0.14, d) * exp(-max(d - 0.06, 0.0) * 2.6) * (1.0 - smoothstep(0.84, 1.0, at)) * air.wind.z;
}

fn near_edge(d: f32, reach: f32) -> f32 {
    let u = air.screen.z;
    let a = 1.0 - smoothstep(22.0 * u, reach, d);
    return 1.0 - 0.84 * a * (0.78 + 0.22 * a);
}

/// The green air. `full`: with its bends, second layer and mist.
fn wind(p: vec2<f32>, full: bool) -> vec4<f32> {
    let u = air.screen.z;
    let size = air.screen.xy;
    let away = size - p;
    // The title keeps its place clear: the air above it is shallow.
    let title = 1.0 - smoothstep(205.0 * u, 450.0 * u, abs(p.x - size.x * 0.5351));
    let top = mix(190.0, 71.0, title) * u;
    let sides = near_edge(p.x, 190.0 * u) * near_edge(away.x, 110.0 * u);
    let keep = sides * near_edge(p.y, top) * near_edge(away.y, 120.0 * u);
    let cover = 1.0 - keep;
    // The meadow's light behind the lyre, kept off the first player's picture.
    let from_lyre = length(p - air.lyre.xy);
    let corner = smoothstep(vec2<f32>(150.0, 212.0) * u, vec2<f32>(221.0, 272.0) * u, p);
    var meadow = 1.0 - smoothstep(0.0, 235.0 * u, from_lyre);
    meadow = meadow * sqrt(meadow) * (1.0 - corner.x * corner.y);
    let free = clear_of_gap(p) * air.look.x;
    if (cover <= 0.002 && meadow <= 0.002) || free <= 0.0 {
        return vec4<f32>(0.0);
    }
    let flash = air.look.w;
    let way = along(p, 200.0 * u);
    let round = length_round(200.0 * u);
    let at = way.s / round;
    let come = air.wind.x / round;
    let blow = gust(at);
    let calm = 1.0 - smoothstep(90.0 * u, 185.0 * u, way.n);
    let deep = way.n / (256.0 * u);
    var streak: f32;
    var cloud: f32;
    var wisp: f32;
    var mist = 0.0;
    if full {
        let slow_at = vec2<f32>((at - come * 0.45) * 4.0 + air.seed.x, deep * 0.7 + air.seed.y);
        let slow = textureSampleLevel(noise, tiled, slow_at, 0.0);
        cloud = slow.g;
        let bent = deep + (cloud - 0.5) * 0.10;
        let one = textureSampleLevel(noise, tiled, vec2<f32>((at - come) * 3.0 + air.seed.y, bent + air.seed.x), 0.0);
        let two = textureSampleLevel(noise, tiled, vec2<f32>((at - come * 1.7) * 5.0 + air.seed.z, bent * 0.8 + 0.37), 0.0);
        streak = one.r * 0.6 + two.r * 0.4;
        wisp = one.b * 0.55 + two.b * 0.75;
        mist = smoothstep(0.42, 0.95, slow.a * 0.6 + two.a * 0.4);
    } else {
        let one = textureSampleLevel(noise, tiled, vec2<f32>((at - come) * 3.0 + air.seed.y, deep + air.seed.x), 0.0);
        streak = 0.5 + (one.r - 0.5) * 0.8;
        cloud = one.g;
        wisp = one.b * 0.8;
    }
    streak = (streak - 0.5) * calm;
    let inner = min(min(p.x / (190.0 * u), away.x / (110.0 * u)), min(p.y / top, away.y / (120.0 * u)));
    var color = mix(vec3<f32>(0.055, 0.267, 0.212), vec3<f32>(0.078, 0.341, 0.247), smoothstep(0.0, 0.16, inner));
    color = mix(color, vec3<f32>(0.122, 0.541, 0.384), smoothstep(0.12, 0.42, inner));
    color = mix(color, vec3<f32>(0.310, 0.820, 0.627), smoothstep(0.36, 0.80, inner));
    let side = p / size;
    color *= 1.0 + (0.62 * streak + 0.34 * (cloud - 0.5)) * (0.8 + 0.5 * blow);
    color *= 1.10 - 0.20 * clamp(side.x * 0.6 + side.y * 0.4, 0.0, 1.0);
    color = mix(color, vec3<f32>(0.247, 0.682, 0.478), 0.6 * meadow);
    color += vec3<f32>(0.75, 0.96, 0.86) * 0.16 * meadow * meadow * meadow;
    var a = cover * (0.80 + 0.62 * streak + 0.34 * (cloud - 0.5));
    // Light: the wisps in the air, the gust as it runs by, and all of it for a moment when the strings flash.
    let glow = wisp * (0.16 + 0.24 * air.wind.w + 1.0 * blow + 0.35 * flash) * calm * smoothstep(0.0, 0.35, cover);
    let lifted = blow * 0.30 + flash * (0.22 + 0.5 * meadow);
    color = color * (1.0 + 0.7 * lifted) + vec3<f32>(0.31, 0.82, 0.63) * 0.35 * lifted * (0.7 + streak);
    color = mix(color, MINT, clamp(glow * 0.72, 0.0, 0.85));
    a = max(a * (1.0 + 0.10 * lifted), glow * 0.55 * smoothstep(0.05, 0.6, cover));
    if full {
        let haze = mist * (0.20 + 0.16 * flash + 0.10 * blow) * smoothstep(0.02, 0.45, cover) * smoothstep(0.0, 60.0 * u, way.n);
        color = mix(color, vec3<f32>(0.80, 0.94, 0.88), haze);
        a = max(a, haze * 0.9);
        // Too fine to see, enough to keep the soft edges from banding.
        a += (fract(52.9829 * fract(dot(p, vec2<f32>(0.06711, 0.00584)))) - 0.5) * 0.008 * step(0.02, a);
    }
    a = max(a, 0.8 * meadow * (1.0 + 0.2 * flash));
    a = clamp(a, 0.0, 0.92) * free;
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)) * a, a);
}

@fragment
fn fs_air(in: Out) -> @location(0) vec4<f32> {
    return wind(in.pos.xy, true);
}

@fragment
fn fs_air_light(in: Out) -> @location(0) vec4<f32> {
    return wind(in.pos.xy, false);
}

/// Color c at a over what is there already, premultiplied.
fn lay(below: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4<f32>(min(c, vec3<f32>(1.0)) * a, a) + below * (1.0 - a);
}

/// The current: a lit thread of air round the frame and a thinner one wound about it, both flowing.
@fragment
fn fs_current(in: Out) -> @location(0) vec4<f32> {
    let u = air.screen.z;
    let r = 58.0 * u;
    let way = along(in.pos.xy, r);
    let d = way.n - 14.0 * u;
    if abs(d) > 27.0 * u {
        return vec4<f32>(0.0);
    }
    let round = length_round(r);
    let at = way.s / round;
    let long = round / u;
    let flow = air.wind.x / u;
    let blow = gust(at);
    let turns = floor(long / vec4<f32>(360.0, 420.0, 240.0, 760.0) + 0.5) * at * TAU;
    let middle = (2.0 + 1.5 * blow) * u * sin(turns.x - flow * 0.022 + 0.7 + air.seed.w);
    let wide = (3.8 + sin(turns.y - flow * 0.034 + air.seed.w) + 2.6 * blow + 0.9 * air.look.w) * u;
    // The light in it runs with the air.
    let run_at = vec2<f32>((at - air.wind.x * 1.5 / round) * 4.0 + air.seed.x, 0.31 + air.seed.z);
    let run = textureSampleLevel(noise, tiled, run_at, 0.0);
    let bright = 0.62 + 0.75 * (run.g - 0.35) + 0.9 * blow + 0.5 * air.look.w;
    let off = d - middle;
    let slip = (d - (6.0 + 5.0 * sin(turns.z - flow * 0.040 - air.seed.w)) * u);
    let thick = clamp(sin(turns.w - flow * 0.016 + 1.0 + air.seed.w), 0.0, 1.0);
    let thin = (0.35 + 1.5 * thick) * u * (1.0 + 0.6 * blow);
    // Its shadow falls down and right, as every shadow here.
    let shade = off - dot(way.inward, vec2<f32>(2.0, 2.4)) * u;
    var c = vec4<f32>(0.0);
    c = lay(c, vec3<f32>(0.055, 0.267, 0.212), 0.5 * exp(-shade * shade / (11.0 * u * u)));
    let halo = exp(-abs(off) / (4.2 * u)) * 0.42 + exp(-abs(off) / (10.0 * u)) * 0.26;
    let halo_edge = 1.0 - smoothstep(18.0 * u, 27.0 * u, abs(d));
    c = lay(c, vec3<f32>(0.36, 0.90, 0.70), clamp(halo * (0.55 + 0.6 * bright) * halo_edge, 0.0, 0.85));
    let q = clamp(off / (0.5 * wide), -1.0, 1.0);
    let lean = dot(way.inward, LIGHT.xy) * q + sqrt(1.0 - q * q) * LIGHT.z;
    let body = clamp(0.5 * wide - abs(off) + 0.5, 0.0, 1.0);
    c = lay(c, MINT * (0.42 + 0.72 * clamp(lean, 0.0, 1.0)) * (0.72 + 0.38 * bright), body * 0.94);
    let strand = clamp(0.5 * thin - abs(slip) + 0.5, 0.0, 1.0) * min(thin / (0.9 * u), 1.0);
    c = lay(c, MINT * (0.70 + 0.35 * bright), strand * 0.85);
    let heart = clamp(0.17 * wide - abs(off) + 0.5, 0.0, 1.0) * clamp(0.5 + 0.6 * bright, 0.0, 1.0);
    c = lay(c, CORE, heart * 0.95);
    // It draws itself in, a spark at its head.
    let ahead = air.look.y - at;
    let closed = smoothstep(1.0, 1.06, air.look.y);
    let shown = smoothstep(0.0, 0.03, ahead) * mix(smoothstep(0.0, 0.05, at), 1.0, closed);
    let spark = vec2<f32>(ahead * round, off) / (8.0 * u);
    c = c * shown;
    c = lay(c, CORE, exp(-dot(spark, spark)) * (1.0 - closed));
    return c * air.look.z * clear_of_gap(in.pos.xy);
}
