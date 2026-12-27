//! Мебель вблизи: у каждого предмета несколько видов, выбор по комнате и по координатам.
//! Издали та же мебель лепится реже (`kit::Grade::Far`): очертания и краски те же, поэтому на подходе ничего не подменяется.
//! Простые бруски из `blocks::shape` остались только плиткам дальнего города.
use crate::blocks::{L, TURNS, add, braced, facing, full};
use crate::decor::{Style, Use, hash, paint::*};
use crate::kit::*;
use crate::taste::Look;
use std::f32::consts::TAU;
use world::*;

/// Кресла, пианино, печи и прочее, чего нельзя обыскать.
#[path = "pieces.rs"]
pub mod pieces;
#[path = "suite.rs"]
pub mod suite;
#[path = "cases.rs"]
pub mod cases;
#[path = "wet.rs"]
pub mod wet;
use suite::Dress;

/// Что видно по ящику, шкафу или полке.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    /// Не трогали.
    #[default]
    Shut,
    /// Обыскан, внутри пусто.
    Empty,
    /// Обыскан, но унесли не всё.
    Kept,
    /// Вынесен до игроков: открыт, внутри пусто, на полу мусор.
    Bare,
}

/// Как стоят дверцы одного шкафа.
#[derive(Clone, Copy)]
struct Doors {
    mark: Mark,
    /// Свободно ли перед шкафом: иначе дверцы только приоткрыты.
    room: bool,
    /// Есть ли перед ним пол, чтобы бросить мусор.
    floor: bool,
    h: u32,
}
impl Doors {
    /// На сколько выдвинут ящик комода, считая снизу: нижние дальше, чтобы сверху было видно каждый.
    fn pull(self, i: u32) -> f32 {
        if self.open() { [0.30, 0.20, 0.10][i as usize] * if self.room { 1.0 } else { 0.5 } } else { 0.0 }
    }
    fn open(self) -> bool {
        self.mark != Mark::Shut
    }
    /// Задняя сторона дверцы видна, только когда она открыта.
    fn back(self) -> u8 {
        if self.open() { 0 } else { BACK }
    }
    /// Передняя стенка закрытого шкафа сплошная, у открытого там проём.
    fn front(self) -> u8 {
        if self.open() { FRONT } else { 0 }
    }
    /// Повернуть следующие детали на петле в точке x, z. right — петля справа.
    fn swing(self, k: &mut Kit, x: f32, z: f32, right: bool) {
        if !self.open() {
            return;
        }
        let h = self.h >> if right { 5 } else { 11 } & 15;
        // Мародёры бросали дверцы как попало.
        let a = match (self.room, self.mark) {
            // Стул впритык: дверца не раскрыта, но темнота внутри видна и сбоку.
            (false, _) => 28.0,
            (_, Mark::Bare) => 48.0 + h as f32 * 2.6,
            _ => 74.0 + h as f32,
        };
        let (s, c) = f32::to_radians(a).sin_cos();
        k.hinge = Some([x, z, if right { -s } else { s }, c]);
    }
}

/// Рисуется ли блок здесь.
pub fn redone(b: B) -> bool {
    use B::*;
    b.thing() || matches!(b, Bed | Sofa | Table | Chair | Tv | Bath | Fridge | Cabinet | Wardrobe | MedBox | Shelf | Crate | Locker | Stove | Sink | Toilet | Stair | Prop | Mat | Mail | Remains | Rope)
}

/// Мебель в клетке. Кровать и ванна рисуются целиком из клетки изголовья, шкаф и холодильник — из нижней.
pub fn furnish(b: B, c: Cell, get: &impl Fn(Cell) -> B, room: Option<&Style>, mark: Mark, grade: Grade) -> Vec<Quad> {
    let kind = room.map_or(Use::Public, |r| r.kind);
    // Одно число на комнату, чтобы гарнитур был один, и своё у каждой вещи.
    let set = room.map_or(0, |r| r.key) >> 7;
    let own = hash(c, 41);
    let dress = Dress::new(room.and_then(|r| r.owner), set);
    let below = get(add(c, [0, -1, 0])) == b;
    let above = get(add(c, [0, 1, 0])) == b;
    if below && matches!(b, B::Fridge | B::Wardrobe | B::Shelf | B::Prop | B::Mail) {
        return vec![];
    }
    let mut k = Kit::graded(0, grade);
    match b {
        B::Bed => match lying(c, b, get) {
            Lie::Head(turn) => {
                k.turn = turn;
                let beside = |s: usize| {
                    let n = add(c, TURNS[(turn + s) % 4]);
                    matches!(lying(n, b, get), Lie::Head(t) if t == turn && get(n) == b)
                };
                // Рядом вторая половина двуспальной. У неё то же число, чтобы бельё сошлось.
                let twin = [beside(3), beside(1)];
                let h = if twin[0] { hash(add(c, TURNS[(turn + 3) % 4]), 41) } else { own };
                if !suite::bed(&mut k, &dress, twin, h) {
                    bed(&mut k, kind, own);
                }
            }
            Lie::Foot => {}
            Lie::Alone => {
                k.turn = own as usize & 3;
                k.soft([0.06, 0.0, 0.03], [0.94, 0.15, 0.97], 0.04, Ink::Tex(L::Sheet), DOWN);
                blanket(&mut k, (0.34, 0.96), 0.155, 0.12, Ink::Tex(cover(own)), own);
                pillow(&mut k, [0.5, 0.15, 0.18], [0.27, 0.10, 0.14], 0.0);
            }
        },
        B::Bath => match lying(c, b, get) {
            Lie::Head(turn) => {
                k.turn = turn;
                if !wet::bath(&mut k, &dress, own) {
                    bath(&mut k, 1.96, own);
                }
            }
            Lie::Foot => {}
            Lie::Alone => bath(&mut k, 0.98, own),
        },
        B::Sofa => sofa(&mut k, c, get, &dress),
        B::Table => table(&mut k, c, get, kind, &dress, own),
        B::Chair => {
            // Лицом к столу, если он рядом, иначе спиной к стене.
            k.turn = (0..4).find(|&k| matches!(get(add(c, TURNS[k])), B::Table | B::Desk | B::Piano)).unwrap_or_else(|| facing(c, get));
            // Стулья отодвинуты кто как.
            k.at = [((own >> 4 & 7) as f32 - 3.5) * 0.02, 0.0, ((own >> 7 & 7) as f32 - 3.5) * 0.02];
            if !suite::chair(&mut k, &dress, kind == Use::Kitchen) {
                chair(&mut k, kind, &dress);
            }
        }
        B::Stair => stair(&mut k, c, get),
        B::Prop => {
            k.turn = braced(c, get);
            wardrobe(&mut k, if above { 2.0 } else { 1.0 }, own, Doors { mark: Mark::Shut, room: false, floor: false, h: own });
        }
        B::Mat => {
            k.turn = braced(c, get);
            mat(&mut k, own);
        }
        B::Rope => rope(&mut k, c, get),
        b if b.thing() => pieces::draw(&mut k, b, c, get, &dress, own),
        _ => {
            k.turn = facing(c, get);
            let hi = if above { 2.0 } else { 1.0 };
            let front = add(c, TURNS[k.turn]);
            let clear = get(front) == B::Air;
            let o = Doors { mark, room: clear, floor: clear && full(get(add(front, [0, -1, 0]))), h: hash(c, 44) };
            match b {
                B::Tv => tv(&mut k, &dress, own),
                B::Fridge => fridge(&mut k, &dress, hi, own, o),
                B::Cabinet => {
                    let right = add(c, TURNS[(k.turn + 1) % 4]);
                    let left = add(c, TURNS[(k.turn + 3) % 4]);
                    let row = |c: Cell| matches!(get(c), B::Cabinet | B::Sink | B::Stove);
                    cabinet(&mut k, kind, &dress, own, row(left) || row(right), o);
                }
                B::Wardrobe => {
                    if !cases::wardrobe(&mut k, &dress, hi, own, o) {
                        wardrobe(&mut k, hi, own, o);
                    }
                }
                B::MedBox => medbox(&mut k, own, o),
                B::Shelf => shelf(&mut k, hi, kind, &dress, own, o),
                B::Crate => crate_box(&mut k, own, o),
                B::Locker => locker(&mut k, own, o),
                B::Stove => {
                    if !wet::stove(&mut k, &dress, own) {
                        stove(&mut k, set, own);
                    }
                }
                B::Sink => sink(&mut k, kind == Use::Kitchen || kind == Use::Living, &dress),
                B::Toilet => {
                    if !wet::toilet(&mut k, &dress) {
                        toilet(&mut k, own);
                    }
                }
                B::Mail => mail(&mut k, own, o),
                B::Remains => remains(&mut k, own, o),
                _ => {}
            }
        }
    }
    k.quads
}

/// Нутро открытого шкафа: задняя стенка, бока, дно и верх. Темнее, чем снаружи.
fn nook(k: &mut Kit, lo: V3, hi: V3, ink: Ink) {
    let from = k.quads.len();
    k.sheet([lo[0], lo[1]], [hi[0], hi[1]], lo[2], ink);
    for (x, n) in [(lo[0], 1.0), (hi[0], -1.0)] {
        k.flat([[x, lo[1], lo[2]], [x, lo[1], hi[2]], [x, hi[1], hi[2]], [x, hi[1], lo[2]]], [n, 0.0, 0.0], ink);
    }
    for (y, n) in [(lo[1], 1.0), (hi[1], -1.0)] {
        k.flat([[lo[0], y, lo[2]], [hi[0], y, lo[2]], [hi[0], y, hi[2]], [lo[0], y, hi[2]]], [0.0, n, 0.0], ink);
    }
    dim(k, from, 0.6);
}
/// Нутро открытого сверху ящика: дно и четыре стенки.
fn pit(k: &mut Kit, lo: V3, hi: V3, ink: Ink) {
    let from = k.quads.len();
    k.flat([[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], lo[1], hi[2]], [lo[0], lo[1], hi[2]]], [0.0, 1.0, 0.0], ink);
    k.sheet([lo[0], lo[1]], [hi[0], hi[1]], lo[2], ink);
    k.sheet_back([lo[0], lo[1]], [hi[0], hi[1]], hi[2], ink);
    for (x, n) in [(lo[0], 1.0), (hi[0], -1.0)] {
        k.flat([[x, lo[1], lo[2]], [x, lo[1], hi[2]], [x, hi[1], hi[2]], [x, hi[1], lo[2]]], [n, 0.0, 0.0], ink);
    }
    dim(k, from, 0.55);
}
/// Детали, начиная с from, в тени.
fn dim(k: &mut Kit, from: usize, gain: f32) {
    k.quads[from..].iter_mut().for_each(|q| q.gain = gain);
}
/// Передняя рама шкафа вокруг проёмов: x — края рамы и проёмов, y — низ, проёмы снизу вверх, верх.
fn frame(k: &mut Kit, x: [f32; 4], y: &[f32], z: f32, ink: Ink) {
    let (lo, hi) = (y[0], y[y.len() - 1]);
    k.sheet([x[0], lo], [x[1], hi], z, ink);
    k.sheet([x[2], lo], [x[3], hi], z, ink);
    for p in y.chunks(2) {
        k.sheet([x[1], p[0]], [x[2], p[1]], z, ink);
    }
}
/// Полка внутри шкафа.
fn plank(k: &mut Kit, x: [f32; 2], y: f32, z: [f32; 2], ink: Ink) {
    let from = k.quads.len();
    k.slab([x[0], y, z[0]], [x[1], y + 0.02, z[1]], ink, BACK | LEFT | RIGHT);
    dim(k, from, 0.8);
}
/// Выдвинутый ящик без передней стенки: дно, бока внутри и снаружи.
fn tray(k: &mut Kit, x: [f32; 2], y: [f32; 2], z: [f32; 2], ink: Ink) {
    pit(k, [x[0] + 0.015, y[0] + 0.012, z[0] + 0.004], [x[1] - 0.015, y[1], z[1]], ink);
    k.slab([x[0], y[0], z[0]], [x[1], y[1], z[1]], ink, TOP | FRONT);
}
/// То, что не влезло в сумку: коробка, бутылка и банка на полке.
fn goods(k: &mut Kit, x: [f32; 2], y: f32, z: f32, h: u32) {
    let w = x[1] - x[0];
    let at = |t: f32| x[0] + w * t;
    k.slab([at(0.06), y, z - 0.09], [at(0.06) + 0.17, y + 0.12, z + 0.06], Ink::Whole(L::Carton), DOWN | BACK);
    bottle(k, [at(0.06) + 0.25, y, z], Ink::Flat([GLASS, BOTTLE, AMBER][h as usize % 3]), 0.2);
    if w > 0.45 {
        for i in 0..2 {
            let x = at(0.9) - i as f32 * 0.1;
            k.lathe(x, z - i as f32 * 0.03, &[(0.036, y), (0.036, y + 0.09), (0.0, y + 0.09)], 8, Ink::Flat([TIN, RED, GREEN, MUSTARD][(h >> (3 + i)) as usize & 3]));
        }
    }
}
/// Мусор на полу перед вынесенным шкафом: бумага и пустая тара.
fn mess(k: &mut Kit, o: Doors) {
    if o.mark != Mark::Bare || !o.floor {
        return;
    }
    let h = o.h >> 3;
    for i in 0..3 {
        let g = hash([h as i32, i, 5], 9);
        let (x, z) = (0.12 + (g & 15) as f32 * 0.045, 1.1 + (g >> 4 & 15) as f32 * 0.035);
        let (s, c) = ((g >> 8 & 31) as f32 * 0.1).sin_cos();
        let y = 0.006 + i as f32 * 0.003;
        let p = [(-0.075, -0.1), (0.075, -0.1), (0.075, 0.1), (-0.075, 0.1)].map(|(a, b)| [x + a * c - b * s, y, z + a * s + b * c]);
        k.flat(p, [0.0, 1.0, 0.0], Ink::Flat([PAPER, CARD, PAPER][i as usize]));
    }
    let (x, z) = (0.25 + (h >> 12 & 7) as f32 * 0.06, 1.36);
    match h >> 9 & 3 {
        // Пустая бутылка и банка лежат на боку.
        0 => {
            k.cone([x, 0.036, z], [x + 0.17, 0.036, z + 0.05], 0.036, 0.036, 7, Ink::Flat(BOTTLE));
            k.cone([x + 0.17, 0.036, z + 0.05], [x + 0.25, 0.036, z + 0.073], 0.03, 0.013, 7, Ink::Flat(BOTTLE));
        }
        1 | 2 => {
            // Открытая коробка.
            pit(k, [x, 0.01, z - 0.13], [x + 0.3, 0.16, z + 0.09], Ink::Flat(CARD));
            k.slab([x - 0.004, 0.0, z - 0.134], [x + 0.304, 0.16, z + 0.094], Ink::Whole(L::Carton), TOP | DOWN);
        }
        _ => {}
    }
}

enum Lie {
    /// Изголовье и сколько четвертей поворота.
    Head(usize),
    Foot,
    Alone,
}
/// Предмет на две клетки: где у него изголовье. Оно у стены, если стена есть только с одного конца.
fn lying(c: Cell, b: B, get: &impl Fn(Cell) -> B) -> Lie {
    for (turn, d) in [(1, [1, 0, 0]), (0, [0, 0, 1])] {
        let at = |n: i32| [c[0] + d[0] * n, c[1], c[2] + d[2] * n];
        if get(at(1)) != b && get(at(-1)) != b {
            continue;
        }
        let before = (1..12).take_while(|n| get(at(-n)) == b).count() as i32;
        let first = before % 2 == 0;
        if first && get(at(1)) != b {
            return Lie::Alone;
        }
        let (a, e) = if first { (0, 1) } else { (-1, 0) };
        let flip = !full(get(at(a - 1))) && full(get(at(e + 1)));
        return if first != flip { Lie::Head(turn + if flip { 2 } else { 0 }) } else { Lie::Foot };
    }
    Lie::Alone
}

fn cover(h: u32) -> L {
    [L::Blanket, L::BlanketB, L::BlanketC][h as usize % 3]
}
/// Измятое покрывало от z.0 до z.1, свисает по бокам.
fn blanket(k: &mut Kit, z: (f32, f32), y: f32, drop: f32, ink: Ink, seed: u32) {
    let s = (seed & 63) as f32;
    let row = |i: usize| -> Vec<V3> {
        let t = i as f32 / 7.0;
        let z = z.0 + (z.1 - z.0) * t;
        let hem = drop * (0.85 + 0.15 * (t * 9.0 + s).sin());
        let top = |x: f32| y + 0.014 * (x * 11.0 + t * 4.0 + s).sin() * (t * 7.0 + s * 0.7).cos() + 0.02 * (-((x - 0.45 - 0.2 * (s * 1.3).sin()) * 6.0).powi(2)).exp();
        let mut v = vec![[0.012 + 0.008 * (t * 17.0 + s).sin(), y - hem, z], [0.018, y - 0.05, z], [0.05, y - 0.006, z]];
        v.extend([0.2, 0.36, 0.52, 0.68, 0.82].map(|x| [x, top(x), z]));
        v.extend([[0.95, y - 0.006, z], [0.982, y - 0.05, z], [0.988 - 0.008 * (t * 15.0 + s).sin(), y - hem, z]]);
        v
    };
    let rows: Vec<Vec<V3>> = (0..8).map(row).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 0.0]), ink);
}
/// Подушка: середина у, полуширина, полная высота, полудлина; tilt поднимает задний край.
fn pillow(k: &mut Kit, c: V3, r: V3, tilt: f32) {
    let rows: Vec<Vec<V3>> = (0..=6).map(|i| {
        let v = i as f32 / 3.0 - 1.0;
        (0..=6).map(|j| {
            let u = j as f32 / 3.0 - 1.0;
            let h = ((1.0 - u.powi(4)) * (1.0 - v.powi(4))).sqrt();
            // Уголки вытянуты, бока вогнуты.
            let (x, z) = (u * (1.0 - 0.08 * (1.0 - v * v)), v * (1.0 - 0.10 * (1.0 - u * u)));
            [c[0] + x * r[0], c[1] + r[1] * (0.12 + 0.88 * h) + tilt * (1.0 - v) * 0.5, c[2] + z * r[2]]
        }).collect()
    }).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 0.0]), Ink::Tex(L::Sheet));
    k.slab([c[0] - r[0] * 0.94, c[1], c[2] - r[2] * 0.92], [c[0] + r[0] * 0.94, c[1] + r[1] * 0.16, c[2] + r[2] * 0.92], Ink::Tex(L::Sheet), TOP | DOWN);
}

