//! Корпусная мебель по стилю: шкафы, комоды, стеллажи, кухни, тумбы, столы. Дверцы, ручки и ножки у всей квартиры одной работы.
use super::suite::{Dress, pipe, turned};
use super::*;
use crate::taste::Look;

/// Толщина дверцы.
const LEAF: f32 = 0.024;

/// Рамка из гнутого багета: внешний край lo и hi, ширина w, выступ h над плоскостью z.
pub fn bead(k: &mut Kit, lo: [f32; 2], hi: [f32; 2], z: f32, w: f32, h: f32, ink: Ink) {
    let ring = |d: f32, z: f32| [[lo[0] + d, lo[1] + d, z], [hi[0] - d, lo[1] + d, z], [hi[0] - d, hi[1] - d, z], [lo[0] + d, hi[1] - d, z]];
    let rows = [ring(0.0, z), ring(w * 0.30, z + h), ring(w * 0.65, z + h * 0.85), ring(w, z)];
    for r in rows.windows(2) {
        for i in 0..4 {
            let j = (i + 1) % 4;
            k.flat([r[0][i], r[0][j], r[1][j], r[1][i]], [0.0, 0.0, 1.0], if i % 2 == 0 { ink.across() } else { ink });
        }
    }
}
/// Круглая ручка лицом к z.
fn knob(k: &mut Kit, [x, y, z]: V3, r: f32, ink: Ink) {
    let n = if k.fine { 12 } else { 7 };
    k.cone([x, y, z], [x, y, z + r * 0.8], r * 0.55, r * 0.42, n, ink);
    k.cone([x, y, z + r * 0.8], [x, y, z + r * 1.25], r * 0.42, r, n, ink);
    k.cone([x, y, z + r * 1.25], [x, y, z + r * 1.75], r, r * 0.6, n, ink);
    disc_z(k, [x, y, z + r * 1.75], r * 0.6, ink);
}
/// Зеркало в плоскости z.
fn mirror(k: &mut Kit, lo: [f32; 2], hi: [f32; 2], z: f32) {
    k.sheet(lo, hi, z, Ink::Art(15));
}

/// Дверца или стенка ящика: стоит на плоскости z лицом вперёд.
pub fn leaf(k: &mut Kit, d: &Dress, ink: Ink, lo: [f32; 2], hi: [f32; 2], z: f32, back: u8) {
    let (w, h, f) = (hi[0] - lo[0], hi[1] - lo[1], z + LEAF);
    let base = |k: &mut Kit, c: f32, ink: Ink| k.soft([lo[0], lo[1], z], [hi[0], hi[1], f], c, ink, back);
    // Ящики шире, чем выше: у них волокно поперёк.
    let ink = if w > h * 1.3 { ink.across() } else { ink };
    let m = (w.min(h) * 0.16).clamp(0.018, 0.055);
    let inside = |m: f32| ([lo[0] + m, lo[1] + m], [hi[0] - m, hi[1] - m]);
    match d.look {
        Some(Look::Granny) => {
            // Лакированная, с выпуклой филёнкой.
            base(k, 0.011, ink);
            let (a, b) = inside(m);
            let s = 0.022f32.min(h * 0.12);
            let ring = |d: f32, z: f32| [[a[0] + d, a[1] + d, z], [b[0] - d, a[1] + d, z], [b[0] - d, b[1] - d, z], [a[0] + d, b[1] - d, z]];
            let (r, q) = (ring(0.0, f + 0.001), ring(s, f + 0.012));
            for i in 0..4 {
                let j = (i + 1) % 4;
                k.flat([r[i], r[j], q[j], q[i]], [0.0, 0.0, 1.0], ink);
            }
            k.sheet([a[0] + s, a[1] + s], [b[0] - s, b[1] - s], f + 0.012, ink);
        }
        Some(Look::Rural) => {
            // Сбита из досок, поперёк две планки.
            base(k, 0.0, ink);
            if h > 0.3 {
                let n = (w / 0.11).round().max(2.0) as i32;
                for i in 1..n {
                    let x = lo[0] + w * i as f32 / n as f32;
                    k.sheet([x - 0.0025, lo[1] + 0.005], [x + 0.0025, hi[1] - 0.005], f + 0.0008, Ink::Flat(DARK));
                }
                for y in [lo[1] + h * 0.10, hi[1] - h * 0.10 - 0.05] {
                    k.soft([lo[0] + 0.012, y, f], [hi[0] - 0.012, y + 0.05, f + 0.014], 0.0, ink.across(), BACK);
                }
            } else {
                let (a, b) = inside(0.016);
                bead(k, a, b, f, 0.014, 0.006, ink);
            }
        }
        Some(Look::Euro) => {
            // Глянцевая с латунной вставкой.
            base(k, 0.011, ink);
            let (a, b) = inside(m);
            bead(k, a, b, f, 0.010, 0.004, d.metal);
        }
        Some(Look::Loft) => {
            // Доска в стальном уголке.
            base(k, 0.0, ink);
            let (t, e) = (0.020, f + 0.006);
            for (a, b) in [([lo[0], lo[1]], [hi[0], lo[1] + t]), ([lo[0], hi[1] - t], [hi[0], hi[1]]), ([lo[0], lo[1] + t], [lo[0] + t, hi[1] - t]), ([hi[0] - t, lo[1] + t], [hi[0], hi[1] - t])] {
                k.slab([a[0], a[1], f], [b[0], b[1], e], d.metal, BACK);
            }
        }
        Some(Look::Classic) => {
            // Рама с калёвкой и тонкой золотой нитью, высокая дверца поделена.
            base(k, 0.0, ink);
            let (a, b) = inside(m);
            let cut = if h > 0.9 { vec![(a[1], a[1] + (b[1] - a[1]) * 0.36), (a[1] + (b[1] - a[1]) * 0.36 + 0.03, b[1])] } else { vec![(a[1], b[1])] };
            for (y0, y1) in cut {
                bead(k, [a[0], y0], [b[0], y1], f, 0.026f32.min(h * 0.14), 0.012, ink);
                if h > 0.18 && w > 0.2 {
                    bead(k, [a[0] + 0.040, y0 + 0.040], [b[0] - 0.040, y1 - 0.040], f, 0.007, 0.004, Ink::Flat(BRASS));
                }
            }
        }
        Some(Look::Nordic) => base(k, 0.012, ink),
        // Ободранный шпон снизу показывает опилки.
        Some(Look::Shabby) => {
            base(k, 0.0, ink);
            if w > 0.25 {
                let x = lo[0] + w * (0.2 + (d.set >> 4 & 3) as f32 * 0.15);
                k.flat([[x, lo[1], f + 0.001], [x + w * 0.22, lo[1], f + 0.001], [x + w * 0.15, lo[1] + h.min(0.5) * 0.16, f + 0.001], [x + w * 0.04, lo[1] + h.min(0.5) * 0.10, f + 0.001]], [0.0, 0.0, 1.0], Ink::Flat(CARD));
            }
        }
        _ => base(k, 0.0, ink),
    }
}

