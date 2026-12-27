//! Всё, что написано на домах: таблички с улицей и номером, вывески магазинов и учреждений, надписи краской на стенах.
//!
//! Где что висит и что там сказано, решает `citygen::signs`. Здесь буквы набираются шрифтами игры в две картинки при входе
//! в партию: на одной доски и таблички, на другой краска на прозрачном. Картинки в файлы не кладём: улицы в каждом городе свои.
//! Доски одного куска города слиты в одну сетку, поэтому сотни табличек стоят десятка вызовов.
use crate::{Phase, mesher::S, quality::Quality, session::Session};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};
use citygen::{City, Fitting, SHOPS, Trade};
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source},
    shape::ShapeContext,
};
use world::{B, Cell};

const OSWALD: &[u8] = include_bytes!("../assets/fonts/Oswald.ttf");
const HAND: &[u8] = include_bytes!("../assets/fonts/Caveat.ttf");

/// Сторона куска города, в котором надписи слиты в одну сетку, блоков.
const PART: i32 = 64;
/// Ширина картинки, точек.
const WIDE: usize = 2048;
/// Уменьшенных копий вместе с самой картинкой, и поле вокруг каждой надписи, чтобы они не смешались.
const LEVELS: u32 = 4;
const PAD: usize = 8;

/// Табличка, блоков: две клетки стены, номер справа.
const PLATE: Vec2 = Vec2::new(1.72, 0.48);
const NUMBER: f32 = 0.56;

type Rgb = [u8; 3];
const CREAM: Rgb = [0xed, 0xe9, 0xe1];
const DARK: Rgb = [0x1a, 0x1b, 0x1c];
const BLUE: Rgb = [0x1b, 0x41, 0x84];
const RED: Rgb = [0xac, 0x1e, 0x1a];
const YELLOW: Rgb = [0xe0, 0xc3, 0x52];
const GREEN: Rgb = [0x2e, 0x61, 0x3f];
const BROWN: Rgb = [0x7a, 0x3d, 0x27];
const SLATE: Rgb = [0x34, 0x47, 0x5e];
const WHEAT: Rgb = [0xe0, 0xc3, 0x8a];
const RUST: Rgb = [0x63, 0x33, 0x1a];
const TIN: Rgb = [0x8d, 0x8c, 0x86];

/// Доска и буквы: краски те же, что у вывесок больших зданий и на машинах.
fn shop_paint(t: Trade, n: u8) -> (Rgb, Rgb) {
    match (t, n % 2) {
        (Trade::Food, 0) => (RED, CREAM),
        (Trade::Food, _) => (CREAM, RED),
        (Trade::Tools, _) => (YELLOW, DARK),
        (Trade::Clothes, _) => (SLATE, CREAM),
        (Trade::Cafe, 0) => (WHEAT, RUST),
        (Trade::Cafe, _) => (BROWN, WHEAT),
        (Trade::Bar, _) => (RUST, WHEAT),
        (Trade::Drugs, _) => (GREEN, CREAM),
        (Trade::Hair, _) => (CREAM, BLUE),
    }
}
fn title_paint(text: &str) -> (Rgb, Rgb) {
    match text {
        "БОЛЬНИЦА" | "ПОЛИКЛИНИКА" => (CREAM, RED),
        "ПОЛИЦИЯ" | "ОПОРНЫЙ ПУНКТ ПОЛИЦИИ" => (BLUE, CREAM),
        "ПОЖАРНАЯ ЧАСТЬ" | "СУПЕРМАРКЕТ" | "ПРОДУКТЫ" => (RED, CREAM),
        "ХОЗТОВАРЫ" | "АЗС" => (YELLOW, DARK),
        "ТЕАТР" | "БИБЛИОТЕКА" | "РАТУША" => (WHEAT, RUST),
        "ГОСТИНИЦА" | "КИНОТЕАТР" | "РЫНОК" => (BROWN, WHEAT),
        _ => (SLATE, CREAM),
    }
}

