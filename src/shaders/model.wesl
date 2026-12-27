// Материал моделей: вещество по номеру из вершины, свет неба и вспышка раны по метке экземпляра.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
};
@if(!PLAIN) import bevy_pbr::render::mesh_view_bindings::lights;
@if(GLOW) import bevy_pbr::render::mesh_view_bindings::view;
@if(GLOW) import night_siege::shaders::trace::{indoors, near_at, shaded};
@if(PLAIN) import bevy_pbr::render::{
    clustered_forward::{view_fragment_cluster_index, unpack_clusterable_object_index_ranges, get_clusterable_object_id},
    mesh_view_bindings::{view, lights, clustered_lights},
    mesh_view_types::{DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE},
    pbr_lighting::getDistanceAttenuation,
    shadows::{fetch_directional_shadow, fetch_spot_shadow},
};

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.zyx + 31.32);
    return fract((r.x + r.y) * r.z);
}
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), t.x), t.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), t.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), t.x), t.y);
    return mix(a, b, t.z);
}
/// Нормаль с рельефом высоты h: наклон берётся из соседних точек экрана.
fn bump(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let dx = dpdx(p);
    let dy = dpdy(p);
    let a = cross(dy, n);
    let b = cross(n, dx);
    let det = dot(dx, a);
    let g = (a * dpdx(h) + b * dpdy(h)) * sign(det);
    return normalize(max(abs(det), 1e-9) * n - g);
}

@if(GLOW)
/// Мёртвая кожа вблизи: лиловые и желтоватые разводы, поры, местами влажный блеск. Живую не трогает: она теплее.
fn decay(q: vec3<f32>, skin: vec3<f32>, base: f32, seed: f32, near: f32) -> vec4<f32> {
    let cold = 1.0 - smoothstep(1.12, 1.35, skin.r / max(skin.g, 0.001));
    let livid = smoothstep(0.46, 0.74, noise(q * 15.0 + seed * 1.9) * 0.7 + noise(q * 44.0) * 0.3);
    let sallow = smoothstep(0.45, 0.75, noise(q * 11.0 - seed) * 0.75 + noise(q * 60.0) * 0.25);
    var c = mix(skin, skin * vec3(0.74, 0.60, 0.72), livid * 0.65 * cold);
    c = mix(c, c * vec3(1.12, 0.98, 0.66), sallow * 0.55 * cold);
    c *= 1.0 - 0.20 * smoothstep(0.55, 0.85, noise(q * 380.0)) * near;
    let damp = smoothstep(0.50, 0.75, noise(q * 19.0 + seed * 3.0));
    return vec4(c, base - damp * 0.24 * cold);
}