fn bed(k: &mut Kit, kind: Use, h: u32) {
    // В казарме все койки одной партии и заправлены одинаково.
    let army = kind == Use::Barrack;
    let h = if army { 1 << 6 } else { h };
    let form = if army || kind == Use::Ward { 1 } else { [0, 2, 0, 1, 2][h as usize % 5] };
    let ink = Ink::Tex(if army { L::Cloth } else { cover(h >> 3) });
    let top = match form {
        1 => 0.50,
        0 => 0.52,
        _ => 0.50,
    };
    match form {
        0 => {
            // Деревянная: высокая спинка с филёнкой, низкая в ногах.
            let w = Ink::Tex([L::Veneer, L::VeneerD, L::WoodD][(h >> 6) as usize % 3]);
            let pale = Ink::Side([L::VeneerD, L::Veneer, L::VeneerD][(h >> 6) as usize % 3]);
            for (z, y) in [(0.0, 1.02), (1.93, 0.66)] {
                for x in [0.02, 0.91] {
                    k.soft([x, 0.0, z], [x + 0.07, y, z + 0.07], 0.012, w, DOWN);
                }
                k.soft([0.08, y - 0.13, z + 0.01], [0.92, y - 0.04, z + 0.06], 0.012, w, LEFT | RIGHT);
                k.slab([0.08, 0.26, z + 0.022], [0.92, y - 0.12, z + 0.048], pale, TOP | LEFT | RIGHT);
            }
            for x in [0.03, 0.93] {
                k.soft([x, 0.2, 0.06], [x + 0.04, 0.36, 1.94], 0.01, w, FRONT | BACK);
            }
        }
        1 => {
            // Железная: гнутые дуги с прутьями и сетка.
            let w = Ink::Flat([WHITE, GREY, SKY][(h >> 6) as usize % 3]);
            for (z, y) in [(0.04, 0.98), (1.95, 0.74)] {
                let arc: Vec<V3> = (0..=8).map(|i| {
                    let (s, c) = (i as f32 / 8.0 * TAU * 0.5).sin_cos();
                    [0.5 - 0.44 * c.signum() * c.abs().powf(0.4), y - 0.16 + 0.16 * s.max(0.0).powf(0.6), z]
                }).collect();
                for x in [0.06, 0.94] {
                    k.rod([x, 0.0, z], [x, y - 0.16, z], 0.02, 6, w);
                }
                for p in arc.windows(2) {
                    k.rod(p[0], p[1], 0.02, 6, w);
                }
                k.rod([0.06, 0.4, z], [0.94, 0.4, z], 0.012, 5, w);
                for i in 1..6 {
                    let x = 0.06 + 0.88 * i as f32 / 6.0;
                    k.rod([x, 0.4, z], [x, y - 0.02, z], 0.008, 4, w);
                }
            }
            for x in [0.05, 0.91] {
                k.slab([x, 0.29, 0.05], [x + 0.04, 0.34, 1.94], w, FRONT | BACK);
            }
        }
        _ => {
            // Тахта: мягкая спинка на пуговицах, глухое основание.
            let w = Ink::Tex([L::Sofa, L::SofaB, L::SofaC][(h >> 6) as usize % 3]);
            k.soft([0.02, 0.06, 0.02], [0.98, 0.34, 1.96], 0.03, w, 0);
            for i in 0..3 {
                k.cushion([0.02 + 0.32 * i as f32, 0.30, 0.0], [0.34 + 0.32 * i as f32, 0.98, 0.10], 0.035, w, 0);
            }
            for (x, z) in [(0.06, 0.06), (0.88, 0.06), (0.06, 1.86), (0.88, 1.86)] {
                k.slab([x, 0.0, z], [x + 0.06, 0.07, z + 0.06], Ink::Flat(DARK), TOP | DOWN);
            }
        }
    }
    let end = if form == 0 { 1.92 } else { 1.93 };
    k.soft([0.05, 0.32, 0.09], [0.95, top - 0.015, end], 0.035, Ink::Tex(L::Sheet), 0);
    // Одеяло: расстелено, отвёрнуто или сползло к ногам.
    let from = [0.62, 0.80, 1.12][(h >> 9) as usize % 3];
    blanket(k, (from, end - 0.005), top + 0.012, if form == 1 { 0.24 } else { 0.17 }, ink, h >> 5);
    let roll: Vec<Vec<V3>> = (0..5).map(|i| {
        let (s, c) = ((i as f32 / 4.0 - 0.1) * TAU * 0.5).sin_cos();
        (0..=6).map(|j| {
            let x = j as f32 / 6.0;
            [0.015 + 0.97 * x, top - 0.01 + s * (0.055 + 0.01 * (x * 13.0 + h as f32 % 7.0).sin()), from + 0.05 - c * 0.075]
        }).collect()
    }).collect();
    k.skin(&roll, Out::To([0.0, 1.0, -0.2]), if h >> 12 & 1 == 0 { Ink::Tex(L::Sheet) } else { ink });
    pillow(k, [0.5 + ((h >> 13 & 7) as f32 - 3.5) * 0.012, top - 0.02, 0.33], [0.34, 0.14, 0.21], 0.06);
}

fn sofa(k: &mut Kit, c: Cell, get: &impl Fn(Cell) -> B, d: &Dress) {
    let set = d.set;
    let same = |d: Cell| get(add(c, d)) == B::Sofa;
    let along_x = same([1, 0, 0]) || same([-1, 0, 0]) || !(same([0, 0, 1]) || same([0, 0, -1]));
    let sides = if along_x { [0, 2] } else { [1, 3] };
    // Спинка у стены поперёк длины.
    k.turn = sides.into_iter().find(|&k| full(get(add(c, TURNS[(k + 2) % 4])))).unwrap_or(sides[0]);
    let right = TURNS[(k.turn + 1) % 4];
    let (r, l) = (!same(right), !same(right.map(|v| -v)));
    if suite::sofa(k, d, l, r, hash(c, 43)) {
        return;
    }
    let cloth = d.cloth;
    let wood = if d.look.is_some() { d.wood } else { Ink::Tex([L::VeneerD, L::Veneer][(set >> 2) as usize & 1]) };
    let form = (set >> 3) % 3;
    let (x0, x1) = (if l { 0.14 } else { 0.0 }, if r { 0.86 } else { 1.0 });
    let own = hash(c, 43);
    match form {
        0 => {
            // Мягкий: пухлые подушки и валики подлокотников.
            k.slab([if l { 0.02 } else { 0.0 }, 0.09, 0.08], [if r { 0.98 } else { 1.0 }, 0.27, 0.90], cloth, if r { 0 } else { RIGHT } | if l { 0 } else { LEFT });
            k.cushion([x0 + 0.005, 0.25, 0.22], [x1 - 0.005, 0.45, 0.94], 0.055, cloth, DOWN);
            let back = |y: f32, z: f32| vec![[x0 + 0.005, y, z], [x0 + 0.05, y, z + 0.03], [0.5, y, z + 0.055], [x1 - 0.05, y, z + 0.03], [x1 - 0.005, y, z]];
            k.skin(&[back(0.40, 0.27), back(0.56, 0.30), back(0.78, 0.24), back(0.90, 0.13), back(0.90, 0.02)], Out::To([0.0, 0.5, 1.0]), cloth);
            k.slab([x0, 0.27, 0.0], [x1, 0.88, 0.14], cloth, FRONT | TOP);
            for (on, a) in [(l, 0.0), (r, 0.86)] {
                if on {
                    k.soft([a, 0.06, 0.02], [a + 0.14, 0.56, 0.92], 0.02, cloth, TOP | DOWN);
                    k.rod([a + 0.07, 0.57, 0.02], [a + 0.07, 0.57, 0.93], 0.085, 10, cloth);
                    k.at = [0.0; 3];
                    disc_z(k, [a + 0.07, 0.57, 0.93], 0.085, wood);
                }
            }
        }
        1 => {
            // Лёгкий, с деревянными подлокотниками, на ножках.
            k.soft([0.0, 0.22, 0.08], [1.0, 0.29, 0.88], 0.01, wood, if r { 0 } else { RIGHT } | if l { 0 } else { LEFT });
            k.cushion([x0.min(0.1) + 0.005, 0.28, 0.18], [x1.max(0.9) - 0.005, 0.42, 0.92], 0.035, cloth, DOWN);
            k.cushion([x0.min(0.1) + 0.005, 0.38, 0.05], [x1.max(0.9) - 0.005, 0.86, 0.21], 0.04, cloth, 0);
            for (on, a) in [(l, 0.02), (r, 0.92)] {
                if on {
                    k.soft([a, 0.56, 0.06], [a + 0.06, 0.60, 0.92], 0.012, wood, 0);
                    for z in [0.1, 0.82] {
                        k.slab([a + 0.012, 0.0, z], [a + 0.05, 0.57, z + 0.045], wood, TOP | DOWN);
                    }
                }
            }
        }
        _ => {
            // Диван-книжка: ровная спинка, строчка, ящик под сиденьем.
            k.slab([if l { 0.02 } else { 0.0 }, 0.05, 0.08], [if r { 0.98 } else { 1.0 }, 0.26, 0.86], wood, if r { 0 } else { RIGHT } | if l { 0 } else { LEFT });
            k.cushion([0.004, 0.26, 0.16], [0.996, 0.44, 0.94], 0.03, cloth, DOWN);
            k.cushion([0.004, 0.38, 0.03], [0.996, 0.92, 0.20], 0.03, cloth, 0);
            for (on, a) in [(l, 0.0), (r, 0.88)] {
                if on {
                    k.soft([a, 0.04, 0.03], [a + 0.12, 0.58, 0.95], 0.03, cloth, DOWN);
                }
            }
        }
    }
    if own.is_multiple_of(3) {
        // Подушка, прислонённая к спинке.
        let x = 0.36 + (own >> 4 & 7) as f32 * 0.04;
        let ink = Ink::Flat([MUSTARD, TEAL, BRICK, CREAM][(own >> 7) as usize & 3]);
        if k.fine {
            // Пухлая, уголки вытянуты, бока вогнуты, чехол из ткани.
            let rows: Vec<Vec<V3>> = (0..=8).map(|i| (0..=8).map(|j| {
                let (u, v) = (j as f32 / 4.0 - 1.0, i as f32 / 4.0 - 1.0);
                let h = ((1.0 - u.powi(4)) * (1.0 - v.powi(4))).sqrt();
                let (a, b) = (u * (1.0 - 0.09 * (1.0 - v * v)), v * (1.0 - 0.09 * (1.0 - u * u)));
                [x + a * 0.20 + b * 0.03, 0.61 + b * 0.19 - a * 0.03, 0.335 - b * 0.06 + h * 0.10]
            }).collect()).collect();
            k.skin(&rows, Out::To([0.0, 0.0, 1.0]), Ink::Tex(cover(own >> 7)));
            let back: Vec<Vec<V3>> = rows.iter().map(|r| r.iter().map(|p| [p[0], p[1], 0.335 - (p[1] - 0.61) * 0.31]).collect()).collect();
            k.skin(&back, Out::To([0.0, 0.0, -1.0]), Ink::Tex(cover(own >> 7)));
            return;
        }
        let rows: Vec<Vec<V3>> = (0..=4).map(|i| (0..=4).map(|j| {
            let (u, v) = (j as f32 / 2.0 - 1.0, i as f32 / 2.0 - 1.0);
            let h = (1.0 - u.powi(4)) * (1.0 - v.powi(4));
            [x + u * 0.19, 0.61 + v * 0.18, 0.37 - v * 0.05 + h * 0.07]
        }).collect()).collect();
        k.skin(&rows, Out::To([0.0, 0.0, 1.0]), ink);
        k.flat([[x - 0.19, 0.79, 0.32], [x + 0.19, 0.79, 0.32], [x + 0.17, 0.79, 0.26], [x - 0.17, 0.79, 0.26]], [0.0, 1.0, 0.0], ink);
    }
}
/// Кружок лицом к z = 1.
fn disc_z(k: &mut Kit, c: V3, r: f32, ink: Ink) {
    let at = |i: usize| {
        let (s, q) = (i as f32 / 10.0 * TAU).sin_cos();
        [c[0] + q * r, c[1] + s * r, c[2]]
    };
    for i in (0..10).step_by(2) {
        k.put([c, at(i), at(i + 1), at(i + 2)], [[0.0, 0.0, 1.0]; 4], ink);
    }
}

fn table(k: &mut Kit, c: Cell, get: &impl Fn(Cell) -> B, kind: Use, dress: &Dress, own: u32) {
    let set = dress.set;
    let link: [bool; 4] = std::array::from_fn(|i| get(add(c, TURNS[i])) == B::Table);
    let lone = !link.contains(&true);
    // Стол у дивана, за которым никто не сидит, — журнальный.
    let near = |b: B, far: i32| TURNS.iter().any(|d| (1..=far).any(|n| get([c[0] + d[0] * n, c[1], c[2] + d[2] * n]) == b));
    let coffee = dress.look.is_some() && kind == Use::Living && lone && near(B::Sofa, 2) && !near(B::Chair, 1);
    if let Some(y) = suite::table(k, dress, link, coffee, own) {
        serve(k, c, kind, y);
        return;
    }
    let form = if matches!(kind, Use::Class | Use::Public | Use::Ward | Use::Barrack) { 3 } else { [0, 1, 2, 1, 0][set as usize % 5] };
    // Край стола заходит вплотную к соседнему: составные столы сходятся.
    let (z1, x1, z0, x0) = (if link[0] { 1.0 } else { 0.96 }, if link[1] { 1.0 } else { 0.97 }, if link[2] { 0.0 } else { 0.04 }, if link[3] { 0.0 } else { 0.03 });
    let wood = if dress.look.is_some() { dress.wood } else { Ink::Tex([L::WoodD, L::Veneer, L::VeneerD][(set >> 3) as usize % 3]) };
    let top = 0.76;
    if form == 2 && lone {
        // Круглый на точёной ноге.
        k.lathe(0.5, 0.5, &[(0.44, 0.71), (0.48, 0.725), (0.48, 0.75), (0.465, 0.76), (0.0, 0.76)], 18, wood);
        k.lathe(0.5, 0.5, &[(0.05, 0.08), (0.075, 0.2), (0.04, 0.34), (0.07, 0.5), (0.045, 0.62), (0.12, 0.71)], 10, wood);
        for i in 0..3 {
            let (s, q) = ((i as f32 / 3.0 + 0.1) * TAU).sin_cos();
            k.cone([0.5 + q * 0.04, 0.17, 0.5 + s * 0.04], [0.5 + q * 0.34, 0.02, 0.5 + s * 0.34], 0.035, 0.022, 6, wood);
        }
    } else if form == 3 {
        // Казённый: столешница под светлый шпон на трубчатых ногах.
        let steel = Ink::Flat([GREY, DARK, SKY][set as usize % 3]);
        k.soft([x0, 0.735, z0 + 0.04], [x1, top, z1 - 0.04], 0.008, Ink::Side(L::Veneer), 0);
        for x in [0.12, 0.88] {
            k.rod([x, 0.0, 0.2], [x, 0.735, 0.2], 0.016, 6, steel);
            k.rod([x, 0.0, 0.8], [x, 0.735, 0.8], 0.016, 6, steel);
            k.rod([x, 0.12, 0.2], [x, 0.12, 0.8], 0.013, 6, steel);
        }
        k.slab([0.12, 0.42, 0.19], [0.88, 0.7, 0.205], Ink::Tex(L::Veneer), 0);
    } else {
        k.soft([x0, 0.725, z0], [x1, top, z1], if k.fine { 0.012 } else { 0.01 }, wood, 0);
        k.slab([x0 + 0.07, 0.63, z0 + 0.07], [x1 - 0.07, 0.725, z1 - 0.07], wood, TOP);
        for (x, z, a, b) in [(0.10, 0.10, 3, 2), (0.90, 0.10, 1, 2), (0.10, 0.90, 3, 0), (0.90, 0.90, 1, 0)] {
            if link[a] || link[b] {
                continue;
            }
            k.slab([x - 0.04, 0.5, z - 0.04], [x + 0.04, 0.725, z + 0.04], wood, TOP);
            if k.fine {
                // Точёная ножка: пятка, перехваты, пояски.
                k.lathe(x, z, &[(0.017, 0.0), (0.021, 0.015), (0.025, 0.05), (0.018, 0.075), (0.018, 0.085), (0.026, 0.10), (0.026, 0.115), (0.019, 0.13), (0.024, 0.20), (0.034, 0.36), (0.037, 0.41), (0.033, 0.445), (0.024, 0.46), (0.024, 0.468), (0.035, 0.48), (0.035, 0.50)], 14, wood);
            } else {
                k.lathe(x, z, &[(0.022, 0.0), (0.03, 0.12), (0.022, 0.18), (0.038, 0.42), (0.03, 0.5)], 7, wood);
            }
        }
        let cloth = Ink::Tex([L::DrapeB, L::Sheet, L::BlanketB, L::DrapeA][(set >> 5) as usize & 3]);
        if k.fine && lone && form == 0 {
            // Ящик для ложек.
            k.slab([0.30, 0.645, 0.885], [0.70, 0.715, 0.900], wood, BACK);
            k.lathe(0.5, 0.905, &[(0.011, 0.672), (0.013, 0.68), (0.011, 0.688), (0.0, 0.69)], 10, Ink::Flat(BRASS));
        }
        if form == 1 && lone && k.fine {
            tablecloth(k, top, set, cloth);
        } else if form == 1 && lone {
            // Скатерть с фестонами по краю.
            k.put([[0.01, top + 0.006, 0.99], [0.99, top + 0.006, 0.99], [0.99, top + 0.006, 0.01], [0.01, top + 0.006, 0.01]], [[0.0, 1.0, 0.0]; 4], cloth);
            let rim = |t: f32| -> V3 {
                let (i, f) = ((t as usize) & 3, t.fract());
                let v = 0.01 + 0.98 * f;
                [[v, 0.0, 0.99], [0.99, 0.0, 1.0 - v], [1.0 - v, 0.0, 0.01], [0.01, 0.0, v]][i]
            };
            let row = |y: f32, out: f32| -> Vec<V3> {
                (0..=24).map(|i| {
                    let p = rim(i as f32 / 6.0);
                    let g = if i % 2 == 0 { out } else { 0.0 };
                    let deep = if i % 6 == 0 { 0.05 } else { 0.0 };
                    [p[0] + (p[0] - 0.5) * g, y - if y < top { deep } else { 0.0 }, p[2] + (p[2] - 0.5) * g]
                }).collect()
            };
            k.skin(&[row(top + 0.006, 0.0), row(top - 0.10, 0.03), row(top - 0.22, 0.045)], Out::From([0.5, 0.6, 0.5]), cloth);
        }
    }
    let y = if form == 1 && lone { top + 0.006 } else { top };
    serve(k, c, kind, y);
}
/// Что осталось на столе.
fn serve(k: &mut Kit, c: Cell, kind: Use, y: f32) {
    let list: &[u8] = match kind {
        Use::Class | Use::Ward | Use::Public => &[0, 1, 1, 2, 0, 0],
        Use::Kitchen => &[3, 4, 5, 6, 3, 5, 7, 0],
        _ => &[0, 3, 1, 5, 2, 8, 4, 0, 6],
    };
    for (i, (x, z)) in [(0.28, 0.30), (0.70, 0.34), (0.34, 0.72), (0.72, 0.70)].into_iter().enumerate() {
        let h = hash(c, 50 + i as u32);
        stuff(k, list[h as usize % list.len()], [x + (h >> 8 & 7) as f32 * 0.012 - 0.04, y, z + (h >> 11 & 7) as f32 * 0.012 - 0.04], h >> 14);
    }
}

