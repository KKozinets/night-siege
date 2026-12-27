// Лучи по сетке блоков. Мир лежит в объёмной текстуре: номер блока на клетку, уменьшенные копии помнят, есть ли в кубе
// 4³ и 16³ хоть что-то, поэтому пустоту луч проходит большими шагами. Заполняет текстуру trace.rs.
// Отражение сначала ищут на экране: там есть люди, фонарик и точный цвет. Чего на экране нет, рисует сетка.
import bevy_pbr::render::{
    mesh_view_bindings::{view, lights, globals, fog},
    mesh_view_types::{FOG_MODE_LINEAR, FOG_MODE_EXPONENTIAL, FOG_MODE_EXPONENTIAL_SQUARED, FOG_MODE_ATMOSPHERIC},
    view_transformations::position_world_to_clip,
};
@if(SCENE) import bevy_pbr::render::{
    mesh_view_bindings::depth_prepass_texture,
    view_transformations::depth_ndc_to_view_z,
};
@if(SCENE && !WET) import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler};
import night_siege::shaders::heaven::{Air, Sky, dome, murk, overcast, veil};
@if(GLOW) import night_siege::shaders::heaven::{HUB, adrift, chart};
@if(WET) import night_siege::shaders::heaven::{HUB, Vault, aloft, laid};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colors: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colors_sampler: sampler;
/// Номера блоков. В строке TOP вместо блоков лежит высота, с которой в столбце открыто небо.
@group(constants::MATERIAL_BIND_GROUP) @binding(120) var cells: texture_3d<u32>;
/// Строка 0 — вид каждого блока, строка 1 — небо и погода этого кадра, строка 2 — сколько клеток занимает рисунок слоя.
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var facts: texture_2d<f32>;
/// Кадр до луж и мокрого блеска.
@if(WET) @group(constants::MATERIAL_BIND_GROUP) @binding(0) var frame_texture: texture_2d<f32>;
@if(WET) @group(constants::MATERIAL_BIND_GROUP) @binding(1) var frame_sampler: sampler;

const WIDE: i32 = 1024;
const TOP: i32 = 72;
/// Виды блоков, те же числа в trace.rs.
const CUBE: f32 = 1.0;
const LEAFY: f32 = 2.0;
const PANE: f32 = 3.0;
const BOX: f32 = 4.0;
const FLAME: f32 = 5.0;
const POND: f32 = 6.0;
const FAR: f32 = 1.0e6;
/// Отражённый свет: сторона куба в метрах и сколько кубов по высоте.
const STEP: i32 = 4;
const ROWS: i32 = 20;
@if(GLOW) @group(constants::MATERIAL_BIND_GROUP) @binding(122) var glow: texture_3d<f32>;
/// Ближний объём лежит в той же текстуре справа от дальнего: клетки по метру вокруг глаз, см. near.wesl.
const NEAR_X: i32 = 64;
/// Карта облаков из mist.rs, та же, что на небе.
@if(GLOW || WET) @group(constants::MATERIAL_BIND_GROUP) @binding(108) var clouds: texture_2d_array<f32>;
const NEAR_Y: i32 = 24;
/// Сколько кругов ближнего света помнит клетка. Их число лежит в непрозрачности: 0 — клетка в стене или ещё не считалась.
const AGES: f32 = 64.0;
const WIDE_GLOW: i32 = WIDE / STEP;

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.zyx + 31.32);
    return fract((r.x + r.y) * r.z);
}
/// Плавный шум по месту в мире.
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), t.x), t.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), t.x), t.y);
    return mix(a, b, t.z);
}

