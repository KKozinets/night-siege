// Вода: волны, глубина, отражение неба и берега, пена, дождь, вид из-под поверхности.
// Три уровня: PLAIN — простой набор и телефон, без пометки — обычный, SCENE — с отражением и преломлением того, что на экране.
import bevy_pbr::render::{
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{view, globals, fog, lights, clustered_lights},
    mesh_view_types::{DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE},
    clustered_forward::{view_fragment_cluster_index, unpack_clusterable_object_index_ranges, get_clusterable_object_id},
    pbr_lighting::getDistanceAttenuation,
};
@if(!PLAIN) import bevy_pbr::render::shadows::fetch_directional_shadow;
@if(SCENE) import bevy_pbr::render::{
    mesh_view_bindings::{depth_prepass_texture, view_transmission_texture, view_transmission_sampler},
    view_transformations::{position_ndc_to_world, depth_ndc_to_view_z},
};
import night_siege::shaders::heaven::{Sky, dome, overcast, rings, noise2};
@if(GRAND) import night_siege::shaders::heaven::{HUB, Vault, aloft, laid};
@if(TRACE) import night_siege::shaders::trace::{cone, mirror as traced};
@if(TRACE && GRAND) import night_siege::shaders::trace::heaven;
@if(TRACE && SCENE) import night_siege::shaders::trace::{reach, screen};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;
/// Наклоны мелкой ряби: тот же массив свойств, что у блоков.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var details: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var details_sampler: sampler;
/// x: слой воды в массиве. y: сила ветра. z: выключенная тень.
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> knob: vec4<f32>;
/// Карта облаков набора «Ультра», та же, что у купола неба.
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> vault: Vault;
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(5) var clouds: texture_2d_array<f32>;
@if(GRAND) @group(constants::MATERIAL_BIND_GROUP) @binding(6) var clouds_sampler: sampler;

/// Сколько света гаснет на метр: красный первым, вода в реке мутная.
const MURK: vec3<f32> = vec3(1.28, 1.10, 1.52);
/// Доля света, которую возвращает сама вода.
const SILT: vec3<f32> = vec3(0.016, 0.0215, 0.0155);

/// Слоёв кругов от дождя и до какого расстояния они видны, м.
@if(PLAIN) const DROPS: i32 = 1;
@if(!PLAIN) const DROPS: i32 = 2;
@if(PLAIN) const DROPS_FAR: f32 = 11.0;
@if(!PLAIN) const DROPS_FAR: f32 = 26.0;

