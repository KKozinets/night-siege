// Материал блоков: слой массива текстур, рельеф, свет неба и ламп из вершин. Освещение и туман — стандартные.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{fog, globals},
};
@if(!PLAIN) import bevy_pbr::render::mesh_view_bindings::{view, lights};
@if(!PLAIN) import night_siege::shaders::heaven::rings;
import night_siege::shaders::trace::{colors, colors_sampler, facts, noise};
@if(TRACE) import night_siege::shaders::trace::{air_now, cells, clearness, cone, mirror as reflected};
@if(GLOW) import night_siege::shaders::trace::{glow_at, indoors, near_at, shaded, sunlit};
@if(TRACE) import bevy_pbr::render::pbr_types::{STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND};
@if(PLAIN) import bevy_pbr::render::{
    clustered_forward::{view_fragment_cluster_index, unpack_clusterable_object_index_ranges, get_clusterable_object_id},
    mesh_view_bindings::{view, lights, clustered_lights},
    mesh_view_types::{DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE},
    pbr_lighting::getDistanceAttenuation,
    pbr_bindings::material,
    pbr_types::pbr_input_new,
    shadows::{fetch_directional_shadow, fetch_spot_shadow},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(102) var details: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var details_sampler: sampler;
/// Номера слоёв: вода, стекло, асфальт, посевы.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> special: vec4<f32>;
/// Первый слой, который качается (трава стеблями), дёрн, тротуар, первый уличный слой стен.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> more: vec4<f32>;
/// x: 0 — без пятен, потёков и зерна, для слабых видеокарт. y, z: светящиеся слои, пламя и слизь.
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<uniform> rich: vec4<f32>;
/// x: слой красок.
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var<uniform> dyes: vec4<f32>;

/// x: насколько мокро на улице, y: насколько небо закрыто тучами или туманом, z: насколько сильно льёт. Погода лежит в текстуре,
/// а не в материале: правка материала заново готовит каждую сетку города, и кадр дёргается.
@if(TRACE)
fn weather() -> vec4<f32> {
    return air_now();
}
@if(!TRACE)
fn weather() -> vec4<f32> {
    return textureLoad(facts, vec2(0, 0), 0);
}

/// Второй грунт в клетке: номер слоя и его доля лежат вместо развёртки. Числа те же, что в relief.rs.
const MIXED: f32 = 4096.0;
struct Ground {
    /// Слой, который здесь виден, и сколько в нём от другого у самой границы.
    layer: i32,
    other: i32,
    uv: vec2<f32>,
    uv2: vec2<f32>,
    k: f32,
}
/// Граница грунтов рваная: доля второго в углах клетки сдвинута шумом по месту в мире.
fn ground(uv: vec2<f32>, layer: i32, p: vec3<f32>) -> Ground {
    let code = i32(round(uv.x - MIXED));
    let own = p.xz / select(4.0, 2.0, (code & 1) != 0);
    let by = p.xz / select(4.0, 2.0, (code & 2) != 0);
    let n = noise(vec3(p.x * 1.1, 0.0, p.z * 1.1)) * 0.65 + noise(vec3(p.x * 4.3, 0.0, p.z * 4.3)) * 0.35;
    // По обе стороны границы шум сдвигает её в одну и ту же сторону.
    let v = uv.y + (n - 0.5) * select(-1.1, 1.1, layer < (code >> 2u));
    let k = smoothstep(0.42, 0.58, v);
    if k > 0.5 {
        return Ground(code >> 2u, layer, by, own, 1.0 - k);
    }
    return Ground(layer, code >> 2u, own, by, k);
}
/// Краска белёсого слоя: её номер спрятан в целых повторах рисунка по v, 32 повтора на краску. Число то же, что `DYE` в kit.rs.
fn dye(v: f32, layer: f32) -> vec3<f32> {
    if layer < dyes.x + 0.5 || layer > more.x - 0.5 {
        return vec3(1.0);
    }
    let k = floor((v + 16.0) / 32.0) - 1.0;
    if k < 0.0 {
        return vec3(1.0);
    }
    return textureSampleLevel(colors, colors_sampler, (vec2(k % 8.0, floor(k / 8.0)) + 0.5) / 8.0, i32(dyes.x), 2.0).rgb;
}
/// Где ниже: туда стекает вода. Шум повёрнут и сдвинут сам собой, иначе края луж идут по его клеткам, как по линейке.
fn hollow(p: vec3<f32>) -> f32 {
    let r = vec2(0.80 * p.x - 0.60 * p.z, 0.60 * p.x + 0.80 * p.z);
    let w = vec2(noise(vec3(r * 0.71, 3.0)), noise(vec3(r * 0.71 + 19.0, 8.0))) - 0.5;
    let q = r + w * 2.2;
    let s = vec2(0.28 * q.x - 0.96 * q.y, 0.96 * q.x + 0.28 * q.y);
    let sum = noise(vec3(q * 0.23 + 11.0, 0.5)) * 0.60 + noise(vec3(s * 0.9, 1.5)) * 0.27 + noise(vec3((r + w * 0.5) * 3.1, 2.5)) * 0.10 + noise(vec3(s * 11.0, 4.5)) * 0.03;
    // Растянуто так, чтобы под водой было 3,5 % земли в сухой день и 29 % в ливень.
    return sum * 1.357 - 0.168;
}
@if(TRACE)
/// Как держит воду земля вокруг точки, плавно от клетки к клетке: у травы и бордюра лужа сходит на нет, а не обрывается по шву.
fn bowl(p: vec3<f32>, own: f32) -> f32 {
    let y = i32(floor(p.y - 0.1));
    let q = p.xz - 0.5;
    let i = floor(q);
    let f = q - i;
    var k = vec4(own);
    for (var n = 0; n < 4; n++) {
        let c = vec2<i32>(i) + vec2(n & 1, n >> 1u);
        let look = textureLoad(facts, vec2(i32(textureLoad(cells, vec3(c.x, y, c.y), 0).r), 0), 0);
        if look.y == 1.0 {
            k[n] = textureLoad(facts, vec2(i32(look.x) & 255, 2), 0).y;
        }
    }
    return min(own, mix(mix(k.x, k.y, f.x), mix(k.z, k.w, f.x), f.y));
}
/// Наклон нормали по осям развёртки: вправо и вниз по грани.
fn tilt(n: vec3<f32>, d: vec2<f32>) -> vec3<f32> {
    if abs(n.y) > 0.5 {
        // На скате «вниз» — вдоль ската, на полу — вдоль Z.
        if abs(n.y) < 0.95 {
            let right = normalize(vec3(n.z, 0.0, -n.x));
            return normalize(n + right * d.x + cross(right, n) * d.y);
        }
        return normalize(n + vec3(d.x, 0.0, d.y));
    }
    return normalize(n + cross(vec3(0.0, 1.0, 0.0), n) * d.x - vec3(0.0, d.y, 0.0));
}

/// Небо со стороны солнца светлее: стены, на которые солнце не попадает, различаются между собой, и дом остаётся объёмным.
fn toward(n: vec3<f32>, sky: f32, gloom: f32) -> f32 {
    return 1.0 + 0.24 * dot(n.xz, lights.directional_lights[0].direction_to_light.xz) * sky * (1.0 - 0.8 * gloom);
}

@if(PLAIN)
/// Весь прямой свет в точке, без бликов: солнце, лампы и фонарики. sky — сколько неба видно, под крышу солнце не попадает.
fn direct(p: vec4<f32>, n: vec3<f32>, at: vec2<f32>, sky: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    let z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), p);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let k = dot(n, lights.directional_lights[i].direction_to_light);
        if k > 0.0 {
            // Без карты теней солнце держится там, где видно всё небо: под кроной и навесом его почти нет.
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

@if(PLAIN)
/// Простые текстуры: одна выборка, свет без бликов и рельефа. Тени и углы держатся на свете вершин.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let air = weather();
    let layer = round(in.color.a * 255.0);
    let water = abs(layer - special.x) < 0.5;
    var uv = in.uv;
    if water {
        uv += vec2(globals.time * 0.012, globals.time * 0.008);
    }
    var pbr = pbr_input_new();
    pbr.material.flags = material.flags;
    pbr.world_position = in.world_position;
    pbr.frag_coord = in.position;
    let n = normalize(select(-in.world_normal, in.world_normal, is_front));
    let sky = in.color.r * 255.0 / 240.0;
    // Свет считается до отсечения листвы: после него программная видеокарта падает на поиске тени.
    let sun = direct(in.world_position, n, in.position.xy, sky);
    let dx = dpdx(in.world_position.xz) * 0.25;
    let dy = dpdy(in.world_position.xz) * 0.25;
    var paint = textureSample(colors, colors_sampler, uv, i32(layer));
    if in.uv.x > MIXED - 1.0 {
        let g = ground(in.uv, i32(layer), in.world_position.xyz);
        paint = mix(textureSampleGrad(colors, colors_sampler, g.uv, g.layer, dx, dy), textureSampleGrad(colors, colors_sampler, g.uv2, g.other, dx, dy), g.k);
    }
    paint = vec4(paint.rgb * dye(in.uv.y, layer), paint.a);
    var color = alpha_discard(material.flags, material.alpha_cutoff, paint);
    let glass = abs(layer - special.y) < 0.5 && paint.a < 0.7;
    if glass && color.a == 1.0 {
        // Вдали стекло сплошное: за ним темно, как в комнате днём.
        color = vec4(color.rgb * paint.a, 1.0);
    }
    // Дождь темнит всё, что смотрит вверх под открытым небом.
    color = vec4(color.rgb * (1.0 - 0.3 * air.x * smoothstep(0.75, 0.95, sky) * step(0.5, n.y)), color.a);
    let lamp = in.color.g * 255.0 / 240.0;
    // Те же свет неба, углы и свечи, что в полном шейдере ниже.
    let corner = 0.28 + 0.72 * in.color.b;
    let used = mix(1.75, 1.0, smoothstep(0.35, 0.95, sky));
    let hue = mix(vec3(0.76, 0.66, 0.55), vec3(1.0, 1.02, 1.06), 0.5 + 0.5 * n.y);
    let open = max((sky * sky * 0.55 + sky * 0.45) * corner * hue * used, vec3(0.03));
    let warm = vec3(1.0, 0.52, 0.2) * lamp * lamp * 0.9 * corner;
    let glow = select(0.0, 3.0, abs(layer - rich.y) < 0.5) + select(0.0, 0.35, abs(layer - rich.z) < 0.5);
    // 0.46 — столько рассеянного света отдаёт шершавая поверхность в стандартном материале.
    let light = (sun + lights.ambient_color.rgb * open * toward(n, sky, air.y) * 0.46) * view.exposure;
    var c = vec4(color.rgb * (light + warm + glow), color.a);
    if water || glass {
        // Стекло и вода отражают небо, под острым углом сильнее.
        let v = normalize(view.world_position.xyz - in.world_position.xyz);
        let edge = pow(1.0 - max(dot(n, v), 0.0), 4.0);
        let shine = (edge * 0.85 + 0.05) * smoothstep(0.4, 1.0, sky);
        c = vec4(c.rgb + fog.base_color.rgb * shine, max(c.a, shine));
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, c);
    return out;
}