/// Небо и погода кадра.
fn sky_now() -> Sky {
    return Sky(textureLoad(facts, vec2(0, 1), 0), textureLoad(facts, vec2(1, 1), 0), textureLoad(facts, vec2(2, 1), 0), textureLoad(facts, vec2(3, 1), 0), textureLoad(facts, vec2(4, 1), 0), textureLoad(facts, vec2(5, 1), 0));
}
/// Насколько мокро, насколько закрыто небо, насколько сильно льёт.
fn air_now() -> vec4<f32> {
    return textureLoad(facts, vec2(6, 1), 0);
}
/// Небо в направлении d вместе с облаками и луной.
fn heaven(d: vec3<f32>) -> vec3<f32> {
    let sky = sky_now();
    let up = normalize(vec3(d.x, max(d.y, 0.0), d.z));
    let moon = max(dot(up, sky.moon.xyz), 0.0);
    var c = dome(up, sky);
    var flat_clouds = true;
    @if(WET) {
        let beam = textureLoad(facts, vec2(14, 1), 0);
        if beam.w > 0.0 {
            // Объёмные облака с той же карты, что на небе.
            flat_clouds = false;
            let v = Vault(textureLoad(facts, vec2(9, 1), 0), textureLoad(facts, vec2(10, 1), 0), vec4(0.0), textureLoad(facts, vec2(11, 1), 0), textureLoad(facts, vec2(12, 1), 0), textureLoad(facts, vec2(13, 1), 0), beam, vec4(0.0));
            c = laid(c, up, aloft(up, view.world_position.xz - HUB, v, clouds, frame_sampler, globals.time), sky, v);
        }
    }
    if flat_clouds {
        c = overcast(c, up, sky, globals.time, 4);
    }
    return c + vec3(0.75, 0.82, 0.95) * (smoothstep(0.99955, 0.9997, moon) * 1.4 + pow(moon, 300.0) * 0.12) * sky.moon.w;
}

/// Воздух «Ультра» лежит в полях обычного тумана: какое где, см. `Weave::fog` в mist.rs.
fn weave() -> Air {
    return Air(fog.be.x, fog.be.y, fog.be.z, fog.directional_light_exponent, fog.directional_light_color.a);
}
/// Сколько света доходит от точки p сквозь туман.
fn clearness(p: vec3<f32>) -> f32 {
    let far = distance(p, view.world_position.xyz);
    if fog.mode == FOG_MODE_ATMOSPHERIC {
        let a = weave();
        return exp(-murk(view.world_position.xyz, p, a, globals.time)) * (1.0 - smoothstep(a.reach * 0.80, a.reach * 0.99, far));
    }
    var a = 0.0;
    if fog.mode == FOG_MODE_LINEAR {
        a = 1.0 - saturate((fog.be.y - far) / (fog.be.y - fog.be.x));
    } else if fog.mode == FOG_MODE_EXPONENTIAL {
        a = 1.0 - exp(-far * fog.be.x);
    } else if fog.mode == FOG_MODE_EXPONENTIAL_SQUARED {
        a = 1.0 - exp(-far * fog.be.x * far * fog.be.x);
    } else {
        a = 1.0 - exp(-far * fog.be.y);
    }
    return 1.0 - a * fog.base_color.a;
}
/// Туман между глазами и точкой p, как у всего остального в кадре.
fn haze(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    if fog.mode == FOG_MODE_ATMOSPHERIC {
        return veil(c, view.world_position.xyz, p, weave(), sky_now(), globals.time);
    }
    let way = p - view.world_position.xyz;
    let far = max(length(way), 0.001);
    let sun = pow(max(dot(way / far, lights.directional_lights[0].direction_to_light), 0.0), fog.directional_light_exponent) * lights.directional_lights[0].color.rgb * view.exposure;
    return mix(fog.base_color.rgb + sun * fog.directional_light_color.rgb * fog.directional_light_color.a, c, clearness(p));
}
/// Ширина точки экрана на расстоянии метра.
fn cone() -> f32 {
    return 2.0 / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
}