/// Черты лица: q — место на голове, лицо смотрит на −Z. Возвращает цвет и шероховатость.
fn face(q: vec3<f32>, skin: vec3<f32>, base: f32, dead: bool, seed: f32, wide: f32) -> vec4<f32> {
    var c = skin;
    var rough = base;
    let soft = max(wide * 0.7, 0.0004);
    let front = 1.0 - smoothstep(-0.056, -0.046, q.z);
    let side = sign(q.x);
    // Глаз — миндалина между двумя дугами век.
    let e = vec2(abs(q.x) - 0.031, q.y - 0.1575);
    let u = clamp(1.0 - pow(e.x / 0.0142, 2.0), 0.0, 1.0);
    let top = select(0.0058, 0.0066, dead) * sqrt(u);
    let low = -0.0046 * u;
    let open = smoothstep(-soft, soft, top - e.y) * smoothstep(-soft, soft, e.y - low) * step(0.001, u) * front;
    if dead {
        // Глазницы почернели, кожа в прожилках.
        let pit = exp(-dot(e * vec2(1.0, 1.35), e * vec2(1.0, 1.35)) / 0.00034) * front;
        c *= mix(vec3(1.0), vec3(0.30, 0.20, 0.22), pit * 0.9);
        let gums = exp(-(q.x * q.x / 0.0011 + pow(q.y - 0.087, 2.0) / 0.0006)) * front;
        c *= mix(vec3(1.0), vec3(0.42, 0.22, 0.22), gums * 0.8);
        @if(GLOW) {
            // Прожилки тонкие и местами, пятна тления с рваным краем: ровная сетка выглядела треснувшей скорлупой.
            let vein = 1.0 - smoothstep(0.0, 0.034, abs(noise(q * 46.0 + noise(q * 90.0) * 0.8 + seed * 3.0) - 0.5));
            c = mix(c, c * vec3(0.52, 0.46, 0.62), vein * 0.5 * smoothstep(0.42, 0.68, noise(q * 17.0 + seed * 5.0)));
            let rot = noise(q * 27.0 + seed) * 0.62 + noise(q * 83.0 + seed) * 0.26 + noise(q * 210.0) * 0.12;
            c = mix(c, vec3(0.12, 0.080, 0.062), smoothstep(0.58, 0.76, rot) * 0.6);
        }
        @if(!GLOW) {
            let vein = 1.0 - smoothstep(0.0, 0.05, abs(noise(q * 46.0 + seed * 3.0) - 0.5));
            c = mix(c, c * vec3(0.45, 0.40, 0.55), vein * 0.55);
            c = mix(c, vec3(0.13, 0.095, 0.075), smoothstep(0.66, 0.78, noise(q * 27.0 + seed)) * 0.7);
        }
    } else {
        // Румянец на щеках и носу, под глазами тень.
        let cheek = exp(-(pow(abs(q.x) - 0.045, 2.0) + pow(q.y - 0.128, 2.0)) / 0.0004) + exp(-(q.x * q.x + pow(q.y - 0.127, 2.0)) / 0.00016);
        c = mix(c, c * vec3(1.10, 0.86, 0.83), min(cheek, 1.0) * front * 0.6);
        c *= 1.0 - 0.22 * exp(-(e.x * e.x / 0.00016 + pow(e.y + 0.009, 2.0) / 0.00002)) * front;
        // Губы и линия рта.
        let m = vec2(abs(q.x) / 0.0215, q.y - 0.0965 - abs(q.x) * 0.03);
        let lip = clamp(1.0 - m.x * m.x, 0.0, 1.0);
        let bow = 0.0062 * sqrt(lip) * (1.0 - 0.22 * exp(-m.x * m.x * 40.0));
        let inside = smoothstep(-soft, soft, bow - m.y) * smoothstep(-soft, soft, m.y + 0.0072 * sqrt(lip)) * step(0.001, lip) * front;
        c = mix(c, skin * vec3(0.92, 0.55, 0.52), inside * 0.8);
        rough = mix(rough, 0.42, inside);
        c *= 1.0 - 0.75 * (1.0 - smoothstep(0.0006, 0.0006 + soft * 1.5, abs(m.y))) * smoothstep(1.12, 0.95, m.x) * front;
        // Брови: короткие волоски дугой.
        let b = abs(q.x) - 0.031;
        let arc = q.y - 0.1755 + b * b * 9.0 - b * 0.08;
        let thick = 0.0031 * (1.0 - smoothstep(0.006, 0.019, b)) * smoothstep(-0.021, -0.015, b);
        let hairs = 0.7 + 0.6 * noise(vec3(q.x * 900.0 + q.y * 500.0, q.y * 260.0, 1.0));
        c = mix(c, vec3(0.035, 0.022, 0.014), smoothstep(-soft, soft, thick - abs(arc)) * front * min(hairs, 1.0) * 0.9);
    }
    // Ноздри.
    let hole = vec2(abs(q.x) - 0.0062, q.y - 0.1185);
    c *= 1.0 - 0.85 * exp(-(hole.x * hole.x / 0.0000075 + hole.y * hole.y / 0.0000050)) * front;
    // Складка века и ресницы.
    let lash = abs(e.y - top - 0.0004) * step(0.001, u);
    c *= 1.0 - 0.8 * (1.0 - smoothstep(0.0008, 0.0008 + soft * 1.6, lash)) * step(0.001, u) * front;
    c *= 1.0 - 0.3 * (1.0 - smoothstep(0.0005, 0.0005 + soft * 2.0, abs(e.y - top - 0.0042))) * step(0.15, u) * front;
    // Сам глаз.
    let gaze = vec2(e.x + 0.0006, e.y - 0.0006);
    let r = length(gaze);
    var ball = select(vec3(0.50, 0.47, 0.43), vec3(0.40, 0.35, 0.20), dead);
    ball = mix(ball, vec3(0.42, 0.10, 0.07), smoothstep(0.006, 0.0142, abs(e.x)) * select(0.35, 0.75, dead));
    let tone = select(vec3(0.040, 0.022, 0.010), vec3(0.028, 0.045, 0.055), hash(vec3(floor(skin.x * 97.0), 2.0, 5.0)) > 0.5);
    let iris = select(tone, vec3(0.30, 0.31, 0.25), dead);
    ball = mix(iris * (0.5 + 110.0 * r), ball, smoothstep(0.0052 - soft, 0.0052 + soft, r));
    ball = mix(select(vec3(0.004), vec3(0.06, 0.05, 0.04), dead), ball, smoothstep(0.0021 - soft, 0.0021 + soft, r));
    // Веко бросает тень на глаз, в зрачке отражается небо.
    ball *= 0.45 + 0.55 * smoothstep(0.0, 0.0045, top - e.y);
    let spark = length(vec2(side * e.x, e.y) - vec2(-0.0016, 0.0022));
    ball += (1.0 - smoothstep(0.0006, 0.0006 + soft, spark)) * select(0.3, 0.1, dead);
    c = mix(c, ball, open);
    rough = mix(rough, select(0.35, 0.5, dead), open);
    return vec4(c, rough);
}

