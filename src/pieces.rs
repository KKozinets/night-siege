//! Обстановка, которую нельзя обыскать: кресла, пианино, печи, велосипеды, кассы, станки. Блоки `B::Armchair`…`B::Crossbar`.
//!
//! Предмет чертится спиной к стене z = 0, лицом к z = 1. Вещи в две клетки длиной (`B::Piano`, `B::Bike`…) рисует левая
//! клетка, высокие — нижняя. Плиткам дальнего города то же самое показывают один-два бруска из `far`.
use super::*;
use crate::taste::Look;
use crate::blocks::Piece;

/// Вещь занимает две клетки вдоль стены.
pub fn wide(b: B) -> bool {
    matches!(b, B::Piano | B::Bike | B::Gurney | B::PingPong)
}
/// Куда повёрнута длинная вещь и левая ли это её клетка. None — вторая половина пропала.
fn laid(c: Cell, b: B, get: &impl Fn(Cell) -> B) -> Option<(usize, bool)> {
    let same = |d: Cell| get(add(c, d)) == b;
    let sides = if same([1, 0, 0]) || same([-1, 0, 0]) {
        [0, 2]
    } else if same([0, 0, 1]) || same([0, 0, -1]) {
        [1, 3]
    } else {
        return None;
    };
    let turn = sides.into_iter().find(|&k| full(get(add(c, TURNS[(k + 2) % 4])))).unwrap_or(sides[0]);
    Some((turn, same(TURNS[(turn + 1) % 4])))
}

pub fn draw(k: &mut Kit, b: B, c: Cell, get: &impl Fn(Cell) -> B, d: &Dress, own: u32) {
    if b.high() && get(add(c, [0, -1, 0])) == b {
        return;
    }
    if wide(b) {
        match laid(c, b, get) {
            Some((turn, true)) => k.turn = turn,
            Some(_) => return,
            None => k.turn = facing(c, get),
        }
    } else {
        k.turn = facing(c, get);
    }
    if b == B::Crossbar {
        k.turn = usize::from(!matches!(get(add(c, [1, 0, 0])), B::Crossbar) && !matches!(get(add(c, [-1, 0, 0])), B::Crossbar));
    }
    let (wood, side, cloth) = (d.wood, d.wood.across(), d.cloth);
    match b {
        B::Armchair => {
            if !suite::armchair(k, d, own) {
                armchair(k, wood, cloth, own);
            }
        }
        B::Desk => {
            if !cases::desk(k, d, own) {
                desk(k, wood, side, own);
            }
            papers(k, d, own);
        }
        B::Nightstand => {
            if cases::nightstand(k, d).is_none() {
                nightstand(k, wood, side);
            }
            bedside(k, d, own);
        }
        B::Washer => washer(k, own),
        B::Piano => piano(k, own),
        B::Plant => plant(k, own),
        B::Torchere => {
            if !cases::torchere(k, d, own) {
                torchere(k, own);
            }
        }
        B::Hanger => hanger(k, wood, own),
        B::Crib => crib(k, own),
        B::Toys => toys(k, own),
        B::Vanity => vanity(k, d, own),
        B::Hearth => hearth(k, own),
        B::Kiln => kiln(k, own),
        B::Bike => bike(k, own),
        B::Trainer => trainer(k, own),
        B::Aquarium => aquarium(k, wood, own),
        B::Clock => clock(k, own),
        B::Sewing => sewing(k, own),
        B::Ironing => ironing(k, own),
        B::Bags => bags(k, own),
        B::Easel => easel(k, own),
        B::Guitar => guitar(k, own),
        B::Laundry => laundry(k, own),
        B::Boiler => boiler(k, own),
        B::Till => till(k, own),
        B::Freezer => freezer(k, own),
        B::Vending => vending(k, own),
        B::Cooler => cooler(k),
        B::Copier => copier(k),
        B::Drip => drip(k, own),
        B::Wheelchair => wheelchair(k),
        B::Divider => divider(k),
        B::Gurney => gurney(k, own),
        B::Barrel => barrel(k, own),
        B::Sacks => sacks(k, own),
        B::Lathe => lathe(k, own),
        B::Tyres => tyres(k, own),
        B::Cylinders => cylinders(k, own),
        B::Booth => booth(k, own),
        B::Postbox => postbox(k),
        B::Dumpster => dumpster(k, own),
        B::Rocker => rocker(k, own),
        B::PingPong => ping_pong(k),
        B::Planter => planter(k, own),
        B::Gondola => gondola(k, c, get, own),
        B::Crossbar => crossbar(k, get(add(c, [0, -1, 0])) == B::Post),
        _ => {}
    }
}

/// Обод: кольцо из трубок в плоскости x (колесо, покрышка на боку) или y.
fn hoop(k: &mut Kit, c: V3, r: f32, tube: f32, n: usize, axis: usize, ink: Ink) {
    let at = |i: usize| -> V3 {
        let (s, q) = (i as f32 / n as f32 * TAU).sin_cos();
        match axis {
            0 => [c[0], c[1] + s * r, c[2] + q * r],
            1 => [c[0] + q * r, c[1], c[2] + s * r],
            _ => [c[0] + q * r, c[1] + s * r, c[2]],
        }
    };
    (0..n).for_each(|i| k.rod(at(i), at(i + 1), tube, 5, ink));
}
/// Четыре ножки под углами прямоугольника.
fn legs(k: &mut Kit, x: [f32; 2], z: [f32; 2], y: f32, r: f32, ink: Ink) {
    for a in x {
        for b in z {
            k.rod([a, 0.0, b], [a, y, b], r, 6, ink);
        }
    }
}
/// Листья из одной точки: каждый согнут пополам, виден с обеих сторон.
fn fronds(k: &mut Kit, [x, y, z]: V3, n: usize, (len, wide, rise): (f32, f32, f32), h: u32, ink: Ink) {
    for i in 0..n {
        let g = hash([h as i32 & 0xFFFF, i as i32, 3], 21);
        let (s, c) = (i as f32 / n as f32 * TAU + (g & 15) as f32 * 0.04).sin_cos();
        let (l, up) = (len * (0.8 + (g >> 4 & 15) as f32 * 0.025), rise * (0.7 + (g >> 8 & 15) as f32 * 0.04));
        let mid = [x + c * l * 0.55, y + up, z + s * l * 0.55];
        let tip = [x + c * l, y + up * 0.55, z + s * l];
        let (a, b) = ([mid[0] - s * wide, mid[1] - 0.02, mid[2] + c * wide], [mid[0] + s * wide, mid[1] - 0.02, mid[2] - c * wide]);
        for q in [[[x, y, z], a, mid, b], [a, tip, b, mid]] {
            let q = [q[0], q[1], q[2], q[3]];
            k.flat(q, [0.0, 1.0, 0.0], ink);
            k.flat(q, [0.0, -1.0, 0.0], ink);
        }
    }
}

// ---------- Комнаты ----------

fn armchair(k: &mut Kit, wood: Ink, cloth: Ink, h: u32) {
    match h % 3 {
        0 => {
            // Глубокое, с высокими подлокотниками.
            k.slab([0.10, 0.08, 0.10], [0.90, 0.26, 0.86], cloth, TOP);
            k.cushion([0.23, 0.24, 0.20], [0.77, 0.45, 0.88], 0.045, cloth, DOWN);
            k.cushion([0.14, 0.26, 0.05], [0.86, 0.96, 0.25], 0.05, cloth, DOWN);
            for x in [0.08, 0.77] {
                k.soft([x, 0.08, 0.08], [x + 0.15, 0.62, 0.88], 0.045, cloth, DOWN);
            }
            legs(k, [0.15, 0.85], [0.16, 0.80], 0.09, 0.02, wood);
        }
        1 => {
            // Лёгкое, на деревянной раме.
            k.cushion([0.20, 0.33, 0.20], [0.80, 0.45, 0.84], 0.03, cloth, 0);
            let row = |y: f32, z: f32| -> Vec<V3> { (0..=4).map(|i| { let u = i as f32 / 2.0 - 1.0; [0.5 + u * 0.3, y, z + 0.03 * (1.0 - u * u)] }).collect() };
            k.skin(&[row(0.42, 0.26), row(0.7, 0.21), row(0.98, 0.13)], Out::To([0.0, 0.2, 1.0]), cloth);
            k.skin(&[row(0.42, 0.18), row(0.7, 0.13), row(0.98, 0.07)], Out::To([0.0, 0.0, -1.0]), cloth);
            k.skin(&[row(0.98, 0.13), row(0.98, 0.07)], Out::To([0.0, 1.0, 0.0]), cloth);
            for x in [0.15, 0.85] {
                k.rod([x, 0.0, 0.84], [x, 0.60, 0.78], 0.02, 6, wood);
                k.rod([x, 0.0, 0.10], [x, 0.60, 0.22], 0.02, 6, wood);
                k.soft([x - 0.035, 0.59, 0.10], [x + 0.035, 0.625, 0.86], 0.011, wood, 0);
                k.rod([x, 0.32, 0.15], [x, 0.32, 0.81], 0.016, 5, wood);
            }
        }
        _ => {
            // Качалка с пледом.
            for x in [0.20, 0.80] {
                let p: Vec<V3> = (0..=6).map(|i| { let t = i as f32 / 3.0 - 1.0; [x, 0.025 + t * t * 0.09, 0.5 + t * 0.44] }).collect();
                p.windows(2).for_each(|q| k.rod(q[0], q[1], 0.02, 6, wood));
                k.rod([x, 0.04, 0.30], [x, 0.98, 0.14], 0.02, 6, wood);
                k.rod([x, 0.04, 0.72], [x, 0.62, 0.74], 0.02, 6, wood);
                k.rod([x, 0.62, 0.18], [x, 0.63, 0.80], 0.024, 6, wood);
            }
            k.soft([0.20, 0.36, 0.24], [0.80, 0.41, 0.80], 0.012, wood, 0);
            for i in 0..5 {
                let x = 0.29 + i as f32 * 0.105;
                k.rod([x, 0.41, 0.25], [x, 0.92, 0.16], 0.012, 5, wood);
            }
            k.soft([0.18, 0.88, 0.12], [0.82, 0.99, 0.165], 0.012, wood, 0);
            blanket(k, (0.22, 0.86), 0.44, 0.14, Ink::Tex(cover(h >> 4)), h);
        }
    }
}

fn desk(k: &mut Kit, wood: Ink, side: Ink, h: u32) {
    k.soft([0.0, 0.72, 0.04], [1.0, 0.76, 0.80], 0.011, side, 0);
    // Тумба с ящиками с одной стороны, щиток с другой.
    let (a, b) = if h & 1 == 0 { (0.03, 0.93) } else { (0.59, 0.03) };
    k.slab([a, 0.04, 0.08], [a + 0.38, 0.72, 0.74], wood, TOP | DOWN);
    for i in 0..3 {
        let y = 0.08 + i as f32 * 0.215;
        k.slab([a + 0.015, y, 0.74], [a + 0.365, y + 0.195, 0.755], side, BACK);
        k.slab([a + 0.14, y + 0.095, 0.755], [a + 0.24, y + 0.11, 0.775], Ink::Flat(BRASS), BACK);
    }
    k.slab([b, 0.0, 0.08], [b + 0.04, 0.72, 0.74], wood, TOP | DOWN);
    k.slab([a.min(b) + 0.04, 0.34, 0.10], [(a + 0.38).max(b), 0.70, 0.115], wood, TOP | LEFT | RIGHT);
}
/// Что лежит на письменном столе.
fn papers(k: &mut Kit, d: &Dress, h: u32) {
    let wood = d.wood;
    match (h >> 2) % 4 {
        0 => {
            // Компьютер: экран, клавиатура, системный блок под столом.
            k.slab([0.46, 0.76, 0.26], [0.54, 0.87, 0.30], Ink::Flat(BLACK), DOWN);
            k.soft([0.36, 0.76, 0.20], [0.64, 0.772, 0.40], 0.005, Ink::Flat(BLACK), DOWN);
            k.soft([0.18, 0.85, 0.28], [0.82, 1.24, 0.32], 0.01, Ink::Flat(BLACK), 0);
            k.sheet([0.20, 0.875], [0.80, 1.22], 0.3215, Ink::Whole(L::Screen));
            k.soft([0.24, 0.76, 0.48], [0.68, 0.782, 0.63], 0.005, Ink::Flat(DARK), DOWN);
            k.soft([0.76, 0.76, 0.52], [0.82, 0.785, 0.62], 0.008, Ink::Flat(DARK), DOWN);
            let x = if h & 1 == 0 { 0.52 } else { 0.12 };
            k.soft([x, 0.02, 0.16], [x + 0.18, 0.44, 0.60], 0.008, Ink::Flat(DARK), DOWN);
            k.sheet([x + 0.03, 0.34], [x + 0.15, 0.40], 0.601, Ink::Flat(GREY));
        }
        1 => {
            // Лампа на гнутой ножке, книги, тетрадь.
            if !matches!(d.look, Some(Look::Classic | Look::Nordic | Look::Sleek | Look::Loft)) || !cases::glow(k, d, [0.16, 0.76, 0.22], h) {
                lamp(k, [0.16, 0.76, 0.22], [GREEN, RED, NAVY, BRASS][(h >> 5) as usize & 3]);
            }
            stuff(k, 1, [0.78, 0.76, 0.26], h >> 7);
            stuff(k, 2, [0.48, 0.76, 0.52], h >> 7);
        }
        2 => {
            // Кинескопный монитор, стопка бумаг.
            k.soft([0.24, 0.79, 0.20], [0.72, 1.16, 0.46], 0.02, Ink::Flat(CREAM), 0);
            k.slab([0.36, 0.76, 0.24], [0.60, 0.79, 0.42], Ink::Flat(CREAM), TOP | DOWN);
            k.sheet([0.28, 0.84], [0.68, 1.12], 0.462, Ink::Whole(L::Screen));
            k.soft([0.24, 0.76, 0.54], [0.70, 0.785, 0.70], 0.006, Ink::Flat(CREAM), DOWN);
            k.slab([0.78, 0.76, 0.40], [0.95, 0.83, 0.66], Ink::Flat(PAPER), DOWN);
        }
        _ => {
            // Глобус и книги.
            k.lathe(0.22, 0.28, &[(0.08, 0.76), (0.07, 0.78), (0.012, 0.79), (0.012, 0.84)], 10, wood);
            k.lathe(0.22, 0.28, &[(0.0, 0.84), (0.075, 0.875), (0.11, 0.95), (0.075, 1.025), (0.0, 1.06)], 12, Ink::Flat(TEAL));
            hoop(k, [0.22, 0.95, 0.28], 0.125, 0.007, 14, 2, Ink::Flat(BRASS));
            stuff(k, 1, [0.50, 0.76, 0.26], h >> 6);
            stuff(k, 1, [0.80, 0.76, 0.34], h >> 9);
            stuff(k, 3, [0.70, 0.76, 0.60], h >> 9);
        }
    }
}
/// Настольная лампа с колпаком.
fn lamp(k: &mut Kit, [x, y, z]: V3, paint: usize) {
    k.lathe(x, z, &[(0.075, y), (0.07, y + 0.02), (0.015, y + 0.03)], 10, Ink::Flat(paint));
    k.rod([x, y + 0.02, z], [x, y + 0.26, z - 0.02], 0.009, 5, Ink::Flat(CHROME));
    k.rod([x, y + 0.26, z - 0.02], [x + 0.06, y + 0.36, z + 0.10], 0.009, 5, Ink::Flat(CHROME));
    k.lathe(x + 0.06, z + 0.11, &[(0.085, y + 0.30), (0.04, y + 0.38), (0.0, y + 0.39)], 10, Ink::Flat(paint));
    k.disc([x + 0.06, y + 0.31, z + 0.11], 0.07, 8, false, Ink::Flat(MILK));
}

