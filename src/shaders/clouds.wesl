// Карта облаков на полушарие: считается полосами, по нескольку строк за кадр, поэтому шагов луча можно не жалеть.
// r — свет солнца или луны, g — свет неба, b — сколько облако светится изнутри от молнии, a — сколько неба видно сквозь него.
struct Cloud {
    /// Направление на солнце или луну.
    sun: vec4<f32>,
    /// x: насколько небо закрыто. y, z: снос ветром, м.
    air: vec4<f32>,
    /// Слой карты, первая строка, первый столбец, сторона карты.
    job: vec4<u32>,
}
@group(0) @binding(0) var<uniform> cloud: Cloud;
@group(0) @binding(1) var noise: texture_3d<f32>;
@group(0) @binding(2) var noise_sampler: sampler;
@group(0) @binding(3) var result: texture_storage_2d_array<rgba16float, write>;

const GROUND: f32 = 400000.0;
const STEPS: i32 = 52;

fn low() -> f32 { return mix(950.0, 560.0, cloud.air.x); }
fn deep() -> f32 { return mix(900.0, 1500.0, cloud.air.x); }

fn at(p: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(noise, noise_sampler, p, 0.0);
}
/// До слоя на высоте h над выпуклой землёй.
fn shell(y: f32, h: f32) -> f32 {
    let b = GROUND * y;
    let c = 2.0 * GROUND * h + h * h;
    return c / (b + sqrt(b * b + c));
}
fn high(p: vec3<f32>) -> f32 {
    return p.y + dot(p.xz, p.xz) / (2.0 * GROUND);
}
/// Складка между клубами в последней точке: 0 — самая глубина, 1 — макушка клуба.
var<private> puff: f32 = 1.0;