/// Ручка на лице дверцы z. up — вдоль дверцы, иначе поперёк ящика.
pub fn grip(k: &mut Kit, d: &Dress, [x, y]: [f32; 2], z: f32, up: bool, back: u8) {
    let m = d.metal;
    let span = |a: f32, b: f32| if up { [x, y + a, b] } else { [x + a, y, b] };
    match d.look {
        Some(Look::Granny) => knob(k, [x, y, z + 0.010], 0.016, m),
        Some(Look::Rural) => knob(k, [x, y, z], 0.018, if d.home & 1 == 0 { m } else { Ink::Tex(L::Wood) }),
        Some(Look::Euro) => pipe(k, &[span(-0.05, z), span(-0.042, z + 0.022), span(0.0, z + 0.032), span(0.042, z + 0.022), span(0.05, z)], 0.006, 6, m),
        // Кожаная петля или точка.
        Some(Look::Nordic) if d.home & 1 == 0 => {
            k.soft([x - 0.011, y - 0.028, z], [x + 0.011, y + 0.028, z + 0.014], 0.0, Ink::Dyed(L::Hide, COGNAC), back);
        }
        Some(Look::Nordic) => knob(k, [x, y, z], 0.013, m),
        Some(Look::Loft) => {
            for a in [-0.055, 0.055] {
                k.rod(span(a, z), span(a, z + 0.030), 0.006, 6, m);
            }
            k.rod(span(-0.068, z + 0.030), span(0.068, z + 0.030), 0.008, 7, m);
        }
        Some(Look::Classic) => {
            // Накладка и висячая скоба.
            let brass = Ink::Flat(BRASS);
            knob(k, [x, y + 0.012, z], 0.010, brass);
            pipe(k, &[[x - 0.024, y + 0.012, z + 0.010], [x - 0.020, y - 0.014, z + 0.014], [x, y - 0.024, z + 0.015], [x + 0.020, y - 0.014, z + 0.014], [x + 0.024, y + 0.012, z + 0.010]], 0.0045, 5, brass);
        }
        Some(Look::Sleek) => {
            let l = if up { 0.16 } else { 0.14 };
            let (a, b) = (span(-l, 0.0), span(l, 0.0));
            k.slab([a[0] - 0.005, a[1] - 0.005, z], [b[0] + 0.005, b[1] + 0.005, z + 0.016], m, back);
        }
        _ => k.slab([x - if up { 0.006 } else { 0.05 }, y - if up { 0.05 } else { 0.006 }, z], [x + if up { 0.006 } else { 0.05 }, y + if up { 0.05 } else { 0.006 }, z + 0.018], Ink::Flat(CHROME), back),
    }
}

/// Ножки корпуса высотой y по углам x и z. Отдаёт высоту низа корпуса.
fn feet(k: &mut Kit, d: &Dress, x: [f32; 2], z: [f32; 2], ink: Ink) -> f32 {
    let spots = [(x[0], z[0]), (x[1], z[0]), (x[0], z[1]), (x[1], z[1])];
    let out = |v: f32, r: [f32; 2]| if v == r[0] { -1.0 } else { 1.0 };
    match d.look {
        Some(Look::Nordic) => {
            for (a, b) in spots {
                k.cone([a + out(a, x) * 0.018, 0.0, b + out(b, z) * 0.012], [a - out(a, x) * 0.03, 0.17, b - out(b, z) * 0.02], 0.012, 0.022, 8, if d.wood == ink { d.wood } else { d.pale });
            }
            0.165
        }
        Some(Look::Loft) => {
            for (a, _) in &spots[..2] {
                pipe(k, &[[*a, 0.13, z[0]], [*a, 0.010, z[0]], [*a, 0.010, z[1]], [*a, 0.13, z[1]]], 0.012, 4, d.metal);
            }
            0.125
        }
        Some(Look::Classic) => {
            for (a, b) in spots {
                turned(k, a, b, 0.105, 0.042, ink);
            }
            0.10
        }
        Some(Look::Granny) => {
            for (a, b) in spots {
                k.cone([a, 0.0, b], [a, 0.115, b], 0.014, 0.030, 7, ink);
            }
            0.11
        }
        Some(Look::Rural) => {
            for (a, b) in spots {
                k.lathe(a, b, &[(0.022, 0.0), (0.040, 0.025), (0.038, 0.055), (0.022, 0.085)], 9, ink);
            }
            0.08
        }
        _ => {
            k.slab([x[0] - 0.01, 0.0, z[0] - 0.02], [x[1] + 0.01, 0.07, z[1] - 0.03], Ink::Flat(DARK), TOP | DOWN);
            0.07
        }
    }
}
/// Карниз над корпусом: ступени наружу, у богатого ещё и гребень.
fn cornice(k: &mut Kit, d: &Dress, y: f32, z: f32, ink: Ink, tall: bool) {
    match d.look {
        Some(Look::Granny) => {
            k.soft([0.015, y - 0.045, 0.02], [0.985, y - 0.01, z + 0.025], 0.011, ink.across(), TOP);
            k.soft([-0.005, y - 0.012, 0.0], [1.005, y + 0.035, z + 0.055], 0.018, ink.across(), 0);
        }
        Some(Look::Rural) => k.soft([-0.01, y - 0.005, 0.0], [1.01, y + 0.035, z + 0.06], 0.014, d.pale.across(), 0),
        Some(Look::Classic) => {
            for (i, e) in [0.0, 0.018, 0.040].into_iter().enumerate() {
                let y = y - 0.03 + i as f32 * 0.027;
                k.soft([0.018 - e, y, 0.02 - e * 0.4], [0.982 + e, y + 0.03, z + 0.015 + e], 0.011, ink.across(), 0);
            }
            if tall {
                // Гребень с шаром.
                let y = y + 0.05;
                let n = 10;
                let arc: Vec<V3> = (0..=n).map(|i| { let t = i as f32 / n as f32; [0.12 + 0.76 * t, y + 0.10 * (t * std::f32::consts::PI).sin().max(0.0).powf(1.4), z - 0.02] }).collect();
                let low: Vec<V3> = arc.iter().map(|p| [p[0], y, p[2]]).collect();
                k.skin(&[low.clone(), arc.clone()], Out::To([0.0, 0.0, 1.0]), ink.across());
                let shift = |v: &[V3]| -> Vec<V3> { v.iter().map(|p| [p[0], p[1], p[2] - 0.03]).collect() };
                k.skin(&[arc.clone(), shift(&arc)], Out::To([0.0, 1.0, 0.0]), ink.across());
                k.skin(&[shift(&low), shift(&arc)], Out::To([0.0, 0.0, -1.0]), ink.across());
                k.lathe(0.5, z - 0.035, &[(0.014, y + 0.10), (0.022, y + 0.118), (0.010, y + 0.135), (0.0, y + 0.15)], 8, Ink::Flat(BRASS));
            }
        }
        Some(Look::Loft) => {
            for (a, b) in [([0.02, 0.03], [0.98, 0.055]), ([0.02, z - 0.025], [0.98, z])] {
                k.slab([a[0], y, a[1]], [b[0], y + 0.022, b[1]], d.metal, DOWN);
            }
        }
        Some(Look::Nordic) => k.soft([0.02, y - 0.01, 0.03], [0.98, y + 0.018, z + 0.012], 0.011, ink.across(), 0),
        _ => k.soft([0.02, y - 0.01, 0.03], [0.98, y + 0.012, z + 0.01], 0.0, ink.across(), 0),
    }
}