fn nightstand(k: &mut Kit, wood: Ink, side: Ink) {
    k.soft([0.24, 0.10, 0.03], [0.76, 0.52, 0.46], 0.011, wood, 0);
    legs(k, [0.28, 0.72], [0.07, 0.42], 0.11, 0.017, wood);
    for y in [0.13, 0.33] {
        k.slab([0.27, y, 0.46], [0.73, y + 0.17, 0.472], side, BACK);
        k.lathe(0.5, 0.482, &[(0.0, y + 0.075), (0.012, y + 0.085), (0.0, y + 0.097)], 6, Ink::Flat(BRASS));
    }
}
/// Что стоит на прикроватной тумбе.
fn bedside(k: &mut Kit, d: &Dress, h: u32) {
    match h % 5 {
        0 | 1 => {
            if cases::glow(k, d, [0.42, 0.52, 0.22], h >> 4) {
                return;
            }
            // Ночник с тканевым абажуром.
            k.lathe(0.42, 0.22, &[(0.06, 0.52), (0.05, 0.535), (0.03, 0.58), (0.035, 0.66), (0.01, 0.69)], 10, Ink::Flat([TEAL, WHITE, BRICK, BRASS][(h >> 4) as usize & 3]));
            k.lathe(0.42, 0.22, &[(0.125, 0.68), (0.085, 0.86)], 12, Ink::Flat([CREAM, MUSTARD, PINK][(h >> 6) as usize % 3]));
            k.disc([0.42, 0.86, 0.22], 0.085, 10, true, Ink::Flat(MILK));
        }
        2 => stuff(k, 1, [0.46, 0.52, 0.22], h >> 5),
        3 => stuff(k, 12, [0.5, 0.52, 0.22], h >> 5),
        _ => {
            // Будильник и стакан.
            disc_z(k, [0.40, 0.60, 0.262], 0.062, Ink::Flat(MILK));
            k.cone([0.40, 0.60, 0.20], [0.40, 0.60, 0.26], 0.068, 0.068, 12, Ink::Flat(RED));
            k.slab([0.396, 0.60, 0.262], [0.404, 0.645, 0.265], Ink::Flat(BLACK), BACK);
            k.slab([0.40, 0.596, 0.262], [0.43, 0.604, 0.265], Ink::Flat(BLACK), BACK);
            for x in [0.36, 0.44] {
                k.rod([x, 0.52, 0.23], [x, 0.56, 0.23], 0.008, 4, Ink::Flat(CHROME));
                k.lathe(x, 0.23, &[(0.022, 0.665), (0.018, 0.685), (0.0, 0.69)], 6, Ink::Flat(CHROME));
            }
            k.lathe(0.62, 0.26, &[(0.028, 0.52), (0.033, 0.62)], 8, Ink::Flat(GLASS));
        }
    }
}

fn washer(k: &mut Kit, h: u32) {
    let body = Ink::Tex(L::Enamel);
    if h.is_multiple_of(4) {
        // Стиралка-бочонок с крышкой.
        k.lathe(0.5, 0.45, &[(0.27, 0.08), (0.30, 0.10), (0.30, 0.70), (0.315, 0.71), (0.315, 0.74), (0.10, 0.78), (0.0, 0.78)], 16, body);
        legs(k, [0.33, 0.67], [0.28, 0.62], 0.1, 0.02, Ink::Flat(DARK));
        k.rod([0.44, 0.80, 0.45], [0.56, 0.80, 0.45], 0.014, 6, Ink::Flat(BLACK));
        k.rod([0.78, 0.2, 0.45], [0.86, 0.66, 0.45], 0.018, 6, Ink::Flat(RUBBER));
        disc_z(k, [0.5, 0.24, 0.755], 0.035, Ink::Flat(BLACK));
        return;
    }
    k.soft([0.14, 0.02, 0.08], [0.86, 0.86, 0.70], 0.012, body, DOWN);
    k.sheet([0.16, 0.73], [0.84, 0.845], 0.702, Ink::Flat(GREY));
    k.sheet([0.18, 0.745], [0.38, 0.83], 0.704, Ink::Flat(WHITE));
    for x in [0.55, 0.70] {
        k.cone([x, 0.788, 0.70], [x, 0.788, 0.725], 0.03, 0.026, 8, Ink::Flat(WHITE));
        disc_z(k, [x, 0.788, 0.725], 0.026, Ink::Flat(WHITE));
    }
    // Люк: обод, тёмное стекло, ручка.
    k.cone([0.5, 0.40, 0.70], [0.5, 0.40, 0.735], 0.22, 0.205, 16, Ink::Flat(CHROME));
    disc_z(k, [0.5, 0.40, 0.735], 0.205, Ink::Flat(CHROME));
    disc_z(k, [0.5, 0.40, 0.738], 0.155, Ink::Flat(SCREEN));
    k.slab([0.68, 0.36, 0.735], [0.70, 0.44, 0.755], Ink::Flat(DARK), BACK);
    if h >> 3 & 1 == 0 {
        // Порошок и таз сверху.
        k.slab([0.20, 0.86, 0.20], [0.38, 1.10, 0.30], Ink::Flat([BLUE, RED, GREEN][(h >> 5) as usize % 3]), DOWN);
        k.sheet([0.22, 0.95], [0.36, 1.05], 0.302, Ink::Flat(WHITE));
        k.lathe(0.63, 0.40, &[(0.12, 0.86), (0.17, 0.98), (0.18, 0.98), (0.165, 0.97), (0.115, 0.875), (0.0, 0.875)], 14, Ink::Flat([SKY, PINK, MINT][(h >> 7) as usize % 3]));
    }
}

/// Пианино: две клетки, рисуется целиком от левой.
fn piano(k: &mut Kit, h: u32) {
    let ink = [Ink::Flat(BLACK), Ink::Tex(L::VeneerD), Ink::Tex(L::WoodD)][h as usize % 3];
    let top = [Ink::Flat(BLACK), Ink::Side(L::VeneerD), Ink::Side(L::WoodD)][h as usize % 3];
    let (a, b) = (0.16, 1.84);
    k.slab([a, 0.0, 0.04], [b, 1.18, 0.40], ink, DOWN);
    k.soft([a - 0.03, 1.18, 0.02], [b + 0.03, 1.22, 0.43], 0.011, top, 0);
    k.slab([a, 0.60, 0.40], [b, 0.72, 0.70], top, BACK);
    for x in [a, b - 0.07] {
        k.slab([x, 0.60, 0.40], [x + 0.07, 0.84, 0.72], ink, BACK | DOWN);
        k.lathe(x + 0.035, 0.66, &[(0.04, 0.0), (0.03, 0.06), (0.024, 0.2), (0.036, 0.5), (0.042, 0.6)], 8, ink);
    }
    // Клавиши: белая полоса, щели и чёрные клавиши группами по две и по три.
    let (x0, x1) = (a + 0.08, b - 0.08);
    k.slab([x0, 0.72, 0.50], [x1, 0.74, 0.69], Ink::Flat(MILK), DOWN | BACK);
    let n = 28;
    let step = (x1 - x0) / n as f32;
    for i in 1..n {
        let x = x0 + step * i as f32;
        k.flat([[x - 0.0015, 0.7405, 0.50], [x + 0.0015, 0.7405, 0.50], [x + 0.0015, 0.7405, 0.69], [x - 0.0015, 0.7405, 0.69]], [0.0, 1.0, 0.0], Ink::Flat(DARK));
        if !matches!(i % 7, 0 | 3) {
            k.slab([x - step * 0.28, 0.74, 0.50], [x + step * 0.28, 0.757, 0.62], Ink::Flat(BLACK), DOWN | BACK);
        }
    }
    // Пюпитр с нотами, филёнка снизу, педали.
    k.slab([a + 0.35, 0.86, 0.40], [b - 0.35, 0.875, 0.46], top, BACK);
    for (i, x) in [0.80, 1.02].into_iter().enumerate() {
        k.flat([[x, 0.875, 0.45], [x + 0.2, 0.875, 0.45], [x + 0.2, 1.13, 0.41], [x, 1.13, 0.41]], [0.0, 0.2, 1.0], Ink::Flat(if i == 0 { PAPER } else { CREAM }));
        for j in 0..4 {
            let y = 0.92 + j as f32 * 0.05;
            let z = 0.45 - (y - 0.875) * 0.157 + 0.003;
            k.flat([[x + 0.02, y, z], [x + 0.18, y, z], [x + 0.18, y + 0.012, z - 0.002], [x + 0.02, y + 0.012, z - 0.002]], [0.0, 0.2, 1.0], Ink::Flat(GREY));
        }
    }
    k.slab([a + 0.12, 0.12, 0.40], [b - 0.12, 0.54, 0.408], top, BACK);
    for x in [0.93, 1.03] {
        k.slab([x, 0.05, 0.40], [x + 0.04, 0.065, 0.52], Ink::Flat(BRASS), BACK);
    }
    if h >> 4 & 1 == 0 {
        // Метроном и фотография.
        k.cone([0.42, 1.22, 0.22], [0.42, 1.42, 0.22], 0.07, 0.025, 4, Ink::Tex(L::VeneerD));
        stuff(k, 11, [1.52, 1.22, 0.24], h >> 6);
    } else {
        stuff(k, 8, [1.55, 1.22, 0.22], h >> 6);
    }
}

fn plant(k: &mut Kit, h: u32) {
    let pot = Ink::Flat([BRICK, WHITE, TEAL, BROWN, CREAM][h as usize % 5]);
    let r = 0.17 + (h >> 3 & 3) as f32 * 0.012;
    k.lathe(0.5, 0.5, &[(r * 0.72, 0.0), (r, 0.30), (r + 0.02, 0.30), (r + 0.02, 0.34), (r - 0.01, 0.34)], 12, pot);
    k.disc([0.5, 0.32, 0.5], r, 10, true, Ink::Flat(BROWN));
    // За полгода без воды половина цветов засохла.
    let dry = h >> 6 & 1 == 1;
    let (leaf, pale) = if dry { (Ink::Flat(OLIVE), Ink::Flat(HONEY)) } else { (Ink::Flat(GREEN), Ink::Flat(OLIVE)) };
    match (h >> 7) % 4 {
        0 => {
            // Фикус: ствол и крупные листья ярусами.
            k.cone([0.5, 0.32, 0.5], [0.52, 1.20, 0.49], 0.02, 0.012, 6, Ink::Flat(BROWN));
            for (i, y) in [0.62, 0.82, 1.02, 1.18].into_iter().enumerate() {
                fronds(k, [0.51, y, 0.5], if dry { 3 } else { 5 }, (0.34 - i as f32 * 0.04, 0.07, 0.10), h + i as u32 * 31, if i % 2 == 0 { leaf } else { pale });
            }
        }
        1 => {
            // Пальма.
            k.cone([0.5, 0.32, 0.5], [0.5, 0.72, 0.5], 0.045, 0.03, 7, Ink::Flat(BROWN));
            fronds(k, [0.5, 0.72, 0.5], 9, (0.46, 0.045, if dry { 0.12 } else { 0.42 }), h, leaf);
            fronds(k, [0.5, 0.72, 0.5], 5, (0.30, 0.04, if dry { 0.25 } else { 0.60 }), h >> 3, pale);
        }
        2 => {
            // Щучий хвост: прямые узкие листья.
            for i in 0..9 {
                let g = hash([h as i32 & 0xFFFF, i, 6], 22);
                let (s, c) = (i as f32 * 0.7).sin_cos();
                let (x, z, t) = (0.5 + c * 0.08, 0.5 + s * 0.08, 0.34 + (g & 15) as f32 * 0.02);
                let lean = if dry { 0.16 } else { 0.05 };
                let tip = [x + c * lean, 0.32 + t, z + s * lean];
                let q = [[x - s * 0.03, 0.32, z + c * 0.03], [x + s * 0.03, 0.32, z - c * 0.03], [tip[0] + s * 0.012, tip[1], tip[2] - c * 0.012], [tip[0] - s * 0.012, tip[1], tip[2] + c * 0.012]];
                k.flat(q, [c, 0.0, s], if i % 3 == 0 { pale } else { leaf });
                k.flat(q, [-c, 0.0, -s], leaf);
            }
        }
        _ => {
            // Кактус с отростком.
            k.lathe(0.5, 0.5, &[(0.07, 0.32), (0.09, 0.45), (0.09, 0.80), (0.06, 0.90), (0.0, 0.93)], 9, leaf);
            k.rod([0.58, 0.55, 0.5], [0.68, 0.58, 0.5], 0.035, 7, leaf);
            k.lathe(0.69, 0.5, &[(0.0, 0.54), (0.045, 0.57), (0.045, 0.74), (0.0, 0.79)], 7, leaf);
        }
    }
}

fn torchere(k: &mut Kit, h: u32) {
    let post = Ink::Flat([BRASS, BLACK, CHROME][h as usize % 3]);
    let shade = Ink::Flat([CREAM, MUSTARD, PINK, MILK][(h >> 2) as usize & 3]);
    k.lathe(0.5, 0.42, &[(0.15, 0.0), (0.145, 0.025), (0.02, 0.05)], 12, post);
    k.rod([0.5, 0.04, 0.42], [0.5, 1.46, 0.42], 0.014, 6, post);
    if h >> 5 & 1 == 0 {
        k.lathe(0.5, 0.42, &[(0.215, 1.36), (0.13, 1.64)], 14, shade);
        k.lathe(0.5, 0.42, &[(0.125, 1.64), (0.21, 1.36)], 14, shade);
        k.disc([0.5, 1.60, 0.42], 0.14, 10, true, Ink::Flat(MILK));
    } else {
        // Чаша вверх и столик посередине.
        k.lathe(0.5, 0.42, &[(0.03, 1.46), (0.16, 1.56), (0.20, 1.64), (0.19, 1.64), (0.15, 1.57), (0.0, 1.55)], 14, shade);
        k.lathe(0.5, 0.42, &[(0.0, 0.60), (0.17, 0.605), (0.17, 0.625), (0.0, 0.625)], 12, Ink::Tex(L::VeneerD));
        stuff(k, 3, [0.58, 0.625, 0.42], h >> 7);
    }
}