/// Мелочь на столе или комоде: 0 — пусто.
fn stuff(k: &mut Kit, what: u8, p: V3, h: u32) {
    let [x, y, z] = p;
    match what {
        1 => {
            // Стопка книг, верхняя сдвинута.
            let mut b = y;
            for i in 0..1 + h as usize % 3 {
                let (d, t) = ((h >> (i * 3) & 7) as f32 * 0.006, 0.022 + (h >> (i * 2) & 3) as f32 * 0.007);
                let ink = Ink::Flat([WINE, NAVY, GREEN, BRICK, BROWN, TEAL, MUSTARD][(h as usize / 5 + i * 3) % 7]);
                k.slab([x - 0.08 + d, b, z - 0.11], [x + 0.08 + d, b + t, z + 0.11], ink, DOWN | FRONT);
                k.slab([x - 0.076 + d, b + 0.004, z - 0.10], [x + 0.072 + d, b + t - 0.004, z + 0.106], Ink::Flat(PAPER), TOP | DOWN | BACK | LEFT | RIGHT);
                b += t;
            }
        }
        2 => {
            // Раскрытая тетрадь.
            let ink = Ink::Flat(PAPER);
            k.flat([[x - 0.15, y + 0.006, z - 0.1], [x, y + 0.014, z - 0.1], [x, y + 0.014, z + 0.1], [x - 0.15, y + 0.006, z + 0.1]], [0.0, 1.0, 0.0], ink);
            k.flat([[x, y + 0.014, z - 0.1], [x + 0.15, y + 0.006, z - 0.1], [x + 0.15, y + 0.006, z + 0.1], [x, y + 0.014, z + 0.1]], [0.0, 1.0, 0.0], ink);
            k.rod([x + 0.03, y + 0.02, z - 0.04], [x + 0.13, y + 0.014, z + 0.05], 0.004, 4, Ink::Flat(BLUE));
        }
        3 => {
            // Кружка.
            let ink = Ink::Flat([WHITE, SKY, RED, CREAM][h as usize & 3]);
            k.lathe(x, z, &[(0.034, y), (0.038, y + 0.01), (0.038, y + 0.085), (0.032, y + 0.085)], 9, ink);
            k.disc([x, y + 0.07, z], 0.034, 8, true, Ink::Flat(DARK));
            for (a, b) in [([0.036, 0.07, 0.0], [0.062, 0.062, 0.0]), ([0.062, 0.062, 0.0], [0.06, 0.03, 0.0]), ([0.06, 0.03, 0.0], [0.036, 0.02, 0.0])] {
                k.rod([x + a[0], y + a[1], z], [x + b[0], y + b[1], z], 0.005, 4, ink);
            }
        }
        4 => {
            // Тарелка с ложкой.
            k.lathe(x, z, &[(0.05, y), (0.1, y + 0.018), (0.095, y + 0.02), (0.055, y + 0.006), (0.0, y + 0.006)], 12, Ink::Flat(WHITE));
            k.rod([x - 0.02, y + 0.012, z - 0.03], [x + 0.11, y + 0.026, z + 0.05], 0.005, 4, Ink::Flat(CHROME));
        }
        5 => bottle(k, p, Ink::Flat([BOTTLE, AMBER, GLASS][h as usize % 3]), 0.26 + (h >> 3 & 3) as f32 * 0.015),
        6 => {
            // Пустая консервная банка с отогнутой крышкой.
            k.lathe(x, z, &[(0.037, y), (0.037, y + 0.09), (0.034, y + 0.09), (0.034, y + 0.03)], 9, Ink::Flat(TIN));
            k.disc([x, y + 0.03, z], 0.034, 8, true, Ink::Flat(BROWN));
            k.flat([[x - 0.025, y + 0.09, z - 0.034], [x + 0.025, y + 0.09, z - 0.034], [x + 0.022, y + 0.145, z - 0.055], [x - 0.022, y + 0.145, z - 0.055]], [0.0, 0.3, 1.0], Ink::Flat(TIN));
        }
        7 => {
            // Хлебница.
            k.soft([x - 0.15, y, z - 0.1], [x + 0.15, y + 0.15, z + 0.1], 0.035, Ink::Tex(L::Veneer), DOWN);
            k.rod([x - 0.03, y + 0.06, z + 0.11], [x + 0.03, y + 0.06, z + 0.11], 0.007, 5, Ink::Flat(BRASS));
        }
        8 => {
            // Ваза с засохшей веткой.
            k.lathe(x, z, &[(0.03, y), (0.055, y + 0.06), (0.028, y + 0.15), (0.04, y + 0.19)], 9, Ink::Flat([TEAL, WHITE, BRICK][h as usize % 3]));
            for i in 0..5 {
                let (s, c) = ((i as f32 * 1.3 + (h & 7) as f32) * 1.1).sin_cos();
                let t = 0.05 + i as f32 * 0.008;
                k.rod([x, y + 0.16, z], [x + c * t, y + 0.34 + 0.02 * (i % 3) as f32, z + s * t], 0.003, 3, Ink::Flat(BROWN));
            }
        }
        9 => {
            // Кастрюля с крышкой.
            let ink = Ink::Flat([TIN, WHITE, RED, GREEN][h as usize & 3]);
            k.lathe(x, z, &[(0.10, y), (0.105, y + 0.02), (0.105, y + 0.13), (0.112, y + 0.135)], 12, ink);
            k.lathe(x, z, &[(0.112, y + 0.135), (0.08, y + 0.155), (0.015, y + 0.165), (0.02, y + 0.19), (0.0, y + 0.195)], 12, ink);
            for s in [-1.0, 1.0] {
                k.rod([x + s * 0.10, y + 0.1, z - 0.03], [x + s * 0.135, y + 0.1, z], 0.007, 4, Ink::Flat(BLACK));
                k.rod([x + s * 0.135, y + 0.1, z], [x + s * 0.10, y + 0.1, z + 0.03], 0.007, 4, Ink::Flat(BLACK));
            }
        }
        10 => {
            // Чайник.
            let ink = Ink::Flat([RED, SKY, WHITE, TEAL][h as usize & 3]);
            k.lathe(x, z, &[(0.09, y), (0.10, y + 0.03), (0.09, y + 0.10), (0.05, y + 0.145), (0.012, y + 0.15), (0.016, y + 0.17), (0.0, y + 0.175)], 12, ink);
            k.cone([x + 0.07, y + 0.06, z], [x + 0.15, y + 0.13, z], 0.024, 0.012, 6, ink);
            k.rod([x - 0.075, y + 0.11, z], [x - 0.05, y + 0.21, z], 0.007, 4, Ink::Flat(BLACK));
            k.rod([x - 0.05, y + 0.21, z], [x + 0.05, y + 0.21, z], 0.010, 5, Ink::Flat(BLACK));
            k.rod([x + 0.05, y + 0.21, z], [x + 0.075, y + 0.11, z], 0.007, 4, Ink::Flat(BLACK));
        }
        11 => {
            // Фотография в рамке на подставке.
            let q = |a: f32, b: f32, d: f32| [x + a, y + b, z - b * 0.25 + d];
            k.flat([q(-0.075, 0.0, 0.0), q(0.075, 0.0, 0.0), q(0.075, 0.2, 0.0), q(-0.075, 0.2, 0.0)], [0.0, 0.2, 1.0], Ink::Flat(BRASS));
            k.put([q(-0.06, 0.015, 0.003), q(0.06, 0.015, 0.003), q(0.06, 0.185, 0.003), q(-0.06, 0.185, 0.003)], [[0.0, 0.24, 0.97]; 4], Ink::Art(if h & 1 == 0 { 3 } else { 5 }));
            k.flat([q(-0.075, 0.0, -0.004), q(0.075, 0.0, -0.004), q(0.075, 0.2, -0.004), q(-0.075, 0.2, -0.004)], [0.0, -0.2, -1.0], Ink::Flat(CARD));
        }
        12 => {
            // Приёмник.
            k.soft([x - 0.17, y, z - 0.07], [x + 0.17, y + 0.2, z + 0.07], 0.018, Ink::Side(L::VeneerD), DOWN);
            k.sheet([x - 0.15, y + 0.025], [x + 0.04, y + 0.175], z + 0.071, Ink::Flat(MUSTARD));
            k.sheet([x + 0.055, y + 0.10], [x + 0.155, y + 0.17], z + 0.071, Ink::Flat(PAPER));
            for a in [0.075, 0.135] {
                k.rod([x + a, y + 0.055, z + 0.07], [x + a, y + 0.055, z + 0.09], 0.017, 8, Ink::Flat(BLACK));
                k.sheet([x + a - 0.012, y + 0.043], [x + a + 0.012, y + 0.067], z + 0.09, Ink::Flat(BRASS));
            }
        }
        _ => {}
    }
}
fn bottle(k: &mut Kit, [x, y, z]: V3, ink: Ink, h: f32) {
    k.lathe(x, z, &[(0.034, y), (0.037, y + 0.01), (0.037, y + h * 0.6), (0.014, y + h * 0.78), (0.013, y + h), (0.0, y + h)], 8, ink);
    k.lathe(x, z, &[(0.0378, y + h * 0.2), (0.0378, y + h * 0.48)], 8, Ink::Flat(PAPER));
}

fn chair(k: &mut Kit, kind: Use, d: &Dress) {
    let set = d.set;
    let form = match kind {
        Use::Class | Use::Public | Use::Ward | Use::Barrack | Use::Stairs => 2,
        Use::Kitchen => [3, 0, 3, 1][set as usize & 3],
        _ => [0, 1, 0][set as usize % 3],
    };
    let (wood, cloth) = if d.look.is_some() { (d.wood, d.cloth) } else { (Ink::Tex([L::WoodD, L::Veneer, L::VeneerD][(set >> 3) as usize % 3]), Ink::Tex([L::Sofa, L::SofaB, L::SofaC][(set >> 5) as usize % 3])) };
    match form {
        0 => {
            // Столовый: мягкое сиденье, спинка с планками.
            k.soft([0.27, 0.40, 0.26], [0.73, 0.45, 0.75], 0.012, wood, 0);
            k.soft([0.285, 0.44, 0.29], [0.715, 0.49, 0.74], 0.022, cloth, DOWN);
            for x in [0.29, 0.71] {
                k.cone([x, 0.0, 0.70], [x, 0.41, 0.72], 0.015, 0.023, 6, wood);
                k.rod([x, 0.0, 0.24], [x, 0.45, 0.28], 0.02, 6, wood);
                k.rod([x, 0.45, 0.28], [x, 0.96, 0.20], 0.02, 6, wood);
                k.rod([x, 0.2, 0.26], [x, 0.2, 0.71], 0.010, 5, wood);
            }
            for (y, h) in [(0.60, 0.05), (0.72, 0.05), (0.86, 0.11)] {
                let z = 0.28 - (y - 0.45) * 0.157;
                k.soft([0.30, y, z - 0.012], [0.70, y + h, z + 0.012], 0.006, wood, LEFT | RIGHT);
            }
        }
        1 => {
            // Венский: круглое сиденье и гнутая спинка.
            k.lathe(0.5, 0.52, &[(0.20, 0.42), (0.225, 0.435), (0.225, 0.455), (0.20, 0.47), (0.0, 0.462)], 14, wood);
            for (x, z) in [(0.34, 0.68), (0.66, 0.68), (0.33, 0.33), (0.67, 0.33)] {
                k.cone([0.5 + (x - 0.5) * 1.25, 0.0, 0.5 + (z - 0.5) * 1.25], [x, 0.44, z], 0.013, 0.019, 6, wood);
            }
            for (w, y) in [(0.19, 0.94), (0.10, 0.80)] {
                let p: Vec<V3> = (0..=8).map(|i| {
                    let (s, c) = (i as f32 / 8.0 * TAU * 0.5).sin_cos();
                    let h = 0.46 + (y - 0.46) * s.max(0.0).powf(0.55);
                    [0.5 - w * c.signum() * c.abs().powf(0.5), h, 0.33 - (h - 0.46) * 0.2]
                }).collect();
                for q in p.windows(2) {
                    k.rod(q[0], q[1], 0.013, 6, wood);
                }
            }
            k.lathe(0.5, 0.52, &[(0.165, 0.2), (0.17, 0.21), (0.165, 0.22)], 12, wood);
        }
        2 => {
            // Школьный: трубчатая рама, гнутая фанера.
            let steel = Ink::Flat([GREY, DARK, SKY][set as usize % 3]);
            let ply = Ink::Side(L::Veneer);
            for x in [0.31, 0.69] {
                k.rod([x, 0.0, 0.74], [x, 0.43, 0.68], 0.012, 6, steel);
                k.rod([x, 0.43, 0.70], [x, 0.43, 0.30], 0.012, 6, steel);
                k.rod([x, 0.0, 0.24], [x, 0.43, 0.31], 0.012, 6, steel);
                k.rod([x, 0.43, 0.31], [x, 0.88, 0.23], 0.012, 6, steel);
            }
            k.soft([0.29, 0.44, 0.30], [0.71, 0.458, 0.74], 0.006, ply, 0);
            let row = |y: f32, d: f32| -> Vec<V3> { (0..=4).map(|j| { let u = j as f32 / 2.0 - 1.0; [0.5 + u * 0.21, y, 0.255 + d + u * u * 0.03 - (y - 0.68) * 0.17] }).collect() };
            k.skin(&[row(0.68, 0.0), row(0.86, 0.0)], Out::To([0.0, 0.0, 1.0]), ply);
            k.skin(&[row(0.68, -0.014), row(0.86, -0.014)], Out::To([0.0, 0.0, -1.0]), ply);
            k.skin(&[row(0.86, 0.0), row(0.86, -0.014)], Out::To([0.0, 1.0, 0.0]), ply);
        }
        _ => {
            // Табурет.
            let paint = [wood, Ink::Flat(SKY), Ink::Flat(WHITE), Ink::Flat(BROWN)][(set >> 6) as usize & 3];
            k.soft([0.32, 0.43, 0.32], [0.68, 0.465, 0.68], 0.012, paint, 0);
            k.slab([0.36, 0.37, 0.36], [0.64, 0.43, 0.64], paint, TOP);
            for (x, z) in [(0.36, 0.36), (0.64, 0.36), (0.36, 0.64), (0.64, 0.64)] {
                k.rod([0.5 + (x - 0.5) * 1.2, 0.0, 0.5 + (z - 0.5) * 1.2], [x, 0.42, z], 0.022, 4, paint);
            }
            for s in [0.35, 0.65] {
                k.rod([0.35, 0.16, s], [0.65, 0.16, s], 0.011, 4, paint);
                k.rod([s, 0.16, 0.35], [s, 0.16, 0.65], 0.011, 4, paint);
            }
        }
    }
}

