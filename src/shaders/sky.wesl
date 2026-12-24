// Небо: переход от горизонта к зениту, солнце, луна, звёзды и облака.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
};

@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};

import night_siege::shaders::heaven::{Sky, dome, overcast, hash2, noise2};
@if(GRAND) import night_siege::shaders::heaven::{Air, veil, chart, adrift};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

@if(GRAND)
/// То, что есть только у неба набора «Предельное». Поля те же, что у `Vault` в sky.rs.
struct Vault {
    /// x, y: какие слои карты облаков показывать, z, w: когда начался переход между ними и сколько он длится.
    band: vec4<f32>,
    /// x, y: когда сняты слои, z, w: ветер, м/с.
    wind: vec4<f32>,
    /// Воздух, как в heaven.wesl: дымка, слой, верх слоя, начало; потом дальность, сила туч.
    air: vec4<f32>,
    more: vec4<f32>,
    /// Молния: откуда светит, w — сила. И зарница за горизонтом.
    bolt: vec4<f32>,
    sheet: vec4<f32>,
    /// Свет на облаках: солнце или луна. w — диск луны, косинус его края.
    beam: vec4<f32>,
    /// Направление, откуда солнце освещает луну, w — сколько Млечного Пути видно.
    phase: vec4<f32>,
}
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> vault: Vault;
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(2) var clouds: texture_2d_array<f32>;
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(3) var clouds_sampler: sampler;

