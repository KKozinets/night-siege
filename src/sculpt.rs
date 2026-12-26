//! Лепка живых форм: тела складываются из эллипсоидов и конусов, сплавленных друг с другом, и покрываются гладкой сеткой.
//! Счёт идёт один раз при запуске, в фоне.
use crate::shapes::{Ink, Solid, Stuff};
use bevy::prelude::*;

#[derive(Clone, Copy)]
enum Lump {
    /// Эллипсоид: середина и полуоси.
    Ball(Vec3, Vec3),
    /// Округлый конус между двумя точками со своими радиусами.
    Rod(Vec3, Vec3, f32, f32),
    /// Скруглённый брусок.
    Slab(Vec3, Vec3, f32),
}
#[derive(Clone, Copy, PartialEq)]
enum Deed {
    Add,
    Cut,
    /// Только красит то, что уже есть.
    Dye,
}
#[derive(Clone, Copy)]
struct Clay {
    lump: Lump,
    turn: Quat,
    deed: Deed,
    /// Насколько мягко сплавляется с остальным.
    soft: f32,
    ink: Ink,
    /// Рваный край: сила шума в метрах.
    rag: f32,
    /// Чей комок: 0 — туловища, дальше по номеру отростка. Отростки сплавлены с туловищем, но не друг с другом.
    limb: u8,
}

/// Комок из многих тел. Порядок важен: вырез и краска действуют на то, что было раньше.
#[derive(Default, Clone)]
pub struct Lumps {
    all: Vec<Clay>,
    /// Складки ткани: глубина в метрах.
    pub fold: f32,
    pub seed: f32,
    /// Во сколько раз мельче сетка вблизи: у кисти пальцы тоньше шага обычной. 0 — как просили.
    pub fine: f32,
    /// Граница красок идёт ровной линией, а не зубцами по клеткам: точки сетки садятся прямо на неё.
    pub crisp: bool,
    /// Заломы ткани у суставов и свисающие складки.
    pub creases: Vec<Crease>,
    /// Куда идут новые комки, см. `Clay::limb`: между пальцами остаётся щель, а в ладонь они переходят плавно.
    pub limb: u8,
    /// Сколько всего отростков.
    limbs: u8,
    /// Насколько плавно отростки переходят в туловище, метры.
    pub web: f32,
}

/// Где ткань собирается в складки.
#[derive(Clone, Copy)]
pub enum Crease {
    /// Кольцами вокруг руки, ноги или пояса: место, ось, сгиб (там складки сходятся), докуда вдоль оси, глубина, шаг.
    Ring { at: Vec3, axis: Vec3, inner: Vec3, len: f32, depth: f32, pitch: f32 },
    /// Полотнище свисает от высоты top: чем ниже, тем глубже, n складок по кругу.
    Drape { top: f32, len: f32, n: f32, depth: f32 },
}
impl Crease {
    /// Высота складки в точке, метры.
    fn at(&self, p: Vec3, seed: f32) -> f32 {
        match *self {
            Crease::Ring { at, axis, inner, len, depth, pitch } => {
                let q = p - at;
                let t = q.dot(axis);
                let fade = (-(t / len) * (t / len)).exp();
                if fade < 0.03 {
                    return 0.0;
                }
                let side = q - axis * t;
                // У сгиба складки теснее, снаружи расходятся.
                let out = 0.5 - 0.5 * side.normalize_or_zero().dot(inner);
                let warp = noise(p * 15.0 + seed * 1.3) * 0.30 + noise(p * 6.0 - seed) * 0.75;
                let phase = t / (pitch * (0.62 + 0.75 * out)) + warp;
                // Заломы идут наискось двумя встречными винтами: так мнётся ткань на трубе, ровных колец не бывает.
                let u = axis.any_orthonormal_vector();
                let angle = side.dot(axis.cross(u)).atan2(side.dot(u)) / std::f32::consts::TAU;
                let ridge = |x: f32| {
                    let w = 0.5 + 0.5 * (x * std::f32::consts::TAU).sin();
                    w * w * (1.6 - 0.6 * w)
                };
                let which = (0.5 + 1.6 * noise(p * 11.0 + Vec3::splat(seed * 2.1 + 5.0))).clamp(0.0, 1.0);
                let some = (0.62 + 0.8 * noise(p * Vec3::splat(13.0) + Vec3::splat(9.0 - seed))).clamp(0.0, 1.0);
                let wave = (ridge(phase + angle) * which).max(ridge(phase * 0.87 - angle * 2.0 + 0.4) * (1.0 - which));
                (wave - 0.3) * depth * fade * some * (1.0 - 0.35 * out)
            }
            Crease::Drape { top, len, n, depth } => {
                let down = ((top - p.y) / len).clamp(0.0, 1.0);
                if down <= 0.0 {
                    return 0.0;
                }
                let a = p.x.atan2(p.z) + noise(p * Vec3::new(6.0, 3.0, 6.0) + seed) * 0.35;
                let wave = 0.5 + 0.5 * (a * n).sin();
                (wave * wave - 0.3) * depth * down
            }
        }
    }
}

