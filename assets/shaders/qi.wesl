// Everything made of qi. One shader draws it all, so it all looks like the same
// stuff: streaming noise, eaten away at the edges, white-hot where it is
// densest and dark ink where it dies.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};

struct Qi {
    hot: vec4<f32>,
    glow: vec4<f32>,
    // Which kind of thing, how far through its life from 0 to 1, a seed, and
    // how strong.
    shape: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> qi: Qi;

const TAU: f32 = 6.2831853;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), s.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), s.x),
        s.y,
    );
}

fn clouds(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 7.7) * 0.3 + noise(p * 4.3 + 3.1) * 0.15;
}

fn line(at: f32, wide: f32) -> f32 {
    return 1.0 - smoothstep(wide * 0.4, wide, abs(at));
}

// Light that adds up, over ink that covers.
fn lit(light: vec3<f32>, ink: f32) -> vec4<f32> {
    return vec4<f32>(light, clamp(ink, 0.0, 1.0));
}

// Behind a blade. X is age, Y runs from hilt to tip.
fn slash(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let streaks = clouds(vec2(uv.x * 2.2 - globals.time * 2.5, uv.y * 13.0 + qi.shape.z));
    let body = smoothstep(0.0, 0.45, uv.y) * (1.0 - smoothstep(0.985, 1.0, uv.y));
    let eaten = smoothstep(uv.x * 1.1 - 0.12, uv.x * 1.1 + 0.10, streaks + 0.45 * uv.y * uv.y);
    let young = 1.0 - uv.x;
    let edge = pow(uv.y, 14.0) * young;
    let front = pow(young, 7.0) * body;
    let light = glow * body * eaten * young * (0.35 + 1.5 * streaks * streaks)
        + qi.hot.rgb * eaten * (edge * 1.3 + front * 0.7);
    return lit(light * power, body * eaten * young * 0.42 * power);
}

// Flying crescent. X runs along it, Y from its front to its tail.
fn crescent(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let across = uv.x * 2.0 - 1.0;
    let bow = 1.0 - across * across;
    let streaks = clouds(vec2(uv.x * 16.0 + qi.shape.z, uv.y * 2.4 - globals.time * 5.0));
    let eaten = smoothstep(uv.y - 0.18, uv.y + 0.14, streaks * 0.9 + 0.16);
    let tail = (1.0 - uv.y) * bow * eaten;
    let front = exp(-uv.y * 26.0) * smoothstep(0.0, 0.25, bow);
    let light = glow * tail * (0.4 + 1.7 * streaks * streaks) + qi.hot.rgb * (front * 1.6 + pow(tail, 6.0) * 0.8);
    return lit(light * power, tail * 0.5 * power);
}

// The trail of something small and fast. Brightest down its middle.
fn streak(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let middle = 1.0 - abs(uv.y * 2.0 - 1.0);
    let young = 1.0 - uv.x;
    let light = glow * middle * middle * young + qi.hot.rgb * pow(middle, 6.0) * young * young;
    return lit(light * power, middle * young * 0.25 * power);
}

// Solid qi, such as a sword of it: brighter at its rim, flowing towards its point.
fn body(in: VertexOutput, uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let rim = pow(1.0 - abs(dot(eye, normalize(in.world_normal))), 1.6);
    let flow = clouds(vec2(uv.x * 5.0, uv.y * 9.0 - globals.time * 3.2 + qi.shape.z));
    // Grows from the hilt up, and is eaten away at the end.
    let grown = smoothstep(uv.y - 0.03, uv.y + 0.03, qi.shape.y * 6.0);
    let gone = smoothstep(0.75, 1.0, qi.shape.y);
    let there = grown * smoothstep(gone - 0.05, gone + 0.1, flow + 0.1);
    let light = glow * (0.5 + 1.3 * flow) + qi.hot.rgb * (rim * 0.9 + 0.12);
    return lit(light * there * power, there * 0.55 * power);
}

// Turns a point by a quarter-ish of anything.
fn turned(p: vec2<f32>, by: f32) -> vec2<f32> {
    return vec2(p.x * cos(by) - p.y * sin(by), p.x * sin(by) + p.y * cos(by));
}

// The two halves chasing each other.
fn taiji(p: vec2<f32>) -> f32 {
    let r = length(p);
    let upper = length(p - vec2(0.0, 0.5));
    let lower = length(p + vec2(0.0, 0.5));
    var light = step(0.0, p.x);
    light = select(light, 1.0, upper < 0.5);
    light = select(light, 0.0, lower < 0.5);
    light = select(light, 0.0, upper < 0.15);
    light = select(light, 1.0, lower < 0.15);
    let seam = min(abs(upper - 0.5), abs(lower - 0.5));
    return (light * 0.55 + line(seam, 0.05) * 0.2) * (1.0 - smoothstep(0.96, 1.0, r)) + line(r - 0.97, 0.05);
}