fn hanger(k: &mut Kit, wood: Ink, h: u32) {
    // Доска с крючками на стене, на ней куртки, под ней обувь.
    k.soft([0.03, 1.52, 0.0], [0.97, 1.66, 0.03], 0.011, wood, BACK);
    k.soft([0.03, 1.74, 0.0], [0.97, 1.77, 0.26], 0.011, wood, BACK);
    let coats = 1 + h as usize % 3;
    for i in 0..4 {
        let x = 0.16 + i as f32 * 0.225;
        k.rod([x, 1.58, 0.03], [x, 1.60, 0.09], 0.009, 5, Ink::Flat(BRASS));
        if i >= coats {
            continue;
        }
        let g = hash([h as i32 & 0xFFFF, i as i32, 8], 23);
        let ink = Ink::Flat([NAVY, BROWN, DARK, OLIVE, WINE, GREY][g as usize % 6]);
        let (w, low) = (0.11 + (g >> 4 & 3) as f32 * 0.008, 0.62 + (g >> 6 & 7) as f32 * 0.05);
        let row = |y: f32, w: f32, z: f32| -> Vec<V3> { (0..=6).map(|j| { let (s, c) = (j as f32 / 6.0 * TAU * 0.5).sin_cos(); [x - c * w, y, 0.015 + s * z] }).collect() };
        k.skin(&[row(low, w * 1.05, 0.15), row(1.0, w, 0.14), row(1.42, w * 0.95, 0.12), row(1.57, 0.03, 0.08)], Out::To([0.0, 0.0, 1.0]), ink);
        // Рукав.
        k.cone([x + w * 0.8, 1.42, 0.10], [x + w * 1.05, 0.92, 0.13], 0.045, 0.036, 6, ink);
        k.slab([x - 0.004, low + 0.03, 0.155], [x + 0.004, 1.40, 0.16], Ink::Flat(DARK), BACK);
    }
    if h >> 5 & 1 == 0 {
        // Шапка на полке.
        k.lathe(0.32, 0.13, &[(0.10, 1.77), (0.105, 1.83), (0.07, 1.90), (0.0, 1.92)], 10, Ink::Flat([WINE, DARK, NAVY][(h >> 7) as usize % 3]));
    }
    for i in 0..1 + (h >> 9) as usize % 3 {
        let x = 0.16 + i as f32 * 0.29;
        let ink = Ink::Flat([BLACK, BROWN, RUBBER, WHITE][(h >> (11 + i)) as usize & 3]);
        for d in [0.0, 0.105] {
            k.soft([x + d, 0.0, 0.10], [x + d + 0.085, 0.07, 0.36], 0.011, ink, DOWN);
            k.soft([x + d, 0.05, 0.10], [x + d + 0.085, 0.14, 0.21], 0.011, ink, DOWN);
        }
    }
}

fn crib(k: &mut Kit, h: u32) {
    let wood = [Ink::Tex(L::Veneer), Ink::Flat(WHITE), Ink::Tex(L::VeneerD)][h as usize % 3];
    let (x, z) = ([0.05, 0.95], [0.12, 0.88]);
    for a in x {
        for b in z {
            k.slab([a - 0.02, 0.0, b - 0.02], [a + 0.02, 0.94, b + 0.02], wood, DOWN);
        }
        k.soft([a - 0.012, 0.36, z[0]], [a + 0.012, 0.90, z[1]], 0.0, wood, 0);
    }
    for b in z {
        for y in [0.34, 0.88] {
            k.slab([x[0], y, b - 0.012], [x[1], y + 0.03, b + 0.012], wood, LEFT | RIGHT);
        }
        for i in 1..9 {
            let a = x[0] + (x[1] - x[0]) * i as f32 / 9.0;
            k.rod([a, 0.36, b], [a, 0.89, b], 0.008, 4, wood);
        }
    }
    k.soft([0.07, 0.38, 0.14], [0.93, 0.47, 0.86], 0.02, Ink::Tex(L::Sheet), 0);
    k.soft([0.42, 0.45, 0.16], [0.92, 0.51, 0.84], 0.02, Ink::Flat([PINK, SKY, MINT, YELLOW][(h >> 2) as usize & 3]), DOWN);
    bear(k, [0.22, 0.47, 0.36], 0.8, h >> 5);
}
/// Плюшевый медведь, size — рост относительно обычного.
fn bear(k: &mut Kit, [x, y, z]: V3, size: f32, h: u32) {
    let ink = Ink::Flat([BROWN, HONEY, CREAM, GREY][h as usize & 3]);
    let t = |v: f32| v * size;
    k.lathe(x, z, &[(0.0, y), (t(0.075), y + t(0.03)), (t(0.08), y + t(0.09)), (t(0.045), y + t(0.16))], 9, ink);
    k.lathe(x, z, &[(t(0.03), y + t(0.15)), (t(0.062), y + t(0.19)), (t(0.055), y + t(0.24)), (0.0, y + t(0.265))], 9, ink);
    for s in [-1.0, 1.0] {
        k.lathe(x + s * t(0.05), z, &[(0.0, y + t(0.235)), (t(0.022), y + t(0.255)), (0.0, y + t(0.28))], 6, ink);
        k.cone([x + s * t(0.06), y + t(0.13), z], [x + s * t(0.12), y + t(0.07), z + t(0.05)], t(0.026), t(0.022), 6, ink);
        k.cone([x + s * t(0.04), y + t(0.03), z + t(0.04)], [x + s * t(0.07), y + t(0.025), z + t(0.13)], t(0.03), t(0.028), 6, ink);
        k.sheet([x + s * t(0.022) - 0.005, y + t(0.21)], [x + s * t(0.022) + 0.005, y + t(0.225)], z + t(0.062), Ink::Flat(BLACK));
    }
}

fn toys(k: &mut Kit, h: u32) {
    // Ящик с игрушками, кубики на полу, медведь или машинка.
    let paint = Ink::Flat([YELLOW, SKY, RED, MINT][h as usize & 3]);
    pit(k, [0.103, 0.03, 0.083], [0.717, 0.34, 0.477], Ink::Flat(CREAM));
    k.slab([0.10, 0.0, 0.08], [0.72, 0.34, 0.48], paint, TOP | DOWN);
    k.lathe(0.28, 0.26, &[(0.0, 0.20), (0.08, 0.24), (0.105, 0.32), (0.08, 0.40), (0.0, 0.43)], 10, Ink::Flat(RED));
    k.slab([0.44, 0.22, 0.16], [0.60, 0.40, 0.32], Ink::Flat(GREEN), DOWN);
    for i in 0..4 {
        let g = hash([h as i32 & 0xFFFF, i, 4], 24);
        let (x, z) = (0.12 + (g & 15) as f32 * 0.04, 0.60 + (g >> 4 & 15) as f32 * 0.018);
        k.slab([x, 0.0, z], [x + 0.08, 0.08, z + 0.08], Ink::Flat([RED, BLUE, YELLOW, GREEN][(g >> 8) as usize & 3]), DOWN);
    }
    if h >> 4 & 1 == 0 {
        bear(k, [0.85, 0.0, 0.26], 1.25, h >> 6);
    } else {
        // Грузовик.
        k.slab([0.78, 0.06, 0.18], [0.96, 0.10, 0.62], Ink::Flat(DARK), 0);
        k.slab([0.78, 0.10, 0.47], [0.96, 0.25, 0.62], Ink::Flat(RED), DOWN);
        pit(k, [0.783, 0.11, 0.183], [0.957, 0.20, 0.447], Ink::Flat(YELLOW));
        k.slab([0.78, 0.10, 0.18], [0.96, 0.20, 0.45], Ink::Flat(YELLOW), DOWN | TOP);
        for z in [0.26, 0.54] {
            k.rod([0.77, 0.055, z], [0.97, 0.055, z], 0.05, 8, Ink::Flat(BLACK));
        }
    }
}

fn vanity(k: &mut Kit, d: &Dress, h: u32) {
    let (wood, side) = (d.wood, d.wood.across());
    k.soft([0.04, 0.62, 0.03], [0.96, 0.66, 0.48], 0.011, side, 0);
    for x in [0.05, 0.67] {
        k.slab([x, 0.12, 0.05], [x + 0.28, 0.62, 0.45], wood, TOP);
        for y in [0.15, 0.38] {
            cases::leaf(k, d, wood, [x + 0.012, y], [x + 0.268, y + 0.21], 0.45, BACK);
            cases::grip(k, d, [x + 0.14, y + 0.105], 0.474, false, BACK);
        }
        legs(k, [x + 0.03, x + 0.25], [0.09, 0.41], 0.13, 0.014, wood);
    }
    // Зеркало в три створки: боковые повёрнуты.
    let glass = Ink::Art(15);
    k.soft([0.27, 0.68, 0.03], [0.73, 1.58, 0.06], 0.011, wood, 0);
    k.sheet([0.30, 0.71], [0.70, 1.55], 0.061, glass);
    for (x, s) in [(0.27, -1.0), (0.73, 1.0)] {
        let far = [x + s * 0.17, 0.16];
        let q = |y: f32, t: f32, d: f32| [x + (far[0] - x) * t, y, 0.05 + (far[1] - 0.05) * t + d];
        k.flat([q(0.68, 0.0, 0.0), q(0.68, 1.0, 0.0), q(1.44, 1.0, 0.0), q(1.44, 0.0, 0.0)], [-s * 0.5, 0.0, 1.0], wood);
        k.flat([q(0.71, 0.1, 0.004), q(0.71, 0.9, 0.004), q(1.41, 0.9, 0.004), q(1.41, 0.1, 0.004)], [-s * 0.5, 0.0, 1.0], Ink::Flat(GLASS));
        k.flat([q(0.68, 0.0, -0.01), q(0.68, 1.0, -0.01), q(1.44, 1.0, -0.01), q(1.44, 0.0, -0.01)], [s * 0.5, 0.0, -1.0], wood);
    }
    // Флаконы и шкатулка.
    for i in 0..3 {
        let g = h >> (i * 3);
        bottle(k, [0.16 + i as f32 * 0.09, 0.66, 0.30 + (g & 3) as f32 * 0.02], Ink::Flat([PINK, AMBER, GLASS, TEAL][g as usize & 3]), 0.10 + (g & 7) as f32 * 0.008);
    }
    k.soft([0.70, 0.66, 0.22], [0.88, 0.75, 0.34], 0.011, Ink::Tex(L::VeneerD), DOWN);
}

fn hearth(k: &mut Kit, h: u32) {
    // Камин: кирпичный или мраморный портал, чёрная топка, полка с часами.
    let stone = [Ink::Tex(L::Brick), Ink::Flat(MILK), Ink::Tex(L::Granite), Ink::Tex(L::BrickW)][h as usize & 3];
    k.slab([0.0, 0.0, 0.0], [0.17, 1.04, 0.34], stone, DOWN | BACK);
    k.slab([0.83, 0.0, 0.0], [1.0, 1.04, 0.34], stone, DOWN | BACK);
    k.slab([0.17, 0.72, 0.0], [0.83, 1.04, 0.34], stone, BACK | LEFT | RIGHT);
    nook(k, [0.173, 0.05, 0.03], [0.827, 0.717, 0.337], Ink::Flat(BLACK));
    k.soft([-0.03, 1.04, 0.0], [1.03, 1.10, 0.42], 0.012, if h & 1 == 0 { Ink::Side(L::WoodD) } else { Ink::Flat(MILK) }, BACK);
    k.slab([0.02, 0.0, 0.34], [0.98, 0.05, 0.62], Ink::Tex(L::Granite), DOWN);
    // Решётка и обгоревшие поленья.
    for x in [0.30, 0.50, 0.70] {
        k.rod([x, 0.05, 0.30], [x, 0.26, 0.31], 0.010, 5, Ink::Flat(BLACK));
    }
    k.rod([0.26, 0.20, 0.305], [0.74, 0.20, 0.305], 0.010, 5, Ink::Flat(BLACK));
    k.rod([0.26, 0.10, 0.16], [0.72, 0.12, 0.20], 0.045, 7, Ink::Tex(L::Burnt));
    k.rod([0.30, 0.19, 0.20], [0.70, 0.17, 0.14], 0.04, 7, Ink::Tex(L::Bark));
    stuff(k, 11, [0.20, 1.10, 0.20], h >> 4);
    stuff(k, 8, [0.80, 1.10, 0.20], h >> 6);
    disc_z(k, [0.5, 1.215, 0.232], 0.075, Ink::Flat(MILK));
    k.soft([0.40, 1.10, 0.14], [0.60, 1.31, 0.23], 0.02, Ink::Tex(L::VeneerD), DOWN);
}

fn kiln(k: &mut Kit, h: u32) {
    let form = h % 3;
    if form == 2 {
        // Буржуйка: железная печка на ножках, труба до потолка.
        let iron = Ink::Flat(BLACK);
        k.soft([0.22, 0.18, 0.18], [0.78, 0.74, 0.76], 0.012, iron, 0);
        k.slab([0.18, 0.74, 0.14], [0.82, 0.77, 0.80], Ink::Flat(BLACK), 0);
        legs(k, [0.26, 0.74], [0.22, 0.72], 0.18, 0.02, iron);
        k.slab([0.34, 0.32, 0.76], [0.66, 0.60, 0.775], Ink::Flat(DARK), BACK);
        k.slab([0.60, 0.44, 0.775], [0.63, 0.50, 0.80], Ink::Flat(CHROME), BACK);
        k.rod([0.5, 0.77, 0.34], [0.5, 2.99, 0.34], 0.07, 9, Ink::Tex(L::Tin));
        stuff(k, 10, [0.62, 0.77, 0.56], h >> 4);
        // Дрова рядом.
        for (i, (y, z)) in [(0.05, 0.86), (0.05, 0.94), (0.13, 0.90)].into_iter().enumerate() {
            k.rod([0.12 + i as f32 * 0.02, y, z], [0.50, y, z], 0.045, 6, Ink::Tex(L::Bark));
        }
        return;
    }
    // Голландка: столб изразцов или белёный, до потолка.
    let skin = if form == 0 { [Ink::Tex(L::TileW), Ink::Tex(L::TileB)][(h >> 2) as usize & 1] } else { Ink::Tex(L::Ceiling) };
    k.slab([0.06, 0.0, 0.0], [0.94, 2.78, 0.80], skin, DOWN | BACK);
    k.soft([0.01, 2.78, 0.0], [0.99, 2.88, 0.86], 0.02, Ink::Flat(MILK), BACK);
    k.slab([0.10, 2.88, 0.02], [0.90, 3.0, 0.76], skin, DOWN | BACK | TOP);
    k.soft([0.02, 0.0, 0.0], [0.98, 0.14, 0.84], 0.012, Ink::Flat(if form == 0 { MILK } else { BRICK }), DOWN | BACK);
    for (y0, y1) in [(0.20, 0.32), (0.42, 0.72)] {
        k.slab([0.34, y0, 0.80], [0.66, y1, 0.82], Ink::Flat(BLACK), BACK);
        k.slab([0.60, (y0 + y1) / 2.0 - 0.02, 0.82], [0.63, (y0 + y1) / 2.0 + 0.02, 0.845], Ink::Flat(BRASS), BACK);
    }
    k.slab([0.44, 2.10, 0.80], [0.56, 2.18, 0.812], Ink::Flat(BLACK), BACK);
    // Железный лист от искр на полу.
    k.slab([0.12, 0.0, 0.80], [0.88, 0.008, 1.0], Ink::Tex(L::Tin), DOWN | BACK);
}