@if(!PLAIN)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let air = weather();
    var pbr = pbr_input_from_standard_material(in, is_front);
    var layer = i32(round(in.color.a * 255.0));
    let dx = dpdx(in.world_position.xz) * 0.25;
    let dy = dpdy(in.world_position.xz) * 0.25;
    let mixed = in.uv.x > MIXED - 1.0;
    var two: Ground;
    if mixed {
        two = ground(in.uv, layer, in.world_position.xyz);
        layer = two.layer;
    }
    let water = abs(f32(layer) - special.x) < 0.5;
    let glass = abs(f32(layer) - special.y) < 0.5;
    // Асфальт, два слоя разметки и тротуар идут подряд.
    let street = f32(layer) > special.z - 0.5 && f32(layer) < more.z + 0.5;
    let green = f32(layer) > more.x - 0.5;
    // Где держатся лужи: с лучами ещё на плитке, крышах и утоптанной земле.
    var basin = select(0.0, 1.0, street);
    // Краска и стекло машин.
    var paint = 0.0;
    @if(TRACE) {
        let kind = textureLoad(facts, vec2(layer, 2), 0);
        basin = kind.y;
        paint = kind.z;
    }
    let p = in.world_position.xyz;
    let n = pbr.world_normal;
    let far = length(fwidth(p));
    var uv = in.uv;
    if water {
        uv += vec2(globals.time * 0.012, globals.time * 0.008);
    }
    // Плавное сглаживание само усредняет рисунок по кадрам, поэтому берёт слой почётче. Прозрачность та же, что в проходе глубины.
    var color = vec4(textureSampleBias(colors, colors_sampler, uv, layer, view.mip_bias).rgb, textureSample(colors, colors_sampler, uv, layer).a);
    var detail = textureSample(details, details_sampler, uv, layer);
    if mixed {
        let crisp = exp2(view.mip_bias);
        color = mix(textureSampleGrad(colors, colors_sampler, two.uv, two.layer, dx * crisp, dy * crisp), textureSampleGrad(colors, colors_sampler, two.uv2, two.other, dx * crisp, dy * crisp), two.k);
        detail = mix(textureSampleGrad(details, details_sampler, two.uv, two.layer, dx, dy), textureSampleGrad(details, details_sampler, two.uv2, two.other, dx, dy), two.k);
    }
    color = vec4(color.rgb * dye(in.uv.y, f32(layer)), color.a);
    // Краска вершины здесь несёт свет, а не цвет: оттенок, который она дала затенению углов, убираем.
    pbr.diffuse_occlusion = vec3(pbr.diffuse_occlusion.g);
    let nook = pbr.diffuse_occlusion.g;
    let sky = in.color.r * 255.0 / 240.0;
    let lamp = in.color.g * 255.0 / 240.0;
    var rough = detail.b;
    var slope = (detail.rg * 2.0 - 1.0) * 1.7;

    // Крупные пятна по месту в мире: стена не повторяет сама себя.
    var blot = 0.5;
    // Лужа: насколько эта точка под водой.
    var pool = 0.0;
    // Мокро без лужи.
    var damp = 0.0;
    if rich.x > 0.5 {
        blot = noise(p * 0.17) * 0.5 + noise(p * 0.55 + 7.0) * 0.3 + noise(p * 1.9 + 3.0) * 0.2;
    }
    @if(TRACE)
    if abs(textureLoad(facts, vec2(layer, 2), 0).w - 1.0) < 0.5 && abs(n.y) < 0.5 {
        // Обои надорваны по стыкам полос, где как: одна стена почти целая, с другой свисают лоскуты.
        let along = select(p.x, p.z, abs(n.x) > abs(n.z));
        let seam = abs(fract(along * 2.0 + 0.5) - 0.5) * 0.5;
        let w = p + vec3(0.0, noise(p * 9.0) * 0.05, 0.0);
        let k = noise(w * vec3(2.3, 1.5, 2.3)) * 0.50 + noise(w * 5.6 + 4.0) * 0.30 + noise(w * 15.0 + 9.0) * 0.20 + 0.10 * smoothstep(0.09, 0.0, seam);
        let brink = mix(0.67, 0.86, noise(p * 0.37 + 21.0)) + 0.4 * smoothstep(0.85, 0.99, sky);
        let torn = smoothstep(brink, brink + 0.008, k);
        let lip = smoothstep(brink - 0.018, brink - 0.004, k) - torn;
        let bare = vec3(0.300, 0.272, 0.230) * (0.62 + 0.55 * noise(p * 60.0) + 0.25 * noise(p * 7.0));
        color = vec4(mix(mix(color.rgb, vec3(0.60, 0.555, 0.455), lip * 0.8), bare, torn), color.a);
        // Отставший край отбрасывает тень на стену под собой.
        color = vec4(color.rgb * (1.0 - 0.45 * torn * smoothstep(brink + 0.045, brink + 0.008, k)), color.a);
    }
    var c = color.rgb * (0.62 + 0.76 * blot);
    if rich.x > 0.5 && !water && !glass && !green {
        // Мелкое зерно вблизи: точки текстуры не видно, даже если подойти вплотную.
        let near = 1.0 - smoothstep(0.003, 0.012, far);
        if near > 0.0 {
            let g = noise(p * 38.0) * 0.6 + noise(p * 97.0) * 0.4;
            c *= 1.0 + (g - 0.5) * 0.34 * near;
            rough += (g - 0.5) * 0.2 * near;
        }
        // На улице стены грязнее у земли и под дождевыми потёками, внутри дома дождя нет.
        let open = smoothstep(0.75, 0.95, sky);
        if abs(n.y) < 0.5 {
            let along = select(p.x, p.z, abs(n.x) > abs(n.z));
            let run = noise(vec3(along * 2.6, p.y * 0.16, 4.0)) * noise(vec3(along * 7.0, p.y * 0.35, 9.0));
            let foot = 1.0 - smoothstep(0.1, 1.9, p.y - 9.0 + (noise(p * 1.4) - 0.5) * 1.4);
            let dirt = clamp(smoothstep(0.26, 0.62, run) * 0.55 + max(foot, 0.0) * 0.5, 0.0, 0.8) * open;
            c = mix(c, c * vec3(0.42, 0.39, 0.33), dirt);
            rough = mix(rough, 0.95, dirt);
        } else if basin > 0.0 && n.y > 0.5 {
            // Лужи и мокрый асфальт в низинах.
            let low = hollow(p);
            // В дождь мокрое всё, а луж больше.
            let wet = max(smoothstep(0.62, 0.74, low), air.x) * open;
            var brim = 0.755 - 0.17 * air.x;
            @if(TRACE) {
                // На земле и крышах луж меньше, на скате воды нет.
                brim += (1.0 - basin) * 0.12 + (basin - bowl(p, basin)) * 0.5 + 0.6 * smoothstep(0.999, 0.985, n.y);
            }
            pool = smoothstep(brim, brim + 0.022, low) * open;
            damp = wet * smoothstep(0.9, 0.98, n.y) * mix(0.35, 1.0, air.x);
            c *= 1.0 - 0.45 * wet;
            // Край лужи темнее: там асфальт напитался водой.
            c *= 1.0 - 0.25 * smoothstep(brim - 0.05, brim, low) * open;
            rough = mix(mix(rough, 0.55, wet), 0.07, pool);
            slope *= 1.0 - pool;
            let away = distance(p, view.world_position.xyz);
            @if(!TRACE)
            if pool > 0.0 && air.z > 0.0 && away < 22.0 {
                slope += rings(p.xz, globals.time, air.z, 2) * pool * 0.7 * (1.0 - smoothstep(9.0, 22.0, away));
            }
            pbr.specular_occlusion *= (1.0 - pool) * (1.0 - 0.8 * air.y * wet);
        }
    }
    if water {
        // Без солнца вода тёмная: небо в ней отражается один раз, ниже, а рассеянный свет второго блика не даёт.
        c *= 1.0 - 0.6 * air.y;
        pbr.specular_occlusion *= 1.0 - air.y;
    }
    if air.x > 0.0 && !water && !glass && !(basin > 0.0 && rich.x > 0.5) && n.y > 0.5 {
        // Мокрые крыши, земля и трава темнее.
        let wet = air.x * smoothstep(0.75, 0.95, sky);
        c *= 1.0 - 0.3 * wet;
        rough = mix(rough, 0.6, wet * 0.7);
    }
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, vec4(c, color.a));
    pbr.material.perceptual_roughness = clamp(rough, 0.06, 1.0);
    pbr.material.reflectance = vec3(0.4);
    pbr.N = tilt(n, slope);

    // Свет неба гаснет от окна вглубь, углы темнее. Сверху он холодный, от земли и стен возвращается тёплым.
    let corner = 0.28 + 0.72 * in.color.b;
    let deep = sky * sky * 0.55 + sky * 0.45;
    let open = deep * corner;
    let top = 0.5 + 0.5 * pbr.N.y;
    // В комнате глаз привыкает: там рассеянного света больше, чем дал бы один просвет.
    let used = mix(1.75, 1.0, smoothstep(0.35, 0.95, sky));
    let hue = mix(vec3(0.76, 0.66, 0.55), vec3(1.0, 1.02, 1.06), top);
    pbr.diffuse_occlusion *= max(open * hue * used * toward(n, sky, air.y), vec3(0.03));
    pbr.specular_occlusion *= open;
    // Свеча и слизь: тёплый свет, уже посчитанный в вершинах. a = 0 — яркость не зависит от экспозиции.
    let warm = vec3(1.0, 0.52, 0.2) * lamp * lamp * 0.9 * corner;
    pbr.material.emissive = vec4(pbr.material.base_color.rgb * (warm + detail.a * vec3(3.0)), 0.0);
    @if(GLOW) {
        // Узкая улица темнее поля, а от освещённой стены напротив на неё ложится свет.
        // Пока свет не собран, картинка та же, что с одними отражениями.
        // На улице ближний свет темнит землю под машиной и лавкой и красит её отсветом стены; листве хватает своей тени.
        let inside = select(1.0, 1.0 - smoothstep(0.86, 0.99, sky), green);
        var room = vec4(0.0);
        if inside > 0.0 && !water {
            room = near_at(p, n, pbr.N);
            room.a *= inside;
        }
        let out_here = smoothstep(0.55, 0.9, sky) * textureLoad(facts, vec2(7, 1), 0).x * (1.0 - room.a);
        if out_here > 0.0 {
            let g = glow_at(p, n);
            pbr.diffuse_occlusion *= mix(1.0, 0.6 + 0.4 * g.a, out_here);
            pbr.material.emissive += vec4(pbr.material.base_color.rgb * g.rgb * corner * out_here * 1.3, 0.0);
        }
        // В комнате свет приходит из окон, от пятна солнца на полу и от стен, а не поровну отовсюду.
        let k = room.a;
        if k > 0.0 {
            let base = lights.ambient_color.rgb * 0.46 * view.exposure;
            let light = indoors(room.rgb, base) * nook * nook * (0.45 + 0.55 * corner);
            pbr.diffuse_occlusion *= 1.0 - k;
            pbr.specular_occlusion *= 1.0 - k;
            pbr.material.emissive += vec4(pbr.material.base_color.rgb * light * k, 0.0);
            // Штора просвечивает: с этой стороны видно и свет неба, и солнце, которое падает на неё с улицы.
            if textureLoad(facts, vec2(layer, 2), 0).w > 1.5 {
                let l = lights.directional_lights[0].direction_to_light;
                let back = near_at(p, -n, -n);
                var through = back.rgb * back.a * 0.45;
                let slant = -dot(n, l);
                if slant > 0.0 {
                    through += lights.directional_lights[0].color.rgb * view.exposure * slant * sunlit(p + l * 0.12, l, 120.0, 40) * 0.09;
                }
                let dyed = pbr.material.base_color.rgb;
                pbr.material.emissive += vec4(dyed * vec3<f32>(1.07, 1.0, 0.89) * through * k, 0.0);
            }
            // Крашеный пол, плитка и лак ловят свет окна.
            let gloss = 1.0 - clamp(rough, 0.0, 1.0);
            if gloss > 0.3 {
                let r_dir = reflect(-pbr.V, pbr.N);
                let edge = 0.035 + 0.965 * pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 5.0);
                let far_room = near_at(p, n, r_dir);
                pbr.material.emissive += vec4(indoors(far_room.rgb, base) * edge * gloss * gloss * far_room.a * nook * k * 1.6, 0.0);
            }
        }
    }
    @if(GLOW)
    if abs(f32(layer) - rich.w) < 0.5 && i32(round(in.color.r * 255.0)) % 20 == 3 {
        // Берёза: белая кора с чёрными чёрточками, у земли тёмная и грубая.
        let bark = dot(pbr.material.base_color.rgb, vec3(0.30, 0.59, 0.11));
        let line = smoothstep(0.66, 0.76, noise(vec3(p.x * 3.0, p.y * 13.0, p.z * 3.0))) + smoothstep(0.70, 0.80, noise(vec3(p.x * 2.0, p.y * 2.6, p.z * 2.0)));
        let white = vec3(0.62, 0.60, 0.55) * (0.75 + 1.2 * bark);
        pbr.material.base_color = vec4(mix(white, vec3(0.045, 0.04, 0.035), min(line, 1.0) * 0.9), pbr.material.base_color.a);
    }
    @if(GLOW)
    if green {
        // У каждого дерева и лужайки свой оттенок: рядом стоят тёмное и желтоватое.
        let own = noise(vec3(p.x * 0.11, 0.0, p.z * 0.11));
        var hue = mix(vec3(0.84, 0.95, 0.74), vec3(1.12, 1.04, 0.70), own);
        if abs(f32(layer) - more.x) < 0.5 || abs(f32(layer) - more.y) < 0.5 {
            // На газоне выгоревшие пятна вперемешку с сочными.
            let dry = smoothstep(0.52, 0.78, noise(vec3(p.x * 0.55, 3.0, p.z * 0.55)) * 0.7 + noise(vec3(p.x * 2.3, 5.0, p.z * 2.3)) * 0.3);
            hue = mix(hue, vec3(1.24, 1.0, 0.66), dry * 0.45) * vec3(0.80, 0.76, 0.84);
        }
        // Порода дерева записана в остатке от света неба: дуб, липа, берёза, тополь, старое.
        let kind = i32(round(in.color.r * 255.0)) % 20;
        if kind == 1 { hue *= vec3(0.80, 0.88, 0.74); }
        if kind == 3 { hue *= vec3(1.24, 1.12, 0.72); }
        if kind == 4 { hue *= vec3(0.72, 0.86, 1.05); }
        if kind == 5 { hue *= vec3(1.42, 1.04, 0.52); }
        // Живая зелень тусклее, чем кажется: на солнце яркий лист выглядел пластмассовым.
        let leaf = pbr.material.base_color.rgb * hue;
        pbr.material.base_color = vec4(mix(vec3(dot(leaf, vec3(0.30, 0.59, 0.11))), leaf, 0.94), pbr.material.base_color.a);
        pbr.material.emissive = vec4(pbr.material.emissive.rgb * hue, 0.0);
    }
    if green {
        // Солнце просвечивает сквозь лист.
        pbr.material.diffuse_transmission = 0.42;
        pbr.material.reflectance = vec3(0.18);
    }

    if pool > 0.0 {
        // Лужа отражает небо: под ногами видно асфальт, вдали она светлая.
        let edge = 0.02 + 0.98 * pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 5.0);
        let up = reflect(-pbr.V, pbr.N);
        let high = (0.45 + 0.55 * lights.ambient_color.rgb / max(max(lights.ambient_color.r, lights.ambient_color.g), max(lights.ambient_color.b, 0.0001))) * dot(fog.base_color.rgb, vec3(0.3, 0.5, 0.2)) * 0.62;
        let k = sqrt(saturate(up.y));
        let cloud = 0.85 + 0.3 * noise(vec3(up.xz / (abs(up.y) + 0.25) * 2.0 + p.xz * 0.05, 1.0));
        // Низко над землёй отражаются дома и деревья, а не небо.
        let bank = 0.28 + 0.72 * smoothstep(0.1, 0.8, up.y);
        var shine = edge * pool * smoothstep(0.4, 1.0, sky);
        @if(TRACE) {
            // С лучами отражение кладёт wet.wesl, здесь только мокрое дно.
            shine = 0.0;
        }
        pbr.material.base_color = vec4(pbr.material.base_color.rgb * (1.0 - shine) * (1.0 - 0.35 * pool), pbr.material.base_color.a);
        pbr.material.emissive += vec4(mix(fog.base_color.rgb, high, k) * cloud * bank * shine, 0.0);
    }
    // Стекло отражает небо, под острым углом сильнее.
    let mirror = water || (glass && color.a < 0.7);
    if mirror {
        let edge = pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 4.0);
        let up = reflect(-pbr.V, pbr.N);
        let cloud = 0.75 + 0.5 * noise(vec3(up.xz / (abs(up.y) + 0.25) * 2.0 + p.xz * 0.05, 1.0));
        var shine = clamp(edge * 0.85 + 0.05, 0.0, 1.0) * smoothstep(0.4, 1.0, sky) * cloud;
        var over = fog.base_color.rgb * (1.0 - 0.4 * air.y);
        @if(TRACE) {
            // В окне улица напротив. Стёкла чуть неровные, у каждого свой наклон.
            shine = clamp(edge * 0.9 + 0.12, 0.0, 1.0) * smoothstep(0.4, 1.0, sky);
            let pane = floor(p * 0.999 - n * 0.1);
            let bend = (vec3(noise(pane * 1.7 + p * 0.35), noise(pane * 2.3 + 5.0), noise(pane * 1.9 + p * 0.31 + 9.0)) - 0.5) * 0.02;
            let out_n = normalize(pbr.world_normal + bend);
            let away = distance(p, view.world_position.xyz);
            over = reflected(p + pbr.world_normal * 0.03, reflect(-pbr.V, out_n), cone() * away, 0.004, 56);
        }
        pbr.material.emissive += vec4(over * shine, 0.0);
        pbr.material.base_color.a = max(pbr.material.base_color.a, shine);
    }

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    @if(GLOW) {
        // Дальше карты теней тень солнца находит луч по сетке.
        let edge = lights.directional_lights[0].cascades[max(lights.directional_lights[0].num_cascades, 1u) - 1u].far_bound;
        let l = lights.directional_lights[0].direction_to_light;
        var lit = shaded(p);
        if -dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), in.world_position) > edge && dot(n, l) > 0.0 && sky > 0.4 && clearness(p) > 0.02 {
            lit *= sunlit(p + n * 0.06, l, 300.0, 48);
        }
        if lit < 0.999 {
            let dim = pbr.material.base_color.rgb * lights.ambient_color.rgb * pbr.diffuse_occlusion * 0.46 * view.exposure + pbr.material.emissive.rgb;
            out.color = vec4(mix(min(dim, out.color.rgb), out.color.rgb, lit), out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    @if(TRACE) {
        if (pbr.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) != STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND {
            // Сколько здесь блестит, узнает wet.wesl: числа там же.
            out.color.a = 1.0;
            if pool > 0.004 {
                out.color.a = 0.3 * (1.0 - pool);
            } else if paint > 0.0 {
                out.color.a = 0.5 - 0.2 * paint * (1.0 - 0.7 * smoothstep(0.3, 0.7, rough));
            } else if damp > 0.0 {
                out.color.a = 1.0 - 0.4 * damp;
            }
        }
    }
    return out;
}
