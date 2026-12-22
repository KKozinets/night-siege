// Вершины блоков: трава, листва и посевы качаются на ветру. Тот же счёт повторяет block_depth.wesl.
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
};

/// Номера слоёв: water, glass, asphalt, crop.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> special: vec4<f32>;
/// Первый слой, который качается, трава, плитка тротуара, земля под травой.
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

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(packed, packed.instance_index);
    let world = mesh_functions::get_world_from_local(packed.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(world, vec4<f32>(v.position, 1.0));
    out.world_position = vec4(sway(p.xyz, round(v.color.a * 255.0), v.uv.y, globals.time), 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    out.uv = v.uv;
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}