fn hash(p: Vec3) -> f32 {
    let i = p.as_ivec3();
    let mut h = (i.x as u32).wrapping_mul(0x9E37_79B1) ^ (i.y as u32).wrapping_mul(0x85EB_CA77) ^ (i.z as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 12)) >> 8) as f32 / (1u32 << 24) as f32
}
/// Плавный шум −1..1.
pub fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let t = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let h = |x: f32, y: f32, z: f32| hash(i + Vec3::new(x, y, z));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let side = |z: f32| mix(mix(h(0.0, 0.0, z), h(1.0, 0.0, z), t.x), mix(h(0.0, 1.0, z), h(1.0, 1.0, z), t.x), t.y);
    mix(side(0.0), side(1.0), t.z) * 2.0 - 1.0
}

/// Край пятна: крупные языки, вытянутые вниз, и немного мелкой рвани. Ровная мелкая рябь выглядела камуфляжем.
fn stain(p: Vec3, seed: f32) -> f32 {
    noise(p * Vec3::new(27.0, 10.0, 27.0) + seed) * 0.95 + noise(p * 68.0 + seed) * 0.22
}

impl Clay {
    fn far(&self, p: Vec3) -> f32 {
        match self.lump {
            Lump::Ball(c, r) => {
                let q = self.turn.inverse() * (p - c);
                let (a, b) = ((q / r).length(), (q / (r * r)).length());
                if b < 1e-6 { -r.min_element() } else { a * (a - 1.0) / b }
            }
            Lump::Rod(a, b, ra, rb) => {
                let (d, q) = (b - a, p - a);
                let t = (q.dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                (q - d * t).length() - (ra + (rb - ra) * t)
            }
            Lump::Slab(c, h, r) => {
                let q = (self.turn.inverse() * (p - c)).abs() - h + Vec3::splat(r);
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
            }
        }
    }
    fn bounds(&self) -> (Vec3, Vec3) {
        match self.lump {
            Lump::Ball(c, r) => (c - Vec3::splat(r.max_element()), c + Vec3::splat(r.max_element())),
            Lump::Rod(a, b, ra, rb) => (a.min(b) - Vec3::splat(ra.max(rb)), a.max(b) + Vec3::splat(ra.max(rb))),
            Lump::Slab(c, h, _) => (c - Vec3::splat(h.length()), c + Vec3::splat(h.length())),
        }
    }
}

/// Два тела, сплавленных с мягкостью k.
fn melt(d: f32, e: f32, k: f32) -> f32 {
    if d == f32::MAX || e == f32::MAX {
        return d.min(e);
    }
    let k = k.max(1e-4);
    let h = (0.5 + 0.5 * (d - e) / k).clamp(0.0, 1.0);
    d + (e - d) * h - k * h * (1.0 - h)
}

impl Lumps {
    pub fn new(seed: f32) -> Self {
        Lumps { seed, ..default() }
    }
    fn push(&mut self, lump: Lump, deed: Deed, soft: f32, ink: Ink) -> &mut Self {
        self.all.push(Clay { lump, turn: Quat::IDENTITY, deed, soft, ink, rag: 0.0, limb: self.limb });
        self.limbs = self.limbs.max(self.limb);
        self
    }
    pub fn ball(&mut self, at: [f32; 3], r: [f32; 3], soft: f32, ink: Ink) -> &mut Self {
        self.push(Lump::Ball(at.into(), r.into()), Deed::Add, soft, ink)
    }
    pub fn rod(&mut self, a: [f32; 3], b: [f32; 3], ra: f32, rb: f32, soft: f32, ink: Ink) -> &mut Self {
        self.push(Lump::Rod(a.into(), b.into(), ra, rb), Deed::Add, soft, ink)
    }
    pub fn slab(&mut self, at: [f32; 3], half: [f32; 3], round: f32, soft: f32, ink: Ink) -> &mut Self {
        self.push(Lump::Slab(at.into(), half.into(), round), Deed::Add, soft, ink)
    }
    /// Вырезать эллипсоид, стенки выреза красит ink.
    pub fn cut(&mut self, at: [f32; 3], r: [f32; 3], soft: f32, ink: Ink) -> &mut Self {
        self.push(Lump::Ball(at.into(), r.into()), Deed::Cut, soft, ink)
    }
    /// Срезать бруском: низ штанины, край рукава.
    pub fn chop(&mut self, at: [f32; 3], half: [f32; 3], ink: Ink) -> &mut Self {
        self.push(Lump::Slab(at.into(), half.into(), 0.0), Deed::Cut, 0.004, ink)
    }
    pub fn dye(&mut self, at: [f32; 3], r: [f32; 3], ink: Ink) -> &mut Self {
        self.push(Lump::Ball(at.into(), r.into()), Deed::Dye, 0.0, ink)
    }
    pub fn dye_slab(&mut self, at: [f32; 3], half: [f32; 3], ink: Ink) -> &mut Self {
        self.push(Lump::Slab(at.into(), half.into(), 0.0), Deed::Dye, 0.0, ink)
    }
    /// Повернуть последнее тело вокруг его середины.
    pub fn tip(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        if let Some(c) = self.all.last_mut() {
            c.turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
        }
        self
    }
    /// Поставить последнее тело под этим поворотом.
    pub fn face(&mut self, q: Quat) -> &mut Self {
        if let Some(c) = self.all.last_mut() {
            c.turn = q;
        }
        self
    }
    /// Последний эллипсоид становится бруском того же размера: граница краски по нему прямая.
    pub fn flat(&mut self) -> &mut Self {
        if let Some(c) = self.all.last_mut()
            && let Lump::Ball(at, r) = c.lump
        {
            c.lump = Lump::Slab(at, r, 0.0);
        }
        self
    }
    /// Сделать край последнего тела рваным.
    pub fn rag(&mut self, r: f32) -> &mut Self {
        if let Some(c) = self.all.last_mut() {
            c.rag = r;
        }
        self
    }

