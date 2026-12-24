// Дождь набора «Предельное». Каплю ставит сама видеокарта по её номеру: процессор не трогает ни одной.
// Номера идут подряд: летящие капли, всплески, струйки с карнизов.
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import night_siege::shaders::heaven::hash2;

struct Lamp {
    at: vec4<f32>,
    way: vec4<f32>,
    color: vec4<f32>,
}
/// То же, что `Shower` в storm.rs.
struct Shower {
    /// Цвет капли, w — сколько льёт, 0..1.
    color: vec4<f32>,
    /// Ветер по X и Z, скорость падения, сколько источников.
    wind: vec4<f32>,
    /// Сколько капель, всплесков, струек; сторона карты крыш.
    count: vec4<f32>,
    lamps: array<Lamp, 4>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Shower;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var roofs: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    /// Поперёк и вдоль: −1..1 и 0..1.
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    /// Всплеск: сколько ему от роду, 0..1, и свой номер. Меньше нуля — летящая капля.
    @location(2) @interpolate(flat) age: vec2<f32>,
}

const SIDE: f32 = 46.0;
const TALL: f32 = 26.0;
/// Клеток вокруг глаз, где ищем карнизы.
const RIM: i32 = 60;

fn dice(n: f32, k: f32) -> f32 {
    return hash2(vec2(floor(n / 251.0) + k * 17.0, n % 251.0 + k * 3.7));
}
fn roof(p: vec2<i32>) -> f32 {
    let side = i32(rain.count.w);
    return textureLoad(roofs, ((p % side) + side) % side, 0).r;
}
fn lit(p: vec3<f32>) -> vec3<f32> {
    var c = rain.color.rgb;
    for (var j = 0; j < i32(rain.wind.w); j++) {
        let to = p - rain.lamps[j].at.xyz;
        let r = max(length(to), 0.3);
        let cone = smoothstep(rain.lamps[j].way.w, rain.lamps[j].color.w, dot(to / r, rain.lamps[j].way.xyz));
        c += rain.lamps[j].color.rgb * view.exposure * cone / (r * r + 3.0) * 0.16 * saturate(1.0 - r / rain.lamps[j].at.w);
    }
    return c;
}
fn gone() -> Out {
    return Out(vec4(0.0, 0.0, 0.0, 0.0), vec2(0.0), vec4(0.0), vec2(-1.0));
}

