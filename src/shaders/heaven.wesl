// Небо одной функцией: его рисует купол и отражает вода.
struct Sky {
    /// w — сколько слоёв шума в облаках.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    /// Направление на солнце и на луну, w — яркость.
    sun: vec4<f32>,
    moon: vec4<f32>,
    /// Цвет солнца, w — сколько звёзд видно.
    glow: vec4<f32>,
    /// Сколько неба закрыли тучи, насколько густ туман, сколько льёт.
    air: vec4<f32>,
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(vec3(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), t.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), t.x), t.y);
}
fn clouds(p: vec2<f32>, count: i32) -> f32 {
    var q = p;
    var sum = 0.0;
    var k = 0.5;
    for (var i = 0; i < count; i++) {
        sum += noise2(q) * k;
        q = q * 2.03 + vec2(17.0, 9.0);
        k *= 0.5;
    }
    // Меньше слоёв — та же средняя густота.
    return sum * 0.96875 / (1.0 - 2.0 * k);
}

/// Переход от горизонта к зениту и зарево вокруг солнца, без диска.
fn dome(d: vec3<f32>, sky: Sky) -> vec3<f32> {
    let s = max(dot(d, sky.sun.xyz), 0.0);
    return mix(sky.horizon.rgb, sky.zenith.rgb, pow(max(d.y, 0.0), 0.5)) + sky.glow.rgb * (pow(s, 6.0) * 0.12 + pow(s, 64.0) * 0.35) * sky.sun.w;
}

/// Рваные облака поверх неба c, снизу подсвечены солнцем.
fn overcast(c: vec3<f32>, d: vec3<f32>, sky: Sky, time: f32, count: i32) -> vec3<f32> {
    if d.y <= 0.02 {
        return c;
    }
    let p = d.xz / (d.y + 0.12) * 1.3 + vec2(time * 0.004, 0.0);
    let k = smoothstep(0.48 - 0.5 * sky.air.x, 0.72 - 0.3 * sky.air.x, clouds(p, count)) * smoothstep(0.02, 0.22, d.y) * (1.0 - sky.air.y);
    let lit = mix(sky.horizon.rgb * 0.9, sky.horizon.rgb * 1.25 + sky.glow.rgb * 0.12 * sky.sun.w, smoothstep(0.75, 0.5, clouds(p + sky.sun.xz * 0.15, count)));
    // Дождевая туча темнее и ровнее летнего облака.
    let heavy = mix(sky.zenith.rgb * 0.72, sky.horizon.rgb * 0.95, smoothstep(0.35, 0.7, clouds(p * 0.6 + 4.0, count)));
    return mix(c, mix(lit, heavy, sky.air.x), k * mix(0.8, 1.0, sky.air.x));
}

/// Круги от капель: наклон поверхности в точке p, м. count — сколько слоёв кругов. Ближе к глазам их видно, вдали они мельче точки экрана.
fn rings(p: vec2<f32>, time: f32, rain: f32, count: i32) -> vec2<f32> {
    var sum = vec2(0.0);
    for (var k = 0; k < count; k++) {
        let q = p * (2.1 + 1.3 * f32(k)) + vec2(3.7, 9.1) * f32(k);
        let cell = floor(q);
        let h = hash2(cell + 17.0 * f32(k));
        let beat = time * (1.1 + 0.5 * h) + h * 7.0;
        // Каждая капля падает в новое место клетки, в слабый дождь падают не все.
        let n = floor(beat);
        let age = beat - n;
        let at = vec2(hash2(cell + n * 0.37), hash2(cell.yx + n * 0.61 + 5.0));
        let way = fract(q) - 0.25 - 0.5 * at;
        let r = length(way);
        let front = r - age * 0.42;
        let wave = sin(front * 46.0) * smoothstep(0.13, 0.0, abs(front)) * (1.0 - age) * smoothstep(0.5, 0.36, r);
        sum += way / max(r, 0.02) * wave * step(hash2(cell + n + 2.0), rain);
    }
    return sum;
}
