//! Кухня и ванная по стилю: плиты, холодильники, ванны, умывальники, унитазы.
use super::suite::{Dress, pipe};
use super::*;
use crate::taste::Look;

/// Форма холодильника: 0 — старый пузатый, 1 — обычный белый, 2 — высокий с морозилкой внизу.
pub fn cooler(look: Look) -> u32 {
    match look {
        Look::Shabby | Look::Rural => 0,
        Look::Granny | Look::Euro => 1,
        // Округлые «под старину» бывают и в новых светлых кухнях.
        Look::Nordic | Look::Classic => 0,
        _ => 2,
    }
}
/// Цвет холодильника, если его задаёт стиль.
pub fn chill(d: &Dress) -> Option<Ink> {
    let pick = |c: [usize; 4]| Ink::Dyed(L::Gloss, c[d.home as usize & 3]);
    Some(match d.look? {
        Look::Shabby => Ink::Tex(L::Enamel),
        Look::Granny => return None,
        Look::Rural => pick([CREAM, SNOW, SAGE, CREAM]),
        Look::Euro => pick([SNOW, GREY, SNOW, SAND]),
        Look::Nordic => pick([SAGE, SNOW, OCHRE, ICE]),
        Look::Loft => pick([COAL, GREY, WINE, COAL]),
        Look::Classic => pick([IVORY, WINE, PETROL, IVORY]),
        Look::Sleek => pick([COAL, GREY, SNOW, COAL]),
    })
}

/// Плита по стилю: у новых кухонь стеклянная панель и встроенная духовка, у богатых старых — широкая с латунью.
pub fn stove(k: &mut Kit, d: &Dress, own: u32) -> bool {
    let Some(look) = d.look else { return false };
    let (steel, black) = (Ink::Flat(CHROME), Ink::Flat(BLACK));
    let n = if k.fine { 20 } else { 10 };
    let pots = |k: &mut Kit, y: f32, spots: &[(f32, f32)]| {
        for (i, (x, z)) in spots.iter().enumerate() {
            let h = hash([own as i32, i as i32, 5], 3);
            if h.is_multiple_of(4) {
                stuff(k, if h >> 4 & 1 == 0 { 9 } else { 10 }, [*x, y, *z], h >> 6);
            }
        }
    };
    match look {
        Look::Nordic | Look::Sleek | Look::Euro => {
            // Ряд не прерывается: та же тумба, в ней духовка, в столешнице стекло.
            k.slab([0.0, 0.0, 0.06], [1.0, 0.10, 0.74], black, TOP | DOWN);
            k.slab([0.0, 0.10, 0.04], [1.0, 0.86, 0.80], d.front, TOP | BACK);
            k.soft([0.0, 0.86, 0.02], [1.0, 0.90, 0.87], 0.0, d.top.across(), 0);
            let face = if look == Look::Nordic && d.home & 1 == 0 { Ink::Flat(WHITE) } else { black };
            k.slab([0.02, 0.27, 0.80], [0.98, 0.85, 0.825], face, BACK);
            k.sheet([0.10, 0.33], [0.90, 0.64], 0.8255, Ink::Flat(SCREEN));
            k.rod([0.12, 0.695, 0.865], [0.88, 0.695, 0.865], 0.011, 8, steel);
            for x in [0.14, 0.86] {
                k.rod([x, 0.695, 0.825], [x, 0.695, 0.865], 0.007, 5, steel);
            }
            k.sheet([0.36, 0.745], [0.64, 0.815], 0.8255, Ink::Flat(SCREEN));
            for x in [0.20, 0.80] {
                k.cone([x, 0.78, 0.825], [x, 0.78, 0.850], 0.030, 0.026, n, steel);
                disc_z(k, [x, 0.78, 0.850], 0.026, steel);
            }
            cases::leaf(k, d, d.front, [0.012, 0.115], [0.988, 0.255], 0.80, BACK);
            k.slab([0.12, 0.90, 0.16], [0.88, 0.908, 0.74], black, DOWN);
            let spots = [(0.31, 0.32), (0.69, 0.32), (0.31, 0.58), (0.69, 0.58)];
            for (i, (x, z)) in spots.into_iter().enumerate() {
                let r = if i % 3 == 0 { 0.105 } else { 0.080 };
                rings(k, x, z, &[(r, 0.9086), (r - 0.005, 0.9086)], n, Ink::Flat(GREY));
            }
            pots(k, 0.909, &spots);
        }
        Look::Classic | Look::Loft => {
            // Широкая эмалированная с поручнем, на ножках.
            let body = if look == Look::Classic { Ink::Dyed(L::Gloss, [IVORY, WINE, COAL, PETROL][d.home as usize & 3]) } else { Ink::Dyed(L::Gloss, COAL) };
            let trim = if look == Look::Classic { Ink::Flat(BRASS) } else { steel };
            for x in [0.10, 0.90] {
                for z in [0.12, 0.72] {
                    k.lathe(x, z, &[(0.022, 0.0), (0.028, 0.02), (0.018, 0.05), (0.026, 0.09)], 9, trim);
                }
            }
            k.soft([0.02, 0.085, 0.05], [0.98, 0.875, 0.80], 0.012, body, TOP);
            k.soft([0.0, 0.875, 0.04], [1.0, 0.905, 0.84], 0.013, Ink::Flat(TIN), 0);
            // Две духовки рядом.
            for (a, b) in [(0.05, 0.60), (0.63, 0.95)] {
                k.soft([a, 0.13, 0.80], [b, 0.66, 0.828], 0.012, body, BACK);
                let m = (b - a) * 0.18;
                k.sheet([a + m, 0.26], [b - m, 0.52], 0.8285, Ink::Flat(SCREEN));
                cases::bead(k, [a + m - 0.012, 0.248], [b - m + 0.012, 0.532], 0.828, 0.012, 0.006, trim);
            }
            k.rod([0.04, 0.70, 0.875], [0.96, 0.70, 0.875], 0.012, 8, trim);
            for x in [0.06, 0.50, 0.94] {
                k.rod([x, 0.70, 0.80], [x, 0.70, 0.875], 0.009, 6, trim);
            }
            for i in 0..6 {
                let x = 0.12 + i as f32 * 0.152;
                k.cone([x, 0.79, 0.80], [x, 0.79, 0.835], 0.030, 0.024, n, trim);
                disc_z(k, [x, 0.79, 0.835], 0.024, black);
            }
            let spots = [(0.28, 0.27), (0.72, 0.27), (0.28, 0.62), (0.72, 0.62)];
            for (x, z) in spots {
                k.lathe(x, z, &[(0.062, 0.905), (0.058, 0.918), (0.036, 0.924), (0.0, 0.924)], n, black);
                for (dx, dz) in [(0.17, 0.0), (0.0, 0.15)] {
                    k.rod([x - dx, 0.940, z - dz], [x + dx, 0.940, z + dz], 0.007, 5, black);
                }
                for (a, b) in [([-0.17, -0.15], [0.17, -0.15]), ([-0.17, 0.15], [0.17, 0.15]), ([-0.17, -0.15], [-0.17, 0.15]), ([0.17, -0.15], [0.17, 0.15])] {
                    k.rod([x + a[0], 0.936, z + a[1]], [x + b[0], 0.936, z + b[1]], 0.007, 5, black);
                }
            }
            pots(k, 0.945, &spots);
            k.soft([0.02, 0.905, 0.02], [0.98, 1.02, 0.05], 0.011, body, 0);
        }
        _ => return false,
    }
    true
}

