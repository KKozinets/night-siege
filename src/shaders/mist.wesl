// Свет в воздухе: лучи солнца сквозь листву и окна, фонарик и фары в тумане, завеса дождя вдали.
// Считается в половину размера, потом сглаживается и прибавляется к картинке. Сам туман кладут материалы, см. veil.
import bevy_pbr::render::mesh_view_bindings::{view, lights};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadow_sampling::sample_shadow_map_hardware;
import bevy_pbr::render::shadows::{get_cascade_index, world_to_directional_light_local};
import night_siege::shaders::heaven::{Air, murk, mound, hem, noise2, hash2};

/// Источник с конусом: фонарик, фара.
struct Lamp {
    /// w — дальность.
    at: vec4<f32>,
    /// w — косинус края.
    way: vec4<f32>,
    /// w — косинус яркой середины.
    color: vec4<f32>,
}
struct Mist {
    /// Дымка, слой, верх слоя, начало тумана.
    air: vec4<f32>,
    /// Сколько пыли в воздухе, время, дождь, сколько источников.
    more: vec4<f32>,
    /// Цвет завесы дождя, w — сторона карты крыш.
    rain: vec4<f32>,
    /// Ветер, м/с; z — сколько луча солнца показывать.
    wind: vec4<f32>,
    lamps: array<Lamp, 4>,
}
@group(1) @binding(0) var<uniform> mist: Mist;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var noise: texture_3d<f32>;
@group(1) @binding(3) var noise_sampler: sampler;
/// Высота крыши над каждой клеткой вокруг глаз: r — для дождя, g — для тумана, без листвы.
@group(1) @binding(4) var roofs: texture_2d<f32>;
@group(1) @binding(5) var source: texture_2d<f32>;

const STEPS: i32 = 20;
const FAR: f32 = 110.0;

/// Направление взгляда через точку экрана и глубина на ней, м. Небо — очень далеко.
fn ray(px: vec2<i32>) -> vec4<f32> {
    let size = view.main_pass_viewport.zw;
    let ndc = ((vec2<f32>(px) + 0.5) / size * 2.0 - 1.0) * vec2(1.0, -1.0);
    let z = textureLoad(depth, px, 0);
    let p = view.world_from_clip * vec4(ndc, max(z, 0.0000001), 1.0);
    let v = p.xyz / p.w - view.world_position.xyz;
    let far = length(v);
    return vec4(v / far, select(far, 4000.0, z <= 0.0));
}
fn roof(p: vec3<f32>) -> vec2<f32> {
    let side = i32(mist.rain.w);
    if any(abs(p.xz - view.world_position.xz) > vec2(mist.rain.w * 0.5 - 1.0)) {
        return vec2(0.0);
    }
    let c = vec2<i32>(floor(p.xz));
    return textureLoad(roofs, ((c % side) + side) % side, 0).rg;
}
/// Густота тумана в точке: тот же слой, что в veil, но с клубами.
fn thick(p: vec3<f32>, time: f32) -> f32 {
    var k = mist.air.x * exp(-max(p.y - 9.0, 0.0) / 90.0);
    if mist.air.y > 0.00005 {
        let soft = hem(mist.air.z);
        let top = mist.air.z + mound(p.xz, time) * soft * 1.7;
        let puff = textureSampleLevel(noise, noise_sampler, vec3(p.x + mist.wind.x * time * 0.35, p.y * 1.6, p.z + mist.wind.y * time * 0.35) / 23.0, 0.0).r;
        k += mist.air.y / (1.0 + exp(clamp((p.y - top) / soft, -30.0, 30.0))) * smoothstep(0.18, 0.86, puff) * 1.9;
    }
    return k;
}
fn sunny(p: vec3<f32>, z: f32) -> f32 {
    if lights.n_directional_lights == 0u {
        return 0.0;
    }
    if (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 0.0;
    }
    let k = get_cascade_index(0u, z);
    let at = world_to_directional_light_local(0u, k, vec4(p, 1.0));
    if at.w == 0.0 {
        return 0.0;
    }
    return sample_shadow_map_hardware(at.xy, at.z, i32(lights.directional_lights[0].depth_texture_base_index + k));
}
fn lobe(c: f32, g: f32) -> f32 {
    let k = 1.0 + g * g - 2.0 * g * c;
    return 0.0795775 * (1.0 - g * g) / (k * sqrt(k));
}