/// Крупная волна в точке: наклон по X и Z и высота, м.
fn swell(p: vec2<f32>, t: f32, wind: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    var dirs = array<vec4<f32>, 4>(vec4(0.28, 0.96, 0.95, 0.018), vec4(-0.62, 0.78, 1.55, 0.011), vec4(0.83, 0.55, 2.3, 0.007), vec4(-0.95, -0.3, 0.6, 0.014));
    for (var i = 0; i < 4; i++) {
        let w = dirs[i];
        let a = dot(p, w.xy) * w.z + t * sqrt(9.8 * w.z) * 0.55 + f32(i) * 1.7;
        sum += vec3(w.xy * w.z * cos(a), sin(a)) * w.w;
    }
    return sum * wind;
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(packed, packed.instance_index);
    let world = mesh_functions::get_world_from_local(packed.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world, vec4<f32>(v.position, 1.0));
    @if(!PLAIN) {
        // Поднимаются только открытая вода и только рядом: дальше сетка крупнее, и на стыке была бы щель.
        let near = 1.0 - smoothstep(16.0, 28.0, distance(p.xyz, view.world_position.xyz));
        let free = v.color.b * smoothstep(0.0, 2.5, v.uv.y) * near * step(0.5, v.normal.y);
        p.y += swell(p.xz, globals.time, knob.y).z * free;
    }
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    out.uv = v.uv;
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

/// Мелкая рябь из текстуры. Со временем и расстоянием её сглаживают уменьшенные копии.
fn ripple(p: vec2<f32>) -> vec2<f32> {
    return textureSample(details, details_sampler, p, i32(knob.x)).rg * 2.0 - 1.0;
}

/// Прямой свет: рассеянный и блик на волне с нормалью n. Свет фонарика тоже даёт блик.
struct Lit {
    flat: vec3<f32>,
    glint: vec3<f32>,
}
fn gloss(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, a: f32) -> f32 {
    let h = normalize(v + l);
    let k = max(dot(n, h), 0.0);
    let d = k * k * (a * a - 1.0) + 1.0;
    let f = 0.02 + 0.98 * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.05);
    return a * a / (3.14159 * d * d) * f * nl / (4.0 * nl * nv + 0.05);
}
fn direct(p: vec4<f32>, n: vec3<f32>, v: vec3<f32>, at: vec2<f32>, open: f32, a: f32) -> Lit {
    var out = Lit(vec3(0.0), vec3(0.0));
    let z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), p);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let l = lights.directional_lights[i].direction_to_light;
        var free = smoothstep(0.55, 0.95, open);
        @if(!PLAIN) {
            if (lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && free > 0.0 {
                free = fetch_directional_shadow(i, p, vec3(0.0, 1.0, 0.0), z, at);
            }
        }
        let c = lights.directional_lights[i].color.rgb * free;
        out.flat += c * max(l.y, 0.0) / 3.14159;
        out.glint += c * gloss(n, v, l, a);
    }
    let list = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(at, z, false));
    for (var i = list.first_point_light_index_offset; i < list.first_rect_light_index_offset; i++) {
        let id = get_clusterable_object_id(i);
        let to = clustered_lights.data[id].position_radius.xyz - p.xyz;
        let far = dot(to, to);
        let l = to * inverseSqrt(max(far, 0.0001));
        var k = getDistanceAttenuation(far, clustered_lights.data[id].color_inverse_square_range.w);
        if i >= list.first_spot_light_index_offset {
            let cone = clustered_lights.data[id].light_custom_data;
            var axis = vec3(cone.x, sqrt(max(0.0, 1.0 - cone.x * cone.x - cone.y * cone.y)), cone.y);
            if (clustered_lights.data[id].flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u {
                axis.y = -axis.y;
            }
            let edge = saturate(dot(-axis, l) * cone.z + cone.w);
            k *= edge * edge;
        }
        let c = clustered_lights.data[id].color_inverse_square_range.rgb * k;
        out.flat += c * max(l.y, 0.0) / 3.14159;
        out.glint += c * gloss(n, v, l, max(a, 0.12));
    }
    return out;
}

/// Дальний берег в отражении, когда на экране его нет: тёмная полоса деревьев и домов над водой.
fn far_bank(d: vec3<f32>, c: vec3<f32>, light: vec3<f32>) -> vec3<f32> {
    // Выше самых высоких деревьев считать нечего.
    if d.y > 0.157 {
        return c;
    }
    let a = atan2(d.x, d.z) * 9.0;
    let high = 0.035 + 0.06 * noise2(vec2(a, 1.0)) + 0.03 * noise2(vec2(a * 5.0, 7.0));
    let k = smoothstep(high * 1.25, high * 0.8, d.y) * (1.0 - sky.air.y);
    // Даль в дымке: полоса не чёрная.
    return mix(c, mix(light * vec3(0.10, 0.12, 0.09), sky.horizon.rgb, 0.35), k * 0.7);
}