// ---------- Картинка ----------

/// Кто набирает буквы.
struct Press {
    scale: ScaleContext,
    shape: ShapeContext,
}
impl Press {
    fn font(hand: bool) -> (FontRef<'static>, f32) {
        let bytes = if hand { HAND } else { OSWALD };
        (FontRef::from_index(bytes, 0).expect("шрифт зашит в программу"), if hand { 700.0 } else { 500.0 })
    }
    /// Буквы строки: номер и место от начала. Вторым — длина строки.
    fn set(&mut self, hand: bool, size: f32, text: &str) -> (Vec<(u16, f32)>, f32) {
        let (font, weight) = Self::font(hand);
        let mut s = self.shape.builder(font).size(size).variations(&[("wght", weight)]).build();
        s.add_str(text);
        let (mut out, mut x) = (vec![], 0.0);
        s.shape_with(|c| for g in c.glyphs {
            out.push((g.id, x + g.x));
            x += g.advance;
        });
        (out, x)
    }
    /// Высота прописной буквы в долях кегля.
    fn cap(hand: bool) -> f32 {
        let (font, _) = Self::font(hand);
        let m = font.metrics(&[]);
        m.cap_height / f32::from(m.units_per_em)
    }
}

/// Где надпись лежит на картинке: левый верх и правый низ, доли.
type Uv = [f32; 4];