/// Велосипед у стены, рисуется целиком от левой клетки.
fn bike(k: &mut Kit, h: u32) {
    let paint = Ink::Flat([RED, BLUE, GREEN, BLACK, TEAL][h as usize % 5]);
    // Детский вдвое меньше и с ещё двумя колёсиками.
    let kid = h >> 3 & 3 == 0;
    let t = if kid { 0.62 } else { 1.0 };
    let z = 0.24;
    let p = |x: f32, y: f32| -> V3 { [0.18 + x * t, y * t, z] };
    let r = 0.31;
    for x in [0.31, 1.33] {
        let tube = 0.018 * t.max(0.8);
        hoop(k, p(x, r), r * t - tube, tube, 18, 2, Ink::Flat(RUBBER));
        for i in 0..6 {
            let (s, c) = (i as f32 / 6.0 * TAU * 0.5).sin_cos();
            k.rod(p(x - c * r * 0.95, r - s * r * 0.95), p(x + c * r * 0.95, r + s * r * 0.95), 0.0035, 3, Ink::Flat(CHROME));
        }
    }
    let (crank, seat, head) = (p(0.74, 0.29), p(0.62, 0.76), p(1.14, 0.80));
    let fork = p(1.18, 0.66);
    for (a, b) in [(p(0.31, r), crank), (p(0.31, r), seat), (crank, seat), (seat, head), (crank, fork), (head, fork), (fork, p(1.33, r))] {
        k.rod(a, b, 0.016, 6, paint);
    }
    k.rod(seat, p(0.60, 0.88), 0.012, 5, Ink::Flat(CHROME));
    k.soft([p(0.50, 0.0)[0], 0.87 * t, z - 0.06], [p(0.74, 0.0)[0], 0.92 * t, z + 0.06], 0.02, Ink::Flat(BLACK), 0);
    k.rod(head, p(1.11, 0.96), 0.012, 5, Ink::Flat(CHROME));
    let bar = p(1.11, 0.96);
    k.rod([bar[0], bar[1], z - 0.22], [bar[0], bar[1], z + 0.24], 0.012, 6, Ink::Flat(CHROME));
    for s in [z - 0.22, z + 0.15] {
        k.rod([bar[0], bar[1], s], [bar[0], bar[1], s + 0.09], 0.018, 6, Ink::Flat(BLACK));
    }
    hoop(k, [crank[0], crank[1], z + 0.03], 0.085 * t, 0.008, 10, 2, Ink::Flat(CHROME));
    k.rod([crank[0], crank[1], z], [crank[0] + 0.12 * t, crank[1] - 0.12 * t, z + 0.06], 0.009, 5, Ink::Flat(CHROME));
    if kid {
        for s in [-0.12, 0.12] {
            hoop(k, [p(0.31, 0.0)[0], 0.07, z + s], 0.055, 0.014, 8, 2, Ink::Flat(RUBBER));
        }
    } else if h >> 5 & 1 == 0 {
        // Багажник.
        k.slab([p(0.06, 0.0)[0], 0.66, z - 0.07], [p(0.52, 0.0)[0], 0.675, z + 0.07], Ink::Flat(DARK), 0);
        k.rod(p(0.12, 0.66), p(0.31, r), 0.007, 4, Ink::Flat(DARK));
    }
}

fn trainer(k: &mut Kit, h: u32) {
    let dark = Ink::Flat(DARK);
    if h & 1 == 0 {
        // Скамья со штангой на стойках.
        k.soft([0.36, 0.40, 0.18], [0.64, 0.48, 0.98], 0.02, Ink::Flat([RED, BLACK, NAVY][(h >> 2) as usize % 3]), 0);
        k.rod([0.5, 0.0, 0.88], [0.5, 0.40, 0.88], 0.025, 6, dark);
        for x in [0.24, 0.76] {
            k.rod([x, 0.0, 0.26], [x, 0.98, 0.26], 0.022, 6, dark);
            k.rod([x, 0.02, 0.08], [x, 0.02, 0.50], 0.022, 6, dark);
        }
        k.rod([0.24, 0.30, 0.26], [0.76, 0.30, 0.26], 0.02, 6, dark);
        k.rod([0.0, 1.0, 0.29], [1.0, 1.0, 0.29], 0.013, 7, Ink::Flat(CHROME));
        for x in [0.04, 0.09, 0.87, 0.92] {
            let r = if !(0.05..=0.9).contains(&x) { 0.13 } else { 0.18 };
            k.rod([x, 1.0, 0.29], [x + 0.04, 1.0, 0.29], r, 12, Ink::Flat(BLACK));
            for (at, s) in [(x, -1.0), (x + 0.04, 1.0)] {
                let ring = |i: usize| { let (q, c) = (i as f32 / 12.0 * TAU).sin_cos(); [at, 1.0 + q * r, 0.29 + c * r] };
                (0..12).step_by(2).for_each(|i| k.put([[at, 1.0, 0.29], ring(i), ring(i + 1), ring(i + 2)], [[s, 0.0, 0.0]; 4], Ink::Flat(RUBBER)));
            }
        }
        // Гантели на полу.
        for x in [0.12, 0.20] {
            k.rod([x, 0.05, 0.66], [x, 0.05, 0.84], 0.014, 5, Ink::Flat(CHROME));
            for z in [0.64, 0.80] {
                k.rod([x, 0.05, z], [x, 0.05, z + 0.05], 0.045, 7, Ink::Flat(BLACK));
            }
        }
    } else {
        // Велотренажёр.
        for z in [0.14, 0.88] {
            k.rod([0.24, 0.03, z], [0.76, 0.03, z], 0.025, 7, dark);
        }
        k.rod([0.5, 0.03, 0.14], [0.5, 0.24, 0.50], 0.03, 7, Ink::Flat(WHITE));
        k.rod([0.5, 0.03, 0.88], [0.5, 0.24, 0.50], 0.03, 7, Ink::Flat(WHITE));
        k.rod([0.44, 0.34, 0.66], [0.56, 0.34, 0.66], 0.21, 16, dark);
        for (x, s) in [(0.44, -1.0), (0.56, 1.0)] {
            let ring = |i: usize| { let (q, c) = (i as f32 / 16.0 * TAU).sin_cos(); [x, 0.34 + q * 0.21, 0.66 + c * 0.21] };
            (0..16).step_by(2).for_each(|i| k.put([[x, 0.34, 0.66], ring(i), ring(i + 1), ring(i + 2)], [[s, 0.0, 0.0]; 4], Ink::Flat(GREY)));
            k.rod([x + s * 0.02, 0.34, 0.52], [x + s * 0.12, 0.34 - s * 0.12, 0.52], 0.012, 5, Ink::Flat(CHROME));
            k.soft([x + s * 0.12 - 0.045, 0.32 - s * 0.12, 0.46], [x + s * 0.12 + 0.045, 0.35 - s * 0.12, 0.58], 0.0, Ink::Flat(BLACK), 0);
        }
        k.rod([0.5, 0.24, 0.46], [0.5, 0.80, 0.30], 0.022, 7, Ink::Flat(CHROME));
        k.soft([0.38, 0.80, 0.18], [0.62, 0.87, 0.42], 0.03, Ink::Flat(BLACK), 0);
        k.rod([0.5, 0.24, 0.62], [0.5, 1.10, 0.84], 0.022, 7, Ink::Flat(WHITE));
        k.rod([0.28, 1.10, 0.80], [0.72, 1.10, 0.80], 0.016, 6, Ink::Flat(BLACK));
        for x in [0.28, 0.72] {
            k.rod([x, 1.10, 0.80], [x, 1.18, 0.64], 0.018, 6, Ink::Flat(BLACK));
        }
        k.soft([0.42, 1.10, 0.80], [0.58, 1.20, 0.86], 0.011, Ink::Flat(DARK), 0);
    }
}

fn aquarium(k: &mut Kit, wood: Ink, h: u32) {
    k.soft([0.04, 0.05, 0.05], [0.96, 0.70, 0.52], 0.012, wood, 0);
    k.slab([0.06, 0.0, 0.08], [0.94, 0.05, 0.48], Ink::Flat(DARK), TOP | DOWN);
    for x in [0.06, 0.505] {
        k.slab([x, 0.09, 0.52], [x + 0.435, 0.66, 0.532], wood, BACK);
        k.slab([if x < 0.3 { 0.46 } else { 0.52 }, 0.34, 0.532], [if x < 0.3 { 0.475 } else { 0.535 }, 0.42, 0.55], Ink::Flat(BRASS), BACK);
    }
    // Вода ушла наполовину и зацвела; у части аквариумов сухое дно.
    let water = h & 3 != 0;
    let (lo, hi) = ([0.06, 0.70, 0.08], [0.94, 1.18, 0.48]);
    k.slab([lo[0], 0.70, lo[2]], [hi[0], 0.76, hi[2]], Ink::Tex(L::Gravel), DOWN);
    if water {
        k.slab([lo[0] + 0.004, 0.76, lo[2] + 0.004], [hi[0] - 0.004, 0.98, hi[2] - 0.004], Ink::Flat(if h >> 3 & 1 == 0 { GREEN } else { TEAL }), DOWN);
    }
    for x in [lo[0], hi[0]] {
        for z in [lo[2], hi[2]] {
            k.rod([x, 0.70, z], [x, 1.18, z], 0.010, 4, Ink::Flat(BLACK));
        }
    }
    for z in [lo[2], hi[2]] {
        k.rod([lo[0], 1.18, z], [hi[0], 1.18, z], 0.011, 4, Ink::Flat(BLACK));
    }
    for x in [lo[0], hi[0]] {
        k.rod([x, 1.18, lo[2]], [x, 1.18, hi[2]], 0.011, 4, Ink::Flat(BLACK));
    }
    k.sheet([lo[0], 0.76], [hi[0], 1.18], lo[2] + 0.002, Ink::Flat(NAVY));
    k.soft([0.10, 1.18, 0.16], [0.90, 1.25, 0.40], 0.012, Ink::Flat(BLACK), 0);
    if !water {
        fronds(k, [0.30, 0.76, 0.28], 5, (0.14, 0.012, 0.16), h, Ink::Flat(OLIVE));
        k.lathe(0.66, 0.28, &[(0.09, 0.76), (0.085, 0.82), (0.05, 0.86), (0.05, 0.94), (0.06, 0.95)], 8, Ink::Flat(BRICK));
    }
}

fn clock(k: &mut Kit, h: u32) {
    let wood = Ink::Tex([L::VeneerD, L::WoodD][h as usize & 1]);
    k.soft([0.26, 0.0, 0.04], [0.74, 0.40, 0.36], 0.012, wood, DOWN);
    k.slab([0.31, 0.40, 0.06], [0.69, 1.40, 0.32], wood, TOP | DOWN);
    k.soft([0.25, 1.40, 0.04], [0.75, 1.92, 0.36], 0.012, wood, 0);
    k.soft([0.22, 1.92, 0.02], [0.78, 1.97, 0.39], 0.012, wood, 0);
    // Циферблат, стрелки, маятник за стеклом.
    disc_z(k, [0.5, 1.66, 0.363], 0.19, Ink::Flat(BRASS));
    disc_z(k, [0.5, 1.66, 0.366], 0.165, Ink::Flat(MILK));
    for i in 0..12 {
        let (s, c) = (i as f32 / 12.0 * TAU).sin_cos();
        let (x, y) = (0.5 + s * 0.14, 1.66 + c * 0.14);
        k.sheet([x - 0.007, y - 0.007], [x + 0.007, y + 0.007], 0.368, Ink::Flat(BLACK));
    }
    let t = (h >> 3 & 63) as f32 * 0.1;
    for (a, l, w) in [(t, 0.085, 0.008), (t * 12.0, 0.13, 0.005)] {
        let (s, c) = a.sin_cos();
        k.flat([[0.5 - c * w, 1.66 + s * w, 0.369], [0.5 + c * w, 1.66 - s * w, 0.369], [0.5 + s * l + c * w * 0.4, 1.66 + c * l, 0.369], [0.5 + s * l - c * w * 0.4, 1.66 + c * l, 0.369]], [0.0, 0.0, 1.0], Ink::Flat(BLACK));
    }
    k.sheet([0.35, 0.46], [0.65, 1.34], 0.322, Ink::Flat(DARK));
    k.slab([0.495, 0.72, 0.322], [0.505, 1.34, 0.328], Ink::Flat(BRASS), BACK);
    disc_z(k, [0.5, 0.70, 0.33], 0.06, Ink::Flat(BRASS));
    for x in [0.41, 0.59] {
        k.rod([x, 0.86, 0.33], [x, 1.06, 0.33], 0.018, 6, Ink::Flat(BRASS));
    }
}

fn sewing(k: &mut Kit, h: u32) {
    // Ножная машина: чугунная станина, столешница, машинка, отрез ткани.
    k.soft([0.04, 0.72, 0.10], [0.96, 0.76, 0.62], 0.011, Ink::Side(L::VeneerD), 0);
    let iron = Ink::Flat(BLACK);
    for x in [0.12, 0.88] {
        k.rod([x, 0.0, 0.16], [x, 0.72, 0.30], 0.014, 5, iron);
        k.rod([x, 0.0, 0.56], [x, 0.72, 0.42], 0.014, 5, iron);
        k.rod([x, 0.02, 0.14], [x, 0.02, 0.58], 0.016, 5, iron);
        k.rod([x, 0.36, 0.22], [x, 0.36, 0.50], 0.012, 5, iron);
    }
    k.rod([0.12, 0.10, 0.36], [0.88, 0.10, 0.36], 0.012, 5, iron);
    k.slab([0.30, 0.09, 0.26], [0.70, 0.105, 0.50], iron, 0);
    hoop(k, [0.80, 0.36, 0.36], 0.15, 0.012, 14, 0, iron);
    let black = Ink::Flat(BLACK);
    k.soft([0.30, 0.76, 0.26], [0.76, 0.80, 0.44], 0.011, black, DOWN);
    k.soft([0.66, 0.80, 0.30], [0.75, 1.00, 0.40], 0.02, black, DOWN);
    k.soft([0.32, 0.95, 0.31], [0.74, 1.03, 0.39], 0.025, black, 0);
    k.soft([0.32, 0.86, 0.315], [0.39, 1.00, 0.385], 0.012, black, TOP);
    k.rod([0.355, 0.80, 0.35], [0.355, 0.86, 0.35], 0.004, 4, Ink::Flat(CHROME));
    k.rod([0.75, 0.96, 0.35], [0.79, 0.96, 0.35], 0.065, 12, Ink::Flat(CHROME));
    k.lathe(0.52, 0.35, &[(0.018, 1.03), (0.018, 1.08)], 7, Ink::Flat([RED, SKY, GREEN][h as usize % 3]));
    let cloth = Ink::Tex([L::DrapeA, L::DrapeB, L::BlanketB, L::SofaC][(h >> 2) as usize & 3]);
    let row = |z: f32, y: f32| -> Vec<V3> { (0..=4).map(|i| [0.08 + i as f32 * 0.07, y + 0.012 * (i as f32 * 2.1 + z * 9.0).sin(), z]).collect() };
    k.skin(&[row(0.20, 0.79), row(0.45, 0.795), row(0.64, 0.775), row(0.67, 0.55), row(0.66, 0.38)], Out::To([0.0, 0.7, 0.7]), cloth);
}

