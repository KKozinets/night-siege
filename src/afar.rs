//! Город издалека: одни крыши, стены и земля крупными гранями, без комнат и мебели. С высоты он виден целиком, а
//! подробные столбы построены только там, где стоит камера. Плитка прячется, как только на её месте готов столб.
use crate::{
    blocks::{L, face, full, leafy, pane},
    chunks::Chunks,
    look::Looks,
    mesher::{Buf, S},
    session::Session,
};
use bevy::{light::NotShadowCaster, prelude::*};
use world::{B, G, NX, NY, NZ, World};

/// Плиток за кадр: город собирается за полсекунды, и кадр при этом не дёргается.
const PER_FRAME: usize = 24;
/// Окрестности за стеной: на сколько метров во все стороны от края мира.
const AROUND: f32 = 1100.0;

#[derive(Component)]
pub struct Tile((i32, i32));
#[derive(Component)]
pub struct Beyond;

/// Сколько плиток уже собрано.
#[derive(Resource, Default)]
pub struct Afar {
    next: usize,
    /// Сторона грани в блоках: крупнее на слабых видеокартах.
    pub coarse: bool,
    pub on: bool,
}
impl Afar {
    pub fn ready(&self) -> bool {
        self.next >= ((NX / S) * (NZ / S)) as usize
    }
}

fn bulk(b: B) -> bool {
    full(b) || leafy(b) || b == B::Water || pane(b)
}

/// Столбцы крупных клеток: высота и блок наверху.
struct Skin<'a> {
    w: &'a World,
    q: i32,
}
impl Skin<'_> {
    fn mid(&self, x: i32, z: i32) -> (i32, i32) {
        (x * self.q + self.q / 2, z * self.q + self.q / 2)
    }
    /// Высота крупной клетки: число блоков до верха.
    fn high(&self, x: i32, z: i32) -> i32 {
        let (x, z) = self.mid(x, z);
        if !(0..NX).contains(&x) || !(0..NZ).contains(&z) {
            return G + 1;
        }
        let y = (0..NY).rev().find(|y| bulk(self.w.get([x, *y, z]))).unwrap_or(0) + 1;
        // Земля остаётся как есть, а выше неё ступень та же, что по сторонам: так стены сливаются.
        if y <= G + 1 { y } else { G + 1 + (y - G - 2 + self.q) / self.q * self.q }
    }
    fn layer(&self, c: [i32; 3], dir: usize) -> u8 {
        let b = self.w.get(c);
        if pane(b) { L::Glass as u8 } else { face(b, dir, c, &|c| self.w.get(c)) as u8 }
    }
}

/// Листва столбца, если она в нём есть.
fn crown(w: &World, (x, z): (i32, i32), h: i32) -> u8 {
    let b = (0..h.min(NY)).rev().map(|y| w.get([x, y, z])).find(|b| leafy(*b));
    b.map_or(L::Grass, |b| if b == B::Pine { L::Pine } else { L::Leaves }) as u8
}