/// Картинка, в которую надписи складываются рядами.
struct Sheet {
    dots: Vec<[u8; 4]>,
    at: (usize, usize),
    row: usize,
    /// Чем залито пустое место.
    blank: [u8; 4],
}
impl Sheet {
    fn new(blank: [u8; 4]) -> Self {
        Sheet { dots: vec![], at: (0, 0), row: 0, blank }
    }
    /// Место под надпись w на h точек, залитое вместе с полями. Возвращает левый верхний угол.
    fn place(&mut self, w: usize, h: usize, fill: [u8; 4]) -> (usize, usize) {
        let (bw, bh) = (w + 2 * PAD, h + 2 * PAD);
        assert!(bw <= WIDE, "надпись шире картинки");
        if self.at.0 + bw > WIDE {
            self.at = (0, self.at.1 + self.row);
            self.row = 0;
        }
        self.row = self.row.max(bh);
        let (x, y) = self.at;
        self.dots.resize(self.dots.len().max((y + self.row) * WIDE), self.blank);
        for r in y..y + bh {
            self.dots[r * WIDE + x..r * WIDE + x + bw].fill(fill);
        }
        self.at.0 += bw;
        (x + PAD, y + PAD)
    }
    /// Строка: x — середина, y — низ прописных букв.
    fn write(&mut self, p: &mut Press, hand: bool, size: f32, text: &str, (x, y): (f32, f32), ink: Rgb) {
        let (glyphs, long) = p.set(hand, size, text);
        let (font, weight) = Press::font(hand);
        let mut scaler = p.scale.builder(font).size(size).hint(false).variations(&[("wght", weight)]).build();
        for (id, dx) in glyphs {
            let left = x - long / 2.0 + dx;
            let mut r = Render::new(&[Source::Outline]);
            r.offset(swash::zeno::Vector::new(left.fract(), 0.0));
            if hand {
                // Баллон пишет толще пера.
                r.embolden(size * 0.022);
            }
            let Some(g) = r.render(&mut scaler, id) else { continue };
            let (gx, gy) = (left.trunc() as i32 + g.placement.left, y.round() as i32 - g.placement.top);
            for k in 0..(g.placement.width * g.placement.height) as i32 {
                let (px, py) = (gx + k % g.placement.width as i32, gy + k / g.placement.width as i32);
                if px < 0 || py < 0 || px >= WIDE as i32 {
                    continue;
                }
                let (a, Some(dot)) = (u32::from(g.data[k as usize]), self.dots.get_mut(py as usize * WIDE + px as usize)) else { continue };
                if self.blank[3] == 0 {
                    dot[3] = dot[3].max(a as u8);
                } else {
                    (0..3).for_each(|c| dot[c] = ((u32::from(dot[c]) * (255 - a) + u32::from(ink[c]) * a) / 255) as u8);
                }
            }
        }
    }
    /// Размер строки не больше want, при котором она влезает в room точек.
    fn fit(p: &mut Press, hand: bool, want: f32, text: &str, room: f32) -> f32 {
        want.min(want * room / p.set(hand, want, text).1.max(1.0))
    }
    fn high(&self) -> usize {
        self.dots.len() / WIDE
    }
    fn uv(&self, (x, y): (usize, usize), w: usize, h: usize) -> [usize; 4] {
        [x, y, x + w, y + h]
    }
    /// Готовая картинка с уменьшенными копиями.
    fn done(mut self) -> (Image, f32) {
        let step = 1 << LEVELS;
        let h = self.high().max(1).next_multiple_of(step);
        self.dots.resize(h * WIDE, self.blank);
        let mut all: Vec<[u8; 4]> = self.dots;
        let (mut from, mut size) = (0, (WIDE, h));
        for _ in 1..LEVELS {
            let half = (size.0 / 2, size.1 / 2);
            for k in 0..half.0 * half.1 {
                let (x, y) = (k % half.0 * 2, k / half.0 * 2);
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| all[from + (y + b) * size.0 + x + a]);
                all.push(std::array::from_fn(|c| (four.iter().map(|d| u32::from(d[c])).sum::<u32>() / 4) as u8));
            }
            from += size.0 * size.1;
            size = half;
        }
        let top: Vec<u8> = all[..WIDE * h].as_flattened().to_vec();
        let mut i = Image::new(Extent3d { width: WIDE as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, top, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        i.data = Some(all.as_flattened().to_vec());
        i.texture_descriptor.mip_level_count = LEVELS;
        i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
        (i, h as f32)
    }
}

/// Одно слово и вид улицы отдельными строками: «улица / Садовая», «Банный / переулок», «проспект / Мира».
fn lines(street: &str, town: bool) -> Vec<(String, bool)> {
    let low = |w: &str| w.starts_with(char::is_lowercase);
    match street.split_once(' ') {
        Some((a, b)) if low(a) => vec![(a.into(), false), (b.into(), true)],
        Some(_) => street.rsplit_once(' ').map_or(vec![], |(a, b)| vec![(a.into(), true), (b.into(), false)]),
        None if town => vec![("улица".into(), false), (street.into(), true)],
        None => vec![(street.into(), true)],
    }
}

/// Прямоугольники всех надписей города.
struct Prints {
    boards: Sheet,
    paint: Sheet,
    /// Точек на блок у табличек и вывесок.
    k: f32,
    streets: HashMap<String, [usize; 4]>,
    numbers: HashMap<String, [usize; 4]>,
    signs: HashMap<(String, u8, u8), [usize; 4]>,
    walls: HashMap<String, [usize; 4]>,
    /// Кусочек жести для торцов.
    tin: [usize; 4],
}
impl Prints {
    fn new(city: &City, scale: f32) -> Self {
        let mut p = Press { scale: ScaleContext::new(), shape: ShapeContext::new() };
        let mut boards = Sheet::new([DARK[0], DARK[1], DARK[2], 255]);
        let paint = Sheet::new([255, 255, 255, 0]);
        let tin = boards.place(PAD, PAD, [TIN[0], TIN[1], TIN[2], 255]);
        let tin = boards.uv(tin, PAD, PAD);
        let mut s = Prints { boards, paint, k: 128.0 * scale, streets: HashMap::default(), numbers: HashMap::default(), signs: HashMap::default(), walls: HashMap::default(), tin };
        // Одинаковые по высоте подряд: так между рядами не остаётся пустого места.
        let words = |f: fn(&Fitting) -> bool| city.fittings.iter().map(|f| f.0).filter(f).filter_map(|f| Some((f, city.words(f)?))).collect::<Vec<_>>();
        for (_, w) in words(|f| matches!(f, Fitting::Plate(_))) {
            let Some((street, no)) = w.split_once('\n') else { continue };
            s.street(&mut p, street, city.roads().iter().any(|r| r.name == street));
            s.number(&mut p, no);
        }
        for (f, w) in words(|f| matches!(f, Fitting::Shop(..))) {
            let Fitting::Shop(n, long) = f else { continue };
            s.sign(&mut p, w, (long, 1), shop_paint(SHOPS[n as usize].0, n));
        }
        for (f, w) in words(|f| matches!(f, Fitting::Title(..))) {
            let Fitting::Title(_, long, high) = f else { continue };
            let paint = title_paint(&w);
            s.sign(&mut p, w, (long, high), paint);
        }
        for (_, w) in words(|f| matches!(f, Fitting::Village(_))) {
            s.sign(&mut p, w, (5, 1), (CREAM, DARK));
        }
        for (_, w) in words(|f| matches!(f, Fitting::Scrawl(..))) {
            s.scrawl(&mut p, w, 72.0 * scale);
        }
        s
    }
    fn street(&mut self, p: &mut Press, name: &str, town: bool) {
        if self.streets.contains_key(name) {
            return;
        }
        let (w, h) = (((PLATE.x - NUMBER) * self.k) as usize, (PLATE.y * self.k) as usize);
        let at = self.boards.place(w, h, [BLUE[0], BLUE[1], BLUE[2], 255]);
        let rows = lines(name, town);
        let room = w as f32 * 0.9;
        let (big, small) = (h as f32 * 0.44, h as f32 * 0.32);
        let cap = Press::cap(false);
        // Высота строк вместе с промежутком, чтобы поставить их посередине.
        let gap = h as f32 * 0.16;
        let sizes: Vec<f32> = rows.iter().map(|r| Sheet::fit(p, false, if r.1 { big } else { small }, &r.0, room)).collect();
        let tall = sizes.iter().map(|s| s * cap).sum::<f32>() + gap * (rows.len() - 1) as f32;
        let mut y = at.1 as f32 + (h as f32 - tall) / 2.0;
        for ((text, _), size) in rows.iter().zip(sizes) {
            y += size * cap;
            self.boards.write(p, false, size, text, (at.0 as f32 + w as f32 * 0.52, y), CREAM);
            y += gap;
        }
        self.streets.insert(name.into(), self.boards.uv(at, w, h));
    }
    fn number(&mut self, p: &mut Press, no: &str) {
        if self.numbers.contains_key(no) {
            return;
        }
        let (w, h) = ((NUMBER * self.k) as usize, (PLATE.y * self.k) as usize);
        let at = self.boards.place(w, h, [BLUE[0], BLUE[1], BLUE[2], 255]);
        let size = Sheet::fit(p, false, h as f32 * 0.86, no, w as f32 * 0.84);
        let y = at.1 as f32 + (h as f32 + size * Press::cap(false)) / 2.0;
        self.boards.write(p, false, size, no, (at.0 as f32 + w as f32 * 0.5, y), CREAM);
        self.numbers.insert(no.into(), self.boards.uv(at, w, h));
    }
    fn sign(&mut self, p: &mut Press, text: String, (long, high): (u8, u8), (plate, ink): (Rgb, Rgb)) {
        let key = (text, long, high);
        if self.signs.contains_key(&key) {
            return;
        }
        let size = board(long, high);
        // Большие буквы читаются и так: точек на блок им нужно меньше.
        let k = self.k * if high > 1 { 0.42 } else { 0.62 };
        let (w, h) = ((size.x * k) as usize, (size.y * k) as usize);
        let at = self.boards.place(w, h, [plate[0], plate[1], plate[2], 255]);
        let letter = Sheet::fit(p, false, h as f32 * 0.72, &key.0, w as f32 - h as f32 * 0.36);
        let y = at.1 as f32 + (h as f32 + letter * Press::cap(false)) / 2.0;
        self.boards.write(p, false, letter, &key.0, (at.0 as f32 + w as f32 / 2.0, y), ink);
        let uv = self.boards.uv(at, w, h);
        self.signs.insert(key, uv);
    }
    fn scrawl(&mut self, p: &mut Press, text: String, k: f32) {
        let (w, h) = ((3.8 * k) as usize, (1.9 * k) as usize);
        let at = self.paint.place(w, h, [255, 255, 255, 0]);
        let rows: Vec<&str> = text.split('\n').collect();
        let most = (h as f32 / (rows.len() as f32 + 0.25) / 0.82).min(h as f32 * 0.52);
        let size = rows.iter().map(|r| Sheet::fit(p, true, most, r, w as f32 * 0.96)).fold(most, f32::min);
        let step = size * 0.82;
        for (n, r) in rows.iter().enumerate() {
            let y = at.1 as f32 + h as f32 / 2.0 + (n as f32 - (rows.len() - 1) as f32 / 2.0) * step + size * Press::cap(true) / 2.0;
            self.paint.write(p, true, size, r, (at.0 as f32 + w as f32 / 2.0, y), CREAM);
        }
        let uv = self.paint.uv(at, w, h);
        self.walls.insert(text, uv);
    }
}

/// Размер вывески, которая занимает long на high клеток стены.
fn board(long: u8, high: u8) -> Vec2 {
    Vec2::new(f32::from(long) - 0.12, if high > 1 { 1.6 } else { 0.84 })
}

// ---------- Сетка ----------

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    tint: Vec<[f32; 4]>,
    index: Vec<u32>,
}
impl Buf {
    /// Прямоугольник: середина, половины сторон вправо и вверх. Лицом туда, куда смотрит n.
    fn quad(&mut self, mid: Vec3, right: Vec3, up: Vec3, uv: Uv, tint: [f32; 4]) {
        let k = self.pos.len() as u32;
        let n = right.cross(up).normalize();
        for (a, b, u, v) in [(-1.0, -1.0, uv[0], uv[3]), (1.0, -1.0, uv[2], uv[3]), (1.0, 1.0, uv[2], uv[1]), (-1.0, 1.0, uv[0], uv[1])] {
            self.pos.push((mid + right * a + up * b).into());
            self.normal.push(n.into());
            self.uv.push([u, v]);
            self.tint.push(tint);
        }
        self.index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
    }
    fn mesh(self) -> (Mesh, Aabb) {
        let (lo, hi) = self.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
        let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tint)
            .with_inserted_indices(Indices::U32(self.index));
        (m, Aabb::from_min_max(lo, hi))
    }
}

