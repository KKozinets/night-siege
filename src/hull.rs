//! Обшивка: гладкие поверхности по сечениям, тела вращения, стойки между двумя точками.
//! Из них собраны самолёт (`plane`) и крупный хлам на полосе (`litter`). Мелочь складывают из брусков `shapes`.
use crate::shapes::{Block, Ink, Solid};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Клетка обшивки между двумя сечениями.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Skin,
    /// Проём: ничего нет.
    Hole,
    /// Круглое окно: обшивка вокруг, стекло и обод отдельно.
    Port,
}

/// Углов у круглого окна.
const ROUND: usize = 16;

/// Растянуть обшивку по сечениям. Точки каждого сечения идут в одну сторону, у замкнутого последняя соединяется с первой.
/// out — с какой стороны лицо: 1 или −1, смотря как идут точки. ink и cell спрашивают по номеру сечения и точки.
/// Отдаёт обод каждого круглого окна.
pub fn skin(s: &mut Solid, rows: &[Vec<Vec3>], closed: bool, out: f32, ink: impl Fn(usize, usize, Vec3) -> Ink, cell: impl Fn(usize, usize) -> Cell) -> Vec<Vec<Vec3>> {
    let (n, m) = (rows.len(), rows[0].len());
    let normal = |i: usize, k: usize| {
        let along = rows[(i + 1).min(n - 1)][k] - rows[i.saturating_sub(1)][k];
        let across = if closed { rows[i][(k + 1) % m] - rows[i][(k + m - 1) % m] } else { rows[i][(k + 1).min(m - 1)] - rows[i][k.saturating_sub(1)] };
        // У сошедшегося в точку конца соседи совпадают: берём соседнее сечение.
        let across = if across.length_squared() > 1e-10 { across } else {
            let j = if i == 0 { 1 } else { i - 1 };
            rows[j][(k + 1) % m] - rows[j][(k + m - 1) % m]
        };
        (along.cross(across) * out).normalize_or(Vec3::Y)
    };
    let ids: Vec<Vec<u32>> = (0..n).map(|i| (0..m).map(|k| s.push(rows[i][k], normal(i, k), ink(i, k, rows[i][k]))).collect()).collect();
    let mut rims = vec![];
    for i in 0..n - 1 {
        for k in 0..if closed { m } else { m - 1 } {
            let q = [(i, k), (i + 1, k), (i + 1, (k + 1) % m), (i, (k + 1) % m)];
            match cell(i, k) {
                Cell::Hole => {}
                Cell::Skin => s.quad(q.map(|(i, k)| ids[i][k])),
                Cell::Port => rims.push(port(s, q.map(|(i, k)| (rows[i][k], normal(i, k), ink(i, k, rows[i][k]))))),
            }
        }
    }
    rims
}

/// Четырёхугольник с круглой дырой. Отдаёт точки обода.
fn port(s: &mut Solid, q: [(Vec3, Vec3, Ink); 4]) -> Vec<Vec3> {
    // Место внутри клетки по долям сторон.
    let at = |u: f32, v: f32| {
        let mix = |f: fn(&(Vec3, Vec3, Ink)) -> Vec3| {
            let p = [0, 1, 2, 3].map(|i| f(&q[i]));
            p[0].lerp(p[1], u).lerp(p[3].lerp(p[2], u), v)
        };
        (mix(|p| p.0), mix(|p| p.1).normalize_or(Vec3::Y))
    };
    let ring: Vec<[u32; 2]> = (0..ROUND)
        .map(|i| {
            let (sin, cos) = (i as f32 / ROUND as f32 * TAU).sin_cos();
            let far = 0.5 / sin.abs().max(cos.abs());
            [far, 0.42].map(|r| {
                let (p, n) = at(0.5 + cos * r, 0.5 + sin * r);
                s.push(p, n, q[0].2)
            })
        })
        .collect();
    for i in 0..ROUND {
        let (a, b) = (ring[i], ring[(i + 1) % ROUND]);
        s.quad([a[0], b[0], b[1], a[1]]);
    }
    ring.iter().map(|r| s.at[r[1] as usize]).collect()
}

