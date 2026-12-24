// Лучи солнца в пыли: счёт в половину размера, сглаживание, сложение с картинкой. Яркость та же, что у объёмного тумана Bevy.
import bevy_pbr::render::mesh_view_bindings::{view, lights};
import bevy_pbr::render::shadow_sampling::sample_shadow_map_hardware;
import bevy_pbr::render::shadows::{get_cascade_index, world_to_directional_light_local};

struct Beams {
    lo: vec4<f32>,
    hi: vec4<f32>,
    /// Насколько воздух гасит свет на метр, сколько света отдаёт, вытянутость рассеяния вперёд.
    air: vec4<f32>,
}
@group(1) @binding(0) var<uniform> beams: Beams;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var source: texture_2d<f32>;

const STEPS: i32 = 14;

struct Ray {
    dir: vec3<f32>,
    /// Где луч взгляда входит в пыль и где выходит или упирается в стену, м.
    start: f32,
    end: f32,
    /// До стены. Небо — очень далеко.
    wall: f32,
}
fn ray(px: vec2<i32>) -> Ray {
    let ndc = ((vec2<f32>(px) + 0.5) / view.main_pass_viewport.zw * 2.0 - 1.0) * vec2(1.0, -1.0);
    let z = textureLoad(depth, min(px, vec2<i32>(textureDimensions(depth)) - 1), 0);
    let p = view.world_from_clip * vec4(ndc, max(z, 0.0000001), 1.0);
    let eye = view.world_position.xyz;
    let v = p.xyz / p.w - eye;
    let wall = length(v);
    let dir = v / wall;
    let a = (beams.lo.xyz - eye) / dir;
    let b = (beams.hi.xyz - eye) / dir;
    let near = min(a, b);
    let far = max(a, b);
    let start = max(max(near.x, max(near.y, near.z)), 0.0);
    let seen = select(wall, 4000.0, z <= 0.0);
    return Ray(dir, start, max(min(min(far.x, min(far.y, far.z)), seen), start), seen);
}

@fragment
fn march(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let r = ray(px * 2 + 1);
    let step = (r.end - r.start) / f32(STEPS);
    if step <= 0.0 || lights.n_directional_lights == 0u {
        return vec4(0.0, 0.0, 0.0, r.wall);
    }
    // Начала шагов расставлены квадратом 4×4: сглаживание по такому же квадрату убирает узор целиком.
    let cell = vec2<u32>(px) & vec2(3u);
    let mixed = cell.x ^ cell.y;
    let seed = (f32(((mixed & 1u) << 3u) | ((cell.y & 1u) << 2u) | (mixed & 2u) | ((cell.y & 2u) >> 1u)) + 0.5) / 16.0;
    let forward = -dot(r.dir, view.world_from_view[2].xyz);
    let l = lights.directional_lights[0].direction_to_light;
    let lift = lights.directional_lights[0].shadow_depth_bias * l;
    let fade = exp(-beams.air.x * step);
    var through = pow(fade, seed);
    var lit = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let t = r.start + step * (f32(i) + seed);
        let k = get_cascade_index(0u, -forward * t);
        let p = world_to_directional_light_local(0u, k, vec4(view.world_position.xyz + r.dir * t + lift, 1.0));
        if p.w != 0.0 {
            lit += through * sample_shadow_map_hardware(p.xy, p.z, i32(lights.directional_lights[0].depth_texture_base_index + k));
        }
        through *= fade;
    }
    // Рассеяние Хеньи — Гринштейна: против солнца луч ярче.
    let g = beams.air.z;
    let d = 1.0 + g * g - 2.0 * g * dot(l, r.dir);
    let phase = 0.0795775 * (1.0 - g * g) / (d * sqrt(d));
    return vec4(lights.directional_lights[0].color.rgb * phase * lit * step * beams.air.y * view.exposure, r.wall);
}

fn near(a: f32, b: f32) -> f32 {
    return exp(-abs(min(a, 250.0) - min(b, 250.0)) / (0.15 + b * 0.05));
}

@fragment
fn blur(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let most = vec2<i32>(textureDimensions(source)) - 1;
    let mid = textureLoad(source, px, 0).a;
    var sum = vec4(0.0);
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let s = textureLoad(source, clamp(px + vec2(x, y), vec2(0), most), 0);
            sum += vec4(s.rgb, 1.0) * near(s.a, mid);
        }
    }
    return vec4(sum.rgb / sum.a, mid);
}

@fragment
fn blend(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let r = ray(px);
    let most = vec2<i32>(textureDimensions(source)) - 1;
    let half = (vec2<f32>(px) - 0.5) * 0.5;
    let base = vec2<i32>(floor(half));
    let f = fract(half);
    var sum = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2(i & 1, i >> 1u);
        let s = textureLoad(source, clamp(base + o, vec2(0), most), 0);
        let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
        sum += vec4(s.rgb, 1.0) * (w * near(s.a, r.wall) + 0.00001);
    }
    return vec4(sum.rgb / sum.a, 1.0 - exp(-beams.air.x * (r.end - r.start)));
}