/// Смеситель на полке: излив и вентили.
fn tap(k: &mut Kit, [x, y, z]: V3, high: f32, reach: f32, old: bool, ink: Ink) {
    let n = if k.fine { 10 } else { 6 };
    if old {
        k.lathe(x, z, &[(0.030, y), (0.022, y + 0.03), (0.018, y + 0.05)], n, ink);
        let arc: Vec<V3> = (0..=6).map(|i| { let a = i as f32 / 6.0 * std::f32::consts::PI; [x, y + 0.04 + high * a.sin().max(0.0).powf(0.7), z + reach * (1.0 - a.cos()) * 0.5] }).collect();
        pipe(k, &arc, 0.011, n, ink);
        for s in [-0.09, 0.09] {
            k.lathe(x + s, z, &[(0.018, y), (0.013, y + 0.035), (0.0, y + 0.045)], n, ink);
            for t in 0..2 {
                let (a, b) = if t == 0 { (0.026, 0.0) } else { (0.0, 0.026) };
                k.rod([x + s - a, y + 0.045, z - b], [x + s + a, y + 0.045, z + b], 0.006, 5, ink);
            }
        }
    } else {
        k.rod([x, y, z], [x, y + high, z], 0.014, n, ink);
        k.rod([x, y + high - 0.012, z], [x, y + high - 0.012, z + reach], 0.012, n, ink);
        k.rod([x, y + high - 0.012, z + reach - 0.01], [x, y + high - 0.035, z + reach - 0.01], 0.011, n, ink);
        k.disc([x, y + high, z], 0.014, n, true, ink);
        k.slab([x + 0.012, y + high * 0.55, z - 0.006], [x + 0.055, y + high * 0.55 + 0.010, z + 0.006], ink, 0);
    }
}