fn tv(k: &mut Kit, d: &Dress, h: u32) {
    if let Some(old) = cases::stand(k, d, h) {
        return if old { tube(k, h) } else { screen(k, h, d.look == Some(Look::Sleek)) };
    }
    let wood = Ink::Side([L::VeneerD, L::Veneer, L::WoodD][h as usize % 3]);
    let form = (h >> 3) % 3;
    if form == 2 {
        // Комод на ножках и плоский экран.
        k.soft([0.03, 0.12, 0.10], [0.97, 0.44, 0.70], 0.012, wood, 0);
        for x in [0.08, 0.88] {
            for z in [0.14, 0.62] {
                k.cone([x + 0.02, 0.0, z + 0.02], [x + 0.02, 0.13, z + 0.02], 0.012, 0.02, 6, Ink::Flat(DARK));
            }
        }
        k.sheet([0.05, 0.14], [0.49, 0.42], 0.705, wood);
        k.sheet([0.51, 0.14], [0.95, 0.42], 0.705, wood);
        for x in [0.44, 0.54] {
            k.slab([x, 0.24, 0.70], [x + 0.02, 0.32, 0.72], Ink::Flat(BRASS), BACK);
        }
        return screen(k, h, false);
    }
    // Тумба с дверцами или этажерка, на ней кинескоп.
    if form == 0 {
        k.soft([0.06, 0.05, 0.10], [0.94, 0.42, 0.80], 0.014, wood, 0);
        for x in [0.08, 0.505] {
            k.slab([x, 0.08, 0.80], [x + 0.415, 0.39, 0.815], wood, BACK);
        }
        for x in [0.46, 0.53] {
            k.lathe(x, 0.822, &[(0.0, 0.225), (0.012, 0.235), (0.0, 0.247)], 6, Ink::Flat(BRASS));
        }
        k.slab([0.08, 0.0, 0.14], [0.92, 0.05, 0.74], Ink::Flat(DARK), TOP | DOWN);
    } else {
        for y in [0.10, 0.39] {
            k.soft([0.06, y, 0.10], [0.94, y + 0.03, 0.80], 0.008, wood, 0);
        }
        for x in [0.09, 0.91] {
            for z in [0.14, 0.76] {
                k.rod([x, 0.0, z], [x, 0.4, z], 0.018, 6, wood);
            }
        }
        // Стопка журналов на нижней полке.
        stuff(k, 1, [0.34, 0.13, 0.5], h >> 6);
        k.soft([0.52, 0.13, 0.24], [0.86, 0.21, 0.62], 0.01, Ink::Flat(BLACK), DOWN);
    }
    tube(k, h);
}
/// Плоский экран на подставке или на стене над тумбой.
fn screen(k: &mut Kit, h: u32, hung: bool) {
    let black = Ink::Flat(BLACK);
    if hung {
        k.slab([-0.02, 0.66, 0.0], [1.02, 1.27, 0.035], black, BACK);
        k.sheet([-0.012, 0.675], [1.012, 1.262], 0.0355, Ink::Whole(L::Screen));
        // Колонка под экраном.
        k.soft([0.14, 0.43, 0.10], [0.86, 0.485, 0.17], 0.02, black, DOWN);
        k.sheet([0.17, 0.44], [0.83, 0.475], 0.1705, Ink::Flat(DARK));
        return;
    }
    k.soft([0.32, 0.43, 0.28], [0.68, 0.445, 0.5], 0.005, black, DOWN);
    k.slab([0.46, 0.44, 0.35], [0.54, 0.54, 0.38], black, TOP | DOWN);
    k.soft([0.03, 0.51, 0.36], [0.97, 1.03, 0.41], 0.01, black, 0);
    k.sheet([0.05, 0.535], [0.95, 1.01], 0.4115, Ink::Whole(L::Screen));
    if h >> 6 & 1 == 0 {
        // Приставка и пульт.
        k.soft([0.06, 0.43, 0.44], [0.28, 0.475, 0.60], 0.0, black, DOWN);
        k.slab([0.76, 0.43, 0.50], [0.80, 0.445, 0.63], black, DOWN);
    }
}
/// Телевизор с кинескопом на высоте 0,43.
fn tube(k: &mut Kit, h: u32) {
    let shell = if h >> 5 & 1 == 0 { Ink::Tex(L::Plastic) } else { Ink::Side(L::VeneerD) };
    k.soft([0.12, 0.43, 0.38], [0.88, 0.99, 0.74], 0.03, shell, BACK);
    // Горловина кинескопа сужается назад.
    let (a, b) = ([[0.12, 0.43, 0.38], [0.88, 0.43, 0.38], [0.88, 0.99, 0.38], [0.12, 0.99, 0.38]], [[0.28, 0.48, 0.14], [0.72, 0.48, 0.14], [0.72, 0.86, 0.14], [0.28, 0.86, 0.14]]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        k.flat([a[i], a[j], b[j], b[i]], [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]][i], Ink::Tex(L::Plastic));
    }
    k.flat(b, [0.0, 0.0, -1.0], Ink::Tex(L::Plastic));
    // Выпуклый экран и панель с ручками справа.
    let glass: Vec<Vec<V3>> = (0..=4).map(|i| (0..=4).map(|j| {
        let (u, v) = (j as f32 / 2.0 - 1.0, i as f32 / 2.0 - 1.0);
        [0.43 + u * 0.26, 0.71 - v * 0.21, 0.744 + 0.022 * (1.0 - u * u) * (1.0 - v * v)]
    }).collect()).collect();
    k.sheet([0.155, 0.485], [0.705, 0.935], 0.742, Ink::Flat(BLACK));
    k.skin(&glass, Out::To([0.0, 0.0, 1.0]), Ink::Flat(SCREEN));
    k.sheet([0.73, 0.485], [0.85, 0.935], 0.742, Ink::Flat(GREY));
    for y in [0.86, 0.75] {
        k.rod([0.79, y, 0.74], [0.79, y, 0.77], 0.032, 9, Ink::Flat(BLACK));
        disc_z(k, [0.79, y, 0.77], 0.032, Ink::Flat(CHROME));
    }
    for i in 0..5 {
        k.sheet([0.745, 0.52 + i as f32 * 0.03], [0.835, 0.532 + i as f32 * 0.03], 0.7425, Ink::Flat(BLACK));
    }
    if h >> 7 & 1 == 0 {
        // Рогатая антенна.
        k.soft([0.44, 0.99, 0.46], [0.56, 1.02, 0.56], 0.01, Ink::Flat(BLACK), DOWN);
        for s in [-1.0, 1.0] {
            k.rod([0.5, 1.02, 0.51], [0.5 + s * 0.26, 1.36, 0.48], 0.004, 4, Ink::Flat(CHROME));
        }
    }
}

/// Кольцо скруглённого прямоугольника на высоте y, отступив внутрь на d.
fn hoop(lo: [f32; 2], hi: [f32; 2], round: f32, d: f32, y: f32) -> Vec<V3> {
    let r = (round - d * 0.5).max(0.02);
    let mut v = vec![];
    for (q, (x, z)) in [(hi[0], hi[1]), (lo[0], hi[1]), (lo[0], lo[1]), (hi[0], lo[1])].into_iter().enumerate() {
        let (sx, sz) = (if q == 0 || q == 3 { 1.0 } else { -1.0 }, if q < 2 { 1.0 } else { -1.0 });
        for i in 0..=4 {
            let (s, c) = ((q as f32 + i as f32 / 4.0) * TAU / 4.0).sin_cos();
            v.push([x - sx * (d + r) + c * r, y, z - sz * (d + r) + s * r]);
        }
    }
    v.push(v[0]);
    v
}
fn fill(k: &mut Kit, ring: &[V3], up: bool, ink: Ink) {
    let n = ring.len() - 1;
    let c: V3 = std::array::from_fn(|i| ring[..n].iter().map(|p| p[i]).sum::<f32>() / n as f32);
    let y = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
    for i in (0..n).step_by(2) {
        k.put([c, ring[i], ring[i + 1], ring[(i + 2).min(n)]], [y; 4], ink);
    }
}

fn bath(k: &mut Kit, end: f32, h: u32) {
    let ink = Ink::Tex(L::Enamel);
    let (lo, hi) = ([0.05, 0.03], [0.95, end]);
    let ring = |d: f32, y: f32| hoop(lo, hi, 0.24, d, y);
    let c = [0.5, 0.4, end * 0.5];
    if h & 1 == 0 {
        // Чугунная на ножках.
        k.skin(&[ring(0.16, 0.12), ring(0.09, 0.2), ring(0.05, 0.56)], Out::From(c), ink);
        fill(k, &ring(0.16, 0.12), false, ink);
        for (x, z) in [(0.24, 0.3), (0.76, 0.3), (0.24, end - 0.3), (0.76, end - 0.3)] {
            k.cone([x, 0.0, z], [x, 0.16, z], 0.022, 0.04, 6, Ink::Flat(IRON));
        }
    } else {
        // За плиточным экраном.
        k.slab([0.06, 0.0, 0.04], [0.94, 0.56, end - 0.01], Ink::Tex(L::TileW), TOP | DOWN);
    }
    let lip = if h & 1 == 0 { 0.24 } else { 0.05 };
    let edge = |d: f32, y: f32| hoop(lo, hi, lip, d, y);
    k.skin(&[edge(0.045, 0.555), edge(0.0, 0.575), edge(0.0, 0.605), edge(0.025, 0.62)], Out::From(c), ink);
    k.skin(&[edge(0.025, 0.62), ring(0.07, 0.62)], Out::To([0.0, 1.0, 0.0]), ink);
    k.skin(&[ring(0.07, 0.62), ring(0.085, 0.58), ring(0.11, 0.34), ring(0.2, 0.22)], Out::Into([0.5, 0.6, end * 0.5]), ink);
    fill(k, &ring(0.2, 0.22), true, ink);
    k.disc([0.5, 0.222, 0.34], 0.025, 8, true, Ink::Flat(BLACK));
    // Смеситель и душ на стойке.
    let steel = Ink::Flat(CHROME);
    k.rod([0.42, 0.74, 0.05], [0.58, 0.74, 0.05], 0.018, 6, steel);
    k.rod([0.5, 0.74, 0.05], [0.5, 0.72, 0.22], 0.013, 6, steel);
    k.rod([0.5, 0.72, 0.22], [0.5, 0.68, 0.225], 0.013, 6, steel);
    for x in [0.40, 0.60] {
        k.lathe(x, 0.05, &[(0.0, 0.715), (0.026, 0.725), (0.026, 0.75), (0.0, 0.765)], 7, steel);
    }
    k.rod([0.5, 0.74, 0.04], [0.5, 1.72, 0.04], 0.009, 5, steel);
    k.cone([0.5, 1.72, 0.04], [0.5, 1.66, 0.2], 0.012, 0.045, 8, steel);
}

fn fridge(k: &mut Kit, d: &Dress, hi: f32, h: u32, o: Doors) {
    let form = d.look.map_or(h % 3, wet::cooler);
    let top = if hi > 1.5 { [1.62, 1.78, 1.84][form as usize] } else { 0.95 };
    let ink = [Ink::Tex(L::Enamel), Ink::Tex(L::Enamel), Ink::Flat([STEEL, CREAM, WINE][(h >> 3) as usize % 3])][form as usize];
    let ink = wet::chill(d).unwrap_or(ink);
    let c = if form == 0 { 0.07 } else { 0.018 };
    let steel = Ink::Flat(CHROME);
    k.soft([0.08, 0.05, 0.05], [0.92, top, 0.74], c, ink, BACK | o.front());
    k.slab([0.1, 0.0, 0.08], [0.9, 0.06, 0.70], Ink::Flat(BLACK), TOP | DOWN);
    // Дверцы — отдельные плиты с щелью между ними.
    let cut: &[(f32, f32)] = match (form, hi > 1.5) {
        (0, _) | (_, false) => &[(0.10, 0.0)],
        (1, _) => &[(0.08, -0.52), (-0.505, 0.0)],
        _ => &[(0.08, 0.66), (0.675, 0.0)],
    };
    let cut: Vec<(f32, f32)> = cut.iter().map(|&(a, b)| (if a < 0.0 { top + a } else { a }, if b <= 0.0 { top + b } else { b })).collect();
    let white = Ink::Flat(WHITE);
    if o.open() {
        let edge: Vec<f32> = [0.05].into_iter().chain(cut.iter().flat_map(|&(a, b)| [a + 0.03, b - 0.05])).chain([top]).collect();
        frame(k, [0.08, 0.13, 0.87, 0.92], &edge, 0.74, ink);
        for (i, &(a, b)) in cut.iter().enumerate() {
            let (a, b) = (a + 0.03, b - 0.05);
            nook(k, [0.13, a, 0.14], [0.87, b, 0.74], white);
            let n = ((b - a) / 0.3) as usize;
            for j in 1..=n {
                plank(k, [0.13, 0.87], a + (b - a) * j as f32 / (n + 1) as f32, [0.14, 0.66], Ink::Flat(MILK));
            }
            if o.mark == Mark::Kept && i == 0 {
                goods(k, [0.16, 0.84], a, 0.5, h);
            }
        }
    }
    for (i, &(a, b)) in cut.iter().enumerate() {
        o.swing(k, 0.92, 0.8, true);
        k.soft([0.08, a, 0.75], [0.92, b, 0.86], if form == 0 { 0.045 } else { 0.015 }, ink, 0);
        match form {
            0 => {
                // Рычаг, как у машины.
                let y = a + (b - a) * 0.55;
                k.soft([0.14, y, 0.86], [0.19, y + 0.22, 0.92], 0.015, steel, BACK);
                k.sheet([0.42, b - 0.2], [0.58, b - 0.14], 0.863, steel);
            }
            1 => {
                let (y0, y1) = if i == 1 { (a + 0.03, a + 0.25) } else { (b - 0.34, b - 0.05) };
                k.soft([0.13, y0, 0.86], [0.16, y1, 0.90], 0.008, steel, BACK);
            }
            _ => {
                let (y0, y1) = if i == 1 { (a + 0.06, a + 0.5) } else { (b - 0.36, b - 0.06) };
                k.rod([0.15, y0, 0.90], [0.15, y1, 0.90], 0.012, 6, steel);
                for y in [y0 + 0.02, y1 - 0.02] {
                    k.rod([0.15, y, 0.86], [0.15, y, 0.90], 0.008, 4, steel);
                }
            }
        }
        if o.open() && b - a > 0.4 {
            // Полочки на дверце изнутри.
            for y in [a + 0.1, a + (b - a) * 0.6] {
                k.slab([0.14, y, 0.67], [0.86, y + 0.07, 0.75], white, FRONT);
            }
        }
    }
    // Записка и магниты.
    let y = top * 0.72;
    if hi > 1.5 && h >> 6 & 1 == 0 {
        let (x, t) = (0.45 + (h >> 7 & 3) as f32 * 0.07, 0.012);
        k.flat([[x, y, 0.8625], [x + 0.13, y + t, 0.8625], [x + 0.12, y + 0.17 + t, 0.8625], [x - 0.01, y + 0.17, 0.8625]], [0.0, 0.0, 1.0], Ink::Flat(PAPER));
        k.slab([x + 0.04, y + 0.145, 0.862], [x + 0.07, y + 0.175, 0.872], Ink::Flat([RED, BLUE, YELLOW, GREEN][(h >> 9) as usize & 3]), BACK);
        k.slab([x + 0.21, y + 0.06, 0.86], [x + 0.25, y + 0.09, 0.869], Ink::Flat([YELLOW, GREEN, RED][(h >> 11) as usize % 3]), BACK);
    }
    k.hinge = None;
    mess(k, o);
}

fn cabinet(k: &mut Kit, kind: Use, d: &Dress, own: u32, row: bool, o: Doors) {
    let set = d.set;
    if row || matches!(kind, Use::Kitchen) {
        // Кухонная тумба: цоколь, дверцы, столешница внахлёст.
        counter(k, d, own.is_multiple_of(3), o);
        k.soft([0.0, 0.86, 0.02], [1.0, 0.90, if d.look.is_some() { 0.87 } else { 0.94 }], 0.008, worktop(d), 0);
        for (i, x) in [0.28, 0.72].into_iter().enumerate() {
            let h = hash([own as i32, i as i32, 0], 3);
            stuff(k, [0, 9, 10, 3, 5, 0, 7, 6, 4, 0][h as usize % 10], [x, 0.9, 0.42 + (h >> 8 & 7) as f32 * 0.02], h >> 12);
        }
    } else if kind == Use::Barrack {
        // Солдатская тумбочка: ящик, дверца, сверху кружка или книги.
        let wood = Ink::Side(L::Veneer);
        k.soft([0.18, 0.06, 0.05], [0.82, 0.70, 0.62], 0.01, wood, TOP);
        k.soft([0.15, 0.70, 0.03], [0.85, 0.735, 0.66], 0.01, wood, 0);
        for (x, z) in [(0.20, 0.08), (0.75, 0.08), (0.20, 0.55), (0.75, 0.55)] {
            k.slab([x, 0.0, z], [x + 0.05, 0.07, z + 0.05], Ink::Flat(DARK), TOP | DOWN);
        }
        let dark = Ink::Side(L::VeneerD);
        // Ящик выдвинут, дверца под ним распахнута.
        let out = if o.open() { 0.2 } else { 0.0 };
        if o.open() {
            nook(k, [0.21, 0.10, 0.09], [0.79, 0.51, 0.626], wood);
            tray(k, [0.22, 0.78], [0.55, 0.66], [0.5, 0.62 + out], wood);
            if o.mark == Mark::Kept {
                goods(k, [0.22, 0.78], 0.10, 0.4, own);
            }
        }
        k.soft([0.20, 0.54, 0.62 + out], [0.80, 0.68, 0.637 + out], 0.006, dark, o.back());
        k.slab([0.46, 0.60, 0.637 + out], [0.54, 0.62, 0.655 + out], Ink::Flat(CHROME), BACK);
        o.swing(k, 0.20, 0.637, false);
        k.soft([0.20, 0.09, 0.62], [0.80, 0.52, 0.637], 0.006, dark, o.back());
        k.slab([0.72, 0.30, 0.637], [0.74, 0.38, 0.655], Ink::Flat(CHROME), BACK);
        k.hinge = None;
        stuff(k, [3, 1, 0, 3, 2][own as usize % 5], [0.5, 0.735, 0.34], own >> 5);
    } else if matches!(kind, Use::Public | Use::Ward | Use::Class) {
        // Казённый шкафчик: крашеный металл, застеклённая дверца сверху.
        let ink = Ink::Flat([WHITE, MINT, GREY][set as usize % 3]);
        k.soft([0.04, 0.08, 0.05], [0.96, 0.90, 0.80], 0.012, ink, o.front());
        if o.open() {
            frame(k, [0.04, 0.08, 0.92, 0.96], &[0.08, 0.12, 0.86, 0.90], 0.80, ink);
            nook(k, [0.08, 0.12, 0.08], [0.92, 0.86, 0.80], ink);
            for y in [0.37, 0.61] {
                plank(k, [0.08, 0.92], y, [0.08, 0.74], Ink::Flat(GLASS));
            }
            if o.mark == Mark::Kept {
                goods(k, [0.1, 0.9], 0.12, 0.5, own);
            }
        }
        for (x, z) in [(0.06, 0.08), (0.90, 0.08), (0.06, 0.73), (0.90, 0.73)] {
            k.slab([x, 0.0, z], [x + 0.04, 0.09, z + 0.04], Ink::Flat(DARK), TOP | DOWN);
        }
        for (x, grip, right) in [(0.06, 0.46, false), (0.505, 0.53, true)] {
            o.swing(k, if right { 0.94 } else { 0.06 }, 0.82, right);
            k.soft([x, 0.11, 0.80], [x + 0.435, 0.87, 0.82], 0.006, ink, o.back());
            k.sheet([x + 0.05, 0.42], [x + 0.385, 0.82], 0.823, Ink::Flat(GLASS));
            if o.open() {
                k.sheet_back([x + 0.05, 0.42], [x + 0.385, 0.82], 0.797, Ink::Flat(GLASS));
            }
            k.slab([grip, 0.26, 0.82], [grip + 0.018, 0.36, 0.84], Ink::Flat(CHROME), BACK);
        }
        k.hinge = None;
        stuff(k, [1, 2, 0, 5, 12][own as usize % 5], [0.4, 0.9, 0.45], own >> 5);
    } else if cases::chest(k, d, own, o) {
        if o.mark == Mark::Bare && o.floor {
            return;
        }
    } else {
        // Комод: три ящика с ручками, наверху вещи хозяев.
        let form = (set >> 2) % 3;
        let wood = Ink::Side([L::VeneerD, L::Veneer, L::WoodD][form as usize]);
        k.soft([0.03, 0.10, 0.05], [0.97, 0.84, 0.80], 0.01, wood, TOP);
        k.soft([0.0, 0.84, 0.02], [1.0, 0.88, 0.84], 0.012, wood, 0);
        for x in [0.06, 0.88] {
            for z in [0.08, 0.71] {
                k.cone([x + 0.03, 0.0, z + 0.03], [x + 0.03, 0.11, z + 0.03], 0.016, 0.03, 6, wood);
            }
        }
        for i in 0..3 {
            let y = 0.13 + i as f32 * 0.235;
            if o.mark == Mark::Bare && i == 1 {
                // Этот ящик вынули совсем, он валяется на полу.
                k.sheet([0.06, y], [0.94, y + 0.215], 0.802, Ink::Flat(BLACK));
                continue;
            }
            let out = o.pull(i);
            let z = 0.815 + out;
            if out > 0.0 {
                k.soft([0.06, y, z - 0.025], [0.94, y + 0.215, z], 0.008, wood, 0);
                tray(k, [0.08, 0.92], [y + 0.02, y + 0.17], [0.80, z - 0.025], Ink::Flat(BIRCH));
                if o.mark == Mark::Kept && i == 0 {
                    goods(k, [0.12, 0.88], y + 0.032, z - 0.15, own);
                }
            } else {
                k.soft([0.06, y, 0.78], [0.94, y + 0.215, z], 0.008, wood, BACK);
            }
            for x in [0.28, 0.72] {
                if form == 1 {
                    k.slab([x - 0.05, y + 0.10, z], [x + 0.05, y + 0.115, z + 0.02], Ink::Flat(CHROME), BACK);
                } else {
                    k.lathe(x, z + 0.012, &[(0.0, y + 0.09), (0.018, y + 0.10), (0.018, y + 0.112), (0.0, y + 0.122)], 6, Ink::Flat(BRASS));
                }
            }
        }
        for (i, x) in [0.26, 0.72].into_iter().enumerate() {
            let h = hash([own as i32, i as i32, 1], 3);
            stuff(k, [11, 8, 12, 0, 1, 11, 0][h as usize % 7], [x, 0.88, 0.40], h >> 12);
        }
        if o.mark == Mark::Bare && o.floor {
            let ink = Ink::Flat(BIRCH);
            tray(k, [0.1, 0.8], [0.0, 0.15], [1.24, 1.6], ink);
            k.sheet([0.1, 0.0], [0.8, 0.15], 1.6, wood);
            return;
        }
    }
    mess(k, o);
}
fn worktop(d: &Dress) -> Ink {
    if d.look.is_some() {
        return d.top.across();
    }
    let set = d.set;
    [Ink::Tex(L::Ceiling), Ink::Side(L::Veneer), Ink::Tex(L::Granite)][(set >> 5) as usize % 3]
}
/// Низ кухонного ряда: у всей кухни одинаковый.
fn counter(k: &mut Kit, d: &Dress, drawers: bool, o: Doors) {
    if d.look.is_some() {
        return cases::counter(k, d, drawers, o);
    }
    let set = d.set;
    let form = (set >> 2) % 4;
    let ink = [Ink::Tex(L::Veneer), Ink::Flat(WHITE), Ink::Flat(MINT), Ink::Tex(L::VeneerD)][form as usize];
    let grip = Ink::Flat(if form == 3 { BRASS } else { CHROME });
    k.slab([0.0, 0.0, 0.06], [1.0, 0.10, 0.76], Ink::Flat(DARK), TOP | DOWN);
    let hollow = o.open() && !drawers;
    k.slab([0.005, 0.10, 0.04], [0.995, 0.86, 0.82], ink, TOP | BACK | if hollow { FRONT } else { 0 });
    let door = |k: &mut Kit, lo: [f32; 2], hi: [f32; 2], out: f32| {
        k.soft([lo[0], lo[1], 0.82 + out], [hi[0], hi[1], 0.842 + out], 0.007, ink, o.back());
        if form == 1 || form == 3 {
            // Филёнка.
            let m = 0.05;
            k.slab([lo[0] + m, lo[1] + m, 0.842 + out], [hi[0] - m, hi[1] - m, 0.85 + out], ink, BACK);
        }
    };
    if drawers {
        for (i, y) in [0.12, 0.37, 0.62].into_iter().enumerate() {
            let out = o.pull(i as u32);
            door(k, [0.02, y], [0.98, y + 0.235], out);
            k.slab([0.40, y + 0.18, 0.842 + out], [0.60, y + 0.196, 0.872 + out], grip, BACK);
            if out > 0.0 {
                tray(k, [0.06, 0.94], [y + 0.02, y + 0.16], [0.82, 0.82 + out], Ink::Flat(WHITE));
                if o.mark == Mark::Kept && i == 0 {
                    goods(k, [0.1, 0.9], y + 0.032, 0.7 + out, o.h);
                }
            }
        }
    } else {
        if hollow {
            let pale = Ink::Tex(L::Veneer);
            frame(k, [0.005, 0.04, 0.96, 0.995], &[0.10, 0.14, 0.82, 0.86], 0.82, ink);
            nook(k, [0.04, 0.14, 0.08], [0.96, 0.82, 0.82], pale);
            plank(k, [0.04, 0.96], 0.47, [0.08, 0.70], pale);
            if o.mark == Mark::Kept {
                goods(k, [0.08, 0.92], 0.14, 0.55, o.h);
            }
        }
        for (lo, hi, x, right) in [(0.02, 0.495, 0.445, false), (0.505, 0.98, 0.54, true)] {
            o.swing(k, if right { hi } else { lo }, 0.842, right);
            door(k, [lo, 0.12], [hi, 0.84], 0.0);
            k.slab([x, 0.62, 0.842], [x + 0.016, 0.76, 0.872], grip, BACK);
        }
        k.hinge = None;
    }
}