fn ironing(k: &mut Kit, h: u32) {
    // Доска стоит поперёк взгляда, утюг на ней.
    let cloth = Ink::Tex([L::DrapeB, L::Sheet, L::BlanketB][h as usize % 3]);
    let edge: Vec<V3> = vec![[0.02, 0.84, 0.38], [0.02, 0.84, 0.66], [0.70, 0.84, 0.68], [0.90, 0.84, 0.60], [0.98, 0.84, 0.52], [0.90, 0.84, 0.44], [0.70, 0.84, 0.36]];
    let n = edge.len();
    for i in 0..n {
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        k.flat([[0.5, 0.875, 0.52], [a[0], 0.875, a[2]], [b[0], 0.875, b[2]], [b[0], 0.875, b[2]]], [0.0, 1.0, 0.0], cloth);
        k.flat([[0.5, 0.84, 0.52], a, b, b], [0.0, -1.0, 0.0], Ink::Flat(GREY));
        let mid = [(a[0] + b[0]) / 2.0 - 0.5, 0.0, (a[2] + b[2]) / 2.0 - 0.52];
        k.flat([a, b, [b[0], 0.875, b[2]], [a[0], 0.875, a[2]]], mid, cloth);
    }
    let steel = Ink::Flat(CHROME);
    for z in [0.42, 0.62] {
        k.rod([0.12, 0.0, z], [0.78, 0.84, z], 0.012, 5, steel);
        k.rod([0.82, 0.0, z], [0.18, 0.84, z], 0.012, 5, steel);
    }
    for x in [0.12, 0.82] {
        k.rod([x, 0.015, 0.36], [x, 0.015, 0.68], 0.014, 5, steel);
    }
    // Утюг стоит на пятке.
    k.cone([0.24, 0.875, 0.52], [0.24, 1.10, 0.52], 0.075, 0.018, 8, steel);
    k.soft([0.27, 0.90, 0.48], [0.36, 1.02, 0.56], 0.02, Ink::Flat([RED, BLUE, TEAL][(h >> 3) as usize % 3]), 0);
    // Рубашка на другом конце.
    k.soft([0.52, 0.875, 0.42], [0.78, 0.90, 0.62], 0.011, Ink::Flat([WHITE, SKY, PINK][(h >> 5) as usize % 3]), DOWN);
}

/// Чемоданы, которые собрали и не взяли.
fn bags(k: &mut Kit, h: u32) {
    let case = |k: &mut Kit, lo: V3, hi: V3, paint: usize| {
        k.soft(lo, hi, 0.02, Ink::Flat(paint), DOWN);
        let y = (lo[1] + hi[1]) / 2.0;
        k.slab([lo[0] - 0.002, y - 0.008, lo[2] + 0.02], [hi[0] + 0.002, y + 0.008, hi[2] + 0.003], Ink::Flat(BRASS), BACK | TOP | DOWN);
        let m = (lo[0] + hi[0]) / 2.0;
        for x in [lo[0] + 0.07, hi[0] - 0.09] {
            k.slab([x, y - 0.03, hi[2]], [x + 0.03, y + 0.03, hi[2] + 0.008], Ink::Flat(BRASS), BACK);
        }
        k.rod([m - 0.07, y, hi[2]], [m - 0.06, y, hi[2] + 0.045], 0.009, 4, Ink::Flat(BLACK));
        k.rod([m + 0.07, y, hi[2]], [m + 0.06, y, hi[2] + 0.045], 0.009, 4, Ink::Flat(BLACK));
        k.rod([m - 0.06, y, hi[2] + 0.045], [m + 0.06, y, hi[2] + 0.045], 0.012, 5, Ink::Flat(BLACK));
    };
    let paint = |i: usize| [BROWN, WINE, DARK, NAVY, OLIVE, MUSTARD][(h >> (i * 4)) as usize % 6];
    case(k, [0.10, 0.0, 0.10], [0.86, 0.24, 0.62], paint(0));
    if h & 1 == 0 {
        case(k, [0.16, 0.24, 0.12], [0.78, 0.42, 0.58], paint(1));
    }
    match (h >> 1) % 3 {
        0 => {
            // Клетчатая сумка.
            k.soft([0.18, 0.0, 0.68], [0.72, 0.32, 0.94], 0.03, Ink::Tex(L::BlanketC), DOWN);
            for z in [0.74, 0.88] {
                k.rod([0.32, 0.31, z], [0.38, 0.44, z], 0.010, 4, Ink::Flat(NAVY));
                k.rod([0.58, 0.31, z], [0.52, 0.44, z], 0.010, 4, Ink::Flat(NAVY));
                k.rod([0.38, 0.44, z], [0.52, 0.44, z], 0.010, 4, Ink::Flat(NAVY));
            }
        }
        1 => {
            // Рюкзак.
            k.soft([0.40, 0.0, 0.66], [0.74, 0.44, 0.88], 0.05, Ink::Flat(paint(2)), DOWN);
            k.soft([0.45, 0.06, 0.86], [0.69, 0.24, 0.94], 0.03, Ink::Flat(paint(2)), BACK);
        }
        _ => {
            // Связка книг.
            stuff(k, 1, [0.50, 0.0, 0.80], h >> 5);
        }
    }
}

fn easel(k: &mut Kit, h: u32) {
    let wood = Ink::Tex(L::Veneer);
    for x in [0.18, 0.82] {
        k.rod([x, 0.0, 0.72], [0.5 + (x - 0.5) * 0.2, 1.72, 0.34], 0.018, 5, wood);
    }
    k.rod([0.5, 0.0, 0.06], [0.5, 1.66, 0.34], 0.018, 5, wood);
    k.slab([0.18, 0.72, 0.54], [0.82, 0.75, 0.64], wood, 0);
    // Холст с наклоном назад: этюд или начатая картина.
    let q = |x: f32, y: f32, d: f32| [x, y, 0.60 - (y - 0.75) * 0.22 + d];
    let c = [[0.20, 0.75], [0.80, 0.75], [0.80, 1.42], [0.20, 1.42]];
    k.flat(c.map(|p| q(p[0], p[1], -0.02)), [0.0, 0.0, -1.0], Ink::Flat(CARD));
    k.put(c.map(|p| q(p[0], p[1], 0.0)), [[0.0, 0.21, 0.98]; 4], if h.is_multiple_of(3) { Ink::Flat(MILK) } else { Ink::Art([0, 1, 2, 4, 6][h as usize % 5]) });
    for i in 0..4 {
        k.lathe(0.30 + i as f32 * 0.12, 0.61, &[(0.018, 0.75), (0.018, 0.79)], 6, Ink::Flat([RED, YELLOW, BLUE, GREEN][i]));
    }
    // Банка с кистями на полу.
    k.lathe(0.86, 0.90, &[(0.05, 0.0), (0.05, 0.13)], 9, Ink::Flat(TIN));
    for (a, b) in [(-0.02, 0.05), (0.03, -0.04), (0.0, 0.02)] {
        k.rod([0.86, 0.06, 0.90], [0.86 + a, 0.30, 0.90 + b], 0.006, 4, wood);
    }
}

fn guitar(k: &mut Kit, h: u32) {
    // Гитара на подставке, чуть откинута.
    let body = Ink::Tex([L::Veneer, L::VeneerD, L::WoodD][h as usize % 3]);
    let lean = |y: f32| 0.42 - y * 0.12;
    let line: Vec<(f32, f32)> = vec![(0.0, 0.10), (0.13, 0.12), (0.185, 0.22), (0.165, 0.34), (0.115, 0.42), (0.135, 0.52), (0.11, 0.60), (0.03, 0.64)];
    let row = |s: f32| -> Vec<Vec<V3>> { line.iter().map(|&(w, y)| vec![[0.5 - w, y, lean(y) + s], [0.5, y, lean(y) + s], [0.5 + w, y, lean(y) + s]]).collect() };
    k.skin(&row(0.05), Out::To([0.0, 0.1, 1.0]), body);
    k.skin(&row(-0.05), Out::To([0.0, 0.0, -1.0]), body);
    for s in [-1.0, 1.0] {
        let rim: Vec<Vec<V3>> = line.iter().map(|&(w, y)| vec![[0.5 + s * w, y, lean(y) - 0.05], [0.5 + s * w, y, lean(y) + 0.05]]).collect();
        k.skin(&rim, Out::From([0.5, 0.35, lean(0.35)]), Ink::Tex(L::VeneerD));
    }
    disc_z(k, [0.5, 0.43, lean(0.43) + 0.056], 0.045, Ink::Flat(BLACK));
    k.slab([0.42, 0.24, lean(0.24) + 0.05], [0.58, 0.262, lean(0.24) + 0.065], Ink::Flat(DARK), BACK);
    k.rod([0.5, 0.60, lean(0.60) + 0.05], [0.5, 1.14, lean(1.14) + 0.05], 0.024, 4, Ink::Flat(DARK));
    k.soft([0.46, 1.13, lean(1.2) + 0.01], [0.54, 1.28, lean(1.2) + 0.045], 0.0, body, 0);
    for x in [0.485, 0.5, 0.515] {
        k.rod([x, 0.25, lean(0.25) + 0.066], [x, 1.14, lean(1.14) + 0.078], 0.0015, 3, Ink::Flat(CHROME));
    }
    let steel = Ink::Flat(BLACK);
    for x in [0.34, 0.66] {
        k.rod([x, 0.0, 0.60], [0.5, 0.26, 0.28], 0.010, 5, steel);
        k.rod([0.5 + (x - 0.5) * 0.6, 0.10, 0.30], [0.5 + (x - 0.5) * 0.6, 0.10, 0.50], 0.010, 5, steel);
    }
    k.rod([0.5, 0.0, 0.14], [0.5, 0.26, 0.28], 0.010, 5, steel);
}

fn laundry(k: &mut Kit, h: u32) {
    // Плетёная корзина с бельём через край.
    k.lathe(0.5, 0.42, &[(0.20, 0.0), (0.25, 0.44), (0.265, 0.45), (0.265, 0.48), (0.245, 0.48)], 14, Ink::Side([L::Veneer, L::VeneerD][h as usize & 1]));
    for y in [0.12, 0.26, 0.38] {
        hoop(k, [0.5, y, 0.42], 0.205 + y * 0.11, 0.009, 14, 1, Ink::Flat(HONEY));
    }
    k.lathe(0.5, 0.42, &[(0.245, 0.44), (0.18, 0.54), (0.08, 0.58), (0.0, 0.56)], 9, Ink::Tex([L::Sheet, L::BlanketB, L::DrapeB][(h >> 1) as usize % 3]));
    let ink = Ink::Flat([SKY, PINK, WHITE, MUSTARD][(h >> 3) as usize & 3]);
    let row = |y: f32, z: f32| -> Vec<V3> { (0..=3).map(|i| [0.40 + i as f32 * 0.07, y - (i % 2) as f32 * 0.015, z]).collect() };
    k.skin(&[row(0.53, 0.50), row(0.50, 0.66), row(0.38, 0.71), row(0.24, 0.70)], Out::To([0.0, 0.5, 1.0]), ink);
}

fn boiler(k: &mut Kit, h: u32) {
    // Водонагреватель висит над полом, под ним трубы, ведро и швабра.
    k.lathe(0.5, 0.27, &[(0.0, 0.98), (0.18, 1.0), (0.225, 1.05), (0.225, 1.72), (0.18, 1.78), (0.0, 1.80)], 16, Ink::Flat(WHITE));
    disc_z(k, [0.5, 1.14, 0.497], 0.035, Ink::Flat(BLACK));
    for x in [0.42, 0.58] {
        k.rod([x, 0.0, 0.10], [x, 1.02, 0.18], 0.014, 6, Ink::Flat(if x < 0.5 { CHROME } else { TIN }));
    }
    k.lathe(0.32, 0.62, &[(0.11, 0.0), (0.145, 0.26), (0.15, 0.26), (0.105, 0.01), (0.0, 0.01)], 12, Ink::Flat([TIN, SKY, RED][h as usize % 3]));
    k.rod([0.34, 0.05, 0.60], [0.78, 1.42, 0.10], 0.012, 5, Ink::Tex(L::Veneer));
}

// ---------- Магазины и учреждения ----------