/// Доска на стене: лицо из одного или двух кусков картинки и торцы. foot — середина низа на стене, deep — вынос.
fn slab(b: &mut Buf, foot: Vec3, out: Vec3, size: Vec2, deep: f32, face: &[(f32, Uv)], tin: Uv, light: f32) {
    let right = Vec3::Y.cross(out);
    let mid = foot + Vec3::Y * size.y / 2.0;
    let white = [light, light, light, 1.0];
    let mut x = -size.x / 2.0;
    for &(w, uv) in face {
        b.quad(mid + right * (x + w / 2.0) + out * deep, right * w / 2.0, Vec3::Y * size.y / 2.0, uv, white);
        x += w;
    }
    // Доска бывает выше парапета или шире стены, и тогда её видно сзади.
    b.quad(mid, -right * size.x / 2.0, Vec3::Y * size.y / 2.0, tin, white);
    for s in [-1.0, 1.0] {
        b.quad(mid + right * s * size.x / 2.0 + out * deep / 2.0, -out * s * deep / 2.0, Vec3::Y * size.y / 2.0, tin, white);
        b.quad(mid + Vec3::Y * s * size.y / 2.0 + out * deep / 2.0, right * size.x / 2.0, -out * s * deep / 2.0, tin, white);
    }
}

/// Какой краской написано: на тёмной стене белой, на светлой любой другой.
fn spray(wall: B, n: u8) -> [f32; 4] {
    let dark = matches!(wall, B::Brick | B::Clinker | B::WoodD | B::Wood | B::Log | B::Granite | B::StuccoR | B::Metal);
    let c = if dark { [0.78, 0.77, 0.72] } else { [[0.02, 0.02, 0.025], [0.30, 0.02, 0.015], [0.02, 0.06, 0.24], [0.02, 0.02, 0.025]][n as usize % 4] };
    [c[0], c[1], c[2], 0.9]
}