fn density(p: vec3<f32>, fine: bool) -> f32 {
    let q = vec3(p.xz + cloud.air.yz, high(p));
    let h = (q.z - low()) / deep();
    if h <= 0.0 || h >= 1.0 {
        return 0.0;
    }
    let gray = cloud.air.x;
    // Крупный шум лежит по клеткам, и край облака местами шёл по их стороне ровно, как по линейке. Мелкий шум уводит его в стороны.
    let o = q.xy * mat2x2(0.819, 0.574, -0.574, 0.819);
    var w = at(vec3(o / 17000.0, 0.31)).r * 0.62 + at(vec3(o.yx / 6100.0, 0.77)).r * 0.38;
    // Там, где облака заведомо нет или оно сплошное, край не ищем.
    if abs(w - mix(0.575, 0.0, gray)) < mix(0.24, 0.6, gray) {
        var lobes = (at(vec3(o, q.z * 0.8) / 2300.0).g - 0.52) * 0.30;
        // Для тени мелочь не нужна: её не видно, а считать пришлось бы впятеро больше.
        if fine {
            lobes += (at(vec3(o.yx, q.z) / 830.0).g - 0.52) * 0.14;
        }
        w += lobes * (1.0 - 0.6 * gray);
    }
    // Ясно — отдельные кучевые, в дождь — сплошная пелена с провалами и буграми снизу.
    let seat = mix(0.497, -0.25, gray);
    let cover = smoothstep(seat, seat + mix(0.17, 0.5, gray), w);
    if cover <= 0.0 {
        return 0.0;
    }
    let top = mix(0.30, 1.0, cover * cover);
    var sag = 0.0;
    if gray > 0.0 && h < 0.35 {
        sag = gray * 0.16 * at(vec3(q.xy / 2900.0, 0.12)).g;
    }
    let shape = smoothstep(sag, sag + 0.05 + 0.10 * gray, h) * smoothstep(top, top * 0.30, h);
    if shape <= 0.0 {
        return 0.0;
    }
    let big = at(vec3(q.xy, q.z * 1.15) / 3300.0);
    let lump = big.r * 0.70 + big.g * 0.30;
    var d = saturate((lump - (1.0 - cover * shape * mix(0.86, 1.0, gray))) / max(cover * shape, 0.05)) * min(cover * 1.6, 1.0);
    if fine && d > 0.0 {
        // Края рваные: снизу бахрома, сверху клубы.
        let mid = at(vec3(q.xy, q.z) / 760.0);
        let small = at(vec3(q.yx, q.z) / 230.0);
        let crisp = mid.g * 0.46 + mid.b * 0.24 + small.g * 0.20 + small.b * 0.10;
        puff = smoothstep(0.30, 0.68, crisp);
        d = saturate(d - mix(1.0 - crisp, crisp, saturate(1.0 - h * 5.0)) * mix(0.72, 0.40, gray) * (1.0 - 0.75 * d));
    }
    return d * mix(0.035, 0.020, gray);
}
fn lobe(c: f32, g: f32) -> f32 {
    let k = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (k * sqrt(k));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let px = id.xy + cloud.job.zy;
    let uv = (vec2<f32>(px) + 0.5) / f32(cloud.job.w) * 2.0 - 1.0;
    let r = length(uv);
    if r > 1.02 {
        textureStore(result, px, cloud.job.x, vec4(0.0, 0.0, 0.0, 1.0));
        return;
    }
    // Обратно тому, что делает chart в heaven.wesl.
    let el = pow(max(1.0 - r, 0.0), 1.0 / 0.75) * 1.5707963;
    let d = vec3(cos(el) * uv / max(r, 0.0001), sin(el)).xzy;
    let a = shell(d.y, low());
    let b = min(shell(d.y, low() + deep()), a + 14000.0);
    let step = (b - a) / f32(STEPS);
    let c = dot(d, cloud.sun.xyz);
    // Рассеяние вперёд, назад и многократное: край у солнца светится, тело остаётся мягким.
    let look = vec3(lobe(c, 0.72) * 0.55 + 0.45 * lobe(c, -0.18), lobe(c, 0.36), 1.0);
    let seed = fract(52.9829189 * fract(dot(vec2<f32>(px), vec2(0.06711056, 0.00583715))));
    var through = 1.0;
    var sun = 0.0;
    var air = 0.0;
    var bolt = 0.0;
    var mean = 0.0;
    for (var i = 0; i < STEPS && through > 0.02; i++) {
        let t = a + (f32(i) + 0.25 + 0.5 * seed) * step;
        let p = d * t;
        let k = density(p, true);
        if k <= 0.0 {
            continue;
        }
        // В складках между клубами света меньше.
        let fold = mix(0.66, 1.0, puff);
        // Сколько облака между точкой и солнцем.
        var shade = 0.0;
        var s = 34.0;
        var way = 0.0;
        for (var j = 0; j < 5 && shade < 9.0; j++) {
            shade += density(p + cloud.sun.xyz * (way + s * 0.5), j < 1) * s;
            way += s;
            s *= 2.0;
        }
        let lit = look.x * exp(-shade) + 0.45 * look.y * exp(-shade * 0.36) + 0.20 * look.z * exp(-shade * 0.11);
        let h = saturate((high(p) - low()) / deep());
        let part = (1.0 - exp(-k * step)) * through;
        sun += lit * fold * part;
        // Снизу облако темнее: небо над ним закрыто им самим.
        air += (0.30 + 0.70 * pow(h, 0.7)) * mix(1.0, 0.42 + 1.1 * exp(-k * 90.0), cloud.air.x) * (0.45 + 0.55 * fold) * part;
        bolt += exp(-h * 2.4) * (0.35 + 1.3 * at(vec3(p.xz + cloud.air.yz, 0.0).xzy / 2100.0).b) * part;
        mean += t * part;
        through *= exp(-k * step);
    }
    // Перистые выше всего: редкие нити, их видно только в просветах.
    let f = shell(d.y, 7200.0);
    let g = d.xz * f + cloud.air.yz * 0.6;
    // Нить тянется вдоль ветра на километры и местами загибается.
    let bend = (at(vec3(g / 34000.0, 0.83)).r - 0.5) * 2400.0;
    let along = g.x * 0.94 + g.y * 0.34;
    let over = g.y * 0.94 - g.x * 0.34 + bend;
    let comb = at(vec3(along * 0.10, over, 3000.0) / 17000.0).r * 0.62 + at(vec3(along * 0.16, over, 900.0) / 5200.0).r * 0.38;
    let patches = at(vec3(g / 60000.0, 0.55)).r;
    let wisp = smoothstep(0.48, 0.84, comb) * smoothstep(0.42, 0.66, patches) * 0.42 * (1.0 - cloud.air.x) * smoothstep(0.03, 0.25, d.y);
    sun += (0.6 + 0.35 * lobe(c, 0.6)) * wisp * through;
    air += wisp * through * 0.9;
    through *= 1.0 - wisp;
    // У самой земли облака уходят в дымку.
    let rim = smoothstep(0.0, 0.06, d.y) * exp(-max(mean / max(1.0 - through, 0.001) - 6000.0, 0.0) / 22000.0);
    textureStore(result, px, cloud.job.x, vec4(vec3(sun, air, bolt) * rim, mix(1.0, through, rim)));
}
