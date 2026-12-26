//! Снимки города без видеокарты, окон и сети: сетки `src/mesher.rs` рисует процессор. Годится, пока игру запускать нельзя.
//! view tour СИД выход.png СТОЛБЦОВ слово#номер:этаж ...   комнаты дома изнутри (слово из названия или вид: Hospital, Police, School)
//! view at СИД выход.png СТОЛБЦОВ x,y,z,поворот,наклон ...  отдельные места
//! view scan СИД выход.png СТОЛБЦОВ ЧИСЛО                  столько случайных комнат со всего города: сводка споров и дыр, на снимке худшие
//! view boxes СИД выход.png СТОЛБЦОВ ЧИСЛО               столько ящиков каждого вида вблизи; SEARCHED=game, bare, empty, kept — какими их рисовать
//! view doors СИД выход.png СТОЛБЦОВ ЧИСЛО [Вещь ...]    где в городе стоят эти вещи; без имён двери во всех состояниях, шкаф у порога, коврик, почтовые ящики, тело, вода, створка, верёвка
//! PHONE=1 — простой набор, как на телефоне.
//! view empty СИД                                          просторные комнаты без мебели по видам домов
//! view dump СИД x,y,z,радиус                               блоки слоями вокруг места
//! view cars СИД выход.png СТОЛБЦОВ Модель:сторона ...      машины во всех состояниях на пустой площадке; сторона — градусы от носа, 40 спереди слева
//! view things СИД выход.png СТОЛБЦОВ Вещь:видов ...    обстановка из src/pieces.rs на пустой площадке
//! view parts СИД                                          где стоят вывеска части, техника и автобусы
//! view times СИД                                          время сборки столбов и число граней
//! В отчёте «дыр» — сетка дальше блока (скаты и тонкие плиты не в счёт), «изнанка» — сквозь грань видно то, что за ней, «спор» — две краски в одной плоскости (мерцание, стык двух плоскостей не считается); MARK=1 красит на снимке: дыры лиловым, изнанку голубым, спор жёлтым.
#![allow(dead_code, unused_imports)]
macro_rules! m { ($($n:ident $p:literal),*) => { $(#[path = $p] mod $n;)* } }
m!(blocks "../../../src/blocks.rs", cars "../../../src/cars.rs", decor "../../../src/decor.rs", home "../../../src/home.rs", kit "../../../src/kit.rs", mesher "../../../src/mesher.rs", relief "../../../src/relief.rs", shore "../../../src/shore.rs", trim "../../../src/trim.rs");
/// Вместо картинок Bevy: `textures.rs` читает ими надписи на машинах.
mod picture {
    pub enum ImageType { Extension(&'static str) }
    pub struct CompressedImageFormats;
    impl CompressedImageFormats { pub const NONE: Self = Self; }
    pub struct ImageSampler;
    impl ImageSampler { pub fn linear() -> Self { Self } }
    pub struct RenderAssetUsages;
    impl RenderAssetUsages { pub const MAIN_WORLD: Self = Self; }
    pub struct Image { width: u32, pub data: Option<Vec<u8>> }
    impl Image {
        pub fn width(&self) -> u32 { self.width }
        /// PNG в четыре канала по байту, как у Bevy.
        pub fn from_buffer(b: &[u8], _: ImageType, _: CompressedImageFormats, _: bool, _: ImageSampler, _: RenderAssetUsages) -> Result<Self, png::DecodingError> {
            let mut d = png::Decoder::new(std::io::Cursor::new(b));
            d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
            let mut r = d.read_info()?;
            let mut o = vec![0; r.output_buffer_size().expect("размер картинки")];
            let i = r.next_frame(&mut o)?;
            o.truncate(i.buffer_size());
            let data = if i.color_type == png::ColorType::GrayscaleAlpha { o.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect() } else { o };
            Ok(Self { width: i.width, data: Some(data) })
        }
    }
}
mod forms;
#[path = "../../searched.rs"]
mod searched;
mod fit { include!(concat!(env!("OUT_DIR"), "/fit.rs")); }
mod textures { include!(concat!(env!("OUT_DIR"), "/tex.rs")); }
use blocks::*;
use decor::{Trim, tier};
use mesher::*;
use std::{collections::HashMap, sync::Mutex};
use world::*;
use kit::{cross, sub, unit};

const W2: usize = 800;
const H2: usize = 500;
const SIDE: usize = 128;
struct Tex(Vec<Vec<u8>>);
impl Tex {
    fn get(&self, l: u8, u: f32, v: f32, lod: f32) -> [f32; 4] {
        let (mut n, mut o) = (SIDE, 0);
        let mut m = lod.max(0.0) as usize;
        while m > 0 && n > 1 { o += n * n * 4; n /= 2; m -= 1 }
        let x = ((u - u.floor()) * n as f32) as usize % n;
        let y = ((v - v.floor()) * n as f32) as usize % n;
        let i = o + (y * n + x) * 4;
        std::array::from_fn(|k| self.0[l as usize][i + k] as f32 / 255.0)
    }
}
/// Волн и глубины здесь нет: вода рисуется ровной текстурой вместе со стёклами.
fn flat(m: &mut ChunkMesh) {
    let (w, b) = (std::mem::take(&mut m.water), &mut m.clear);
    let k = b.pos.len() as u32;
    b.uv.extend(w.pos.iter().map(|p| [p[0] / 4.0, p[2] / 4.0]));
    b.tint.extend(w.tint.iter().map(|t| [t[0], t[1], 255, L::Water as u8]));
    b.pos.extend(w.pos);
    b.normal.extend(w.normal);
    b.index.extend(w.index.iter().map(|i| i + k));
}
type Cols = HashMap<(i32, i32, i32), ([ChunkMesh; LEVELS], relief::Shell)>;
struct Out { img: Vec<u8>, holes: usize, hole: V3, back: Vec<(usize, u8, V3)>, fights: Vec<(usize, u8, u8, V3)>, dark: f32 }

fn render(w: &World, cols: &Cols, tex: &Tex, at: [f32; 5], mark: bool) -> Out {
    let eye = [at[0], at[1] + 1.6, at[2]];
    let (sy, cy) = at[3].sin_cos();
    let (sp, cp) = at[4].sin_cos();
    let f = [-sy * cp, sp, -cy * cp];
    let r = [cy, 0.0, -sy];
    let u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    let fl = 0.5 * H2 as f32 / (0.5f32 * 75f32.to_radians()).tan();
    let mut z = vec![f32::MAX; W2 * H2];
    let mut lay = vec![0u8; W2 * H2];
    let mut c = vec![[0.35f32, 0.45, 0.6]; W2 * H2];
    // Плоскость и краска ближайшей грани и с кем она спорит за точку: спор пропадает, когда обе закрыло что-то ближе.
    let mut face = vec![([0.0f32; 3], [0.0f32; 3]); W2 * H2];
    let mut foe = vec![u8::MAX; W2 * H2];
    // Ближайшая грань, повёрнутая к глазу спиной.
    let mut rear = vec![(f32::MAX, 0u8); W2 * H2];
    let dotv = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let here = ((at[0] as i32).div_euclid(S), (at[2] as i32).div_euclid(S));
    let t = tier(at[1] as i32);
    for pass in 0..2 {
        for ((cx, cz, ct), (m, _)) in cols {
            if (cx - here.0).abs() > 2 || (cz - here.1).abs() > 2 || *ct != t { continue }
            for (lv, m) in m.iter().enumerate() {
                let o = [(cx * S) as f32, (lv as i32 * S) as f32, (cz * S) as f32];
                for b in if pass == 0 { vec![&m.solid, &m.cut, &m.grass] } else { vec![&m.clear] } {
                    for t in b.index.chunks(3) {
                        let v: [[f32; 3]; 3] = std::array::from_fn(|i| { let p = b.pos[t[i] as usize]; let d = [p[0] + o[0] - eye[0], p[1] + o[1] - eye[1], p[2] + o[2] - eye[2]]; [dotv(d, r), dotv(d, u), dotv(d, f)] });
                        if v.iter().all(|p| p[2] < 0.05) { continue }
                        // Отсечение ближней плоскостью: многоугольник до четырёх углов с весами.
                        let mut poly: Vec<([f32; 3], [f32; 3])> = vec![];
                        for i in 0..3 {
                            let (a, b2) = (v[i], v[(i + 1) % 3]);
                            let wa: [f32; 3] = std::array::from_fn(|k| (k == i) as i32 as f32);
                            let wb: [f32; 3] = std::array::from_fn(|k| (k == (i + 1) % 3) as i32 as f32);
                            if a[2] >= 0.05 { poly.push((a, wa)) }
                            if (a[2] >= 0.05) != (b2[2] >= 0.05) {
                                let q = (0.05 - a[2]) / (b2[2] - a[2]);
                                poly.push((std::array::from_fn(|k| a[k] + (b2[k] - a[k]) * q), std::array::from_fn(|k| wa[k] + (wb[k] - wa[k]) * q)));
                            }
                        }
                        for i in 1..poly.len().saturating_sub(1) {
                            let q = [poly[0], poly[i], poly[i + 1]];
                            let s = q.map(|(p, _)| [W2 as f32 / 2.0 + p[0] / p[2] * fl, H2 as f32 / 2.0 - p[1] / p[2] * fl]);
                            let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
                            // Лицо — против часовой стрелки; экранная ось Y перевёрнута.
                            if area.abs() < 1e-6 || area > 0.0 && pass == 1 { continue }
                            let (x0, x1) = (s.iter().map(|p| p[0]).fold(f32::MAX, f32::min).max(0.0) as usize, s.iter().map(|p| p[0]).fold(0.0, f32::max).min(W2 as f32 - 1.0) as usize);
                            let (y0, y1) = (s.iter().map(|p| p[1]).fold(f32::MAX, f32::min).max(0.0) as usize, s.iter().map(|p| p[1]).fold(0.0, f32::max).min(H2 as f32 - 1.0) as usize);
                            let iz = q.map(|(p, _)| 1.0 / p[2]);
                            for y in y0..=y1 { for x in x0..=x1 {
                                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                                let e = |a: usize, b: usize| ((s[b][0] - s[a][0]) * (py - s[a][1]) - (px - s[a][0]) * (s[b][1] - s[a][1])) / area;
                                let g = [e(1, 2), e(2, 0), e(0, 1)];
                                if g.iter().any(|v| *v < 0.0) { continue }
                                let zz = 1.0 / (0..3).map(|k| g[k] * iz[k]).sum::<f32>();
                                let k = y * W2 + x;
                                if area > 0.0 && zz >= rear[k].0 || area < 0.0 && zz > z[k] + 0.002 { continue }
                                let wt: [f32; 3] = std::array::from_fn(|j| (0..3).map(|k| g[k] * iz[k] * zz * q[k].1[j]).sum());
                                let uv: [f32; 2] = std::array::from_fn(|a| (0..3).map(|j| b.uv[t[j] as usize][a] * wt[j]).sum());
                                let l = b.tint[t[0] as usize][3];
                                let lod = (zz * SIDE as f32 / fl / ALL[l as usize].span()).log2();
                                let tx = tex.get(l, uv[0], uv[1], lod);
                                if pass == 0 && tx[3] < 0.5 { continue }
                                if area > 0.0 { rear[k] = (zz, l); if std::env::var("FACE").is_ok() && x == W2 / 2 && y % 20 == 0 { println!("изнанка {:?} глубина {zz:.2} углы {:.2?}", ALL[l as usize], [0, 1, 2].map(|i| { let p = b.pos[t[i] as usize]; [p[0] + o[0], p[1] + o[1], p[2] + o[2]] })) } continue }
                                let n = b.normal[t[0] as usize];
                                let wn = unit(cross(sub(b.pos[t[1] as usize], b.pos[t[0] as usize]), sub(b.pos[t[2] as usize], b.pos[t[0] as usize])));
                                let paint = [tx[0], tx[1], tx[2]];
                                if pass == 0 && (zz - z[k]).abs() < 0.0004 && zz < 14.0 {
                                    if dotv(wn, face[k].0) > 0.999 && (l != lay[k] || (0..3).any(|i| (paint[i] - face[k].1[i]).abs() > 0.06)) { foe[k] = if zz > z[k] { l } else { lay[k] } }
                                } else if pass == 0 && zz < z[k] { foe[k] = u8::MAX }
                                if zz > z[k] { continue }
                                if pass == 0 { face[k] = (wn, paint) }
                                let ti: [f32; 3] = std::array::from_fn(|a| (0..3).map(|j| b.tint[t[j] as usize][a] as f32 * wt[j]).sum());
                                let sky = ti[0] / 240.0; let lamp = ti[1] / 240.0; let corner = 0.28 + 0.72 * ti[2] / 255.0;
                                let deep = sky * sky * 0.55 + sky * 0.45;
                                let st = ((sky - 0.35) / 0.6).clamp(0.0, 1.0); let st = st * st * (3.0 - 2.0 * st);
                                let used = 1.75 + (1.0 - 1.75) * st;
                                let top = 0.5 + 0.5 * n[1];
                                let sh = 0.8 + 0.12 * n[0].abs() + 0.2 * top;
                                let a = (deep * corner * used * sh).max(0.03);
                                let warm = lamp * lamp * 0.9 * corner;
                                let col: V3 = std::array::from_fn(|i| tx[i].powf(2.2) * (a * 1.6 + warm * [1.0, 0.52, 0.2][i] * 2.0));
                                if pass == 0 { z[k] = zz; lay[k] = l; c[k] = col } else { let al = tx[3].min(0.35); c[k] = std::array::from_fn(|i| c[k][i] * (1.0 - al) + col[i] * al) }
                            } }
                        }
                    }
                }
            }
        }
    }
    let mut fights: HashMap<(u8, u8), (usize, V3)> = HashMap::new();
    for k in (0..W2 * H2).filter(|k| foe[*k] != u8::MAX) {
        let (px, py) = ((k % W2) as f32 + 0.5, (k / W2) as f32 + 0.5);
        let p = std::array::from_fn(|i| eye[i] + ((px - W2 as f32 / 2.0) / fl * r[i] + (H2 as f32 / 2.0 - py) / fl * u[i] + f[i]) * z[k]);
        fights.entry((lay[k].min(foe[k]), lay[k].max(foe[k]))).or_insert((0, p)).0 += 1;
    }
    let (mut holes, mut hole) = (0, [0.0; 3]);
    for y in (2..H2).step_by(5) { for x in (2..W2).step_by(5) {
        let k = y * W2 + x;
        let d: V3 = std::array::from_fn(|i| (x as f32 + 0.5 - W2 as f32 / 2.0) / fl * r[i] + (H2 as f32 / 2.0 - y as f32 - 0.5) / fl * u[i] + f[i]);
        let len = dotv(d, d).sqrt();
        let dn = d.map(|v| v / len);
        if let Some(h) = w.ray(eye, dn, 24.0, |b| full(b) && b != B::Log && b != B::Cloth && b != B::Metal) && z[k] * len > h.2 + 1.3 && !cols.get(&(h.0[0].div_euclid(S), h.0[2].div_euclid(S), t)).is_some_and(|c| c.1.carved(h.0)) {
            holes += 1;
            hole = std::array::from_fn(|i| eye[i] + dn[i] * h.2);
            if mark { for a in 0..3 { for b in 0..3 { c[(k + a * W2 + b).min(W2 * H2 - 1)] = [1.0, 0.0, 1.0] } } }
        }
    } }
    if mark { for (k, f) in foe.iter().enumerate() { if *f != u8::MAX { c[k] = [1.0, 0.9, 0.0] } } }
    let mut back: HashMap<u8, (usize, V3)> = HashMap::new();
    for k in 0..W2 * H2 {
        if rear[k].0 > z[k] - 0.04 || rear[k].0 > 9.0 { continue }
        let (px, py) = ((k % W2) as f32 + 0.5, (k / W2) as f32 + 0.5);
        let p = std::array::from_fn(|i| eye[i] + ((px - W2 as f32 / 2.0) / fl * r[i] + (H2 as f32 / 2.0 - py) / fl * u[i] + f[i]) * rear[k].0);
        back.entry(rear[k].1).or_insert((0, p)).0 += 1;
        if mark { c[k] = [0.0, 0.8, 1.0] }
    }
    let mut back: Vec<_> = back.into_iter().filter(|b| b.1.0 > 60).map(|(l, (n, p))| (n, l, p)).collect();
    back.sort_by_key(|b| std::cmp::Reverse(b.0));
    let mut lum: Vec<f32> = c.iter().map(|c| c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1).collect();
    lum.sort_by(|a, b| a.total_cmp(b));
    let mut fights: Vec<_> = fights.into_iter().filter(|f| f.1.0 > 25).map(|((a, b), (n, p))| (n, a, b, p)).collect();
    fights.sort_by_key(|f| std::cmp::Reverse(f.0));
    // Привыкание глаза: как автоэкспозиция, но не сильнее двух с половиной раз.
    let gain = (0.10 / lum[lum.len() / 2].max(1e-3)).clamp(0.8, 2.5);
    let img = c.iter().flat_map(|c| c.map(|v| { let v = v * gain; ((v / (1.0 + v * 0.6)).min(1.0).powf(1.0 / 2.2) * 255.0) as u8 })).collect();
    Out { img, holes, hole, back, fights, dark: lum[lum.len() / 2] }
}

/// Детали поверх блоков, которые игра вешает отдельно от сеток. Краски похожие, свет — под открытым небом.
fn hang(c: &citygen::City, at: [i32; 2], m: &mut [ChunkMesh; LEVELS]) {
    use citygen::Fitting;
    use std::f32::consts::{FRAC_PI_2, PI};
    for &(what, p, face) in c.fittings.iter().filter(|f| [f.1[0].div_euclid(S), f.1[2].div_euclid(S)] == at) {
        let turn = forms::Quat::from_rotation_y([PI, 0.0, -FRAC_PI_2, FRAC_PI_2][face as usize]);
        let kit = match what { Fitting::Sign => fit::sign(), Fitting::Btr => fit::btr(), Fitting::Truck => fit::truck(), _ => vec![] };
        for (mesh, ink, t) in kit {
            let layer = match ink { fit::Ink::Olive => L::Cloth, fit::Ink::Iron => L::Metal, fit::Ink::Tire => L::Tire, fit::Ink::Light => L::HeadLight, _ => L::Trim };
            for q in mesh.0 {
                let v = q.map(|v| { let v = turn.turn(t.go(v)); [v[0] + (p[0] - at[0] * S) as f32 + 0.5, v[1] + p[1] as f32, v[2] + (p[2] - at[1] * S) as f32 + 0.5] });
                let n = unit(cross(sub(v[1], v[0]), sub(v[2], v[0])));
                m[0].solid.quad(v, n, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [[240, 0, 220, layer as u8]; 4]);
            }
        }
    }
}

/// Столбы вокруг места. full — только ближние, с полной отделкой: их строят раньше дальних, иначе у другого снимка мебель останется грубой.
fn need(c: &citygen::City, marks: &Marks, cols: &mut Cols, at: [f32; 5], full: bool) {
    let w = &c.w;
    let here = ((at[0] as i32).div_euclid(S), (at[2] as i32).div_euclid(S));
    let t = tier(at[1] as i32);
    for a in -2..=2 { for b in -2..=2 {
        let k = (here.0 + a, here.1 + b, t);
        if !(0..NX / S).contains(&k.0) || !(0..NZ / S).contains(&k.1) || cols.contains_key(&k) { continue }
        let near = a.abs() <= 1 && b.abs() <= 1;
        if full && !near { continue }
        let cut = Region::cut(w, k.0 * S, k.1 * S).graded(c).with(&c.cars).marked(marks);
        let mut m = if std::env::var("PHONE").is_ok() { build(&cut, Detail::Fine, Trim::Big(Some(t)), false) } else { build(&cut, Detail::Fine, if near { Trim::Full(t) } else { Trim::Big(None) }, true) };
        hang(c, [k.0, k.1], &mut m);
        m.iter_mut().for_each(flat);
        cols.insert(k, (m, relief::Shell::new(&cut, true)));
    } }
}

/// Комнаты дома на этаже: клетка и поворот с самым широким видом, площадь, сколько мебели.
fn tour(c: &citygen::City, p: &citygen::Place, y: i32) -> Vec<([f32; 5], usize, usize)> {
    let w = &c.w;
    let open = |c: Cell| w.stand(c) && !matches!(w.get(c), B::Door | B::Locked | B::Boards | B::DoorOpen | B::Ladder);
    let mut seen: Set<Cell> = Set::default();
    let mut out = vec![];
    for x in p.r.x0 + 1..p.r.x1 { for z in p.r.z0 + 1..p.r.z1 {
        let s = [x, y, z];
        if !open(s) || seen.contains(&s) || !(y + 2..=y + FLOOR).any(|h| full(w.get([x, h, z]))) { continue }
        let mut room = vec![s]; seen.insert(s); let mut k = 0;
        while k < room.len() {
            let c = room[k]; k += 1;
            for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] { let n = [c[0] + d[0], y, c[2] + d[1]]; if p.r.has(n[0], n[2]) && open(n) && seen.insert(n) { room.push(n) } }
        }
        if room.len() < 3 { continue }
        let mut best = (f32::MIN, [0.0; 5]);
        for c in &room { for i in 0..16 {
            let yaw = i as f32 * std::f32::consts::TAU / 16.0;
            let mut s = 0.0;
            for k in -3..=3 { let a = yaw + k as f32 * 0.17; let e = [c[0] as f32 + 0.5, y as f32 + 1.6, c[2] as f32 + 0.5]; s += w.ray(e, [-a.sin(), 0.0, -a.cos()], 9.0, |b| full(b) || is_door(b)).map_or(9.0, |h| h.2); }
            if s > best.0 { best = (s, [c[0] as f32 + 0.5, y as f32, c[2] as f32 + 0.5, yaw, -0.22]) }
        } }
        let near: Set<Cell> = room.iter().flat_map(|c| TURNS.iter().map(|d| add(*c, *d))).filter(|c| shaped(w.get(*c)) && !is_door(w.get(*c)) && !pane(w.get(*c))).collect();
        // Подъезд и лестница пустыми не считаются, коридор без окна тоже.
        let wide = |f: &dyn Fn(B) -> bool| room.iter().any(|c| (0..FLOOR).any(|h| TURNS.iter().any(|d| f(w.get([c[0] + d[0], c[1] + h, c[2] + d[2]])))));
        let bare = near.is_empty() || near.len() * 12 <= room.len();
        let lived = wide(&pane) && !wide(&|b| matches!(b, B::Stair | B::Ladder));
        out.push((best.1, room.len(), if bare && !lived { usize::MAX } else { near.len() }));
    } }
    out
}

fn save(path: &str, imgs: &[Vec<u8>], cols: usize) {
    let rows = imgs.len().div_ceil(cols);
    let mut o = vec![0u8; W2 * cols * H2 * rows * 3];
    for (i, m) in imgs.iter().enumerate() { for y in 0..H2 { let d = ((i / cols * H2 + y) * W2 * cols + i % cols * W2) * 3; o[d..d + W2 * 3].copy_from_slice(&m[y * W2 * 3..(y + 1) * W2 * 3]) } }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), (W2 * cols) as u32, (H2 * rows) as u32);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&o).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut c = citygen::City::new(a[1].parse().unwrap());
    let mut list: Vec<([f32; 5], String)> = vec![];
    if a[0] == "doors" {
        // Верёвка с крыши и распахнутое окно появляются только в партии.
        let glass = c.w.blocks().find(|(p, b)| *b == B::Glass && p[1] == G + 2 && facade(c.w.get([p[0], G + 1, p[2]]))).map(|p| p.0);
        for h in 0..3 { if let Some(p) = glass && c.w.get([p[0], p[1] + h, p[2]]) == B::Glass { c.w.put(p[0], p[1] + h, p[2], B::Sash) } }
        let wall = c.w.blocks().find(|(p, b)| facade(*b) && p[1] == G + 7 && (1..7).all(|h| facade(c.w.get([p[0], G + h, p[2]])) && (0..5).all(|d| c.w.get([p[0] + 1 + d, G + h, p[2]]) == B::Air)) && c.w.get([p[0] + 1, G + 7, p[2]]) == B::Air).map(|p| p.0);
        if let Some(p) = wall { for y in G + 1..=G + 7 { c.w.put(p[0] + 1, y, p[2], B::Rope) } }
    }
    if a[0] == "cars" {
        // Площадка на месте города: по машине на каждые 24 клетки.
        c.w = World::empty();
        (c.cars, c.fittings) = (vec![], vec![]);
        for x in 0..320 { for z in 0..320 { for y in 0..=G { c.w.put(x, y, z, B::Asphalt) } } }
        for (n, q) in a[4..].iter().enumerate() {
            let (name, side) = q.split_once(':').unwrap();
            let model = citygen::MODELS.into_iter().chain([citygen::Model::Bus]).find(|m| format!("{m:?}") == name).expect("модель");
            let states: &[citygen::State] = if model == citygen::Model::Bus { &citygen::STATES[..1] } else { &citygen::STATES };
            for (k, &state) in states.iter().enumerate() {
                let car = citygen::Auto { at: [40 + k as i32 * 24, G + 1, 40 + n as i32 * 24], model, state, paint: (n * 6 + k) as u8 % citygen::PAINTS, along: true, flip: false, yaw: 0 };
                let (w, d) = car.size();
                let (cx, cz) = (car.at[0] as f32 + w as f32 / 2.0, car.at[2] as f32 + d as f32 / 2.0);
                let turn = side.parse::<f32>().unwrap().to_radians();
                let far = 1.3 + d as f32 * 0.62;
                list.push(([cx + turn.sin() * far, (G + 1) as f32, cz + turn.cos() * far, turn, -0.16], format!("{model:?} {state:?}")));
                car.cells().for_each(|(p, b)| c.w.put(p[0], p[1], p[2], b));
                c.cars.push(car);
            }
        }
    }
    if a[0] == "things" {
        // Площадка с перегородками: у каждой перегородки вещь из `home::pieces`, рядом её другие виды.
        c.w = World::empty();
        (c.cars, c.fittings) = (vec![], vec![]);
        for x in 0..420 { for z in 0..420 { for y in 0..=G { c.w.put(x, y, z, if y == G { B::Parquet } else { B::Concrete }) } } }
        for (n, q) in a[4..].iter().enumerate() {
            let (name, kinds) = q.split_once(':').unwrap_or((q, "1"));
            let b = home::pieces::ALL.into_iter().find(|b| format!("{b:?}") == name).expect("вещь");
            for k in 0..kinds.parse::<i32>().unwrap() {
                let (x, z) = (20 + k * 9 + n as i32 * 2, 20 + n as i32 * 8);
                (-2..=3).for_each(|d| (1..4).for_each(|h| c.w.put(x + d, G + h, z - 1, B::Wallpaper)));
                (0..=i32::from(home::pieces::wide(b))).for_each(|d| (1..=if b.high() { 2 } else { 1 }).for_each(|h| c.w.put(x + d, G + h, z, b)));
                let m = x as f32 + if home::pieces::wide(b) { 1.0 } else { 0.5 };
                let far = if b.high() { 3.0 } else { 2.3 };
                list.push(([m + 0.9, (G + 1) as f32, z as f32 + 0.4 + far, 0.38, if b.high() { -0.18 } else { -0.42 }], format!("{b:?} {k}")));
            }
        }
    }
    let w = &c.w;
    if a[0] == "dump" {
        let v: Vec<i32> = a[2].split(',').map(|v| v.parse().unwrap()).collect();
        let mut names: Vec<B> = vec![];
        for y in v[1] - 1..=v[1] + 3 { println!("y {y}, x от {}, z вниз от {}", v[0] - v[3], v[2] - v[3]); for z in v[2] - v[3]..=v[2] + v[3] { println!("{z} {}", (v[0] - v[3]..=v[0] + v[3]).map(|x| { let b = w.get([x, y, z]); if b == B::Air { return '.' } let i = names.iter().position(|n| *n == b).unwrap_or_else(|| { names.push(b); names.len() - 1 }); (if i < 26 { b'a' + i as u8 } else { b'A' + (i - 26) as u8 }) as char }).collect::<String>()) } }
        println!("{}", names.iter().enumerate().map(|(i, b)| format!("{}={b:?}", (if i < 26 { b'a' + i as u8 } else { b'A' + (i - 26) as u8 }) as char)).collect::<Vec<_>>().join(" "));
        return;
    }
    if a[0] == "empty" {
        // Комната с окном — от 9 клеток под крышей; пустая — не больше одной вещи на 12 клеток.
        let mut by: std::collections::BTreeMap<String, (usize, usize, Vec<String>)> = Default::default();
        for p in &c.places { for f in 0..p.floors.max(1) { for (at, n, m) in tour(&c, p, G + 1 + f * FLOOR) {
            if n < 9 || m == usize::MAX || indoors([at[0] as i32, at[1] as i32, at[2] as i32], &|c| w.get(c)).is_none() { continue }
            let word = p.name.split(',').next().unwrap().split('№').next().unwrap();
            let e = by.entry(format!("{:?} {word}", p.kind)).or_default();
            e.0 += 1;
            if m * 12 <= n { e.1 += 1; e.2.push(format!("{n}/{m} {:.1},{:.0},{:.1},{:.2},-0.22", at[0], at[1], at[2], at[3])) }
        } } }
        for (k, (n, e, l)) in by { if e > 0 { println!("{k}: пустых {e} из {n}: {}", l.iter().step_by(l.len().div_ceil(3)).cloned().collect::<Vec<_>>().join("; ")) } }
        return;
    }
    if a[0] == "parts" { c.cars.iter().for_each(|a| println!("{a:?}")); c.fittings.iter().for_each(|f| println!("{f:?}")); return }
    if a[0] == "times" { return times(w) }
    let tex = Tex(textures::all(SIDE));
    let mark = std::env::var("MARK").is_ok();
    let marks = searched::marks(&c, a[1].parse().unwrap());
    if a[0] == "scan" { return scan(&c, &marks, &tex, &a) }
    // tour СИД выход столбцов слово#номер:этаж ... | at СИД выход столбцов x,y,z,yaw,pitch ...
    if a[0] == "boxes" {
        let n: usize = a[4].parse().unwrap();
        for b in [B::Fridge, B::Cabinet, B::Wardrobe, B::MedBox, B::Shelf, B::Crate, B::Locker, B::Trunk] {
            // Перед ящиком должно быть место для съёмки.
            let spots: Vec<_> = c.boxes.iter().filter(|x| w.get(x.0) == b).filter_map(|x| {
                let k = facing(x.0, &|c| w.get(c)); let d = TURNS[k];
                let far = if b == B::Trunk { 3 } else { 2 };
                let y = x.0[1] - i32::from(b == B::MedBox);
                (1..=far).all(|i| (0..2).all(|h| w.get([x.0[0] + d[0] * i, y + h, x.0[2] + d[2] * i]) == B::Air)).then(|| {
                    let (l, side) = (far as f32 - 0.1, 0.55);
                    let e = [x.0[0] as f32 + 0.5 + d[0] as f32 * l + d[2] as f32 * side, y as f32, x.0[2] as f32 + 0.5 + d[2] as f32 * l - d[0] as f32 * side];
                    let (dx, dz) = (x.0[0] as f32 + 0.5 - e[0], x.0[2] as f32 + 0.5 - e[2]);
                    ([e[0], e[1], e[2], (-dx).atan2(-dz), if b == B::MedBox { -0.1 } else { -0.42 }], format!("{b:?} {:?} {:?}", x.0, x.1))
                })
            }).collect();
            for i in 0..n.min(spots.len()) { list.push(spots[(i * 2 + 1) * spots.len() / (n * 2)].clone()) }
        }
    }
    if a[0] == "doors" {
        let n: usize = a[4].parse().unwrap();
        let named: Vec<B> = a[5..].iter().map(|q| home::pieces::ALL.into_iter().find(|b| format!("{b:?}") == *q).expect("вещь")).collect();
        for b in if named.is_empty() { vec![B::Door, B::Locked, B::Steel, B::SteelLocked, B::Welded, B::Bricked, B::Prop, B::Mat, B::Mail, B::Remains, B::Puddle, B::Sash, B::Rope] } else { named } {
            let mut spots: Vec<([f32; 5], String)> = w.blocks().filter(|(p, k)| *k == b && w.get([p[0], p[1] - 1, p[2]]) != b).flat_map(|(p, _)| TURNS.map(|d| (p, d))).filter(|(p, d)| {
                let low = p[1] - i32::from(b == B::Sash);
                (1..=3).all(|i| { let q = [p[0] + d[0] * i, low, p[2] + d[2] * i]; w.stand(q) && (0..2).all(|h| matches!(w.get([q[0], q[1] + h, q[2]]), B::Air | B::Puddle | B::Mat)) })
            }).map(|(p, d)| {
                let low = p[1] - i32::from(b == B::Sash);
                let e = [p[0] as f32 + 0.5 + d[0] as f32 * 2.7 + d[2] as f32 * 0.4, low as f32, p[2] as f32 + 0.5 + d[2] as f32 * 2.7 - d[0] as f32 * 0.4];
                let (dx, dz) = (p[0] as f32 + 0.5 - e[0], p[2] as f32 + 0.5 - e[2]);
                ([e[0], e[1], e[2], (-dx).atan2(-dz), if matches!(b, B::Mat | B::Remains | B::Puddle) { -0.5 } else { -0.22 }], format!("{b:?} {p:?}"))
            }).collect();
            if spots.is_empty() { println!("нет места для {b:?}"); continue }
            spots.sort_by(|a, b| a.1.cmp(&b.1));
            for i in 0..n.min(spots.len()) { list.push(spots[(i * 2 + 1) * spots.len() / (n * 2)].clone()) }
        }
    }
    for q in a[4..].iter().filter(|_| !matches!(a[0].as_str(), "cars" | "boxes" | "doors" | "things")) {
        if a[0] == "at" { let v: Vec<f32> = q.split(',').map(|v| v.parse().unwrap()).collect(); list.push((v.try_into().unwrap(), q.clone())); continue }
        let (name, f) = q.split_once(':').unwrap(); let (name, n) = name.split_once('#').unwrap_or((name, "0"));
        let all: Vec<_> = c.places.iter().filter(|p| p.name.to_lowercase().contains(name) || format!("{:?}", p.kind) == name).collect();
        if all.is_empty() { println!("нет {name}"); continue }
        let p = all[n.parse::<usize>().unwrap() % all.len()];
        let y = G + 1 + f.parse::<i32>().unwrap() * FLOOR;
        let mut rooms = tour(&c, p, y); if rooms.is_empty() { rooms = tour(&c, p, y + 1) }
        for (v, n, m) in rooms { list.push((v, format!("{} эт {f} достаток {} клеток {n} мебели {}", p.name, c.wealth(p.r.x0, p.r.z0), m.min(999)))) }
    }
    let (mut cols, mut imgs) = (Cols::new(), vec![]);
    let imgs2 = Mutex::new(vec![]);
    for full in [true, false] { for (at, _) in &list { need(&c, &marks, &mut cols, *at, full) } }
    std::thread::scope(|s| { for t in 0..4 { let (list, cols, tex, imgs2) = (&list, &cols, &tex, &imgs2); s.spawn(move || for (i, (at, _)) in list.iter().enumerate().skip(t).step_by(4) { let o = render(w, cols, tex, *at, mark); imgs2.lock().unwrap().push((i, o)) }); } });
    let mut v = imgs2.into_inner().unwrap(); v.sort_by_key(|v| v.0);
    for (i, o) in v {
        let at = list[i].0;
        println!("{i} [{:.1},{:.1},{:.1},{:.2},{:.2}] {} дыр {} яркость {:.3} {}", at[0], at[1], at[2], at[3], at[4], list[i].1, o.holes, o.dark, o.fights.iter().take(4).map(|f| format!("спор {:?}/{:?} {} у {:.2?}; ", ALL[f.1 as usize], ALL[f.2 as usize], f.0, f.3)).chain(o.back.iter().take(6).map(|b| format!("изнанка {:?} {} у {:.2?}; ", ALL[b.1 as usize], b.0, b.2))).collect::<String>());
        imgs.push(o.img);
    }
    if a[2] != "-" { save(&a[2], &imgs, a[3].parse().unwrap()) }
}

/// Случайные комнаты города, каждая с четырёх поворотов: какие краски спорят, где дыры, какие комнаты пустые.
fn scan(c: &citygen::City, marks: &Marks, tex: &Tex, a: &[String]) {
    let want: usize = a[4].parse().unwrap();
    let mut rnd = Rng::new(std::env::var("PICK").map_or(1, |v| v.parse().unwrap()));
    let mut list = vec![];
    while list.len() < want {
        let p = &c.places[rnd.range(0, c.places.len() as i32) as usize];
        let f = rnd.range(0, p.floors.max(1));
        let mut rooms = tour(c, p, G + 1 + f * FLOOR);
        // STAIR=1 — только места у лестниц.
        if std::env::var("STAIR").is_ok() { rooms.retain(|(at, _, _)| (-3..=3).any(|a| (-3..=3).any(|b| c.w.get([at[0] as i32 + a, at[1] as i32, at[2] as i32 + b]) == B::Stair))) }
        if rooms.is_empty() { continue }
        for k in 0..3.min(rooms.len()) { let k = rnd.range(k as i32, rooms.len() as i32) as usize; let (at, n, m) = rooms[k]; if list.iter().any(|l: &([f32; 5], String)| l.0 == at) { continue } list.push((at, format!("{:?} {} эт {f} клеток {n} мебели {}", p.kind, p.name, m.min(999)))) }
    }
    let all = Mutex::new(vec![]);
    std::thread::scope(|s| { for t in 0..4 { let (list, all) = (&list, &all); s.spawn(move || for (i, (at, _)) in list.iter().enumerate().skip(t).step_by(4) {
        let mut cols = Cols::new();
        [true, false].into_iter().for_each(|full| need(c, marks, &mut cols, *at, full));
        for k in 0..4 { let mut at = *at; at[3] += k as f32 * std::f32::consts::FRAC_PI_2; let o = render(&c.w, &cols, tex, at, true); all.lock().unwrap().push((i, at, o)) }
    }); } });
    let mut all = all.into_inner().unwrap();
    all.sort_by_key(|v| (v.0, (v.1[3] * 100.0) as i32));
    let mut sum: HashMap<(u8, u8), (usize, usize, V3)> = HashMap::new();
    for (_, _, o) in &all { for (n, a, b, p) in &o.fights { let e = sum.entry((*a, *b)).or_insert((0, 0, *p)); e.0 += 1; if *n > e.1 { (e.1, e.2) = (*n, *p) } } }
    let mut sum: Vec<_> = sum.into_iter().collect();
    sum.sort_by_key(|s| std::cmp::Reverse((s.1.0, s.0)));
    println!("видов {}, со спором {}, с дырами {}", all.len(), all.iter().filter(|a| !a.2.fights.is_empty()).count(), all.iter().filter(|a| a.2.holes > 3).count());
    for ((a, b), (n, px, p)) in &sum { println!("спор {:?}/{:?}: видов {n}, до {px} точек, у {p:.2?}", ALL[*a as usize], ALL[*b as usize]) }
    let mut inside: HashMap<u8, (usize, usize, V3)> = HashMap::new();
    for (_, _, o) in &all { for (n, l, p) in &o.back { let e = inside.entry(*l).or_insert((0, 0, *p)); e.0 += 1; if *n > e.1 { (e.1, e.2) = (*n, *p) } } }
    let mut inside: Vec<_> = inside.into_iter().collect();
    inside.sort_by_key(|s| std::cmp::Reverse((s.1.0, s.0)));
    for (l, (n, px, p)) in &inside { println!("изнанка {:?}: видов {n}, до {px} точек, у {p:.2?}", ALL[*l as usize]) }
    all.sort_by_key(|(_, _, o)| std::cmp::Reverse(o.holes * 25 + o.back.iter().map(|f| f.0).sum::<usize>() + o.fights.iter().map(|f| f.0).sum::<usize>()));
    let n = 24.min(all.len());
    for (i, at, o) in &all[..n] { println!("[{:.1},{:.1},{:.1},{:.2},{:.2}] {} дыр {} у {:.1?} {:?} изнанка {:?}", at[0], at[1], at[2], at[3], at[4], list[*i].1, o.holes, o.hole, o.fights.iter().take(3).map(|f| (ALL[f.1 as usize], ALL[f.2 as usize], f.0)).collect::<Vec<_>>(), o.back.iter().take(3).map(|b| (ALL[b.1 as usize], b.0)).collect::<Vec<_>>()) }
    if a[2] != "-" { save(&a[2], &all[..n].iter().map(|a| a.2.img.clone()).collect::<Vec<_>>(), a[3].parse().unwrap()) }
}

fn times(w: &World) {
    let mut rows = vec![];
    for x in (0..NX).step_by(S as usize) { for z in (0..NZ).step_by(S as usize) {
        let mut ms = f32::MAX; let mut q = [0; 4]; let mut cut = f32::MAX;
        for _ in 0..3 {
            let t = std::time::Instant::now(); let r = Region::cut(w, x, z); cut = cut.min(t.elapsed().as_secs_f32() * 1e3);
            let t = std::time::Instant::now(); let m = build(&r, Detail::Fine, Trim::Full(2), true); ms = ms.min(t.elapsed().as_secs_f32() * 1e3);
            q = [0; 4]; for m in &m { for (k, b) in [&m.solid, &m.cut, &m.clear, &m.grass].iter().enumerate() { q[k] += b.quads() } }
        }
        rows.push((ms, cut, (x, z), q));
    } }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let n = rows.len() as f32;
    println!("столбов {n}: среднее {:.2} мс, копия {:.3} мс, граней {:.0} {:?}", rows.iter().map(|r| r.0).sum::<f32>() / n, rows.iter().map(|r| r.1).sum::<f32>() / n, rows.iter().map(|r| r.3.iter().sum::<usize>()).sum::<usize>() as f32 / n, (0..4).map(|k| rows.iter().map(|r| r.3[k]).sum::<usize>() / rows.len()).collect::<Vec<_>>());
    for r in &rows[..8] { println!("{r:?}") }
}