type Meshes = HashMap<(i32, i32), [Buf; 2]>;

/// Сетки по кускам города: доски и краска.
fn build(city: &City, p: &Prints, (bh, ph): (f32, f32)) -> Meshes {
    let mut out = Meshes::default();
    let at = |r: &[usize; 4], h: f32| [r[0] as f32 / WIDE as f32, r[1] as f32 / h, r[2] as f32 / WIDE as f32, r[3] as f32 / h];
    let tin = at(&p.tin, bh);
    for &(f, c, face) in &city.fittings {
        let Some(words) = city.words(f) else { continue };
        let normal = [Vec3::NEG_Z, Vec3::Z, Vec3::NEG_X, Vec3::X][face as usize];
        let along = if face < 2 { Vec3::X } else { Vec3::Z };
        // Низ стены посередине надписи в long клеток.
        let foot = |long: u8, y: f32| Vec3::new(c[0] as f32 + 0.5, c[1] as f32 + y, c[2] as f32 + 0.5) - normal * 0.5 + along * (f32::from(long) - 1.0) / 2.0;
        // Под балконом и навесом темнее: блоки рядом тоже гаснут без неба над ними.
        let light = if (c[1] + 1..c[1] + 14).any(|y| city.w.get([c[0], y, c[2]]).solid()) { 0.55 } else { 1.0 };
        let [boards, paint] = out.entry((c[0].div_euclid(PART), c[2].div_euclid(PART))).or_default();
        match f {
            Fitting::Plate(_) => {
                let Some((street, no)) = words.split_once('\n') else { continue };
                let list = [(PLATE.x - NUMBER, at(&p.streets[street], bh)), (NUMBER, at(&p.numbers[no], bh))];
                let y = if on_ledge(city, c, face, 2) { LEDGE } else { 0.04 };
                slab(boards, foot(2, y), normal, PLATE, 0.1, &list, tin, light);
            }
            Fitting::Village(_) => {
                let size = board(5, 1);
                slab(boards, foot(5, (1.0 - size.y) / 2.0), normal, size, 0.08, &[(size.x, at(&p.signs[&(words, 5, 1)], bh))], tin, light);
            }
            Fitting::Shop(_, long) | Fitting::Title(_, long, _) => {
                let high = if let Fitting::Title(_, _, h) = f { h } else { 1 };
                let size = board(long, high);
                let y = if high == 1 && on_ledge(city, c, face, long) { LEDGE } else { (f32::from(high) - size.y) / 2.0 };
                slab(boards, foot(long, y), normal, size, 0.22, &[(size.x, at(&p.signs[&(words, long, high)], bh))], tin, light);
            }
            Fitting::Scrawl(n, _) => {
                let wall = behind(c, normal);
                // Рука кладёт строку не по линейке.
                let tilt = Quat::from_axis_angle(normal, (f32::from(n * 37 % 11) - 5.0) * 0.008);
                let right = tilt * Vec3::Y.cross(normal);
                paint.quad(foot(4, 1.0) + normal * 0.015, right * 1.9, tilt * Vec3::Y * 0.95, at(&p.walls[&words], ph), { let p = spray(city.w.get(wall), n); [p[0] * light, p[1] * light, p[2] * light, p[3]] });
            }
            _ => {}
        }
    }
    out.retain(|_, b| b.iter().any(|b| !b.index.is_empty()));
    out
}
/// Низ тонкой плиты балкона и козырька в её клетке, см. `relief::plate`.
const LEDGE: f32 = 0.75;
/// Висит ли доска на краю плиты, а не на стене: под плитой и над ней кладки нет.
fn on_ledge(city: &City, c: Cell, face: u8, long: u8) -> bool {
    let normal = [Vec3::NEG_Z, Vec3::Z, Vec3::NEG_X, Vec3::X][face as usize];
    let [x, y, z] = behind(c, normal);
    (0..i32::from(long)).any(|k| {
        let (x, z) = if face < 2 { (x + k, z) } else { (x, z + k) };
        city.w.get([x, y - 1, z]) == B::Air && !crate::blocks::full(city.w.get([x, y + 1, z]))
    })
}
/// Клетка стены за клеткой перед ней.
fn behind(c: Cell, n: Vec3) -> Cell {
    [c[0] - n.x as i32, c[1], c[2] - n.z as i32]
}