/// Куда попал луч. t — расстояние, FAR — мимо всего. pane — расстояние до первого стекла на пути.
struct Hit {
    t: f32,
    block: u32,
    n: vec3<f32>,
    cell: vec3<i32>,
    pane: f32,
    pane_n: vec3<f32>,
}
/// Развёртка по миру, как у кубов города.
fn unroll(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    if abs(n.y) > 0.5 {
        return p.xz;
    }
    return vec2(select(p.x * sign(n.z), -p.z * sign(n.x), abs(n.x) > 0.5), -p.y);
}
fn layer_of(look: vec4<f32>, n: vec3<f32>) -> i32 {
    let code = i32(look.x);
    return select(code >> 8u, code & 255, abs(n.y) > 0.5);
}
/// Цвет грани. wide — ширина точки экрана на ней, м.
fn face(layer: i32, p: vec3<f32>, n: vec3<f32>, wide: f32) -> vec4<f32> {
    let span = max(textureLoad(facts, vec2(layer, 2), 0).x, 1.0);
    let lod = log2(max(wide * f32(textureDimensions(colors).x) / span, 1.0));
    return textureSampleLevel(colors, colors_sampler, unroll(p, n) / span, layer, lod);
}

/// Луч из o в сторону d не дальше far. wide — ширина точки экрана в начале луча, м, spread — насколько она растёт за метр.
fn march(o: vec3<f32>, d: vec3<f32>, far: f32, wide: f32, spread: f32, steps: i32) -> Hit {
    var out = Hit(FAR, 0u, vec3(0.0, 1.0, 0.0), vec3(0), FAR, vec3(0.0));
    let safe = select(d, vec3(1.0e-6), abs(d) < vec3(1.0e-6));
    let inv = 1.0 / safe;
    let ahead = step(vec3(0.0), safe);
    var t = 0.0;
    var axis = vec3(0.0);
    if o.y >= f32(TOP) {
        if d.y >= 0.0 {
            return out;
        }
        t = (f32(TOP) - o.y) * inv.y;
        axis = vec3(0.0, 1.0, 0.0);
    }
    var c = vec3<i32>(floor(o + safe * t + sign(safe) * axis * 0.002));
    var level = 1u;
    for (var i = 0; i < steps; i++) {
        if c.y < 0 || c.y >= TOP || c.x < 0 || c.z < 0 || c.x >= WIDE || c.z >= WIDE || t > far {
            return out;
        }
        let shift = vec3<u32>(level * 2u);
        let block = textureLoad(cells, c >> shift, i32(level * 2u)).r;
        if block != 0u && level > 0u {
            level -= 1u;
            continue;
        }
        if block != 0u && t > 0.0 {
            let look = textureLoad(facts, vec2(i32(block), 0), 0);
            let n = -sign(safe) * axis;
            if look.y == CUBE {
                out.t = t;
                out.block = block;
                out.n = n;
                out.cell = c;
                return out;
            } else if look.y == PANE {
                if out.pane == FAR {
                    out.pane = t;
                    out.pane_n = n;
                }
            } else if look.y == LEAFY {
                let layer = layer_of(look, n);
                if layer < 255 && face(layer, o + safe * t, n, wide + spread * t).a > 0.5 {
                    out.t = t;
                    out.block = block;
                    out.n = n;
                    out.cell = c;
                    return out;
                }
            } else if look.y >= BOX {
                // Брусок внутри клетки: отступ по бокам и высота.
                let lo = (vec3<f32>(c) + vec3(look.z, 0.0, look.z) - o) * inv;
                let hi = (vec3<f32>(c) + vec3(1.0 - look.z, look.w, 1.0 - look.z) - o) * inv;
                let a = min(lo, hi);
                let b = max(lo, hi);
                let near = max(a.x, max(a.y, a.z));
                if near <= min(b.x, min(b.y, b.z)) && near > 0.0 {
                    out.t = near;
                    out.block = block;
                    out.n = -sign(safe) * step(vec3(near), a);
                    out.cell = c;
                    return out;
                }
            }
        }
        // Шаг через пустой куб.
        let size = 1 << shift.x;
        let base = vec3<f32>((c >> shift) << shift);
        let next = (base + ahead * f32(size) - o) * inv;
        t = min(next.x, min(next.y, next.z));
        axis = step(next, vec3(t));
        if axis.x + axis.y + axis.z > 1.5 {
            // Ровно в ребро: идём через одну из граней.
            axis = select(select(vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0), axis.y > 0.5), vec3(1.0, 0.0, 0.0), axis.x > 0.5);
        }
        let was = c >> vec3(shift.x + 2u);
        c = vec3<i32>(floor(o + safe * t + sign(safe) * axis * 0.002));
        if level < 2u && any((c >> vec3(shift.x + 2u)) != was) {
            level += 1u;
        }
    }
    return out;
}

