// Лужи, мокрый асфальт и крашеное железо: проход поверх готового города, до воды и стёкол.
// Насколько точка блестит, block.wesl кладёт в непрозрачность кадра: 1 — никак, до 0.3 — лужа, 0.3..0.5 — железо, 0.6..1 — мокро.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals, depth_prepass_texture, normal_prepass_texture},
    view_transformations::position_ndc_to_world,
};
import night_siege::shaders::{
    heaven::rings,
    trace::{air_now, clearness, cone, frame_texture, mirror},
};

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let was = textureLoad(frame_texture, at, 0);
    if was.a > 0.995 {
        return vec4(was.rgb, 1.0);
    }
    let uv = (in.position.xy - view.main_pass_viewport.xy) / view.main_pass_viewport.zw;
    let p = position_ndc_to_world(vec3(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), textureLoad(depth_prepass_texture, at, 0)));
    let eye = view.world_position.xyz - p;
    let far = length(eye);
    let v = eye / far;
    var n = normalize(textureLoad(normal_prepass_texture, at, 0).xyz * 2.0 - 1.0);
    let pool = saturate(1.0 - was.a / 0.3);
    if pool <= 0.0 {
        return vec4(was.rgb, 1.0);
    }
    let air = air_now();
    if air.z > 0.0 && far < 30.0 {
        let slope = rings(p.xz, globals.time, air.z, 2) * 0.16 * (1.0 - smoothstep(12.0, 30.0, far));
        n = normalize(n + vec3(-slope.x, 0.0, -slope.y));
    }
    let edge = (0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0)) * pool;
    var r = reflect(-v, n);
    r.y = max(r.y, 0.002);
    let c = mirror(p + vec3(0.0, 0.02, 0.0), normalize(r), cone() * far, 80);
    return vec4(mix(was.rgb, c, edge * clearness(far)), 1.0);
}
