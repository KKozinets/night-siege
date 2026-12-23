// Небо: переход от горизонта к зениту, солнце, луна, звёзды и облака.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
};

@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};

import night_siege::shaders::heaven::{Sky, dome, overcast, hash2, noise2};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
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