/// Умывальник по стилю.
pub fn basin(k: &mut Kit, d: &Dress) -> bool {
    let Some(look) = d.look else { return false };
    let n = if k.fine { 24 } else { 14 };
    let snow = Ink::Dyed(L::Gloss, SNOW);
    let brass = Ink::Flat(if look == Look::Classic { BRASS } else { CHROME });
    // Круглая чаша на столешнице y.
    let bowl = |k: &mut Kit, y: f32, z: f32, r: f32, h: f32, ink: Ink| {
        let ring = |r: f32, y: f32| -> Vec<V3> { (0..=n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); [0.5 + c * r * 1.18, y, z + s * r] }).collect() };
        let c = [0.5, y + h * 0.7, z];
        k.skin(&[ring(r * 0.45, y), ring(r * 0.80, y + h * 0.35), ring(r * 0.97, y + h * 0.8), ring(r, y + h)], Out::From(c), ink);
        k.skin(&[ring(r, y + h), ring(r * 0.95, y + h)], Out::To([0.0, 1.0, 0.0]), ink);
        k.skin(&[ring(r * 0.95, y + h), ring(r * 0.86, y + h * 0.6), ring(r * 0.45, y + h * 0.22), ring(0.02, y + h * 0.18)], Out::Into([0.5, y + h * 1.4, z]), ink);
        k.disc([0.5, y + h * 0.2, z], 0.020, 8, true, Ink::Flat(BLACK));
    };
    match look {
        Look::Classic => {
            // Колонна с каннелюрами, широкая полка.
            k.lathe(0.5, 0.27, &[(0.15, 0.0), (0.15, 0.04), (0.11, 0.07), (0.085, 0.12), (0.075, 0.50), (0.10, 0.62), (0.16, 0.68)], n, snow);
            k.soft([0.12, 0.70, 0.0], [0.88, 0.74, 0.56], 0.018, snow, BACK);
            let ring = |d: f32, y: f32| hoop([0.08, 0.0], [0.92, 0.60], 0.08, d, y);
            k.skin(&[ring(0.05, 0.735), ring(0.0, 0.77), ring(0.0, 0.81), ring(0.02, 0.825)], Out::From([0.5, 0.76, 0.3]), snow);
            k.skin(&[ring(0.02, 0.825), ring(0.10, 0.822)], Out::To([0.0, 1.0, 0.0]), snow);
            k.skin(&[ring(0.10, 0.822), ring(0.13, 0.78), ring(0.20, 0.72)], Out::Into([0.5, 0.95, 0.3]), snow);
            fill(k, &ring(0.20, 0.72), true, snow);
            k.disc([0.5, 0.722, 0.30], 0.02, 8, true, brass);
            tap(k, [0.5, 0.822, 0.06], 0.10, 0.16, true, brass);
        }
        Look::Nordic | Look::Loft | Look::Sleek | Look::Euro => {
            // Тумба или полка и чаша на ней.
            let (y, z1) = (0.72, 0.50);
            match look {
                Look::Nordic => {
                    k.soft([0.06, y - 0.03, 0.02], [0.94, y, z1], 0.011, d.wood.across(), 0);
                    k.slab([0.10, 0.18, 0.05], [0.90, 0.205, z1 - 0.04], d.wood.across(), 0);
                    for x in [0.10, 0.90] {
                        for z in [0.06, z1 - 0.05] {
                            k.cone([x, 0.0, z], [x, y - 0.02, z], 0.014, 0.020, 8, d.wood);
                        }
                    }
                    // Полотенца валиком.
                    for i in 0..3 {
                        let x = 0.28 + i as f32 * 0.12;
                        k.rod([x, 0.262, 0.10], [x, 0.262, 0.40], 0.056, 10, if i == 1 { d.second } else { Ink::Dyed(L::Weave, SNOW) });
                        disc_z(k, [x, 0.262, 0.40], 0.056, Ink::Flat(MILK));
                    }
                }
                Look::Loft => {
                    k.soft([0.03, y - 0.045, 0.0], [0.97, y, z1], 0.012, d.wood.across(), 0);
                    for x in [0.08, 0.92] {
                        pipe(k, &[[x, y - 0.045, 0.05], [x, 0.012, 0.05], [x, 0.012, z1 - 0.05], [x, y - 0.045, z1 - 0.05]], 0.012, 5, d.metal);
                    }
                    k.rod([0.5, y - 0.05, 0.24], [0.5, 0.45, 0.24], 0.02, 8, Ink::Flat(BRASS));
                    k.rod([0.5, 0.45, 0.24], [0.5, 0.47, 0.0], 0.02, 8, Ink::Flat(BRASS));
                }
                _ => {
                    let lo = if look == Look::Sleek { 0.30 } else { 0.10 };
                    if look == Look::Euro {
                        k.slab([0.08, 0.0, 0.04], [0.92, 0.10, z1 - 0.06], Ink::Flat(DARK), TOP | DOWN);
                    }
                    let body = if look == Look::Sleek { d.wood } else { d.front };
                    k.slab([0.04, lo, 0.0], [0.96, y - 0.025, z1 - 0.03], body, TOP | BACK);
                    for (a, g) in [(0.05, 0.46), (0.505, 0.54)] {
                        cases::leaf(k, d, body, [a, lo + 0.01], [a + 0.445, y - 0.035], z1 - 0.03, BACK);
                        cases::grip(k, d, [g, 0.55], z1 - 0.006, true, BACK);
                    }
                    k.soft([0.02, y - 0.025, 0.0], [0.98, y, z1 + 0.015], 0.0, d.top.across(), 0);
                }
            }
            bowl(k, y, 0.27, 0.20, 0.13, if look == Look::Loft { Ink::Tex(L::Concrete) } else { snow });
            let metal = if matches!(look, Look::Loft | Look::Nordic) { d.metal } else { brass };
            tap(k, [0.5, y, 0.045], 0.24, 0.13, false, metal);
        }
        _ => return false,
    }
    true
}