@if(GRAND)
/// Звёзды одной величины: n клеток на грань куба, редкость и яркость.
fn stars(uv: vec2<f32>, n: f32, rare: f32, power: f32, time: f32) -> vec3<f32> {
    let g = floor(uv * n);
    let h = hash2(g + n);
    if h < rare {
        return vec3(0.0);
    }
    let at = fract(uv * n) - 0.5 - (vec2(hash2(g + 3.0), hash2(g + 7.0)) - 0.5) * 0.7;
    // Радиус по точкам экрана: звезда не мерцает от поворота головы.
    let size = max(length(fwidth(uv)) * n * 0.62, 0.02);
    let k = (h - rare) / (1.0 - rare);
    let glow = exp(-dot(at, at) / (size * size)) * (0.25 + 1.5 * k * k * k);
    let twinkle = 0.82 + 0.18 * sin(time * (1.5 + 3.0 * fract(h * 77.0)) + h * 900.0);
    let hue = mix(vec3(1.0, 0.80, 0.62), vec3(0.72, 0.84, 1.0), smoothstep(0.1, 0.6, fract(h * 531.0)));
    return hue * glow * twinkle * power;
}
@if(GRAND)
fn fog_noise(p: vec2<f32>) -> f32 {
    return noise2(p) * 0.5 + noise2(p * 2.1 + 9.0) * 0.27 + noise2(p * 4.3 + 3.0) * 0.15 + noise2(p * 9.1) * 0.08;
}
@if(GRAND)
fn night(d: vec3<f32>, time: f32) -> vec3<f32> {
    let a = abs(d);
    var uv = d.xz / a.y;
    if a.x > a.y && a.x > a.z {
        uv = d.yz / a.x + 5.0;
    } else if a.z > a.y {
        uv = d.xy / a.z + 11.0;
    }
    // Млечный Путь: наклонная полоса с пылевыми рукавами посередине.
    let pole = normalize(vec3(0.62, 0.46, -0.63));
    let off = dot(d, pole);
    let along = normalize(d - pole * off);
    let u = vec2(atan2(dot(along, cross(pole, vec3(0.0, 1.0, 0.0))), dot(along, normalize(vec3(0.0, 1.0, 0.0) - pole * pole.y))), off);
    let core = 0.55 + 0.45 * cos(u.x - 0.5);
    let wide = exp(-off * off * 26.0);
    let smoke = fog_noise(u * vec2(5.0, 11.0) + 3.0);
    let lane = smoothstep(0.36, 0.62, fog_noise(u * vec2(3.4, 15.0) + 21.0)) * exp(-off * off * 150.0);
    let milk = wide * (0.35 + 1.1 * smoke * smoke) * (1.0 - 0.85 * lane) * core;
    var c = mix(vec3(0.0075, 0.0085, 0.0125), vec3(0.0150, 0.0118, 0.0095), smoothstep(0.6, 1.0, core) * wide) * milk * vault.phase.w;
    c += stars(uv, 46.0, 0.955, 0.95, time) + stars(uv, 97.0, 0.90, 0.17, time) + stars(uv, 210.0, 0.82 - 0.25 * wide, 0.045 + 0.05 * milk, time);
    return c;
}
@if(GRAND)
/// Луна с фазой: шар, который освещён со стороны солнца, и ореол вокруг.
fn moon(d: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let m = dot(d, sky.moon.xyz);
    var out = c;
    let rim = vault.beam.w;
    if m > 0.9 {
        let sine = sqrt(1.0 - rim * rim);
        let right = normalize(cross(vec3(0.0, 1.0, 0.0), sky.moon.xyz));
        let up = cross(sky.moon.xyz, right);
        let p = vec2(dot(d, right), dot(d, up)) / sine;
        let r = length(p);
        let edge = 1.0 - smoothstep(0.96, 1.02, r);
        if edge > 0.0 {
            let n = vec3(p, sqrt(max(1.0 - r * r, 0.0)));
            let lit = smoothstep(-0.06, 0.22, dot(n, vault.phase.xyz));
            // Моря крупные и размытые, кратеры мелкие и светлые.
            let q = p * 1.7 + 4.0;
            let sea = smoothstep(0.44, 0.60, noise2(q) * 0.6 + noise2(q * 2.3 + 7.0) * 0.3 + noise2(q * 6.0) * 0.1);
            let rock = 0.92 + 0.16 * noise2(p * 13.0 + 20.0);
            out = mix(out, vec3(1.0, 0.96, 0.88) * (lit * mix(1.0, 0.52, sea) * rock * 1.75 + 0.012) * sky.moon.w + out * (1.0 - lit) * 0.5, edge);
        }
    }
    let q = max(m, 0.0);
    let full = 0.35 + 0.65 * saturate(vault.phase.z);
    return out + vec3(0.62, 0.72, 0.92) * (pow(q, 1800.0) * 0.16 + pow(q, 190.0) * 0.035 + pow(q, 14.0) * 0.006) * sky.moon.w * full;
}
@if(GRAND)
fn grand(d: vec3<f32>) -> vec3<f32> {
    let time = globals.time;
    var c = dome(d, sky);
    let s = max(dot(d, sky.sun.xyz), 0.0);
    // Диск солнца меньше прежнего, зато с венцом.
    c += sky.glow.rgb * (smoothstep(0.99985, 0.99990, s) * 26.0 + pow(s, 2600.0) * 1.6 + pow(s, 420.0) * 0.35) * sky.sun.w;
    if sky.glow.w > 0.0 && d.y > 0.0 {
        c += night(d, time) * sky.glow.w * smoothstep(0.0, 0.22, d.y);
    }
    if sky.moon.w > 0.0 {
        c = moon(d, c);
    }
    if d.y > 0.001 {
        let k = saturate((time - vault.band.z) / max(vault.band.w, 0.001));
        let a = textureSampleLevel(clouds, clouds_sampler, chart(adrift(d, vault.wind.zw * (time - vault.wind.x))), i32(vault.band.x), 0.0);
        let b = textureSampleLevel(clouds, clouds_sampler, chart(adrift(d, vault.wind.zw * (time - vault.wind.y))), i32(vault.band.y), 0.0);
        let m = mix(a, b, k);
        let gray = vault.more.y;
        let above = mix(sky.horizon.rgb, sky.zenith.rgb, 0.35);
        let shade = mix(above * 0.92, above * 1.12, gray);
        var body = vault.beam.rgb * m.r + shade * m.g;
        // Отсвет молнии идёт изнутри тучи и гаснет в стороне от неё.
        let near = 0.12 + 0.88 * pow(saturate(dot(d, vault.bolt.xyz) * 0.5 + 0.5), 5.0);
        body += vec3(0.62, 0.70, 1.0) * m.b * (vault.bolt.w * near * 2.6 + vault.sheet.w * pow(saturate(dot(d, vault.sheet.xyz)), 26.0) * 2.2);
        // Дальние облака тонут в той же дымке, что и дома.
        let far = exp(-d.y * mix(13.0, 7.0, gray)) * 0.75;
        body = mix(body, dome(d, sky) * (1.0 - m.a), far);
        c = c * m.a + body;
    }
    // Туман у земли закрывает низ неба так же, как дома.
    let eye = view.world_position.xyz;
    let air = Air(vault.air.x, vault.air.y, vault.air.z, vault.air.w, 1.0e6);
    if d.y < 0.0 {
        return dome(d, sky);
    }
    return veil(c, eye, eye + d * 900.0, air, sky, time);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
    @if(GRAND) {
        return vec4(grand(d), 1.0);
    }
    var c = dome(d, sky);
    // Диск солнца.
    let s = max(dot(d, sky.sun.xyz), 0.0);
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
    let spots = 0.75 + 0.25 * noise2(d.xy * 90.0);
    c += vec3(0.75, 0.82, 0.95) * (smoothstep(0.99955, 0.9997, m) * 1.6 * spots + pow(m, 300.0) * 0.12) * sky.moon.w;

    c = overcast(c, d, sky, globals.time, i32(sky.zenith.w));
    var out = vec4(c, 1.0);
    // Без широкого диапазона яркость сжимает сам шейдер, как у остальных.
    @if(TONEMAP_IN_SHADER)
    out = tone_mapping(out, view.color_grading);
    @if(TONEMAP_IN_SHADER && DEBAND_DITHER)
    out = vec4(pow(pow(max(out.rgb, vec3(0.0)), vec3(1.0 / 2.2)) + screen_space_dither(in.position.xy), vec3(2.2)), 1.0);
    return out;
}
