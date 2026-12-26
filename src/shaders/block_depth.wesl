// Глубина, нормали и движение блоков до основного рисования, и тени: лист и прут отбрасывают тень, просвет между ними — нет.
import bevy_pbr::{
    prepass::{
        bindings::previous_view_uniforms,
        io::{Vertex, VertexOutput, decompress_vertex},
    },
    render::{
        mesh_functions,
        mesh_view_bindings::view,
        view_transformations::position_world_to_clip,
    },
};
@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
import bevy_render::globals::Globals;

@group(0) @binding(1) var<uniform> globals: Globals;
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colors: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colors_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> special: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> more: vec4<f32>;

fn sway(p: vec3<f32>, layer: f32, v: f32, time: f32) -> vec3<f32> {
    var k = 0.0;
    if layer > more.x - 0.5 {
        k = 0.045;
        if layer < more.x + 0.5 {
            k = 0.16 * (1.0 - v);
        }
    } else if abs(layer - special.w) < 0.5 {
        k = 0.10 * (1.0 - v);
    }
    let gust = 0.6 + 0.4 * sin(time * 0.37 + p.x * 0.05 + p.z * 0.03);
    let a = time * 1.7 + p.x * 0.55 + p.z * 0.35 + p.y * 0.4;
    return p + vec3(sin(a) + 0.35 * sin(a * 2.7 + p.z), 0.25 * sin(a * 1.3 + p.x), 0.6 * cos(a * 0.9 + p.x * 0.7)) * k * gust;
}

/// Лист, чья тень в кадр не попадёт, прижимается к границе видимого. Границы идут вдоль света (`shade.rs`), поэтому на карте теней от
/// него остаётся полоска без площади. Запас больше самого листа: у листа, который виден хоть краем, все углы на месте.
fn trim(p: vec3<f32>) -> vec3<f32> {
    var q = p;
    for (var i = 0; i < 6; i += 1) {
        // Место 4 занято ближней плоскостью, она отодвинута в бесконечность.
        if i != 4 {
            let side = view.frustum[i];
            q -= side.xyz * min(dot(side.xyz, q) + side.w + 3.0, 0.0);
        }
    }
    return q;
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(packed, packed.instance_index);
    let world = mesh_functions::get_world_from_local(packed.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(world, vec4<f32>(v.position, 1.0));
    out.world_position = vec4(sway(p.xyz, round(v.color.a * 255.0), v.uv.y, globals.time), 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    // Прямые лучи — только у солнца и луны.
    if view.clip_from_view[3][3] == 1.0 && round(v.color.a * 255.0) > more.x + 0.5 {
        out.position = position_world_to_clip(trim(out.world_position.xyz));
    }
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
    out.uv = v.uv;
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    out.color = v.color;
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4(sway(p.xyz, round(v.color.a * 255.0), v.uv.y, globals.time - globals.delta_time), 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

fn cut(uv: vec2<f32>, layer: f32) {
    if textureSample(colors, colors_sampler, uv, i32(round(layer * 255.0))).a < 0.5 {
        discard;
    }
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut(in.uv, in.color.a);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(in.world_normal * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS) {
    let now = view.unjittered_clip_from_world * in.world_position;
    let was = previous_view_uniforms.unjittered_clip_from_world * in.previous_world_position;
    out.motion_vector = (now.xy / now.w - was.xy / was.w) * vec2(0.5, -0.5);
}
    return out;
}
@else
/// Тень листвы. Восемь выборок под острым углом, как для глаз, здесь не нужны: край тени всё равно размыт.
@fragment
fn fragment(in: VertexOutput) {
    let side = vec2<f32>(textureDimensions(colors));
    let a = dpdx(in.uv) * side;
    let b = dpdy(in.uv) * side;
    let level = 0.25 * log2(max(dot(a, a) * dot(b, b), 0.0001));
    if textureSampleLevel(colors, colors_sampler, in.uv, i32(round(in.color.a * 255.0)), level).a < 0.5 {
        discard;
    }
}
