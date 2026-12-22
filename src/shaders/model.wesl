// Материал моделей: вещество по номеру из вершины, свет неба и вспышка раны по метке экземпляра.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let tag = get_tag(in.instance_index);
    let sky = f32(tag & 255u) / 255.0;
    let flash = f32((tag >> 8u) & 255u) / 255.0;
    let seed = f32((tag >> 16u) & 255u);
    // Место точки в самой модели: рисунок не плывёт, когда рука двигается.
    let q = vec3(in.uv, in.uv_b.x);
    let stuff = i32(in.uv_b.y + 0.5);
    // Издалека мелкий рисунок сливается, и его не считаем.
    let wide = length(fwidth(q));
    let near = 1.0 - smoothstep(0.002, 0.008, wide);

    var c = in.color.rgb;
    var rough = in.color.a;
    var metal = 0.0;
    var h = 0.0;
    let spot = noise(q * 9.0 + seed);
    if stuff == 1 {
        // Ткань: плетение, выцветшие места, засаленность. Оттенок у каждого свой.
        let tint = vec3(hash(vec3(seed, 1.0, 2.0)), hash(vec3(seed, 3.0, 4.0)), hash(vec3(seed, 5.0, 6.0)));
        c *= mix(vec3(1.0), 0.65 + 0.7 * tint.x + 0.25 * (tint - 0.5), step(0.5, seed) * 0.8);
        c *= 0.72 + 0.5 * spot;
        if near > 0.0 {
            // Нити видно только вплотную, иначе по экрану идёт рябь.
            let w = q * 1500.0;
            let thread = 1.0 - smoothstep(0.0003, 0.0009, wide);
            h = (sin(w.x + w.z) * sin(w.y)) * 0.00010 * thread + noise(q * 60.0) * 0.0012 * near;
        }
    } else if stuff == 2 {
        // Кожа: пятна, поры, вены.
        let vein = 1.0 - smoothstep(0.0, 0.09, abs(noise(q * 21.0 + seed) - 0.5));
        c *= 0.78 + 0.4 * noise(q * 32.0 + seed);
        c = mix(c, c * vec3(0.62, 0.66, 0.74), vein * 0.35);
        h = noise(q * 420.0) * 0.0005 * near;
        rough += (spot - 0.5) * 0.25;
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
    } else if stuff == 6 {
        c *= 0.55 + 0.9 * noise(q * 60.0 + seed);
        h = noise(q * 90.0) * 0.0016 * near;
    } else {
        let worn = smoothstep(0.66, 0.74, noise(q * 48.0) * 0.6 + spot * 0.4);
        c = mix(c * (0.82 + 0.3 * spot), c * 0.5 + 0.03, worn * 0.6);
        rough += worn * 0.2;
    }
    pbr.material.base_color = vec4(c, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.09, 1.0);
    pbr.material.metallic = metal;
    pbr.material.reflectance = vec3(select(0.4, 0.22, stuff == 1 || stuff == 2));
    if near > 0.0 && h != 0.0 {
        pbr.N = bump(pbr.N, in.world_position.xyz, h);
    }

    // Под крышей неба меньше, снизу свет слабее.
    let open = (sky * sky * 0.6 + sky * 0.4) * (0.72 + 0.28 * pbr.N.y) * mix(1.75, 1.0, smoothstep(0.35, 0.95, sky));
    pbr.diffuse_occlusion *= max(open, 0.03);
    pbr.specular_occlusion *= open * select(1.0, 0.25, stuff == 1 || stuff == 2);
    // Кожа и ткань у края чуть светлее: свет огибает форму.
    let rim = pow(1.0 - max(dot(pbr.N, pbr.V), 0.0), 4.0);
    if stuff == 1 || stuff == 2 {
        pbr.diffuse_occlusion *= 1.0 + rim * 0.7;
    }
    pbr.material.emissive = vec4(vec3(0.5, 0.03, 0.015) * flash * (0.35 + rim), 0.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