/// Плитка размером со столб чанков, места вершин — от её угла.
pub fn tile(w: &World, key: (i32, i32), q: i32) -> Buf {
    let s = Skin { w, q };
    let n = S / q;
    let (x0, z0) = (key.0 * n, key.1 * n);
    let mut out = Buf::default();
    let high: Vec<i32> = (-1..=n).flat_map(|z| (-1..=n).map(move |x| (x, z))).map(|(x, z)| s.high(x0 + x, z0 + z)).collect();
    let at = |x: i32, z: i32| high[((z + 1) * (n + 2) + x + 1) as usize];
    let o = [(key.0 * S) as f32, (key.1 * S) as f32];
    let mut put = |p: [[f32; 3]; 4], dir: usize, layer: u8| {
        let span = crate::blocks::ALL[layer as usize].span();
        let normal = crate::blocks::DIRS[dir].map(|v| v as f32);
        let uv = p.map(|p| {
            let p = [p[0] + o[0], p[1], p[2] + o[1]];
            let v = match dir {
                0 => [-p[2], -p[1]],
                1 => [p[2], -p[1]],
                2 | 3 => [p[0], p[2]],
                4 => [p[0], -p[1]],
                _ => [-p[0], -p[1]],
            };
            v.map(|v| v / span)
        });
        // Крона тёмная внутри, поэтому её грани темнее стен, а боковые ещё темнее.
        let tree = layer == L::Leaves as u8 || layer == L::Pine as u8;
        let ao = if !tree { 255 } else if dir == 2 { 150 } else { 70 };
        out.quad(p, normal, uv, [[if tree { 200 } else { 240 }, 0, ao, layer]; 4]);
    };
    // Верх: одинаковые соседние клетки одной гранью.
    let key_of = |x: i32, z: i32| {
        let h = at(x, z);
        let (a, b) = s.mid(x0 + x, z0 + z);
        let y = (0..h.min(NY)).rev().find(|y| bulk(w.get([a, *y, b]))).unwrap_or(0);
        (h, s.layer([a, y, b], 2))
    };
    let mut lid: Vec<Option<(i32, u8)>> = (0..n * n).map(|k| Some(key_of(k % n, k / n))).collect();
    for z in 0..n {
        for x in 0..n {
            let Some(k) = lid[(z * n + x) as usize] else { continue };
            let wide = (x..n).take_while(|a| lid[(z * n + a) as usize] == Some(k)).count() as i32;
            let deep = (z..n).take_while(|b| (x..x + wide).all(|a| lid[(b * n + a) as usize] == Some(k))).count() as i32;
            for b in z..z + deep {
                for a in x..x + wide {
                    lid[(b * n + a) as usize] = None;
                }
            }
            let y = k.0 as f32 - if k.1 == L::Water as u8 { 0.12 } else { 0.0 };
            let (a, b, c, d) = ((x * q) as f32, (z * q) as f32, ((x + wide) * q) as f32, ((z + deep) * q) as f32);
            put([[a, y, b], [a, y, d], [c, y, d], [c, y, b]], 2, k.1);
        }
    }
    // Стены: ряд граней одного слоя вдоль стены сливается, окна остаются своими рядами.
    for (dir, (dx, dz)) in [(0, (1, 0)), (1, (-1, 0)), (4, (0, 1)), (5, (0, -1))] {
        for line in 0..n {
            let cell = |i: i32| if dx != 0 { (line, i) } else { (i, line) };
            let mut rows: std::collections::BTreeMap<i32, Vec<(i32, u8)>> = Default::default();
            for i in 0..n {
                let (x, z) = cell(i);
                let (h, low) = (at(x, z), at(x + dx, z + dz));
                let (a, b) = s.mid(x0 + x, z0 + z);
                // Грань стены у края клетки, а не посередине: там и стоит кирпич.
                let (a, b) = (a + dx * (q - 1 - q / 2).max(0), b + dz * (q - 1 - q / 2).max(0));
                let mut y = low;
                let mut was = L::Dirt as u8;
                while y < h {
                    let c = [a, (y + q / 2).min(h - 1).min(NY - 1), b];
                    let solid = [c, [s.mid(x0 + x, z0 + z).0, c[1], s.mid(x0 + x, z0 + z).1]].into_iter().find(|c| bulk(w.get(*c)));
                    was = solid.map_or(was, |c| s.layer(c, dir));
                    // Под кроной не видно ни ствола, ни земли: там тень.
                    if leafy(w.get([s.mid(x0 + x, z0 + z).0, h.min(NY) - 1, s.mid(x0 + x, z0 + z).1])) || h > G + 1 && was == L::Dirt as u8 {
                        was = crown(w, s.mid(x0 + x, z0 + z), h);
                    }
                    rows.entry(y).or_default().push((i, was));
                    y += if y < G + 1 { 1 } else { q };
                }
            }
            for (y, row) in rows {
                let high = if y < G + 1 { 1 } else { q };
                let mut k = 0;
                while k < row.len() {
                    let run = row[k..].iter().enumerate().take_while(|(j, r)| r.0 == row[k].0 + *j as i32 && r.1 == row[k].1).count();
                    let (a, b) = ((row[k].0 * q) as f32, ((row[k].0 + run as i32) * q) as f32);
                    let (lo, hi) = (y as f32, (y + high) as f32);
                    let side = ((line + (dx + dz).max(0)) * q) as f32;
                    let p = |u: f32, y: f32| if dx != 0 { [side, y, u] } else { [u, y, side] };
                    let quad = if matches!(dir, 0 | 5) { [p(a, lo), p(a, hi), p(b, hi), p(b, lo)] } else { [p(a, lo), p(b, lo), p(b, hi), p(a, hi)] };
                    put(quad, dir, row[k].1);
                    k += run;
                }
            }
        }
    }
    out
}

