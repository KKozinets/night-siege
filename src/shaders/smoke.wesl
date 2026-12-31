// Клуб пыли или дыма. Цвет вместе со светом и туманом посчитан на весь клуб сразу и лежит в метке, см. dust.rs: рядом с мотором
// клубы закрывают весь экран в десятки слоёв, и свет по точкам в каждом слое ронял кадр.
import bevy_pbr::render::{
    mesh_view_bindings::{lights, view},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadow_sampling::sample_shadow_map_hardware,
    shadows::{get_cascade_index, world_to_directional_light_local},
    forward_io::Vertex,
    mesh_functions::{get_tag, get_world_from_local, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var blot: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var blot_sampler: sampler;

/// Самая большая яркость в метке, то же число в dust.rs.
const PEAK: f32 = 4.0;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    /// Сколько в цвете от солнца.
    @location(2) @interpolate(flat) beam: f32,
    @location(3) place: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let p = mesh_position_local_to_world(get_world_from_local(v.instance_index), vec4(v.position, 1.0));
    out.position = position_world_to_clip(p.xyz);
    out.uv = v.uv;
    out.place = p;
    let t = get_tag(v.instance_index);
    let c = vec4<f32>(vec4(t, t >> 7u, t >> 14u, t >> 21u) & vec4(127u)) / 127.0;
    out.color = vec4(c.rgb * c.rgb * PEAK, c.a);
    out.beam = f32(t >> 28u) / 15.0;
    return out;
}

/// Доля солнца в точке, одна выборка из карты теней.
fn sunny(p: vec4<f32>) -> f32 {
    if lights.n_directional_lights == 0u || (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 1.0;
    }
    let k = get_cascade_index(0u, dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), p));
    let at = world_to_directional_light_local(0u, k, p);
    if at.w == 0.0 {
        return 1.0;
    }
    return sample_shadow_map_hardware(at.xy, at.z, i32(lights.directional_lights[0].depth_texture_base_index + k));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let k = textureSample(blot, blot_sampler, in.uv);
    var out = vec4(in.color.rgb * k.rgb * (1.0 - in.beam * (1.0 - sunny(in.place))), in.color.a * k.a);
    @if(TONEMAP_IN_SHADER)
    out = tone_mapping(out, view.color_grading);
    @if(TONEMAP_IN_SHADER && DEBAND_DITHER)
    out = vec4(pow(pow(max(out.rgb, vec3(0.0)), vec3(1.0 / 2.2)) + screen_space_dither(in.position.xy), vec3(2.2)), out.a);
    return out;
}