/// Плоская крышка на замкнутый ряд точек.
pub fn lid(s: &mut Solid, ring: &[Vec3], out: Vec3, ink: Ink) {
    let ids: Vec<u32> = ring.iter().map(|p| s.push(*p, out, ink)).collect();
    for i in 1..ids.len() - 1 {
        s.tri(ids[0], ids[i], ids[i + 1]);
    }
}

/// Тело вращения вокруг оси Z: пары «где по оси, радиус». dent сдвигает радиус точки: вмятины и гофры.
pub fn spin(s: &mut Solid, sides: usize, line: &[(f32, f32)], at: Transform, dent: impl Fn(f32, f32) -> f32, ink: impl Fn(usize) -> Ink) {
    let rows: Vec<Vec<Vec3>> = line
        .iter()
        .map(|&(z, r)| {
            (0..sides)
                .map(|k| {
                    let a = k as f32 / sides as f32 * TAU;
                    let r = r + dent(z, a) * r.signum();
                    at.transform_point(Vec3::new(a.cos() * r, a.sin() * r, z))
                })
                .collect()
        })
        .collect();
    skin(s, &rows, true, -1.0, |i, _, _| ink(i), |_, _| Cell::Skin);
}

/// Брусок или трубка от a до b.
pub fn rod(a: Vec3, b: Vec3, wide: f32, ink: impl Into<Ink>) -> Block {
    bar(a, b, wide, wide, ink).tube(2)
}
/// Планка от a до b: ширина поперёк и толщина.
pub fn bar(a: Vec3, b: Vec3, wide: f32, thick: f32, ink: impl Into<Ink>) -> Block {
    let d = b - a;
    Block::new(((a + b) * 0.5).to_array(), [wide, thick, d.length()], ink).turn(Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z)))
}

/// Сетка, на которой рисунок вещества крупнее в k раз: у больших вещей пятна и сколы шире, чем у ручных.
pub fn mesh(s: &Solid, k: f32) -> Mesh {
    use bevy::mesh::VertexAttributeValues::Float32x2;
    let mut m = s.mesh();
    if let Some(Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        uv.iter_mut().for_each(|v| *v = v.map(|v| v / k));
    }
    if let Some(Float32x2(uv)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_1) {
        uv.iter_mut().for_each(|v| v[0] /= k);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Лицо обшивки снаружи, и у проёма с окном край совпадает с соседями.
    #[test]
    fn skin_faces_out() {
        let ink = Ink::from([0.5; 3]);
        let mut s = Solid::default();
        spin(&mut s, 12, &[(0.0, 0.5), (1.0, 0.6), (2.0, 0.4)], Transform::IDENTITY, |_, _| 0.0, |_| ink);
        for (p, n) in s.at.iter().zip(&s.normal) {
            assert!(Vec3::new(p.x, p.y, 0.0).dot(*n) > 0.0);
        }
        for t in s.index.chunks(3) {
            let [p, q, r] = [0, 1, 2].map(|k| s.at[t[k] as usize]);
            let out = p + q + r;
            assert!((q - p).cross(r - p).dot(Vec3::new(out.x, out.y, 0.0)) > 0.0);
        }
        let mut s = Solid::default();
        let rows: Vec<Vec<Vec3>> = (0..2).map(|i| (0..2).map(|k| Vec3::new(i as f32, k as f32, 0.0)).collect()).collect();
        let rims = skin(&mut s, &rows, false, 1.0, |_, _, _| ink, |_, _| Cell::Port);
        assert_eq!((rims.len(), rims[0].len()), (1, ROUND));
        let area: f32 = s.index.chunks(3).map(|t| { let [p, q, r] = [0, 1, 2].map(|k| s.at[t[k] as usize]); (q - p).cross(r - p).z * 0.5 }).sum();
        assert!((area - (1.0 - ROUND as f32 * 0.42f32.powi(2) * (TAU / ROUND as f32).sin() / 2.0)).abs() < 1e-3, "{area}");
    }
}
