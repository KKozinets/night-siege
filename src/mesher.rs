//! Сборка сеток города: свет по клеткам, жадное слияние граней, формы мебели.
//! Чистые функции без Bevy: работают в фоновых потоках и проверяются тестами.
use crate::{blocks::*, cars::{self, Lod}, decor::{Rooms, Trim}, home::{self, Mark}, kit::{Coat, Quad, tinted, whole}, relief::{self, Shell}, shore, taste::{self, Den, Owner, Tastes}};
use citygen::{Auto, City, Rect, State};
use std::collections::HashMap;
use crate::textures::swirl;
use world::*;

/// Сторона чанка.
pub const S: i32 = 32;
/// Чанков по высоте: мир ниже, чем три полных чанка, верхний неполный.
pub const LEVELS: usize = (NY as usize).div_ceil(S as usize);
/// Запас вокруг столба чанков: столько клеток проходит свет.
pub const PAD: i32 = 12;
/// Полный свет неба в клетке.
pub const SKY: u8 = 12;
/// Вдали грани темнее этого не строятся.
const DEEP: u8 = 5;
/// Вдали простой набор не строит брусков, которые тоньше этого сразу в двух направлениях, м.
const THIN: f32 = 0.16;
pub(crate) const W: i32 = S + PAD * 2;

/// Как выглядят тронутые ящики города, по столбам чанков. Кого в списке нет, тот закрыт.
pub type Marks = HashMap<(i32, i32), Vec<(Cell, Mark)>>;
/// Столб, в котором лежит клетка.
pub fn home_of(c: Cell) -> (i32, i32) {
    (c[0].div_euclid(S), c[2].div_euclid(S))
}

/// Блоки столба чанков с запасом по краям. Снимается с мира в главном потоке, дальше живёт сам по себе.
pub struct Region {
    /// Угол столба без запаса в координатах мира.
    pub x: i32,
    pub z: i32,
    b: Vec<B>,
    /// Машины, которые заходят в столб или в запас.
    cars: Vec<Auto>,
    /// Открыт ли багажник у каждой из них.
    /// Что видно по багажнику каждой машины.
    trunks: Vec<Mark>,
    /// Дома рядом и достаток их квартала: 0 бедно, 1 обычно, 2 богато.
    homes: Vec<(Rect, u8)>,
    /// Комнаты жилья и их хозяева.
    dens: Vec<Den>,
    marks: Vec<(Cell, Mark)>,
    /// Трава «Очень далеко»: 0 — не здесь, 1 — только редкие пучки, которые видно издалека, 2 — вся.
    pub sod: u8,
    /// «Подробные» модели: вблизи машины рисуются со всеми деталями.
    pub models: bool,
    /// Плитка дали попроще: границы грунтов ровные по клеткам, слизь плоская. Издали это точка-другая экрана, а граней почти половина.
    pub coarse: bool,
}

pub(crate) fn at(x: i32, y: i32, z: i32) -> usize {
    ((z * W + x) * NY + y) as usize
}