/// Платяной шкаф на одну клетку.
pub(super) fn wardrobe(k: &mut Kit, d: &Dress, hi: f32, h: u32, o: Doors) -> bool {
    let Some(look) = d.look else { return false };
    let tall = hi > 1.5;
    let top = match (tall, look) {
        (false, _) => 0.95,
        (_, Look::Sleek) => 2.16,
        (_, Look::Classic) => 1.98,
        (_, Look::Rural | Look::Loft) => 1.84,
        _ => 1.92,
    };
    let ink = if d.home >> 3 & 3 == 0 && look != Look::Rural { d.pale } else { d.wood };
    let zf = 0.78;
    let base = feet(k, d, [0.09, 0.91], [0.10, 0.72], ink);
    k.soft([0.03, base, 0.04], [0.97, top, zf], 0.011, ink, o.front());
    if look == Look::Classic {
        // Полуколонны по углам.
        for x in [0.045, 0.955] {
            k.lathe(x, zf + 0.004, &[(0.030, base + 0.02), (0.030, base + 0.06), (0.020, base + 0.075), (0.017, top * 0.55), (0.020, top - 0.12), (0.030, top - 0.10), (0.030, top - 0.05)], 8, ink);
        }
    }
    let (lo, cut) = (base + 0.045, top - 0.055);
    if o.open() {
        frame(k, [0.03, 0.07, 0.93, 0.97], &[base, lo, cut, top], zf, ink);
        closet(k, tall, lo, cut, zf, d.pale, h, o);
    } else {
        k.sheet([0.49, lo - 0.02], [0.51, cut + 0.02], zf + 0.003, Ink::Flat(BLACK));
    }
    cornice(k, d, top, zf, ink, tall);
    let front = if look == Look::Sleek || look == Look::Euro { d.front } else { ink };
    for right in [false, true] {
        let (a, b) = if right { (0.504, 0.935) } else { (0.065, 0.496) };
        let (a, b) = if look == Look::Classic { (f32::max(a, 0.08), f32::min(b, 0.92)) } else { (a, b) };
        o.swing(k, if right { b } else { a }, zf + LEAF, right);
        let (p, q) = ([a, lo - 0.02], [b, cut + 0.02]);
        // Зеркало на одной створке; у нового шкафа бывает во весь рост на обеих.
        let glass = tall && match look {
            Look::Sleek => d.home & 1 == 0,
            Look::Euro => true,
            Look::Granny | Look::Classic | Look::Shabby => right == (d.set & 1 == 0) && d.set & 6 != 0,
            _ => false,
        };
        if look == Look::Nordic && d.home >> 1 & 1 == 0 {
            // Реечный фасад.
            k.soft([p[0], p[1], zf], [q[0], q[1], zf + 0.012], 0.0, front, o.back());
            for i in 0..9 {
                let x = p[0] + 0.004 + i as f32 * (q[0] - p[0] - 0.008) / 9.0;
                k.slab([x, p[1], zf + 0.012], [x + 0.036, q[1], zf + LEAF], front, BACK | TOP | DOWN);
            }
        } else {
            leaf(k, d, front, p, q, zf, o.back());
        }
        if glass {
            let m = if look == Look::Sleek { 0.004 } else { 0.06 };
            let (a, b) = ([p[0] + m, p[1] + if look == Look::Sleek { 0.004 } else { 0.34 }], [q[0] - m, q[1] - m]);
            if look != Look::Sleek {
                bead(k, [a[0] - 0.014, a[1] - 0.014], [b[0] + 0.014, b[1] + 0.014], zf + LEAF + 0.013, 0.016, 0.010, if look == Look::Euro { d.metal } else { ink });
            }
            mirror(k, a, b, zf + LEAF + if look == Look::Sleek { 0.002 } else { 0.016 });
        }
        if !(look == Look::Sleek && glass) {
            grip(k, d, [if right { a + 0.035 } else { b - 0.035 }, base + (top - base) * 0.47], zf + LEAF, true, o.back());
        }
        k.hinge = None;
    }
    if tall && top < 1.95 && h >> 6 & 1 == 0 {
        baggage(k, top + 0.04, h);
    }
    mess(k, o);
    true
}

/// Комод на три ящика.
pub(super) fn chest(k: &mut Kit, d: &Dress, own: u32, o: Doors) -> bool {
    let Some(look) = d.look else { return false };
    let ink = if d.set >> 6 & 3 == 0 { d.pale } else { d.wood };
    let front = if matches!(look, Look::Sleek | Look::Nordic) && d.home >> 2 & 1 == 0 { d.front } else { ink };
    let (zf, top) = (0.76, 0.85);
    let base = feet(k, d, [0.09, 0.91], [0.10, 0.70], ink);
    k.soft([0.03, base, 0.05], [0.97, top, zf], 0.011, ink, TOP);
    let lid = match look {
        Look::Classic => d.top,
        Look::Rural => d.pale.across(),
        _ => ink.across(),
    };
    k.soft([0.0, top, 0.02], [1.0, top + 0.03, zf + 0.055], 0.013, lid, 0);
    if look == Look::Classic {
        for x in [0.045, 0.955] {
            k.lathe(x, zf, &[(0.032, base), (0.032, base + 0.05), (0.022, base + 0.07), (0.018, 0.45), (0.022, top - 0.07), (0.032, top - 0.05), (0.032, top)], 8, ink);
        }
    }
    let step = (top - base - 0.03) / 3.0;
    let x = if look == Look::Classic { [0.09, 0.91] } else { [0.055, 0.945] };
    for i in 0..3 {
        let y = base + 0.02 + i as f32 * step;
        let y1 = y + step - 0.014;
        if o.mark == Mark::Bare && i == 1 {
            // Этот ящик вынули совсем, он валяется на полу.
            k.sheet([x[0], y], [x[1], y1], zf + 0.002, Ink::Flat(BLACK));
            continue;
        }
        let out = o.pull(i);
        leaf(k, d, front, [x[0], y], [x[1], y1], zf + out, if out > 0.0 { 0 } else { BACK });
        if out > 0.0 {
            tray(k, [x[0] + 0.02, x[1] - 0.02], [y + 0.015, y1 - 0.03], [zf, zf + out], Ink::Flat(BIRCH));
            if o.mark == Mark::Kept && i == 0 {
                goods(k, [0.12, 0.88], y + 0.028, zf + out - 0.13, own);
            }
        }
        let f = zf + LEAF + out;
        if matches!(look, Look::Sleek | Look::Loft) {
            grip(k, d, [0.5, (y + y1) * 0.5], f, false, BACK);
        } else {
            for x in [0.28, 0.72] {
                grip(k, d, [x, (y + y1) * 0.5], f, false, BACK);
            }
        }
    }
    let y = top + 0.03;
    match (look, own >> 9 & 3) {
        (Look::Granny, 0 | 1) => {
            // Дорожка с кружевным краем.
            k.slab([0.08, y, 0.10], [0.92, y + 0.003, zf + 0.056], Ink::Dyed(L::Weave, SNOW), DOWN | BACK);
        }
        (Look::Classic | Look::Euro, 0) | (Look::Sleek | Look::Nordic, 0 | 1) => {
            // Зеркало прислонено к стене.
            let r = 0.27;
            if look == Look::Classic {
                k.soft([0.5 - r, y, 0.03], [0.5 + r, y + 0.72, 0.055], 0.012, Ink::Flat(BRASS), BACK);
                mirror(k, [0.5 - r + 0.035, y + 0.035], [0.5 + r - 0.035, y + 0.685], 0.057);
            } else {
                k.cone([0.5, y + r, 0.02], [0.5, y + r, 0.045], r, r, 24, d.metal);
                disc_z(k, [0.5, y + r, 0.045], r, d.metal);
                k.dial([0.5, y + r, 0.047], r - 0.014, 24, 15);
            }
        }
        _ => {}
    }
    for (i, x) in [0.20, 0.80].into_iter().enumerate() {
        let h = hash([own as i32, i as i32, 1], 3);
        stuff(k, [11, 8, 1, 0, 1, 11, if look > Look::Rural { 8 } else { 12 }][h as usize % 7], [x, y, 0.40], h >> 12);
    }
    if o.mark == Mark::Bare && o.floor {
        tray(k, [0.1, 0.8], [0.0, 0.15], [1.24, 1.6], Ink::Flat(BIRCH));
        k.sheet([0.1, 0.0], [0.8, 0.15], 1.6, front);
    }
    true
}