@fragment
fn march(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let look = ray(px * 2 + 1);
    let d = look.xyz;
    let eye = view.world_position.xyz;
    let time = mist.more.y;
    let far = min(look.w, FAR);
    // Начала шагов расставлены квадратом 4×4: сглаживание по тому же квадрату убирает узор целиком.
    let cell = vec2<u32>(px) & vec2(3u);
    let mixed = cell.x ^ cell.y;
    let seed = (f32(((mixed & 1u) << 3u) | ((cell.y & 1u) << 2u) | (mixed & 2u) | ((cell.y & 2u) >> 1u)) + 0.5) / 16.0;
    let l = lights.directional_lights[0].direction_to_light;
    let c = dot(d, l);
    let sun = lights.directional_lights[0].color.rgb * view.exposure * mist.wind.z * (lobe(c, 0.68) * 0.8 + 0.2 * lobe(c, 0.0));
    let forward = dot(d, vec3(view.world_from_view[2].xyz));
    var out = vec3(0.0);
    var through = 1.0;
    var was = 0.0;
    for (var i = 0; i < STEPS; i++) {
        // Ближе к глазам шаги короче.
        let k = (f32(i) + 1.0) / f32(STEPS);
        let next = far * k * (0.35 + 0.65 * k);
        let step = next - was;
        let t = was + step * seed;
        was = next;
        let p = eye + d * t;
        let up = roof(p);
        // Под крышей тумана нет, остаётся пыль в луче из окна.
        let free = select(1.0, 0.0, p.y < up.g - 0.2);
        let fog = thick(p, time) * free;
        // В комнате пыль гуще: полосу солнца из окна видно в воздухе.
        let dust = mist.more.x * mix(3.0, 1.0, free) + fog;
        var light = sun * sunny(p, forward * t);
        for (var j = 0; j < i32(mist.more.w); j++) {
            let to = p - mist.lamps[j].at.xyz;
            let r = max(length(to), 0.001);
            if r > mist.lamps[j].at.w {
                continue;
            }
            let cone = smoothstep(mist.lamps[j].way.w, mist.lamps[j].color.w, dot(to / r, mist.lamps[j].way.xyz));
            let fade = 1.0 - pow(r / mist.lamps[j].at.w, 4.0);
            // Обратно к глазам туман рассеивает мало, вперёд — сильно: чужой луч навстречу слепит.
            light += mist.lamps[j].color.rgb * view.exposure * cone * fade * fade / (r * r + 1.2) * lobe(dot(-to / r, d), 0.35) * 0.30;
        }
        let part = exp(-fog * step);
        out += light * dust * step * through;
        through *= part;
    }
    return vec4(min(out, vec3(8.0)), look.w);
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
            let k = exp(-abs(min(s.a, 130.0) - min(mid, 130.0)) / (0.15 + mid * 0.06));
            sum += vec4(s.rgb, 1.0) * k;
        }
    }
    return vec4(sum.rgb / max(sum.a, 0.0001), mid);
}

/// Струи на прозрачной стене вокруг глаз, в r метрах.
fn curtain(d: vec3<f32>, eye: vec3<f32>, r: f32, time: f32) -> f32 {
    let flat = max(length(d.xz), 0.15);
    let t = r / flat;
    let p = eye + d * t;
    let u = atan2(d.x, d.z) * r;
    let y = p.y + time * 15.0;
    let slant = u + p.y * 0.10;
    // Полосы шириной с ладонь, длиной в полметра; порывы гонят их волнами.
    let fine = noise2(vec2(slant * 7.0, y * 0.75)) * noise2(vec2(slant * 17.0 + 5.0, y * 1.3 + 9.0));
    let gust = 0.45 + 0.75 * noise2(vec2(u * 0.05 + time * 0.55, y * 0.018));
    return smoothstep(0.24, 0.80, fine) * gust;
}

@fragment
fn blend(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let look = ray(px);
    let most = vec2<i32>(textureDimensions(source)) - 1;
    let half = (vec2<f32>(px) - 0.5) * 0.5;
    let base = vec2<i32>(floor(half));
    let f = fract(half);
    var sum = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2(i & 1, i >> 1u);
        let s = textureLoad(source, clamp(base + o, vec2(0), most), 0);
        let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
        let k = w * exp(-abs(min(s.a, 130.0) - min(look.w, 130.0)) / (0.1 + look.w * 0.04)) + 0.00001;
        sum += vec4(s.rgb, 1.0) * k;
    }
    var c = sum.rgb / sum.a;
    let rain = mist.more.z;
    if rain > 0.02 {
        let eye = view.world_position.xyz;
        let time = mist.more.y;
        var veil = 0.0;
        for (var i = 0; i < 3; i++) {
            let r = 17.0 + 15.0 * f32(i) + 9.0 * f32(i * i);
            let t = r / max(length(look.xz), 0.15);
            if t < look.w {
                let p = eye + look.xyz * t;
                if p.y > roof(p).r {
                    veil += curtain(look.xyz, eye, r, time) * (0.30 - 0.07 * f32(i));
                }
            }
        }
        c += mist.rain.rgb * veil * rain;
    }
    return vec4(c, 0.0);
}