impl Region {
    /// Снять сразу, для проверок.
    #[cfg(test)]
    pub fn cut(w: &World, x: i32, z: i32) -> Self {
        Region::plot(x, z).fill(w)
    }
    /// Место столба пока без блоков: их снимает с копии мира `fill` уже в фоне.
    pub fn plot(x: i32, z: i32) -> Self {
        Region { x, z, b: vec![], cars: vec![], trunks: vec![], homes: vec![], dens: vec![], marks: vec![], sod: 0, models: false, coarse: false }
    }
    pub fn fill(mut self, w: &World) -> Self {
        let mut b = Vec::with_capacity((W * W * NY) as usize);
        for wz in self.z - PAD..self.z + S + PAD {
            for wx in self.x - PAD..self.x + S + PAD {
                if inside([wx, 0, wz]) {
                    b.extend_from_slice(&w.column(wx, wz));
                } else {
                    // За краем мира земля на уровне улиц: край не светится насквозь.
                    b.extend((0..NY).map(|y| if y <= G { B::Dirt } else { B::Air }));
                }
            }
        }
        self.b = b;
        self
    }
    /// С достатком домов: по нему выбирают обои и краску. Без него всё обычное.
    pub fn graded(mut self, c: &City) -> Self {
        let near = Rect::new(self.x - PAD, self.z - PAD, self.x + S + PAD, self.z + S + PAD);
        let mid = |r: &Rect| c.wealth((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2);
        self.homes = c.places.iter().filter(|p| p.r.x0 <= near.x1 && p.r.x1 >= near.x0 && p.r.z0 <= near.z1 && p.r.z1 >= near.z0).map(|p| (p.r, mid(&p.r))).collect();
        self
    }
    /// С хозяевами квартир: у каждой свой ремонт.
    pub fn owned(mut self, t: &Tastes) -> Self {
        self.dens = t.near(&Rect::new(self.x - PAD, self.z - PAD, self.x + S + PAD, self.z + S + PAD));
        self
    }
    /// Чья комната. Клетка — на полу этажа.
    pub(crate) fn owner(&self, c: Cell) -> Option<Owner> {
        taste::owner(&self.dens, c)
    }
    pub(crate) fn wealth(&self, c: Cell) -> u8 {
        self.homes.iter().find(|h| h.0.has(c[0], c[2])).map_or(1, |h| h.1)
    }
    /// С машинами города: без них на их месте кубы.
    pub fn with(mut self, cars: &[Auto]) -> Self {
        let near = |v: i32, n: i32, from: i32| v < from + S + PAD && v + n > from - PAD;
        self.cars = cars.iter().filter(|a| near(a.at[0], a.size().0, self.x) && near(a.at[2], a.size().1, self.z)).copied().collect();
        self.trunks = self.cars.iter().map(|a| if a.state == State::TrunkOpen { Mark::Bare } else { Mark::Shut }).collect();
        self
    }
    /// С обысканными ящиками. Зовут после `with`: открытый багажник тоже обысканный.
    pub fn marked(mut self, marks: &Marks) -> Self {
        let find = |c: Cell| marks.get(&home_of(c)).and_then(|l| l.iter().find(|m| m.0 == c));
        self.trunks = self.cars.iter().map(|a| find(a.cell(0, 0, 0)).map_or(Mark::Shut, |m| m.1)).collect();
        self.marks = marks.get(&(self.x.div_euclid(S), self.z.div_euclid(S))).cloned().unwrap_or_default();
        self
    }
    /// Как выглядит ящик в клетке. У высокой мебели вещи лежат в нижней.
    pub fn mark(&self, c: Cell) -> Mark {
        if self.marks.is_empty() || !self.get(c).loot() {
            return Mark::Shut;
        }
        let b = self.get(c);
        let low = add(c, [0, -1, 0]);
        let c = if matches!(b, B::Fridge | B::Wardrobe | B::Shelf | B::Mail | B::Locker) && self.get(low) == b { low } else { c };
        self.marks.iter().find(|m| m.0 == c).map_or(Mark::Shut, |m| m.1)
    }
    /// Блок по координатам мира. За запасом и над миром воздух.
    pub fn get(&self, c: Cell) -> B {
        let (x, z) = (c[0] - self.x + PAD, c[2] - self.z + PAD);
        if c[1] < 0 {
            B::Concrete
        } else if c[1] >= NY || !(0..W).contains(&x) || !(0..W).contains(&z) {
            B::Air
        } else {
            self.b[at(x, c[1], z)]
        }
    }
}

/// Свет клеток столба: небо и лампы, 0..=SKY.
pub struct Light {
    sky: Vec<u8>,
    lamp: Vec<u8>,
}

impl Light {
    #[cfg(test)]
    pub fn new(r: &Region) -> Self {
        Self::shut(r, &[])
    }
    /// То же, но клетки с отметкой в `shut` света не пропускают. Пустой список — таких нет.
    fn shut(r: &Region, shut: &[bool]) -> Self {
        let pass = |i: usize| lets_light(r.b[i]) && !shut.get(i).copied().unwrap_or(false);
        let n = r.b.len();
        let mut l = Light { sky: vec![0; n], lamp: vec![0; n] };
        let mut sky: [Vec<u32>; SKY as usize + 1] = Default::default();
        let mut lamps: [Vec<u32>; SKY as usize + 1] = Default::default();
        // Прямой свет сверху, листва его гасит.
        for col in 0..(W * W) as usize {
            let mut v = SKY;
            for y in (0..NY as usize).rev() {
                let i = col * NY as usize + y;
                let b = r.b[i];
                if !pass(i) {
                    v = 0;
                } else if leafy(b) {
                    v = v.saturating_sub(2);
                }
                l.sky[i] = v;
                let e = lamp(b);
                if e > 0 {
                    l.lamp[i] = e;
                    lamps[e as usize].push(i as u32);
                }
            }
        }
        // В очередь идут только освещённые клетки рядом с более тёмными.
        for z in 0..W {
            for x in 0..W {
                let c = at(x, 0, z);
                for y in 0..NY as usize {
                    let v = l.sky[c + y];
                    if v < 2 {
                        continue;
                    }
                    let dark = |i: usize| l.sky[i] + 1 < v && pass(i);
                    let step = NY as usize;
                    if x > 0 && dark(c + y - step) || x < W - 1 && dark(c + y + step) || z > 0 && dark(c + y - step * W as usize) || z < W - 1 && dark(c + y + step * W as usize) || y > 0 && dark(c + y - 1) {
                        sky[v as usize].push((c + y) as u32);
                    }
                }
            }
        }
        spread(&pass, &mut l.sky, &mut sky);
        spread(&pass, &mut l.lamp, &mut lamps);
        l
    }
    /// Тонкая кровля и плиты света не несут, а грани за ними видно: они берут его у самого светлого соседа снизу и с боков.
    fn lend(&mut self, r: &Region, k: &Shell) {
        for c in k.borrowers() {
            let near = |c: &Cell| (!full(r.get(*c))).then(|| self.of(r, *c));
            let list = [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].map(|d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
            let v = near(&list[0]).unwrap_or_else(|| list[1..].iter().filter_map(near).fold((0, 0), |a, b| (a.0.max(b.0), a.1.max(b.1))));
            if let Some(i) = Self::index(r, c) {
                (self.sky[i], self.lamp[i]) = v;
            }
        }
    }
    fn index(r: &Region, c: Cell) -> Option<usize> {
        let (x, z) = (c[0] - r.x + PAD, c[2] - r.z + PAD);
        ((0..W).contains(&x) && (0..W).contains(&z) && (0..NY).contains(&c[1])).then(|| at(x, c[1], z))
    }
    /// Небо и лампы в клетке мира.
    pub fn of(&self, r: &Region, c: Cell) -> (u8, u8) {
        Self::index(r, c).map_or((if c[1] >= NY { SKY } else { 0 }, 0), |i| (self.sky[i], self.lamp[i]))
    }
}

/// Растекание света: за шаг теряет единицу, сквозь стены не идёт.
fn spread(pass: &impl Fn(usize) -> bool, l: &mut [u8], q: &mut [Vec<u32>; SKY as usize + 1]) {
    let (sx, sz) = (NY as usize, (NY * W) as usize);
    for v in (2..=SKY as usize).rev() {
        while let Some(i) = q[v].pop() {
            let i = i as usize;
            if l[i] as usize != v {
                continue;
            }
            let (y, x, z) = (i % sx, i / sx % W as usize, i / sz);
            let e = W as usize - 1;
            let near = [(x > 0, i.wrapping_sub(sx)), (x < e, i + sx), (z > 0, i.wrapping_sub(sz)), (z < e, i + sz), (y > 0, i.wrapping_sub(1)), (y + 1 < NY as usize, i + 1)];
            for (ok, n) in near {
                if ok && (l[n] as usize) < v - 1 && pass(n) {
                    l[n] = v as u8 - 1;
                    q[v - 1].push(n as u32);
                }
            }
        }
    }
}

/// Готовые вершины одной сетки. `tint`: свет неба, свет ламп, затенение угла, номер слоя.
#[derive(Default, Debug)]
pub struct Buf {
    pub pos: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub tint: Vec<[u8; 4]>,
    pub index: Vec<u32>,
}
/// На столько каждая плоская грань шире своего места, м. Рядом с длинной гранью стоят короткие, их углы лежат посреди её края, и
/// видеокарта, округляя, оставляла на таком шве пустые точки: на ходу по полу и косякам бегали искры того, что за стеной.
const LAP: f32 = 0.0006;
/// На столько меньшая из двух граней в одной плоскости выходит вперёд, м.
const STEP: f32 = 0.0012;
/// Ближе этого две плоскости видеокарта не различает, м.
const FLUSH: f32 = 3e-4;

impl Buf {
    /// Развести грани, которые лежат в одной плоскости и смотрят в одну сторону. Иначе из двух красок в каждой точке побеждает
    /// случайная, и на ходу там бежит рябь. Вперёд выходит меньшая: наклейка на дверце, ножка на полу, планка на стене.
    fn apart(&mut self) {
        struct Flat { side: u8, d: f32, lo: [f32; 2], hi: [f32; 2], quad: usize }
        let mut all: Vec<Flat> = vec![];
        for (quad, (p, n)) in self.pos.chunks_exact(4).zip(self.normal.chunks_exact(4)).enumerate() {
            let Some(a) = (0..3).find(|a| n[0][*a].abs() > 0.9999) else { continue };
            let d = p[0][a];
            if n[1..].iter().any(|m| *m != n[0]) || p[1..].iter().any(|q| (q[a] - d).abs() > 1e-4) {
                continue;
            }
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let edge = |f: fn(f32, f32) -> f32| [u, v].map(|k| p[1..].iter().fold(p[0][k], |m, q| f(m, q[k])));
            all.push(Flat { side: a as u8 * 2 + (n[0][a] < 0.0) as u8, d, lo: edge(f32::min), hi: edge(f32::max), quad });
        }
        all.sort_unstable_by(|a, b| a.side.cmp(&b.side).then(a.d.total_cmp(&b.d)));
        let size = |f: &Flat| (f.hi[0] - f.lo[0]) * (f.hi[1] - f.lo[1]);
        for flat in all.chunk_by_mut(|a, b| a.side == b.side && b.d - a.d < FLUSH) {
            if flat.len() < 2 {
                continue;
            }
            // Пары с общей площадью: идём вдоль плоскости и держим открытыми те, что ещё не кончились.
            flat.sort_unstable_by(|a, b| a.lo[0].total_cmp(&b.lo[0]));
            let mut open: Vec<usize> = vec![];
            let mut pairs: Vec<(usize, usize)> = vec![];
            for i in 0..flat.len() {
                open.retain(|j| flat[*j].hi[0] > flat[i].lo[0] + 2e-3);
                for &j in &open {
                    let (a, b) = (&flat[i], &flat[j]);
                    if a.lo[1].max(b.lo[1]) + 2e-3 < a.hi[1].min(b.hi[1]) && a.hi[0] - a.lo[0] > 2e-3 {
                        // Большая первой, из равных — нарисованная раньше.
                        let below = size(a).total_cmp(&size(b)).then(b.quad.cmp(&a.quad)).is_gt();
                        pairs.push(if below { (i, j) } else { (j, i) });
                    }
                }
                open.push(i);
            }
            if pairs.is_empty() {
                continue;
            }
            pairs.sort_unstable_by(|a, b| size(&flat[a.0]).total_cmp(&size(&flat[b.0])).reverse().then(flat[a.0].quad.cmp(&flat[b.0].quad)));
            let mut rank = vec![0u8; flat.len()];
            for (low, high) in pairs {
                rank[high] = rank[high].max(rank[low] + 1).min(4);
            }
            for (f, up) in flat.iter().zip(rank).filter(|f| f.1 > 0) {
                let (a, sign) = (f.side as usize / 2, if f.side % 2 == 1 { -1.0 } else { 1.0 });
                self.pos[f.quad * 4..f.quad * 4 + 4].iter_mut().for_each(|p| p[a] += sign * STEP * up as f32);
            }
        }
    }
    /// Закрыть швы: плоские грани чуть заходят друг на друга.
    fn swell(&mut self) {
        for (p, n) in self.pos.chunks_exact_mut(4).zip(self.normal.chunks_exact(4)) {
            // У гладких кусков нормали разные, и соседи держатся за общие углы.
            if n[1..].iter().any(|m| *m != n[0]) {
                continue;
            }
            let q: [V3; 4] = [p[0], p[1], p[2], p[3]];
            for i in 0..4 {
                for k in [(i + 1) % 4, (i + 3) % 4] {
                    let d: V3 = std::array::from_fn(|a| q[i][a] - q[k][a]);
                    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    if len > 1e-3 {
                        (0..3).for_each(|a| p[i][a] += d[a] / len * LAP);
                    }
                }
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
    pub fn quads(&self) -> usize {
        self.pos.len() / 4
    }
    /// Приставить чужие грани со сдвигом.
    fn join(&mut self, b: Buf, by: V3) {
        let k = self.pos.len() as u32;
        self.pos.extend(b.pos.into_iter().map(|p| -> V3 { std::array::from_fn(|i| p[i] + by[i]) }));
        self.normal.extend(b.normal);
        self.uv.extend(b.uv);
        self.tint.extend(b.tint);
        self.index.extend(b.index.into_iter().map(|i| i + k));
    }
    /// Оставить только треугольники, у которых хоть один угол годится.
    pub fn keep(&mut self, good: impl Fn(V3) -> bool) {
        let mut to = vec![u32::MAX; self.pos.len()];
        let mut out = Buf::default();
        for t in self.index.chunks(3).filter(|t| t.iter().any(|i| good(self.pos[*i as usize]))) {
            for i in t.iter().map(|i| *i as usize) {
                if to[i] == u32::MAX {
                    to[i] = out.pos.len() as u32;
                    out.pos.push(self.pos[i]);
                    out.normal.push(self.normal[i]);
                    out.uv.push(self.uv[i]);
                    out.tint.push(self.tint[i]);
                }
                out.index.push(to[i]);
            }
        }
        *self = out;
    }
    /// Место ещё под n граней.
    fn room(&mut self, n: usize) {
        self.pos.reserve(n * 4);
        self.normal.reserve(n * 4);
        self.uv.reserve(n * 4);
        self.tint.reserve(n * 4);
        self.index.reserve(n * 6);
    }
    /// Углы по кругу против часовой стрелки, если смотреть с лица.
    pub(crate) fn quad(&mut self, p: [V3; 4], n: V3, uv: [[f32; 2]; 4], tint: [[u8; 4]; 4]) {
        let k = self.pos.len() as u32;
        self.pos.extend(p);
        self.normal.extend([n; 4]);
        self.uv.extend(uv);
        self.tint.extend(tint);
        // Диагональ по более светлой паре углов, иначе тень в углу ложится клином.
        let lum = |t: [u8; 4]| t[0] as i32 + t[1] as i32 + t[2] as i32;
        let flip = lum(tint[0]) + lum(tint[2]) < lum(tint[1]) + lum(tint[3]);
        let order = if flip { [1, 2, 3, 1, 3, 0] } else { [0, 1, 2, 0, 2, 3] };
        self.index.extend(order.map(|i| i + k));
    }
    /// Гладкий кусок со своей нормалью в каждом углу.
    pub(crate) fn patch(&mut self, p: [V3; 4], n: [V3; 4], uv: [[f32; 2]; 4], tint: [[u8; 4]; 4]) {
        let k = self.pos.len() as u32;
        self.pos.extend(p);
        self.normal.extend(n);
        self.uv.extend(uv);
        self.tint.extend(tint);
        self.index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
    }
}

/// Насколько подробно строить столб.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Detail {
    /// Город издалека: снаружи те же стены, крыши и кроны, что у `Far`, но окна сплошные, поэтому внутри домов пусто, и нет ничего тонкого.
    Vast,
    /// Без мебели в комнатах, свет ступенями, кроны облаками.
    #[default]
    Far,
    /// Дома как `Far`, но деревья ещё ветками.
    Trees,
    /// Вся мебель, плавный свет, круглые стволы и ветки.
    Fine,
    /// И трава стеблями.
    Lush,
}
impl Detail {
    /// Плавный свет и всё, что внутри домов.
    pub fn fine(self) -> bool {
        self >= Detail::Fine
    }
}

/// Сетки одного чанка: непрозрачное, дырявое (листва, решётки), прозрачное (стекло), трава, вода.
/// Координаты вершин — от угла чанка.
#[derive(Default, Debug)]
pub struct ChunkMesh {
    pub solid: Buf,
    pub cut: Buf,
    pub clear: Buf,
    pub grass: Buf,
    /// Редкие пучки травы «Очень далеко», второй и третий ярус: они остаются, когда густой `grass` уже ушёл в землю.
    pub thin: [Buf; 2],
    /// Её вершины несут своё, см. `shore`.
    pub water: Buf,
}

/// Слитая грань: сторона, слой по нормали, угол и размер в плоскости.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub dir: usize,
    pub depth: i32,
    pub u: i32,
    pub v: i32,
    pub w: i32,
    pub h: i32,
    pub key: Key,
}
/// Всё, что должно совпасть у соседних граней, чтобы их слить. Углы: 00, 10, 11, 01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Key {
    /// Номер слоя + 1, 0 — грани нет.
    pub layer: u8,
    /// Номер краски + 1 у белёсого слоя, 0 — слой как есть.
    pub dye: u8,
    pub sky: [u8; 4],
    pub lamp: [u8; 4],
    pub ao: [u8; 4],
}
impl Key {
    /// Свет не меняется вдоль U или вдоль V: в эту сторону грань можно растянуть.
    fn flat(&self, along_u: bool) -> bool {
        [self.sky, self.lamp, self.ao].iter().all(|c| if along_u { c[0] == c[1] && c[3] == c[2] } else { c[0] == c[3] && c[1] == c[2] })
    }
}

/// Оси плоскости грани: U и V. Высота у стен всегда V.
fn axes(dir: usize) -> (usize, usize, usize) {
    match dir / 2 {
        0 => (0, 2, 1),
        1 => (1, 0, 2),
        _ => (2, 0, 1),
    }
}

/// Какие грани рисует куб b в сторону соседа n.
fn visible(b: B, n: B) -> bool {
    !(full(n) || leafy(b) && n == b)
}

/// Ствол дерева, а не бревно в срубе: по бокам нет ни стен, ни других брёвен.
pub(crate) fn trunk(r: &Region, c: Cell) -> bool {
    r.get(c) == B::Log && [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().all(|d| !full(r.get([c[0] + d[0], c[1], c[2] + d[1]])))
}

/// Бельё на верёвке: ткань висит в воздухе, а не лежит навесом у стены и не натянута палаткой. Отдаёт ось верёвки.
fn linen(r: &Region, c: Cell) -> Option<usize> {
    if r.get(c) != B::Cloth {
        return None;
    }
    let at = |a: usize, n: i32, y: i32| r.get(std::array::from_fn(|i| c[i] + if i == a { n } else if i == 1 { y } else { 0 }));
    let free = |b: B| !full(b);
    [0, 2].into_iter().find(|&a| {
        free(at(a, 0, 1)) && free(at(a, 0, -1)) && [-1, 1].iter().all(|&s| free(at(2 - a, s, 0)) && at(2 - a, s, -1) != B::Cloth && at(a, s, -1) != B::Cloth && (free(at(a, s, 0)) || matches!(at(a, s, 0), B::Cloth | B::Metal)))
    })
}
/// Стойка, к которой привязана верёвка с бельём.
fn prop(r: &Region, c: Cell) -> bool {
    r.get(c) == B::Metal && (0..2).any(|h| [[1, h, 0], [-1, h, 0], [0, h, 1], [0, h, -1]].iter().any(|d| linen(r, add(c, *d)).is_some()))
}
/// Ствол дерева, но не столб навеса.
fn stem(r: &Region, c: Cell) -> bool {
    trunk(r, c) && !post(c, &|c| r.get(c))
}
/// Вблизи рисуется не кубом, а тонкой фигурой: стволы, столбы, бельё.
fn thin(r: &Region, c: Cell) -> bool {
    match r.get(c) {
        B::Log => trunk(r, c),
        B::Cloth => linen(r, c).is_some(),
        B::Metal => prop(r, c),
        _ => false,
    }
}

/// Окна, которые простой набор рисует издалека сплошными: сквозь них не видно ни комнат, ни стекла напротив.
/// Отметка на каждую клетку столба. Стекло под открытым небом с обеих сторон остаётся прозрачным: за ним улица.
fn windows(r: &Region) -> Vec<bool> {
    let mut out = vec![false; r.b.len()];
    for z in 1..W - 1 {
        for x in 1..W - 1 {
            let c = at(x, 0, z);
            for y in (0..NY as usize).filter(|y| matches!(r.b[c + y], B::Glass | B::Grate)) {
                let covered = |i: usize| r.b[i + y..i + NY as usize].iter().any(|b| full(*b));
                let (sx, sz) = (NY as usize, (NY * W) as usize);
                out[c + y] = [c - sx, c + sx, c - sz, c + sz].into_iter().any(|i| !full(r.b[i + y]) && !matches!(r.b[i + y], B::Glass | B::Grate) && covered(i));
            }
        }
    }
    out
}

/// Плоская маска одного слоя граней и её жадное слияние.
/// f(u, v) даёт ключ грани; прямоугольники растут сначала по U, потом по V.
pub fn merge(size: (i32, i32), mask: &mut [Key], mut out: impl FnMut(i32, i32, i32, i32, Key)) {
    let (nu, nv) = size;
    let i = |u: i32, v: i32| (v * nu + u) as usize;
    for v in 0..nv {
        let mut u = 0;
        while u < nu {
            let k = mask[i(u, v)];
            if k.layer == 0 {
                u += 1;
                continue;
            }
            let mut w = 1;
            if k.flat(true) {
                while u + w < nu && mask[i(u + w, v)] == k {
                    w += 1;
                }
            }
            let mut h = 1;
            if k.flat(false) {
                while v + h < nv && (0..w).all(|a| mask[i(u + a, v + h)] == k) {
                    h += 1;
                }
            }
            for b in 0..h {
                for a in 0..w {
                    mask[i(u + a, v + b)].layer = 0;
                }
            }
            out(u, v, w, h, k);
            u += w;
        }
    }
}

/// Свет и затенение четырёх углов грани. f — клетка перед гранью.
fn corners(r: &Region, l: &Light, f: Cell, ua: usize, va: usize) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let look = |du: i32, dv: i32| {
        let mut c = f;
        c[ua] += du;
        c[va] += dv;
        let shut = full(r.get(c));
        (shut, l.of(r, c))
    };
    let own = l.of(r, f);
    let mut near = [[(false, (0, 0)); 3]; 3];
    for (dv, row) in near.iter_mut().enumerate() {
        for (du, n) in row.iter_mut().enumerate() {
            if (du, dv) != (1, 1) {
                *n = look(du as i32 - 1, dv as i32 - 1);
            }
        }
    }
    let (mut sky, mut lamp, mut ao) = ([0; 4], [0; 4], [0; 4]);
    for (k, (su, sv)) in [(0, 0), (2, 0), (2, 2), (0, 2)].into_iter().enumerate() {
        let (a, b, c) = (near[1][su], near[sv][1], near[sv][su]);
        let (mut s, mut p, mut n) = (own.0 as u32, own.1 as u32, 1);
        for (i, (shut, v)) in [a, b, c].into_iter().enumerate() {
            // Угловая клетка за двумя стенами света не даёт.
            if !shut && !(i == 2 && a.0 && b.0) {
                s += v.0 as u32;
                p += v.1 as u32;
                n += 1;
            }
        }
        sky[k] = (s * 20 / n) as u8;
        lamp[k] = (p * 20 / n) as u8;
        ao[k] = if a.0 && b.0 { 0 } else { 3 - a.0 as u8 - b.0 as u8 - c.0 as u8 };
    }
    (sky, lamp, ao)
}

/// Свет далёкой грани: одинаковый в углах, пять ступеней.
fn even((sky, lamp): (u8, u8)) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let v = |v: u8| [v.div_ceil(3) * 60; 4];
    (v(sky), v(lamp), [3; 4])
}

/// Свет верхней грани в углах клетки (0,0), (1,0), (1,1), (0,1) по X и Z. f — клетка над гранью.
pub(crate) fn lid(r: &Region, l: &Light, f: Cell, fine: bool) -> [[u8; 3]; 4] {
    let (sky, lamp, ao) = if fine { corners(r, l, f, 0, 2) } else { even(l.of(r, f)) };
    std::array::from_fn(|k| [sky[k], lamp[k], ao[k] * 85])
}

/// Свет боковой грани клетки в углах по порядку ключа: 00, 10, 11, 01, по горизонтали и вверх.
pub(crate) fn pane_light(r: &Region, l: &Light, c: Cell, dir: usize) -> [[u8; 3]; 4] {
    let (_, ua, va) = axes(dir);
    let (sky, lamp, ao) = corners(r, l, add(c, DIRS[dir]), ua, va);
    std::array::from_fn(|k| [sky[k], lamp[k], ao[k] * 85])
}

/// Слитые грани чанка. Вдали свет на грани ровный и ступенчатый: так сливается втрое больше.
/// `shut` — окна, которые рисуются сплошными кубами стекла, пустой список — таких нет.
pub fn faces(r: &Region, l: &Light, k: &Shell, rooms: &Rooms, level: usize, detail: Detail, shut: &[bool], mut out: impl FnMut(Face)) {
    let (fine, trees) = (detail.fine(), detail > Detail::Far);
    // Стволы и листва кубами не рисуются ни вблизи, ни вдали.
    let slim = |c: Cell| if trees { thin(r, c) } else { stem(r, c) };
    let dull = |c: Cell| !shut.is_empty() && Light::index(r, c).is_some_and(|i| shut[i]);
    let y0 = level as i32 * S;
    let high = (NY - y0).min(S);
    let origin = [r.x, y0, r.z];
    let size = [S, high, S];
    let mut mask = vec![Key::default(); (S * S) as usize];
    for dir in 0..6 {
        let (na, ua, va) = axes(dir);
        for depth in 0..size[na] {
            let mut any = false;
            for v in 0..size[va] {
                for u in 0..size[ua] {
                    let mut c = origin;
                    c[na] += depth;
                    c[ua] += u;
                    c[va] += v;
                    let b = clean(r, c);
                    let window = dull(c);
                    if !(full(b) || window) || slim(c) || k.carved(c) || dir == 2 && k.split(c) {
                        continue;
                    }
                    let f = [c[0] + DIRS[dir][0], c[1] + DIRS[dir][1], c[2] + DIRS[dir][2]];
                    if dir / 2 != 1 && k.joined(r, c, f) {
                        continue;
                    }
                    // Дно мира никто не видит.
                    if f[1] < 0 || dull(f) || !visible(b, r.get(f)) && !slim(f) && !k.open(f, dir) {
                        continue;
                    }
                    // Глубину комнат и подвалы издалека не видно, а граней там больше, чем на улице.
                    let own = l.of(r, f);
                    if !fine && own.0 < DEEP && own.1 == 0 && f[1] < NY {
                        continue;
                    }
                    let coat: Coat = if window { L::Glass.into() } else if k.painted(c) && b == B::Mark { L::Asphalt.into() } else { rooms.coat(r, b, dir, c).unwrap_or_else(|| face(b, dir, c, &|c| clean(r, c)).into()) };
                    let (sky, lamp, ao) = if fine { corners(r, l, f, ua, va) } else { even(own) };
                    mask[(v * size[ua] + u) as usize] = Key { layer: coat.layer as u8 + 1, dye: coat.dye, sky, lamp, ao };
                    any = true;
                }
            }
            if any {
                merge((size[ua], size[va]), &mut mask, |u, v, w, h, key| out(Face { dir, depth, u, v, w, h, key }));
            }
        }
    }
}

/// Чем была клетка, пока её не залило слизью: пол и стена под потёками остаются такими же, как рядом.
fn clean(r: &Region, c: Cell) -> B {
    let b = r.get(c);
    if b != B::Slime || r.coarse {
        return b;
    }
    // Пол или стена, видно по тому, есть ли опора под ногами рядом: над полом пусто, над стеной тоже стена.
    let wall = full(r.get(up(c)));
    let near = (1..6i32).flat_map(|n| (-n..=n).flat_map(move |x| [(x, -n), (x, n), (-n, x), (n, x)]));
    let same = |x: &B| full(*x) && *x != B::Slime;
    if wall {
        return [up(c), add(c, [0, -1, 0])].map(|c| r.get(c)).into_iter().find(|b| same(b) && !b.floor()).unwrap_or(B::Wallpaper);
    }
    // На дворе это трава или асфальт рядом, в доме — пол: над ним так же пусто. Пол из-за стены на лужайку не попадёт.
    let open = |c: Cell| (up(c)[1]..NY).all(|y| !full(r.get([c[0], y, c[2]])));
    let out = open(c);
    near.map(|(x, z)| add(c, [x, 0, z])).filter(|c| !full(r.get(up(*c))) && open(*c) == out).map(|c| r.get(c)).find(|b| same(b) && (out || b.floor())).unwrap_or(if out { B::Dirt } else { B::Floor })
}
fn up(c: Cell) -> Cell {
    add(c, [0, 1, 0])
}

/// Потёки слизи поверх пола и стен: выпуклая плёнка с рваным краем, который не знает о клетках.
fn slime(r: &Region, l: &Light, level: usize, detail: Detail, m: &mut ChunkMesh) {
    if r.coarse {
        return;
    }
    let y0 = level as i32 * S;
    let n = if detail.fine() { 14usize } else { 5 };
    for z in r.z..r.z + S {
        for x in r.x..r.x + S {
            for y in y0..(y0 + S).min(NY) {
                let c = [x, y, z];
                if r.get(c) != B::Slime {
                    continue;
                }
                let o = [(x - r.x) as f32, (y - y0) as f32, (z - r.z) as f32];
                for (dir, d) in DIRS.iter().enumerate() {
                    let f = add(c, *d);
                    if dir == 3 || full(r.get(f)) || !detail.fine() && l.of(r, f).0 < DEEP && l.of(r, f).1 == 0 {
                        continue;
                    }
                    let (na, ua, va) = axes(dir);
                    // Залита ли клетка (i, j) вокруг этой в плоскости грани.
                    let wet: [[f32; 3]; 3] = std::array::from_fn(|j| {
                        std::array::from_fn(|i| {
                            let mut q = c;
                            q[ua] += i as i32 - 1;
                            q[va] += j as i32 - 1;
                            f32::from(r.get(q) == B::Slime && !full(r.get(add(q, *d))))
                        })
                    });
                    // Толщина плёнки: в середине залитых клеток большая, к сухим сходит на нет, шум рвёт край.
                    let thick = |a: f32, b: f32| {
                        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
                        let side = |t: f32| if t < 0.5 { (0usize, t + 0.5) } else { (1, t - 0.5) };
                        let ((i, s), (j, t)) = (side(a), side(b));
                        let (s, t) = (ease(s), ease(t));
                        let row = |j: usize| wet[j][i] + (wet[j][i + 1] - wet[j][i]) * s;
                        let own = row(j) + (row(j + 1) - row(j)) * t;
                        let (u, v) = ((c[ua] as f32 + a) / 16.0, (c[va] as f32 + b) / 16.0);
                        let s = (na as u32) * 31 + 5;
                        let blot = swirl(u, v, 14, s) * 0.5 + swirl(u, v, 31, s + 1) * 0.33 + swirl(u, v, 67, s + 2) * 0.17;
                        // На стене слизь стекает: пятна вытянуты вниз.
                        let run = if dir / 2 == 1 { 0.0 } else { (swirl(u, 0.37, 58, s + 3) - 0.5) * 0.5 };
                        own - 0.74 + (blot - 0.5) * 1.9 + run
                    };
                    let step = 1.0 / n as f32;
                    let h: Vec<f32> = (0..(n + 1) * (n + 1)).map(|k| thick((k % (n + 1)) as f32 * step, (k / (n + 1)) as f32 * step)).collect();
                    let out = if dir.is_multiple_of(2) { 1.0 } else { -1.0 };
                    let base = if dir.is_multiple_of(2) { 1.0 } else { 0.0 };
                    // Плавно от нуля: капля у края круче, дальше почти ровно.
                    let rise = |t: f32| 0.006 + 0.05 * (t.max(0.0) * 2.2).min(1.0).sqrt() * (0.35 + 0.65 * t.clamp(0.0, 1.0));
                    let (sky, lamp, ao) = corners(r, l, f, ua, va);
                    let blend = |v: [u8; 4], a: f32, b: f32| {
                        let v = v.map(f32::from);
                        let (p, q) = (v[0] + (v[1] - v[0]) * a, v[3] + (v[2] - v[3]) * a);
                        p + (q - p) * b
                    };
                    let spot = |a: f32, b: f32, t: f32| -> (V3, V3, [f32; 2], [u8; 4]) {
                        let mut p = [0.0; 3];
                        (p[na], p[ua], p[va]) = (base + out * rise(t), a, b);
                        let p: V3 = std::array::from_fn(|i| p[i] + o[i]);
                        let e = 0.06;
                        let (du, dv) = (rise(thick(a + e, b)) - rise(thick(a - e, b)), rise(thick(a, b + e)) - rise(thick(a, b - e)));
                        let mut q = [0.0; 3];
                        (q[na], q[ua], q[va]) = (out, -du / (2.0 * e), -dv / (2.0 * e));
                        let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
                        (p, q.map(|v| v / len), spread_uv(p, dir, L::Slime.span()), [blend(sky, a, b) as u8, blend(lamp, a, b) as u8, (blend(ao, a, b) * 85.0) as u8, L::Slime as u8])
                    };
                    for j in 0..n {
                        for i in 0..n {
                            let at = |k: usize| (i + usize::from(k == 1 || k == 2), j + usize::from(k >= 2));
                            let h4: [f32; 4] = std::array::from_fn(|k| h[at(k).1 * (n + 1) + at(k).0]);
                            if h4.iter().all(|h| *h <= 0.0) {
                                continue;
                            }
                            // Многоугольник там, где плёнка есть: углы и точки, где она кончается.
                            let mut ring4 = vec![];
                            for k in ring(dir).into_iter().zip(ring(dir).into_iter().cycle().skip(1)) {
                                let (p, q) = (at(k.0), at(k.1));
                                let (a, b) = (h4[k.0], h4[k.1]);
                                let place = |p: (usize, usize)| (p.0 as f32 * step, p.1 as f32 * step);
                                let (pa, pb) = (place(p), place(q));
                                if a > 0.0 {
                                    ring4.push((pa.0, pa.1, a));
                                }
                                if (a > 0.0) != (b > 0.0) {
                                    // Доля от меньшего номера к большему: у соседних квадратов точка одна и та же.
                                    let t = a / (a - b);
                                    ring4.push((pa.0 + (pb.0 - pa.0) * t, pa.1 + (pb.1 - pa.1) * t, 0.0));
                                }
                            }
                            let all: Vec<_> = ring4.into_iter().map(|(a, b, t)| spot(a, b, t)).collect();
                            for k in (1..all.len().saturating_sub(1)).step_by(2) {
                                let v = [all[0], all[k], all[k + 1], all[(k + 2).min(all.len() - 1)]];
                                m.solid.patch(v.map(|v| v.0), v.map(|v| v.1), v.map(|v| v.2), v.map(|v| v.3));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Развёртка на грани: вправо и вниз, если смотреть на неё с лица.
fn spread_uv(p: V3, dir: usize, span: f32) -> [f32; 2] {
    let v = match dir {
        0 => [-p[2], -p[1]],
        1 => [p[2], -p[1]],
        2 | 3 => [p[0], p[2]],
        4 => [p[0], -p[1]],
        _ => [-p[0], -p[1]],
    };
    [v[0] / span, v[1] / span]
}

/// Углы прямоугольника грани против часовой стрелки с лица, в порядке ключа 00, 10, 11, 01 с возможным отражением.
fn ring(dir: usize) -> [usize; 4] {
    // Для сторон, где U × V смотрит внутрь, обход разворачивается.
    if matches!(dir, 0 | 2 | 5) { [0, 3, 2, 1] } else { [0, 1, 2, 3] }
}

fn emit(m: &mut ChunkMesh, f: Face) {
    let (na, ua, va) = axes(f.dir);
    let leaf = f.key.layer == L::Leaves as u8 + 1 || f.key.layer == L::Pine as u8 + 1;
    let buf = if leaf { &mut m.cut } else { &mut m.solid };
    let layer = f.key.layer - 1;
    let span = ALL[layer as usize].span();
    let front = if f.dir.is_multiple_of(2) { 1.0 } else { 0.0 };
    let corner = |k: usize| {
        let mut p = [0.0; 3];
        p[na] = f.depth as f32 + front;
        p[ua] = (f.u + if k == 1 || k == 2 { f.w } else { 0 }) as f32;
        p[va] = (f.v + if k >= 2 { f.h } else { 0 }) as f32;
        p
    };
    let order = ring(f.dir);
    let p = order.map(corner);
    let mut uv = p.map(|p| spread_uv(p, f.dir, span));
    if f.key.dye > 0 {
        tinted(&mut uv, f.key.dye as usize - 1);
    }
    buf.quad(p, DIRS[f.dir].map(|v| v as f32), uv, order.map(|k| [f.key.sky[k], f.key.lamp[k], f.key.ao[k] * 85, layer]));
}

/// Свет в узле сетки: среднее по восьми клеткам вокруг него.
fn knot(r: &Region, l: &Light, p: Cell) -> V3 {
    let (mut sky, mut lamp, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..8 {
        let q = [p[0] - (i & 1), p[1] - (i >> 1 & 1), p[2] - (i >> 2 & 1)];
        if !full(r.get(q)) {
            let v = l.of(r, q);
            sky += v.0 as f32;
            lamp += v.1 as f32;
            n += 1.0;
        }
    }
    let n = n.max(1.0);
    [sky / n * 20.0, lamp / n * 20.0, (0.55 + 0.45 * (n / 4.0).min(1.0)) * 255.0]
}
/// Свет в восьми углах клетки для форм внутри неё.
fn cube_light(r: &Region, l: &Light, c: Cell) -> [[f32; 3]; 8] {
    std::array::from_fn(|k| knot(r, l, [c[0] + (k & 1) as i32, c[1] + (k >> 1 & 1) as i32, c[2] + (k >> 2 & 1) as i32]))
}
fn mix(q: &[[f32; 3]; 8], p: V3, layer: L) -> [u8; 4] {
    let [x, y, z] = p.map(|v| v.clamp(0.0, 1.0));
    let to = |a: V3, b: V3, t: f32| -> V3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let row = |k: usize| to(q[k], q[k + 1], x);
    let o = to(to(row(0), row(2), y), to(row(4), row(6), y), z);
    [o[0] as u8, o[1] as u8, o[2] as u8, layer as u8]
}

/// Стоит ли строить мебель и двери в этой клетке: их не видно в глубине тёмных комнат и за сто с лишним блоков.
fn worth(r: &Region, l: &Light, c: Cell, detail: Detail) -> bool {
    let (b, fine) = (r.get(c), detail.fine());
    // Мебель в комнатах за сто с лишним блоков не разглядеть.
    if !fine && !outer(b) && l.of(r, c).0 < SKY {
        return false;
    }
    // Двери и мебель в темноте, где не строятся и сами стены. Закрытая дверь света не несёт, его берём рядом.
    let dark = |least: u8| b != B::Candle && [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].iter().all(|d| {
        let (sky, lamp) = l.of(r, add(c, *d));
        sky < least && lamp == 0
    });
    fine || !dark(DEEP)
}

/// Формы одного чанка: двери, стёкла, лестницы. `lite` — простой набор: вдали без тонких брусков.
/// `shut` — окна, уже нарисованные гранями.
fn shapes(r: &Region, l: &Light, k: &Shell, rooms: &Rooms, level: usize, detail: Detail, lite: bool, shut: &[bool], m: &mut ChunkMesh) {
    let fine = detail.fine();
    let y0 = level as i32 * S;
    let get = |c: Cell| r.get(c);
    for z in r.z..r.z + S {
        for x in r.x..r.x + S {
            for y in y0..(y0 + S).min(NY) {
                let c = [x, y, z];
                let b = r.get(c);
                // Мебель рисует `home`, плиткам дальнего города хватает брусков. Кузова машин, самолёт и хлам на полосе — модели поверх блоков `CarBody`.
                if !shaped(b) || k.carved(c) || detail != Detail::Vast && home::redone(b) || b == B::CarBody || matches!(b, B::Trunk | B::CarGlass) && r.cars.iter().any(|a| a.has(c)) {
                    continue;
                }
                if !shut.is_empty() && Light::index(r, c).is_some_and(|i| shut[i]) {
                    continue;
                }
                if !worth(r, l, c, detail) {
                    continue;
                }
                let mut s = match r.mark(c) {
                    Mark::Shut => shape(b, c, &get),
                    m => searched(b, c, &get, m == Mark::Kept, m == Mark::Bare),
                };
                // Прутья, стойки и ножки издалека тоньше точки экрана. Фонари и кресты остаются: по ним узнают улицу и церковь.
                if lite && !fine && !matches!(b, B::Post | B::Lamp | B::Cross) {
                    s.pieces.retain(|p| (0..3).filter(|&i| p.hi[i] - p.lo[i] < THIN).count() < 2);
                }
                // Внутренняя дверь крашена под свою квартиру.
                let paint = if matches!(b, B::Door | B::DoorOpen) { rooms.door(r, c) } else { None };
                if paint.is_some() {
                    for p in &mut s.pieces {
                        p.faces = p.faces.map(|l| match l {
                            L::DoorLow => L::PanelLow,
                            L::DoorTop => L::PanelTop,
                            _ => L::Gloss,
                        });
                    }
                }
                // Мебель под хозяев: чья она, видно по свободной клетке рядом.
                let owner = if home::redone(b) { let foot = [x, if r.get([x, y - 1, z]) == b { y - 1 } else { y }, z]; TURNS.iter().find_map(|d| r.owner(add(foot, *d))) } else { None };
                let light = cube_light(r, l, c);
                let o = [(x - r.x) as f32, (y - y0) as f32 + k.stand(r, c), (z - r.z) as f32];
                for p in &s.pieces {
                    for (dir, d) in DIRS.iter().enumerate() {
                        let (na, ua, va) = axes(dir);
                        let edge = if dir % 2 == 0 { p.hi[na] } else { p.lo[na] };
                        // Грань вплотную к целому блоку или внутри соседнего бруска не видна.
                        if (edge == 0.0 || edge == 1.0) && full(r.get([c[0] + d[0], c[1] + d[1], c[2] + d[2]])) || s.pieces.iter().any(|q| q.hides(p, dir)) {
                            continue;
                        }
                        let clad = owner.and_then(|w| home::suite::clad(w, b, p.faces[dir]));
                        let (layer, paint) = clad.map_or((p.faces[dir], paint), |v| (v.layer, v.dye.checked_sub(1).map(usize::from)));
                        let corner = |k: usize| {
                            let mut q = [0.0; 3];
                            q[na] = edge;
                            q[ua] = if k == 1 || k == 2 { p.hi[ua] } else { p.lo[ua] };
                            q[va] = if k >= 2 { p.hi[va] } else { p.lo[va] };
                            q
                        };
                        let q = ring(dir).map(corner);
                        let mut uv = if layer.whole() { frame(q, dir, p) } else { q.map(|q| spread_uv(std::array::from_fn(|i| q[i] + o[i]), dir, layer.span())) };
                        if let Some(d) = paint {
                            tinted(&mut uv, d);
                        }
                        m.solid.quad(q.map(|q| std::array::from_fn(|i| q[i] + o[i])), d.map(|v| v as f32), uv, q.map(|q| mix(&light, q, layer)));
                    }
                }
                for s in &s.sheets {
                    sheet(s, o, &light, m);
                }
                if b == B::Puddle {
                    // Вода по щиколотку: один лист на клетку, края закрывают стены.
                    let p = ring(2).map(|k| [o[0] + f32::from(u8::from(k == 1 || k == 2)), o[1] + 0.09, o[2] + f32::from(u8::from(k >= 2))]);
                    // Числа те же, что в `shore`: вода мутная, до берега далеко, ни волн, ни пены.
                    let tint = p.map(|q| {
                        let [sky, lamp, ..] = mix(&light, std::array::from_fn(|i| q[i] - o[i]), L::Water);
                        [sky, lamp, 0, 0]
                    });
                    m.water.quad(p, [0.0, 1.0, 0.0], [[0.8, 2.0]; 4], tint);
                }
            }
        }
    }
}

/// Машины, чей угол стоит в этом чанке.
fn autos(r: &Region, l: &Light, level: usize, (lod, see): (Lod, bool), m: &mut ChunkMesh) {
    let o = [r.x, level as i32 * S, r.z];
    let mine = |a: &&Auto| (0..3).all(|k| (o[k]..o[k] + S).contains(&a.at[k]));
    for (a, up) in r.cars.iter().zip(&r.trunks).filter(|(a, _)| mine(a)) {
        // Свет берётся в клетке под каждой вершиной: длинная машина стоит и в тени, и под фонарём.
        let mut lit: Vec<(Cell, [V3; 8])> = vec![];
        let quads = cars::car(a, *up, lod, see);
        // Свет внутрь идёт через открытые задние двери, а под крышку багажника сверху, и гаснет вглубь: в легковой быстрее.
        let rear = a.cell(a.model.wide() / 2, if a.model.profile()[0] == 1 { 0 } else { -1 }, 1);
        let fade = if cars::roomy(a.model) { 0.13 } else { 0.3 };
        let inside = cube_light(r, l, rear);
        let long = a.model.long() as f32;
        let depth = |p: V3| {
            let z = if a.along { p[2] } else { p[0] };
            if a.flip { long - z } else { z }
        };
        m.solid.room(quads.len());
        for q in &quads {
            let tint = std::array::from_fn(|i| {
                if q.gain < 1.0 {
                    let t = mix(&inside, [0.5; 3], q.layer);
                    let k = q.gain * (1.0 - fade * depth(q.at[i])).clamp(0.3, 1.0);
                    return [(t[0] as f32 * k) as u8, (t[1] as f32 * k) as u8, 225, t[3]];
                }
                let near: V3 = std::array::from_fn(|k| q.at[i][k] + q.normal[i][k] * 0.02);
                let cell = near.map(|v| v.floor() as i32);
                let c = add(a.at, [cell[0], cell[1].max(0), cell[2]]);
                let n = lit.iter().position(|x| x.0 == c).unwrap_or_else(|| {
                    lit.push((c, cube_light(r, l, c)));
                    lit.len() - 1
                });
                let mut t = mix(&lit[n].1, std::array::from_fn(|k| near[k] - (c[k] - a.at[k]) as f32), q.layer);
                // Под днищем темнее, и у нижнего края тоже.
                t[2] = (255.0 * (0.4 + 0.6 * (q.at[i][1] / 0.6).min(1.0))) as u8;
                t
            });
            // Сквозь прозрачные стёкла виден салон.
            let buf = if q.layer == L::Glass { &mut m.clear } else { &mut m.solid };
            buf.patch(q.at.map(|p| std::array::from_fn(|k| p[k] + (a.at[k] - o[k]) as f32)), q.normal, q.uv, tint);
        }
    }
}

/// Текстура на всю грань бруска: лево-верх грани — начало текстуры.
fn frame(q: [V3; 4], dir: usize, p: &Piece) -> [[f32; 2]; 4] {
    q.map(|q| {
        let t: V3 = std::array::from_fn(|i| (q[i] - p.lo[i]) / (p.hi[i] - p.lo[i]));
        match dir {
            0 => [1.0 - t[2], 1.0 - t[1]],
            1 => [t[2], 1.0 - t[1]],
            2 | 3 => [t[0], t[2]],
            4 => [t[0], 1.0 - t[1]],
            _ => [1.0 - t[0], 1.0 - t[1]],
        }
        .map(whole)
    })
}

/// Плоскость с двух сторон: у каждой своя нормаль, поэтому свет падает верно.
fn sheet(s: &Sheet, o: V3, light: &[[f32; 3]; 8], m: &mut ChunkMesh) {
    let buf = if s.layer == L::Glass { &mut m.clear } else { &mut m.cut };
    let d = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let n = [-d[1] / len, 0.0, d[0] / len];
    let wide = if s.layer == L::Crop { 1.0 } else { len };
    let q = [[s.a[0], s.y[0], s.a[1]], [s.b[0], s.y[0], s.b[1]], [s.b[0], s.y[1], s.b[1]], [s.a[0], s.y[1], s.a[1]]];
    let uv = if s.layer == L::Glass && len < 0.9 {
        // Стекло распахнутой створки: её рама собрана из брусков, с картинки берём одну середину.
        [[0.1, 0.9], [0.5, 0.9], [0.5, 0.1], [0.1, 0.1]]
    } else {
        [[0.0, 1.0], [wide, 1.0], [wide, 0.0], [0.0, 0.0]]
    };
    let tint = q.map(|q| mix(light, q, s.layer));
    let p: [V3; 4] = q.map(|q| std::array::from_fn(|i| q[i] + o[i]));
    let back = [1, 0, 3, 2];
    buf.quad(p, n, uv, tint);
    buf.quad(back.map(|i| p[i]), n.map(|v| -v), back.map(|i| uv[i]), back.map(|i| tint[i]));
}

/// Плоскость с произвольными углами и нормалями: ветка, стебель. Видна с обеих сторон, освещена одинаково.
fn leaf(b: &mut Buf, p: [V3; 4], n: V3, tint: [[u8; 4]; 4]) {
    const UV: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    b.quad(p, n, UV, tint);
    let back = [1, 0, 3, 2];
    b.quad(back.map(|i| p[i]), n, back.map(|i| UV[i]), back.map(|i| tint[i]));
}

/// Куда смотрит крона в клетке c и сколько листвы вокруг, 0..1. Считается по соседям в двух блоках, поэтому свет ложится
/// на крону целиком, как на шар, а не на каждую ветку отдельно.
fn crown(r: &Region, c: Cell) -> (V3, f32) {
    let (mut out, mut n) = ([0.0f32; 3], 0);
    for k in 0..125 {
        let d = [k % 5 - 2, k / 5 % 5 - 2, k / 25 - 2];
        if d != [0; 3] && leafy(r.get([c[0] + d[0], c[1] + d[1], c[2] + d[2]])) {
            n += 1;
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as f32;
            (0..3).for_each(|i| out[i] -= d[i] as f32 / far);
        }
    }
    // Немного вверх: сверху на крону падает небо.
    out[1] += 1.2;
    let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt().max(0.01);
    (out.map(|v| v / len), n as f32 / 124.0)
}
/// Порода дерева на «Подробных» моделях: рост, ширина кроны, толщина ствола. Клетки мира у всех деревьев одинаковые.
#[derive(Clone, Copy)]
struct Tree {
    /// 1 — дуб, 2 — липа, 3 — берёза, 4 — тополь, 5 — старое, полузасохшее. По номеру шейдер красит листву и кору.
    kind: u8,
    axis: [f32; 2],
    top: f32,
    wide: f32,
    tall: f32,
    /// Насколько крона сужается кверху.
    cone: f32,
    stem: f32,
    /// Веток в клетке кроны.
    count: usize,
}
impl Tree {
    /// Дерево, которому принадлежит клетка ствола. У ёлок и столбов породы нет.
    fn of(r: &Region, [x, y, z]: Cell) -> Option<Tree> {
        let top = (y..NY).take_while(|y| r.get([x, *y, z]) == B::Log).last()?;
        if !r.models || r.get([x, top + 1, z]) != B::Leaves {
            return None;
        }
        let h = hash([x, 11, z]);
        let own = |k: u32| (h >> k & 15) as f32 / 15.0 - 0.5;
        let (kind, wide, tall, cone, stem, count) = [(1, 1.40, 1.05, 0.0, 1.30, 10), (2, 1.05, 1.40, 0.25, 1.0, 8), (3, 0.78, 1.75, 0.35, 0.60, 7), (4, 0.55, 2.60, 0.45, 0.85, 9), (5, 1.10, 1.20, 0.0, 0.95, 3)][[0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 4, 4][(h >> 8) as usize % 12]];
        Some(Tree { kind, axis: [x as f32 + 0.5, z as f32 + 0.5], top: top as f32, wide: wide * (1.0 + 0.24 * own(0)), tall: tall * (1.0 + 0.24 * own(4)), cone, stem, count })
    }
    /// Все деревья, чьи кроны заходят в чанк.
    fn all(r: &Region, y0: i32) -> Vec<Tree> {
        let mut out = vec![];
        for x in r.x - 6..r.x + S + 6 {
            for z in r.z - 6..r.z + S + 6 {
                for y in (y0 - 5).max(0)..(y0 + S + 4).min(NY - 1) {
                    if r.get([x, y, z]) == B::Log && r.get([x, y + 1, z]) == B::Leaves {
                        out.extend(Tree::of(r, [x, y, z]));
                    }
                }
            }
        }
        out
    }
    fn near(all: &[Tree], p: V3) -> Option<&Tree> {
        let far = |t: &Tree| (t.axis[0] - p[0]).powi(2) + (t.axis[1] - p[2]).powi(2);
        all.iter().filter(|t| far(t) < 25.0 && (-3.0..5.5).contains(&(p[1] - t.top))).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// Точка обычной кроны на месте, где она у этой породы.
    fn warp(&self, p: V3) -> V3 {
        let up = p[1] - self.top - 1.0;
        let wide = self.wide * (1.0 - self.cone * (up / 2.0).clamp(-1.0, 1.0));
        [self.axis[0] + (p[0] - self.axis[0]) * wide, self.top + 1.0 + up * self.tall + (self.tall - 1.0) * 1.2, self.axis[1] + (p[2] - self.axis[1]) * wide]
    }
}
/// Сук от ствола к клетке кроны: снизу и в просветах видно, на чём держится листва. Только «Подробные» модели.
fn limb(r: &Region, l: &Light, c: Cell, o: V3, tree: Option<&Tree>, m: &mut ChunkMesh) {
    let h = hash(c);
    if h & 3 != 0 {
        return;
    }
    // Ближайший ствол этого дерева: сук отходит от него ниже своей клетки.
    let near = (-3i32..=3).flat_map(|dx| (-3i32..=3).map(move |dz| (dx, dz))).filter(|(a, b)| a * a + b * b > 1).min_by_key(|(a, b)| (a * a + b * b) * 100 + i32::from(![1, 2].iter().any(|k| r.get([c[0] + a, c[1] - k, c[2] + b]) == B::Log)) * 10_000);
    let Some((dx, dz)) = near.filter(|(a, b)| [1, 2].iter().any(|k| r.get([c[0] + a, c[1] - k, c[2] + b]) == B::Log)) else { return };
    let far = ((dx * dx + dz * dz) as f32).sqrt();
    let bow = bow([c[0] + dx, c[2] + dz], c[1] as f32 - 1.0);
    let s = |k: u32| (h >> (k * 5 + 2) & 31) as f32 / 31.0 - 0.5;
    let from = [o[0] + dx as f32 + 0.5 + bow[0], o[1] - 0.55 * far.min(2.2) + s(0) * 0.4, o[2] + dz as f32 + 0.5 + bow[1]];
    let to = [o[0] + 0.5 + s(1) * 0.6, o[1] + 0.55 + s(2) * 0.5, o[2] + 0.5 + s(3) * 0.6];
    let to = tree.map_or(to, |t| { let p = t.warp(std::array::from_fn(|i| to[i] - o[i] + c[i] as f32)); std::array::from_fn(|i| p[i] + o[i] - c[i] as f32) });
    // Сук выгнут: сначала в сторону, потом вверх.
    let mid = [from[0] + (to[0] - from[0]) * 0.55 + s(4) * 0.3, from[1] + (to[1] - from[1]) * 0.36, from[2] + (to[2] - from[2]) * 0.55 - s(4) * 0.3];
    let thick = 0.055 + 0.022 * far.min(3.0);
    let (sky, lamp) = l.of(r, c);
    let tint = [sky.max(6) * 20 + tree.map_or(0, |t| t.kind), lamp * 20, 150, L::Bark as u8];
    const N: usize = 5;
    let mut ring = |a: V3, b: V3, ra: f32, rb: f32| {
        let d = crate::kit::unit(crate::kit::sub(b, a));
        let e = crate::kit::unit(crate::kit::cross(d, [0.3, 0.9, 0.31]));
        let f = crate::kit::cross(d, e);
        let long = crate::kit::dot(crate::kit::sub(b, a), d);
        for k in 0..N {
            let at = |k: usize| -> V3 {
                let (s, c) = (k as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
                std::array::from_fn(|i| e[i] * c + f[i] * s)
            };
            let (p, q) = (at(k), at(k + 1));
            let on = |o: V3, n: V3, r: f32| -> V3 { std::array::from_fn(|i| o[i] + n[i] * r) };
            let u = |k: usize| k as f32 / N as f32 * 0.5;
            m.solid.patch([on(a, p, ra), on(a, q, ra), on(b, q, rb), on(b, p, rb)], [p, q, q, p], [[u(k), 0.0], [u(k + 1), 0.0], [u(k + 1), -long / 2.0], [u(k), -long / 2.0]], [tint; 4]);
        }
    };
    ring(from, mid, thick, thick * 0.66);
    ring(mid, to, thick * 0.66, 0.018);
}
/// Насколько ствол дерева в столбце отклонён на высоте y: живой ствол не бывает прямым, как столб.
fn bow([x, z]: [i32; 2], y: f32) -> [f32; 2] {
    let h = hash([x, 7, z]);
    let (a, b) = ((h & 255) as f32 / 40.0, (h >> 8 & 255) as f32 / 40.0);
    [((y * 0.42 + a).sin() + 0.4 * (y * 1.1 + b).sin()) * 0.075, ((y * 0.37 + b).sin() + 0.4 * (y * 1.3 + a).sin()) * 0.075]
}
/// Можно ли протянуть ветку от a до b (в координатах мира), не задев стену, окно или дверь.
fn open_way(r: &Region, a: V3, b: V3) -> bool {
    // Самая тонкая преграда занимает клетку, шаг втрое мельче её не перескочит.
    let n = (dist(a, b) / 0.3).ceil().max(1.0);
    (0..=n as i32).all(|k| {
        !bars(r, std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * k as f32 / n).floor() as i32))
    })
}
/// Часть дома, за которую ветка не заходит. Земля и ствол дерева не в счёт.
fn bars(r: &Region, c: Cell) -> bool {
    match r.get(c) {
        B::Grass | B::Dirt | B::Sand | B::Moss | B::Snow | B::Gravel | B::Hedge => false,
        // Ствол стоит столбом, а в стене избы брёвна лежат рядами.
        B::Log => DIRS.iter().filter(|d| d[1] == 0 && r.get(add(c, **d)) == B::Log).count() > 0,
        b => full(b) || b.door() || matches!(b, B::Glass | B::Grate | B::Planks | B::Sash),
    }
}

/// Ветки одной клетки кроны: свет на них общий, от всей кроны. На «Подробных» моделях веток больше, и они мельче.
fn boughs(r: &Region, c: Cell, o: V3, tree: Option<&Tree>, pine: bool, inner: bool, (sky, lamp): (u8, u8), rnd: &mut Rng, m: &mut ChunkMesh) {
    let tau = std::f32::consts::TAU;
    let (n, dense) = crown(r, c);
    // Под листвой темно: и в глубине, и под самой кроной.
    let over = (1..8).take_while(|k| leafy(r.get([c[0], c[1] + k, c[2]]))).count() as f32;
    let deep = ((dense - 0.30) / 0.62).clamp(0.0, 1.0);
    let shade = (255.0 * (1.0 - if r.models && !pine { 0.62 } else { 0.80 } * deep * deep) * (1.0 - 0.085 * over)).clamp(26.0, 255.0);
    let (layer, count, size) = match (pine, inner, r.models) {
        (false, true, _) => (L::Sprig, 1, 1.55),
        (false, false, true) => (L::Sprig, 4, 1.55),
        (false, false, false) => (L::Sprig, 3, 1.75),
        (true, true, _) => (L::Twig, 1, 1.5),
        (true, false, true) => (L::Twig, 5, 1.7),
        (true, false, false) => (L::Twig, 4, 1.8),
    };
    // Крона неровная: где-то ветки торчат дальше, где-то просвет. Пятна в пару метров, а не по клеткам.
    let lump = if r.models && !pine && !inner { ((c[0] as f32 * 1.13 + c[1] as f32 * 0.7).sin() + (c[2] as f32 * 0.97 - c[1] as f32 * 1.21).sin() + (c[0] as f32 * 0.61 + c[2] as f32 * 0.83).cos()) / 3.0 } else { 0.0 };
    let shade = (shade * (1.0 + 0.16 * lump)).clamp(26.0, 255.0);
    // Лиственное дерево на «Подробных»: широкая крона из множества мелких веток, собранных клубами.
    let lush = r.models && !pine && !inner;
    let count = if lush { tree.map_or(7, |t| t.count) } else { count };
    let count = if lump < -0.42 { count - 1 } else if lump > 0.3 { count + 1 } else { count };
    let size = if r.models && !pine { size * 0.84 } else { size };
    for k in 0..count {
        let a = tau * (k as f32 / count as f32 * 0.5 + rnd.f() * 0.3);
        let tilt = if pine { 0.9 + rnd.f() * 0.4 } else { (rnd.f() - 0.5) * 2.2 };
        let w = size * (0.72 + 0.5 * rnd.f()) * 0.5;
        let side = [a.cos() * w, 0.0, a.sin() * w];
        let up = [-a.sin() * tilt.sin() * w, tilt.cos() * w, a.cos() * tilt.sin() * w];
        // Крайние ветки торчат из кроны наружу: края у неё рваные.
        let push = rnd.f() * 0.55 - 0.1 + lump * 0.75;
        // Макушка вытянута вверх, нижние ветки свисают: крона не шар на палке.
        let push = if lush { push + 0.55 * rnd.f() + 0.45 * n[1].max(0.0) * rnd.f() } else { push };
        let mid: V3 = std::array::from_fn(|i| {
            let wide = if !lush { 1.0 } else if i == 1 { if n[1] < 0.0 { 0.4 } else { 0.8 } } else { 1.25 };
            o[i] + 0.5 + (rnd.f() - 0.5) * if lush { 1.0 } else { 0.7 } + n[i] * push * wide * (1.0 - deep)
        });
        let mid = tree.map_or(mid, |t| { let p = t.warp(std::array::from_fn(|i| mid[i] - o[i] + c[i] as f32)); std::array::from_fn(|i| p[i] + o[i] - c[i] as f32) });
        // Ветка у дома не лезет сквозь стену и окно: сначала становится короче, а если и так не помещается, её нет.
        let spread = |k: f32| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(s, t)| -> V3 { std::array::from_fn(|i| mid[i] + (side[i] * s + up[i] * t) * k) });
        let local = |q: V3| -> V3 { std::array::from_fn(|i| q[i] - o[i] + c[i] as f32) };
        let heart = c.map(|v| v as f32 + 0.5);
        if !open_way(r, heart, local(mid)) {
            continue;
        }
        let Some(p) = [1.0, 0.6, 0.35].into_iter().map(spread).find(|p| p.iter().all(|q| open_way(r, local(mid), local(*q)))) else { continue };
        let own = 0.86 + 0.14 * rnd.f();
        let normal = p.map(|q| {
            let v: V3 = std::array::from_fn(|i| n[i] + (q[i] - mid[i]) / w * if lush { 0.7 } else { 0.42 });
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.01);
            v.map(|v| v / len)
        });
        let tint = p.map(|q| [sky * 20 + tree.map_or(0, |t| t.kind), lamp * 20, (shade * own * if lush { 0.86 + 0.14 * ((q[1] - mid[1]) / 1.1).clamp(-1.0, 1.0) } else { 0.9 + 0.1 * ((q[1] - mid[1]) / w).clamp(-1.0, 1.0) }) as u8, layer as u8]);
        const UV: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        m.cut.patch(p, normal, UV, tint);
        let back = [1, 0, 3, 2];
        m.cut.patch(back.map(|i| p[i]), back.map(|i| normal[i]), back.map(|i| UV[i]), back.map(|i| tint[i]));
    }
}

/// Доля пучков травы «Очень далеко», которые растут только рядом.
const THICK: f32 = 0.62;

/// Деревья и трава вблизи: ветки вместо кубов листвы, круглые стволы, пучки травы.
/// `lite` — простой набор: в глубине кроны веток нет, стволы гранёные.
fn plants(r: &Region, l: &Light, k: &Shell, level: usize, grass: bool, lite: bool, m: &mut ChunkMesh) {
    let sides = if lite { 6 } else if r.models { 12 } else { 9 };
    let y0 = level as i32 * S;
    let tau = std::f32::consts::TAU;
    let trees = std::cell::OnceCell::new();
    for z in r.z..r.z + S {
        for x in r.x..r.x + S {
            for y in y0..(y0 + S).min(NY) {
                let c = [x, y, z];
                let b = r.get(c);
                let o = [(x - r.x) as f32, (y - y0) as f32, (z - r.z) as f32];
                let mut rnd = Rng::new((x as u64) << 40 ^ (y as u64) << 20 ^ z as u64);
                if leafy(b) {
                    let open: Vec<Cell> = DIRS.into_iter().filter(|d| !leafy(r.get([x + d[0], y + d[1], z + d[2]])) && !full(r.get([x + d[0], y + d[1], z + d[2]]))).collect();
                    if lite && open.is_empty() {
                        continue;
                    }
                    // Свет берём снаружи кроны: сама листва его гасит.
                    let (mut sky, mut lamp) = l.of(r, c);
                    for d in &open {
                        let v = l.of(r, [x + d[0], y + d[1], z + d[2]]);
                        (sky, lamp) = (sky.max(v.0), lamp.max(v.1));
                    }
                    let tree = if r.models && b != B::Pine { Tree::near(trees.get_or_init(|| Tree::all(r, y0)), c.map(|v| v as f32 + 0.5)) } else { None };
                    if r.models && b != B::Pine {
                        limb(r, l, c, o, tree, m);
                    }
                    boughs(r, c, o, tree, b == B::Pine, open.is_empty(), (sky, lamp), &mut rnd, m);
                } else if let Some(a) = linen(r, c) {
                    // В самой ткани темно: для света это сплошной блок.
                    let (sky, lamp) = DIRS.iter().map(|d| l.of(r, add(c, *d))).fold((0, 0), |a, b| (a.0.max(b.0), a.1.max(b.1)));
                    let shine = |k: u8, layer: L| [[sky * 20, lamp * 20, k, layer as u8]; 4];
                    // Точка: вдоль верёвки, вверх, поперёк.
                    let to = |u: f32, y: f32, v: f32| if a == 0 { [o[0] + u, o[1] + y, o[2] + 0.5 + v] } else { [o[0] + 0.5 - v, o[1] + y, o[2] + u] };
                    let out = |s: f32| if a == 0 { [0.0, 0.0, s] } else { [-s, 0.0, 0.0] };
                    let along = |n: i32| r.get(if a == 0 { [x + n, y, z] } else { [x, y, z + n] });
                    // Верёвка дотягивается до следующей тряпки или стойки: справа всегда, слева — от первой тряпки.
                    let run = |s: i32| (1..9).find(|n| full(along(n * s))).filter(|n| matches!(along(n * s), B::Cloth | B::Metal));
                    let end = |n: i32, s: f32| 0.5 + s * (n as f32 - if along(n * s as i32) == B::Metal { 0.0 } else { 0.5 });
                    let right = run(1).map_or(1.0, |n| end(n, 1.0));
                    let left = run(-1).filter(|n| along(-n) == B::Metal).map_or(0.0, |n| end(n, -1.0));
                    const ROPE: f32 = 0.9;
                    for s in [1.0, -1.0] {
                        let q = [to(left, ROPE - 0.01, 0.0), to(right, ROPE - 0.01, 0.0), to(right, ROPE + 0.01, 0.0), to(left, ROPE + 0.01, 0.0)];
                        let q = if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
                        m.solid.patch(q, [out(s); 4], [[0.0; 2]; 4], shine(120, L::Metal));
                    }
                    let layer = rnd.pick(&[L::Sheet, L::Sheet, L::Blanket, L::Cloth]);
                    let (u0, u1) = (0.04 + 0.1 * rnd.f(), 0.96 - 0.1 * rnd.f());
                    let (foot, sway, turn) = (-0.45 + 0.5 * rnd.f(), 0.02 + 0.02 * rnd.f(), rnd.f() * tau);
                    // Ткань собрана мягкими складками, внизу её отдувает сильнее.
                    const N: usize = 8;
                    // Изнанка отстоит на волос: иначе ткань затеняет сама себя полосами.
                    let p = |i: usize, low: bool, s: f32| {
                        let t = i as f32 / N as f32;
                        let fold = (t * tau * 1.5 + turn).sin() * sway;
                        to(u0 + (u1 - u0) * t, if low { foot } else { ROPE }, if low { fold * 1.6 + sway } else { fold * 0.25 } + s * 0.012)
                    };
                    for i in 0..N {
                        let uv = [(i, true), (i + 1, true), (i + 1, false), (i, false)].map(|(i, low)| [(u0 + (u1 - u0) * i as f32 / N as f32) / layer.span(), if low { ROPE - foot } else { 0.0 } / layer.span()]);
                        let slope = (((i as f32 + 0.5) / N as f32) * tau * 1.5 + turn).cos() * sway * 8.0;
                        for s in [1.0, -1.0] {
                            let n = if a == 0 { [-slope * s, 0.0, s] } else { [-s, 0.0, -slope * s] };
                            let len = (1.0 + slope * slope).sqrt();
                            let q = [p(i, true, s), p(i + 1, true, s), p(i + 1, false, s), p(i, false, s)];
                            let (q, uv) = if s > 0.0 { (q, uv) } else { ([q[1], q[0], q[3], q[2]], [uv[1], uv[0], uv[3], uv[2]]) };
                            m.solid.patch(q, [n.map(|v| v / len); 4], uv, shine(235, layer));
                        }
                    }
                } else if b == B::Metal && prop(r, c) {
                    let light = cube_light(r, l, c);
                    for dir in [0, 1, 2, 4, 5] {
                        let (na, ua, va) = axes(dir);
                        let (lo, hi) = ([0.46, 0.0, 0.46], [0.54, 1.0, 0.54]);
                        if dir == 2 && r.get([x, y + 1, z]) == B::Metal {
                            continue;
                        }
                        let q = ring(dir).map(|k| {
                            let mut q = [0.0; 3];
                            q[na] = if dir % 2 == 0 { hi[na] } else { lo[na] };
                            q[ua] = if k == 1 || k == 2 { hi[ua] } else { lo[ua] };
                            q[va] = if k >= 2 { hi[va] } else { lo[va] };
                            q
                        });
                        let uv = q.map(|q| spread_uv(std::array::from_fn(|i| q[i] + o[i]), dir, L::Metal.span()));
                        m.solid.quad(q.map(|q| std::array::from_fn(|i| q[i] + o[i])), DIRS[dir].map(|v| v as f32), uv, q.map(|q| mix(&light, q, L::Metal)));
                    }
                } else if b == B::Log && trunk(r, c) && post(c, &|c| r.get(c)) {
                    // Столб навеса: брус от земли до подшивки ската.
                    let top = k.roof_at(add(c, [0, 1, 0])).unwrap_or(1.0);
                    let light = cube_light(r, l, c);
                    let (lo, hi) = ([0.34, 0.0, 0.34], [0.66, top, 0.66]);
                    for dir in [0, 1, 4, 5] {
                        let (na, ua, va) = axes(dir);
                        let q = ring(dir).map(|k| {
                            let mut q = [0.0; 3];
                            q[na] = if dir % 2 == 0 { hi[na] } else { lo[na] };
                            q[ua] = if k == 1 || k == 2 { hi[ua] } else { lo[ua] };
                            q[va] = if k >= 2 { hi[va] } else { lo[va] };
                            q
                        });
                        let uv = q.map(|q| spread_uv(std::array::from_fn(|i| q[i] + o[i]), dir, L::WoodD.span()));
                        m.solid.quad(q.map(|q| std::array::from_fn(|i| q[i] + o[i])), DIRS[dir].map(|v| v as f32), uv, q.map(|q| mix(&light, q, L::WoodD)));
                    }
                } else if b == B::Log && trunk(r, c) {
                    let foot = full(r.get([x, y - 1, z])) && !trunk(r, [x, y - 1, z]);
                    let light = cube_light(r, l, [x, y, z]);
                    // В кроне ствол сходит на нет, а не обрывается пеньком.
                    let above = (1..6).take_while(|k| r.get([x, y + k, z]) == B::Log).count() as i32;
                    let leafed = r.models && leafy(r.get([x, y + above + 1, z]));
                    let tree = Tree::of(r, c);
                    let stem = tree.map_or(1.0, |t| t.stem);
                    // У высоких пород верхушка ствола тянется дальше вверх, внутрь кроны.
                    let tip = tree.map_or(0.0, |t| (t.tall - 1.0).max(0.0) * 2.8);
                    let shine = tree.map(|t| DIRS.iter().map(|d| l.of(r, add(c, *d)).0).max().unwrap_or(0) * 20 + t.kind);
                    let slim = |v: i32| {
                        let wide = (0.36 - 0.010 * (v - 9).clamp(0, 14) as f32) * stem;
                        if leafed { wide.min(0.05 + 0.04 * tip + 0.085 * (y + above + 1 - v) as f32) } else { wide }
                    };
                    let (r0, r1) = (if foot { 0.52 * stem } else { slim(y) }, slim(y + 1));
                    let (r_models, o_y) = (r.models, y as f32);
                    let point = |k: usize, y: f32, r: f32| {
                        let (s, c) = (k as f32 / sides as f32 * tau).sin_cos();
                        if !r_models {
                            return ([0.5 + c * r, y, 0.5 + s * r], [c, 0.0, s]);
                        }
                        // Ствол изогнут и не круглый, у земли расходится корнями.
                        let at = bow([x, z], o_y + y);
                        let root = if foot { (1.0 - y / 0.55).clamp(0.0, 1.0) } else { 0.0 };
                        let a = k as f32 / sides as f32 * tau;
                        let r = r * (1.0 + 0.05 * (a * 3.0 + z as f32).sin() + 0.30 * root * (a * 4.0 + x as f32).sin().max(-0.4));
                        ([0.5 + at[0] + c * r, y, 0.5 + at[1] + s * r], [c, 0.0, s])
                    };
                    // У корня ствол расширяется плавно.
                    // На склоне корень уходит до земли с нижней стороны.
                    let deep = if foot { [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]].map(|[a, b]| k.lift([x, y - 1, z], a, b)).into_iter().fold(0.0, f32::min) } else { 0.0 };
                    let mut steps = if foot { vec![(deep, r0), (0.18, r1 + 0.05), (0.5, r1 + 0.01), (1.0, r1)] } else { vec![(0.0, r0), (1.0, r1)] };
                    if above == 0 && tip > 0.2 {
                        steps.push((1.0 + tip, 0.02));
                    }
                    for (a, b) in steps.iter().zip(&steps[1..]) {
                        for k in 0..sides {
                            let v = [point(k + 1, a.0, a.1), point(k, a.0, a.1), point(k, b.0, b.1), point(k + 1, b.0, b.1)];
                            let u = |k: usize| k as f32 / sides as f32 * 1.5;
                            let i = m.solid.pos.len() as u32;
                            m.solid.pos.extend(v.map(|v| -> V3 { std::array::from_fn(|i| v.0[i] + o[i]) }));
                            m.solid.normal.extend(v.map(|v| v.1));
                            let h = |t: f32| -(o[1] + t) / 2.0;
                            m.solid.uv.extend([[u(k + 1), h(a.0)], [u(k), h(a.0)], [u(k), h(b.0)], [u(k + 1), h(b.0)]]);
                            m.solid.tint.extend(v.map(|v| {
                                let mut t = mix(&light, v.0, L::Bark);
                                // Клетка ствола сама света не несёт: берём соседнюю.
                                let s = l.of(r, [x + (v.1[0] * 1.4) as i32, y, z + (v.1[2] * 1.4) as i32]);
                                (t[0], t[1], t[2]) = (shine.unwrap_or(s.0 * 20), s.1 * 20, if foot && v.0[1] < 0.1 { 120 } else { 235 });
                                t
                            }));
                            m.solid.index.extend([0, 1, 2, 0, 2, 3].map(|j| j + i));
                        }
                    }
                } else if grass && y + 1 < NY && r.get([x, y + 1, z]) == B::Air {
                    // Густо на газонах пятнами, редко в щелях плитки и на гравии.
                    let patch = ((x as f32 * 0.21).sin() + (z as f32 * 0.17 + 1.3).sin() + (x as f32 * 0.09 - z as f32 * 0.13).sin()) / 3.0;
                    let count = match b {
                        B::Grass if r.sod > 0 => (4.2 + patch * 2.6 + rnd.f()) as i32,
                        B::Grass => (2.4 + patch * 2.2 + rnd.f()) as i32,
                        B::Moss | B::Dirt => i32::from(rnd.chance(0.35)),
                        B::Gravel => i32::from(rnd.chance(0.07)),
                        B::Walk => i32::from(rnd.chance(0.018)),
                        _ => 0,
                    };
                    if count <= 0 {
                        continue;
                    }
                    let (sky, lamp) = l.of(r, [x, y + 1, z]);
                    if sky < SKY / 2 {
                        continue;
                    }
                    let count = if r.models && b == B::Grass { count + 4 } else { count };
                    for _ in 0..count {
                        // Трава низкая и ровная, выше поднимаются редкие кусты.
                        let (h, w) = (if r.models && b == B::Grass { let q = rnd.f(); 0.17 + 0.17 * q + 0.10 * patch.max(0.0) + if q > 0.93 { 0.18 } else { 0.0 } } else if b == B::Grass { 0.30 + 0.34 * rnd.f() + 0.16 * patch.max(0.0) } else { 0.2 + 0.2 * rnd.f() }, 0.36 + 0.14 * rnd.f());
                        let (at, turn) = ([rnd.f(), rnd.f()], rnd.f() * tau);
                        let tier = if r.sod == 0 { 0.0 } else { rnd.f() };
                        // Корни уходят в землю.
                        let mid = [o[0] + at[0], o[1] + 0.96 + k.lift(c, at[0], at[1]), o[2] + at[1]];
                        if k.lost(r, c, at[0], at[1]) {
                            continue;
                        }
                        let to = if tier < THICK { &mut m.grass } else { &mut m.thin[usize::from(tier > 0.82)] };
                        for a in [turn, turn + tau / 4.0] {
                            let (sx, sz) = (a.cos() * w, a.sin() * w);
                            // Верх пучка чуть завален.
                            let (lx, lz) = ((rnd.f() - 0.5) * 0.2, (rnd.f() - 0.5) * 0.2);
                            // Случайные числа уже взяты: редкие пучки стоят на тех же местах, есть густые или нет.
                            if r.sod == 1 && tier < THICK {
                                continue;
                            }
                            let p = [[mid[0] - sx, mid[1], mid[2] - sz], [mid[0] + sx, mid[1], mid[2] + sz], [mid[0] + sx + lx, mid[1] + h, mid[2] + sz + lz], [mid[0] - sx + lx, mid[1] + h, mid[2] - sz + lz]];
                            let tint = |t: u8| [sky * 20, lamp * 20, t, L::Tuft as u8];
                            leaf(to, p, [0.0, 1.0, 0.0], { let root = if r.models { 175 } else { 120 }; [tint(root), tint(root), tint(255), tint(255)] });
                        }
                    }
                }
            }
        }
    }
}

/// Ветка поверх гладкого облака кроны: край дерева вдали рваный, как у ветвистых рядом. Только «Подробные» модели.
fn tuft(ring: [(V3, V3); 4], tint: [[u8; 4]; 4], pine: bool, h: u32, m: &mut ChunkMesh) {
    let r = |k: u32| (h >> (k * 6) & 63) as f32 / 63.0 - 0.5;
    let sum = |f: fn(&(V3, V3)) -> V3| -> V3 { std::array::from_fn(|i| ring.iter().map(|v| f(v)[i]).sum::<f32>() / 4.0) };
    let (mid, n) = (sum(|v| v.0), crate::kit::unit(sum(|v| v.1)));
    // Лист стоит ребром к облаку и торчит из него наружу.
    let lean = crate::kit::unit([n[0] + r(0) * 0.9, n[1] + 0.25 + r(1) * 0.7, n[2] + r(2) * 0.9]);
    let side = crate::kit::unit(crate::kit::cross(lean, [r(3), 0.35, r(4)]));
    let w = 1.25 + 0.5 * r(1);
    let p = [(-1.0, -0.75), (1.0, -0.75), (1.0, 1.25), (-1.0, 1.25)].map(|(a, b): (f32, f32)| -> V3 { std::array::from_fn(|i| mid[i] + side[i] * a * w + lean[i] * b * w * 0.8) });
    let layer = if pine { L::Twig } else { L::Sprig } as u8;
    let ink = tint.map(|t| [t[0], t[1], (f32::from(t[2]) * (0.92 + 0.2 * r(2))).min(255.0) as u8, layer]);
    let normal = p.map(|q| crate::kit::unit(std::array::from_fn(|i| n[i] + (q[i] - mid[i]) / w * 0.35)));
    const UV: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    m.cut.patch(p, normal, UV, ink);
    let back = [1, 0, 3, 2];
    m.cut.patch(back.map(|i| p[i]), back.map(|i| normal[i]), back.map(|i| UV[i]), back.map(|i| ink[i]));
}

/// Деревья вдали: крона — гладкое облако по сетке вдвое крупнее блоков, ствол — четыре грани на всю высоту.
/// Граней меньше, чем у кубов листвы, а ступенек на краю нет. dusk — кроны темнее: теней там уже нет, а рядом листья затеняют друг друга.
fn grove(r: &Region, l: &Light, level: usize, dusk: bool, m: &mut ChunkMesh) {
    const N: usize = (S / 2) as usize + 3;
    // Сколько листвы в кубике 2×2×2, при котором в нём уже крона.
    const EDGE: f32 = 0.32;
    let y0 = level as i32 * S;
    let o = [r.x, y0, r.z];
    // Клетка сетки k по каждой оси начинается на два блока раньше чанка.
    let base = |g: [usize; 3]| -> Cell { std::array::from_fn(|i| o[i] + (g[i] as i32 - 1) * 2) };
    let at = |g: [usize; 3]| (g[2] * N + g[0]) * N + g[1];
    let (mut fill, mut any) = (vec![0.0f32; N * N * N], false);
    for z in 0..N {
        for x in 0..N {
            for y in 0..N {
                let c = base([x, y, z]);
                let n = (0..8).filter(|k| leafy(r.get([c[0] + (k & 1), c[1] + (k >> 1 & 1), c[2] + (k >> 2 & 1)]))).count();
                fill[at([x, y, z])] = n as f32 / 8.0;
                any |= n > 0;
            }
        }
    }
    let trees = if any && r.models { Tree::all(r, y0) } else { vec![] };
    let near = |g: [usize; 3], k: usize| -> [usize; 3] { [g[0] + (k & 1), g[1] + (k >> 1 & 1), g[2] + (k >> 2 & 1)] };
    // Точка поверхности между восемью кубиками: середина всех переходов из кроны наружу.
    let knob = |g: [usize; 3]| -> (V3, V3) {
        let d: [f32; 8] = std::array::from_fn(|k| fill[at(near(g, k))]);
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        let mut out = [0.0f32; 3];
        for k in 0..8usize {
            for i in 0..3 {
                out[i] += if k >> i & 1 == 0 { d[k] } else { -d[k] };
                let e = k | 1 << i;
                if k >> i & 1 == 0 && (d[k] >= EDGE) != (d[e] >= EDGE) {
                    let t = (EDGE - d[k]) / (d[e] - d[k]);
                    for (j, s) in sum.iter_mut().enumerate() {
                        *s += if j == i { t } else { (k >> j & 1) as f32 };
                    }
                    n += 1.0;
                }
            }
        }
        let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt().max(1e-3);
        let c = base(g);
        // Крона неровная: каждая точка чуть вдавлена или выпукла, свет тоже ложится пятнами.
        let h = hash(c);
        let (push, lean) = ((h & 255) as f32 / 255.0 * 0.9 - 0.35, [h >> 8 & 63, h >> 14 & 63, h >> 18 & 63].map(|v| v as f32 / 63.0 - 0.5));
        let n1: V3 = out.map(|v| v / len);
        let p: V3 = std::array::from_fn(|i| (c[i] - o[i]) as f32 + 1.0 + sum[i] / n.max(1.0) * 2.0 + n1[i] * push);
        // Вдали у дерева та же порода, что вблизи.
        let world = |p: V3, s: f32| -> V3 { std::array::from_fn(|i| p[i] + o[i] as f32 * s) };
        let p = Tree::near(&trees, world(p, 1.0)).map_or(p, |t| world(t.warp(world(p, 1.0)), -1.0));
        (p, std::array::from_fn(|i| n1[i] * 0.8 + lean[i] * 0.8))
    };
    for z in (1..N - 2).filter(|_| any) {
        for x in 1..N - 2 {
            for y in 1..N - 2 {
                for a in 0..3 {
                    let g = [x, y, z];
                    let mut e = g;
                    e[a] += 1;
                    let (p, q) = (fill[at(g)] >= EDGE, fill[at(e)] >= EDGE);
                    if p == q {
                        continue;
                    }
                    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
                    let ring = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(i, j)| {
                        let mut h = g;
                        h[b] -= i;
                        h[c] -= j;
                        knob(h)
                    });
                    let ring = if p { ring } else { [ring[1], ring[0], ring[3], ring[2]] };
                    let inner = base(if p { g } else { e });
                    let pine = (0..8).filter(|k| r.get([inner[0] + (k & 1), inner[1] + (k >> 1 & 1), inner[2] + (k >> 2 & 1)]) == B::Pine).count() > 0;
                    let layer = if pine { L::Pine } else if dusk && hash(inner.map(|v| v >> 2)) & 7 > 0 { L::Hedge } else { L::Leaves };
                    let tint = ring.map(|(p, n)| {
                        // Свет берём снаружи кроны.
                        let c = std::array::from_fn(|i| (p[i] + n[i] * 1.6 + o[i] as f32).floor() as i32);
                        let (sky, lamp) = l.of(r, c);
                        // Низ кроны в тени, как у веток вблизи.
                        let (mid, part) = (150.0, 105.0);
                        [sky * 20, lamp * 20, ((mid + part * n[1].clamp(-1.0, 1.0)) * if dusk { 0.7 } else { 1.0 }) as u8, layer as u8]
                    });
                    let kind = if pine { None } else { Tree::near(&trees, inner.map(|v| v as f32 + 1.0)).map(|t| t.kind) };
                    let tint = kind.map_or(tint, |k| { let sky = tint.iter().map(|t| t[0]).max().unwrap_or(0); tint.map(|t| [sky + k, t[1], t[2], t[3]]) });
                    let dir = a * 2 + usize::from(!p);
                    m.cut.patch(ring.map(|v| v.0), ring.map(|v| v.1), ring.map(|v| spread_uv(v.0, dir, layer.span())), tint);
                    if r.models && !dusk {
                        tuft(ring, tint, pine, hash([inner[0] * 3 + a as i32, inner[1], inner[2]]), m);
                    }
                }
            }
        }
    }
    for z in r.z..r.z + S {
        for x in r.x..r.x + S {
            let mut y = y0;
            while y < (y0 + S).min(NY) {
                if !stem(r, [x, y, z]) {
                    y += 1;
                    continue;
                }
                let foot = y;
                while y < (y0 + S).min(NY) && stem(r, [x, y, z]) {
                    y += 1;
                }
                let tree = Tree::of(r, [x, foot, z]);
                let wide = |y: i32| (0.5 - 0.012 * (y - 9).clamp(0, 14) as f32) * tree.map_or(1.0, |t| t.stem);
                let (a, b) = (wide(foot), wide(y));
                for (d, e) in [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0]), ([-1.0, 0.0], [0.0, -1.0]), ([0.0, -1.0], [1.0, 0.0])] {
                    let v = |d: [f32; 2], w: f32, h: i32| [(x - r.x) as f32 + 0.5 + d[0] * w, (h - y0) as f32, (z - r.z) as f32 + 0.5 + d[1] * w];
                    let p = [v(e, a, foot), v(d, a, foot), v(d, b, y), v(e, b, y)];
                    let n = [(d[0] + e[0]) * 0.707, 0.0, (d[1] + e[1]) * 0.707];
                    let out = |h: i32| {
                        let s = l.of(r, [x + d[0] as i32 + e[0] as i32, h, z + d[1] as i32 + e[1] as i32]);
                        [s.0 * 20, s.1 * 20, 235, L::Bark as u8]
                    };
                    let (mut low, mut high) = (out(foot), out(y - 1));
                    if let Some(t) = tree {
                        low[0] = low[0].max(high[0]) + t.kind;
                        high[0] = low[0];
                    }
                    let u = |h: i32| -(h - y0) as f32 / 2.0;
                    m.solid.quad(p, n, [[0.35, u(foot)], [0.0, u(foot)], [0.0, u(y)], [0.35, u(y)]], [low, low, high, high]);
                }
            }
        }
    }
}

/// Отделка и мебель из гладких кусков. Свет берётся в клетке под каждой вершиной: шторы и карнизы длиннее одной клетки.
fn finish(r: &Region, l: &Light, rooms: &Rooms, level: usize, detail: Detail, trim: Trim, m: &mut ChunkMesh) {
    let o = [r.x, level as i32 * S, r.z];
    // Свет уже посчитанных узлов: место в списке + 1. Две клетки запаса — на стены за краем чанка.
    const N: i32 = S + 5;
    let (mut slot, mut lit) = (vec![0u32; (N * N * N) as usize], Vec::<V3>::new());
    let mut light = |at: Cell| {
        let p: Cell = std::array::from_fn(|k| at[k] - o[k] + 2);
        if !p.iter().all(|v| (0..N).contains(v)) {
            return knot(r, l, at);
        }
        let s = &mut slot[((p[1] * N + p[2]) * N + p[0]) as usize];
        if *s == 0 {
            lit.push(knot(r, l, at));
            *s = lit.len() as u32;
        }
        lit[*s as usize - 1]
    };
    // Соседние вершины почти всегда в одной клетке: свет её углов держим под рукой.
    let (mut last, mut cube) = ([i32::MIN; 3], [[0.0; 3]; 8]);
    rooms.build(r, level as i32, trim, |c| worth(r, l, c, detail), |c, quads: Vec<Quad>| {
        m.solid.room(quads.len());
        for q in &quads {
            let tint = std::array::from_fn(|i| {
                let near: V3 = std::array::from_fn(|k| q.at[i][k] + q.normal[i][k] * 0.02);
                // floor() здесь — вызов функции, а вершин сотни тысяч.
                let cell = near.map(|v| v as i32 - i32::from(v < v as i32 as f32));
                let at = add(c, cell);
                if at != last {
                    cube = std::array::from_fn(|k| light([at[0] + (k & 1) as i32, at[1] + (k >> 1 & 1) as i32, at[2] + (k >> 2 & 1) as i32]));
                    last = at;
                }
                let mut t = mix(&cube, std::array::from_fn(|k| near[k] - cell[k] as f32), q.layer);
                (0..3).for_each(|k| t[k] = (t[k] as f32 * q.gain).min(255.0) as u8);
                t
            });
            m.solid.patch(q.at.map(|p| std::array::from_fn(|k| p[k] + (c[k] - o[k]) as f32)), q.normal, q.uv, tint);
        }
    });
}

/// Сторона большой плитки дальнего города, столбов.
pub const VAST: i32 = 2;

/// Плитка дальнего города: `VAST`×`VAST` столбов одной сеткой на вид — сплошное, дырявое, вода. Места вершин — от угла первого столба.
pub fn vast(list: impl Iterator<Item = Region>, rich: bool) -> [Buf; 3] {
    let mut out: [Buf; 3] = Default::default();
    let mut from = None;
    for r in list {
        let (x, z) = *from.get_or_insert((r.x, r.z));
        for (level, m) in build(&r, Detail::Vast, Trim::None, rich).into_iter().enumerate() {
            let by = [(r.x - x) as f32, (level as i32 * S) as f32, (r.z - z) as f32];
            for (to, b) in [(0, m.solid), (0, m.clear), (1, m.cut), (2, m.water)] {
                out[to].join(b, by);
            }
        }
    }
    out
}

/// Все сетки столба чанков снизу вверх. rich — с мелкой отделкой домов.
pub fn build(r: &Region, detail: Detail, trim: Trim, rich: bool) -> [ChunkMesh; LEVELS] {
    let mut all = exact(r, detail, trim, rich);
    for m in &mut all {
        m.solid.apart();
        m.solid.swell();
    }
    all
}
/// То же, но каждая грань ровно на своём месте.
pub(crate) fn exact(r: &Region, detail: Detail, trim: Trim, rich: bool) -> [ChunkMesh; LEVELS] {
    let (fine, lite) = (detail.fine(), !rich);
    let k = Shell::new(r, rich && fine);
    let lite = lite || detail == Detail::Vast;
    let shut = if lite && !fine { windows(r) } else { vec![] };
    let mut l = Light::shut(r, &shut);
    l.lend(r, &k);
    let rooms = Rooms::new(r);
    std::array::from_fn(|level| {
        let mut m = ChunkMesh::default();
        faces(r, &l, &k, &rooms, level, detail, &shut, |f| emit(&mut m, f));
        slime(r, &l, level, detail, &mut m);
        shapes(r, &l, &k, &rooms, level, detail, lite, &shut, &mut m);
        let lod = if !fine { Lod::Far } else if r.models && matches!(trim, Trim::Full(_)) { Lod::Rich } else if rich { Lod::Full } else { Lod::Plain };
        // В плитках дали прозрачного нет вовсе, а окно машины там в две точки экрана.
        autos(r, &l, level, (lod, r.models && detail != Detail::Vast), &mut m);
        relief::build(r, &l, &k, level, detail, rich, &mut m);
        shore::build(r, &l, level, detail, lite, &mut m);
        if detail > Detail::Far {
            plants(r, &l, &k, level, detail == Detail::Lush || r.sod > 0, lite, &mut m);
        } else {
            grove(r, &l, level, detail == Detail::Vast, &mut m);
        }
        if detail != Detail::Vast {
            finish(r, &l, &rooms, level, detail, trim, &mut m);
        }
        m
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Редкая трава не двигается, когда рядом появляется густая, и вся ниже, чем её опускают под землю.
    #[test]
    fn thin_grass_stays() {
        let lawn = |sod| Region { sod, ..region(|c| if c[1] < 8 { B::Dirt } else if c[1] == 8 { B::Grass } else { B::Air }) };
        let [far, near] = [1, 2].map(|sod| build(&lawn(sod), Detail::Trees, Trim::None, true).map(|m| (m.grass, m.thin)));
        assert!(far[0].0.is_empty() && !near[0].0.is_empty());
        for k in 0..2 {
            assert!(!near[0].1[k].is_empty());
            assert_eq!(far[0].1[k].pos, near[0].1[k].pos);
        }
        assert!(near[0].1.iter().chain([&near[0].0]).flat_map(|b| &b.pos).all(|p| p[1] < 9.0 + crate::chunks::TALL - 0.06));
    }

    /// Крона вплотную к стене с окном не выходит в комнату за ней, а с другой стороны ветки есть.
    #[test]
    fn branches_stay_outside() {
        for wall in [B::Brick, B::Glass, B::Log] {
            let tree = |c: Cell| match c {
                [8, 9..=12, 8] => B::Log,
                [5..=11, 13..=17, 5..=11] => B::Leaves,
                [12, 9..=20, _] => wall,
                [_, ..=8, _] => B::Dirt,
                _ => B::Air,
            };
            for models in [false, true] {
                let m = build(&Region { models, ..region(tree) }, Detail::Fine, Trim::None, true);
                let far = |level: usize| m[level].cut.pos.iter().map(|p| p[0]).fold(0.0, f32::max);
                let most = (0..m.len()).map(far).fold(0.0, f32::max);
                assert!(m.iter().map(|m| m.cut.pos.len()).sum::<usize>() > 200);
                assert!(most <= 12.01, "{wall:?}, модели {models}: ветка дошла до {most}");
            }
        }
    }

    /// Столб 0,0 с запасом: блоки задаёт f по координатам мира.
    pub(crate) fn region(f: impl Fn(Cell) -> B) -> Region {
        let mut b = vec![];
        for z in -PAD..S + PAD {
            for x in -PAD..S + PAD {
                b.extend((0..NY).map(|y| f([x, y, z])));
            }
        }
        Region { x: 0, z: 0, b, cars: vec![], trunks: vec![], homes: vec![], dens: vec![], marks: vec![], sod: 0, models: false, coarse: false }
    }
    fn list(r: &Region, level: usize) -> Vec<Face> {
        let l = Light::new(r);
        let mut v = vec![];
        faces(r, &l, &Shell::empty(r), &Rooms::new(r), level, Detail::Fine, &[], |f| v.push(f));
        v
    }
    /// Единичные грани: сторона, клетка в осях грани, слой.
    fn cells(v: &[Face]) -> Vec<(usize, i32, i32, i32, u8)> {
        v.iter().flat_map(|f| (0..f.h).flat_map(move |b| (0..f.w).map(move |a| (f.dir, f.depth, f.u + a, f.v + b, f.key.layer)))).collect()
    }
    /// Наивная сборка: каждая видимая грань отдельно.
    fn naive(r: &Region, level: usize) -> BTreeSet<(usize, i32, i32, i32, u8)> {
        let mut out = BTreeSet::new();
        let rooms = Rooms::new(r);
        let y0 = level as i32 * S;
        for z in 0..S {
            for x in 0..S {
                for y in y0..(y0 + S).min(NY) {
                    let b = r.get([x, y, z]);
                    if !full(b) {
                        continue;
                    }
                    for (dir, d) in DIRS.iter().enumerate() {
                        let f = [x + d[0], y + d[1], z + d[2]];
                        if f[1] < 0 || !visible(b, r.get(f)) {
                            continue;
                        }
                        let p = [x, y - y0, z];
                        let (na, ua, va) = axes(dir);
                        out.insert((dir, p[na], p[ua], p[va], rooms.coat(r, b, dir, [x, y, z]).unwrap_or_else(|| face(b, dir, [x, y, z], &|c| r.get(c)).into()).layer as u8 + 1));
                    }
                }
            }
        }
        out
    }

    /// Отметка меняет ящик и вблизи, и в простом наборе, а у верхней половины высокой мебели она от нижней.
    #[test]
    fn marks_open_boxes() {
        for b in [B::Fridge, B::Cabinet, B::Wardrobe, B::MedBox, B::Shelf, B::Crate, B::Locker] {
            let tall = matches!(b, B::Fridge | B::Wardrobe | B::Shelf);
            let mut r = region(|c| if c[1] <= 8 || c[2] == 4 { B::Brick } else if c == [5, 9, 5] || tall && c == [5, 10, 5] { b } else { B::Air });
            assert_eq!(r.mark([5, 9, 5]), Mark::Shut);
            for trim in [Trim::None, Trim::Full(2)] {
                r.marks.clear();
                let draw = |r: &Region| build(r, Detail::Fine, trim, false)[0].solid.pos.clone();
                let (shut, layers) = (draw(&r), build(&r, Detail::Fine, trim, false)[0].solid.tint.clone());
                r.marks = vec![([5, 9, 5], Mark::Bare)];
                assert_eq!(r.mark([5, 10, 5]), if tall { Mark::Bare } else { Mark::Shut });
                assert!(draw(&r) != shut || build(&r, Detail::Fine, trim, false)[0].solid.tint != layers, "{b:?} {trim:?}");
            }
        }
    }

    /// Сколько граней в городе вокруг игрока и сколько из них мебель с отделкой. Печатает таблицу: `cargo test ... quads_around -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn quads_around() {
        let city = City::shared(3, citygen::Size::default());
        let tastes = Tastes::of(3, city.size);
        println!("место | набор | столбов | граней | мебель и отделка | из них вблизи | мс на столб");
        for (name, x, z) in [("центр", 648, 498), ("жилой", 398, 734), ("окраина", 226, 600)] {
            for (set, fine, rich, models) in [("низкое", 2, false, false), ("высокое", 9, true, false), ("ультра", 16, true, true)] {
                let (mut n, mut all, mut own, mut close, t) = (0, 0, 0, 0, std::time::Instant::now());
                for k in (0..81).map(|i| (i % 9 - 4, i / 9 - 4)).filter(|k| k.0 * k.0 + k.1 * k.1 <= fine) {
                    let (kx, kz) = (x / S + k.0, z / S + k.1);
                    let side = |v: i32, k: i32| (k * S - v).max(v - (k + 1) * S).max(0) as f32;
                    let gap = side(x, kx).hypot(side(z, kz));
                    let near = gap < 12.0;
                    let mut r = Region::plot(kx * S, kz * S).graded(&city).owned(&tastes).with(&city.cars).fill(&city.w);
                    r.models = models;
                    let trim = if rich && near { Trim::Full(2) } else if near { Trim::Big(Some(2)) } else if rich && gap < 36.0 { Trim::Big(None) } else { Trim::Plain };
                    all += build(&r, Detail::Fine, trim, rich).iter().map(|m| m.solid.quads() + m.cut.quads() + m.clear.quads()).sum::<usize>();
                    let (l, rooms) = (Light::new(&r), Rooms::new(&r));
                    let mut m = ChunkMesh::default();
                    (0..LEVELS).for_each(|level| finish(&r, &l, &rooms, level, Detail::Fine, trim, &mut m));
                    own += m.solid.quads();
                    close += if near { m.solid.quads() } else { 0 };
                    n += 1;
                }
                println!("{name} | {set} | {n} | {all} | {own} | {close} | {:.1}", t.elapsed().as_secs_f32() * 1000.0 / n as f32);
            }
        }
    }

    /// На какие вещи уходят грани издали: `cargo test ... dear_things -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dear_things() {
        let city = City::shared(3, citygen::Size::default());
        let tastes = Tastes::of(3, city.size);
        let mut all = std::collections::BTreeMap::<String, (usize, usize, usize)>::new();
        for k in (0..9).map(|i| (648 / S + i % 3 - 1, 498 / S + i / 3 - 1)) {
            let r = Region::plot(k.0 * S, k.1 * S).graded(&city).owned(&tastes).with(&city.cars).fill(&city.w);
            let rooms = Rooms::new(&r);
            for (far, trim) in [(true, Trim::Plain), (false, Trim::Full(2))] {
                for level in 0..LEVELS {
                    rooms.build(&r, level as i32, trim, |_| true, |c, q| {
                        let b = r.get(c);
                        let e = all.entry(if home::redone(b) { format!("{b:?}") } else { "отделка".into() }).or_default();
                        if far { e.0 += 1; e.1 += q.len() } else { e.2 += q.len() }
                    });
                }
            }
        }
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1.1));
        all.iter().take(24).for_each(|(b, (n, far, near))| println!("{b}: {n} штук, вдали {far} ({} на штуку), вблизи {near}", far / n));
    }

    /// Где две разные грани лежат в одной плоскости и смотрят в одну сторону: на ходу они мерцают. Отдаёт краски, место и площадь.
    fn clashes(r: &Region, detail: Detail, trim: Trim, rich: bool) -> Vec<(u8, u8, V3, f32)> {
        type P = [f64; 3];
        let (dot, cross) = (|a: P, b: P| a[0] * b[0] + a[1] * b[1] + a[2] * b[2], |a: P, b: P| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]);
        let sub = |a: P, b: P| -> P { std::array::from_fn(|i| a[i] - b[i]) };
        struct Flat { p: Vec<P>, n: P, d: f64, layer: u8, tint: [u8; 4], uv: [f32; 2] }
        let mut near: HashMap<([i32; 3], Cell), Vec<usize>> = HashMap::new();
        let mut all: Vec<Flat> = vec![];
        let mut built = exact(r, detail, trim, rich);
        built.iter_mut().for_each(|m| m.solid.apart());
        for (level, m) in built.iter().enumerate() {
            for (i, q) in m.solid.pos.chunks(4).enumerate() {
                let mut p: Vec<P> = q.iter().map(|p| [p[0] as f64, p[1] as f64 + (level as i32 * S) as f64, p[2] as f64]).collect();
                let n = cross(sub(p[2], p[0]), sub(p[3], p[1]));
                let len = dot(n, n).sqrt();
                if len < 1e-6 {
                    continue;
                }
                // Обход вершин у разных сеток разный, лицо знает нормаль.
                let face = m.solid.normal[i * 4].map(f64::from);
                let n = n.map(|v| v / len * if dot(n, face) < 0.0 { -1.0 } else { 1.0 });
                let d = dot(n, p[0]);
                if p.iter().any(|q| (dot(n, *q) - d).abs() > 2e-4) {
                    continue;
                }
                p.dedup_by(|a, b| dot(sub(*a, *b), sub(*a, *b)) < 1e-10);
                let (lo, hi) = p.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(a, b), p| (std::array::from_fn(|i| a[i].min(p[i])), std::array::from_fn(|i| b[i].max(p[i]))));
                let key = n.map(|v| (v * 200.0).round() as i32);
                let span = |a: usize| (lo[a] - 1e-3).floor() as i32..=(hi[a] + 1e-3).floor() as i32;
                for c in span(0).flat_map(|x| span(1).flat_map(move |y| span(2).map(move |z| [x, y, z]))) {
                    near.entry((key, c)).or_default().push(all.len());
                }
                all.push(Flat { p, n, d, layer: m.solid.tint[i * 4][3], tint: m.solid.tint[i * 4], uv: m.solid.uv[i * 4] });
            }
        }
        let mut seen = BTreeSet::new();
        let mut out = vec![];
        for list in near.values() {
            for (k, &i) in list.iter().enumerate() {
                for &j in &list[k + 1..] {
                    let (a, b) = (&all[i], &all[j]);
                    // Одинаковая краска с одинаковым рисунком не спорит сама с собой.
                    let same = a.layer == b.layer && (a.uv == b.uv || a.layer == L::Swatch as u8 && a.uv.iter().zip(&b.uv).all(|(p, q)| (p - q).abs() < 0.1)) && a.tint[..3].iter().zip(&b.tint[..3]).all(|(p, q)| p.abs_diff(*q) < 25);
                    if same || (a.d - b.d).abs() > 3e-4 || !seen.insert((i.min(j), i.max(j))) {
                        continue;
                    }
                    // Общая часть двух выпуклых граней.
                    let mut p = a.p.clone();
                    let turn = { let k = b.p.len(); let c = cross(sub(b.p[1], b.p[0]), sub(b.p[k - 1], b.p[0])); if dot(c, b.n) < 0.0 { -1.0 } else { 1.0 } };
                    for e in 0..b.p.len() {
                        let (s, t) = (b.p[e], b.p[(e + 1) % b.p.len()]);
                        let inner = cross(b.n, sub(t, s)).map(|v| v * turn);
                        let side = |q: P| dot(inner, sub(q, s));
                        let was = std::mem::take(&mut p);
                        for (i, q) in was.iter().enumerate() {
                            let n = was[(i + 1) % was.len()];
                            let (x, y) = (side(*q), side(n));
                            if x >= 0.0 { p.push(*q); }
                            if x * y < 0.0 { p.push(std::array::from_fn(|k| q[k] + (n[k] - q[k]) * x / (x - y))); }
                        }
                    }
                    let size = (2..p.len()).map(|i| { let c = cross(sub(p[i - 1], p[0]), sub(p[i], p[0])); dot(c, c).sqrt() / 2.0 }).sum::<f64>();
                    if size > 2e-4 {
                        let mid: P = std::array::from_fn(|k| p.iter().map(|p| p[k]).sum::<f64>() / p.len() as f64);
                        out.push((a.layer.min(b.layer), a.layer.max(b.layer), [mid[0] as f32 + r.x as f32, mid[1] as f32, mid[2] as f32 + r.z as f32], size as f32));
                    }
                }
            }
        }
        out
    }
    /// Двух разных красок в одной плоскости в городе почти нет: на ходу они бы рябили.
    #[test]
    fn paints_do_not_fight() {
        let city = City::shared(5, citygen::Size::default());
        let tastes = Tastes::of(5, city.size);
        let size = std::thread::scope(|s| {
            let each: Vec<_> = [(9, 7), (19, 7), (21, 15), (25, 9)].map(|(kx, kz)| {
                let (city, tastes) = (&city, &tastes);
                s.spawn(move || {
                    let r = Region::plot(kx * S, kz * S).graded(city).owned(tastes).with(&city.cars).fill(&city.w);
                    clashes(&r, Detail::Fine, Trim::Full(2), true).iter().filter(|c| c.0 != c.1).map(|c| c.3).sum::<f32>()
                })
            }).into();
            each.into_iter().map(|t| t.join().unwrap()).sum::<f32>()
        });
        assert!(size < 0.1, "спорят {size} м²");
    }
    /// Что мерцает в городе, по парам красок: `cargo test ... what_flickers -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn what_flickers() {
        let city = City::shared(5, citygen::Size::default());
        let tastes = Tastes::of(5, city.size);
        let next = std::sync::atomic::AtomicI32::new(0);
        let all = std::sync::Mutex::new(std::collections::BTreeMap::<(bool, String), (usize, f32, Vec<V3>)>::new());
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= 90 { break; }
                    let (kx, kz) = (7 + k % 10 * 2, 7 + k / 10 * 2);
                    let mut r = Region::plot(kx * S, kz * S).graded(&city).owned(&tastes).with(&city.cars).fill(&city.w);
                    r.models = true;
                    for (far, trim) in [(false, Trim::Full(2)), (true, Trim::Big(None))] {
                        for (a, b, at, size) in clashes(&r, Detail::Fine, trim, true) {
                            let mut all = all.lock().unwrap();
                            let e = all.entry((far, format!("{:?} и {:?}", ALL[a as usize], ALL[b as usize]))).or_default();
                            (e.0, e.1) = (e.0 + 1, e.1 + size);
                            if e.2.len() < 3 { e.2.push(at); }
                        }
                    }
                });
            }
        });
        let mut all: Vec<_> = all.into_inner().unwrap().into_iter().collect();
        all.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        for ((far, what), (n, size, at)) in all.iter().take(60) {
            println!("{} {what}: {n} мест, {size:.2} м², {at:?}", if *far { "издали" } else { "вблизи" });
        }
    }

    #[test]
    fn lone_cube_has_six_faces() {
        let r = region(|c| if c == [5, 40, 5] { B::Brick } else { B::Air });
        assert_eq!(list(&r, 1).len(), 6);
        assert_eq!(list(&r, 0).len(), 0);
    }

    /// Ровная земля без препятствий — один прямоугольник на чанк, и по краям чанка граней нет.
    #[test]
    fn flat_ground_is_one_quad() {
        let r = region(|c| if c[1] <= 8 { B::Asphalt } else { B::Air });
        let v = list(&r, 0);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].dir, v[0].w, v[0].h), (2, S, S));
    }

    #[test]
    fn two_blocks_merge_when_same() {
        let bar = |b: B| region(move |c| if c == [5, 40, 5] { B::Brick } else if c == [6, 40, 5] { b } else { B::Air });
        // Низ не считаем: под брусом свет меняется от края к краю, и там грани остаются раздельными.
        let sides = |r: &Region| list(r, 1).iter().filter(|f| f.dir != 3).count();
        assert_eq!(sides(&bar(B::Brick)), 5);
        // Разный материал не сливается, общая грань скрыта.
        assert_eq!(sides(&bar(B::Concrete)), 8);
    }

    /// Блок соседнего чанка закрывает грань на шве, воздух — открывает.
    #[test]
    fn seam_follows_neighbour() {
        let seam = |r: &Region| list(r, 1).iter().filter(|f| f.dir == 0 && f.depth == S - 1).count();
        assert_eq!(seam(&region(|c| if c[1] == 40 && c[0] < S { B::Brick } else { B::Air })), 1);
        assert_eq!(seam(&region(|c| if c[1] == 40 { B::Brick } else { B::Air })), 0);
        // Шов по высоте: пол верхнего чанка на крыше нижнего.
        let tower = region(|c| if c[0] == 3 && c[2] == 3 && (30..34).contains(&c[1]) { B::Brick } else { B::Air });
        assert!(list(&tower, 0).iter().all(|f| f.dir != 2) && list(&tower, 1).iter().all(|f| f.dir != 3));
    }

    /// Жадная сборка кладёт ровно те же грани, что наивная, без нахлёста и дыр, но прямоугольниками.
    #[test]
    fn greedy_covers_naive() {
        let mut rng = Rng::new(7);
        let kinds = [B::Brick, B::Floor, B::Water, B::Leaves, B::Grass, B::Glass, B::Table];
        let noise: Vec<B> = (0..W * W * NY).map(|_| if rng.chance(0.35) { rng.pick(&kinds) } else { B::Air }).collect();
        let house = |c: Cell| {
            let edge = c[0].rem_euclid(9) == 0 || c[2].rem_euclid(9) == 0;
            if c[1] <= 8 || c[1] % 4 == 0 && c[1] < 40 { B::Floor } else if c[1] < 40 && edge && c[1] % 4 != 2 { B::Brick } else { B::Air }
        };
        for r in [Region { x: 0, z: 0, b: noise, cars: vec![], trunks: vec![], homes: vec![], dens: vec![], marks: vec![], sod: 0, models: false, coarse: false }, region(house)] {
            for level in 0..LEVELS {
                let v = list(&r, level);
                let c = cells(&v);
                let set: BTreeSet<_> = c.iter().copied().collect();
                assert_eq!(set.len(), c.len(), "грани перекрываются");
                assert_eq!(set, naive(&r, level));
                assert!(v.len() <= c.len());
            }
        }
        assert!(list(&region(house), 0).len() * 2 < naive(&region(house), 0).len());
    }

    /// Обход вершин против часовой стрелки: иначе грань отсекается.
    #[test]
    fn winding_looks_out() {
        let r = region(|c| if c == [5, 40, 5] { B::Brick } else if c == [9, 40, 9] { B::Table } else if c == [12, 40, 9] { B::Fence } else { B::Air });
        let m = &build(&r, Detail::Fine, Trim::Full(10), true)[1];
        for b in [&m.solid, &m.cut] {
            assert!(b.quads() > 0);
            for t in b.index.chunks(3) {
                let [p, q, s] = [b.pos[t[0] as usize], b.pos[t[1] as usize], b.pos[t[2] as usize]];
                let e = |a: V3, b: V3| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let (a, c) = (e(p, q), e(p, s));
                let x = [a[1] * c[2] - a[2] * c[1], a[2] * c[0] - a[0] * c[2], a[0] * c[1] - a[1] * c[0]];
                let n = b.normal[t[0] as usize];
                assert!(x[0] * n[0] + x[1] * n[1] + x[2] * n[2] > 0.0);
            }
        }
    }

    /// Свет неба заходит в окно и гаснет вглубь комнаты; закрытая комната тёмная.
    #[test]
    fn light_enters_window() {
        let room = |window: bool| {
            region(move |c| {
                let inside = (4..14).contains(&c[0]) && (4..14).contains(&c[2]) && (41..44).contains(&c[1]);
                let shell = (3..15).contains(&c[0]) && (3..15).contains(&c[2]) && (40..45).contains(&c[1]);
                if window && c == [3, 42, 8] { B::Glass } else if shell && !inside { B::Brick } else { B::Air }
            })
        };
        let r = room(true);
        let l = Light::new(&r);
        assert_eq!(l.of(&r, [2, 42, 8]).0, SKY);
        assert!(l.of(&r, [4, 42, 8]).0 > l.of(&r, [10, 42, 8]).0);
        assert!(l.of(&r, [10, 42, 8]).0 > 0);
        let r = room(false);
        assert_eq!(Light::new(&r).of(&r, [8, 42, 8]).0, 0);
    }

    /// Простой набор: вдали окно сплошное и комнаты за ним нет, ближе вся мебель на месте, и в глубине тоже.
    #[test]
    fn lite_hides_what_is_behind_windows() {
        // Комната 3..13 на 3..25 с окном в торце, у окна и в глубине по столу.
        let r = region(|c| {
            let inside = (4..12).contains(&c[0]) && (4..24).contains(&c[2]) && (41..44).contains(&c[1]);
            let shell = (3..13).contains(&c[0]) && (3..25).contains(&c[2]) && (40..45).contains(&c[1]);
            if [[6, 42, 3], [7, 42, 3]].contains(&c) { B::Glass } else if [[7, 41, 6], [7, 41, 22]].contains(&c) { B::Table } else if shell && !inside { B::Brick } else { B::Air }
        });
        let count = |detail: Detail, rich: bool| {
            let m = &build(&r, detail, Trim::None, rich)[1];
            let of = |b: &Buf, l: L| b.tint.chunks(4).filter(|t| t[0][3] == l as u8).count();
            (of(&m.clear, L::Glass), of(&m.solid, L::Glass), m.solid.pos.iter().filter(|p| (9.05..9.9).contains(&p[1]) && (6.05..7.95).contains(&p[0])).count())
        };
        // Два стекла рядом сливаются в одну грань, и она смотрит только наружу.
        assert_eq!(count(Detail::Far, false), (0, 1, 0));
        let (near, _, all) = count(Detail::Fine, false);
        assert!(near == 4 && all > 0, "{near} {all}");
        assert_eq!(count(Detail::Fine, true).2, all);
    }

    /// Отделка одного места одинакова, из какого бы столба её ни строили: на стыке ничего не двоится и не пропадает.
    /// Два столба сдвинуты на полстолба, сравниваются детали, лежащие в общей части.
    #[test]
    fn trim_meets_at_seams() {
        let sub = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let len = |a: V3| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        // Часть многоугольника по одну сторону плоскости «ось a = v». Грань в самой плоскости достаётся правой клетке.
        let cut = |p: &[V3], a: usize, v: f32, side: f32| -> Vec<V3> {
            if p.iter().all(|q| (q[a] - v).abs() < 1e-3) {
                return if side > 0.0 { p.to_vec() } else { vec![] };
            }
            let mut out = vec![];
            for (i, q) in p.iter().enumerate() {
                let n = p[(i + 1) % p.len()];
                let (d, e) = ((q[a] - v) * side, (n[a] - v) * side);
                if d >= 0.0 {
                    out.push(*q);
                }
                if d * e < 0.0 {
                    out.push(std::array::from_fn(|k| q[k] + (n[k] - q[k]) * d / (d - e)));
                }
            }
            out
        };
        let w = citygen::City::new(5).w;
        let half = S / 2;
        let parts = |x: i32, z: i32, inner: [i32; 2]| {
            let r = Region::cut(&w, x, z);
            let (k, mut l, rooms) = (Shell::new(&r, true), Light::new(&r), Rooms::new(&r));
            l.lend(&r, &k);
            // Площадь деталей по клеткам, слоям и наклону. У края общей части отступ: широкое окно целиком рисует столб, где оно началось. Полосы сливаются в пределах чанка, поэтому сами грани не сравнить.
            let mut set = std::collections::BTreeMap::<(bool, u8, [i32; 3], Cell), f32>::new();
            for level in 0..LEVELS {
                for home in [false, true] {
                    let mut m = ChunkMesh::default();
                    if home { finish(&r, &l, &rooms, level, Detail::Fine, Trim::Full(2), &mut m) } else { relief::build(&r, &l, &k, level, Detail::Fine, true, &mut m) }
                    let b = &m.solid;
                    for (i, q) in b.pos.chunks(4).enumerate() {
                        let q: Vec<V3> = q.iter().map(|p| [p[0] + x as f32, p[1] + (level as i32 * S) as f32, p[2] + z as f32]).collect();
                        let n = b.normal[i * 4].map(|v| (v * 8.0).round() as i32);
                        let span = |a: usize| {
                            let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |s, p| (s.0.min(p[a]), s.1.max(p[a])));
                            ((lo - 1e-3).floor() as i32).max(inner[a / 2] + 4)..((hi + 1e-3).ceil() as i32).min(inner[a / 2] + half - 4)
                        };
                        for cx in span(0) {
                            for cz in span(2) {
                                let piece = [(0, cx), (2, cz)].iter().fold(q.clone(), |p, &(a, v)| cut(&cut(&p, a, v as f32, 1.0), a, (v + 1) as f32, -1.0));
                                let size: f32 = (2..piece.len()).map(|i| len(cross(sub(piece[i - 1], piece[0]), sub(piece[i], piece[0]))) / 2.0).sum();
                                if size > 0.0 {
                                    let y = piece.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                                    *set.entry((home, b.tint[i * 4][3], n, [cx, (y * 4.0 + 0.1).floor() as i32, cz])).or_default() += size;
                                }
                            }
                        }
                    }
                }
            }
            set
        };
        let mut seen = 0;
        for (x, z) in [(256, 480), (352, 256), (416, 512), (480, 672), (608, 512), (640, 256), (704, 576), (736, 288)] {
            let inner = [x + half, z + half];
            let (a, b) = (parts(x, z, inner), parts(x + half, z + half, inner));
            seen += a.len();
            let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
            let odd: Vec<_> = keys.iter().map(|k| (*k, a.get(*k).unwrap_or(&0.0), b.get(*k).unwrap_or(&0.0))).filter(|(_, p, q)| (*p - *q).abs() > 0.01).collect();
            for (k, p, q) in odd.iter().take(8) {
                println!("{k:?} {p:.3} {q:.3}");
            }
            assert!(odd.is_empty(), "столб {x},{z}: разных мест {} из {}", odd.len(), a.len());
        }
        assert!(seen > 2_000, "мест всего {seen}");
    }

    /// Сломали стену — шторы, батарея, плинтус и всё, что на ней висело, пропали вместе с ней.
    #[test]
    fn trim_goes_with_its_wall() {
        let room = |broken: bool| {
            region(move |[x, y, z]| {
                let inside = (4..10).contains(&x) && (4..10).contains(&z);
                let shell = (3..11).contains(&x) && (3..11).contains(&z);
                if !shell || !(40..=44).contains(&y) {
                    B::Air
                } else if y == 40 || y == 44 {
                    B::Floor
                } else if inside || broken && x == 3 {
                    B::Air
                } else if x == 3 && (6..8).contains(&z) && y > 41 {
                    B::Glass
                } else {
                    B::Brick
                }
            })
        };
        // Детали у стены x = 3 выше пола, без углов комнаты.
        let near_wall = |broken: bool| {
            let r = room(broken);
            let mut m = ChunkMesh::default();
            finish(&r, &Light::new(&r), &Rooms::new(&r), 1, Detail::Fine, Trim::Full(crate::decor::tier(41)), &mut m);
            assert!(m.solid.quads() > 0);
            m.solid.pos.chunks(4).filter(|q| q.iter().all(|p| p[0] < 4.35 && p[1] + S as f32 > 41.01 && (4.5..9.5).contains(&p[2]))).count()
        };
        assert!(near_wall(false) > 20);
        assert_eq!(near_wall(true), 0);
    }

    /// Казарма с двумя рядами коек — не больничная палата: у неё своя мебель, ни занавесок, ни таблицы окулиста.
    #[test]
    fn barracks_are_not_a_ward() {
        let kind = |beds: i32| {
            let r = region(move |[x, y, z]| {
                let inside = (1..11).contains(&x) && (1..9).contains(&z);
                if !(0..12).contains(&x) || !(0..10).contains(&z) || !(40..=44).contains(&y) {
                    B::Air
                } else if y == 40 || y == 44 {
                    B::Tile
                } else if !inside {
                    B::Brick
                } else if y == 41 && x % 2 == 1 && matches!(z, 1 | 2 | 7 | 8) && x / 2 + if z > 4 { 5 } else { 0 } < beds {
                    B::Bed
                } else {
                    B::Air
                }
            });
            Rooms::new(&r).style(&r, [5, 41, 5]).map(|s| s.kind)
        };
        assert_eq!(kind(4), Some(crate::decor::Use::Ward));
        assert_eq!(kind(8), Some(crate::decor::Use::Barrack));
    }

    /// Замер дальнего города: сколько в нём граней, из чего они и долго ли строить. cargo test --release -p night-siege vast_times -- --ignored --nocapture
    #[test]
    #[ignore]
    fn vast_times() {
        let c = citygen::City::new(5);
        let tastes = Tastes::new(&c);
        for (detail, coarse) in [(Detail::Far, false), (Detail::Vast, false), (Detail::Vast, true)] {
            let (t, mut parts, mut by, mut most) = (std::time::Instant::now(), [0usize; 4], [0usize; 256], 0);
            for key in 0..(world::NX / S) * (world::NZ / S) {
                let mut r = Region::plot(key % (world::NX / S) * S, key / (world::NX / S) * S).graded(&c).owned(&tastes).with(&c.cars).fill(&c.w);
                r.coarse = coarse;
                let mut sum = 0;
                for m in build(&r, detail, Trim::None, !coarse) {
                    for (k, b) in [&m.solid, &m.cut, &m.clear, &m.water].into_iter().enumerate() {
                        parts[k] += b.quads();
                        sum += b.quads();
                        b.tint.iter().step_by(4).for_each(|t| by[t[3] as usize] += usize::from(k < 3));
                    }
                }
                most = most.max(sum);
            }
            let mut by: Vec<_> = by.iter().enumerate().filter(|b| *b.1 > 0).map(|(k, n)| (*n, ALL[k])).collect();
            by.sort_by_key(|b| std::cmp::Reverse(b.0));
            println!("{detail:?}, попроще {coarse}: {:.1} с одним потоком, граней {parts:?}, в самом полном столбе {most}", t.elapsed().as_secs_f32());
            println!("{:?}", by.iter().take(24).map(|b| (b.0, b.1)).collect::<Vec<_>>());
        }
    }

    /// Замер, не проверка: cargo test --release -p night-siege column_times -- --ignored --nocapture
    #[test]
    #[ignore]
    fn column_times() {
        let w = citygen::City::new(2).w;
        let mut rows = vec![];
        for x in (0..world::NX).step_by(S as usize) {
            for z in (0..world::NZ).step_by(S as usize) {
                let r = Region::cut(&w, x, z);
                // Лучшее из трёх: процессор занят не только нами.
                let (mut ms, mut quads) = (vec![f32::MAX; 9], 0);
                for _ in 0..3 {
                    let mut t = vec![std::time::Instant::now()];
                    let mut lap = || t.push(std::time::Instant::now());
                    let k = Shell::new(&r, true);
                    lap();
                    let mut l = Light::new(&r);
                    l.lend(&r, &k);
                    lap();
                    let rooms = Rooms::new(&r);
                    lap();
                    let mut m: [ChunkMesh; LEVELS] = Default::default();
                    (0..LEVELS).for_each(|v| faces(&r, &l, &k, &rooms, v, Detail::Fine, &[], |f| emit(&mut m[v], f)));
                    lap();
                    (0..LEVELS).for_each(|v| shapes(&r, &l, &k, &rooms, v, Detail::Fine, false, &[], &mut m[v]));
                    lap();
                    (0..LEVELS).for_each(|v| relief::build(&r, &l, &k, v, Detail::Fine, true, &mut m[v]));
                    lap();
                    (0..LEVELS).for_each(|v| plants(&r, &l, &k, v, true, false, &mut m[v]));
                    lap();
                    (0..LEVELS).for_each(|v| finish(&r, &l, &rooms, v, Detail::Fine, Trim::Full(2), &mut m[v]));
                    lap();
                    let mut n = 0;
                    (0..LEVELS).for_each(|v| rooms.build(&r, v as i32, Trim::Full(2), |_| true, |_, q| n += q.len()));
                    assert!(n < usize::MAX);
                    lap();
                    ms.iter_mut().zip(t.windows(2)).for_each(|(m, p)| *m = m.min((p[1] - p[0]).as_secs_f32() * 1000.0));
                    quads = m.iter().map(|m| m.solid.quads() + m.cut.quads() + m.grass.quads()).sum::<usize>();
                }
                rows.push((ms.iter().take(8).sum::<f32>(), ms, (x, z), quads));
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let n = rows.len() as f32;
        println!("всего | рельеф свет комнаты грани фигуры отделка растения мебель, мебель без света");
        println!("среднее {:.1} | {:.1?}", rows.iter().map(|r| r.0).sum::<f32>() / n, (0..9).map(|i| rows.iter().map(|r| r.1[i]).sum::<f32>() / n).collect::<Vec<_>>());
        for r in rows.iter().take(6) {
            println!("{:.1} | {:.1?} {:?} граней {}", r.0, r.1, r.2, r.3);
        }
    }
}