/// Корпус книжного стеллажа без полок. Отдаёт, чем покрыты полки.
pub fn rack(k: &mut Kit, d: &Dress, top: f32, depth: f32) -> Option<Ink> {
    let look = d.look?;
    let ink = if d.home >> 4 & 1 == 0 { d.wood } else { d.pale };
    match look {
        Look::Loft => {
            // Трубы с фланцами, полки из толстой доски.
            for x in [0.05, 0.95] {
                for z in [0.10, depth - 0.03] {
                    k.rod([x, 0.0, z], [x, top + 0.03, z], 0.014, 7, d.metal);
                    k.lathe(x, z, &[(0.034, 0.0), (0.034, 0.010), (0.014, 0.012)], 8, d.metal);
                }
                k.rod([x, top + 0.03, 0.10], [x, top + 0.03, depth - 0.03], 0.014, 7, d.metal);
            }
            pipe(k, &[[0.05, 0.10, 0.09], [0.95, top - 0.1, 0.09]], 0.005, 4, d.metal);
        }
        Look::Nordic => {
            // Лестничные боковины, задней стенки нет.
            for x in [0.03, 0.945] {
                for z in [0.07, depth - 0.035] {
                    k.soft([x, 0.0, z], [x + 0.026, top, z + 0.030], 0.011, d.pale, DOWN);
                }
                for i in 0..(top / 0.38) as i32 {
                    let y = 0.045 + i as f32 * 0.38;
                    k.slab([x + 0.005, y, 0.10], [x + 0.021, y + 0.025, depth - 0.035], d.pale, 0);
                }
            }
        }
        Look::Classic => {
            for x in [0.02, 0.93] {
                k.soft([x, 0.0, 0.04], [x + 0.05, top, depth], 0.0, ink, DOWN);
                k.lathe(x + 0.025, depth + 0.002, &[(0.030, 0.0), (0.030, 0.07), (0.018, 0.09), (0.016, top * 0.5), (0.018, top - 0.11), (0.030, top - 0.08), (0.030, top - 0.02)], 8, ink);
            }
            k.slab([0.05, 0.02, 0.05], [0.95, top, 0.065], ink, 0);
            k.slab([0.05, 0.0, 0.08], [0.95, 0.07, depth - 0.01], ink.across(), TOP | DOWN);
            cornice(k, d, top, depth, ink, top > 1.5);
        }
        Look::Sleek => {
            // Глянцевые боковины, задник другого цвета, подсвеченная кромка.
            for x in [0.0, 0.975] {
                k.slab([x, 0.0, 0.03], [x + 0.025, top + 0.02, depth], d.pale, DOWN);
            }
            k.slab([0.02, 0.0, 0.03], [0.98, top, 0.045], d.wood, 0);
            k.slab([0.0, top, 0.03], [1.0, top + 0.024, depth], d.pale.across(), 0);
        }
        _ => {
            for x in [0.02, 0.945] {
                k.soft([x, 0.0, 0.05], [x + 0.035, top, depth], 0.0, ink, DOWN);
            }
            let rear = if look == Look::Rural { d.pale } else { ink };
            k.slab([0.05, 0.02, 0.05], [0.95, top, 0.065], rear, 0);
            k.slab([0.05, 0.0, 0.08], [0.95, 0.07, depth - 0.03], ink.across(), TOP | DOWN);
            cornice(k, d, top, depth, ink, false);
        }
    }
    Some(match look {
        Look::Loft => d.wood.across(),
        Look::Nordic | Look::Sleek => d.pale.across(),
        _ => ink.across(),
    })
}

/// Тумба под телевизор, верх на 0,43. Отдаёт, каким быть экрану: старым или плоским.
pub fn stand(k: &mut Kit, d: &Dress, h: u32) -> Option<bool> {
    let look = d.look?;
    let ink = if d.set >> 6 & 1 == 0 { d.wood } else { d.pale };
    match look {
        Look::Sleek => {
            // Висит на стене.
            k.slab([0.0, 0.16, 0.0], [1.0, 0.42, 0.46], ink, 0);
            for x in [0.004, 0.504] {
                leaf(k, d, d.front, [x, 0.17], [x + 0.492, 0.41], 0.46, BACK);
            }
            k.slab([0.0, 0.42, 0.0], [1.0, 0.43, 0.49], d.top, DOWN);
        }
        Look::Loft => {
            // Столешница на раме, внизу полка с пластинками.
            k.soft([0.0, 0.39, 0.08], [1.0, 0.43, 0.66], 0.011, d.wood.across(), 0);
            k.soft([0.02, 0.08, 0.10], [0.98, 0.11, 0.64], 0.0, d.wood.across(), 0);
            for x in [0.03, 0.97] {
                pipe(k, &[[x, 0.39, 0.11], [x, 0.012, 0.11], [x, 0.012, 0.63], [x, 0.39, 0.63]], 0.013, 4, d.metal);
            }
            let mut x = 0.10;
            while x < 0.55 {
                let g = hash([h as i32 & 0xFFFF, (x * 100.0) as i32, 3], 5);
                k.slab([x, 0.11, 0.24], [x + 0.012, 0.355, 0.56], Ink::Flat([WINE, NAVY, DARK, MUSTARD, CREAM, TEAL][g as usize % 6]), DOWN | BACK);
                x += 0.014 + (g >> 4 & 3) as f32 * 0.004;
            }
            k.soft([0.62, 0.11, 0.24], [0.92, 0.21, 0.58], 0.0, Ink::Flat(BLACK), DOWN);
            disc_z(k, [0.68, 0.16, 0.583], 0.022, Ink::Flat(CHROME));
        }
        _ => {
            let base = feet(k, d, [0.10, 0.90], [0.14, 0.60], ink);
            k.soft([0.02, base, 0.08], [0.98, 0.43, 0.66], 0.012, ink.across(), 0);
            for (x, g) in [(0.04, 0.44), (0.505, 0.56)] {
                leaf(k, d, ink, [x, base + 0.02], [x + 0.455, 0.41], 0.66, BACK);
                grip(k, d, [g, (base + 0.43) * 0.5], 0.66 + LEAF, true, BACK);
            }
        }
    }
    Some(match look {
        Look::Shabby | Look::Granny => true,
        Look::Rural => d.home & 1 == 0,
        _ => false,
    })
}