fn till(k: &mut Kit, h: u32) {
    // Прилавок с кассовым аппаратом и весами.
    k.slab([0.0, 0.0, 0.18], [1.0, 0.86, 0.80], Ink::Tex(L::Veneer), TOP | DOWN);
    k.soft([0.0, 0.86, 0.12], [1.0, 0.91, 0.86], 0.011, Ink::Flat(GREY), 0);
    k.soft([0.10, 0.91, 0.28], [0.52, 1.05, 0.68], 0.012, Ink::Flat(CREAM), DOWN);
    k.slab([0.16, 1.05, 0.30], [0.46, 1.17, 0.36], Ink::Flat(DARK), DOWN);
    k.sheet([0.19, 1.08], [0.43, 1.14], 0.362, Ink::Flat(GREEN));
    for i in 0..12 {
        let (x, z) = (0.15 + (i % 4) as f32 * 0.075, 0.44 + (i / 4) as f32 * 0.07);
        k.slab([x, 1.05, z], [x + 0.055, 1.065, z + 0.05], Ink::Flat(if i == 11 { RED } else { WHITE }), DOWN);
    }
    if h & 1 == 0 {
        k.soft([0.62, 0.91, 0.32], [0.92, 0.99, 0.66], 0.011, Ink::Flat(WHITE), DOWN);
        k.slab([0.60, 1.0, 0.34], [0.94, 1.015, 0.60], Ink::Flat(CHROME), 0);
        k.sheet([0.67, 0.93], [0.87, 0.97], 0.662, Ink::Flat(BLACK));
    } else {
        k.slab([0.64, 0.91, 0.40], [0.88, 1.12, 0.52], Ink::Whole(L::Carton), DOWN);
    }
}
fn freezer(k: &mut Kit, h: u32) {
    k.soft([0.02, 0.06, 0.06], [0.98, 0.84, 0.92], 0.012, Ink::Tex(L::Enamel), TOP);
    k.slab([0.05, 0.0, 0.10], [0.95, 0.06, 0.88], Ink::Flat(BLACK), TOP | DOWN);
    k.sheet([0.10, 0.34], [0.90, 0.66], 0.923, Ink::Flat([BLUE, RED, TEAL][h as usize % 3]));
    k.sheet([0.16, 0.46], [0.84, 0.54], 0.925, Ink::Flat(WHITE));
    pit(k, [0.07, 0.40, 0.11], [0.93, 0.84, 0.87], Ink::Flat(WHITE));
    for (x0, x1, y) in [(0.03, 0.52, 0.845), (0.48, 0.97, 0.862)] {
        // Раздвижные стёкла: одно сдвинуто.
        let d = if x0 < 0.1 && h >> 2 & 1 == 0 { 0.18 } else { 0.0 };
        k.slab([x0 + d, y, 0.08], [x1 + d, y + 0.012, 0.12], Ink::Flat(GREY), 0);
        k.slab([x0 + d, y, 0.86], [x1 + d, y + 0.012, 0.90], Ink::Flat(GREY), 0);
        k.slab([x0 + d, y, 0.12], [x0 + d + 0.03, y + 0.012, 0.86], Ink::Flat(GREY), 0);
        k.slab([x1 + d - 0.03, y, 0.12], [x1 + d, y + 0.012, 0.86], Ink::Flat(GREY), 0);
    }
    for i in 0..(h >> 4) as i32 % 4 {
        let x = 0.14 + i as f32 * 0.24;
        k.slab([x, 0.41, 0.30], [x + 0.18, 0.47, 0.52], Ink::Flat([SKY, YELLOW, PINK][i as usize % 3]), DOWN);
    }
}
fn vending(k: &mut Kit, h: u32) {
    let paint = [RED, BLUE, DARK][h as usize % 3];
    k.soft([0.03, 0.05, 0.05], [0.97, 1.92, 0.86], 0.012, Ink::Flat(paint), DOWN);
    k.slab([0.08, 0.0, 0.10], [0.92, 0.05, 0.80], Ink::Flat(BLACK), TOP | DOWN);
    // Витрина почти пуста: стекло выбито или товар забрали.
    k.sheet([0.08, 0.52], [0.70, 1.82], 0.862, Ink::Flat(BLACK));
    for i in 0..5 {
        let y = 0.58 + i as f32 * 0.25;
        k.slab([0.09, y, 0.862], [0.69, y + 0.02, 0.872], Ink::Flat(GREY), BACK);
        for j in 0..4 {
            let g = hash([h as i32 & 0xFFFF, i, j], 25);
            if g.is_multiple_of(5) {
                let x = 0.12 + j as f32 * 0.145;
                k.slab([x, y + 0.02, 0.862], [x + 0.10, y + 0.17, 0.875], Ink::Flat([YELLOW, RED, GREEN, SKY][(g >> 4) as usize & 3]), BACK);
            }
        }
    }
    k.sheet([0.76, 1.24], [0.92, 1.44], 0.863, Ink::Flat(SCREEN));
    for i in 0..9 {
        let (x, y) = (0.765 + (i % 3) as f32 * 0.055, 1.02 + (i / 3) as f32 * 0.055);
        k.sheet([x, y], [x + 0.04, y + 0.04], 0.863, Ink::Flat(GREY));
    }
    k.sheet([0.80, 0.86], [0.88, 0.90], 0.863, Ink::Flat(BLACK));
    k.slab([0.14, 0.20, 0.862], [0.64, 0.40, 0.875], Ink::Flat(BLACK), BACK);
}
fn cooler(k: &mut Kit) {
    k.soft([0.30, 0.02, 0.14], [0.70, 0.94, 0.52], 0.012, Ink::Flat(WHITE), DOWN);
    k.sheet([0.34, 0.60], [0.66, 0.84], 0.522, Ink::Flat(GREY));
    for (x, c) in [(0.42, BLUE), (0.55, RED)] {
        k.slab([x, 0.72, 0.52], [x + 0.04, 0.76, 0.57], Ink::Flat(c), BACK);
    }
    k.slab([0.36, 0.56, 0.52], [0.64, 0.585, 0.62], Ink::Flat(DARK), BACK);
    k.lathe(0.5, 0.33, &[(0.05, 0.94), (0.06, 1.0), (0.155, 1.06), (0.155, 1.34), (0.13, 1.38), (0.0, 1.38)], 14, Ink::Flat(SKY));
    for y in [1.13, 1.25] {
        hoop(k, [0.5, y, 0.33], 0.156, 0.007, 14, 1, Ink::Flat(BLUE));
    }
}
fn copier(k: &mut Kit) {
    k.soft([0.08, 0.04, 0.08], [0.92, 0.72, 0.78], 0.012, Ink::Flat(CREAM), DOWN);
    for y in [0.10, 0.28, 0.46] {
        k.slab([0.12, y, 0.78], [0.88, y + 0.15, 0.795], Ink::Flat(GREY), BACK);
        k.slab([0.40, y + 0.09, 0.795], [0.60, y + 0.11, 0.81], Ink::Flat(DARK), BACK);
    }
    k.soft([0.06, 0.80, 0.08], [0.94, 0.96, 0.74], 0.012, Ink::Flat(CREAM), 0);
    k.slab([0.10, 0.72, 0.10], [0.18, 0.80, 0.70], Ink::Flat(GREY), TOP | DOWN);
    k.slab([0.18, 0.72, 0.14], [0.92, 0.735, 0.72], Ink::Flat(PAPER), DOWN);
    k.soft([0.08, 0.96, 0.10], [0.92, 1.03, 0.66], 0.012, Ink::Flat(WHITE), DOWN);
    k.slab([0.62, 0.96, 0.66], [0.92, 0.985, 0.80], Ink::Flat(DARK), 0);
    k.flat([[0.66, 0.987, 0.69], [0.78, 0.987, 0.69], [0.78, 0.987, 0.77], [0.66, 0.987, 0.77]], [0.0, 1.0, 0.0], Ink::Flat(GREEN));
}
fn drip(k: &mut Kit, h: u32) {
    let steel = Ink::Flat(CHROME);
    for i in 0..5 {
        let (s, c) = (i as f32 / 5.0 * TAU).sin_cos();
        k.rod([0.5, 0.08, 0.5], [0.5 + c * 0.24, 0.05, 0.5 + s * 0.24], 0.012, 5, steel);
        k.lathe(0.5 + c * 0.24, 0.5 + s * 0.24, &[(0.0, 0.0), (0.024, 0.024), (0.0, 0.05)], 6, Ink::Flat(BLACK));
    }
    k.rod([0.5, 0.06, 0.5], [0.5, 1.82, 0.5], 0.012, 6, steel);
    k.rod([0.36, 1.82, 0.5], [0.64, 1.82, 0.5], 0.008, 5, steel);
    k.slab([0.60, 1.46, 0.485], [0.70, 1.74, 0.515], Ink::Flat(GLASS), 0);
    k.rod([0.65, 1.74, 0.5], [0.64, 1.82, 0.5], 0.005, 4, steel);
    if h & 1 == 0 {
        k.slab([0.31, 1.50, 0.485], [0.41, 1.74, 0.515], Ink::Flat(AMBER), 0);
    }
    for (a, b) in [([0.65, 1.46, 0.5], [0.68, 1.10, 0.54]), ([0.68, 1.10, 0.54], [0.56, 0.74, 0.60]), ([0.56, 0.74, 0.60], [0.66, 0.40, 0.62])] {
        k.rod(a, b, 0.004, 3, Ink::Flat(MILK));
    }
}
fn wheelchair(k: &mut Kit) {
    let steel = Ink::Flat(CHROME);
    for x in [0.16, 0.84] {
        hoop(k, [x, 0.31, 0.40], 0.29, 0.016, 16, 0, Ink::Flat(RUBBER));
        for i in 0..4 {
            let (s, c) = (i as f32 / 4.0 * TAU * 0.5).sin_cos();
            k.rod([x, 0.31 - s * 0.28, 0.40 - c * 0.28], [x, 0.31 + s * 0.28, 0.40 + c * 0.28], 0.004, 3, steel);
        }
        hoop(k, [x, 0.08, 0.80], 0.065, 0.014, 9, 0, Ink::Flat(RUBBER));
        let i = if x < 0.5 { x + 0.05 } else { x - 0.05 };
        for (a, b) in [([i, 0.14, 0.80], [i, 0.46, 0.76]), ([i, 0.46, 0.20], [i, 0.46, 0.78]), ([i, 0.20, 0.22], [i, 0.94, 0.16]), ([i, 0.66, 0.18], [i, 0.66, 0.66]), ([i, 0.66, 0.66], [i, 0.46, 0.70]), ([i, 0.94, 0.16], [i, 0.95, 0.04]), ([i, 0.46, 0.76], [i, 0.12, 0.94])] {
            k.rod(a, b, 0.012, 5, steel);
        }
        k.soft([i - 0.03, 0.67, 0.26], [i + 0.03, 0.70, 0.62], 0.011, Ink::Flat(BLACK), 0);
        k.slab([i - 0.02 + if x < 0.5 { 0.0 } else { -0.12 }, 0.10, 0.86], [i + 0.02 + if x < 0.5 { 0.12 } else { 0.0 }, 0.12, 0.99], Ink::Flat(BLACK), 0);
    }
    k.soft([0.21, 0.45, 0.20], [0.79, 0.48, 0.72], 0.011, Ink::Flat(NAVY), 0);
    k.soft([0.21, 0.52, 0.165], [0.79, 0.90, 0.19], 0.011, Ink::Flat(NAVY), 0);
}
fn divider(k: &mut Kit) {
    // Ширма в три створки гармошкой.
    let p = [[0.02, 0.36], [0.34, 0.60], [0.66, 0.40], [0.98, 0.62]];
    for w in p.windows(2) {
        let ([ax, az], [bx, bz]) = (w[0], w[1]);
        for (n, d) in [(1.0, 0.004), (-1.0, -0.004)] {
            let (nx, nz) = ((az - bz) * n, (bx - ax) * n);
            k.flat([[ax, 0.22, az + d], [bx, 0.22, bz + d], [bx, 1.72, bz + d], [ax, 1.72, az + d]], [nx, 0.0, nz], Ink::Tex(L::Sheet));
        }
        for y in [0.22, 1.72] {
            k.rod([ax, y, az], [bx, y, bz], 0.011, 5, Ink::Flat(WHITE));
        }
    }
    for [x, z] in p {
        k.rod([x, 0.0, z], [x, 1.74, z], 0.013, 6, Ink::Flat(WHITE));
        k.rod([x, 0.015, z - 0.13], [x, 0.015, z + 0.13], 0.012, 5, Ink::Flat(WHITE));
    }
}
/// Больничная каталка в две клетки.
fn gurney(k: &mut Kit, h: u32) {
    let steel = Ink::Flat(CHROME);
    for x in [0.22, 1.78] {
        for z in [0.22, 0.70] {
            k.rod([x, 0.12, z], [x, 0.62, z], 0.014, 6, steel);
            hoop(k, [x, 0.07, z], 0.055, 0.016, 9, 2, Ink::Flat(RUBBER));
        }
        k.rod([x, 0.30, 0.22], [x, 0.30, 0.70], 0.011, 5, steel);
    }
    for z in [0.22, 0.70] {
        k.rod([0.22, 0.30, z], [1.78, 0.30, z], 0.011, 5, steel);
        k.rod([0.30, 0.92, z - 0.02 + if z > 0.5 { 0.06 } else { -0.04 }], [1.60, 0.92, z - 0.02 + if z > 0.5 { 0.06 } else { -0.04 }], 0.011, 5, steel);
        for x in [0.30, 0.95, 1.60] {
            let e = z - 0.02 + if z > 0.5 { 0.06 } else { -0.04 };
            k.rod([x, 0.64, e], [x, 0.92, e], 0.009, 5, steel);
        }
    }
    k.slab([0.12, 0.60, 0.17], [1.88, 0.65, 0.75], Ink::Flat(GREY), 0);
    k.soft([0.13, 0.65, 0.18], [1.87, 0.74, 0.74], 0.025, Ink::Flat(TEAL), DOWN);
    pillow(k, [0.34, 0.74, 0.46], [0.17, 0.09, 0.20], 0.0);
    if !h.is_multiple_of(3) {
        // Скомканная простыня, на некоторых бурое пятно.
        let rows: Vec<Vec<V3>> = (0..=5).map(|i| (0..=5).map(|j| {
            let (u, v) = (i as f32 / 5.0, j as f32 / 5.0);
            [0.85 + u * 0.85, 0.755 + 0.035 * ((u * 9.0 + v * 5.0).sin() * (v * 7.0).cos()).abs(), 0.20 + v * 0.52]
        }).collect()).collect();
        k.skin(&rows, Out::To([0.0, 1.0, 0.0]), Ink::Tex(L::Sheet));
        if h % 3 == 1 {
            k.disc([1.1, 0.80, 0.46], 0.09, 10, true, Ink::Flat(WINE));
        }
    }
}

/// Стеллаж посреди зала: две стороны полок у общей спинки, у крайних торец. Стоит вдоль своего ряда.
fn gondola(k: &mut Kit, c: Cell, get: &impl Fn(Cell) -> B, h: u32) {
    let rack = |d: Cell| matches!(get(add(c, d)), B::Gondola | B::Shelf);
    k.turn = usize::from((rack([0, 0, 1]) || rack([0, 0, -1])) && !(rack([1, 0, 0]) || rack([-1, 0, 0])));
    let right = TURNS[(k.turn + 1) % 4];
    let ends = [get(add(c, right.map(|v| -v))) != B::Gondola, get(add(c, right)) != B::Gondola];
    let (steel, board) = (Ink::Flat(WHITE), Ink::Flat(GREY));
    k.slab([0.0, 0.0, 0.10], [1.0, 0.14, 0.90], steel, DOWN | if ends[0] { 0 } else { LEFT } | if ends[1] { 0 } else { RIGHT });
    k.slab([0.0, 0.14, 0.485], [1.0, 1.42, 0.515], board, DOWN | if ends[0] { 0 } else { LEFT } | if ends[1] { 0 } else { RIGHT });
    for (i, y) in [0.50, 0.86, 1.20].into_iter().enumerate() {
        let d = 0.36 - i as f32 * 0.05;
        // Часть полок сорвана.
        for (s, a, b) in [(0, 0.485 - d, 0.485), (1, 0.515, 0.515 + d)] {
            let g = hash(c, 60 + i as u32 * 2 + s);
            if g.is_multiple_of(6) {
                continue;
            }
            k.slab([0.0, y, a], [1.0, y + 0.03, b], steel, LEFT | RIGHT | if s == 0 { FRONT } else { BACK });
            if g % 5 == 1 {
                // Забытая мелочь: пачка или банка.
                let (x, z) = (0.15 + (g >> 4 & 7) as f32 * 0.08, (a + b) / 2.0);
                if g >> 8 & 1 == 0 {
                    k.slab([x, y + 0.03, z - 0.06], [x + 0.13, y + 0.21, z + 0.05], Ink::Flat([RED, YELLOW, SKY, GREEN][(g >> 9) as usize & 3]), DOWN);
                } else {
                    k.lathe(x + 0.06, z, &[(0.045, y + 0.03), (0.045, y + 0.14), (0.0, y + 0.14)], 8, Ink::Flat(TIN));
                }
            }
        }
    }
    for (on, x) in [(ends[0], 0.0), (true, 0.985)] {
        if on {
            k.slab([x, 0.14, 0.46], [x + 0.015, 1.46, 0.54], Ink::Flat(DARK), DOWN);
        }
    }
    let _ = h;
}