@if(PLAIN)
/// Весь прямой свет в точке, без бликов: солнце, лампы и фонарики. sky — сколько неба видно, под крышу солнце не попадает.
fn direct(p: vec4<f32>, n: vec3<f32>, at: vec2<f32>, sky: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    let z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), p);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let k = dot(n, lights.directional_lights[i].direction_to_light);
        if k > 0.0 {
            var open = smoothstep(0.74, 1.0, sky);
            if (lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && open > 0.0 {
                open = fetch_directional_shadow(i, p, n, z, at);
            }
            sum += lights.directional_lights[i].color.rgb * k * open;
        }
    }
    let list = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(at, z, false));
    for (var i = list.first_point_light_index_offset; i < list.first_rect_light_index_offset; i++) {
        let id = get_clusterable_object_id(i);
        let to = clustered_lights.data[id].position_radius.xyz - p.xyz;
        let far = dot(to, to);
        let dir = to * inverseSqrt(max(far, 0.0001));
        var k = max(dot(n, dir), 0.0) * getDistanceAttenuation(far, clustered_lights.data[id].color_inverse_square_range.w);
        let flags = clustered_lights.data[id].flags;
        if i >= list.first_spot_light_index_offset {
            let cone = clustered_lights.data[id].light_custom_data;
            var axis = vec3(cone.x, sqrt(max(0.0, 1.0 - cone.x * cone.x - cone.y * cone.y)), cone.y);
            if (flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u {
                axis.y = -axis.y;
            }
            let edge = saturate(dot(-axis, dir) * cone.z + cone.w);
            k *= edge * edge;
            if k > 0.0 && (flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                k *= fetch_spot_shadow(id, p, n, clustered_lights.data[id].shadow_map_near_z, at);
            }
        }
        sum += clustered_lights.data[id].color_inverse_square_range.rgb * k;
    }
    return sum / 3.14159265;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let tag = get_tag(in.instance_index);
    let sky = f32(tag & 255u) / 255.0;
    let flash = f32((tag >> 8u) & 255u) / 255.0;
    let seed = f32((tag >> 16u) & 255u);
    let sought = f32((tag >> 24u) & 1u);
    // Место точки в самой модели: рисунок не плывёт, когда рука двигается.
    let q = vec3(in.uv, in.uv_b.x);
    let stuff = i32(in.uv_b.y + 0.5);
    // Издалека мелкий рисунок сливается, и его не считаем.
    let wide = length(fwidth(q));
    @if(PLAIN)
    let near = 0.0;
    @else
    let near = 1.0 - smoothstep(0.002, 0.008, wide);

    var c = in.color.rgb;
    var rough = in.color.a;
    var metal = 0.0;
    var h = 0.0;
    let spot = noise(q * 9.0 + seed);
    if stuff == 1 || stuff == 10 {
        // На живом одежда целая: заломы мельче, грязи нет.
        let worn = select(1.0, 0.3, stuff == 10);
        // Ткань: плетение, выцветшие места, засаленность. Оттенок у каждого свой.
        let tint = vec3(hash(vec3(seed, 1.0, 2.0)), hash(vec3(seed, 3.0, 4.0)), hash(vec3(seed, 5.0, 6.0)));
        c *= mix(vec3(1.0), 0.65 + 0.7 * tint.x + 0.25 * (tint - 0.5), step(0.5, seed) * 0.8);
        c *= mix(0.97, 0.72 + 0.5 * spot, worn);
        if near > 0.0 {
            // Нити видно только вплотную, иначе по экрану идёт рябь.
            let w = q * 1500.0;
            let thread = 1.0 - smoothstep(0.0003, 0.0009, wide);
            h = (sin(w.x + w.z) * sin(w.y)) * 0.00010 * thread + noise(q * 60.0) * 0.0012 * near;
        }
        @if(GLOW) {
            // Мятая ткань: заломы и грязь видно шагов с пятнадцати, а не только вплотную.
            let mid = 1.0 - smoothstep(0.006, 0.020, wide);
            if mid > 0.0 {
                let bend = noise(q * 9.0 + seed * 1.7) * 2.2;
                let crease = 1.0 - abs(noise(vec3(q.x * 21.0 + bend, q.y * 13.0 - bend, q.z * 21.0) + seed) * 2.0 - 1.0);
                // Вплотную заломы вылеплены в самой сетке, рисованные только помогают.
                let far = mix(0.40, 1.0, smoothstep(0.0015, 0.0050, wide));
                h += crease * crease * 0.0085 * mid * far * worn;
                c *= mix(1.0, 0.60 + 0.52 * crease, mid * far * worn);
                let soil = smoothstep(0.50, 0.78, noise(q * 13.0 + seed * 2.3) * 0.65 + noise(q * 41.0) * 0.35);
                c = mix(c, c * vec3(0.50, 0.43, 0.34) + vec3(0.006, 0.005, 0.003), soil * 0.75 * mid * smoothstep(0.3, 1.0, worn));
                // Засохшая кровь неровная: корка темнее, у краёв ткань просвечивает.
                let blood = smoothstep(2.2, 4.0, in.color.r / (in.color.g + 0.002)) * mid * smoothstep(0.3, 1.0, worn);
                let crust = noise(q * 58.0 + seed) * 0.6 + noise(q * 170.0) * 0.4;
                c *= mix(1.0, 0.45 + 1.1 * crust, blood);
                rough = mix(rough, 0.50, blood * smoothstep(0.45, 0.75, noise(q * 15.0 + seed * 4.0)));
            }
            // Нитка неровная, местами ворс и катышки: без них ткань вблизи гладкая, как пластик.
            let nap = 1.0 - smoothstep(0.0012, 0.0045, wide);
            if nap > 0.0 {
                let slub = noise(q * vec3(420.0, 45.0, 420.0)) * 0.5 + noise(q * vec3(60.0, 420.0, 60.0)) * 0.5;
                let lint = noise(q * 230.0 + seed);
                c *= 1.0 + ((slub - 0.5) * 0.55 + (lint - 0.5) * 0.30) * nap;
                h += (slub * 0.00045 + lint * 0.00035) * nap;
            }
            // Саржа: косые рубчики на ткани, видно в двух шагах.
            let rib = 1.0 - smoothstep(0.0004, 0.0013, wide);
            if rib > 0.0 {
                let twill = sin((q.x + q.z) * 1900.0 + q.y * 1500.0);
                h += twill * 0.00012 * rib;
                c *= 1.0 + (twill * 0.10 + (noise(q * vec3(900.0, 60.0, 900.0)) - 0.5) * 0.22) * rib;
            }
        }
    } else if stuff == 2 {
        // Кожа: пятна, поры, вены.
        // У живых она теплее мёртвой: пятна слабее, поры мельче, без крупной зыби.
        let live = smoothstep(1.35, 1.55, c.r / max(c.g, 0.001));
        let vein = 1.0 - smoothstep(0.0, 0.09, abs(noise(q * 21.0 + seed) - 0.5));
        c *= mix(0.78 + 0.4 * noise(q * 32.0 + seed), 0.93 + 0.12 * noise(q * 55.0 + seed) + 0.05 * noise(q * 420.0), live);
        c = mix(c, c * vec3(0.62, 0.66, 0.74), vein * mix(0.35, 0.10, live));
        h = mix(noise(q * 420.0) * 0.0005, noise(q * 1300.0) * 0.00009, live) * near;
        rough += (spot - 0.5) * mix(0.25, 0.10, live);
        @if(GLOW) {
            let d = decay(q, c, rough, seed, near);
            c = d.rgb;
            rough = d.a;
        }
    } else if stuff == 3 {
        // Металл: потёртости вдоль, ржавчина в пятнах.
        let line = noise(q * vec3(40.0, 40.0, 900.0)) * near;
        let rust = smoothstep(0.62, 0.8, noise(q * 26.0 + 3.0) * 0.7 + noise(q * 90.0) * 0.3);
        metal = 0.85 * (1.0 - rust);
        c = mix(c * (0.75 + 0.5 * line), vec3(0.13, 0.05, 0.02), rust * 0.8);
        rough = clamp(rough + (line - 0.5) * 0.25 + rust * 0.4, 0.2, 1.0);
        h = line * 0.00012;
    } else if stuff == 4 {
        // Дерево: волокно вдоль самой длинной стороны модели.
        let grain = noise(q * vec3(150.0, 150.0, 9.0)) * 0.6 + noise(q * vec3(420.0, 420.0, 20.0)) * 0.4;
        c *= 0.55 + 0.85 * grain;
        h = grain * 0.0005 * near;
    } else if stuff == 5 {
        c *= 0.85 + 0.3 * noise(q * 140.0);
        h = noise(q * 700.0) * 0.0002 * near;
    } else if stuff == 7 || stuff == 8 {
        c *= 0.86 + 0.26 * noise(q * 32.0 + seed);
        let f = face(q, c, rough, stuff == 8, seed, wide);
        c = f.rgb;
        rough = f.a;
        h = noise(q * 420.0) * 0.0004 * near;
        @if(GLOW)
        if stuff == 8 {
            let d = decay(q, c, rough, seed, near);
            c = d.rgb;
            rough = d.a;
            // Морщины на лбу и у глаз.
            let line = 1.0 - abs(noise(vec3(q.x * 30.0, q.y * 150.0, q.z * 30.0) + noise(q * 40.0) * 1.3 + seed) * 2.0 - 1.0);
            let brow = smoothstep(0.155, 0.185, q.y) * (1.0 - smoothstep(-0.05, -0.03, q.z));
            h += line * line * 0.0011 * brow * near;
            c *= 1.0 - (1.0 - line) * 0.22 * brow;
        }
    } else if stuff == 9 {
        // Волосы: пряди сверху вниз.
        let lock = noise(q * vec3(130.0, 14.0, 130.0) + seed);
        let hair = noise(q * vec3(620.0, 30.0, 620.0));
        c *= 0.45 + 0.75 * lock + 0.5 * hair * near;
        h = (lock * 0.0022 + hair * 0.0007) * near;
        rough += (hair - 0.5) * 0.3;
    } else if stuff == 6 {
        c *= 0.55 + 0.9 * noise(q * 60.0 + seed);
        h = noise(q * 90.0) * 0.0016 * near;
        @if(GLOW) {
            // Кровь подсохла коркой, влажная только местами.
            let crust = noise(q * 58.0 + seed) * 0.6 + noise(q * 170.0) * 0.4;
            c *= mix(vec3(0.42, 0.50, 0.55), vec3(1.55, 1.25, 1.1), crust);
            rough = mix(max(rough, 0.72), rough, smoothstep(0.46, 0.72, noise(q * 15.0 + seed * 4.0)));
        }
    } else {
        let worn = smoothstep(0.66, 0.74, noise(q * 48.0) * 0.6 + spot * 0.4);
        c = mix(c * (0.82 + 0.3 * spot), c * 0.5 + 0.03, worn * 0.6);
        rough += worn * 0.2;
    }
    let soft = stuff == 1 || stuff == 2 || stuff >= 7;
    pbr.material.base_color = vec4(c, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.09, 1.0);
    pbr.material.metallic = metal;
    pbr.material.reflectance = vec3(select(0.4, 0.22, soft));
    if h != 0.0 {
        pbr.N = bump(pbr.N, in.world_position.xyz, h);
    }

    let nook = pbr.diffuse_occlusion.g;
    // Под крышей неба меньше, снизу свет слабее.
    var open = (sky * sky * 0.6 + sky * 0.4) * (0.72 + 0.28 * pbr.N.y) * mix(1.75, 1.0, smoothstep(0.35, 0.95, sky)) * (1.0 + 0.24 * dot(pbr.N.xz, lights.directional_lights[0].direction_to_light.xz) * sky);
    @if(GLOW)
    // Форма читается и в тени: сверху и со стороны солнца света больше, снизу и сзади меньше.
    open *= mix(1.0, (0.86 + 0.34 * pbr.N.y) * (1.0 + 0.30 * dot(pbr.N.xz, lights.directional_lights[0].direction_to_light.xz)), sky);
    pbr.diffuse_occlusion *= max(open, 0.03);
    pbr.specular_occlusion *= open * select(select(1.0, 0.35, stuff == 6), 0.25, soft);
    // Кожа и ткань у края чуть светлее: свет огибает форму.
    let rim = pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 4.0);
    if soft {
        pbr.diffuse_occlusion *= 1.0 + rim * 0.7;
    }
    var room = vec3(0.0);
    @if(GLOW) {
        // В комнате фигура освещена окном, как и всё вокруг: сторона к свету светлее, спина в тени.
        let inside = 1.0 - smoothstep(0.86, 0.99, sky);
        if inside > 0.0 {
            let r = near_at(in.world_position.xyz, normalize(in.world_normal), pbr.N);
            let k = r.a * inside;
            let base = lights.ambient_color.rgb * 0.46 * view.exposure;
            room = c * (1.0 - metal * 0.2) * indoors(r.rgb, base) * nook * (1.0 + rim * select(0.0, 0.7, soft)) * k;
            pbr.diffuse_occlusion *= 1.0 - k;
        }
    }
    pbr.material.emissive = vec4(room + vec3(0.5, 0.03, 0.015) * flash * (0.35 + rim) + (c * 0.35 + vec3(0.30, 0.27, 0.20) * rim) * sought, 0.0);

    var out: FragmentOutput;
    @if(PLAIN)
    let glint = pow(max(dot(pbr.N, normalize(pbr.V + vec3(0.0, 1.0, 0.0))), 0.0), 24.0) * metal * 0.5;
    @if(PLAIN)
    out.color = vec4((c * (1.0 - metal * 0.4) + glint) * (direct(in.world_position, pbr.N, in.position.xy, sky) + lights.ambient_color.rgb * pbr.diffuse_occlusion * 0.46) * view.exposure + pbr.material.emissive.rgb, 1.0);
    @else
    out.color = apply_pbr_lighting(pbr);
    @if(GLOW) {
        let lit = shaded(in.world_position.xyz);
        if lit < 0.999 {
            let dim = c * lights.ambient_color.rgb * pbr.diffuse_occlusion * 0.46 * view.exposure + pbr.material.emissive.rgb;
            out.color = vec4(mix(min(dim, out.color.rgb), out.color.rgb, lit), out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