/// Низ кухонного ряда в одну клетку, без столешницы.
pub(super) fn counter(k: &mut Kit, d: &Dress, drawers: bool, o: Doors) {
    let ink = d.front;
    k.slab([0.0, 0.0, 0.06], [1.0, 0.10, 0.74], Ink::Flat(if d.look == Some(Look::Sleek) { BLACK } else { DARK }), TOP | DOWN);
    let hollow = o.open() && !drawers;
    let zf = 0.80;
    k.slab([0.0, 0.10, 0.04], [1.0, 0.86, zf], ink, TOP | BACK | if hollow { FRONT } else { 0 });
    if drawers {
        for (i, (y, y1)) in [(0.115, 0.395), (0.41, 0.665), (0.68, 0.85)].into_iter().enumerate() {
            let out = o.pull(i as u32);
            leaf(k, d, ink, [0.012, y], [0.988, y1], zf + out, if out > 0.0 { 0 } else { BACK });
            grip(k, d, [0.5, y1 - 0.055], zf + LEAF + out, false, BACK);
            if out > 0.0 {
                tray(k, [0.05, 0.95], [y + 0.015, y1 - 0.04], [zf, zf + out], Ink::Flat(WHITE));
                if o.mark == Mark::Kept && i == 0 {
                    goods(k, [0.1, 0.9], y + 0.028, zf + out - 0.12, o.h);
                }
            }
        }
        return;
    }
    if hollow {
        let pale = Ink::Flat(MILK);
        frame(k, [0.0, 0.035, 0.965, 1.0], &[0.10, 0.135, 0.825, 0.86], zf, ink);
        nook(k, [0.035, 0.135, 0.08], [0.965, 0.825, zf], pale);
        plank(k, [0.035, 0.965], 0.47, [0.08, 0.70], pale);
        if o.mark == Mark::Kept {
            goods(k, [0.08, 0.92], 0.135, 0.55, o.h);
        }
    }
    for (lo, hi, x, right) in [(0.012, 0.495, 0.455, false), (0.505, 0.988, 0.545, true)] {
        o.swing(k, if right { hi } else { lo }, zf + LEAF, right);
        leaf(k, d, ink, [lo, 0.115], [hi, 0.85], zf, o.back());
        grip(k, d, [x, 0.72], zf + LEAF, true, o.back());
        k.hinge = None;
    }
}
/// Навесной шкафчик над столешницей, а над плитой вытяжка. Висит в клетке стены: низ на 1,46.
pub fn upper(k: &mut Kit, d: &Dress, over: B, h: u32) {
    let Some(look) = d.look else { return };
    let ink = if matches!(look, Look::Nordic | Look::Sleek | Look::Euro) && d.home & 1 == 0 { d.pale } else { d.front };
    let (y, y1, zf) = (1.46, if matches!(look, Look::Sleek | Look::Euro) { 2.30 } else { 2.14 }, 0.32);
    if over == B::Stove {
        match look {
            Look::Granny | Look::Rural | Look::Shabby => {
                // Простой козырёк.
                k.soft([0.06, 1.62, 0.0], [0.94, 1.72, 0.48], 0.02, Ink::Flat(if look == Look::Shabby { GREY } else { WHITE }), BACK);
                k.sheet([0.12, 1.64], [0.88, 1.70], 0.4815, Ink::Flat(IRON));
                for x in [0.70, 0.76, 0.82] {
                    k.slab([x, 1.655, 0.48], [x + 0.03, 1.685, 0.49], Ink::Flat(BLACK), BACK);
                }
            }
            Look::Classic => {
                // Портал с полкой.
                k.soft([0.0, 1.58, 0.0], [1.0, 1.66, 0.50], 0.016, ink.across(), BACK);
                let ring = |y: f32, w: f32, z: f32| -> Vec<V3> { vec![[0.5 - w, y, 0.0], [0.5 - w, y, z], [0.5 + w, y, z], [0.5 + w, y, 0.0]] };
                let rows = [ring(1.66, 0.46, 0.45), ring(1.82, 0.36, 0.36), ring(2.05, 0.28, 0.29), ring(2.35, 0.26, 0.27), ring(2.75, 0.26, 0.27)];
                for r in rows.windows(2) {
                    for i in 0..3 {
                        k.flat([r[0][i], r[0][i + 1], r[1][i + 1], r[1][i]], [[-1.0, 0.2, 0.0], [0.0, 0.2, 1.0], [1.0, 0.2, 0.0]][i], ink);
                    }
                }
            }
            _ => {
                // Стальной купол с трубой или стеклянный козырёк.
                let steel = if look == Look::Loft { d.metal } else { Ink::Flat(CHROME) };
                k.slab([0.02, 1.60, 0.0], [0.98, 1.65, 0.48], steel, BACK);
                k.slab([0.10, 1.598, 0.08], [0.90, 1.602, 0.42], Ink::Flat(IRON), TOP);
                let (a, b) = (0.13, 0.26);
                if look == Look::Euro {
                    for (p, q, n) in [([[0.02, 0.48], [0.98, 0.48]], [[0.5 - a, b], [0.5 + a, b]], [0.0, 0.5, 1.0]), ([[0.02, 0.0], [0.02, 0.48]], [[0.5 - a, 0.0], [0.5 - a, b]], [-1.0, 0.5, 0.0]), ([[0.98, 0.0], [0.98, 0.48]], [[0.5 + a, 0.0], [0.5 + a, b]], [1.0, 0.5, 0.0])] {
                        k.flat([[p[0][0], 1.65, p[0][1]], [p[1][0], 1.65, p[1][1]], [q[1][0], 1.86, q[1][1]], [q[0][0], 1.86, q[0][1]]], n, steel);
                    }
                }
                k.slab([0.5 - a, 1.65, 0.0], [0.5 + a, 2.9, b], steel, BACK | DOWN);
            }
        }
        return;
    }
    if look == Look::Loft || look == Look::Nordic && d.home >> 1 & 1 == 0 || look == Look::Shabby && d.home & 1 == 0 {
        // Открытые полки с посудой.
        for (i, y) in [1.50, 1.86].into_iter().enumerate() {
            k.soft([0.0, y, 0.0], [1.0, y + 0.028, 0.27], 0.0, if look == Look::Shabby { Ink::Side(L::Wood) } else { d.wood.across() }, BACK);
            for x in [0.12, 0.88] {
                k.slab([x - 0.008, y - 0.15, 0.0], [x + 0.008, y, 0.012], d.metal, BACK);
                k.rod([x, y - 0.14, 0.012], [x, y - 0.004, 0.22], 0.006, 4, d.metal);
            }
            let mut x = 0.10;
            let mut j = 0;
            while x < 0.86 {
                let g = hash([h as i32 & 0xFFFF, i as i32, j], 13);
                j += 1;
                let at = [x + 0.06, y + 0.028, 0.15];
                match g % 6 {
                    0 | 1 => stuff(k, 3, at, g >> 4),
                    2 => {
                        // Стопка тарелок.
                        for n in 0..4 {
                            let y = at[1] + n as f32 * 0.012;
                            k.lathe(at[0] + 0.03, at[2], &[(0.05, y), (0.092, y + 0.013), (0.0, y + 0.010)], 12, d.second_plate(g));
                        }
                        x += 0.08;
                    }
                    3 => k.lathe(at[0], at[2], &[(0.042, at[1]), (0.046, at[1] + 0.01), (0.046, at[1] + 0.13), (0.036, at[1] + 0.145), (0.038, at[1] + 0.165), (0.0, at[1] + 0.17)], 9, Ink::Flat([CREAM, GLASS, TIN][(g >> 4) as usize % 3])),
                    4 => bottle(k, at, Ink::Flat([BOTTLE, AMBER][(g >> 4) as usize & 1]), 0.22),
                    _ => {}
                }
                x += 0.125;
            }
        }
        return;
    }
    k.slab([0.0, y, 0.0], [1.0, y1, zf], ink, BACK);
    for (lo, hi, x) in [(0.006, 0.497, 0.455), (0.503, 0.994, 0.545)] {
        leaf(k, d, ink, [lo, y + 0.006], [hi, y1 - 0.006], zf, BACK);
        if matches!(look, Look::Classic | Look::Granny | Look::Rural) && h & 1 == 0 {
            // Застеклённая: за стеклом видны чашки.
            let (a, b) = ([lo + 0.075, y + 0.09], [hi - 0.075, y1 - 0.09]);
            k.sheet(a, b, zf + LEAF + 0.013, Ink::Flat(SCREEN));
            bead(k, [a[0] - 0.012, a[1] - 0.012], [b[0] + 0.012, b[1] + 0.012], zf + LEAF + 0.012, 0.014, 0.008, ink);
            let c = (a[0] + b[0]) * 0.5;
            k.slab([c - 0.006, a[1], zf + LEAF + 0.013], [c + 0.006, b[1], zf + LEAF + 0.019], ink, BACK);
            let m = (a[1] + b[1]) * 0.5;
            k.slab([a[0], m - 0.006, zf + LEAF + 0.013], [b[0], m + 0.006, zf + LEAF + 0.019], ink, BACK);
        }
        grip(k, d, [x, y + 0.11], zf + LEAF, true, BACK);
    }
    if look == Look::Classic || look == Look::Granny {
        k.soft([0.0, y1, 0.0], [1.0, y1 + 0.035, zf + 0.05], 0.014, ink.across(), BACK | LEFT | RIGHT);
    }
    if look == Look::Sleek {
        // Светлая полоса под шкафчиком.
        k.slab([0.04, y - 0.006, 0.24], [0.96, y, 0.27], Ink::Flat(MILK), TOP);
    }
}