/// Нутро открытого платяного шкафа: штанга, плечики, что осталось.
#[allow(clippy::too_many_arguments)]
fn closet(k: &mut Kit, tall: bool, lo: f32, hi: f32, zf: f32, wood: Ink, h: u32, o: Doors) {
    nook(k, [0.07, lo, 0.07], [0.93, hi, zf], wood);
    if tall {
        // Штанга с пустыми плечиками.
        let (y, z) = (hi - 0.12, 0.42);
        k.rod([0.07, y, z], [0.93, y, z], 0.012, 6, Ink::Flat(CHROME));
        for i in 0..3 {
            let x = 0.24 + i as f32 * 0.2 + (o.h >> (i * 3) & 7) as f32 * 0.02;
            if o.mark == Mark::Kept && i == 1 {
                // Куртка, которая не влезла в сумку.
                k.soft([x - 0.05, y - 0.78, z - 0.24], [x + 0.05, y - 0.08, z + 0.24], 0.03, Ink::Tex(L::Cloth), 0);
            }
            let wire = Ink::Flat(HONEY);
            k.rod([x, y + 0.01, z], [x, y - 0.07, z], 0.004, 4, Ink::Flat(CHROME));
            k.rod([x, y - 0.07, z], [x, y - 0.13, z - 0.2], 0.009, 4, wire);
            k.rod([x, y - 0.07, z], [x, y - 0.13, z + 0.2], 0.009, 4, wire);
        }
    } else {
        plank(k, [0.07, 0.93], 0.5, [0.07, 0.7], wood);
    }
    if o.mark == Mark::Kept {
        goods(k, [0.12, 0.88], lo, 0.55, h);
    }
}
/// Чемодан на шкафу.
fn baggage(k: &mut Kit, top: f32, h: u32) {
    let ink = Ink::Flat([BROWN, GREEN, WINE][(h >> 7) as usize % 3]);
    k.soft([0.16, top, 0.18], [0.80, top + 0.17, 0.62], 0.025, ink, DOWN);
    k.slab([0.155, top + 0.08, 0.175], [0.805, top + 0.09, 0.625], Ink::Flat(BRASS), TOP | DOWN);
    k.slab([0.42, top + 0.06, 0.62], [0.54, top + 0.11, 0.645], Ink::Flat(DARK), BACK);
}

fn wardrobe(k: &mut Kit, hi: f32, h: u32, o: Doors) {
    let form = h % 3;
    let tall = hi > 1.5;
    let top = if tall { 1.92 } else { 0.96 };
    let wood = Ink::Tex([L::VeneerD, L::Veneer, L::WoodD][form as usize]);
    // У дощатого наверху антресоль, она остаётся закрытой.
    let cut = if form == 2 && tall { 1.5 } else { top - 0.02 };
    k.soft([0.03, 0.08, 0.04], [0.97, top, 0.80], 0.01, wood, o.front());
    if o.open() {
        let (lo, hi) = (0.13, cut - 0.05);
        frame(k, [0.03, 0.07, 0.93, 0.97], &[0.08, lo, hi, top], 0.80, wood);
        closet(k, tall, lo, hi, 0.80, wood, h, o);
    } else {
        // Щель между дверцами видна тёмной полосой.
        k.sheet([0.49, 0.14], [0.51, top - 0.05], 0.803, Ink::Flat(BLACK));
    }
    if form == 0 {
        // Старый: карниз, резные ножки.
        k.soft([0.0, top - 0.02, 0.0], [1.0, top + 0.05, 0.88], 0.02, wood, 0);
        k.soft([0.015, top - 0.06, 0.02], [0.985, top - 0.02, 0.85], 0.01, wood, TOP);
        for x in [0.04, 0.88] {
            for z in [0.06, 0.70] {
                k.cone([x + 0.04, 0.0, z + 0.04], [x + 0.04, 0.09, z + 0.04], 0.02, 0.045, 7, wood);
            }
        }
    } else {
        k.slab([0.05, 0.0, 0.07], [0.95, 0.08, if form == 1 { 0.74 } else { 0.78 }], if form == 1 { Ink::Flat(DARK) } else { wood }, TOP | DOWN);
    }
    let grip = Ink::Flat([BRASS, CHROME, DARK][form as usize]);
    for right in [false, true] {
        let face = if form == 0 { 0.83 } else { 0.825 };
        let x = [[0.05, 0.04][usize::from(form > 0)], 0.505][usize::from(right)];
        let wide = if form == 0 { 0.445 } else { 0.455 };
        if form == 2 && tall {
            k.soft([x, cut, 0.80], [x + wide, top - 0.02, face], 0.006, wood, BACK);
        }
        o.swing(k, if right { x + wide } else { x }, face, right);
        match form {
            0 => {
                // Филёнки.
                k.soft([x, 0.13, 0.80], [x + wide, top - 0.07, face], 0.008, wood, o.back());
                let mid = top * 0.42;
                for (a, b) in [(0.2, mid), (mid + 0.08, top - 0.14)] {
                    k.soft([x + 0.07, a, 0.83], [x + 0.375, b, 0.845], 0.012, Ink::Tex(L::WoodD), BACK);
                }
            }
            1 => {
                // Полированный с зеркалом на одной дверце.
                k.soft([x, 0.10, 0.80], [x + wide, cut, face], 0.006, wood, o.back());
                if right == (h >> 4 & 1 == 1) {
                    k.sheet([x + 0.05, 0.3], [x + 0.405, top - 0.12], 0.8265, Ink::Art(15));
                }
            }
            // Дощатый.
            _ => k.soft([x, 0.10, 0.80], [x + wide, cut - 0.01, face], 0.006, wood, o.back()),
        }
        let (x, z) = (if right { 0.53 } else { 0.455 }, if form == 0 { 0.845 } else { 0.83 });
        k.slab([x, top * 0.46, z - 0.02], [x + 0.016, top * 0.46 + 0.13, z + 0.02], grip, o.back());
        k.hinge = None;
    }
    if tall && form == 1 && h >> 6 & 1 == 0 {
        baggage(k, top, h);
    }
    mess(k, o);
}

fn medbox(k: &mut Kit, h: u32, o: Doors) {
    let ink = if h & 1 == 0 { Ink::Tex(L::Enamel) } else { Ink::Flat(WHITE) };
    k.soft([0.16, 0.32, 0.0], [0.84, 0.94, 0.24], 0.02, ink, BACK | o.front());
    if o.open() {
        frame(k, [0.16, 0.2, 0.8, 0.84], &[0.32, 0.36, 0.90, 0.94], 0.24, ink);
        nook(k, [0.2, 0.36, 0.02], [0.8, 0.90, 0.24], ink);
        plank(k, [0.2, 0.8], 0.62, [0.02, 0.2], Ink::Flat(GLASS));
        if o.mark == Mark::Kept {
            bottle(k, [0.34, 0.36, 0.12], Ink::Flat(AMBER), 0.16);
            k.slab([0.5, 0.36, 0.06], [0.66, 0.44, 0.17], Ink::Flat(PAPER), DOWN | BACK);
        }
    }
    o.swing(k, 0.17, 0.27, false);
    k.soft([0.17, 0.33, 0.24], [0.83, 0.93, 0.27], 0.012, ink, o.back());
    // Крест, петли и защёлка.
    let red = Ink::Flat(RED);
    k.slab([0.44, 0.48, 0.27], [0.56, 0.80, 0.275], red, BACK);
    k.slab([0.34, 0.58, 0.27], [0.66, 0.70, 0.2745], red, BACK);
    for y in [0.42, 0.80] {
        k.rod([0.17, y, 0.265], [0.17, y + 0.06, 0.265], 0.010, 5, Ink::Flat(CHROME));
    }
    k.slab([0.78, 0.58, 0.27], [0.81, 0.68, 0.29], Ink::Flat(CHROME), BACK);
    k.hinge = None;
}

fn shelf(k: &mut Kit, hi: f32, kind: Use, d: &Dress, own: u32, o: Doors) {
    let set = d.set;
    let shop = matches!(kind, Use::Public | Use::Ward | Use::Bare);
    let top = if hi > 1.5 { 1.94 } else { 0.96 };
    let step = if shop { 0.48 } else { 0.38 };
    let depth = if shop { 0.74 } else { 0.50 };
    let n = (top / step) as usize;
    let (wood, steel) = (Ink::Tex([L::VeneerD, L::Veneer, L::WoodD][set as usize % 3]), Ink::Flat([STEEL, SAFE, WHITE][set as usize % 3]));
    let own_make = if shop { None } else { cases::rack(k, d, top, depth) };
    if shop {
        // Магазинный стеллаж: стойки уголком, полки с ценниками.
        for x in [0.02, 0.95] {
            k.slab([x, 0.0, 0.08], [x + 0.03, top, 0.12], steel, DOWN);
            k.slab([x, 0.0, depth - 0.04], [x + 0.03, top, depth], steel, DOWN);
        }
        k.slab([0.05, 0.1, 0.085], [0.95, top, 0.095], steel, 0);
    } else if own_make.is_none() {
        for x in [0.02, 0.945] {
            k.soft([x, 0.0, 0.05], [x + 0.035, top, depth], 0.006, wood, DOWN);
        }
        k.slab([0.05, 0.02, 0.05], [0.95, top, 0.065], wood, 0);
        k.soft([0.0, top - 0.01, 0.03], [1.0, top + 0.025, depth + 0.02], 0.01, wood, 0);
        k.slab([0.05, 0.0, 0.08], [0.95, 0.07, depth - 0.03], wood, TOP | DOWN);
    }
    for i in 0..n {
        let y = 0.07 + i as f32 * step;
        let ink = if shop { steel } else { own_make.unwrap_or(wood) };
        // Без боковин и задника у полки видны и торцы.
        let bare = matches!(d.look, Some(Look::Loft | Look::Nordic)) && !shop;
        k.slab([0.05, y, 0.08], [0.95, y + 0.022, depth - 0.01], ink, if shop { BACK } else if bare { 0 } else { LEFT | RIGHT | BACK });
        if shop {
            k.slab([0.05, y - 0.022, depth - 0.02], [0.95, y + 0.022, depth - 0.005], ink, TOP);
            for j in 0..3 {
                let x = 0.12 + j as f32 * 0.3;
                k.sheet([x, y - 0.016], [x + 0.07, y + 0.018], depth - 0.003, Ink::Flat(PAPER));
            }
        }
        let h = hash([own as i32, i as i32, 2], 7);
        let y = y + 0.022;
        if o.open() {
            if o.mark == Mark::Kept && i == n / 2 {
                goods(k, [0.1, 0.9], y, depth - 0.16, h);
            }
            continue;
        }
        // На средней полке что-то стоит всегда: совсем пустой бывает только обысканная.
        if h.is_multiple_of(5) && i != n / 2 {
            continue;
        }
        let mut x = 0.07 + (h >> 4 & 3) as f32 * 0.05;
        let end = 0.93 - (h >> 6 & 7) as f32 * 0.06;
        let mut j = 0;
        if shop {
            // Один товар на полку, рядами, с пропусками.
            let what = (h >> 9) % 5;
            let w = [0.10, 0.11, 0.18, 0.13, 0.22][what as usize];
            let ink = Ink::Flat([RED, BLUE, YELLOW, GREEN, TEAL, MUSTARD, WHITE, WINE][(h >> 12) as usize & 7]);
            while x + w < 0.94 {
                let g = hash([own as i32, i as i32, j], 8);
                j += 1;
                if g % 5 > 1 || j == 1 {
                    let z = depth - 0.14 - (g >> 4 & 3) as f32 * 0.05;
                    let m = x + w * 0.5;
                    match what {
                        0 => k.lathe(m, z, &[(0.04, y), (0.042, y + 0.005), (0.042, y + 0.11), (0.036, y + 0.115), (0.0, y + 0.115)], 8, if g & 8 == 0 { ink } else { Ink::Flat(TIN) }),
                        1 => bottle(k, [m, y, z], ink, 0.27),
                        2 => k.slab([x, y, z - 0.06], [x + w - 0.02, y + 0.25, z + 0.05], ink, DOWN | BACK),
                        3 => {
                            // Банка с крышкой.
                            k.lathe(m, z, &[(0.05, y), (0.055, y + 0.02), (0.055, y + 0.13), (0.04, y + 0.15)], 8, Ink::Flat(GLASS));
                            k.lathe(m, z, &[(0.045, y + 0.15), (0.045, y + 0.17), (0.0, y + 0.17)], 8, Ink::Flat(TIN));
                        }
                        _ => k.slab([x, y, z - 0.2], [x + w - 0.01, y + 0.16 + (g >> 6 & 3) as f32 * 0.03, z + 0.05], Ink::Whole(L::Carton), DOWN | BACK),
                    }
                }
                x += w;
            }
        } else {
            while x < end {
                let g = hash([own as i32, i as i32, j], 8);
                j += 1;
                let (w, t) = (0.022 + (g & 7) as f32 * 0.005, 0.18 + (g >> 3 & 7) as f32 * 0.015);
                let ink = Ink::Flat([WINE, NAVY, GREEN, BRICK, BROWN, TEAL, MUSTARD, DARK, CREAM, GREY][(g >> 6) as usize % 10]);
                let z = depth - 0.06 - (g >> 10 & 3) as f32 * 0.012;
                if g >> 12 & 15 == 0 {
                    // Книга завалилась на соседнюю.
                    x += 0.05;
                }
                k.slab([x, y, z - 0.15], [x + w, y + t, z], ink, DOWN | BACK);
                if w > 0.035 {
                    k.sheet([x + 0.004, y + t * 0.72], [x + w - 0.004, y + t * 0.82], z + 0.002, Ink::Flat(BRASS));
                }
                x += w + 0.001;
            }
        }
    }
    mess(k, o);
}

