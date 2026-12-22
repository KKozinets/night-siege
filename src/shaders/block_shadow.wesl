// Тень дырявых блоков: лист и прут отбрасывают тень, просвет между ними — нет.
import bevy_pbr::prepass::io::VertexOutput;
@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colors: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colors_sampler: sampler;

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
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    cut(in.uv, in.color.a);
}
