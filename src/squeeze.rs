//! Сжатие красок для видеокарты: BC7, шестой режим. Квадрат 4×4 точки занимает 16 байт вместо 64, поэтому слои
//! в 1024 точки влезают в память. Режим один и считается быстро: два крайних цвета и шестнадцать ступеней между ними.

fn block(p: &[[f32; 4]; 16]) -> [u8; 16] {
    let mean: [f32; 4] = std::array::from_fn(|k| p.iter().map(|c| c[k]).sum::<f32>() / 16.0);
    // Прямая, вдоль которой цвета квадрата разбросаны сильнее всего.
    let mut cov = [[0.0f32; 4]; 4];
    for c in p {
        let d: [f32; 4] = std::array::from_fn(|k| c[k] - mean[k]);
        for (i, row) in cov.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v += d[i] * d[j];
            }
        }
    }
    let mut axis = cov[(0..4).max_by(|&a, &b| cov[a][a].total_cmp(&cov[b][b])).unwrap_or(0)];
    for _ in 0..4 {
        let next: [f32; 4] = std::array::from_fn(|i| (0..4).map(|j| cov[i][j] * axis[j]).sum());
        let long = next.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        if long < 1e-6 {
            break;
        }
        axis = next.map(|v| v / long);
    }
    let dot = |a: &[f32; 4], b: &[f32; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let size = dot(&axis, &axis).max(1e-9);
    let (mut lo, mut hi) = (0.0f32, 0.0f32);
    for c in p {
        let t = dot(&std::array::from_fn(|k| c[k] - mean[k]), &axis) / size;
        (lo, hi) = (lo.min(t), hi.max(t));
    }
    // Край прямой: по семь бит на краску и общий младший бит.
    let end = |t: f32| -> ([i32; 4], i32) {
        let e: [f32; 4] = std::array::from_fn(|k| (mean[k] + axis[k] * t).clamp(0.0, 255.0));
        let near = |b: i32| e.map(|v| (((v - b as f32) * 0.5).round() as i32).clamp(0, 127) * 2 + b);
        let miss = |q: [i32; 4]| (0..4).map(|k| (q[k] as f32 - e[k]).powi(2)).sum::<f32>();
        let (a, b) = (near(0), near(1));
        if miss(a) < miss(b) { (a, 0) } else { (b, 1) }
    };
    let (mut a, mut b) = (end(lo), end(hi));
    let line: [f32; 4] = std::array::from_fn(|k| (b.0[k] - a.0[k]) as f32);
    let size = dot(&line, &line).max(1e-9);
    let mut at: [u8; 16] = std::array::from_fn(|i| ((dot(&std::array::from_fn(|k| p[i][k] - a.0[k] as f32), &line) / size * 15.0).round()).clamp(0.0, 15.0) as u8);
    // У первой точки старший бит ступени не хранится: он обязан быть нулём.
    if at[0] > 7 {
        std::mem::swap(&mut a, &mut b);
        at = at.map(|v| 15 - v);
    }
    let (mut out, mut n) = (1u128 << 6, 7);
    let mut put = |v: u128, bits: u32| {
        out |= v << n;
        n += bits;
    };
    for k in 0..4 {
        put((a.0[k] >> 1) as u128, 7);
        put((b.0[k] >> 1) as u128, 7);
    }
    put(a.1 as u128, 1);
    put(b.1 as u128, 1);
    for (i, v) in at.iter().enumerate() {
        put(*v as u128, if i == 0 { 3 } else { 4 });
    }
    out.to_le_bytes()
}

/// Картинка n×n, по четыре байта на точку, квадратами 4×4. У картинок меньше квадрата крайние точки повторяются.
pub fn pack(n: usize, data: &[u8]) -> Vec<u8> {
    let side = n.div_ceil(4);
    (0..side * side)
        .flat_map(|i| {
            block(&std::array::from_fn(|k| {
                let (x, y) = ((i % side * 4 + k % 4).min(n - 1), (i / side * 4 + k / 4).min(n - 1));
                std::array::from_fn(|c| data[(y * n + x) * 4 + c] as f32)
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Точка k сжатого квадрата, как её читает видеокарта.
    fn unpack(b: &[u8], k: usize) -> [u8; 4] {
        const STEPS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
        let v = u128::from_le_bytes(b.try_into().expect("квадрат — 16 байт"));
        let bits = |from: u32, n: u32| (v >> from & ((1 << n) - 1)) as i32;
        let w = STEPS[if k == 0 { bits(65, 3) } else { bits(64 + 4 * k as u32, 4) } as usize];
        std::array::from_fn(|c| {
            let (a, b) = (bits(7 + 14 * c as u32, 7) * 2 + bits(63, 1), bits(14 + 14 * c as u32, 7) * 2 + bits(64, 1));
            ((a * (64 - w) + b * w + 32) >> 6) as u8
        })
    }

    /// Плавный переход и ровный цвет после сжатия почти не меняются.
    #[test]
    fn colors_survive() {
        let data: Vec<u8> = (0..64).flat_map(|i| [40 + (i % 8) * 6, 90 + (i / 8) * 2, 60 + (i % 8) * 3, 255]).collect();
        let out = pack(8, &data);
        assert_eq!(out.len(), 64);
        for (x, y) in (0..64).map(|i| (i % 8, i / 8)) {
            let q = y / 4 * 2 + x / 4;
            let c = unpack(&out[q * 16..q * 16 + 16], y % 4 * 4 + x % 4);
            assert!((0..4).all(|k| c[k].abs_diff(data[(y * 8 + x) * 4 + k]) <= 6), "{x} {y}: {c:?}");
        }
        assert_eq!(pack(1, &[10, 20, 30, 255]).len(), 16);
    }
}