// ---------- Партия ----------

/// Надписи одного куска города.
#[derive(Component)]
struct Part(Rect);

fn hang(mut commands: Commands, s: Res<Session>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let city = s.city();
    // На телефоне и картинка экрана меньше, и память дороже.
    let mut prints = Prints::new(city, if crate::canvas::phone() { 0.6 } else { 1.0 });
    let blank = || Sheet::new([0; 4]);
    let (boards, bh) = std::mem::replace(&mut prints.boards, blank()).done();
    let (paint, ph) = std::mem::replace(&mut prints.paint, blank()).done();
    info!("надписи: картинки {WIDE}x{bh} и {WIDE}x{ph}, кусков {}", city.fittings.len());
    let looks = [
        mats.add(StandardMaterial { base_color_texture: Some(images.add(boards)), perceptual_roughness: 0.6, ..default() }),
        mats.add(StandardMaterial { base_color_texture: Some(images.add(paint)), perceptual_roughness: 0.95, alpha_mode: AlphaMode::Blend, ..default() }),
    ];
    for ((x, z), parts) in build(city, &prints, (bh, ph)) {
        let lo = Vec2::new((x * PART) as f32, (z * PART) as f32);
        for (b, look) in parts.into_iter().zip(&looks).filter(|p| !p.0.index.is_empty()) {
            let (m, aabb) = b.mesh();
            commands.spawn((Part(Rect::from_corners(lo, lo + PART as f32)), Mesh3d(meshes.add(m)), aabb, MeshMaterial3d(look.clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));
        }
    }
}

/// Надписи видны, пока рядом построены стены: иначе они висели бы в пустоте.
fn near(s: Res<Session>, q: Res<Quality>, mut parts: Query<(&Part, &mut Visibility)>) {
    let p = s.now().people[s.me()].p;
    let me = Vec2::new(p[0], p[2]);
    // Дальше табличка меньше точки экрана.
    let far = ((q.reach().min(14) - 1) * S) as f32;
    for (part, mut v) in &mut parts {
        let on = part.0.contains(me) || me.distance(me.clamp(part.0.min, part.0.max)) < far - PART as f32 * 0.5;
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Phase::Play), hang).add_systems(Update, near.run_if(in_state(Phase::Play))).add_systems(OnExit(Phase::Play), |mut commands: Commands, all: Query<Entity, With<Part>>| all.iter().for_each(|e| commands.entity(e).despawn()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждая буква есть в шрифте, надписи влезают на свои доски, а сеток и треугольников мало.
    #[test]
    fn every_word_is_printed() {
        let city = City::new(2);
        let t = std::time::Instant::now();
        let p = Prints::new(&city, 1.0);
        println!("набрано за {:?}: доски {}, краска {}", t.elapsed(), p.boards.high(), p.paint.high());
        for (f, ..) in &city.fittings {
            let Some(w) = city.words(*f) else { continue };
            let hand = matches!(f, Fitting::Scrawl(..));
            let (font, _) = Press::font(hand);
            for c in w.chars().filter(|c| !c.is_whitespace()) {
                assert_ne!(font.charmap().map(c), 0, "нет буквы {c} в «{w}»");
            }
        }
        // Место на телефоне: обе картинки с уменьшенными копиями.
        let small = Prints::new(&city, 0.6);
        let mb = (small.boards.dots.len() + small.paint.dots.len()) as f32 * 4.0 * 4.0 / 3.0 / 1e6;
        println!("на телефоне {mb:.1} МБ");
        assert!(mb < 12.0, "{mb} МБ");
        assert!(p.boards.high() <= 4096 && p.paint.high() <= 4096);
        let m = build(&city, &p, (p.boards.high() as f32, p.paint.high() as f32));
        let tris: usize = m.values().flatten().map(|b| b.index.len() / 3).sum();
        let most = m.values().map(|b| b.iter().map(|b| b.index.len() / 3).sum::<usize>()).max().unwrap_or(0);
        println!("кусков {}, треугольников {tris}, в самом полном {most}", m.len());
        assert!(tris < 12_000 && most < 700, "{tris} {most}");
        // На картинке доски видны и фон, и буквы.
        for (name, r) in p.streets.iter().chain(&p.numbers) {
            let ink = (r[1]..r[3]).flat_map(|y| (r[0]..r[2]).map(move |x| (x, y))).filter(|(x, y)| p.boards.dots[y * WIDE + x][0] > 200).count();
            assert!(ink > 30, "пусто: {name}");
        }
    }

    /// У доски есть все шесть сторон, и каждая смотрит наружу.
    #[test]
    fn boards_are_closed() {
        let mut b = Buf::default();
        slab(&mut b, Vec3::ZERO, Vec3::X, Vec2::new(4.0, 1.0), 0.2, &[(4.0, [0.0; 4])], [0.0; 4], 1.0);
        let mid = Vec3::new(0.1, 0.5, 0.0);
        let mut seen = vec![];
        for q in b.index.chunks(6) {
            let p = |i: usize| Vec3::from(b.pos[q[i] as usize]);
            let n = (p(1) - p(0)).cross(p(2) - p(0)).normalize();
            assert!((p(0) - mid).dot(n) > 0.0, "сторона {n} вывернута");
            seen.push(n.round().as_ivec3().to_array());
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 6);
    }

    /// Табличка на краю балкона держится за плиту, а не висит под ней в воздухе.
    #[test]
    fn boards_touch_the_ledge() {
        let city = City::new(309662);
        let on = |f: &Fitting, at, face| match *f {
            Fitting::Plate(_) => on_ledge(&city, at, face, 2),
            Fitting::Shop(_, long) | Fitting::Title(_, long, 1) => on_ledge(&city, at, face, long),
            _ => false,
        };
        let n = city.fittings.iter().filter(|(f, at, face)| on(f, *at, *face)).count();
        let plates = city.fittings.iter().filter(|f| matches!(f.0, Fitting::Plate(_))).count();
        assert!(n > 5 && n < plates / 3, "на плитах {n}, табличек всего {plates}");
        // Табличка дома «Зелёная, 1» из отчёта об ошибке.
        assert!(on_ledge(&city, [565, 12, 252], 3, 2));
    }

    #[test]
    fn street_and_its_kind_stand_apart() {
        let two = |s| lines(s, true).into_iter().map(|l| l.0).collect::<Vec<_>>();
        assert_eq!(two("Садовая"), ["улица", "Садовая"]);
        assert_eq!(two("2-й Банный переулок"), ["2-й Банный", "переулок"]);
        assert_eq!(two("проспект Мира"), ["проспект", "Мира"]);
        assert_eq!(lines("Ольховка", false), [("Ольховка".to_string(), true)]);
    }
}