/// Унитаз по стилю.
pub fn toilet(k: &mut Kit, d: &Dress) -> bool {
    let Some(look) = d.look else { return false };
    if !matches!(look, Look::Nordic | Look::Loft | Look::Sleek | Look::Classic) {
        return false;
    }
    let ink = Ink::Dyed(L::Gloss, if look == Look::Loft && d.home & 1 == 0 { COAL } else { SNOW });
    let n = if k.fine { 20 } else { 14 };
    let oval = |r: f32, y: f32, z: f32| -> Vec<V3> {
        (0..=n).map(|i| {
            let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
            [0.5 + c * r, y, z + s * r * if s > 0.0 { 1.35 } else { 1.0 }]
        }).collect()
    };
    if look == Look::Classic {
        // На ножке, бачок высоко, медная труба и цепочка.
        k.skin(&[oval(0.15, 0.0, 0.42), oval(0.145, 0.04, 0.42), oval(0.095, 0.10, 0.42), oval(0.11, 0.18, 0.43), oval(0.185, 0.34, 0.46), oval(0.19, 0.38, 0.46), oval(0.18, 0.40, 0.46)], Out::From([0.5, 0.2, 0.44]), ink);
        k.slab([0.42, 0.18, 0.02], [0.58, 0.40, 0.30], ink, DOWN | BACK);
        let brass = Ink::Flat(BRASS);
        k.rod([0.5, 0.38, 0.06], [0.5, 1.63, 0.06], 0.020, 9, brass);
        k.soft([0.24, 1.62, 0.0], [0.76, 1.92, 0.22], 0.025, d.wood, 0);
        k.soft([0.22, 1.91, 0.0], [0.78, 1.95, 0.24], 0.014, d.wood, 0);
        k.rod([0.71, 1.66, 0.18], [0.71, 1.12, 0.18], 0.003, 4, brass);
        k.lathe(0.71, 0.18, &[(0.006, 1.12), (0.016, 1.09), (0.014, 1.04), (0.0, 1.03)], 8, ink);
    } else {
        // Подвесной: чаша не касается пола, за ней короб с клавишей.
        k.skin(&[oval(0.06, 0.13, 0.36), oval(0.13, 0.17, 0.40), oval(0.18, 0.30, 0.45), oval(0.19, 0.38, 0.46), oval(0.18, 0.40, 0.46)], Out::From([0.5, 0.3, 0.44]), ink);
        k.disc([0.5, 0.13, 0.36], 0.06, 10, false, ink);
        k.slab([0.38, 0.17, 0.16], [0.62, 0.40, 0.32], ink, BACK);
        k.slab([0.06, 0.0, 0.0], [0.94, 1.10, 0.18], d.tile, BACK | TOP);
        k.slab([0.04, 1.10, 0.0], [0.96, 1.13, 0.20], d.top.across(), BACK);
        k.soft([0.38, 0.82, 0.18], [0.62, 0.98, 0.192], 0.0, d.metal, BACK);
        k.sheet([0.498, 0.835], [0.502, 0.965], 0.1925, Ink::Flat(DARK));
        // Запасные рулоны.
        for i in 0..1 + (d.set >> 5 & 1) as i32 {
            k.lathe(0.18 + i as f32 * 0.12, 0.10, &[(0.052, 1.13), (0.052, 1.23), (0.018, 1.23), (0.018, 1.16)], 12, Ink::Flat(PAPER));
        }
    }
    k.skin(&[oval(0.18, 0.40, 0.46), oval(0.125, 0.40, 0.46)], Out::To([0.0, 1.0, 0.0]), ink);
    k.skin(&[oval(0.125, 0.40, 0.46), oval(0.10, 0.30, 0.46), oval(0.04, 0.22, 0.44)], Out::Into([0.5, 0.45, 0.46]), ink);
    k.disc([0.5, 0.25, 0.46], 0.085, 10, true, Ink::Flat(GLASS));
    let lid = if look == Look::Classic { d.wood } else { ink };
    k.skin(&[oval(0.185, 0.405, 0.46), oval(0.185, 0.42, 0.46), oval(0.17, 0.428, 0.46)], Out::From([0.5, 0.3, 0.46]), lid);
    if d.set >> 3 & 1 == 0 {
        // Крышка закрыта.
        let top = oval(0.17, 0.428, 0.46);
        fill(k, &top, true, lid);
    } else {
        k.skin(&[oval(0.17, 0.428, 0.46), oval(0.12, 0.425, 0.46)], Out::To([0.0, 1.0, 0.0]), lid);
        let up: Vec<V3> = (0..=12).map(|i| { let (s, c) = (i as f32 / 12.0 * TAU).sin_cos(); [0.5 + c * 0.17, 0.62 + s * 0.2, 0.245 - s * 0.03] }).collect();
        for e in [1.0, -1.0] {
            for i in (0..12).step_by(2) {
                k.flat([[0.5, 0.62, 0.245], up[i], up[i + 1], up[i + 2]], [0.0, 0.0, e], lid);
            }
        }
    }
    true
}