@vertex
fn vertex(@location(0) v: vec3<f32>) -> Out {
    let eye = view.world_position.xyz;
    let time = globals.time;
    var n = v.z;
    let wind = vec3(rain.wind.x, -rain.wind.z, rain.wind.y);
    if n < rain.count.x {
        if dice(n, 1.0) > rain.color.w {
            return gone();
        }
        // Капли живут в коробке, которая повторяется во все стороны, поэтому при шаге игрока не прыгают.
        let quick = 0.86 + 0.28 * dice(n, 2.0);
        let box = vec3(SIDE, TALL, SIDE);
        var p = vec3(dice(n, 3.0), dice(n, 4.0), dice(n, 5.0)) * box + wind * quick * time;
        let mid = eye + vec3(0.0, 5.0, 0.0);
        p = mid + (fract((p - mid) / box) - 0.5) * box;
        if p.y < roof(vec2<i32>(floor(p.xz))) {
            return gone();
        }
        let way = normalize(wind);
        let to = p - eye;
        let far = length(to);
        // Дальше капля тоньше точки экрана: рисуем в точку, но бледнее.
        let pixel = far * 1.3 / view.viewport.w;
        let thick = 0.0032;
        let wide = max(thick, pixel);
        let side = normalize(cross(way, to)) * wide;
        let q = p + side * v.x - way * v.y * (0.42 + 0.45 * dice(n, 6.0));
        let fade = smoothstep(0.7, 2.2, far) * smoothstep(SIDE * 0.5, SIDE * 0.36, length(to.xz)) * (0.35 + 0.65 * thick / wide);
        return Out(view.clip_from_world * vec4(q, 1.0), v.xy, vec4(lit(p), fade * 0.40), vec2(-1.0));
    }
    n -= rain.count.x;
    if n < rain.count.y {
        if dice(n, 1.0) > rain.color.w {
            return gone();
        }
        // Всплеск живёт четверть секунды и каждый раз на новом месте.
        let t = time / (0.20 + 0.10 * dice(n, 2.0)) + dice(n, 3.0) * 7.0;
        let turn = floor(t) % 977.0;
        let age = fract(t);
        let r = 1.0 + 19.0 * pow(dice(n + turn * 13.0, 4.0), 0.75);
        let a = 6.2831853 * dice(n + turn * 13.0, 5.0);
        var p = eye + vec3(cos(a) * r, 0.0, sin(a) * r);
        p.y = roof(vec2<i32>(floor(p.xz)));
        if abs(p.y - eye.y) > 16.0 || p.y < 1.0 {
            return gone();
        }
        let to = p - eye;
        let far = length(to);
        let right = normalize(vec3(-to.z, 0.0, to.x));
        let size = 0.020 + 0.028 * dice(n + turn, 6.0);
        let q = p + right * v.x * size + vec3(0.0, 1.0, 0.0) * (v.y * size * 1.15 + 0.004);
        return Out(view.clip_from_world * vec4(q, 1.0), v.xy, vec4(lit(p), smoothstep(20.0, 12.0, far) * 0.38), vec2(age, dice(n + turn, 7.0)));
    }
    n -= rain.count.y;
    // Струйки: где крыша соседней клетки заметно выше, с её края капает.
    let each = i32(n);
    let k = each % (RIM * RIM);
    let cell = vec2<i32>(floor(eye.xz)) - RIM / 2 + vec2(k % RIM, k / RIM);
    // Номер привязан к клетке мира, а не к месту вокруг глаз.
    let seed = f32(((cell.x * 73 + cell.y * 179 + each / (RIM * RIM) * 911) % 4093 + 4093) % 4093);
    let foot = roof(cell);
    var sides = array<vec2<i32>, 4>(vec2(1, 0), vec2(-1, 0), vec2(0, 1), vec2(0, -1));
    let way = sides[i32(dice(seed, 2.0) * 3.999)];
    let top = roof(cell + way);
    if top - foot < 2.2 || top - foot > 40.0 || dice(seed, 1.0) > rain.color.w {
        return gone();
    }
    let long = 1.1 + 1.3 * dice(seed, 3.0);
    let t = time / long + dice(seed, 4.0);
    let life = fract(t) * long;
    let along = dice(seed + floor(t) % 13.0, 5.0) * 0.12 + dice(seed, 6.0) * 0.88 - 0.5;
    let w = vec2<f32>(way);
    let at = vec2<f32>(cell) + 0.5 + w * 0.44 + w.yx * along;
    // Сначала капля набухает на краю, потом летит всё быстрее.
    let fall = max(life - 0.25, 0.0);
    let y = top - 0.02 - 4.9 * fall * fall;
    if y < foot {
        return gone();
    }
    let p = vec3(at.x, y, at.y);
    let to = p - eye;
    let far = length(to);
    let wide = max(0.007, far * 1.4 / view.viewport.w);
    let q = p + normalize(vec3(-to.z, 0.0, to.x)) * v.x * wide + vec3(0.0, 1.0, 0.0) * v.y * (0.03 + min(fall * 0.55, 0.5));
    return Out(view.clip_from_world * vec4(q, 1.0), v.xy, vec4(lit(p), smoothstep(29.0, 18.0, far) * (0.3 + 0.7 * 0.007 / wide) * 0.9), vec2(-1.0));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var a = in.color.a;
    if in.age.x < 0.0 {
        // Нить прозрачна по краям и к хвосту.
        a *= (1.0 - in.uv.x * in.uv.x) * smoothstep(0.0, 0.12, in.uv.y) * (1.0 - in.uv.y) * 1.4;
    } else {
        // Венец: несколько капелек летят по дугам в стороны, под ними гаснет блин.
        let t = in.age.x;
        var s = 0.0;
        for (var i = 0; i < 5; i++) {
            let h = fract(in.age.y * (7.3 + f32(i) * 5.1));
            let vx = (f32(i) - 2.0) * 0.36 + (h - 0.5) * 0.3;
            let c = vec2(vx * t, (1.3 + 1.6 * h) * t - 2.6 * t * t);
            let d = (in.uv - c) / vec2(0.13, 0.15);
            s = max(s, exp(-dot(d, d) * 1.6));
        }
        let ring = vec2(in.uv.x / (0.25 + 0.65 * t), (in.uv.y - 0.04) / 0.10);
        s = max(s, exp(-dot(ring, ring) * 2.0) * 0.8);
        a *= s * (1.0 - t * t);
    }
    if a < 0.004 {
        discard;
    }
    return vec4(in.color.rgb, a);
}
