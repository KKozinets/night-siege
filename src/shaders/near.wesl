// Свет в комнатах: вокруг глаз на каждый метр в шесть сторон — сколько света приходит из окон, от пятен солнца, стен и мебели.
// Объём 64×24×64 м ездит за глазами по кругу: клетка мира всегда лежит на одном и том же месте. Рисуется срезами в плоскую
// картинку, её trace.rs кладёт рядом с дальним светом. Прошлый круг виден лучам, поэтому свет отражается много раз.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, lights};
import night_siege::shaders::trace::{AGES, BOX, CUBE, FAR, FLAME, LEAFY, NEAR_X, NEAR_Y, POND, TOP, Hit, air_now, cells, face, facts, layer_of, march, near_slot, openness, glow, sunlit};

struct Turn {
    /// Срез, который по счёту круг, сколько прошлых кругов помнить, сколько сторона картинки сдвинута.
    now: vec4<f32>,
    /// Клетка глаз сейчас и когда этот срез рисовали в прошлый раз; w: 1 — тот раз был.
    here: vec4<f32>,
    was: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> turn: Turn;

const RAYS: i32 = 32;

fn free(c: vec3<i32>) -> bool {
    if c.y >= TOP {
        return true;
    }
    if c.y < 0 {
        return false;
    }
    let b = textureLoad(cells, clamp(c, vec3(0), vec3(1023, TOP - 1, 1023)), 0).r;
    return b == 0u || textureLoad(facts, vec2(i32(b), 0), 0).y != CUBE;
}
/// Клетка мира, которая лежит на месте a, когда глаза в клетке e, а сторона объёма n.
fn unfold(a: i32, e: i32, n: i32) -> i32 {
    let low = e - n / 2;
    return low + (((a - low) % n) + n) % n;
}
fn covers(c: vec3<i32>, e: vec3<i32>) -> bool {
    let half = vec3(NEAR_X, NEAR_Y, NEAR_X) / 2;
    return all(c >= e - half) && all(c < e + half);
}
/// Свет того, во что попал луч: солнце, а вместо общего рассеянного света — прошлый круг этого же объёма.
fn bounce(h: Hit, o: vec3<f32>, d: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let look = textureLoad(facts, vec2(i32(h.block), 0), 0);
    if look.y == FLAME {
        // Свет свечи уже лежит в вершинах.
        return vec3(0.0);
    }
    if look.y == POND {
        return sky * 0.3;
    }
    let p = o + d * h.t;
    let color = face(max(layer_of(look, h.n), 0), p, h.n, 0.25 + 0.2 * h.t).rgb;
    let sun = lights.directional_lights[0].direction_to_light;
    let shine = lights.directional_lights[0].color.rgb * max(dot(h.n, sun), 0.0) * view.exposure;
    var light = vec3(0.0);
    if dot(shine, vec3(1.0)) > 0.002 {
        light = shine * sunlit(p + h.n * 0.02, sun, 120.0, 40) / 3.14159265;
    }
    let was = vec3<i32>(turn.was.xyz);
    let c = h.cell + vec3<i32>(h.n) * select(0, 1, look.y == CUBE);
    var back = vec4(0.0);
    if turn.was.w > 0.5 && covers(c, was) && covers(c, vec3<i32>(turn.here.xyz)) {
        back = textureLoad(glow, near_slot(c, h.n), 0);
    }
    if back.a > 0.0 {
        return color * (light + back.rgb);
    }
    let s = openness(h.cell, h.n);
    return color * (light + sky * (s * s * 0.55 + s * 0.45) * 0.88);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let side = at.y / NEAR_Y;
    let here = vec3<i32>(turn.here.xyz);
    let c = vec3(unfold(at.x, here.x, NEAR_X), unfold(at.y % NEAR_Y, here.y, NEAR_Y), unfold(i32(turn.now.x), here.z, NEAR_X));
    if !free(c) {
        return vec4(0.0);
    }
    let axis = vec3<i32>(vec3(side / 2) == vec3(0, 1, 2));
    let n = vec3<f32>(axis) * select(1.0, -1.0, (side & 1) == 1);
    let u = vec3<f32>(axis.zxy);
    let v = cross(n, u);
    let o = vec3<f32>(c) + 0.5;
    // Небо светит столько же, сколько общий свет на улице, у земли чуть теплее.
    let sky = lights.ambient_color.rgb * 0.46 * view.exposure;
    // У солнца небо ярче и его цвета, напротив темнее: окно на закат и окно на север освещают комнату по-разному.
    let to_sun = lights.directional_lights[0].direction_to_light;
    let beam = lights.directional_lights[0].color.rgb;
    let gray = max(dot(beam, vec3(0.3333)), 0.0001);
    let clear = saturate(gray / max(dot(lights.ambient_color.rgb, vec3(0.3333)) * 6.0, 0.0001));
    let near_sun = mix(vec3(1.0), beam / gray, 0.6);
    var sum = vec3(0.0);
    for (var i = 0; i < RAYS; i++) {
        let r2 = (f32(i) + fract(0.5 + turn.now.y * 0.6180340)) / f32(RAYS);
        let a = f32(i) * 2.39996323 + turn.now.y * 1.6180339;
        let d = normalize(n * sqrt(1.0 - r2) + (u * cos(a) + v * sin(a)) * sqrt(r2) + 0.0001);
        let h = march(o, d, 90.0, 0.2, 0.15, 48);
        if h.t < FAR {
            sum += min(bounce(h, o, d, sky), vec3(4.0));
        } else {
            let q = saturate(dot(d, to_sun) * 0.5 + 0.5);
            let halo = q * q * q;
            sum += sky * mix(vec3(1.05, 1.0, 0.95), vec3(0.96, 1.0, 1.08), saturate(d.y)) * mix(vec3(1.0), 0.8 + near_sun * 1.1 * halo, clear);
        }
    }
    sum /= f32(RAYS);
    // Круги складываются поровну: лучи каждый раз идут в другие стороны, и среднее по многим кругам стоит на месте.
    // Когда новый круг весил одинаково много, метровые пятна света на полу и стенах пульсировали.
    var laps = 0.0;
    if turn.was.w > 0.5 && covers(c, vec3<i32>(turn.was.xyz)) {
        let old = textureLoad(glow, vec3(at + vec2(i32(turn.now.w), 0), i32(turn.now.x)), 0);
        if old.a > 0.0 {
            laps = min(round(old.a * AGES), turn.now.z);
            sum = mix(old.rgb, sum, 1.0 / (laps + 1.0));
        }
    }
    return vec4(sum, min(laps + 1.0, AGES) / AGES);
}