/// Доля солнца в точке: 0 — в тени.
fn sunlit(o: vec3<f32>, d: vec3<f32>, far: f32, steps: i32) -> f32 {
    return select(0.0, 1.0, march(o, d, far, 0.25, 0.0, steps).t == FAR);
}

@if(GLOW)
/// Сколько света проходит сквозь облака в одном слое карты.
fn thin(d: vec3<f32>, layer: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(clouds));
    let q = chart(d) * vec2<f32>(size) - 0.5;
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    var k: vec4<f32>;
    for (var n = 0; n < 4; n++) {
        k[n] = textureLoad(clouds, clamp(i + vec2(n & 1, n >> 1u), vec2(0), size - 1), i32(layer), 0).a;
    }
    return mix(mix(k.x, k.y, f.x), mix(k.z, k.w, f.x), f.y);
}
@if(GLOW)
/// Сколько солнца доходит до точки p мимо облаков. Тень ложится от того самого облака, которое видно на небе.
fn shaded(p: vec3<f32>) -> f32 {
    let l = lights.directional_lights[0].direction_to_light;
    let band = textureLoad(facts, vec2(9, 1), 0);
    let wind = textureLoad(facts, vec2(10, 1), 0);
    let more = textureLoad(facts, vec2(11, 1), 0);
    // В пасмурную погоду солнце убавлено для всего города сразу, а луна слабее фонарика.
    let part = (1.0 - more.y) * saturate((globals.time - more.z) / 1.5) * smoothstep(1000.0, 4000.0, dot(lights.directional_lights[0].color.rgb, vec3(0.3333)));
    if part <= 0.0 || l.y < 0.03 {
        return 1.0;
    }
    let home = p.xz - HUB - p.y * l.xz / l.y;
    let a = thin(adrift(l, home + wind.zw * (globals.time - wind.x), more.y), band.x);
    let b = thin(adrift(l, home + wind.zw * (globals.time - wind.y), more.y), band.y);
    let open = mix(a, b, saturate((globals.time - band.z) / max(band.w, 0.001)));
    return mix(1.0, 0.22 + 0.78 * smoothstep(0.0, 0.75, open), part);
}

@if(GLOW)
/// Свет от стен и земли у точки p, a — сколько неба видно: 1 — столько же, сколько в чистом поле.
fn glow_at(p: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let q = (p + n * 2.0) / f32(STEP);
    let size = vec3<f32>(textureDimensions(glow));
    // Последняя точка по X граничит с ближним объёмом, его сюда подмешивать нельзя.
    let x = clamp(q.x, 0.5, f32(WIDE_GLOW) - 0.5);
    let y = clamp(q.y, 0.5, f32(ROWS) - 0.5);
    let k = n * n;
    let side = select(vec3(1.0, 3.0, 5.0), vec3(0.0, 2.0, 4.0), n >= vec3(0.0)) * f32(ROWS);
    var sum = vec4(0.0);
    if k.x > 0.02 { sum += textureSampleLevel(glow, colors_sampler, vec3(x, y + side.x, q.z) / size, 0.0) * vec4(1.0, 1.0, 1.0, 2.0) * k.x; }
    if k.y > 0.02 { sum += textureSampleLevel(glow, colors_sampler, vec3(x, y + side.y, q.z) / size, 0.0) * k.y; }
    if k.z > 0.02 { sum += textureSampleLevel(glow, colors_sampler, vec3(x, y + side.z, q.z) / size, 0.0) * vec4(1.0, 1.0, 1.0, 2.0) * k.z; }
    return vec4(sum.rgb, saturate(sum.a));
}