/// Письменный стол без вещей на нём. Верх на 0,76.
pub fn desk(k: &mut Kit, d: &Dress, h: u32) -> bool {
    let Some(look) = d.look else { return false };
    let (y, left) = (0.76, h & 1 == 0);
    let flip = |x: f32| if left { x } else { 1.0 - x };
    let ends = |a: f32, b: f32| if left { [a, b] } else { [1.0 - b, 1.0 - a] };
    match look {
        Look::Loft => {
            k.soft([0.0, y - 0.045, 0.04], [1.0, y, 0.78], 0.012, d.wood.across(), 0);
            for x in [0.07, 0.93] {
                pipe(k, &[[x, y - 0.045, 0.10], [x, 0.014, 0.10], [x, 0.014, 0.72], [x, y - 0.045, 0.72]], 0.015, 4, d.metal);
            }
            k.rod([0.07, 0.20, 0.10], [0.93, 0.62, 0.10], 0.008, 4, d.metal);
            k.rod([0.07, 0.62, 0.10], [0.93, 0.20, 0.10], 0.008, 4, d.metal);
        }
        Look::Nordic => {
            k.soft([0.0, y - 0.022, 0.04], [1.0, y, 0.78], 0.011, d.wood.across(), 0);
            k.slab([0.05, y - 0.13, 0.08], [0.95, y - 0.022, 0.70], d.pale, TOP);
            for x in [0.055, 0.505] {
                leaf(k, d, d.pale, [x, y - 0.125], [x + 0.44, y - 0.030], 0.70, BACK);
                grip(k, d, [x + 0.22, y - 0.078], 0.70 + LEAF, false, BACK);
            }
            for x in [0.08, 0.92] {
                for z in [0.12, 0.66] {
                    k.cone([0.5 + (x - 0.5) * 1.08, 0.0, z + (z - 0.4) * 0.12], [x, y - 0.13, z], 0.013, 0.024, 8, d.wood);
                }
            }
        }
        Look::Sleek => {
            // Плита загибается в боковину, с другой стороны тумба.
            k.slab([0.0, y - 0.035, 0.04], [1.0, y, 0.80], d.wood.across(), 0);
            let [a, b] = ends(0.0, 0.035);
            k.slab([a, 0.0, 0.04], [b, y - 0.035, 0.80], d.wood, TOP | DOWN);
            let [a, b] = ends(0.64, 0.98);
            k.slab([a, 0.0, 0.10], [b, y - 0.035, 0.72], d.pale, TOP | DOWN);
            for i in 0..3 {
                let y = 0.02 + i as f32 * 0.232;
                leaf(k, d, d.pale, [a + 0.004, y], [b - 0.004, y + 0.225], 0.72, BACK);
            }
        }
        Look::Classic => {
            // Двухтумбовый под зелёным сукном.
            k.soft([-0.01, y - 0.04, 0.02], [1.01, y, 0.82], 0.016, d.wood.across(), 0);
            k.slab([0.10, y, 0.12], [0.90, y + 0.0015, 0.72], Ink::Dyed(L::Hide, EMERALD), DOWN);
            for x in [0.02, 0.70] {
                k.slab([x, 0.05, 0.06], [x + 0.28, y - 0.04, 0.74], d.wood, TOP);
                k.soft([x - 0.01, 0.0, 0.05], [x + 0.29, 0.055, 0.765], 0.012, d.wood.across(), DOWN);
                for (a, b) in [(0.07, 0.36), (0.375, 0.54), (0.555, 0.71)] {
                    leaf(k, d, d.wood, [x + 0.012, a], [x + 0.268, b], 0.74, BACK);
                    grip(k, d, [x + 0.14, (a + b) * 0.5], 0.74 + LEAF, false, BACK);
                }
            }
            k.slab([0.30, y - 0.14, 0.06], [0.70, y - 0.04, 0.70], d.wood.across(), TOP | LEFT | RIGHT);
        }
        _ => {
            k.soft([0.0, y - 0.032, 0.04], [1.0, y, 0.80], 0.012, d.wood.across(), 0);
            let [a, b] = ends(0.03, 0.41);
            k.slab([a, 0.04, 0.08], [b, y - 0.032, 0.74], d.wood, TOP);
            for i in 0..3 {
                let y = 0.06 + i as f32 * 0.222;
                leaf(k, d, d.wood, [a + 0.012, y], [b - 0.012, y + 0.208], 0.74, BACK);
                grip(k, d, [(a + b) * 0.5, y + 0.104], 0.74 + LEAF, false, BACK);
            }
            if look == Look::Euro {
                k.slab([flip(0.95) - 0.02, 0.0, 0.08], [flip(0.95) + 0.02, y - 0.032, 0.74], d.wood, TOP | DOWN);
            } else {
                for z in [0.13, 0.70] {
                    if look == Look::Rural { turned(k, flip(0.93), z, y - 0.032, 0.032, d.wood) } else { k.cone([flip(0.94), 0.0, z], [flip(0.93), y - 0.032, z], 0.014, 0.027, 8, d.wood) }
                }
            }
            let [p, q] = ends(0.41, 0.95);
            k.slab([p, 0.34, 0.10], [q, y - 0.04, 0.115], d.wood.across(), TOP | LEFT | RIGHT);
        }
    }
    true
}