    /// Расстояние до поверхности.
    pub fn field(&self, p: Vec3) -> f32 {
        let body = self.sole(p, 0);
        (1..=self.limbs).fold(body, |d, k| d.min(melt(body, self.sole(p, k), self.web)))
    }
    /// До какого отростка ближе всего и сколько до него; отростков нет — до туловища.
    pub fn nearest(&self, p: Vec3, limbs: std::ops::RangeInclusive<u8>) -> (u8, f32) {
        limbs.map(|k| (k, self.sole(p, k))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX))
    }
    /// Расстояние до одного отростка или туловища.
    fn sole(&self, p: Vec3, limb: u8) -> f32 {
        let mut d = f32::MAX;
        for c in self.all.iter().filter(|c| c.deed != Deed::Dye && c.limb == limb) {
            let mut e = c.far(p);
            if c.rag > 0.0 && e.abs() < 0.1 {
                e += noise(p * 34.0 + self.seed) * c.rag;
            }
            if c.deed == Deed::Add {
                d = melt(d, e, c.soft);
            } else {
                let k = c.soft.max(1e-4);
                let h = (0.5 - 0.5 * (d + e) / k).clamp(0.0, 1.0);
                d = d + (-e - d) * h + k * h * (1.0 - h);
            }
        }
        d
    }
    /// Какой из комков красит точку: одинаковые краски считаются одной.
    fn owner(&self, p: Vec3) -> usize {
        let (mut best, mut who) = (f32::MAX, 0);
        for (k, c) in self.all.iter().enumerate() {
            let e = c.far(p);
            match c.deed {
                Deed::Add if e <= best + 0.0015 => (best, who) = (e, k),
                Deed::Cut if e < 0.0035 => (best, who) = (0.0, k),
                Deed::Dye if c.rag == 0.0 && e < 0.0 && c.limb == self.all[who].limb => who = k,
                _ => {}
            }
        }
        // Кожа темнеет плавно, её оттенки одна краска.
        let ink = self.all[who].ink;
        let skin = matches!(ink.stuff, Stuff::Flesh | Stuff::Face | Stuff::Dead);
        self.all.iter().position(|c| c.ink.stuff == ink.stuff && (skin || c.ink.color == ink.color)).unwrap_or(who)
    }
    /// Место рядом с точкой, где кончается её краска: до половины клетки вбок по поверхности.
    fn border(&self, p: Vec3, m: Vec3, step: f32) -> Option<Vec3> {
        let me = self.owner(p);
        let a = m.any_orthonormal_vector();
        let b = m.cross(a);
        let mut best = (step * 0.56, None);
        for k in 0..8 {
            let (y, x) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let d = a * x + b * y;
            if self.owner(p + d * best.0) == me {
                continue;
            }
            let (mut lo, mut hi) = (0.0, best.0);
            for _ in 0..7 {
                let mid = (lo + hi) * 0.5;
                if self.owner(p + d * mid) == me { lo = mid } else { hi = mid }
            }
            best = (hi, Some(p + d * hi));
        }
        best.1
    }