@if(GLOW)
/// Где в текстуре клетка c ближнего объёма, сторона n.
fn near_slot(c: vec3<i32>, n: vec3<f32>) -> vec3<i32> {
    let a = abs(n);
    var side = select(select(4, 0, a.x > 0.5), 2, a.y > 0.5);
    if n.x + n.y + n.z < 0.0 {
        side += 1;
    }
    // Остаток берём от числа без знака: на остатке со знаком компилятор шейдеров NVIDIA (драйвер 610.88) падает вместе с игрой.
    return vec3(WIDE_GLOW + (c.x & (NEAR_X - 1)), i32(u32(c.y + 4 * NEAR_Y) % u32(NEAR_Y)) + side * NEAR_Y, c.z & (NEAR_X - 1));
}
@if(GLOW)
/// Свет клетки со стороны n, a: 1 — клетка свободна.
fn near_cell(c: vec3<i32>, n: vec3<f32>) -> vec4<f32> {
    let v = textureLoad(glow, near_slot(c, n), 0);
    return vec4(v.rgb, step(0.001, v.a));
}
@if(GLOW)
/// Свет в комнате у точки p с гранью, которая смотрит в сторону n. up — нормаль с рельефом.
/// a — насколько ближний объём здесь годится: вдали от глаз и пока он не собран — ноль.
fn near_at(p: vec3<f32>, n: vec3<f32>, up: vec3<f32>) -> vec4<f32> {
    let here = textureLoad(facts, vec2(8, 1), 0);
    if here.w < 0.5 {
        return vec4(0.0);
    }
    let off = abs(p - here.xyz - 0.5) / vec3(f32(NEAR_X), f32(NEAR_Y), f32(NEAR_X)) * 2.0;
    let sure = 1.0 - smoothstep(0.70, 0.92, max(off.x, max(off.y, off.z)));
    if sure <= 0.0 {
        return vec4(0.0);
    }
    let q = p + n * 0.5 - 0.5;
    let i = floor(q);
    let f = q - i;
    let k = up * up;
    let s = select(vec3(-1.0), vec3(1.0), up >= vec3(0.0));
    var sum = vec4(0.0);
    for (var j = 0; j < 8; j++) {
        let o = vec3(j & 1, (j >> 1u) & 1, j >> 2u);
        let e = mix(1.0 - f, f, vec3<f32>(o));
        let w = e.x * e.y * e.z;
        if w < 0.004 {
            continue;
        }
        let c = vec3<i32>(i) + o;
        // В стене света нет: такая клетка не в счёт, и сквозь стену он не просачивается.
        var got = vec4(0.0);
        if k.x > 0.03 { got += near_cell(c, vec3(s.x, 0.0, 0.0)) * k.x; }
        if k.y > 0.03 { got += near_cell(c, vec3(0.0, s.y, 0.0)) * k.y; }
        if k.z > 0.03 { got += near_cell(c, vec3(0.0, 0.0, s.z)) * k.z; }
        sum += got * w;
    }
    return vec4(sum.rgb / max(sum.a, 0.0001), sure * smoothstep(0.0, 0.02, sum.a));
}

@if(GLOW)
/// Глаз в комнате привыкает к полутьме: слабый свет виден сильнее, у окна почти как есть. base — свет под открытым небом.
/// Днём привыкает весь глаз сразу (`sky::adapt` поднимает экспозицию): окно слепит, а углы остаются темнее. Здесь — только остаток.
/// Ночью экспозиция прежняя, и всю работу делает эта кривая.
fn indoors(c: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let full = max(dot(base, vec3(0.3333)), 0.00001);
    let k = clamp(dot(c, vec3(0.3333)) / full, 0.003, 1.0);
    // Ночью без фонарика мебель и дверь должны угадываться: глаз привык, и полная чернота только мешает играть.
    let least = clamp(0.010 / full, 0.03, 0.45);
    let night = pow(k, -0.58) * mix(2.15, 1.0, k);
    let day = pow(k, -0.34) * mix(1.65, 1.0, k);
    return c * mix(night, day, smoothstep(0.06, 0.45, full)) + base * least;
}