/// Прикроватная тумба. Отдаёт высоту верха.
pub fn nightstand(k: &mut Kit, d: &Dress) -> Option<f32> {
    let look = d.look?;
    match look {
        Look::Nordic if d.home & 1 == 0 => {
            // Круглый столик с нижней полкой.
            let n = if k.fine { 24 } else { 14 };
            k.lathe(0.5, 0.26, &[(0.19, 0.488), (0.212, 0.497), (0.212, 0.512), (0.205, 0.52), (0.0, 0.52)], n, d.pale);
            k.lathe(0.5, 0.26, &[(0.0, 0.20), (0.15, 0.202), (0.15, 0.218), (0.0, 0.22)], n, d.wood);
            for i in 0..3 {
                let (s, c) = ((i as f32 / 3.0 + 0.08) * TAU).sin_cos();
                k.cone([0.5 + c * 0.19, 0.0, 0.26 + s * 0.19], [0.5 + c * 0.13, 0.49, 0.26 + s * 0.13], 0.011, 0.017, 8, d.wood);
            }
            stuff(k, 1, [0.5, 0.22, 0.26], d.set >> 8);
        }
        Look::Loft => {
            // Куб из уголка с доской сверху.
            for x in [0.27, 0.73] {
                for z in [0.05, 0.45] {
                    k.slab([x - 0.010, 0.0, z - 0.010], [x + 0.010, 0.49, z + 0.010], d.metal, DOWN);
                }
                k.slab([x - 0.010, 0.0, 0.06], [x + 0.010, 0.018, 0.44], d.metal, DOWN);
            }
            k.soft([0.25, 0.48, 0.03], [0.75, 0.52, 0.47], 0.011, d.wood.across(), 0);
            k.slab([0.27, 0.12, 0.05], [0.73, 0.14, 0.45], d.wood.across(), 0);
            stuff(k, 1, [0.46, 0.14, 0.24], d.set >> 8);
        }
        Look::Sleek => {
            // Висит у стены, верх каменный.
            k.slab([0.22, 0.20, 0.0], [0.78, 0.505, 0.44], d.wood, BACK);
            k.slab([0.21, 0.505, 0.0], [0.79, 0.52, 0.47], d.top, BACK);
            for y in [0.205, 0.355] {
                leaf(k, d, d.front, [0.224, y], [0.776, y + 0.145], 0.44, BACK);
            }
        }
        Look::Classic => {
            for (x, z) in [(0.28, 0.08), (0.72, 0.08), (0.28, 0.42), (0.72, 0.42)] {
                let o = if x < 0.5 { -1.0 } else { 1.0 };
                pipe(k, &[[x + o * 0.02, 0.0, z + 0.01], [x, 0.06, z], [x + o * 0.012, 0.18, z + 0.004], [x, 0.24, z]], 0.014, 7, d.wood);
            }
            k.soft([0.25, 0.23, 0.03], [0.75, 0.50, 0.45], 0.014, d.wood, 0);
            k.soft([0.23, 0.495, 0.02], [0.77, 0.52, 0.48], 0.011, d.top, 0);
            for y in [0.245, 0.37] {
                leaf(k, d, d.wood, [0.27, y], [0.73, y + 0.115], 0.45, BACK);
                grip(k, d, [0.5, y + 0.058], 0.45 + LEAF, false, BACK);
            }
        }
        _ => {
            let base = feet(k, d, [0.29, 0.71], [0.08, 0.42], d.wood);
            k.soft([0.25, base, 0.03], [0.75, 0.50, 0.45], 0.011, d.wood, TOP);
            k.soft([0.235, 0.495, 0.02], [0.765, 0.52, 0.475], 0.011, if look == Look::Rural { d.pale.across() } else { d.wood.across() }, 0);
            // Сверху ящик, снизу дверца.
            leaf(k, d, d.wood, [0.265, 0.375], [0.735, 0.485], 0.45, BACK);
            grip(k, d, [0.5, 0.43], 0.45 + LEAF, false, BACK);
            leaf(k, d, d.wood, [0.265, base + 0.012], [0.735, 0.362], 0.45, BACK);
            grip(k, d, [0.69, 0.26], 0.45 + LEAF, true, BACK);
        }
    }
    Some(0.52)
}

