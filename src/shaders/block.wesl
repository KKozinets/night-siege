// Материал блоков: слой массива текстур, рельеф, свет неба и ламп из вершин. Освещение и туман — стандартные.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{fog, globals},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colors: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colors_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var details: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var details_sampler: sampler;
/// x — номер слоя воды, y — номер слоя стекла.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> special: vec4<f32>;

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.zyx + 31.32);
    return fract((r.x + r.y) * r.z);
}
/// Плавный шум по месту в мире: пятна грязи, которые не повторяются вместе с текстурой.
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), t.x), t.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), t.x), t.y);
    return mix(a, b, t.z);
}
/// Наклон нормали по осям развёртки: вправо и вниз по грани.
fn tilt(n: vec3<f32>, d: vec2<f32>) -> vec3<f32> {
    if abs(n.y) > 0.5 {
        return normalize(n + vec3(d.x, 0.0, d.y));
    }
    return normalize(n + cross(vec3(0.0, 1.0, 0.0), n) * d.x - vec3(0.0, d.y, 0.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let layer = i32(round(in.color.a * 255.0));
    let water = abs(f32(layer) - special.x) < 0.5;
    let glass = abs(f32(layer) - special.y) < 0.5;
    var uv = in.uv;
    if water {
        uv += vec2(globals.time * 0.012, globals.time * 0.008);
    }
    let color = textureSample(colors, colors_sampler, uv, layer);
    let detail = textureSample(details, details_sampler, uv, layer);
    let p = in.world_position.xyz;
    let blot = noise(p * 0.21) * 0.6 + noise(p * 0.83) * 0.4;
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, vec4(color.rgb * (0.78 + 0.44 * blot), color.a));
    pbr.material.perceptual_roughness = clamp(detail.b, 0.06, 1.0);
    pbr.material.reflectance = vec3(0.35);
    pbr.N = tilt(pbr.world_normal, (detail.rg * 2.0 - 1.0) * 1.4);

    // Свет неба гаснет от окна вглубь, углы темнее.
    let sky = in.color.r * 255.0 / 240.0;
    let lamp = in.color.g * 255.0 / 240.0;
    let corner = 0.35 + 0.65 * in.color.b;
    let open = (sky * sky * 0.6 + sky * 0.4) * corner;
    let up = 0.8 + 0.2 * pbr.N.y;
    pbr.diffuse_occlusion = vec3(max(open * up, 0.03));
    pbr.specular_occlusion = open;
    // Свеча и слизь: тёплый свет, уже посчитанный в вершинах. a = 0 — яркость не зависит от экспозиции.
    let warm = vec3(1.0, 0.52, 0.2) * lamp * lamp * 0.9 * corner;
    pbr.material.emissive = vec4(pbr.material.base_color.rgb * (warm + detail.a * vec3(3.0)), 0.0);

    // Стекло и вода отражают небо под острым углом.
    if water || (glass && color.a < 0.7) {
        let edge = pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 4.0);
        let shine = clamp(edge * 0.9 + 0.04, 0.0, 1.0) * sky;
        pbr.material.emissive += vec4(fog.base_color.rgb * shine, 0.0);
        pbr.material.base_color.a = max(pbr.material.base_color.a, shine);
    }

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
