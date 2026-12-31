// Небо одной функцией: его рисует купол и отражает вода.
struct Sky {
    /// w — сколько слоёв шума в облаках.
    zenith: vec4<f32>,
    /// w: 2 — небо набора «Ультра», с полосой зари у горизонта.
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

/// Заря: со стороны низкого солнца рыжая полоса у земли, напротив — розовый пояс над сизой тенью.
fn dawn(d: vec3<f32>, sky: Sky) -> vec3<f32> {
    let low = smoothstep(0.42, 0.04, sky.sun.y) * sky.sun.w;
    if low <= 0.0 {
        return vec3(0.0);
    }
    let side = dot(normalize(d.xz + vec2(0.00001)), normalize(sky.sun.xz));
    let y = max(d.y, 0.0);
    let near = 0.5 + 0.5 * side;
    let band = sky.glow.rgb * (0.75 * exp(-y * 9.0) * pow(near, 5.0) + 0.22 * exp(-y * 4.0) * near * near);
    let belt = vec3(0.17, 0.075, 0.095) * exp(-pow((y - 0.17) * 9.0, 2.0)) * (1.0 - near) - vec3(0.055, 0.030, 0.0) * exp(-y * 14.0) * (1.0 - near);
    // Красное в зареве почти единица, когда солнце светит, и ноль ночью: пояс гаснет вместе с ним.
    return (band + belt * sky.glow.r) * low;
}
/// Переход от горизонта к зениту и зарево вокруг солнца, без диска.
fn dome(d: vec3<f32>, sky: Sky) -> vec3<f32> {
    let s = max(dot(d, sky.sun.xyz), 0.0);
    let c = mix(sky.horizon.rgb, sky.zenith.rgb, pow(max(d.y, 0.0), 0.5)) + sky.glow.rgb * (pow(s, 6.0) * 0.12 + pow(s, 64.0) * 0.35) * sky.sun.w;
    if sky.horizon.w > 1.5 {
        return c + dawn(d, sky);
    }
    return c;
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

/// Воздух набора «Ультра»: дымка, слой тумана и край видимости. Днём даль чистая, туман лежит у земли.
struct Air {
    /// Дымка у земли, доля света на метр; выше она редеет.
    haze: f32,
    /// Туман в слое, доля света на метр, и высота его верхнего края.
    layer: f32,
    top: f32,
    /// Ближе этого тумана нет: глаза в комнате.
    start: f32,
    /// До какого расстояния построен город.
    reach: f32,
}

/// Насколько размыт верхний край слоя, м.
fn hem(top: f32) -> f32 {
    return 0.7 + 0.22 * (top - 9.0);
}
/// Гребни и провалы верхнего края, от −1 до 1.
fn mound(p: vec2<f32>, time: f32) -> f32 {
    return (noise2(p * 0.019 + vec2(time * 0.017, time * 0.006)) - 0.5) * 1.4 + (noise2(p * 0.061 - vec2(time * 0.026, 0.0)) - 0.5) * 0.6;
}
/// Сколько слоя ниже высоты y, если край на высоте top.
fn below(y: f32, top: f32, soft: f32) -> f32 {
    return y - soft * log(1.0 + exp(min((y - top) / soft, 60.0)));
}
/// Сколько тумана на пути от глаз до точки: свет ослабевает в exp от этого числа раз.
fn murk(eye: vec3<f32>, p: vec3<f32>, a: Air, time: f32) -> f32 {
    let v = p - eye;
    let far = length(v);
    if far <= a.start + 0.001 {
        return 0.0;
    }
    let d = v / far;
    let e = eye + d * a.start;
    let len = far - a.start;
    let h0 = max(e.y - 9.0, -3.0) / 90.0;
    let dh = max(p.y - 9.0, -3.0) / 90.0 - h0;
    var thin = exp(-h0);
    if abs(dh) > 0.001 {
        thin *= (1.0 - exp(-dh)) / dh;
    }
    var sum = a.haze * len * thin;
    if a.layer > 0.00005 {
        let soft = hem(a.top);
        let lid = a.top + soft * 5.0;
        var t0 = 0.0;
        var t1 = len;
        if d.y > 0.0001 {
            t1 = min(t1, (lid - e.y) / d.y);
        } else if d.y < -0.0001 {
            t0 = max(0.0, (lid - e.y) / d.y);
        } else if e.y > lid {
            return sum;
        }
        // Дальше такого слоя уже ничего не видно.
        t1 = min(t1, t0 + 6.0 / a.layer);
        if t1 > t0 {
            let s = (t1 - t0) / 5.0;
            for (var i = 0; i < 5; i++) {
                // Уже ничего не видно.
                if sum > 8.0 {
                    break;
                }
                let t = t0 + (f32(i) + 0.5) * s;
                let q = e.xz + d.xz * t;
                let y = e.y + d.y * t;
                let top = a.top + mound(q, time) * soft * 1.7;
                let half = max(abs(d.y) * s * 0.5, 0.02);
                sum += a.layer * (0.7 + 0.6 * noise2(q * 0.043 + vec2(time * 0.03, 0.0))) * s * (below(y + half, top, soft) - below(y - half, top, soft)) / (2.0 * half);
            }
        }
    }
    return sum;
}
/// Цвет c точки p сквозь воздух. Даль берёт цвет неба в своей стороне, поэтому дома на краю в нём тонут, а не вырезаны силуэтом.
fn veil(c: vec3<f32>, eye: vec3<f32>, p: vec3<f32>, a: Air, sky: Sky, time: f32) -> vec3<f32> {
    let v = p - eye;
    let back = dome(normalize(v), sky);
    let end = smoothstep(a.reach * 0.80, a.reach * 0.99, length(v.xz));
    return mix(back, c, exp(-murk(eye, p, a, time)) * (1.0 - end));
}

/// Облака купола: место на карте полушария для направления d. У горизонта карта подробнее.
fn chart(d: vec3<f32>) -> vec2<f32> {
    let r = 1.0 - pow(asin(clamp(d.y, 0.0, 1.0)) * 0.63662, 0.75);
    return 0.5 + 0.5 * r * d.xz / max(length(d.xz), 0.0001);
}
/// Докуда до облаков в стороне d, м. Над головой видно их низ, у горизонта бока. gray — сила туч: дождевые ниже.
fn afar(d: vec3<f32>, gray: f32) -> f32 {
    return mix(mix(1300.0, 1060.0, d.y * d.y), mix(1000.0, 720.0, d.y * d.y), gray) / (d.y + 0.045);
}
/// Куда смотреть на карте, снятой раньше: с тех пор облака снесло на shift, м.
fn adrift(d: vec3<f32>, shift: vec2<f32>, gray: f32) -> vec3<f32> {
    let far = afar(d, gray);
    return normalize(vec3(d.x * far + shift.x, d.y * far, d.z * far + shift.y));
}

/// То, что есть только у неба набора «Ультра»: облака с карты, молния, луна. Поля те же, что у `Vault` в sky.rs.
struct Vault {
    /// x, y: какие слои карты облаков показывать, z, w: когда начался переход между ними и сколько он длится.
    band: vec4<f32>,
    /// x, y: когда сняты слои, z, w: ветер, м/с.
    wind: vec4<f32>,
    /// Воздух, как в heaven.wesl: дымка, слой, верх слоя, начало; потом дальность, сила туч, когда облака появились.
    air: vec4<f32>,
    more: vec4<f32>,
    /// Молния: откуда светит, w — сила. И зарница за горизонтом.
    bolt: vec4<f32>,
    sheet: vec4<f32>,
    /// Свет на облаках: солнце или луна. w — диск луны, косинус его края.
    beam: vec4<f32>,
    /// Направление, откуда солнце освещает луну, w — сколько Млечного Пути видно.
    phase: vec4<f32>,
}

/// Середина города: отсюда снята карта облаков.
const HUB: f32 = 512.0;
/// Облака с карты в стороне d из точки spot, м от середины города: свет солнца, свет неба, отсвет молнии и сколько неба видно насквозь. Картой заведует mist.rs.
fn aloft(d: vec3<f32>, spot: vec2<f32>, v: Vault, clouds: texture_2d_array<f32>, s: sampler, time: f32) -> vec4<f32> {
    let k = saturate((time - v.band.z) / max(v.band.w, 0.001));
    let a = textureSampleLevel(clouds, s, chart(adrift(d, spot + v.wind.zw * (time - v.wind.x), v.more.y)), i32(v.band.x), 0.0);
    let b = textureSampleLevel(clouds, s, chart(adrift(d, spot + v.wind.zw * (time - v.wind.y), v.more.y)), i32(v.band.y), 0.0);
    // В начале партии карты ещё нет: облака проступают на чистом небе.
    return mix(vec4(0.0, 0.0, 0.0, 1.0), mix(a, b, k), saturate((time - v.more.z) / 1.5));
}
/// Положить облака m поверх неба c.
fn laid(c: vec3<f32>, d: vec3<f32>, m: vec4<f32>, sky: Sky, vault: Vault) -> vec3<f32> {
    let gray = vault.more.y;
    let above = mix(sky.horizon.rgb, sky.zenith.rgb, 0.35);
    let shade = mix(above * 0.92, above * 1.12, gray);
    var body = vault.beam.rgb * m.r + shade * m.g;
    // Отсвет молнии идёт изнутри тучи и гаснет в стороне от неё.
    let near = 0.12 + 0.88 * pow(saturate(dot(d, vault.bolt.xyz) * 0.5 + 0.5), 5.0);
    body += vec3(0.62, 0.70, 1.0) * m.b * (vault.bolt.w * near * 2.6 + vault.sheet.w * pow(saturate(dot(d, vault.sheet.xyz)), 26.0) * 2.2);
    // Дальние облака тонут в той же дымке, что и дома.
    let far = exp(-d.y * mix(13.0, 7.0, gray)) * 0.75;
    body = mix(body, dome(d, sky) * (1.0 - m.a), far);
    return c * m.a + body;
}
