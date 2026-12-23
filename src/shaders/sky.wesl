// Небо: переход от горизонта к зениту, солнце, луна, звёзды и облака.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
};

@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};

struct Sky {
    /// w — сколько слоёв шума в облаках.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    /// Направление на солнце и на луну, w — яркость.
    sun: vec4<f32>,
    moon: vec4<f32>,
    /// Цвет солнца, w — сколько звёзд видно.
    glow: vec4<f32>,
    /// Сколько неба закрыли тучи и насколько густ туман.
    air: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(vec3(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), t.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), t.x), t.y);
}
fn clouds(p: vec2<f32>) -> f32 {
    var q = p;
    var sum = 0.0;
    var k = 0.5;
    let count = i32(sky.zenith.w);
    for (var i = 0; i < count; i++) {
        sum += noise(q) * k;
        q = q * 2.03 + vec2(17.0, 9.0);
        k *= 0.5;
    }
    // Меньше слоёв — та же средняя густота.
    return sum * 0.96875 / (1.0 - 2.0 * k);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
    let h = max(d.y, 0.0);
    var c = mix(sky.horizon.rgb, sky.zenith.rgb, pow(h, 0.5));

    // Зарево вокруг солнца и диск.
    let s = max(dot(d, sky.sun.xyz), 0.0);
    c += sky.glow.rgb * (pow(s, 6.0) * 0.12 + pow(s, 64.0) * 0.35) * sky.sun.w;
    c += sky.glow.rgb * smoothstep(0.9994, 0.9997, s) * 30.0 * sky.sun.w;

    // Звёзды в клетках на кубе направлений.
    let a = abs(d);
    var uv = d.xz / a.y;
    if a.x > a.y && a.x > a.z {
        uv = d.yz / a.x + 5.0;
    } else if a.z > a.y {
        uv = d.xy / a.z + 11.0;
    }
    let g = floor(uv * 90.0);
    let star = hash2(g);
    let at = fract(uv * 90.0) - 0.5 - (vec2(hash2(g + 3.0), hash2(g + 7.0)) - 0.5) * 0.6;
    let shine = smoothstep(0.985, 1.0, star) * smoothstep(0.12, 0.0, length(at)) * (0.7 + 0.3 * sin(globals.time * 2.0 + star * 900.0));
    c += vec3(0.8, 0.88, 1.0) * shine * sky.glow.w * smoothstep(0.02, 0.2, d.y) * 0.8;

    let m = max(dot(d, sky.moon.xyz), 0.0);
    let spots = 0.75 + 0.25 * noise(d.xy * 90.0);
    c += vec3(0.75, 0.82, 0.95) * (smoothstep(0.99955, 0.9997, m) * 1.6 * spots + pow(m, 300.0) * 0.12) * sky.moon.w;

    // Рваные облака, снизу подсвечены солнцем.
    if d.y > 0.02 {
        let p = d.xz / (d.y + 0.12) * 1.3 + vec2(globals.time * 0.004, 0.0);
        let k = smoothstep(0.48 - 0.5 * sky.air.x, 0.72 - 0.3 * sky.air.x, clouds(p)) * smoothstep(0.02, 0.22, d.y) * (1.0 - sky.air.y);
        let lit = mix(sky.horizon.rgb * 0.9, sky.horizon.rgb * 1.25 + sky.glow.rgb * 0.12 * sky.sun.w, smoothstep(0.75, 0.5, clouds(p + sky.sun.xz * 0.15)));
        // Дождевая туча темнее и ровнее летнего облака.
        let heavy = mix(sky.zenith.rgb * 0.72, sky.horizon.rgb * 0.95, smoothstep(0.35, 0.7, clouds(p * 0.6 + 4.0)));
        c = mix(c, mix(lit, heavy, sky.air.x), k * mix(0.8, 1.0, sky.air.x));
    }
    var out = vec4(c, 1.0);
    // Без широкого диапазона яркость сжимает сам шейдер, как у остальных.
    @if(TONEMAP_IN_SHADER)
    out = tone_mapping(out, view.color_grading);
    @if(TONEMAP_IN_SHADER && DEBAND_DITHER)
    out = vec4(pow(pow(max(out.rgb, vec3(0.0)), vec3(1.0 / 2.2)) + screen_space_dither(in.position.xy), vec3(2.2)), 1.0);
    return out;
}