/// Ванна на две клетки по стилю.
pub fn bath(k: &mut Kit, d: &Dress, h: u32) -> bool {
    let Some(look) = d.look else { return false };
    let end = 1.96;
    let snow = Ink::Dyed(L::Gloss, SNOW);
    let mid = [0.5, 0.4, end * 0.5];
    let black = Ink::Flat(BLACK);
    match look {
        Look::Classic | Look::Rural => {
            // На львиных лапах, один край поднят, борт валиком.
            let out = if look == Look::Classic { Ink::Dyed(L::Gloss, [SNOW, EMERALD, WINE, COAL][d.home as usize & 3]) } else { snow };
            let ring = |d: f32, y: f32, slip: f32| -> Vec<V3> {
                hoop([0.08, 0.06], [0.92, end - 0.04], 0.34, d, y).into_iter().map(|p| [p[0], p[1] + slip * (1.0 - p[2] / end).max(0.0).powi(2), p[2]]).collect()
            };
            k.skin(&[ring(0.24, 0.13, 0.0), ring(0.14, 0.17, 0.0), ring(0.07, 0.32, 0.02), ring(0.02, 0.56, 0.10), ring(0.01, 0.60, 0.12)], Out::From(mid), out);
            fill(k, &ring(0.24, 0.13, 0.0), false, out);
            k.skin(&[ring(0.01, 0.60, 0.12), ring(-0.025, 0.605, 0.12), ring(-0.03, 0.622, 0.12), ring(-0.01, 0.64, 0.12), ring(0.03, 0.638, 0.12)], Out::From([0.5, 0.60, end * 0.5]), snow);
            k.skin(&[ring(0.03, 0.638, 0.12), ring(0.06, 0.55, 0.09), ring(0.12, 0.32, 0.03), ring(0.24, 0.20, 0.0)], Out::Into([0.5, 0.8, end * 0.5]), snow);
            fill(k, &ring(0.24, 0.20, 0.0), true, snow);
            let claw = Ink::Flat(if look == Look::Classic { BRASS } else { IRON });
            for (x, z) in [(0.20, 0.30), (0.80, 0.30), (0.20, end - 0.34), (0.80, end - 0.34)] {
                let o = if x < 0.5 { -1.0 } else { 1.0 };
                pipe(k, &[[x + o * 0.02, 0.22, z], [x + o * 0.055, 0.13, z], [x + o * 0.02, 0.05, z]], 0.024, 7, claw);
                k.lathe(x + o * 0.03, z, &[(0.030, 0.0), (0.040, 0.02), (0.026, 0.05), (0.0, 0.06)], 9, claw);
            }
            k.disc([0.5, 0.203, 0.42], 0.024, 8, true, claw);
            // Стойка с душем и вентилями.
            let m = Ink::Flat(if look == Look::Classic { BRASS } else { CHROME });
            for x in [0.43, 0.57] {
                k.rod([x, 0.0, 0.035], [x, 0.92, 0.035], 0.012, 8, m);
                k.lathe(x, 0.035, &[(0.022, 0.92), (0.030, 0.935), (0.022, 0.95), (0.0, 0.955)], 9, m);
            }
            k.rod([0.40, 0.86, 0.035], [0.60, 0.86, 0.035], 0.014, 8, m);
            pipe(k, &[[0.5, 0.86, 0.035], [0.5, 0.88, 0.12], [0.5, 0.84, 0.19]], 0.012, 8, m);
            pipe(k, &[[0.5, 0.86, 0.035], [0.5, 1.92, 0.035], [0.5, 1.98, 0.09], [0.5, 1.96, 0.24]], 0.009, 7, m);
            k.lathe(0.5, 0.25, &[(0.085, 1.90), (0.075, 1.925), (0.015, 1.96)], 14, m);
            k.disc([0.5, 1.90, 0.25], 0.084, 14, false, Ink::Flat(IRON));
        }
        Look::Nordic | Look::Loft | Look::Sleek => {
            let (r, slim) = match look {
                Look::Nordic => (0.40, true),
                Look::Loft => (0.30, true),
                _ => (0.05, false),
            };
            if slim {
                // Отдельно стоящая чаша.
                let out = if look == Look::Loft { Ink::Dyed(L::Gloss, COAL) } else { snow };
                let ring = |d: f32, y: f32| hoop([0.05, 0.05], [0.95, end - 0.03], r, d, y);
                k.skin(&[ring(0.13, 0.0), ring(0.12, 0.03), ring(0.06, 0.30), ring(0.0, 0.585), ring(0.004, 0.60)], Out::From(mid), out);
                k.skin(&[ring(0.004, 0.60), ring(0.022, 0.60)], Out::To([0.0, 1.0, 0.0]), snow);
                k.skin(&[ring(0.022, 0.60), ring(0.07, 0.36), ring(0.12, 0.20), ring(0.19, 0.155)], Out::Into([0.5, 0.8, end * 0.5]), snow);
                fill(k, &ring(0.19, 0.155), true, snow);
                k.disc([0.5, 0.158, 0.45], 0.024, 8, true, Ink::Flat(CHROME));
            } else {
                // В каменном подиуме.
                k.slab([0.0, 0.0, 0.0], [1.0, 0.54, end], d.tile, TOP | DOWN);
                let edge = |d: f32, y: f32| hoop([0.0, 0.0], [1.0, end], 0.02, d, y);
                let ring = |d: f32, y: f32| hoop([0.0, 0.0], [1.0, end], 0.06, d, y);
                k.skin(&[edge(0.0, 0.54), edge(0.0, 0.565)], Out::From(mid), d.top);
                k.skin(&[edge(0.0, 0.565), ring(0.10, 0.565)], Out::To([0.0, 1.0, 0.0]), d.top);
                k.skin(&[ring(0.10, 0.565), ring(0.108, 0.40), ring(0.13, 0.16)], Out::Into([0.5, 0.8, end * 0.5]), snow);
                fill(k, &ring(0.13, 0.16), true, snow);
                k.disc([0.5, 0.163, 0.40], 0.026, 8, true, Ink::Flat(CHROME));
            }
            // Штанга с тропическим душем.
            let m = if look == Look::Sleek { Ink::Flat(CHROME) } else { d.metal };
            k.rod([0.5, 0.80, 0.035], [0.5, 2.02, 0.035], 0.012, 8, m);
            k.rod([0.5, 2.02, 0.035], [0.5, 2.02, 0.34], 0.012, 8, m);
            k.lathe(0.5, 0.34, &[(0.13, 1.985), (0.13, 1.998), (0.015, 2.008)], 18, m);
            k.disc([0.5, 1.985, 0.34], 0.13, 18, false, Ink::Flat(IRON));
            k.soft([0.36, 0.86, 0.0], [0.64, 0.90, 0.07], 0.012, m, BACK);
            k.rod([0.5, 0.86, 0.05], [0.5, 0.85, 0.20], 0.012, 8, m);
            if look == Look::Sleek {
                // Стеклянная створка сбоку: по краю видна кромка.
                k.slab([0.004, 0.565, 0.03], [0.012, 1.95, 0.05], m, DOWN);
                k.slab([0.004, 0.565, 0.80], [0.010, 1.95, 0.808], Ink::Flat(GLASS), DOWN);
                k.slab([0.004, 1.942, 0.05], [0.010, 1.95, 0.80], Ink::Flat(GLASS), DOWN);
            }
        }
        Look::Euro => {
            // Акриловая с панелью и волной по борту.
            k.slab([0.05, 0.0, 0.03], [0.95, 0.55, end - 0.03], snow, TOP | DOWN);
            for z in [0.14, 0.78, 1.42] {
                for (x, turn) in [(0.95, 1.0f32), (0.05, -1.0)] {
                    let a = [[x, 0.08, z], [x, 0.08, z + 0.42], [x, 0.44, z + 0.42], [x, 0.44, z]];
                    let e = x + turn * 0.008;
                    k.flat([[e, 0.09, z + 0.01], [e, 0.09, z + 0.41], [e, 0.43, z + 0.41], [e, 0.43, z + 0.01]], [turn, 0.0, 0.0], snow);
                    for i in 0..4 {
                        let j = (i + 1) % 4;
                        k.rod(a[i], a[j], 0.006, 5, snow);
                    }
                }
            }
            let ring = |d: f32, y: f32| hoop([0.03, 0.01], [0.97, end], 0.20, d, y);
            let edge = |d: f32, y: f32| hoop([0.03, 0.01], [0.97, end], 0.05, d, y);
            k.skin(&[edge(0.02, 0.545), edge(0.0, 0.565), edge(0.0, 0.59), edge(0.02, 0.605)], Out::From(mid), snow);
            k.skin(&[edge(0.02, 0.605), ring(0.10, 0.60)], Out::To([0.0, 1.0, 0.0]), snow);
            k.skin(&[ring(0.10, 0.60), ring(0.12, 0.50), ring(0.14, 0.32), ring(0.21, 0.18)], Out::Into([0.5, 0.7, end * 0.5]), snow);
            fill(k, &ring(0.21, 0.18), true, snow);
            for z in [0.7, 1.0, 1.3] {
                k.disc([0.5, 0.183, z], 0.020, 8, true, Ink::Flat(CHROME));
            }
            let m = Ink::Flat(CHROME);
            k.rod([0.40, 0.76, 0.05], [0.60, 0.76, 0.05], 0.018, 8, m);
            pipe(k, &[[0.5, 0.76, 0.05], [0.5, 0.75, 0.20], [0.5, 0.72, 0.215]], 0.012, 8, m);
            k.rod([0.62, 0.95, 0.03], [0.62, 1.80, 0.03], 0.010, 7, m);
            k.cone([0.62, 1.70, 0.05], [0.62, 1.66, 0.16], 0.014, 0.05, 12, Ink::Flat(WHITE));
            pipe(k, &[[0.62, 1.68, 0.06], [0.70, 1.30, 0.05], [0.66, 0.95, 0.06], [0.58, 0.78, 0.06]], 0.006, 5, m);
        }
        _ => return false,
    }
    // Коврик, мочалка и флаконы на борту.
    if look != Look::Loft && h >> 4 & 1 == 0 {
        let y = match look { Look::Sleek => 0.565, Look::Euro => 0.60, _ => return true };
        for (i, z) in [end - 0.12, end - 0.20].into_iter().enumerate() {
            bottle(k, [0.16 + i as f32 * 0.07, y, z], if i == 0 { black } else { Ink::Flat(AMBER) }, 0.16);
        }
    }
    true
}