fn crate_box(k: &mut Kit, h: u32, o: Doors) {
    match h % 3 {
        0 => {
            // Ящик: доски в рамке из брусков.
            let (w, f) = (Ink::Side(L::Wood), Ink::Tex(L::Wood));
            k.slab([0.09, 0.03, 0.09], [0.91, 0.83, 0.91], w, DOWN | if o.open() { TOP } else { 0 });
            if o.open() {
                // Крышку сняли и прислонили сбоку.
                pit(k, [0.12, 0.06, 0.12], [0.88, 0.83, 0.88], Ink::Side(L::WoodD));
                for (lo, hi) in [([0.09, 0.09], [0.91, 0.12]), ([0.09, 0.88], [0.91, 0.91]), ([0.09, 0.12], [0.12, 0.88]), ([0.88, 0.12], [0.91, 0.88])] {
                    k.flat([[lo[0], 0.83, lo[1]], [hi[0], 0.83, lo[1]], [hi[0], 0.83, hi[1]], [lo[0], 0.83, hi[1]]], [0.0, 1.0, 0.0], w);
                }
                k.slab([0.945, 0.0, 0.12], [0.975, 0.84, 0.88], f, DOWN);
                if o.mark == Mark::Kept {
                    goods(k, [0.18, 0.82], 0.5, 0.5, h);
                    k.slab([0.15, 0.06, 0.2], [0.85, 0.5, 0.8], Ink::Whole(L::Carton), DOWN);
                }
            }
            for y in [0.0, 0.76] {
                k.soft([0.05, y, 0.86], [0.95, y + 0.10, 0.94], 0.008, w, 0);
                k.soft([0.05, y, 0.06], [0.95, y + 0.10, 0.14], 0.008, w, 0);
                k.soft([0.06, y, 0.14], [0.14, y + 0.10, 0.86], 0.008, f, FRONT | BACK);
                k.soft([0.86, y, 0.14], [0.94, y + 0.10, 0.86], 0.008, f, FRONT | BACK);
            }
            for (x, z) in [(0.06, 0.06), (0.86, 0.06), (0.06, 0.86), (0.86, 0.86)] {
                k.slab([x, 0.10, z], [x + 0.08, 0.76, z + 0.08], f, TOP | DOWN);
            }
            // Шляпки гвоздей.
            for (x, y) in [(0.10, 0.05), (0.90, 0.05), (0.10, 0.81), (0.90, 0.81)] {
                k.sheet([x - 0.008, y - 0.008], [x + 0.008, y + 0.008], 0.942, Ink::Flat(DARK));
            }
        }
        1 => {
            // Две коробки одна на другой. Нетронутая заклеена, у обысканной клапаны наружу.
            let t = Ink::Whole(L::Carton);
            let ink = Ink::Flat(CARD);
            k.slab([0.06, 0.0, 0.08], [0.94, 0.46, 0.92], t, DOWN);
            let (a, b) = (0.12 + (h >> 4 & 3) as f32 * 0.03, 0.16);
            let (x1, z1) = (a + 0.62, b + 0.58);
            k.slab([a, 0.46, b], [x1, 0.80, z1], t, DOWN | if o.open() { TOP } else { 0 });
            if !o.open() {
                k.flat([[a, 0.803, 0.42], [x1, 0.803, 0.42], [x1, 0.803, 0.48], [a, 0.803, 0.48]], [0.0, 1.0, 0.0], Ink::Flat(HONEY));
                return;
            }
            pit(k, [a + 0.005, 0.475, b + 0.005], [x1 - 0.005, 0.80, z1 - 0.005], ink);
            for (p, q, o) in [([a, b], [x1, b], [0.0, -0.13]), ([a, z1], [x1, z1], [0.0, 0.13]), ([a, b], [a, z1], [-0.11, 0.0]), ([x1, b], [x1, z1], [0.11, 0.0])] {
                let f = [[p[0], 0.80, p[1]], [q[0], 0.80, q[1]], [q[0] + o[0], 0.76, q[1] + o[1]], [p[0] + o[0], 0.76, p[1] + o[1]]];
                k.flat(f, [0.0, 1.0, 0.0], ink);
                k.flat(f, [0.0, -1.0, 0.0], ink);
            }
            if o.mark == Mark::Kept {
                goods(k, [a + 0.03, x1 - 0.03], 0.62, 0.45, h);
                k.flat([[a, 0.62, z1], [x1, 0.62, z1], [x1, 0.62, b], [a, 0.62, b]], [0.0, 1.0, 0.0], Ink::Flat(PAPER));
            }
        }
        _ => {
            // Пластиковый контейнер для вещей: стенки сужаются книзу, крышка на защёлках.
            let (ink, rim) = (Ink::Flat([NAVY, GREY, GREEN][(h >> 3) as usize % 3]), Ink::Flat([GREY, DARK, GREY][(h >> 3) as usize % 3]));
            let (lo, hi) = ([0.11, 0.21], [0.05, 0.15]);
            let ring = |[x, z]: [f32; 2], y: f32| [[x, y, z], [1.0 - x, y, z], [1.0 - x, y, 1.0 - z], [x, y, 1.0 - z]];
            let (low, top) = (ring(lo, 0.0), ring(hi, 0.54));
            for (i, out) in [[0.0, -0.1, -1.0], [1.0, -0.1, 0.0], [0.0, -0.1, 1.0], [-1.0, -0.1, 0.0]].into_iter().enumerate() {
                let j = (i + 1) % 4;
                k.flat([low[i], low[j], top[j], top[i]], out, ink);
            }
            // Рёбра жёсткости и борт.
            for x in [0.26, 0.42, 0.58, 0.74] {
                for (z, back) in [(0.82, BACK), (0.15, FRONT)] {
                    k.slab([x - 0.015, 0.12, z], [x + 0.015, 0.50, z + 0.03], ink, DOWN | back);
                }
            }
            if !o.open() {
                k.soft([0.03, 0.50, 0.13], [0.97, 0.58, 0.87], 0.012, rim, 0);
                k.soft([0.12, 0.58, 0.22], [0.88, 0.605, 0.78], 0.01, rim, DOWN);
            } else {
                pit(k, [0.08, 0.03, 0.18], [0.92, 0.54, 0.82], ink);
                for (lo, hi) in [([0.03, 0.13], [0.97, 0.18]), ([0.03, 0.82], [0.97, 0.87]), ([0.03, 0.18], [0.08, 0.82]), ([0.92, 0.18], [0.97, 0.82])] {
                    k.slab([lo[0], 0.50, lo[1]], [hi[0], 0.54, hi[1]], ink, 0);
                }
                // Крышку сняли и поставили за контейнер.
                k.soft([0.05, 0.0, 0.03], [0.95, 0.74, 0.08], 0.012, rim, DOWN);
                if o.mark == Mark::Kept {
                    goods(k, [0.14, 0.86], 0.03, 0.55, h);
                }
            }
            for (x, side) in [(0.02, RIGHT), (0.95, LEFT)] {
                k.slab([x, 0.40, 0.42], [x + 0.03, 0.56, 0.58], rim, side);
            }
        }
    }
    mess(k, o);
}

fn locker(k: &mut Kit, h: u32, o: Doors) {
    let ink = Ink::Flat([SAFE, STEEL, OLIVE][(h >> 3) as usize % 3]);
    let steel = Ink::Flat(CHROME);
    if h & 1 == 0 {
        // Сейф: толстая дверца, лимб и ручка.
        k.soft([0.10, 0.03, 0.08], [0.90, 0.90, 0.74], 0.02, ink, o.front());
        if o.open() {
            frame(k, [0.10, 0.18, 0.82, 0.90], &[0.03, 0.12, 0.81, 0.90], 0.74, ink);
            nook(k, [0.18, 0.12, 0.16], [0.82, 0.81, 0.74], ink);
            plank(k, [0.18, 0.82], 0.5, [0.16, 0.66], steel);
            if o.mark == Mark::Kept {
                goods(k, [0.2, 0.8], 0.12, 0.5, h);
            }
        }
        for y in [0.2, 0.68] {
            k.rod([0.875, y, 0.78], [0.875, y + 0.08, 0.78], 0.018, 6, steel);
        }
        for x in [0.12, 0.80] {
            k.slab([x, 0.0, 0.12], [x + 0.08, 0.03, 0.7], Ink::Flat(BLACK), TOP | DOWN);
        }
        o.swing(k, 0.86, 0.80, true);
        k.soft([0.14, 0.08, 0.74], [0.86, 0.85, 0.81], 0.015, ink, o.back());
        k.rod([0.56, 0.54, 0.81], [0.56, 0.54, 0.84], 0.06, 12, steel);
        disc_z(k, [0.56, 0.54, 0.84], 0.06, Ink::Flat(BLACK));
        disc_z(k, [0.56, 0.54, 0.845], 0.02, steel);
        k.rod([0.30, 0.54, 0.81], [0.30, 0.54, 0.86], 0.018, 6, steel);
        k.rod([0.30, 0.62, 0.86], [0.30, 0.44, 0.86], 0.014, 6, steel);
        k.hinge = None;
    } else {
        // Железный шкафчик на два отделения с прорезями.
        k.soft([0.08, 0.05, 0.08], [0.92, 0.94, 0.78], 0.01, ink, o.front());
        if o.open() {
            frame(k, [0.08, 0.11, 0.89, 0.92], &[0.05, 0.09, 0.90, 0.94], 0.78, ink);
            nook(k, [0.11, 0.09, 0.11], [0.89, 0.90, 0.78], ink);
            plank(k, [0.11, 0.89], 0.68, [0.11, 0.7], ink);
            k.slab([0.49, 0.09, 0.11], [0.51, 0.90, 0.77], ink, TOP | DOWN | BACK);
            if o.mark == Mark::Kept {
                goods(k, [0.12, 0.48], 0.09, 0.5, h);
            }
        }
        k.slab([0.10, 0.0, 0.12], [0.90, 0.05, 0.74], Ink::Flat(BLACK), TOP | DOWN);
        for (x, right) in [(0.10, false), (0.505, true)] {
            // Петли по краям, ручки к середине.
            o.swing(k, if right { 0.90 } else { 0.10 }, 0.80, right);
            k.soft([x, 0.08, 0.78], [x + 0.395, 0.91, 0.80], 0.006, ink, o.back());
            for i in 0..4 {
                let y = 0.76 + i as f32 * 0.03;
                k.sheet([x + 0.10, y], [x + 0.295, y + 0.012], 0.8005, Ink::Flat(BLACK));
            }
            let grip = x + if right { 0.055 } else { 0.31 };
            k.soft([grip, 0.44, 0.80], [grip + 0.03, 0.56, 0.825], 0.006, steel, BACK);
        }
        k.hinge = None;
    }
    mess(k, o);
}

/// Коврик у порога: тёмная резина и ворс.
fn mat(k: &mut Kit, h: u32) {
    // Сдвинут ногами.
    k.at = [((h >> 3 & 7) as f32 - 3.5) * 0.01, 0.0, ((h >> 6 & 7) as f32 - 3.5) * 0.01];
    k.soft([0.10, 0.0, 0.18], [0.90, 0.016, 0.78], 0.006, Ink::Flat(RUBBER), DOWN);
    k.slab([0.14, 0.016, 0.22], [0.86, 0.026, 0.74], Ink::Flat([BROWN, WINE, OLIVE][h as usize % 3]), DOWN);
    for z in [0.27, 0.67] {
        k.flat([[0.17, 0.0265, z], [0.83, 0.0265, z], [0.83, 0.0265, z + 0.02], [0.17, 0.0265, z + 0.02]], [0.0, 1.0, 0.0], Ink::Flat(DARK));
    }
}
/// Верёвка: в верхней клетке уходит узлом на край крыши.
fn rope(k: &mut Kit, c: Cell, get: &impl Fn(Cell) -> B) {
    let ink = Ink::Flat(HONEY);
    k.rod([0.5, 0.0, 0.5], [0.5, 1.0, 0.5], 0.022, 6, ink);
    // По узлам удобнее держаться.
    if c[1] & 1 == 0 {
        k.soft([0.462, 0.46, 0.462], [0.538, 0.53, 0.538], 0.02, ink, 0);
    }
    if get(add(c, [0, 1, 0])) != B::Rope
        && let Some(turn) = (0..4).find(|&t| full(get(add(c, TURNS[t]))))
    {
        k.turn = turn;
        k.rod([0.5, 1.0, 0.48], [0.5, 1.03, 1.04], 0.022, 6, ink);
        k.soft([0.44, 1.0, 0.93], [0.56, 1.08, 1.06], 0.03, ink, DOWN);
        k.turn = 0;
    }
}
/// Почтовые ящики подъезда: два столбца дверец на стене, у каждой прорезь и замок.
fn mail(k: &mut Kit, h: u32, o: Doors) {
    let ink = Ink::Flat(BLUE);
    let steel = Ink::Flat(CHROME);
    k.soft([0.05, 0.70, 0.0], [0.95, 1.80, 0.26], 0.008, ink, BACK);
    for i in 0..8 {
        let (x, y) = (0.08 + (i % 2) as f32 * 0.43, 0.73 + (i / 2) as f32 * 0.265);
        let (x1, y1) = (x + 0.41, y + 0.245);
        // Открыт тот, который обыскали; у вынесенных до игроков сорвана и вторая дверца.
        let open = o.open() && i == (h >> 5 & 3) + 2;
        let torn = o.mark == Mark::Bare && i == (h >> 5 & 3) + 4;
        if open || torn {
            k.sheet([x, y], [x1, y1], 0.2615, Ink::Flat(BLACK));
            if o.mark == Mark::Kept && open {
                k.slab([x + 0.06, y + 0.01, 0.2], [x + 0.3, y + 0.05, 0.31], Ink::Flat(PAPER), BACK);
                k.slab([x + 0.09, y + 0.05, 0.2], [x + 0.28, y + 0.07, 0.29], Ink::Flat(CARD), BACK);
            }
        }
        if torn {
            continue;
        }
        if open {
            let (s, c) = f32::to_radians(if o.room { 105.0 } else { 28.0 }).sin_cos();
            k.hinge = Some([x, 0.262, s, c]);
        }
        k.soft([x, y, 0.258], [x1, y1, 0.270], 0.004, ink, if open { 0 } else { BACK });
        k.sheet([x + 0.07, y + 0.185], [x + 0.34, y + 0.2], 0.2705, Ink::Flat(BLACK));
        k.sheet([x + 0.33, y + 0.09], [x + 0.36, y + 0.12], 0.2705, steel);
        k.hinge = None;
    }
    // Из чужой прорези торчит газета.
    if h >> 9 & 1 == 0 {
        k.slab([0.17, 1.44, 0.24], [0.37, 1.455, 0.33], Ink::Flat(PAPER), BACK);
    }
}
/// Тело жильца: сидит спиной к стене, голова упала на грудь. Обысканному вывернули карманы.
fn remains(k: &mut Kit, h: u32, o: Doors) {
    let coat = Ink::Flat([NAVY, BROWN, OLIVE][(h >> 4) as usize % 3]);
    let (jeans, boot, skin) = (Ink::Flat([DARK, NAVY, GREY][(h >> 6) as usize % 3]), Ink::Flat(BLACK), Ink::Flat(BIRCH));
    // Завалился набок к косяку.
    k.at = [((h >> 8 & 7) as f32 - 3.5) * 0.02, 0.0, 0.0];
    k.soft([0.31, 0.0, 0.08], [0.69, 0.2, 0.42], 0.05, jeans, DOWN | BACK);
    k.soft([0.30, 0.15, 0.03], [0.70, 0.66, 0.29], 0.07, coat, BACK);
    k.soft([0.25, 0.54, 0.05], [0.75, 0.70, 0.27], 0.06, coat, BACK);
    // Голова и вязаная шапка.
    k.soft([0.42, 0.66, 0.12], [0.58, 0.87, 0.32], 0.06, skin, 0);
    k.soft([0.405, 0.78, 0.10], [0.595, 0.93, 0.31], 0.06, Ink::Flat([WINE, DARK, GREEN][(h >> 11) as usize % 3]), 0);
    for (x, out) in [(0.28, -1.0), (0.72, 1.0)] {
        // Руки лежат на полу ладонями вверх.
        k.cone([x, 0.62, 0.16], [x + 0.05 * out, 0.30, 0.20], 0.06, 0.052, 7, coat);
        k.cone([x + 0.05 * out, 0.32, 0.19], [x + 0.02 * out, 0.06, 0.44], 0.052, 0.042, 7, coat);
        k.soft([x + 0.02 * out - 0.035, 0.0, 0.42], [x + 0.02 * out + 0.035, 0.07, 0.53], 0.02, skin, DOWN);
    }
    for (x, turn) in [(0.40, -0.05), (0.60, 0.06)] {
        k.cone([x, 0.10, 0.34], [x + turn, 0.075, 0.90], 0.085, 0.06, 8, jeans);
        k.soft([x + turn - 0.05, 0.0, 0.86], [x + turn + 0.05, 0.21, 0.98], 0.03, boot, DOWN);
    }
    if o.open() {
        // Куртка распахнута, рядом бумажник и мелочь из карманов.
        k.soft([0.43, 0.20, 0.27], [0.57, 0.60, 0.30], 0.01, Ink::Flat(GREY), BACK);
        k.soft([0.88, 0.0, 0.50], [1.0, 0.02, 0.59], 0.006, Ink::Flat(BROWN), DOWN);
        for (x, z) in [(0.84, 0.64), (0.93, 0.68)] {
            k.flat([[x, 0.006, z], [x + 0.07, 0.006, z + 0.02], [x + 0.05, 0.006, z + 0.12], [x - 0.02, 0.006, z + 0.1]], [0.0, 1.0, 0.0], Ink::Flat(PAPER));
        }
    }
}