/// Поля за стеной: земля до горизонта полосами пашни, травы и леса.
fn fields() -> Buf {
    let mut out = Buf::default();
    let step = 60.0;
    let n = (AROUND / step) as i32;
    let (w, d) = (NX as f32, NZ as f32);
    let far = |k: i32, size: f32| -> f32 { k as f32 * step + if k >= 0 { 0.0 } else { size * 0.0 } };
    let edges = |size: f32| -> Vec<f32> { (-n..0).map(|k| far(k, size)).chain((0..=(size / 128.0) as i32).map(|k| k as f32 * 128.0)).chain((1..=n).map(|k| size + k as f32 * step)).collect() };
    let (xs, zs) = (edges(w), edges(d));
    let top = (G + 1) as f32 - 0.02;
    for (i, x) in xs.windows(2).enumerate() {
        for (j, z) in zs.windows(2).enumerate() {
            if x[0] >= 0.0 && x[1] <= w && z[0] >= 0.0 && z[1] <= d {
                continue;
            }
            let r = crate::film::dice((i * 97 + j) as i32, 5);
            let near = x[0] > -step - 1.0 && x[1] < w + step + 1.0 && z[0] > -step - 1.0 && z[1] < d + step + 1.0;
            let (layer, y) = match r {
                _ if near => (L::Grass, top),
                r if r < 0.42 => (L::Grass, top),
                r if r < 0.62 => (L::Dirt, top),
                r if r < 0.78 => (L::Crop, top + 0.0),
                _ => (L::Pine, top + 9.0),
            };
            let layer = if layer == L::Crop { L::Moss } else { layer } as u8;
            let span = 6.0;
            let uv = |p: [f32; 3]| [p[0] / span, p[2] / span];
            let p = [[x[0], y, z[0]], [x[0], y, z[1]], [x[1], y, z[1]], [x[1], y, z[0]]];
            out.quad(p, [0.0, 1.0, 0.0], p.map(uv), [[240, 0, 255, layer]; 4]);
            if y > top {
                // Опушка: тёмная стена леса.
                for (a, b, n) in [(p[0], p[1], [-1.0, 0.0, 0.0]), (p[1], p[2], [0.0, 0.0, 1.0]), (p[2], p[3], [1.0, 0.0, 0.0]), (p[3], p[0], [0.0, 0.0, -1.0])] {
                    let q = [[a[0], top, a[2]], [b[0], top, b[2]], b, a];
                    out.quad(q, n, q.map(|p| [(p[0] + p[2]) / span, -p[1] / span]), [[200, 0, 200, layer]; 4]);
                }
            }
        }
    }
    out
}

fn build(mut commands: Commands, mut a: ResMut<Afar>, s: Res<Session>, looks: Res<Looks>, chunks: Res<Chunks>, mut meshes: ResMut<Assets<Mesh>>, mut tiles: Query<(&Tile, &mut Visibility)>) {
    if !a.on {
        return;
    }
    let wide = NX / S;
    let mut spawn = |b: Buf, x: i32, z: i32| {
        let (m, aabb) = crate::chunks::mesh(b)?;
        Some(commands.spawn((Mesh3d(meshes.add(m)), aabb, MeshMaterial3d(looks.solid.clone()), Transform::from_xyz((x * S) as f32, 0.0, (z * S) as f32), NotShadowCaster)).id())
    };
    if a.next == 0
        && let Some(e) = spawn(fields(), 0, 0) {
            commands.entity(e).insert(Beyond);
        }
    let todo = a.next..((wide * (NZ / S)) as usize).min(a.next + PER_FRAME);
    for k in todo.clone() {
        let key = (k as i32 % wide, k as i32 / wide);
        if let Some(e) = {
            let b = tile(s.world(), key, if a.coarse { 4 } else { 2 });
            let made = crate::chunks::mesh(b);
            made.map(|(m, aabb)| commands.spawn((Mesh3d(meshes.add(m)), aabb, MeshMaterial3d(looks.solid.clone()), Transform::from_xyz((key.0 * S) as f32, 0.0, (key.1 * S) as f32), NotShadowCaster)).id())
        } {
            commands.entity(e).insert((Tile(key), Visibility::Visible));
        }
    }
    a.next = todo.end;
    for (t, mut v) in &mut tiles {
        v.set_if_neq(if chunks.has(t.0) { Visibility::Hidden } else { Visibility::Visible });
    }
}

/// Сцены больше нет: город издалека не нужен.
pub fn clear(commands: &mut Commands, a: &mut Afar, all: &Query<Entity, Or<(With<Tile>, With<Beyond>)>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
    *a = Afar::default();
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Afar>().add_systems(Update, build.run_if(in_state(crate::Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Весь город издалека укладывается в разумное число граней, и каждая смотрит в свою сторону.
    #[test]
    fn city_is_light_from_above() {
        let c = citygen::City::shared(3, sim::Size::default());
        for (q, most) in [(2, 420_000), (4, 110_000)] {
            let mut quads = 0;
            for k in 0..(NX / S) * (NZ / S) {
                let b = tile(&c.w, (k % (NX / S), k / (NX / S)), q);
                quads += b.quads();
                for t in b.index.chunks(3) {
                    let [p, r, s] = [t[0], t[1], t[2]].map(|i| Vec3::from(b.pos[i as usize]));
                    assert!((r - p).cross(s - p).dot(Vec3::from(b.normal[t[0] as usize])) > 0.0, "грань наизнанку");
                }
            }
            println!("грань {q} м: {quads}");
            assert!(quads < most, "{q}: {quads}");
        }
    }
}