// ---------- Цеха и гаражи ----------

fn barrel(k: &mut Kit, h: u32) {
    let ink = Ink::Flat([BLUE, RED, OLIVE, BRICK, MUSTARD][h as usize % 5]);
    k.lathe(0.5, 0.5, &[(0.29, 0.0), (0.30, 0.02), (0.29, 0.28), (0.305, 0.30), (0.29, 0.32), (0.29, 0.58), (0.305, 0.60), (0.29, 0.62), (0.29, 0.86), (0.305, 0.88), (0.28, 0.88), (0.28, 0.86), (0.0, 0.86)], 16, ink);
    k.lathe(0.64, 0.5, &[(0.035, 0.86), (0.035, 0.885), (0.0, 0.885)], 8, Ink::Flat(TIN));
    k.lathe(0.40, 0.42, &[(0.02, 0.86), (0.02, 0.88), (0.0, 0.88)], 6, Ink::Flat(TIN));
}
fn sacks(k: &mut Kit, h: u32) {
    // Мешки на поддоне.
    for z in [0.08, 0.46, 0.84] {
        k.slab([0.04, 0.0, z], [0.96, 0.08, z + 0.08], Ink::Tex(L::Wood), DOWN);
    }
    for i in 0..5 {
        let x = 0.04 + i as f32 * 0.19;
        k.slab([x, 0.08, 0.06], [x + 0.15, 0.10, 0.94], Ink::Tex(L::Wood), 0);
    }
    let ink = Ink::Tex([L::Cloth, L::DrapeB, L::Carton][h as usize % 3]);
    let list: &[V3] = &[[0.27, 0.10, 0.30], [0.73, 0.10, 0.32], [0.28, 0.10, 0.72], [0.72, 0.10, 0.70], [0.30, 0.28, 0.50], [0.70, 0.28, 0.46], [0.50, 0.46, 0.48]];
    for c in &list[..4 + (h >> 3) as usize % 4] {
        let rows: Vec<Vec<V3>> = (0..=4).map(|i| {
            let v = i as f32 / 2.0 - 1.0;
            (0..=6).map(|j| { let (s, q) = (j as f32 / 6.0 * TAU * 0.5).sin_cos(); let r = (1.0 - v.powi(4) * 0.55).sqrt(); [c[0] - q * 0.215 * r, c[1] + s * 0.18 * r, c[2] + v * 0.19] }).collect()
        }).collect();
        k.skin(&rows, Out::From([c[0], c[1], c[2]]), ink);
        for s in [-1.0, 1.0] {
            let z = c[2] + s * 0.19;
            k.flat([[c[0] - 0.14, c[1], z], [c[0] + 0.14, c[1], z], [c[0] + 0.09, c[1] + 0.11, z], [c[0] - 0.09, c[1] + 0.11, z]], [0.0, 0.0, s], ink);
        }
    }
}
fn lathe(k: &mut Kit, h: u32) {
    // Токарный станок или сверлильный.
    let paint = Ink::Flat([GREEN, GREY, TEAL][h as usize % 3]);
    if h >> 2 & 1 == 0 {
        for x in [0.04, 0.70] {
            k.soft([x, 0.0, 0.20], [x + 0.26, 0.62, 0.66], 0.012, paint, DOWN);
        }
        k.soft([0.02, 0.62, 0.16], [0.98, 0.74, 0.70], 0.012, paint, 0);
        k.soft([0.02, 0.74, 0.20], [0.32, 1.16, 0.62], 0.02, paint, DOWN);
        k.rod([0.32, 0.98, 0.42], [0.40, 0.98, 0.42], 0.10, 10, Ink::Flat(CHROME));
        k.rod([0.40, 0.98, 0.42], [0.72, 0.98, 0.42], 0.03, 8, Ink::Flat(TIN));
        k.soft([0.72, 0.74, 0.30], [0.94, 1.04, 0.54], 0.012, paint, DOWN);
        hoop(k, [0.96, 0.96, 0.42], 0.07, 0.010, 10, 0, Ink::Flat(CHROME));
        k.slab([0.48, 0.74, 0.30], [0.62, 0.86, 0.66], Ink::Flat(BLACK), DOWN);
        for (x, c) in [(0.09, RED), (0.17, GREEN)] {
            k.slab([x, 1.02, 0.62], [x + 0.045, 1.065, 0.64], Ink::Flat(c), BACK);
        }
    } else {
        k.soft([0.20, 0.0, 0.10], [0.80, 0.08, 0.84], 0.012, paint, DOWN);
        k.rod([0.5, 0.08, 0.26], [0.5, 1.70, 0.26], 0.05, 10, Ink::Flat(CHROME));
        k.soft([0.24, 0.72, 0.32], [0.76, 0.77, 0.82], 0.011, Ink::Flat(BLACK), 0);
        k.soft([0.36, 1.26, 0.12], [0.64, 1.62, 0.74], 0.025, paint, 0);
        k.rod([0.5, 1.02, 0.60], [0.5, 1.26, 0.60], 0.025, 8, Ink::Flat(CHROME));
        k.cone([0.5, 0.86, 0.60], [0.5, 1.02, 0.60], 0.006, 0.012, 6, Ink::Flat(TIN));
        for i in 0..3 {
            let (s, c) = (i as f32 / 3.0 * TAU).sin_cos();
            k.rod([0.66, 1.36, 0.60], [0.68, 1.36 + s * 0.17, 0.60 + c * 0.17], 0.009, 5, Ink::Flat(CHROME));
        }
    }
}
fn tyres(k: &mut Kit, h: u32) {
    for i in 0..2 + h as usize % 3 {
        let y = i as f32 * 0.21;
        let g = h >> (i * 3 + 2);
        let (x, z) = (0.5 + (g & 3) as f32 * 0.012, 0.5 + (g >> 2 & 3) as f32 * 0.012);
        k.lathe(x, z, &[(0.20, y + 0.03), (0.25, y), (0.32, y + 0.02), (0.34, y + 0.06), (0.34, y + 0.14), (0.32, y + 0.18), (0.25, y + 0.20), (0.20, y + 0.17)], 16, Ink::Flat(RUBBER));
        let ring = |y: f32| -> Vec<V3> { (0..=12).map(|i| { let (s, c) = (i as f32 / 12.0 * TAU).sin_cos(); [x + c * 0.20, y, z + s * 0.20] }).collect() };
        k.skin(&[ring(y + 0.03), ring(y + 0.17)], Out::Into([x, y + 0.1, z]), Ink::Flat(BLACK));
    }
}
fn cylinders(k: &mut Kit, h: u32) {
    for (i, x) in [0.30, 0.70].into_iter().enumerate() {
        let ink = Ink::Flat([[BLUE, RED], [SKY, WHITE], [RED, RED]][h as usize % 3][i]);
        k.lathe(x, 0.34, &[(0.14, 0.0), (0.15, 0.03), (0.15, 1.08), (0.11, 1.20), (0.045, 1.26), (0.045, 1.32)], 14, ink);
        k.lathe(x, 0.34, &[(0.055, 1.32), (0.055, 1.44), (0.0, 1.45)], 8, Ink::Flat(BRASS));
        k.lathe(x, 0.34, &[(0.153, 0.80), (0.153, 0.90)], 14, Ink::Flat(WHITE));
    }
    k.slab([0.06, 0.66, 0.10], [0.94, 0.70, 0.14], Ink::Flat(BLACK), BACK);
    k.slab([0.06, 0.66, 0.50], [0.94, 0.68, 0.51], Ink::Flat(BLACK), 0);
}

// ---------- Улица ----------

fn booth(k: &mut Kit, h: u32) {
    // Таксофон под колпаком на стойке.
    let paint = Ink::Flat([RED, BLUE, YELLOW][h as usize % 3]);
    k.soft([0.42, 0.0, 0.10], [0.58, 1.86, 0.22], 0.012, Ink::Flat(GREY), DOWN);
    k.slab([0.30, 0.0, 0.0], [0.70, 0.04, 0.40], Ink::Flat(GREY), DOWN);
    k.soft([0.08, 1.02, 0.08], [0.13, 1.92, 0.62], 0.012, paint, 0);
    k.soft([0.87, 1.02, 0.08], [0.92, 1.92, 0.62], 0.012, paint, 0);
    k.soft([0.08, 1.88, 0.08], [0.92, 1.95, 0.66], 0.012, paint, 0);
    k.slab([0.13, 1.02, 0.06], [0.87, 1.88, 0.12], paint, 0);
    k.soft([0.30, 1.16, 0.22], [0.70, 1.66, 0.36], 0.012, Ink::Flat(CHROME), BACK);
    for i in 0..12 {
        let (x, y) = (0.47 + (i % 3) as f32 * 0.06, 1.26 + (i / 3) as f32 * 0.05);
        k.sheet([x, y], [x + 0.04, y + 0.035], 0.362, Ink::Flat(DARK));
    }
    k.sheet([0.47, 1.50], [0.65, 1.60], 0.362, Ink::Flat(GREEN));
    if h >> 3 & 1 == 0 {
        k.soft([0.33, 1.28, 0.36], [0.40, 1.60, 0.41], 0.012, Ink::Flat(BLACK), BACK);
    } else {
        // Трубка висит на шнуре.
        k.rod([0.34, 1.26, 0.36], [0.30, 0.74, 0.40], 0.007, 4, Ink::Flat(CHROME));
        k.soft([0.265, 0.50, 0.38], [0.335, 0.76, 0.43], 0.012, Ink::Flat(BLACK), 0);
    }
}
/// Труба на полный шаг, над стойкой короткий хомут.
fn crossbar(k: &mut Kit, post: bool) {
    k.rod([0.0, 0.10, 0.5], [1.0, 0.10, 0.5], 0.025, 8, Ink::Flat(TIN));
    if post {
        k.soft([0.44, 0.0, 0.44], [0.56, 0.15, 0.56], 0.012, Ink::Flat(DARK), 0);
    }
}
fn postbox(k: &mut Kit) {
    k.slab([0.44, 0.0, 0.40], [0.56, 0.62, 0.50], Ink::Flat(BLACK), DOWN);
    k.soft([0.24, 0.62, 0.28], [0.76, 1.22, 0.66], 0.03, Ink::Flat(BLUE), 0);
    k.soft([0.21, 1.20, 0.25], [0.79, 1.28, 0.72], 0.03, Ink::Flat(BLUE), 0);
    k.slab([0.32, 1.06, 0.66], [0.68, 1.10, 0.68], Ink::Flat(BLACK), BACK);
    k.sheet([0.30, 0.76], [0.70, 0.98], 0.662, Ink::Flat(WHITE));
    for y in [0.80, 0.86, 0.92] {
        k.sheet([0.34, y], [0.66, y + 0.015], 0.664, Ink::Flat(NAVY));
    }
}
fn dumpster(k: &mut Kit, h: u32) {
    let ink = Ink::Flat([GREEN, BLUE, OLIVE][h as usize % 3]);
    let lo = [[0.10, 0.12, 0.14], [0.90, 0.12, 0.86]];
    let hi = [[0.02, 0.94, 0.06], [0.98, 0.94, 0.94]];
    let c = |y: usize, i: usize| -> V3 { let q = if y == 0 { lo } else { hi }; [q[usize::from(i == 1 || i == 2)][0], q[0][1], q[usize::from(i > 1)][2]] };
    for i in 0..4 {
        let j = (i + 1) % 4;
        let out = [(c(1, i)[0] + c(1, j)[0]) / 2.0 - 0.5, 0.0, (c(1, i)[2] + c(1, j)[2]) / 2.0 - 0.5];
        k.flat([c(0, i), c(0, j), c(1, j), c(1, i)], out, ink);
        k.flat([c(0, i), c(0, j), c(1, j), c(1, i)], out.map(|v| -v), Ink::Flat(BLACK));
        k.rod(c(1, i), c(1, j), 0.025, 6, ink);
    }
    // Мусор до половины.
    k.flat([[0.07, 0.56, 0.11], [0.93, 0.60, 0.11], [0.93, 0.52, 0.89], [0.07, 0.62, 0.89]], [0.0, 1.0, 0.0], Ink::Flat(BROWN));
    for i in 0..4 {
        let g = hash([h as i32 & 0xFFFF, i, 2], 26);
        let (x, z) = (0.18 + (g & 7) as f32 * 0.07, 0.22 + (g >> 3 & 7) as f32 * 0.06);
        if g >> 8 & 1 == 0 {
            k.lathe(x, z, &[(0.13, 0.54), (0.15, 0.64), (0.09, 0.76), (0.02, 0.80), (0.04, 0.84)], 8, Ink::Flat(BLACK));
        } else {
            k.slab([x - 0.08, 0.54, z - 0.08], [x + 0.14, 0.74, z + 0.10], Ink::Whole(L::Carton), DOWN);
        }
    }
    for x in [0.18, 0.82] {
        for z in [0.22, 0.78] {
            k.rod([x - 0.02, 0.06, z], [x + 0.02, 0.06, z], 0.06, 8, Ink::Flat(RUBBER));
        }
    }
}
fn rocker(k: &mut Kit, h: u32) {
    // Пружинная качалка: конь или машинка.
    k.lathe(0.5, 0.5, &[(0.16, 0.0), (0.16, 0.03), (0.0, 0.03)], 12, Ink::Flat(BLACK));
    for i in 0..12 {
        let at = |i: usize| { let (s, c) = (i as f32 / 4.0 * TAU).sin_cos(); [0.5 + c * 0.07, 0.03 + i as f32 * 0.024, 0.5 + s * 0.07] };
        k.rod(at(i), at(i + 1), 0.012, 4, Ink::Flat(BLACK));
    }
    let (a, b) = [(RED, YELLOW), (BLUE, WHITE), (GREEN, YELLOW)][h as usize % 3];
    for x in [0.38, 0.59] {
        k.soft([x, 0.32, 0.16], [x + 0.03, 0.66, 0.84], 0.011, Ink::Flat(a), 0);
        k.soft([x - 0.004, 0.60, 0.66], [x + 0.034, 0.96, 0.92], 0.011, Ink::Flat(b), 0);
    }
    k.soft([0.36, 0.56, 0.26], [0.64, 0.60, 0.62], 0.012, Ink::Flat(b), 0);
    k.rod([0.26, 0.80, 0.74], [0.74, 0.80, 0.74], 0.014, 6, Ink::Flat(BLACK));
    k.rod([0.26, 0.36, 0.60], [0.74, 0.36, 0.60], 0.016, 6, Ink::Flat(BLACK));
}
fn ping_pong(k: &mut Kit) {
    // Дворовый стол: бетонная плита, железная сетка.
    k.soft([0.02, 0.70, 0.04], [1.98, 0.76, 0.96], 0.011, Ink::Flat(TEAL), 0);
    for z in [0.045, 0.495, 0.935] {
        k.flat([[0.03, 0.762, z], [1.97, 0.762, z], [1.97, 0.762, z + 0.015], [0.03, 0.762, z + 0.015]], [0.0, 1.0, 0.0], Ink::Flat(WHITE));
    }
    for x in [0.30, 1.54] {
        k.slab([x, 0.0, 0.18], [x + 0.16, 0.70, 0.82], Ink::Tex(L::Concrete), TOP | DOWN);
    }
    k.slab([0.99, 0.76, 0.02], [1.01, 0.90, 0.98], Ink::Flat(BLACK), DOWN);
}
fn planter(k: &mut Kit, h: u32) {
    k.lathe(0.5, 0.5, &[(0.26, 0.0), (0.24, 0.06), (0.34, 0.40), (0.38, 0.42), (0.38, 0.48), (0.33, 0.48)], 14, Ink::Tex(L::Concrete));
    k.disc([0.5, 0.45, 0.5], 0.34, 12, true, Ink::Tex(L::Dirt));
    fronds(k, [0.5, 0.45, 0.5], 9, (0.32, 0.05, 0.26), h, Ink::Flat(GREEN));
    fronds(k, [0.46, 0.45, 0.54], 6, (0.20, 0.05, 0.38), h >> 4, Ink::Flat(OLIVE));
    let bloom = Ink::Flat([RED, YELLOW, PINK, WHITE][h as usize & 3]);
    for i in 0..7 {
        let g = hash([h as i32 & 0xFFFF, i, 9], 27);
        let (s, c) = (i as f32 * 0.9).sin_cos();
        let (r, y) = (0.08 + (g & 7) as f32 * 0.025, 0.66 + (g >> 3 & 7) as f32 * 0.02);
        k.rod([0.5 + c * r * 0.6, 0.45, 0.5 + s * r * 0.6], [0.5 + c * r, y, 0.5 + s * r], 0.004, 3, Ink::Flat(GREEN));
        k.lathe(0.5 + c * r, 0.5 + s * r, &[(0.0, y - 0.01), (0.045, y + 0.015), (0.0, y + 0.03)], 6, bloom);
    }
}