/// Плоские кольца лицом вверх: радиус и высота по точкам от края к середине.
fn rings(k: &mut Kit, x: f32, z: f32, line: &[(f32, f32)], n: usize, ink: Ink) {
    let rows: Vec<Vec<V3>> = line.iter().map(|&(r, y)| (0..=n).map(|i| {
        let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
        [x + c * r, y, z + s * r]
    }).collect()).collect();
    k.skin(&rows, Out::To([0.0, 1.0, 0.0]), ink);
}
/// Плита для «Ультра»: чугунные блины с кольцами или газовые горелки под решёткой, бортик, ручки с рисками, дверца с щелью и рамой.
fn range(k: &mut Kit, set: u32, own: u32) {
    let ink = if set & 3 == 0 { Ink::Flat(CREAM) } else { Ink::Tex(L::Enamel) };
    let (steel, black, iron) = (Ink::Flat(CHROME), Ink::Flat(BLACK), Ink::Flat(RUBBER));
    k.slab([0.08, 0.05, 0.05], [0.92, 0.87, 0.80], ink, TOP | FRONT);
    k.slab([0.10, 0.0, 0.08], [0.90, 0.05, 0.74], black, TOP | DOWN);
    // За дверцами темно: по краям видна щель.
    k.sheet([0.08, 0.05], [0.92, 0.87], 0.80, black);
    k.soft([0.088, 0.205, 0.803], [0.912, 0.685, 0.836], 0.012, ink, BACK);
    k.soft([0.088, 0.055, 0.803], [0.912, 0.195, 0.830], 0.012, ink, BACK);
    k.slab([0.40, 0.165, 0.830], [0.60, 0.177, 0.842], steel, BACK);
    // Окно духовки в стальной раме, за стеклом решётка.
    for (lo, hi) in [([0.19, 0.27], [0.81, 0.285]), ([0.19, 0.545], [0.81, 0.56]), ([0.19, 0.285], [0.205, 0.545]), ([0.795, 0.285], [0.81, 0.545])] {
        k.slab([lo[0], lo[1], 0.836], [hi[0], hi[1], 0.842], steel, BACK);
    }
    k.sheet([0.205, 0.285], [0.795, 0.545], 0.837, Ink::Flat(SCREEN));
    for y in [0.36, 0.45] {
        k.sheet([0.215, y], [0.785, y + 0.004], 0.8375, Ink::Flat(DARK));
    }
    k.rod([0.17, 0.625, 0.878], [0.83, 0.625, 0.878], 0.011, 12, steel);
    for x in [0.2, 0.8] {
        k.cone([x, 0.625, 0.834], [x, 0.625, 0.878], 0.013, 0.008, 8, steel);
    }
    // Панель с ручками: юбка, барабан, гребень и риска над каждой.
    k.soft([0.08, 0.698, 0.79], [0.92, 0.872, 0.845], 0.014, ink, BACK);
    let grip = if set >> 2 & 1 == 0 { black } else { Ink::Flat(MILK) };
    for i in 0..5 {
        let (x, y) = (0.20 + i as f32 * 0.15, 0.775);
        k.cone([x, y, 0.845], [x, y, 0.850], 0.033, 0.031, 16, steel);
        disc_z(k, [x, y, 0.850], 0.031, steel);
        k.cone([x, y, 0.850], [x, y, 0.868], 0.025, 0.021, 16, grip);
        disc_z(k, [x, y, 0.868], 0.021, grip);
        // Одну забыли повёрнутой.
        let (s, q) = if (own >> 3 & 7) as usize == i { (0.75, 0.66) } else { (0.0f32, 1.0f32) };
        let at = |a: f32, b: f32, z: f32| [x + a * q + b * s, y - a * s + b * q, z];
        let (w, h) = (0.0055, 0.021);
        k.flat([at(-w, -h, 0.884), at(w, -h, 0.884), at(w, h, 0.884), at(-w, h, 0.884)], [0.0, 0.0, 1.0], grip);
        k.flat([at(-w, -h, 0.866), at(-w, h, 0.866), at(-w, h, 0.884), at(-w, -h, 0.884)], [-q, s, 0.0], grip);
        k.flat([at(w, -h, 0.866), at(w, h, 0.866), at(w, h, 0.884), at(w, -h, 0.884)], [q, -s, 0.0], grip);
        k.flat([at(-w, h, 0.866), at(w, h, 0.866), at(w, h, 0.884), at(-w, h, 0.884)], [s, q, 0.0], grip);
        k.sheet([x - 0.002, y + 0.040], [x + 0.002, y + 0.054], 0.8455, black);
    }
    // Стол плиты утоплен, по краю бортик: пролитое не стекает.
    k.slab([0.08, 0.86, 0.05], [0.92, 0.873, 0.845], ink, DOWN | FRONT);
    for (lo, hi) in [([0.08, 0.05], [0.92, 0.074]), ([0.08, 0.815], [0.92, 0.845]), ([0.08, 0.074], [0.104, 0.815]), ([0.896, 0.074], [0.92, 0.815])] {
        k.soft([lo[0], 0.866, lo[1]], [hi[0], 0.886, hi[1]], 0.011, ink, DOWN);
    }
    let gas = set >> 3 & 1 == 0;
    for (i, (x, z)) in [(0.305, 0.26), (0.695, 0.26), (0.305, 0.63), (0.695, 0.63)].into_iter().enumerate() {
        let lid = if gas {
            // Чаша, рассекатель с прорезями, крышка и решётка на ножках.
            rings(k, x, z, &[(0.085, 0.873), (0.082, 0.878), (0.07, 0.878), (0.052, 0.8745), (0.0, 0.8745)], 20, steel);
            let r = if i % 3 == 0 { 0.046 } else { 0.036 };
            k.lathe(x, z, &[(r, 0.8745), (r, 0.892), (r - 0.004, 0.894), (0.0, 0.894)], 18, Ink::Flat(TIN));
            for j in 0..12 {
                let (s, q) = (j as f32 / 12.0 * TAU).sin_cos();
                k.rod([x + q * (r - 0.004), 0.887, z + s * (r - 0.004)], [x + q * (r + 0.0015), 0.887, z + s * (r + 0.0015)], 0.0028, 4, black);
            }
            k.lathe(x, z, &[(r - 0.006, 0.894), (r - 0.005, 0.899), (r - 0.010, 0.902), (0.0, 0.9025)], 18, iron);
            let (a, y) = (0.150, 0.912);
            for (p, q) in [([-a, -a], [a, -a]), ([a, -a], [a, a]), ([a, a], [-a, a]), ([-a, a], [-a, -a])] {
                k.rod([x + p[0], y, z + p[1]], [x + q[0], y, z + q[1]], 0.0055, 6, iron);
                k.rod([x + p[0], 0.873, z + p[1]], [x + p[0], y + 0.004, z + p[1]], 0.006, 6, iron);
                let m = [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5];
                k.rod([x + m[0], y, z + m[1]], [x + m[0] * 0.27, y + 0.002, z + m[1] * 0.27], 0.0055, 6, iron);
            }
            0.918
        } else {
            // Блин в стальном кольце, на чугуне проточки.
            let r = if i % 3 == 0 { 0.112 } else { 0.092 };
            rings(k, x, z, &[(r + 0.014, 0.873), (r + 0.012, 0.879), (r + 0.004, 0.880), (r + 0.001, 0.876)], 28, steel);
            k.lathe(x, z, &[(r, 0.874), (r, 0.888), (r - 0.004, 0.892)], 28, iron);
            for (a, b) in [(r - 0.004, r * 0.78), (r * 0.75, r * 0.58), (r * 0.55, r * 0.36)] {
                rings(k, x, z, &[(a, 0.892), (b, 0.892)], 28, iron);
                rings(k, x, z, &[(b, 0.892), (b - 0.0012, 0.8895), (b - r * 0.03, 0.892)], 28, black);
            }
            k.disc([x, 0.8895, z], r * 0.33, 16, true, if i == 1 { Ink::Flat(WINE) } else { black });
            0.892
        };
        let h = hash([own as i32, i as i32, 5], 3);
        if h.is_multiple_of(4) {
            stuff(k, if h >> 4 & 1 == 0 { 9 } else { 10 }, [x, lid, z], h >> 6);
        }
    }
    // Крышка откинута к стене на двух петлях.
    k.soft([0.09, 0.895, 0.022], [0.91, 1.25, 0.046], 0.011, ink, 0);
    for x in [0.2, 0.8] {
        k.rod([x - 0.03, 0.888, 0.040], [x + 0.03, 0.888, 0.040], 0.010, 8, steel);
    }
}

/// Скатерть для «Ультра»: ткань перегибается через край стола и висит складками, углы свисают ниже.
fn tablecloth(k: &mut Kit, top: f32, set: u32, cloth: Ink) {
    const SIDE: usize = 20;
    // Обход края: сторона, скруглённый угол и так четыре раза. Точка, наружу и насколько это угол.
    let rim: Vec<([f32; 2], [f32; 2], f32)> = (0..=SIDE * 4)
        .map(|i| {
            let (n, f) = (i / SIDE % 4, (i % SIDE) as f32 / SIDE as f32);
            let (half, r) = (0.482, 0.05);
            // От середины стороны до середины следующей.
            let t = (f - 0.5) * 2.0;
            let turn = ((t.abs() - 0.86) / 0.14).max(0.0) * t.signum();
            let (s, q) = (turn * TAU / 8.0).sin_cos();
            let along = t.clamp(-0.86, 0.86) / 0.86 * (half - r) + s * r;
            let (p, o) = ([along, half - r + q * r], [s, q]);
            let spin = |v: [f32; 2]| (0..n).fold(v, |v, _| [v[1], -v[0]]);
            (spin(p), spin(o), t.abs().powi(6))
        })
        .collect();
    let wave = |i: usize| {
        let a = i as f32 / (SIDE * 4) as f32 * TAU;
        0.6 * (a * 14.0 + (set & 7) as f32).sin() + 0.4 * (a * 9.0 + 1.3).sin()
    };
    let row = |down: f32, out: f32, fold: f32| -> Vec<V3> {
        rim.iter().enumerate().map(|(i, (p, o, corner))| {
            let d = out + fold * wave(i) + 0.012 * corner * (down * 5.0);
            [0.5 + p[0] + o[0] * d, top + 0.005 - down * (1.0 + 0.30 * corner), 0.5 + p[1] + o[1] * d]
        }).collect()
    };
    let hem = row(0.0, -0.012, 0.0);
    // Верх веером из середины: край у него тот же, что у складок.
    for w in hem.windows(3).step_by(2) {
        k.put([[0.5, top + 0.005, 0.5], w[0], w[1], w[2]], [[0.0, 1.0, 0.0]; 4], cloth);
    }
    k.skin(&[hem, row(0.004, -0.002, 0.0), row(0.018, 0.004, 0.001), row(0.08, 0.010, 0.006), row(0.16, 0.017, 0.012), row(0.235, 0.022, 0.017)], Out::From([0.5, top - 0.15, 0.5]), cloth);
}

fn stove(k: &mut Kit, set: u32, own: u32) {
    if k.fine {
        return range(k, set, own);
    }
    let ink = if set & 3 == 0 { Ink::Flat(CREAM) } else { Ink::Tex(L::Enamel) };
    let (steel, black) = (Ink::Flat(CHROME), Ink::Flat(BLACK));
    k.soft([0.08, 0.05, 0.05], [0.92, 0.87, 0.80], 0.012, ink, TOP);
    k.slab([0.10, 0.0, 0.08], [0.90, 0.05, 0.74], black, TOP | DOWN);
    // Духовка: дверца с окном и ручкой, панель с кранами.
    k.soft([0.10, 0.20, 0.80], [0.90, 0.68, 0.83], 0.01, ink, BACK);
    k.sheet([0.22, 0.30], [0.78, 0.55], 0.833, Ink::Flat(SCREEN));
    k.rod([0.18, 0.62, 0.865], [0.82, 0.62, 0.865], 0.012, 6, steel);
    for x in [0.2, 0.8] {
        k.rod([x, 0.62, 0.83], [x, 0.62, 0.865], 0.008, 4, steel);
    }
    k.soft([0.10, 0.07, 0.80], [0.90, 0.185, 0.82], 0.008, ink, BACK);
    k.soft([0.08, 0.70, 0.79], [0.92, 0.86, 0.84], 0.012, ink, BACK);
    for i in 0..5 {
        let x = 0.20 + i as f32 * 0.15;
        k.cone([x, 0.78, 0.84], [x, 0.78, 0.87], 0.028, 0.022, 8, if set >> 2 & 1 == 0 { black } else { steel });
        disc_z(k, [x, 0.78, 0.87], 0.022, if set >> 2 & 1 == 0 { black } else { steel });
    }
    k.slab([0.08, 0.86, 0.05], [0.92, 0.875, 0.84], ink, DOWN);
    let gas = set >> 3 & 1 == 0;
    for (i, (x, z)) in [(0.30, 0.25), (0.70, 0.25), (0.30, 0.62), (0.70, 0.62)].into_iter().enumerate() {
        if gas {
            // Конфорка и решётка.
            k.lathe(x, z, &[(0.05, 0.875), (0.05, 0.89), (0.035, 0.895), (0.0, 0.895)], 8, black);
            for (dx, dz) in [(0.14, 0.0), (0.0, 0.14)] {
                k.rod([x - dx, 0.905, z - dz], [x + dx, 0.905, z + dz], 0.007, 4, black);
            }
        } else {
            k.lathe(x, z, &[(0.10, 0.875), (0.10, 0.886), (0.09, 0.89), (0.0, 0.89)], 12, Ink::Flat(IRON_DARK));
        }
        let h = hash([own as i32, i as i32, 5], 3);
        if h.is_multiple_of(4) {
            stuff(k, if h >> 4 & 1 == 0 { 9 } else { 10 }, [x, if gas { 0.91 } else { 0.89 }, z], h >> 6);
        }
    }
    // Крышка откинута к стене.
    k.soft([0.09, 0.87, 0.03], [0.91, 1.24, 0.05], 0.008, ink, 0);
}
const IRON_DARK: usize = RUBBER;

fn sink(k: &mut Kit, kitchen: bool, d: &Dress) {
    let set = d.set;
    if !kitchen && wet::basin(k, d) {
        return;
    }
    let steel = Ink::Flat(CHROME);
    let (y, z0, z1);
    if kitchen {
        counter(k, d, false, Doors { mark: Mark::Shut, room: false, floor: false, h: 0 });
        let rim = if d.look.is_some() { 0.87 } else { 0.94 };
        (y, z0, z1) = (0.89, 0.20, 0.80);
        // Мойка врезана в столешницу: столешница с дырой.
        let top = worktop(d);
        for (lo, hi) in [([0.0, 0.02], [1.0, 0.18]), ([0.0, 0.78], [1.0, rim]), ([0.0, 0.18], [0.16, 0.78]), ([0.84, 0.18], [1.0, 0.78])] {
            k.put([[lo[0], 0.90, hi[1]], [hi[0], 0.90, hi[1]], [hi[0], 0.90, lo[1]], [lo[0], 0.90, lo[1]]], [[0.0, 1.0, 0.0]; 4], top);
        }
        k.slab([0.0, 0.86, 0.80], [1.0, 0.90, rim], top, TOP | BACK | LEFT | RIGHT);
        // Торцы столешницы: рядом бывает плита, она уже клетки.
        for (x, e) in [(0.0, -1.0), (1.0, 1.0)] {
            k.flat([[x, 0.86, 0.02], [x, 0.86, rim], [x, 0.90, rim], [x, 0.90, 0.02]], [e, 0.0, 0.0], top);
        }
        let basin = |d: f32, y: f32| hoop([0.13, 0.15], [0.87, 0.81], 0.10, d, y);
        let tin = if set >> 7 & 1 == 0 { Ink::Tex(L::Enamel) } else { Ink::Flat(TIN) };
        k.skin(&[basin(0.0, 0.902), basin(0.005, 0.91), basin(0.03, 0.91)], Out::To([0.0, 1.0, 0.0]), tin);
        k.skin(&[basin(0.03, 0.91), basin(0.045, 0.88), basin(0.07, 0.75)], Out::Into([0.5, 0.95, 0.48]), tin);
        fill(k, &basin(0.07, 0.75), true, tin);
        k.disc([0.5, 0.752, 0.48], 0.028, 8, true, Ink::Flat(BLACK));
    } else {
        // Умывальник на ноге.
        let ink = Ink::Tex(L::Enamel);
        (y, z0, z1) = (0.86, 0.12, 0.62);
        let ring = |d: f32, y: f32| hoop([0.16, 0.0], [0.84, 0.62], 0.22, d, y);
        k.skin(&[ring(0.20, 0.62), ring(0.06, 0.70), ring(0.0, 0.80), ring(0.0, 0.85), ring(0.015, 0.865)], Out::From([0.5, 0.75, 0.3]), ink);
        k.skin(&[ring(0.015, 0.865), ring(0.07, 0.86)], Out::To([0.0, 1.0, 0.0]), ink);
        k.skin(&[ring(0.07, 0.86), ring(0.09, 0.82), ring(0.17, 0.73)], Out::Into([0.5, 0.9, 0.3]), ink);
        fill(k, &ring(0.17, 0.73), true, ink);
        k.disc([0.5, 0.732, 0.3], 0.022, 8, true, Ink::Flat(BLACK));
        if set & 1 == 0 {
            k.lathe(0.5, 0.26, &[(0.12, 0.0), (0.10, 0.06), (0.075, 0.3), (0.10, 0.66)], 10, ink);
        } else {
            // Без ноги: видны трубы и колено.
            k.rod([0.5, 0.7, 0.3], [0.5, 0.42, 0.3], 0.02, 7, steel);
            k.rod([0.5, 0.42, 0.3], [0.5, 0.46, 0.0], 0.02, 7, steel);
            for x in [0.4, 0.6] {
                k.rod([x, 0.25, 0.02], [x, 0.68, 0.06], 0.009, 5, steel);
            }
        }
    }
    let back = z0 - 0.06;
    k.lathe(0.5, back, &[(0.03, y), (0.024, y + 0.05), (0.0, y + 0.06)], 8, steel);
    k.rod([0.5, y + 0.04, back], [0.5, y + if kitchen { 0.24 } else { 0.10 }, back + 0.02], 0.012, 6, steel);
    let (h, reach) = (if kitchen { 0.24 } else { 0.10 }, (z1 - z0) * 0.38);
    k.rod([0.5, y + h, back + 0.02], [0.5, y + h, back + reach], 0.012, 6, steel);
    k.rod([0.5, y + h + 0.004, back + reach - 0.004], [0.5, y + h - 0.045, back + reach + 0.01], 0.013, 6, steel);
    for (x, c) in [(0.42, BLUE), (0.58, RED)] {
        k.lathe(x, back, &[(0.012, y), (0.012, y + 0.03), (0.026, y + 0.035), (0.026, y + 0.05), (0.01, y + 0.055)], 7, steel);
        k.disc([x, y + 0.056, back], 0.011, 6, true, Ink::Flat(c));
    }
}