@if(SCENE && !TRACE)
fn screen(p: vec3<f32>) -> vec3<f32> {
    let c = position_world_to_clip(p);
    return vec3(c.xy / c.w * vec2(0.5, -0.5) + 0.5, c.w);
}
@if(SCENE && !TRACE)
/// Сколько до того, что нарисовано в точке экрана, м вдоль взгляда.
fn reach(uv: vec2<f32>) -> f32 {
    let d = textureLoad(depth_prepass_texture, vec2<i32>(uv * view.main_pass_viewport.zw), 0);
    return select(-depth_ndc_to_view_z(d), 1.0e6, d <= 0.0);
}
@if(SCENE && !TRACE)
/// Отражение по экрану: луч идёт растущими шагами, пока не зайдёт за нарисованное. a — насколько ему верить.
fn trace(p: vec3<f32>, d: vec3<f32>, seed: f32) -> vec4<f32> {
    var step = 0.35;
    var t = step * (0.4 + 0.6 * seed);
    for (var i = 0; i < 22; i++) {
        let s = screen(p + d * t);
        if s.z < 0.1 || any(s.xy < vec2(0.0)) || any(s.xy > vec2(1.0)) {
            break;
        }
        let gap = s.z - reach(s.xy);
        if gap > 0.0 && gap < step * 1.6 + 0.4 {
            // Уточняем место удара делением пополам.
            var lo = t - step;
            var hi = t;
            for (var k = 0; k < 5; k++) {
                let mid = (lo + hi) * 0.5;
                let q = screen(p + d * mid);
                if q.z > reach(q.xy) { hi = mid; } else { lo = mid; }
            }
            let uv = screen(p + d * hi).xy;
            let rim = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
            return vec4(textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb, smoothstep(0.0, 0.08, rim));
        }
        step *= 1.22;
        t += step;
    }
    return vec4(0.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    let t = globals.time;
    let eye = view.world_position.xyz - p;
    let dist = length(eye);
    let v = eye / dist;
    let light_sky = in.color.r * 255.0 / 240.0;
    let lamp = in.color.g * 255.0 / 240.0;
    let wide = in.color.b;
    let live = in.color.a;
    let flat = step(0.5, abs(in.world_normal.y));
    // Ветра нет в комнате и в чаше фонтана, остаётся слабая рябь.
    let wind = (0.22 + 0.78 * wide) * smoothstep(0.5, 0.95, light_sky) * knob.y;
    let calm = 1.0 - smoothstep(30.0, 150.0, dist) * 0.6;

    // Две рябы разного размера идут навстречу, поэтому узор не повторяется и не едет целиком.
    let fine = ripple(p.xz * 0.21 + vec2(0.011, 0.043) * t);
    let slow = ripple(vec2(p.z, -p.x) * 0.067 + vec2(-0.012, 0.009) * t);
    var slope = fine * 0.20 + vec2(-slow.y, slow.x) * 0.24;
    slope = slope * (0.12 + 0.88 * wind) * calm;
    var big = vec3(0.0);
    @if(!PLAIN) {
        big = swell(p.xz, t, knob.y * wide);
    }
    slope += big.xy * 1.6 * calm;
    let rain = sky.air.z * smoothstep(0.75, 0.95, light_sky);
    if rain > 0.01 && dist < DROPS_FAR {
        slope += rings(p.xz, t, rain, DROPS) * 0.8 * (1.0 - smoothstep(DROPS_FAR * 0.4, DROPS_FAR, dist));
    }
    // С лучами видно каждую волну: вдали мелкую рябь заменяет мутность зеркала, иначе отражение рябит точками.
    var soft = 0.0;
    @if(TRACE) {
        let still = mix(0.5, 0.24, smoothstep(4.0, 60.0, dist));
        soft = length(vec2(0.024, wind * 0.05)) * (1.0 - still);
        slope *= still;
    }
    var n = normalize(vec3(-slope.x, 1.0, -slope.y));
    if flat < 0.5 {
        n = normalize(in.world_normal + vec3(slope.x, 0.0, slope.y));
    }

    // Свет: солнце, лампы, фонарик и небо. Всё в тех же единицах, что у купола неба.
    let rough = mix(0.055, 0.2, smoothstep(4.0, 90.0, dist)) + 0.08 * rain;
    let sun = direct(in.world_position, n, v, in.position.xy, light_sky, rough);
    let open = max(light_sky * light_sky * 0.55 + light_sky * 0.45, 0.03);
    let warm = vec3(1.0, 0.52, 0.2) * lamp * lamp * 0.9;
    let light = (sun.flat + lights.ambient_color.rgb * open * 0.46) * view.exposure + warm;
    let glint = min(sun.glint * view.exposure, vec3(6.0));

    var pbr = pbr_input_new();
    pbr.material.flags = STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    pbr.world_position = in.world_position;
    pbr.frag_coord = in.position;
    var out: FragmentOutput;

    if !front && flat > 0.5 {
        // Из-под воды: над головой светлый круг неба, дальше поверхность отражает муть.
        let up = -v;
        let s = 1.33 * length(up.xz + n.xz * 0.5);
        let window = smoothstep(1.02, 0.86, s);
        let way = normalize(vec3(up.x * 1.33, max(sqrt(max(1.0 - s * s, 0.0)), 0.05), up.z * 1.33));
        var over = overcast(dome(way, sky), way, sky, t, 2);
        @if(SCENE) {
            // Берег и дома видны сквозь поверхность, рябь их ломает.
            let uv = saturate((in.position.xy - view.main_pass_viewport.xy) / view.main_pass_viewport.zw + n.xz * vec2(0.10, 0.06));
            over = textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb;
        }
        let body = SILT * 1.7 * light;
        let c = mix(body * (1.0 + 0.8 * (n.x + n.z)), over * open * vec3(0.72, 0.9, 0.84), window);
        out.color = main_pass_post_lighting_processing(pbr, vec4(c, 1.0));
        return out;
    }

    // Отражение: небо с облаками, у горизонта берег. Под крышей отражается комната, то есть полумрак.
    let nv = max(dot(n, v), 0.0);
    // Дальняя рябь под острым углом видна передним скатом: зеркало там слабее, чем у гладкой воды.
    var edge = 0.02 + 0.98 * pow(1.0 - nv, 5.0) / (1.0 + 3.0 * rough);
    @if(TRACE) {
        edge = 0.04 + 0.96 * pow(1.0 - nv, 3.8);
    }
    var r = reflect(-v, n);
    r.y = abs(r.y) + 0.004;
    r = normalize(r);
    var mirror = dome(r, sky);
    @if(PLAIN) {
        mirror = mix(mirror, sky.horizon.rgb * 0.9, 0.35 * sky.air.x);
    }
    @if(!PLAIN) {
        @if(GRAND)
        mirror = laid(mirror, r, aloft(r, view.world_position.xz - HUB, vault, clouds, clouds_sampler, t), sky, vault);
        @if(!GRAND)
        mirror = overcast(mirror, r, sky, t, 3);
        let moon = max(dot(r, sky.moon.xyz), 0.0);
        mirror += vec3(0.75, 0.82, 0.95) * pow(moon, 300.0) * 0.5 * sky.moon.w;
    }
    @if(!TRACE)
    mirror = far_bank(r, mirror, light / max(open, 0.2));
    mirror *= smoothstep(0.15, 0.9, light_sky);
    mirror += light * 0.05 * (1.0 - smoothstep(0.15, 0.9, light_sky));

    @if(TRACE && GRAND)
    let above = mirror;
    @if(TRACE)
    mirror = traced(p + vec3(0.0, 0.03, 0.0), r, cone() * dist, soft, 96);
    @if(TRACE && GRAND) {
        // Луч ушёл в небо и принёс прежние плоские облака: вместо них те, что над головой.
        let flat_sky = heaven(r);
        mirror = mix(above, mirror, smoothstep(0.0005, 0.004, distance(mirror, flat_sky)));
    }

    // Толща: путь луча под водой, мутный цвет и дно сквозь неё.
    var deep = max(in.uv.x, 0.0);
    var path = deep / max(sqrt(1.0 - (1.0 - nv * nv) * 0.565), 0.3);
    var brink = in.uv.y;
    var under = vec3(0.0);
    @if(SCENE) {
        let seed = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2(0.06711056, 0.00583715))));
        @if(!TRACE)
        if dist < 160.0 && light_sky > 0.2 {
            let hit = trace(p + vec3(0.0, 0.03, 0.0), r, seed);
            mirror = mix(mirror, hit.rgb, hit.a * (1.0 - smoothstep(110.0, 160.0, dist)));
        }
        // Дно сдвигает рябью. Если на сдвинутом месте стоит что-то над водой, берём как есть.
        let uv0 = (in.position.xy - view.main_pass_viewport.xy) / view.main_pass_viewport.zw;
        var uv = clamp(uv0 + n.xz * 0.35 * min(deep, 1.0) / max(dist, 1.0), vec2(0.001), vec2(0.999));
        var z = reach(uv);
        let w = screen(p).z;
        if z < w {
            uv = uv0;
            z = reach(uv);
        }
        let floor_at = view.world_position.xyz - v * dist * z / w;
        path = distance(floor_at, p);
        deep = max(p.y - floor_at.y, 0.0);
        let bare = view.world_position.xyz - v * dist * reach(uv0) / w;
        // У самой кромки пену ведёт настоящий берег, а не сетка клеток.
        brink = min(brink + 0.35, max(p.y - bare.y, 0.0) * 2.6);
        under = textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb;
    }
    let through = exp(-MURK * path);
    // Гребень на просвет светлее, в бурю вода поднимает ил.
    let crest = smoothstep(-0.01, 0.045, big.z) * wide;
    let body = SILT * light * (1.0 + 0.5 * crest + 0.5 * sky.air.z);

    // Пена и мокрая кромка: рвётся шумом, набегает и отходит. У каменной стенки её почти нет.
    let lap = sin(t * 0.9 + noise2(p.xz * 0.35) * 9.0) * 0.16;
    var foam = 0.0;
    if flat > 0.5 && wide > 0.0 && brink < 1.6 {
        // Кружево: пена держится по краям пузырей, а не сплошным пятном.
        let web = abs(noise2(p.xz * 3.1 + slope * 1.5 + vec2(t * 0.10, -t * 0.06)) - 0.5) + abs(noise2(p.xz * 8.3 - vec2(t * 0.16, t * 0.09)) - 0.5) * 0.8;
        let torn = smoothstep(0.34, 0.03, web) * (0.45 + 0.55 * noise2(p.xz * 0.9 + t * 0.03));
        let line = smoothstep(0.62 + lap, 0.12 + lap, brink);
        // Вторая, уходящая полоса.
        let tail = smoothstep(0.16, 0.0, abs(brink - 0.95 - lap * 1.8)) * 0.55;
        foam = torn * max(line * line, tail * 0.7);
        foam *= (0.12 + 0.88 * live) * smoothstep(0.6, 0.95, light_sky) * smoothstep(0.1, 0.7, wide) * (0.55 + 0.35 * knob.y) * calm;
    }

    let white = light * vec3(0.62, 0.64, 0.60);
    let shine = edge * (1.0 - foam);
    @if(SCENE) {
        // Где воды на палец, видно мокрый песок без зеркала.
        let film = smoothstep(0.0, 0.07, deep + 0.01);
        let inner = mix(under * mix(vec3(1.0), vec3(0.82, 0.84, 0.82), film), body, 1.0 - through);
        var c = mix(inner, mirror, shine * film);
        c = mix(c, white, foam * 0.8) + glint * (1.0 - foam) * film;
        out.color = main_pass_post_lighting_processing(pbr, vec4(c, 1.0));
    } @else {
        let film = smoothstep(-0.25, 0.35, in.uv.y + 0.5 * (1.0 - live));
        // Смешивание одно на все цвета: прозрачность по среднему, оттенок остаётся в цвете воды.
        // Здесь дно не преломляется, поэтому глубже оно прячется быстрее: иначе видны его ступени.
        let veil = 1.0 - dot(through, vec3(0.3, 0.45, 0.25)) * exp(-0.55 * path);
        let solid = 1.0 - (1.0 - veil) * (1.0 - shine * film);
        var c = body * veil * (1.0 - shine * film) + mirror * shine * film;
        let a = mix(solid, 1.0, foam * 0.8);
        c = mix(c, white, foam * 0.8) + glint * (1.0 - foam) * film;
        out.color = main_pass_post_lighting_processing(pbr, vec4(c / max(a, 0.02), a));
    }
    return out;
}