    /// Где спереди, на −Z, начинается поверхность в этом месте.
    pub fn front(&self, x: f32, y: f32) -> f32 {
        let mut z = -0.4;
        while z < 0.0 {
            let d = self.field(Vec3::new(x, y, z));
            if d < 0.0007 {
                break;
            }
            z += d.max(0.0007) * 0.7;
        }
        z
    }

    /// Краска в точке поверхности: последнее из тел, которое здесь снаружи.
    fn ink(&self, p: Vec3) -> Ink {
        let mut best = (f32::MAX, Ink::from([0.5; 3]));
        let mut limb = 0;
        for c in &self.all {
            let e = c.far(p);
            match c.deed {
                Deed::Dye if c.limb != limb => {}
                Deed::Add if e <= best.0 + 0.0015 => (best, limb) = ((e, c.ink), c.limb),
                Deed::Cut if e < 0.0035 => best = (if self.crisp { 0.0 } else { -0.01 }, c.ink),
                // Полосы и карманы ровные, а кровь впиталась: к краю пятна она светлеет до цвета ткани.
                Deed::Dye if c.rag == 0.0 && e < 0.0 => best = (best.0, c.ink),
                Deed::Dye if c.rag > 0.0 => {
                    // Вплотную край рваный, с брызгами вокруг.
                    let fray = if self.crisp { noise(p * 95.0 - self.seed) * 0.30 + noise(p * 41.0 + self.seed * 2.0) * 0.45 } else { 0.0 };
                    let k = (-(e + (stain(p, self.seed) + fray) * c.rag) / if self.crisp { 0.013 } else { 0.026 }).clamp(0.0, 1.0);
                    let k = k * k * (3.0 - 2.0 * k);
                    let under = best.1;
                    let color = std::array::from_fn(|i| under.color[i] + (c.ink.color[i] - under.color[i]) * k * 0.94);
                    best.1 = Ink { color, ..if k > 0.6 { c.ink } else { under } };
                }
                _ => {}
            }
        }
        best.1
    }

    /// Краска, сглаженная по соседним точкам: граница цветов не идёт лесенкой по клеткам сетки.
    fn blend(&self, p: Vec3, m: Vec3, step: f32) -> Ink {
        let mut ink = self.ink(p);
        let a = m.any_orthonormal_vector() * step * 0.45;
        let b = m.cross(a);
        let (mut sum, mut n) = (Vec3::from(ink.color), 1.0);
        for q in [a, -a, b, -b] {
            let near = self.ink(p + q);
            // У кисти край перчатки ложится мягко, без зубцов по клеткам.
            if near.stuff == ink.stuff || self.fine > 0.0 && !self.crisp {
                sum += Vec3::from(near.color);
                n += 1.0;
            }
        }
        ink.color = (sum / n).to_array();
        ink
    }