// ---------- Издали ----------

/// Та же вещь одним-двумя брусками: видна из соседних домов и на дальних уровнях.
pub fn far(b: B, c: Cell, get: &impl Fn(Cell) -> B) -> Vec<Piece> {
    let low = add(c, [0, -1, 0]);
    let top = b.high() && get(low) == b;
    let base = if top { low } else { c };
    let turn = if b == B::Crossbar { 0 } else if wide(b) { laid(c, b, get).map_or_else(|| facing(c, get), |l| l.0) } else { facing(base, get) };
    let p = |lo: V3, hi: V3, l: L| Piece { lo, hi, faces: [l; 6] }.turn(turn);
    // Нижняя и верхняя половины высокой вещи — свои бруски.
    let tall = |x: [f32; 2], z: [f32; 2], h: f32, l: L| vec![p([x[0], 0.0, z[0]], [x[1], if top { h - 1.0 } else { 1.0 }, z[1]], l)];
    match b {
        B::Armchair => vec![p([0.10, 0.06, 0.08], [0.90, 0.45, 0.88], L::Sofa), p([0.12, 0.45, 0.05], [0.88, 0.95, 0.25], L::Sofa)],
        B::Desk => vec![p([0.0, 0.70, 0.04], [1.0, 0.76, 0.80], L::WoodD), p([0.03, 0.0, 0.08], [0.40, 0.70, 0.74], L::WoodD)],
        B::Nightstand => vec![p([0.24, 0.08, 0.03], [0.76, 0.52, 0.46], L::WoodD)],
        B::Washer => vec![p([0.14, 0.02, 0.08], [0.86, 0.86, 0.72], L::Enamel)],
        B::Piano => vec![p([0.02, 0.0, 0.04], [0.98, 1.0, 0.40], L::WoodD), p([0.02, 0.60, 0.40], [0.98, 0.74, 0.70], L::Enamel)],
        B::Plant | B::Planter => vec![p([0.33, 0.0, 0.33], [0.67, 0.34, 0.67], L::Concrete), p([0.25, 0.40, 0.25], [0.75, 0.95, 0.75], L::Hedge)],
        B::Torchere | B::Drip => vec![p([0.47, 0.0, 0.40], [0.53, 1.0, 0.46], L::Metal)],
        B::Hanger => vec![p([0.05, 0.65, 0.0], [0.80, 1.0, 0.20], L::Cloth)],
        B::Crib => vec![p([0.05, 0.36, 0.12], [0.95, 0.90, 0.88], L::Wood)],
        B::Toys => vec![p([0.10, 0.0, 0.08], [0.72, 0.36, 0.48], L::CarB)],
        B::Vanity => vec![p([0.04, 0.10, 0.03], [0.96, 0.66, 0.48], L::WoodD)],
        B::Hearth => vec![p([0.0, 0.0, 0.0], [1.0, 1.0, 0.36], L::Brick)],
        B::Kiln => tall([0.06, 0.94], [0.0, 0.80], 2.0, L::Ceiling),
        B::Bike => vec![p([0.05, 0.02, 0.22], [0.95, 0.60, 0.26], L::Metal)],
        B::Trainer => vec![p([0.36, 0.0, 0.18], [0.64, 0.48, 0.98], L::Plastic)],
        B::Aquarium => vec![p([0.04, 0.0, 0.05], [0.96, 0.70, 0.52], L::WoodD), p([0.06, 0.70, 0.08], [0.94, 1.0, 0.48], L::CarGlass)],
        B::Clock => tall([0.26, 0.74], [0.04, 0.36], 1.95, L::WoodD),
        B::Sewing => vec![p([0.04, 0.70, 0.10], [0.96, 0.76, 0.62], L::WoodD), p([0.30, 0.76, 0.28], [0.76, 1.0, 0.42], L::Plastic)],
        B::Ironing => vec![p([0.02, 0.82, 0.36], [0.98, 0.88, 0.68], L::Sheet)],
        B::Bags => vec![p([0.10, 0.0, 0.10], [0.86, 0.36, 0.62], L::WoodD)],
        B::Easel => vec![p([0.20, 0.72, 0.52], [0.80, 1.0, 0.60], L::Sheet)],
        B::Guitar => vec![p([0.34, 0.10, 0.36], [0.66, 0.62, 0.44], L::Wood)],
        B::Laundry => vec![p([0.28, 0.0, 0.20], [0.72, 0.52, 0.64], L::Wood)],
        B::Boiler if !top => vec![],
        B::Boiler => vec![p([0.28, 0.02, 0.05], [0.72, 0.80, 0.49], L::Enamel)],
        B::Till => vec![p([0.0, 0.0, 0.12], [1.0, 0.90, 0.86], L::Wood)],
        B::Freezer => vec![p([0.02, 0.0, 0.06], [0.98, 0.86, 0.92], L::Enamel)],
        B::Vending => tall([0.03, 0.97], [0.05, 0.86], 1.92, L::CarA),
        B::Cooler => vec![p([0.30, 0.0, 0.14], [0.70, 1.0, 0.52], L::Enamel)],
        B::Copier => vec![p([0.08, 0.0, 0.08], [0.92, 1.0, 0.78], L::Enamel)],
        B::Wheelchair => vec![p([0.18, 0.40, 0.18], [0.82, 0.48, 0.72], L::Plastic)],
        B::Divider => tall([0.03, 0.97], [0.46, 0.52], 1.72, L::Sheet),
        B::Gurney => vec![p([0.06, 0.58, 0.17], [0.94, 0.74, 0.75], L::Sheet)],
        B::Barrel => vec![p([0.24, 0.0, 0.24], [0.76, 0.88, 0.76], L::CarB)],
        B::Sacks => vec![p([0.05, 0.0, 0.08], [0.95, 0.40, 0.92], L::Cloth)],
        B::Lathe => vec![p([0.02, 0.0, 0.18], [0.98, 0.76, 0.68], L::Metal)],
        B::Tyres => vec![p([0.18, 0.0, 0.18], [0.82, 0.62, 0.82], L::Tire)],
        B::Cylinders => vec![p([0.15, 0.0, 0.20], [0.85, 1.0, 0.48], L::CarA)],
        B::Booth => vec![if top { p([0.08, 0.02, 0.08], [0.92, 0.95, 0.62], L::CarA) } else { p([0.42, 0.0, 0.10], [0.58, 1.0, 0.22], L::Metal) }],
        B::Crossbar => {
            let z = [[0, 0, 1], [0, 0, -1]].iter().any(|d| get(add(c, *d)) == B::Crossbar);
            vec![if z { p([0.47, 0.07, 0.0], [0.53, 0.13, 1.0], L::Metal) } else { p([0.0, 0.07, 0.47], [1.0, 0.13, 0.53], L::Metal) }]
        }
        B::Postbox => vec![p([0.24, 0.55, 0.28], [0.76, 1.0, 0.68], L::CarB)],
        B::Dumpster => vec![p([0.05, 0.08, 0.08], [0.95, 0.94, 0.92], L::CarB)],
        B::Rocker => vec![p([0.36, 0.30, 0.16], [0.64, 0.66, 0.84], L::CarA)],
        B::PingPong => vec![p([0.0, 0.68, 0.04], [1.0, 0.76, 0.96], L::Concrete)],
        B::Gondola => {
            let z = matches!(get(add(c, [0, 0, 1])), B::Gondola | B::Shelf) || matches!(get(add(c, [0, 0, -1])), B::Gondola | B::Shelf);
            vec![Piece { lo: [0.0, 0.0, 0.14], hi: [1.0, 1.0, 0.86], faces: [L::Metal; 6] }.turn(usize::from(z))]
        }
        _ => vec![],
    }
}

/// Все вещи отсюда: для проверок и снимков.
#[allow(dead_code)]
pub const ALL: [B; 46] = [
    B::Armchair, B::Desk, B::Nightstand, B::Washer, B::Piano, B::Plant, B::Torchere, B::Hanger, B::Crib, B::Toys, B::Vanity, B::Hearth, B::Kiln, B::Bike, B::Trainer, B::Aquarium, B::Clock, B::Sewing, B::Ironing, B::Bags, B::Easel, B::Guitar, B::Laundry, B::Boiler,
    B::Till, B::Freezer, B::Vending, B::Cooler, B::Copier, B::Drip, B::Wheelchair, B::Divider, B::Gurney, B::Barrel, B::Sacks, B::Lathe, B::Tyres, B::Cylinders, B::Booth, B::Postbox, B::Dumpster, B::Rocker, B::PingPong, B::Planter, B::Gondola, B::Crossbar,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Вещь стоит в своих клетках при любом повороте, видна вблизи и издали, длинную рисует только одна половина.
    #[test]
    fn things_stay_in_place() {
        for b in ALL {
            assert!(b.thing() && redone(b), "{b:?}");
            let mut most = 0;
            for (n, d) in TURNS.iter().enumerate() {
                let right = TURNS[(n + 1) % 4];
                for i in 0..60 {
                    let at = [i * 7, 9, n as i32 * 5];
                    let two = wide(b).then(|| add(at, right));
                    let get = |c: Cell| {
                        if c == at || Some(c) == two || b.high() && c == add(at, [0, 1, 0]) {
                            b
                        } else if [Some(at), two].iter().flatten().any(|a| c == [a[0] - d[0], a[1], a[2] - d[2]]) {
                            B::Brick
                        } else {
                            B::Air
                        }
                    };
                    let v = furnish(b, at, &get, None, Mark::Shut, Grade::Plain);
                    assert!(!v.is_empty(), "{b:?} пропал");
                    most = most.max(v.len());
                    let long = |a: usize| (right[a].min(0) as f32 * i32::from(two.is_some()) as f32, right[a].max(0) as f32 * i32::from(two.is_some()) as f32);
                    for p in v.iter().flat_map(|q| q.at) {
                        let fine = |a: usize, v: f32| v > long(a).0 - 0.07 && v < long(a).1 + 1.07;
                        assert!(fine(0, p[0]) && fine(2, p[2]) && p[1] > -0.01 && p[1] < 3.01, "{b:?} поворот {n}: {p:?}");
                    }
                    if let Some(t) = two {
                        assert!(furnish(b, t, &get, None, Mark::Shut, Grade::Plain).is_empty(), "{b:?} нарисован дважды");
                    }
                    if b.high() {
                        assert!(furnish(b, add(at, [0, 1, 0]), &get, None, Mark::Shut, Grade::Plain).is_empty(), "{b:?} нарисован дважды");
                    }
                    let rough: Vec<Piece> = far(b, at, &get).into_iter().chain(b.high().then(|| far(b, add(at, [0, 1, 0]), &get)).into_iter().flatten()).collect();
                    assert!(!rough.is_empty() && rough.iter().all(|p| (0..3).all(|i| p.lo[i] > -1e-4 && p.hi[i] < 1.0 + 1e-4 && p.lo[i] < p.hi[i])), "{b:?} издали");
                }
            }
            assert!(most < 500, "{b:?}: граней {most}");
        }
    }

    /// Стильная мебель остаётся в своих клетках и не дороже простой в несколько раз.
    #[test]
    fn styled_things_fit() {
        let mut dear = vec![];
        for (b, look) in [B::Armchair, B::Desk, B::Nightstand, B::Torchere, B::Vanity, B::Bed, B::Sofa, B::Table, B::Chair, B::Tv, B::Fridge, B::Cabinet, B::Wardrobe, B::Shelf, B::Stove, B::Sink, B::Toilet, B::Bath].into_iter().flat_map(|b| crate::taste::LOOKS.map(|l| (b, l))) {
            let mut most = [0; 3];
            for key in 0..24u32 {
                let room = crate::decor::lodging([Use::Living, Use::Kitchen, Use::Bath][key as usize % 3], look, key * 0x2E5 + key * 16);
                let at = [key as i32 * 7, 9, 3];
                let get = |c: Cell| if c == at || matches!(b, B::Bed | B::Bath) && c == add(at, [0, 0, 1]) || matches!(b, B::Fridge | B::Wardrobe | B::Shelf) && c == add(at, [0, 1, 0]) { b } else if c == add(at, [0, 0, -1]) { B::Brick } else { B::Air };
                for (n, g) in [Grade::Plain, Grade::Rich, Grade::ROOM].into_iter().enumerate() {
                    let v = furnish(b, at, &get, Some(&room), Mark::Shut, g);
                    most[n] = most[n].max(v.len());
                    for p in v.iter().flat_map(|q| q.at) {
                        let deep = if matches!(b, B::Bed | B::Bath) { 2.07 } else { 1.07 };
                        assert!(p[0] > -0.07 && p[0] < 1.07 && p[2] > -0.07 && p[2] < deep && p[1] > -0.01 && p[1] < 3.01, "{b:?} {look:?} {key}: {p:?}");
                    }
                }
            }
            dear.push((most[0], most[1], most[2], b, look));
        }
        dear.sort_by_key(|d| std::cmp::Reverse(d.0));
        assert!(dear[0].0 < 1200, "{:?}", dear[0]);
        assert!(dear.iter().all(|d| d.2 <= d.0));
    }
}