fn toilet(k: &mut Kit, h: u32) {
    let ink = Ink::Tex(L::Enamel);
    // Чаша: овалы, вытянутые вперёд.
    let oval = |r: f32, y: f32, z: f32| -> Vec<V3> {
        (0..=14).map(|i| {
            let (s, c) = (i as f32 / 14.0 * TAU).sin_cos();
            [0.5 + c * r, y, z + s * r * if s > 0.0 { 1.35 } else { 1.0 }]
        }).collect()
    };
    k.skin(&[oval(0.13, 0.0, 0.40), oval(0.115, 0.06, 0.40), oval(0.11, 0.16, 0.42), oval(0.18, 0.33, 0.45), oval(0.19, 0.38, 0.46), oval(0.18, 0.40, 0.46)], Out::From([0.5, 0.2, 0.44]), ink);
    k.skin(&[oval(0.18, 0.40, 0.46), oval(0.125, 0.40, 0.46)], Out::To([0.0, 1.0, 0.0]), ink);
    k.skin(&[oval(0.125, 0.40, 0.46), oval(0.10, 0.30, 0.46), oval(0.04, 0.22, 0.44)], Out::Into([0.5, 0.45, 0.46]), ink);
    k.disc([0.5, 0.25, 0.46], 0.085, 10, true, Ink::Flat(GLASS));
    let lid = Ink::Flat([WHITE, BROWN, BLACK][(h >> 3) as usize % 3]);
    // Сиденье; крышка поднята или её нет.
    k.skin(&[oval(0.185, 0.405, 0.46), oval(0.185, 0.42, 0.46), oval(0.17, 0.428, 0.46)], Out::From([0.5, 0.3, 0.46]), lid);
    k.skin(&[oval(0.17, 0.428, 0.46), oval(0.12, 0.425, 0.46)], Out::To([0.0, 1.0, 0.0]), lid);
    if h & 3 != 0 {
        let up: Vec<V3> = (0..=10).map(|i| {
            let (s, c) = (i as f32 / 10.0 * TAU).sin_cos();
            [0.5 + c * 0.18, 0.62 + s * 0.2, 0.245 - s * 0.03]
        }).collect();
        for e in [1.0, -1.0] {
            for i in (0..10).step_by(2) {
                k.flat([[0.5, 0.62, 0.245], up[i], up[i + 1], up[i + 2]], [0.0, 0.0, e], lid);
            }
        }
    }
    k.slab([0.40, 0.18, 0.02], [0.60, 0.40, 0.30], ink, DOWN | BACK);
    if h >> 2 & 1 == 0 {
        // Бачок сзади.
        k.soft([0.28, 0.42, 0.02], [0.72, 0.80, 0.20], 0.025, ink, 0);
        k.soft([0.265, 0.80, 0.01], [0.735, 0.835, 0.215], 0.012, ink, 0);
        k.lathe(0.5, 0.11, &[(0.025, 0.835), (0.025, 0.85), (0.0, 0.855)], 8, Ink::Flat(CHROME));
    } else {
        // Бачок под потолком и цепочка.
        k.soft([0.26, 1.62, 0.0], [0.74, 1.94, 0.22], 0.025, ink, 0);
        k.rod([0.5, 0.38, 0.06], [0.5, 1.63, 0.06], 0.022, 7, Ink::Flat(IRON));
        k.rod([0.70, 1.66, 0.18], [0.70, 1.12, 0.18], 0.003, 3, Ink::Flat(CHROME));
        k.cone([0.70, 1.12, 0.18], [0.70, 1.04, 0.18], 0.008, 0.016, 6, Ink::Flat(BROWN));
    }
}

/// Из чего сделан марш.
#[derive(Clone, Copy, PartialEq)]
enum Flight {
    Wood,
    Concrete,
    /// Эскалатор: стоит на железной раме.
    Steel,
}

/// Лестница: в подъезде и на улице бетон и железные перила, в доме доски на тетивах, в торговом центре эскалатор.
/// Весь марш до самого пола снизу косой, перила начинаются и кончаются столбиком.
fn stair(k: &mut Kit, c: Cell, get: &impl Fn(Cell) -> B) {
    k.turn = crate::blocks::climb(c, get);
    let ahead = TURNS[k.turn];
    let step = |n: i32| add(c, [ahead[0] * n, n, ahead[2] * n]);
    // Нижняя ступень марша: по полу под ней видно, что это за лестница.
    let low = (0..8).take_while(|n| get(step(-n)) == B::Stair).last().unwrap_or(0);
    let (first, last) = (low == 0, get(step(1)) != B::Stair);
    let ground = get(add(step(-low), [0, -1, 0]));
    let flights = (0..NY).filter(|y| get([c[0], *y, c[2]]) == B::Stair).count();
    let make = match ground {
        B::Metal => Flight::Steel,
        B::Tile | B::Walk | B::Asphalt | B::Mark | B::Concrete | B::Granite | B::Gravel | B::Panel => Flight::Concrete,
        _ if flights < 3 => Flight::Wood,
        _ => Flight::Concrete,
    };
    let wood = make == Flight::Wood;
    let right = TURNS[(k.turn + 1) % 4];
    let sides = [right, right.map(|v| -v)].map(|d| add(c, d));
    // Рядом такой же марш: ступени идут сплошь. Рядом стена: перил нет.
    let twin = sides.map(|n| get(n) == B::Stair && crate::blocks::climb(n, get) == k.turn);
    let open = [0, 1].map(|i| !twin[i] && !full(get(sides[i])));
    let (tread, riser) = match make {
        Flight::Wood => (Ink::Side(L::Wood), Ink::Side(L::WoodD)),
        Flight::Concrete => (Ink::Tex(L::Concrete), Ink::Tex(L::Concrete)),
        Flight::Steel => (Ink::Flat(STEEL), Ink::Flat(IRON)),
    };
    // Толщина тетивы или щитка: доски ступеней кончаются в ней, а не торчат наружу.
    let board = if make == Flight::Concrete { 0.0 } else { 0.06 };
    let (l, r) = (if twin[1] { 0.0 } else { board * 0.5 }, if twin[0] { 1.0 } else { 1.0 - board * 0.5 });
    let skip = FRONT | if open[0] && board == 0.0 { 0 } else { RIGHT } | if open[1] && board == 0.0 { 0 } else { LEFT };
    for i in 0..4 {
        let (y, z) = ((i + 1) as f32 * 0.25, i as f32 * 0.25);
        k.sheet_back([l, y - 0.25], [r, y - 0.03], z, riser);
        match make {
            // Ступень нависает над подступёнком.
            Flight::Wood => k.soft([l, y - 0.035, z - 0.03], [r, y, z + 0.25], 0.008, tread, skip),
            Flight::Concrete => k.slab([l, y - 0.03, z - 0.012], [r, y, z + 0.25], tread, skip),
            Flight::Steel => {
                k.slab([l, y - 0.03, z], [r, y, z + 0.25], tread, skip);
                // Жёлтая кромка, как на настоящем эскалаторе.
                k.slab([l, y - 0.028, z - 0.004], [r, y + 0.002, z + 0.018], Ink::Flat(BRASS), skip);
            }
        }
        for (s, x) in [(0, 1.0), (1, 0.0)] {
            if open[s] && make == Flight::Concrete {
                let n = [if s == 0 { 1.0 } else { -1.0 }, 0.0, 0.0];
                let low = |z: f32| if first { (z - 0.2).max(0.0) } else { z - 0.2 };
                k.flat([[x, low(z), z], [x, low(z + 0.25), z + 0.25], [x, y - 0.03, z + 0.25], [x, y - 0.03, z]], n, riser);
            }
        }
    }
    // Снизу марш ровный, без зубцов.
    let ink = match make {
        Flight::Wood => Ink::Side(L::Wood),
        Flight::Concrete => Ink::Tex(L::Ceiling),
        Flight::Steel => Ink::Flat(IRON),
    };
    // Прошлая клетка марша кончается на 0,2 ниже этой: без хвоста вниз между клетками видно насквозь.
    let (y, z) = if first { (0.0, 0.2) } else { (-0.2, 0.0) };
    // Низ косой доски рисует она сама.
    let edge = |s: usize| if twin[s] { 0.0 } else { board };
    let (a, b) = (edge(1), 1.0 - edge(0));
    k.flat([[a, y, z], [b, y, z], [b, 0.8, 1.0], [a, 0.8, 1.0]], [0.0, -1.0, 1.0], ink);
    // Торец верхней ступени.
    if last && !full(get(add(c, ahead))) {
        k.sheet([0.0, 0.8], [1.0, 1.0], 1.0, riser);
    }
    for s in [0, 1] {
        if twin[s] {
            continue;
        }
        let at = |v: f32| if s == 0 { 1.0 - v } else { v };
        if board > 0.0 {
            // Косая доска вдоль края: ступени уходят в неё торцами. У эскалатора щиток выше, до поручня.
            let (a, b) = (at(0.0).min(at(board)), at(0.0).max(at(board)));
            let (top, ink) = if wood { (0.31, Ink::Side(L::WoodD)) } else { (0.95, Ink::Flat(GREY)) };
            // Нижний край косой, но в пол не уходит.
            let line = |x: f32| if first { vec![[[x, 0.0, 0.0], [x, 0.0, 0.2], [x, top + 0.2, 0.2], [x, top, 0.0]], [[x, 0.0, 0.2], [x, 0.8, 1.0], [x, top + 1.0, 1.0], [x, top + 0.2, 0.2]]] } else { vec![[[x, -0.2, 0.0], [x, 0.8, 1.0], [x, top + 1.0, 1.0], [x, top, 0.0]]] };
            for (x, n) in [(a, -1.0), (b, 1.0)] {
                for q in line(x) {
                    k.flat(q, [n, 0.0, 0.0], ink);
                }
            }
            k.flat([[a, top, 0.0], [b, top, 0.0], [b, top + 1.0, 1.0], [a, top + 1.0, 1.0]], [0.0, 1.0, -1.0], ink);
            let (z, y) = if first { (0.2, 0.0) } else { (0.0, -0.2) };
            k.flat([[a, y, z], [b, y, z], [b, 0.8, 1.0], [a, 0.8, 1.0]], [0.0, -1.0, 1.0], ink);
            if first {
                k.sheet_back([a, 0.0], [b, top], 0.0, ink);
            }
            if last {
                k.sheet([a, 0.8], [b, top + 1.0], 1.0, ink);
            }
        }
        if make == Flight::Steel {
            // Поручень на щитке: внизу и вверху заворачивает.
            let x = at(board * 0.5);
            k.rod([x, 0.97, 0.0], [x, 1.97, 1.0], 0.045, 6, Ink::Flat(BLACK));
            continue;
        }
        if !open[s] {
            continue;
        }
        let x = at(0.035);
        let (post, rail) = if wood { (Ink::Tex(L::Wood), Ink::Side(L::WoodD)) } else { (Ink::Flat([GREY, SKY, BROWN][flights % 3]), Ink::Flat(BROWN)) };
        let foot = |z: f32| 0.25 + (z * 4.0_f32).floor() * 0.25 - 0.02;
        if wood {
            for z in [0.125, 0.375, 0.625, 0.875] {
                k.rod([x, foot(z), z], [x, z + 1.0, z], 0.017, 5, post);
            }
        } else {
            for z in [0.125, 0.625] {
                k.rod([x, foot(z), z], [x, z + 1.0, z], 0.010, 4, post);
            }
            for z in [0.375, 0.875] {
                k.rod([x, z + 0.33, z], [x, z + 1.0, z], 0.007, 4, post);
            }
            let from = if first { 0.045 } else { 0.0 };
            k.rod([x, from + 0.33, from], [x, 1.33, 1.0], 0.009, 4, post);
        }
        // Столбики на концах держат поручень.
        let half = if wood { 0.04 } else { 0.022 };
        let mut end = |z: f32, y: f32, top: f32| {
            k.soft([(x - half).max(0.0), y, z - half], [(x + half).min(1.0), top, z + half], if wood { 0.008 } else { 0.0 }, if wood { rail } else { post }, 0);
        };
        if first {
            end(0.045, 0.0, 1.10);
        }
        if last {
            end(0.955, 0.97, 2.01);
        }
        k.rod([x, 1.0, 0.0], [x, 2.0, 1.0], if wood { 0.028 } else { 0.022 }, 7, rail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [B; 22] = [B::Bed, B::Sofa, B::Table, B::Chair, B::Tv, B::Bath, B::Fridge, B::Cabinet, B::Wardrobe, B::MedBox, B::Shelf, B::Crate, B::Locker, B::Stove, B::Sink, B::Toilet, B::Stair, B::Prop, B::Mat, B::Mail, B::Remains, B::Rope];

    /// Комнаты для проверки: казённая и жилые всех стилей.
    fn rooms() -> Vec<Option<Style>> {
        let lived = crate::taste::LOOKS.into_iter().flat_map(|l| (0..10u32).map(move |n| Some(crate::decor::lodging([Use::Living, Use::Kitchen, Use::Bath, Use::Sleep][n as usize % 4], l, n * 0x2E5 + n * 16))));
        [None].into_iter().chain(lived).collect()
    }

    /// Каждый предмет рисуется при любом повороте и месте и не вылезает за свои клетки в проход.
    #[test]
    fn furniture_stays_in_place() {
        for (b, room) in ALL.into_iter().flat_map(|b| rooms().into_iter().map(move |r| (b, r))) {
            assert!(redone(b));
            for (n, d) in TURNS.iter().enumerate() {
                for i in 0..if room.is_some() { 4 } else { 40 } {
                    let at = [i * 7, 9, n as i32 * 5];
                    // Стена за спиной, вторая половина рядом, верхняя над нижней.
                    let get = |c: Cell| {
                        if c == [at[0] - d[0], at[1], at[2] - d[2]] {
                            B::Brick
                        } else if c == at || matches!(b, B::Bed | B::Bath) && c == add(at, *d) || matches!(b, B::Fridge | B::Wardrobe | B::Shelf | B::Prop | B::Mail) && c == add(at, [0, 1, 0]) {
                            b
                        } else {
                            B::Air
                        }
                    };
                    for v in [Grade::STREET, Grade::ROOM, Grade::Plain, Grade::Rich].map(|g| furnish(b, at, &get, room.as_ref(), Mark::Shut, g)) {
                        assert!(!v.is_empty(), "{b:?} пропал");
                        for p in v.iter().flat_map(|q| q.at) {
                            let long = matches!(b, B::Bed | B::Bath);
                            let hi = |a: usize| if long { d[a].max(0) as f32 } else { 0.0 } + 1.07;
                            let lo = |a: usize| if long { d[a].min(0) as f32 } else { 0.0 } - 0.07;
                            assert!(p[0] > lo(0) && p[0] < hi(0) && p[2] > lo(2) && p[2] < hi(2) && p[1] > -0.01 && p[1] < 2.3, "{b:?} {:?} {p:?}", room.as_ref().map(|r| (r.kind, r.owner)));
                        }
                    }
                }
            }
        }
    }

    /// Издали стоит та же вещь, что вблизи: те же края и те же краски на тех же местах. Иначе на подходе видна подмена.
    #[test]
    fn far_furniture_is_the_same() {
        let (mut plain, mut few) = (0, 0);
        for b in ALL.into_iter().chain(pieces::ALL) {
            for room in rooms() {
                for i in 0..4 {
                    let at = [i * 7, 9, i * 5];
                    let get = |c: Cell| if c == [at[0], at[1], at[2] - 1] { B::Brick } else if c == at || matches!(b, B::Bed | B::Bath) && c == add(at, [0, 0, 1]) || pieces::wide(b) && c == add(at, [1, 0, 0]) || b.high() && c == add(at, [0, 1, 0]) { b } else { B::Air };
                    for mark in [Mark::Shut, Mark::Empty] {
                        let [street, far, near] = [Grade::STREET, Grade::ROOM, Grade::Plain].map(|g| furnish(b, at, &get, room.as_ref(), mark, g));
                        assert!(street.len() <= far.len() && far.len() <= near.len(), "{b:?}");
                        (plain, few) = (plain + near.len(), few + street.len());
                        // С каждой из шести сторон: где край и сколько какой краски видно.
                        let edge = |v: &[Quad], a: usize, s: f32| v.iter().flat_map(|q| q.at).map(|p| p[a] * s).fold(f32::MIN, f32::max);
                        for (a, s) in (0..3).flat_map(|a| [(a, 1.0), (a, -1.0)]) {
                            let d = [&far, &street].map(|v| (edge(&near, a, s) - edge(v, a, s)).abs());
                            // С 12 и с 36 м это один и тот же угол зрения: пропадает только мелочь тоньше точки экрана.
                            assert!(d[0] < 0.08 && d[1] < 0.25, "{b:?} {mark:?} {:?}: край {a} сдвинулся на {d:?}", room.as_ref().map(|r| r.owner));
                        }
                    }
                }
            }
        }
        assert!(few * 2 < plain, "издали граней {few} из {plain}");
    }

    /// Обысканный ящик не похож на закрытый, дверцы не лезут к соседям сбоку и далеко в проход,
    /// а если перед шкафом что-то стоит, то приоткрыты чуть-чуть.
    #[test]
    fn searched_boxes_look_open() {
        for (b, room) in ALL.into_iter().filter(|b| b.loot()).flat_map(|b| rooms().into_iter().map(move |r| (b, r))) {
            for n in 0..4 {
                let d = TURNS[n];
                for i in 0..if room.is_some() { 4 } else { 60 } {
                    let at = [i * 7, 9, n as i32 * 5];
                    for busy in [false, true] {
                        let get = |c: Cell| {
                            if c == [at[0] - d[0], at[1], at[2] - d[2]] || c[1] < at[1] {
                                B::Brick
                            } else if c == at || matches!(b, B::Fridge | B::Wardrobe | B::Shelf | B::Mail) && c == add(at, [0, 1, 0]) {
                                b
                            } else if busy && c == add(at, d) {
                                B::Table
                            } else {
                                B::Air
                            }
                        };
                        let shut = furnish(b, at, &get, room.as_ref(), Mark::Shut, Grade::Plain);
                        for mark in [Mark::Empty, Mark::Kept, Mark::Bare] {
                            let v = furnish(b, at, &get, room.as_ref(), mark, Grade::Plain);
                            assert!(v != shut, "{b:?} {mark:?} {:?} выглядит закрытым", room.as_ref().map(|r| (r.kind, r.owner)));
                            for p in v.iter().flat_map(|q| q.at) {
                                let q = [p[0] - 0.5, p[2] - 0.5];
                                let (ahead, side) = (q[0] * d[0] as f32 + q[1] * d[2] as f32, q[0] * d[2] as f32 - q[1] * d[0] as f32);
                                assert!(side.abs() < 0.6 && ahead > -0.6 && ahead < if busy { 0.8 } else { 1.3 } && p[1] > -0.01 && p[1] < 2.3, "{b:?} {mark:?} {:?} {p:?}", room.as_ref().map(|r| (r.kind, r.owner)));
                            }
                        }
                    }
                }
            }
        }
    }

    /// Вторая половина кровати ничего не рисует сама, а оставшись одна, рисуется матрасом.
    #[test]
    fn bed_has_one_head() {
        for wall in [-1, 2] {
            let get = |c: Cell| if c == [0, 0, 0] || c == [1, 0, 0] { B::Bed } else if c == [wall, 0, 0] { B::Brick } else { B::Air };
            let drawn = [0, 1].map(|x| !furnish(B::Bed, [x, 0, 0], &get, None, Mark::Shut, Grade::Plain).is_empty());
            // Изголовье у стены.
            assert_eq!(drawn, [wall < 0, wall > 0]);
        }
        let half = |c: Cell| if c == [1, 0, 0] { B::Bed } else { B::Air };
        assert!(!furnish(B::Bed, [1, 0, 0], &half, None, Mark::Shut, Grade::Plain).is_empty());
    }
}