    /// Гладкая сетка с шагом step метров.
    pub fn mesh(&self, step: f32) -> Solid {
        let step = if self.fine > 0.0 && step < 0.0068 { step * self.fine } else { step };
        let (lo, hi) = self.all.iter().filter(|c| c.deed == Deed::Add).map(Clay::bounds).fold((Vec3::MAX, Vec3::MIN), |(a, b), (lo, hi)| (a.min(lo), b.max(hi)));
        let (lo, hi) = (lo - Vec3::splat(step * 2.0), hi + Vec3::splat(step * 2.0));
        let n = ((hi - lo) / step).ceil().as_ivec3() + IVec3::ONE;
        let at = |i: IVec3| ((i.z * n.y + i.y) * n.x + i.x) as usize;
        let place = |i: Vec3| lo + i * step;
        let mut f = vec![0.0f32; (n.x * n.y * n.z) as usize];
        // Блоками: где до поверхности далеко, хватает одного числа на весь блок.
        const SIDE: i32 = 4;
        let round = step * SIDE as f32 * 0.87;
        for bz in 0..=(n.z - 1) / SIDE {
            for by in 0..=(n.y - 1) / SIDE {
                for bx in 0..=(n.x - 1) / SIDE {
                    let from = IVec3::new(bx, by, bz) * SIDE;
                    let to = (from + IVec3::splat(SIDE)).min(n);
                    let mid = self.field(place(from.as_vec3() + Vec3::splat(SIDE as f32 * 0.5 - 0.5)));
                    let flat = self.crisp && mid.abs() > round * 2.0 + 0.03;
                    for z in from.z..to.z {
                        for y in from.y..to.y {
                            for x in from.x..to.x {
                                let i = IVec3::new(x, y, z);
                                f[at(i)] = if flat { mid } else { self.field(place(i.as_vec3())) };
                            }
                        }
                    }
                }
            }
        }
        // По вершине на клетку, через которую проходит поверхность.
        let mut s = Solid::default();
        let mut cell = vec![u32::MAX; f.len()];
        // Точки, которые сели на границу красок.
        let mut edge = vec![];
        for z in 0..n.z - 1 {
            for y in 0..n.y - 1 {
                for x in 0..n.x - 1 {
                    let i = IVec3::new(x, y, z);
                    let v: [f32; 8] = std::array::from_fn(|k| f[at(i + IVec3::new(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2 & 1))]);
                    if v.iter().all(|v| *v > 0.0) || v.iter().all(|v| *v <= 0.0) {
                        continue;
                    }
                    let (mut sum, mut hits) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for bit in [1, 2, 4] {
                            let b = a | bit;
                            if a & bit == 0 && (v[a] > 0.0) != (v[b] > 0.0) {
                                let corner = |k: usize| Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2 & 1) as f32);
                                sum += corner(a).lerp(corner(b), v[a] / (v[a] - v[b]));
                                hits += 1.0;
                            }
                        }
                    }
                    let mut p = place(i.as_vec3() + sum / hits);
                    let slope = |p: Vec3, e: f32| Vec3::new(self.field(p + Vec3::X * e) - self.field(p - Vec3::X * e), self.field(p + Vec3::Y * e) - self.field(p - Vec3::Y * e), self.field(p + Vec3::Z * e) - self.field(p - Vec3::Z * e)).normalize_or(Vec3::Y);
                    // Точка садится на саму поверхность.
                    let mut m = slope(p, step * 0.25);
                    p -= m * self.field(p).clamp(-step, step);
                    m = slope(p, step * 0.3);
                    let border = if self.crisp { self.border(p, m, step) } else { None };
                    if let Some(q) = border {
                        p = q - m * self.field(q).clamp(-step * 0.5, step * 0.5);
                    }
                    edge.push(border.is_some());
                    let ink = self.blend(p, m, step);
                    // Складки: наклон нормали и чуть-чуть сама поверхность.
                    let mut deep = 1.0;
                    if self.fold > 0.0 && ink.stuff == Stuff::Cloth && border.is_none() {
                        let wave = |p: Vec3| {
                            let q = p * Vec3::new(17.0, 7.0, 17.0) + self.seed;
                            let low = 1.0 - (noise(q + noise(q * 0.5) * 1.6) * 2.2).abs();
                            low + self.creases.iter().map(|c| c.at(p, self.seed)).sum::<f32>() / self.fold
                        };
                        let e = 0.004;
                        let g = Vec3::new(wave(p + Vec3::X * e) - wave(p - Vec3::X * e), wave(p + Vec3::Y * e) - wave(p - Vec3::Y * e), wave(p + Vec3::Z * e) - wave(p - Vec3::Z * e)) / (2.0 * e);
                        let side = g - m * g.dot(m);
                        p += m * wave(p) * self.fold;
                        m = (m - side * self.fold * 1.3).normalize_or(m);
                        if !self.creases.is_empty() {
                            // На дне складки темно.
                            deep = (0.80 + 0.26 * wave(p) * self.fold / 0.005).clamp(0.42, 1.14);
                        }
                    }
                    // Во впадинах темнее: сколько места перед точкой.
                    let open: f32 = [0.012, 0.03, 0.06].iter().map(|h| (self.field(p + m * *h) / h).clamp(0.0, 1.0)).sum::<f32>() / 3.0;
                    cell[at(i)] = s.at.len() as u32;
                    s.at.push(p);
                    s.normal.push(m);
                    s.ink.push(ink.dim((0.38 + 0.62 * open) * deep));
                }
            }
        }
        // Ребро, которое пересекает поверхность, даёт четырёхугольник из четырёх клеток вокруг.
        for z in 1..n.z - 1 {
            for y in 1..n.y - 1 {
                for x in 1..n.x - 1 {
                    let i = IVec3::new(x, y, z);
                    for (d, u, w) in [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)] {
                        let (a, b) = (f[at(i)] > 0.0, f[at(i + d)] > 0.0);
                        if a == b {
                            continue;
                        }
                        let q = [i - u - w, i - w, i, i - u].map(|c| cell[at(c)]);
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let q = if a { [q[0], q[3], q[2], q[1]] } else { q };
                        s.index.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                    }
                }
            }
        }
        if self.crisp { self.part(s, &edge, step) } else { s }
    }

    /// Точки на границе красок удваиваются: у каждого треугольника своя краска целиком.
    fn part(&self, mut s: Solid, edge: &[bool], step: f32) -> Solid {
        // Линия границы ровная: её точки тянутся к соседкам по той же линии.
        let mut next = vec![vec![]; edge.len()];
        for t in s.index.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if edge[a as usize] && edge[b as usize] {
                    next[a as usize].push(b);
                    next[b as usize].push(a);
                }
            }
        }
        for _ in 0..4 {
            let was = s.at.clone();
            for (k, near) in next.iter().enumerate().filter(|(_, n)| n.len() > 2) {
                let mid = near.iter().map(|&i| was[i as usize]).sum::<Vec3>() / near.len() as f32;
                s.at[k] = was[k].lerp(mid, 0.5);
            }
        }
        let mut twins = std::collections::HashMap::<(u32, usize), u32>::new();
        for t in s.index.chunks_mut(3) {
            if !t.iter().any(|&i| edge[i as usize]) {
                continue;
            }
            let at = [0, 1, 2].map(|k| s.at[t[k] as usize]);
            let mid = (at[0] + at[1] + at[2]) / 3.0;
            // Точка внутри своей краски знает её точнее, чем середина на складке ткани.
            let whose = t.iter().find(|&&i| !edge[i as usize]).map_or_else(|| self.owner(mid), |&i| self.owner(s.at[i as usize]));
            for (k, i) in t.iter_mut().enumerate() {
                let old = *i as usize;
                if !edge[old] {
                    continue;
                }
                *i = *twins.entry((*i, whose)).or_insert_with(|| {
                    let ink = self.ink(at[k] + (mid - at[k]).normalize_or_zero() * step * 0.3);
                    let shade = {
                        let (a, b) = (Vec3::from(s.ink[old].color), Vec3::from(self.ink(at[k]).color));
                        (a.element_sum() / b.element_sum().max(1e-4)).clamp(0.35, 1.0)
                    };
                    s.at.push(at[k]);
                    s.normal.push(s.normal[old]);
                    s.ink.push(ink.dim(shade));
                    s.at.len() as u32 - 1
                });
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Шар получается шаром: точки на нужном расстоянии, лица наружу.
    #[test]
    fn ball_is_round() {
        let mut l = Lumps::default();
        l.ball([0.1, 0.2, 0.0], [0.1; 3], 0.0, Ink::from([1.0; 3]));
        let s = l.mesh(0.02);
        assert!(s.at.len() > 100);
        let c = Vec3::new(0.1, 0.2, 0.0);
        assert!(s.at.iter().all(|p| (p.distance(c) - 0.1).abs() < 0.004));
        for t in s.index.chunks(3) {
            let [p, q, r] = [0, 1, 2].map(|k| s.at[t[k] as usize]);
            assert!((q - p).cross(r - p).dot(p - c) >= 0.0);
        }
    }
}