/// Люстра по стилю, x и z — середина комнаты. Потолок на высоте 3.
pub fn chandelier(k: &mut Kit, d: &Dress, x: f32, z: f32, big: bool, wet: bool) -> bool {
    let Some(look) = d.look else { return false };
    let n = if k.fine { 24 } else { 14 };
    let milk = Ink::Flat(MILK);
    let m = d.metal;
    // Чаша вниз с изнанкой.
    let dome = |k: &mut Kit, x: f32, z: f32, line: &[(f32, f32)], ink: Ink, inner: Ink| {
        k.lathe(x, z, line, n, ink);
        let rows: Vec<Vec<V3>> = line.iter().map(|&(r, y)| (0..=n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); let r = (r - 0.006).max(0.0); [x + c * r, y, z + s * r] }).collect()).collect();
        k.skin(&rows, Out::Into([x, line[0].1, z]), inner);
    };
    if wet {
        // В ванной и коридоре плафон у потолка, но свой.
        match look {
            Look::Shabby | Look::Granny | Look::Rural => return false,
            Look::Classic => {
                k.lathe(x, z, &[(0.10, 2.94), (0.12, 2.97), (0.12, 3.0)], n, Ink::Flat(BRASS));
                k.lathe(x, z, &[(0.0, 2.80), (0.10, 2.82), (0.15, 2.88), (0.145, 2.94)], n, milk);
                k.lathe(x, z, &[(0.0, 2.775), (0.012, 2.785), (0.008, 2.80)], 8, Ink::Flat(BRASS));
            }
            _ => {
                k.lathe(x, z, &[(0.20, 2.94), (0.205, 2.95), (0.205, 3.0)], n, m);
                k.disc([x, 2.94, z], 0.20, n, false, milk);
            }
        }
        return true;
    }
    match look {
        Look::Shabby => return false,
        Look::Classic => {
            // Хрустальная: ярусы рожков, нитки подвесок.
            let brass = Ink::Flat(BRASS);
            let glass = Ink::Flat(MILK);
            k.lathe(x, z, &[(0.0, 2.93), (0.05, 2.95), (0.085, 2.985), (0.085, 3.0)], 12, brass);
            k.rod([x, 2.62, z], [x, 2.95, z], 0.008, 6, brass);
            k.lathe(x, z, &[(0.0, 2.28), (0.018, 2.30), (0.045, 2.35), (0.030, 2.40), (0.016, 2.46), (0.035, 2.52), (0.045, 2.57), (0.018, 2.62)], 12, brass);
            let arms = if big { 8 } else { 6 };
            let reach = if big { 0.36 } else { 0.28 };
            for i in 0..arms {
                let (s, c) = ((i as f32 / arms as f32) * TAU).sin_cos();
                let at = |r: f32, y: f32| [x + c * r, y, z + s * r];
                pipe(k, &[at(0.03, 2.36), at(reach * 0.45, 2.30), at(reach * 0.85, 2.33), at(reach, 2.41)], 0.007, 6, brass);
                let p = at(reach, 0.0);
                k.lathe(p[0], p[2], &[(0.0, 2.405), (0.030, 2.415), (0.034, 2.428), (0.009, 2.430), (0.009, 2.51)], 9, brass);
                k.lathe(p[0], p[2], &[(0.009, 2.51), (0.015, 2.535), (0.0, 2.58)], 7, glass);
                // Подвески: с рожка и гирляндой от верха.
                k.lathe(p[0], p[2], &[(0.0, 2.345), (0.011, 2.37), (0.0, 2.40)], 5, Ink::Flat(GLASS));
                let g = [at(0.04, 2.60), at(reach * 0.45, 2.45), at(reach * 0.9, 2.42)];
                for q in g.windows(2) {
                    for j in 0..4 {
                        let t = (j as f32 + 0.5) / 4.0;
                        let c: V3 = std::array::from_fn(|a| q[0][a] + (q[1][a] - q[0][a]) * t);
                        k.lathe(c[0], c[2], &[(0.0, c[1] - 0.012), (0.009, c[1]), (0.0, c[1] + 0.012)], 4, Ink::Flat(GLASS));
                    }
                }
            }
            k.lathe(x, z, &[(0.0, 2.21), (0.020, 2.245), (0.0, 2.285)], 8, Ink::Flat(GLASS));
        }
        Look::Loft => {
            // Три эмалевых колпака на шнурах или лампы на раме.
            let spots: &[(f32, f32)] = if big { &[(-0.42, 0.0), (0.0, 0.0), (0.42, 0.0)] } else { &[(0.0, 0.0)] };
            if big {
                k.slab([x - 0.5, 2.97, z - 0.03], [x + 0.5, 3.0, z + 0.03], m, TOP);
            }
            for (i, (dx, dz)) in spots.iter().enumerate() {
                let (x, z) = (x + dx, z + dz);
                let y = 2.34 + if big { (i as f32 - 1.0) * 0.06 } else { 0.0 };
                k.rod([x, y + 0.20, z], [x, 3.0, z], 0.005, 4, Ink::Flat(BLACK));
                dome(k, x, z, &[(0.19, y), (0.17, y + 0.05), (0.09, y + 0.12), (0.035, y + 0.15), (0.030, y + 0.20), (0.0, y + 0.21)], m, milk);
                k.lathe(x, z, &[(0.0, y + 0.01), (0.035, y + 0.035), (0.034, y + 0.07), (0.015, y + 0.12)], 8, Ink::Flat(AMBER));
            }
        }
        Look::Nordic => {
            if d.home & 1 == 0 {
                // Бумажный шар с рёбрами.
                k.rod([x, 2.80, z], [x, 3.0, z], 0.004, 4, Ink::Flat(WHITE));
                let r = if big { 0.29 } else { 0.21 };
                let ball: Vec<(f32, f32)> = (0..=12).map(|i| { let (s, c) = (i as f32 / 12.0 * TAU * 0.5).sin_cos(); (s * r + if i % 2 == 0 && i % 12 != 0 { 0.006 } else { 0.0 }, 2.80 - r * 0.92 - c * r * 0.92) }).collect();
                k.lathe(x, z, &ball, n, Ink::Flat(PAPER));
            } else {
                // Деревянный купол.
                k.rod([x, 2.62, z], [x, 3.0, z], 0.004, 4, Ink::Flat(BLACK));
                dome(k, x, z, &[(0.25, 2.34), (0.24, 2.42), (0.17, 2.54), (0.05, 2.60), (0.0, 2.62)], d.pale, milk);
                k.lathe(x, z, &[(0.052, 2.60), (0.045, 2.64), (0.0, 2.645)], 10, d.wood);
                k.lathe(x, z, &[(0.0, 2.38), (0.040, 2.41), (0.030, 2.46)], 8, milk);
            }
        }
        Look::Sleek => {
            // Кольца разного размера на тросах.
            for (r, y) in if big { vec![(0.42, 2.42), (0.27, 2.58)] } else { vec![(0.28, 2.50)] } {
                let ring = |r: f32, y: f32| -> Vec<V3> { (0..=32).map(|i| { let (s, c) = (i as f32 / 32.0 * TAU).sin_cos(); [x + c * r, y, z + s * r] }).collect() };
                k.skin(&[ring(r, y), ring(r, y + 0.035)], Out::From([x, y, z]), m);
                k.skin(&[ring(r - 0.03, y), ring(r - 0.03, y + 0.035)], Out::Into([x, y, z]), m);
                k.skin(&[ring(r - 0.03, y + 0.035), ring(r, y + 0.035)], Out::To([0.0, 1.0, 0.0]), m);
                k.skin(&[ring(r - 0.03, y), ring(r, y)], Out::To([0.0, -1.0, 0.0]), milk);
                for i in 0..3 {
                    let (s, c) = (i as f32 / 3.0 * TAU).sin_cos();
                    k.rod([x + c * (r - 0.015), y + 0.035, z + s * (r - 0.015)], [x, 3.0, z], 0.002, 3, m);
                }
            }
            k.lathe(x, z, &[(0.07, 2.97), (0.07, 3.0)], 14, m);
            k.disc([x, 2.97, z], 0.07, 14, false, m);
        }
        Look::Euro => {
            // Тюльпаны матового стекла на гнутых трубках.
            k.lathe(x, z, &[(0.0, 2.92), (0.10, 2.94), (0.12, 2.98), (0.12, 3.0)], n, m);
            k.rod([x, 2.58, z], [x, 2.94, z], 0.014, 8, m);
            k.lathe(x, z, &[(0.0, 2.52), (0.045, 2.55), (0.03, 2.60)], 12, d.wood);
            let arms = if big { 5 } else { 3 };
            for i in 0..arms {
                let (s, c) = ((i as f32 / arms as f32 + 0.07) * TAU).sin_cos();
                let at = |r: f32, y: f32| [x + c * r, y, z + s * r];
                pipe(k, &[at(0.02, 2.56), at(0.12, 2.63), at(0.24, 2.62), at(0.30, 2.54)], 0.009, 7, m);
                let p = at(0.30, 0.0);
                dome(k, p[0], p[2], &[(0.088, 2.36), (0.072, 2.42), (0.052, 2.48), (0.024, 2.53), (0.0, 2.54)], milk, milk);
            }
        }
        Look::Rural => {
            // Тележное колесо или плетёный купол.
            if d.home & 1 == 0 && big {
                for (r, t) in [(0.38, 0.022)] {
                    let ring: Vec<V3> = (0..=20).map(|i| { let (s, c) = (i as f32 / 20.0 * TAU).sin_cos(); [x + c * r, 2.46, z + s * r] }).collect();
                    pipe(k, &ring, t, 6, d.wood);
                }
                for i in 0..4 {
                    let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
                    k.rod([x - c * 0.38, 2.46, z - s * 0.38], [x + c * 0.38, 2.46, z + s * 0.38], 0.014, 6, d.wood);
                }
                k.lathe(x, z, &[(0.0, 2.41), (0.05, 2.43), (0.05, 2.49), (0.0, 2.51)], 10, d.wood);
                for i in 0..4 {
                    let (s, c) = ((i as f32 / 4.0 + 0.125) * TAU).sin_cos();
                    let (a, b) = (x + c * 0.38, z + s * 0.38);
                    k.rod([a, 2.48, b], [x, 2.96, z], 0.005, 4, Ink::Flat(BLACK));
                    k.lathe(a, b, &[(0.030, 2.48), (0.034, 2.50), (0.010, 2.505), (0.010, 2.56)], 8, Ink::Flat(BLACK));
                    k.lathe(a, b, &[(0.010, 2.56), (0.030, 2.60), (0.0, 2.66)], 8, milk);
                }
            } else {
                k.rod([x, 2.62, z], [x, 3.0, z], 0.006, 4, Ink::Flat(HONEY));
                dome(k, x, z, &[(0.27, 2.34), (0.26, 2.36), (0.21, 2.46), (0.12, 2.57), (0.04, 2.62), (0.0, 2.625)], Ink::Dyed(L::Weave, AMBERWOOD), Ink::Dyed(L::Weave, OCHRE));
                k.lathe(x, z, &[(0.0, 2.38), (0.034, 2.41), (0.020, 2.47)], 8, milk);
            }
        }
        Look::Granny => {
            // Шёлковый абажур с бахромой или рожки.
            if d.home & 1 == 0 {
                k.rod([x, 2.64, z], [x, 3.0, z], 0.007, 4, Ink::Flat(BROWN));
                let c = d.second;
                dome(k, x, z, &[(0.30, 2.34), (0.27, 2.44), (0.15, 2.58), (0.07, 2.63), (0.0, 2.64)], c, Ink::Flat(CREAM));
                // Рёбра каркаса и бахрома.
                for i in 0..8 {
                    let (s, q) = (i as f32 / 8.0 * TAU).sin_cos();
                    let at = |r: f32, y: f32| [x + q * r, y, z + s * r];
                    pipe(k, &[at(0.302, 2.34), at(0.272, 2.442), at(0.152, 2.582), at(0.07, 2.634)], 0.004, 4, Ink::Flat(BRASS));
                }
                for i in 0..40 {
                    let (s, q) = (i as f32 / 40.0 * TAU).sin_cos();
                    k.rod([x + q * 0.298, 2.275, z + s * 0.298], [x + q * 0.300, 2.345, z + s * 0.300], 0.0045, 3, Ink::Flat(CREAM));
                }
                k.lathe(x, z, &[(0.0, 2.38), (0.034, 2.41), (0.020, 2.47)], 8, milk);
            } else {
                return false;
            }
        }
    }
    true
}