fn roofless(c: vec3<i32>) -> bool {
    return c.x < 0 || c.z < 0 || c.x >= WIDE || c.z >= WIDE || c.y >= i32(textureLoad(cells, vec3(c.x, TOP, c.z), 0).r);
}
/// Сколько неба видно у грани, как в вершинах города: рядом с открытым местом почти всё, в глубине дома ничего.
fn openness(cell: vec3<i32>, n: vec3<f32>) -> f32 {
    let c = cell + vec3<i32>(n);
    if roofless(c) {
        return 1.0;
    }
    let side = select(n, vec3(1.0, 0.0, 0.0), abs(n.y) > 0.5);
    if roofless(c + vec3<i32>(side)) || (roofless(c - vec3<i32>(side)) && abs(n.y) > 0.5) {
        return 0.88;
    }
    return select(0.12, 0.7, roofless(c + vec3<i32>(side * 3.0)));
}

/// Свет и цвет того, во что попал луч из o. Без тумана.
fn paint(h: Hit, o: vec3<f32>, d: vec3<f32>, wide: f32, spread: f32) -> vec3<f32> {
    let look = textureLoad(facts, vec2(i32(h.block), 0), 0);
    let p = o + d * h.t;
    let sun = lights.directional_lights[0].direction_to_light;
    if look.y == FLAME {
        return vec3(1.0, 0.52, 0.2) * 3.0;
    }
    if look.y == POND {
        return heaven(reflect(d, vec3(0.0, 1.0, 0.0))) * 0.45;
    }
    let color = face(max(layer_of(look, h.n), 0), p, h.n, wide + spread * h.t).rgb;
    let air = air_now();
    let s = openness(h.cell, h.n);
    // Кровля нарисована скатом, а в сетке она лежит ступенями: светим её как скат.
    let n = normalize(h.n + vec3(0.0, look.z * step(look.y, 1.5), 0.0));
    var beam = max(dot(n, sun), 0.0);
    if look.y == LEAFY {
        beam = beam * 0.6 + 0.25;
    }
    let shine = lights.directional_lights[0].color.rgb * beam;
    var lit = 0.0;
    if s > 0.6 && dot(shine, vec3(1.0)) * view.exposure > 0.002 {
        lit = sunlit(p + h.n * 0.02, sun, 160.0, 40);
    }
    let top = 0.5 + 0.5 * n.y;
    let used = mix(1.75, 1.0, smoothstep(0.35, 0.95, s));
    let hue = mix(vec3(0.76, 0.66, 0.55), vec3(1.0, 1.02, 1.06), top);
    let toward = 1.0 + 0.24 * dot(n.xz, sun.xz) * s * (1.0 - 0.8 * air.y);
    // Угол у земли темнее, как в вершинах стен.
    let open = max((s * s * 0.55 + s * 0.45) * 0.88 * hue * used * toward, vec3(0.03));
    let wet = 1.0 - 0.3 * air.x * step(0.5, n.y) * step(0.75, s);
    return color * wet * (shine * lit / 3.14159265 + lights.ambient_color.rgb * open * 0.46) * view.exposure;
}