/// Настольный светильник по стилю.
pub fn glow(k: &mut Kit, d: &Dress, [x, y, z]: V3, h: u32) -> bool {
    let Some(look) = d.look else { return false };
    let n = if k.fine { 16 } else { 10 };
    let milk = Ink::Flat(MILK);
    // Абажур: снаружи ткань, внутри светлая изнанка.
    let shade = |k: &mut Kit, r: [f32; 2], a: f32, b: f32, ink: Ink| {
        k.lathe(x, z, &[(r[0], y + a), (r[1], y + b)], n, ink);
        k.disc([x, y + b, z], r[1], n, true, milk);
        k.disc([x, y + a + 0.004, z], r[0] * 0.99, n, false, milk);
    };
    match look {
        Look::Classic => {
            // Бронзовый подсвечник, гофрированный абажур.
            k.lathe(x, z, &[(0.070, y), (0.066, y + 0.014), (0.022, y + 0.030), (0.032, y + 0.060), (0.014, y + 0.085), (0.012, y + 0.16), (0.022, y + 0.18), (0.006, y + 0.21)], n, Ink::Flat(BRASS));
            shade(k, [0.130, 0.070], 0.19, 0.36, d.second);
            k.lathe(x, z, &[(0.132, y + 0.188), (0.132, y + 0.200)], n, Ink::Flat(BRASS));
        }
        Look::Sleek => {
            // Стеклянный шар на диске.
            k.lathe(x, z, &[(0.075, y), (0.075, y + 0.016), (0.0, y + 0.016)], n, d.metal);
            let ball: Vec<(f32, f32)> = (0..=8).map(|i| { let (s, c) = (i as f32 / 8.0 * TAU * 0.5).sin_cos(); (s * 0.095, y + 0.105 - c * 0.095) }).collect();
            k.lathe(x, z, &ball, n, milk);
        }
        Look::Nordic => {
            // Гриб.
            k.lathe(x, z, &[(0.052, y), (0.052, y + 0.01), (0.026, y + 0.03), (0.022, y + 0.15)], n, d.wood);
            k.lathe(x, z, &[(0.125, y + 0.145), (0.118, y + 0.185), (0.085, y + 0.225), (0.035, y + 0.245), (0.0, y + 0.248)], n, d.pale);
            k.disc([x, y + 0.148, z], 0.12, n, false, milk);
        }
        Look::Loft => {
            // Лампочка в клетке на трубе.
            k.lathe(x, z, &[(0.055, y), (0.055, y + 0.012), (0.012, y + 0.016), (0.012, y + 0.13), (0.022, y + 0.135), (0.022, y + 0.165)], n, d.metal);
            k.lathe(x, z, &[(0.016, y + 0.165), (0.036, y + 0.21), (0.034, y + 0.235), (0.0, y + 0.262)], 9, Ink::Flat(AMBER));
            for i in 0..4 {
                let (s, c) = (i as f32 / 4.0 * TAU).sin_cos();
                pipe(k, &[[x + c * 0.022, y + 0.16, z + s * 0.022], [x + c * 0.055, y + 0.20, z + s * 0.055], [x + c * 0.050, y + 0.27, z + s * 0.050], [x, y + 0.30, z]], 0.0035, 4, d.metal);
            }
        }
        Look::Euro => {
            k.lathe(x, z, &[(0.07, y), (0.06, y + 0.015), (0.020, y + 0.035), (0.016, y + 0.19)], n, d.metal);
            k.lathe(x, z, &[(0.05, y + 0.17), (0.105, y + 0.20), (0.115, y + 0.25), (0.075, y + 0.29)], n, milk);
        }
        Look::Granny => {
            k.lathe(x, z, &[(0.06, y), (0.05, y + 0.015), (0.030, y + 0.06), (0.036, y + 0.12), (0.010, y + 0.16)], n, Ink::Flat([TEAL, WINE, BRASS][h as usize % 3]));
            shade(k, [0.135, 0.075], 0.16, 0.32, d.second);
            // Бахрома.
            k.lathe(x, z, &[(0.137, y + 0.135), (0.137, y + 0.165)], n, Ink::Flat(CREAM));
        }
        Look::Rural => {
            // Керосиновая.
            k.lathe(x, z, &[(0.060, y), (0.055, y + 0.012), (0.058, y + 0.06), (0.030, y + 0.075)], n, d.metal);
            k.lathe(x, z, &[(0.030, y + 0.075), (0.048, y + 0.12), (0.030, y + 0.18), (0.026, y + 0.22)], n, Ink::Flat(GLASS));
            k.lathe(x, z, &[(0.034, y + 0.22), (0.030, y + 0.24), (0.0, y + 0.25)], n, d.metal);
            for s in [-1.0, 1.0] {
                pipe(k, &[[x + s * 0.055, y + 0.05, z], [x + s * 0.072, y + 0.15, z], [x + s * 0.034, y + 0.235, z]], 0.004, 4, d.metal);
            }
        }
        Look::Shabby => return false,
    }
    true
}

/// Торшер по стилю.
pub fn torchere(k: &mut Kit, d: &Dress, h: u32) -> bool {
    let Some(look) = d.look else { return false };
    let n = if k.fine { 20 } else { 12 };
    let (x, z) = (0.5, 0.42);
    let milk = Ink::Flat(MILK);
    let shade = |k: &mut Kit, r: [f32; 2], a: f32, b: f32, ink: Ink| {
        k.lathe(x, z, &[(r[0], a), (r[1], b)], n, ink);
        k.disc([x, b, z], r[1], n, true, milk);
        k.disc([x, a + 0.004, z], r[0] * 0.99, n, false, milk);
    };
    match look {
        Look::Classic => {
            k.lathe(x, z, &[(0.15, 0.0), (0.145, 0.03), (0.05, 0.055), (0.03, 0.12), (0.045, 0.16), (0.018, 0.22), (0.016, 0.78), (0.036, 0.82), (0.016, 0.87), (0.014, 1.36)], n, Ink::Flat(BRASS));
            shade(k, [0.24, 0.13], 1.34, 1.64, d.second);
            k.lathe(x, z, &[(0.242, 1.335), (0.242, 1.355)], n, Ink::Flat(BRASS));
        }
        Look::Nordic => {
            // Тренога.
            for i in 0..3 {
                let (s, c) = ((i as f32 / 3.0 + 0.08) * TAU).sin_cos();
                k.cone([x + c * 0.26, 0.0, z + s * 0.26], [x + c * 0.02, 1.30, z + s * 0.02], 0.013, 0.018, 8, d.wood);
            }
            shade(k, [0.22, 0.20], 1.26, 1.54, Ink::Dyed(L::Weave, LINEN));
        }
        Look::Loft => {
            // Прожектор на штативе.
            for i in 0..3 {
                let (s, c) = ((i as f32 / 3.0 + 0.08) * TAU).sin_cos();
                k.rod([x + c * 0.24, 0.0, z + s * 0.24], [x, 0.95, z], 0.010, 6, d.metal);
            }
            k.rod([x, 0.85, z], [x, 1.38, z], 0.014, 7, d.metal);
            k.cone([x, 1.44, z - 0.13], [x, 1.42, z + 0.02], 0.055, 0.12, n, d.metal);
            k.cone([x, 1.42, z + 0.02], [x, 1.40, z + 0.16], 0.12, 0.165, n, d.metal);
            disc_z(k, [x, 1.402, z + 0.150], 0.158, milk);
        }
        Look::Sleek => {
            // Дуга с шаром.
            k.lathe(x, 0.24, &[(0.16, 0.0), (0.16, 0.035), (0.0, 0.035)], n, d.top);
            let arc: Vec<V3> = (0..=10).map(|i| { let t = i as f32 / 10.0; let a = t * 2.5; [x, 0.035 + 1.62 * (a.min(1.57)).sin() - (a - 1.57).max(0.0).powi(2) * 0.16, 0.24 + 0.24 * (1.0 - a.cos())] }).collect();
            pipe(k, &arc, 0.009, 7, d.metal);
            let e = arc[10];
            let ball: Vec<(f32, f32)> = (0..=8).map(|i| { let (s, c) = (i as f32 / 8.0 * TAU * 0.5).sin_cos(); (s * 0.13, e[1] - 0.12 - c * 0.13) }).collect();
            k.lathe(e[0], e[2], &ball, n, milk);
        }
        Look::Euro => {
            // Чаша вверх, сбоку рожок для чтения.
            k.lathe(x, z, &[(0.14, 0.0), (0.135, 0.02), (0.015, 0.03), (0.012, 1.60), (0.05, 1.62), (0.15, 1.67), (0.20, 1.74), (0.0, 1.735)], n, d.metal);
            pipe(k, &[[x, 1.05, z], [x + 0.10, 1.12, z + 0.05], [x + 0.17, 1.08, z + 0.09]], 0.008, 6, d.metal);
            k.lathe(x + 0.18, z + 0.10, &[(0.070, 0.98), (0.030, 1.07), (0.0, 1.08)], 12, milk);
        }
        Look::Granny | Look::Rural => {
            k.lathe(x, z, &[(0.14, 0.0), (0.13, 0.03), (0.025, 0.05)], n, d.wood);
            turned(k, x, z, 1.32, 0.024, d.wood);
            shade(k, [0.23, 0.14], 1.30, 1.58, if h & 1 == 0 { d.second } else { Ink::Flat(MUSTARD) });
            k.lathe(x, z, &[(0.233, 1.255), (0.233, 1.305)], n, Ink::Flat(CREAM));
        }
        Look::Shabby => return false,
    }
    true
}