// The eight trigrams around it: three bars to a side, whole or broken.
fn trigrams(p: vec2<f32>) -> f32 {
    let r = length(p);
    let turn = atan2(p.y, p.x) / TAU * 8.0;
    let side = floor(turn + 0.5);
    let off = (turn - side) / 8.0 * TAU * r;
    let which = u32(((side % 8.0) + 8.0) % 8.0);
    // The order they stand in around the circle, by which bars are whole.
    let order = array<u32, 8>(7u, 3u, 5u, 1u, 0u, 4u, 2u, 6u);
    var shown = 0.0;
    for (var bar = 0u; bar < 3u; bar++) {
        let at = 0.60 + f32(bar) * 0.055;
        let whole = ((order[which] >> bar) & 1u) == 1u;
        let long = 1.0 - smoothstep(0.125, 0.135, abs(off));
        let gap = select(smoothstep(0.018, 0.028, abs(off)), 1.0, whole);
        shown = max(shown, line(r - at, 0.024) * long * gap);
    }
    return shown;
}

fn sigil(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let p = uv * 2.0 - 1.0;
    let r = length(p);
    let slow = globals.time * 0.5;
    var shown = line(r - 0.95, 0.018) + 0.6 * line(r - 0.90, 0.010) + 0.7 * line(r - 0.80, 0.012) + 0.6 * line(r - 0.53, 0.012);
    if qi.shape.z < 1.0 {
        shown += trigrams(turned(p, slow));
        shown += taiji(turned(p, -slow * 2.4) / 0.42);
    } else {
        // A lotus: two rounds of eight petals.
        for (var round = 0; round < 2; round++) {
            let q = turned(p, slow * (1.0 - 2.0 * f32(round)));
            let around = atan2(q.y, q.x) / TAU * 8.0;
            let petal = abs(fract(around) - 0.5) * 2.0;
            let reach = 0.28 + 0.25 * f32(round) + 0.24 * pow(1.0 - petal, 0.6);
            shown += line(r - reach, 0.022) + 0.22 * (1.0 - smoothstep(reach - 0.02, reach, r)) * smoothstep(reach - 0.22, reach, r);
        }
        shown += line(r - 0.12, 0.02);
    }
    // Ticks between the outer rings.
    let tick = abs(fract(atan2(p.y, p.x) / TAU * 72.0 + slow) - 0.5);
    shown += 0.5 * step(0.38, tick) * step(0.81, r) * step(r, 0.89);
    // Spreads from the middle, then burns away.
    let through = qi.shape.y;
    let spread = 1.0 - smoothstep(through * 7.0 - 0.15, through * 7.0, r);
    let left = smoothstep(through * 1.3 - 0.45, through * 1.3 - 0.25, clouds(p * 5.0) + 0.05);
    let wave = pow(max(0.0, 1.0 - abs(r - through * 7.0) * 6.0), 2.0) * step(r, 1.0);
    let haze = (1.0 - smoothstep(0.0, 1.0, r)) * 0.10;
    let light = (glow * (shown + haze) + qi.hot.rgb * shown * shown * 0.28) * spread * left + qi.hot.rgb * wave * 0.45;
    return lit(light * power, (shown * 0.35 + (1.0 - smoothstep(0.7, 1.0, r)) * 0.35) * spread * left * power);
}

// Air pushed outwards along the ground.
fn shock(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let p = uv * 2.0 - 1.0;
    let r = length(p);
    let way = p / max(r, 0.001);
    let torn = clouds(way * 3.5 + vec2(qi.shape.z, r * 2.0 - globals.time));
    let left = 1.0 - qi.shape.y;
    let front = smoothstep(0.93, 0.90, r) * smoothstep(0.90 - 0.55 * (0.35 + torn * 0.65) * left - 0.04, 0.92, r);
    let light = glow * front * (0.3 + torn) + qi.hot.rgb * pow(front, 5.0) * 0.9;
    return lit(light * left * power, front * left * 0.25 * power);
}

