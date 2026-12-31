// Лужи, мокрый асфальт и крашеное железо: проход поверх готового города, до воды и стёкол.
// Насколько точка блестит, block.wesl кладёт в непрозрачность кадра: 1 — никак, 0..0.3 — лужа, 0.3..0.5 — железо, 0.6..1 — мокро.
// Мокрый асфальт отражает мутно: его лучи идут в половинный кадр (gloss), тот растягивается вверх и вниз (stretch).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals, depth_prepass_texture, normal_prepass_texture},
    view_transformations::position_ndc_to_world,
};
import night_siege::shaders::{
    heaven::rings,
    trace::{air_now, clearness, cone, frame_sampler, frame_texture, mirror},
};

/// Половинный кадр с мутными отражениями, a — есть ли в точке мокрое.
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var half_texture: texture_2d<f32>;

/// Доля отражения, которой в кадре уже не видно: такой луч не пускаем.
const FAINT: f32 = 0.003;

/// Точка города под этой точкой экрана.
fn place(at: vec2<i32>) -> vec3<f32> {
    let uv = (vec2<f32>(at) + 0.5 - view.main_pass_viewport.xy) / view.main_pass_viewport.zw;
    return position_ndc_to_world(vec3(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), textureLoad(depth_prepass_texture, at, 0)));
}
fn normal(at: vec2<i32>) -> vec3<f32> {
    return normalize(textureLoad(normal_prepass_texture, at, 0).xyz * 2.0 - 1.0);
}
/// Насколько мокрая точка вне луж.
fn damp(a: f32) -> f32 {
    return select(0.0, saturate((1.0 - a) / 0.4), a > 0.55);
}

@fragment
fn gloss(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy) * 2;
    if damp(textureLoad(frame_texture, at, 0).a) < 0.02 {
        return vec4(0.0);
    }
    let p = place(at);
    let eye = view.world_position.xyz - p;
    let far = length(eye);
    // За пеленой дождя и в тумане отражения всё равно не видно, а луч туда самый длинный.
    if (0.02 + 0.6 * pow(1.0 - saturate(eye.y / far), 4.0)) * clearness(p) < FAINT {
        return vec4(0.0);
    }
    var r = reflect(-eye / far, vec3(0.0, 1.0, 0.0));
    r.y = max(r.y, 0.004);
    return vec4(min(mirror(p + vec3(0.0, 0.03, 0.0), normalize(r), cone() * far * 2.0, 0.03, 64), vec3(8.0)), 1.0);
}

@fragment
fn stretch(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(half_texture));
    let own = textureLoad(half_texture, vec2<i32>(in.position.xy), 0);
    if own.a < 0.5 {
        return vec4(0.0);
    }
    // Мутность зеркала 0,1 радиана в половинных точках, шаг не больше 4.
    let step = min(0.1 / (cone() * 2.0) / 9.0, 4.5);
    var sum = own;
    for (var i = 1; i <= 9; i++) {
        let k = exp(-f32(i * i) * 0.04);
        let to = vec2(0.0, f32(i) * step);
        sum += textureSampleLevel(half_texture, frame_sampler, (in.position.xy + to) / size, 0.0) * k;
        sum += textureSampleLevel(half_texture, frame_sampler, (in.position.xy - to) / size, 0.0) * k;
    }
    return vec4(sum.rgb / sum.a, 1.0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let was = textureLoad(frame_texture, at, 0);
    if was.a > 0.995 {
        return vec4(was.rgb, 1.0);
    }
    let p = place(at);
    let eye = view.world_position.xyz - p;
    let far = length(eye);
    let v = eye / far;
    var n = normal(at);
    let nv = max(dot(n, v), 0.0);
    let clear = clearness(p);
    let wet = damp(was.a);
    if wet > 0.0 {
        let size = vec2<f32>(textureDimensions(half_texture));
        var sum = vec4(0.0);
        for (var x = -1; x <= 1; x++) {
            for (var y = -1; y <= 1; y++) {
                sum += textureSampleLevel(half_texture, frame_sampler, (in.position.xy * 0.5 + vec2(f32(x) * 1.3, f32(y) * 1.5)) / size, 0.0);
            }
        }
        let edge = (0.02 + 0.6 * pow(1.0 - nv, 4.0)) * wet;
        return vec4(mix(was.rgb, sum.rgb / max(sum.a, 0.01), edge * clear * step(0.01, sum.a)), 1.0);
    }
    if was.a > 0.3 {
        // Краска и стекло машин.
        let shine = saturate((0.5 - was.a) / 0.2);
        let part = (0.05 + 0.75 * pow(1.0 - nv, 4.0)) * shine * clear;
        if part < FAINT {
            return vec4(was.rgb, 1.0);
        }
        let r = reflect(-v, n);
        let c = mirror(p + n * 0.06, r, cone() * far, 0.008, 56);
        return vec4(mix(was.rgb, c, part), 1.0);
    }
    let pool = 1.0 - was.a / 0.3;
    let air = air_now();
    if air.z > 0.0 && far < 30.0 {
        let slope = rings(p.xz, globals.time, air.z, 2) * 0.30 * (1.0 - smoothstep(10.0, 30.0, far));
        n = normalize(n + vec3(-slope.x, 0.0, -slope.y));
    }
    // Вода на тёмном асфальте: зеркало заметнее, чем у глубокой воды, и под ногами.
    let edge = (0.05 + 0.95 * pow(1.0 - max(dot(n, v), 0.0), 3.6)) * pool;
    if edge * clear < FAINT {
        return vec4(was.rgb, 1.0);
    }
    var r = reflect(-v, n);
    r.y = max(r.y, 0.002);
    let c = mirror(p + vec3(0.0, 0.02, 0.0), normalize(r), cone() * far, 0.0, 80);
    return vec4(mix(was.rgb, c, edge * clear), 1.0);
}