@if(SCENE)
fn frame(uv: vec2<f32>) -> vec3<f32> {
    @if(WET)
    return textureSampleLevel(frame_texture, frame_sampler, uv, 0.0).rgb;
    @else
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb;
}
@if(SCENE)
/// Кадр, размытый вверх и вниз на far экрана: так его растягивает мелкая рябь.
fn smear(uv: vec2<f32>, far: f32) -> vec3<f32> {
    if far * view.main_pass_viewport.w < 0.7 {
        return frame(uv);
    }
    var sum = frame(uv) * 0.3;
    sum += (frame(uv + vec2(0.0, far * 0.45)) + frame(uv - vec2(0.0, far * 0.45))) * 0.23;
    sum += (frame(uv + vec2(0.0, far)) + frame(uv - vec2(0.0, far))) * 0.12;
    return sum;
}
@if(SCENE)
/// Место точки мира на экране, z — глубина вдоль взгляда, м.
fn screen(p: vec3<f32>) -> vec3<f32> {
    let c = position_world_to_clip(p);
    return vec3(c.xy / c.w * vec2(0.5, -0.5) + 0.5, c.w);
}
@if(SCENE)
/// Сколько до того, что нарисовано в точке экрана, м вдоль взгляда.
fn reach(uv: vec2<f32>) -> f32 {
    let d = textureLoad(depth_prepass_texture, vec2<i32>(uv * view.main_pass_viewport.zw), 0);
    return select(-depth_ndc_to_view_z(d), FAR, d <= 0.0);
}
@if(SCENE)
/// Насколько верить точке у края экрана: дальше её рисует сетка.
fn rim(uv: vec2<f32>) -> f32 {
    let a = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    return smoothstep(0.0, 0.05, a);
}
@if(SCENE)
/// Луч по экрану не дальше far: люди, машины и всё, чего нет в сетке. a — насколько верить.
fn glide(p: vec3<f32>, d: vec3<f32>, far: f32, soft: f32) -> vec4<f32> {
    let count = 28;
    let long = min(far, 90.0);
    var was = 0.0;
    for (var i = 1; i <= count; i++) {
        let k = f32(i) / f32(count);
        let t = long * k * k;
        let s = screen(p + d * t);
        if s.z < 0.1 || any(s.xy < vec2(0.0)) || any(s.xy > vec2(1.0)) {
            break;
        }
        let gap = s.z - reach(s.xy);
        if gap > 0.0 && gap < (t - was) * 1.5 + 0.8 {
            var lo = was;
            var hi = t;
            for (var j = 0; j < 6; j++) {
                let mid = (lo + hi) * 0.5;
                let q = screen(p + d * mid);
                if q.z > reach(q.xy) { hi = mid; } else { lo = mid; }
            }
            let q = screen(p + d * hi);
            // Луч прошёл за силуэтом, а не упёрся в него: ищем дальше.
            if q.z - reach(q.xy) < 0.12 + 0.02 * hi {
                return vec4(smear(q.xy, soft * hi / q.z * view.clip_from_view[1][1] * 0.5), rim(q.xy));
            }
        }
        was = t;
    }
    return vec4(0.0);
}

/// Что отражается в зеркале: луч из p в сторону d. wide — ширина точки экрана на зеркале, м, soft — насколько зеркало мутит, радиан.
fn mirror(p: vec3<f32>, d: vec3<f32>, wide: f32, soft: f32, steps: i32) -> vec3<f32> {
    let spread = cone() + soft;
    let h = march(p, d, 700.0, wide, spread, steps);
    var near = vec4(0.0);
    @if(SCENE) {
        near = glide(p, d, min(h.t, h.pane) + 1.0, soft);
        if near.a > 0.995 {
            return near.rgb;
        }
    }
    var c = vec3(0.0);
    var sure = 0.0;
    var at = vec3(0.0);
    if h.t < FAR {
        at = p + d * h.t;
        @if(SCENE) {
            // То же место на экране нарисовано точнее.
            let s = screen(at);
            if s.z > 0.1 && all(s.xy > vec2(0.0)) && all(s.xy < vec2(1.0)) && abs(s.z - reach(s.xy)) < 0.35 + 0.012 * s.z {
                sure = rim(s.xy);
                c = smear(s.xy, soft * h.t / s.z * view.clip_from_view[1][1] * 0.5);
            }
        }
        if sure < 0.995 {
            c = mix(haze(paint(h, p, d, wide, spread), at), c, sure);
        }
    } else {
        c = heaven(d);
    }
    if h.pane < min(h.t, FAR) {
        // Окно: за стеклом комната, на стекле небо.
        let edge = pow(saturate(1.0 - abs(dot(d, h.pane_n))), 4.0);
        let up = reflect(d, h.pane_n);
        c = mix(c * 0.75, haze(heaven(up), p + d * h.pane), 0.16 + 0.75 * edge);
    }
    return mix(c, near.rgb, near.a);
}
