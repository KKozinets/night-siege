// Отражённый свет: на каждые 4 м мира в шесть сторон — сколько там видно неба и какой свет приходит от стен и земли.
// Рисуется срезами объёмной текстуры, по нескольку за кадр (trace.rs), и накапливается, поэтому не шумит и не мерцает.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import night_siege::shaders::trace::{CUBE, FAR, ROWS, STEP, TOP, cells, cone, facts, march, paint};

/// x: номер среза, y: номер круга, от него зависит поворот лучей.
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> turn: vec4<f32>;

const RAYS: i32 = 24;

fn free(c: vec3<i32>) -> bool {
    if c.y >= TOP {
        return true;
    }
    let b = textureLoad(cells, clamp(c, vec3(0), vec3(1023, TOP - 1, 1023)), 0).r;
    return b == 0u || textureLoad(facts, vec2(i32(b), 0), 0).y != CUBE;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let side = at.y / ROWS;
    let row = at.y % ROWS;
    if row * STEP >= TOP {
        return vec4(0.0, 0.0, 0.0, select(0.5, 1.0, side == 2));
    }
    let s = select(1.0, -1.0, (side & 1) == 1);
    let axis = vec3<i32>(vec3(side / 2) == vec3(0, 1, 2));
    let n = vec3<f32>(axis) * s;
    // Середина куба может оказаться в стене: начинаем с первого свободного места в ту сторону, куда смотрит грань.
    let mid = vec3(at.x, row, i32(turn.x)) * STEP + STEP / 2;
    var o = vec3(-1.0);
    for (var k = 0; k <= STEP; k++) {
        let c = mid + vec3<i32>(n) * k;
        if free(c) {
            o = vec3<f32>(c) + 0.5;
            break;
        }
    }
    if o.x < 0.0 {
        return vec4(0.0, 0.0, 0.0, 0.3);
    }
    let u = vec3<f32>(axis.zxy);
    let v = cross(n, u);
    var light = vec3(0.0);
    var open = 0.0;
    for (var i = 0; i < RAYS; i++) {
        // Лучи по спирали, гуще к нормали: так же падает свет на ровную стену.
        let r2 = (f32(i) + 0.5) / f32(RAYS);
        let a = f32(i) * 2.39996323 + turn.y * 1.6180339;
        let d = normalize(n * sqrt(1.0 - r2) + (u * cos(a) + v * sin(a)) * sqrt(r2));
        let h = march(o, d, 160.0, 0.3, 0.15, 40);
        if h.t < FAR {
            light += min(paint(h, o, d, 0.3, 0.15), vec3(2.0));
        } else {
            open += 1.0;
        }
    }
    return vec4(light, open) / f32(RAYS);
}