// A wound in the ground, X across it and Y along it. Cools from white to black.
fn crack(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let along = uv.y * 14.0;
    let bent = (noise(vec2(along, qi.shape.z)) - 0.5) * 0.30 + (noise(vec2(along * 3.7, 4.0)) - 0.5) * 0.12;
    let off = abs(uv.x * 2.0 - 1.0 - bent);
    let ends = smoothstep(0.0, 0.04, uv.y) * (1.0 - smoothstep(0.8, 1.0, uv.y));
    let opened = 1.0 - smoothstep(qi.shape.y * 30.0 - 0.1, qi.shape.y * 30.0, uv.y);
    let wide = (0.10 + 0.13 * noise(vec2(along * 1.9, 9.0))) * ends;
    // Side cracks leaving it.
    let twig = line(fract(along * 0.7 + off * 1.6) - 0.5, 0.06) * (1.0 - smoothstep(0.1, 0.75, off)) * noise(vec2(floor(along * 0.7 + off * 1.6), 2.0));
    let open = max(1.0 - smoothstep(wide * 0.75, wide + 0.02, off), twig * ends * 0.8) * opened;
    let burnt = (1.0 - smoothstep(0.1, 0.85, off + clouds(uv * vec2(4.0, 30.0)) * 0.45)) * ends * opened;
    let heat = pow(1.0 - qi.shape.y, 2.5);
    let going = 1.0 - smoothstep(0.75, 1.0, qi.shape.y);
    let light = (qi.hot.rgb * open * heat * heat + glow * (open + burnt * 0.35) * heat) * power;
    return lit(light, max(open * 0.92, burnt * 0.55) * going);
}

// Light bursting from a point, drawn facing the eye.
fn flare(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let p = uv * 2.0 - 1.0;
    let r = length(p);
    let turn = atan2(p.y, p.x);
    let left = 1.0 - qi.shape.y;
    let rays = pow(noise(vec2(turn * 4.5 + qi.shape.z * 9.0, qi.shape.z)), 3.0);
    let core = exp(-r * 9.0 / max(left, 0.05));
    let star = rays * exp(-r * 3.2) * smoothstep(1.0, 0.4, r);
    return lit((qi.hot.rgb * core * 1.6 + glow * (star * 2.4 + core)) * left * power, core * 0.2 * left);
}

// The line a cut leaves in the air for an instant, X along it.
fn gash(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let p = uv * 2.0 - 1.0;
    let left = 1.0 - qi.shape.y;
    let taper = (1.0 - p.x * p.x) * smoothstep(-1.0, -1.0 + 0.4, p.x - qi.shape.y * 1.6 + 0.8);
    let thin = max(taper * left, 0.001);
    let core = 1.0 - smoothstep(0.0, 0.16 * thin, abs(p.y));
    let halo = exp(-abs(p.y) * 7.0 / thin) * taper;
    return lit((qi.hot.rgb * core * 1.7 + glow * halo * 1.2) * power, (core + halo * 0.3) * left * 0.5);
}

// Qi pouring upwards around a body. X goes around, Y up.
fn aura(uv: vec2<f32>, glow: vec3<f32>, power: f32) -> vec4<f32> {
    let around = vec2(cos(uv.x * TAU), sin(uv.x * TAU)) * 2.2;
    let tongues = clouds(vec2(around.x + qi.shape.z, around.y + uv.y * 1.2 - globals.time * 3.4))
        * clouds(vec2(around.y * 1.7, around.x * 1.7 + uv.y * 2.0 - globals.time * 5.0)) * 2.2;
    let come = smoothstep(0.0, 0.15, qi.shape.y) * (1.0 - smoothstep(0.7, 1.0, qi.shape.y));
    // Rises out of the ground without a hard edge.
    let root = smoothstep(0.0, 0.22, uv.y);
    let flame = smoothstep(uv.y * 1.0, uv.y * 1.0 + 0.35, tongues) * (1.0 - uv.y) * root;
    return lit((glow * flame * 0.8 + qi.hot.rgb * pow(flame, 4.0) * 0.5) * come * power, flame * come * 0.12);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = vec2<f32>(0.0);
    var glow = qi.glow.rgb;
    var power = qi.shape.w;
    @if(VERTEX_UVS_A) {
        // Edges of a triangle can reach a hair beyond.
        uv = clamp(in.uv, vec2(0.0), vec2(1.0));
    }
    @if(VERTEX_COLORS) {
        glow *= in.color.rgb;
        power *= in.color.a;
    }
    switch u32(qi.shape.x) {
        case 0u: { return slash(uv, glow, power); }
        case 1u: { return crescent(uv, glow, power); }
        case 2u: { return streak(uv, glow, power); }
        case 3u: { return body(in, uv, glow, power); }
        case 4u: { return sigil(uv, glow, power); }
        case 5u: { return shock(uv, glow, power); }
        case 6u: { return crack(uv, glow, power); }
        case 7u: { return flare(uv, glow, power); }
        case 8u: { return gash(uv, glow, power); }
        default: { return aura(uv, glow, power); }
    }
}
