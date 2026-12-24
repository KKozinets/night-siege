//! Мелкая подробность материалов для набора «Предельные»: слой в 1024 точки рисуется заново, а не растягивается.
//! Крупный рисунок и цвета те же, что в `textures`, иначе город на разных наборах был бы разным. Здесь то, что видно с метра:
//! щебень асфальта, поры и сколы кирпича, волокно, нити, царапины. Растения — в `sward`.
use crate::blocks::L;
use crate::sward::{self, Crown, scratch};
use crate::textures::{Px, Rgb, cells, courses, cracks, fbm, fibre, hash, inner, livery, mix, mul, noise, paint, px, rect, rgb, slopes, step, swirl};
use std::f32::consts::{PI, TAU};

/// Раковины: круглые ямки разного размера. share — у какой доли клеток она есть. Отдаёт глубину 0..1.
fn pores(u: f32, v: f32, f: i32, share: f32, s: u32) -> f32 {
    let (d, _, id) = cells(u, v, f, f, s);
    if id > share {
        return 0.0;
    }
    // Не кружок: край у раковины неровный.
    let r = (0.10 + 0.26 * (id / share * 7.0).fract()) * (0.45 + 1.1 * slopes(u, v, f * 3, f * 3, s + 7));
    step(r, r * 0.45, d)
}
/// Нити полотна: сколько света ловит верхняя нить и её высота. n — нитей на слой.
fn weave(u: f32, v: f32, n: i32, s: u32) -> (f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let over = (x.floor() as i32 + y.floor() as i32) & 1 == 0;
    let (a, b) = ((x.fract() * PI).sin(), (y.fract() * PI).sin());
    let (top, low) = if over { (a, b) } else { (b, a) };
    // Нить не везде одинаково толстая.
    let slub = if over { noise(u, v, n, 14, s) } else { noise(u, v, 14, n, s + 1) };
    (0.80 + 0.22 * top * (0.55 + 0.45 * low) + 0.16 * (slub - 0.5), top * 0.6 + low * 0.15 + slub * 0.2)
}

/// Асфальт: щебень двух размеров в битуме, где-то вытертый, сетка трещин. Заплаток нет: слой повторяется через четыре метра.
fn tarmac(u: f32, v: f32) -> Px {
    let worn = fbm(u, v, 4, 4, 11);
    let (d, e, id) = cells(u, v, 190, 190, 410);
    let (d2, e2, id2) = cells(u, v, 330, 330, 413);
    let big = step(0.04, 0.26, e - d) * step(0.42, 0.62, id + 0.5 * (worn - 0.5));
    let small = step(0.02, 0.3, e2 - d2);
    let bind = mul(rgb(0x39393a), 0.86 + 0.24 * noise(u, v, 512, 512, 416));
    let stone = |id: f32| mix(rgb(0x4d4d4d), rgb(0x86837d), (id * 5.0).fract() * 0.8 + if id > 0.94 { 0.5 } else { 0.0 });
    let c = mix(mix(bind, stone(id2), small * (0.30 + 0.35 * worn)), stone(id), big * 0.72);
    let gap = cracks(u, v, 5, 0.020, 0.52, 417).max(cracks(u, v, 26, 0.09, 0.36, 418) * 0.8);
    let oil = step(0.66, 0.80, fbm(u, v, 6, 3, 419));
    let c = mul(mix(c, rgb(0x1d1c1b), gap * 0.85), (0.88 + 0.16 * worn + 0.06 * noise(u, v, 9, 9, 414)) * (1.0 - 0.18 * oil));
    px(c, small * 0.0022 + big * 0.0036 - gap * 0.014, 0.90 - 0.10 * big - 0.18 * oil)
}
/// Разметка: краска лежит на верхах щебня и растрескалась. t — поперёк дороги.
fn stripe(u: f32, v: f32, t: f32) -> Px {
    let mut p = tarmac(u * 0.25, v * 0.25);
    let worn = step(0.35, 0.50, fbm(u, v, 9, 3, 41) * 0.8 + 0.2 * noise(u, v, 90, 90, 421));
    let t = t + 0.006 * (noise(u, v, 60, 60, 422) - 0.5);
    let k = step(0.385, 0.395, t) * step(0.615, 0.605, t) * worn * step(0.0006, 0.0022, p.h);
    let paint = mul(rgb(0xd8d5c8), 0.86 + 0.16 * noise(u, v, 40, 40, 424));
    p.c = mix(p.c, paint, k * 0.92 * (1.0 - 0.7 * cracks(u, v, 30, 0.10, 0.8, 423)));
    p.h += k * 0.0015;
    p.r += (0.62 - p.r) * k;
    p
}

/// Кирпич: скруглённые края со сколами, поры, пережжённые и бледные штуки, утопленный раствор.
fn brickwork(u: f32, v: f32, [a, b, m]: [u32; 3], s: u32) -> Px {
    let (a, b, m): (Rgb, Rgb, Rgb) = (rgb(a), rgb(b), rgb(m));
    let (wu, wv) = ((swirl(u, v, 60, s) - 0.5) * 0.0022, (swirl(u, v, 60, s + 1) - 0.5) * 0.0022);
    let (x, y, id) = courses(u + wu, v + wv, 8, 24, 0.5, 21);
    // До края кирпича, метры: штука 25 на 8 сантиметров.
    let (dx, dy) = (x.min(1.0 - x) * 0.25, y.min(1.0 - y) * 0.0833);
    let q = (0.013 - dx).max(0.0).hypot((0.013 - dy).max(0.0)) + step(0.68, 0.92, swirl(u, v, 38, s + 2)) * 0.0045 + (swirl(u, v, 150, s + 10) - 0.5) * 0.0022;
    let (k, round) = (step(0.0100, 0.0062, q), step(0.0, 0.010, 0.013 - q));
    let own = (id * 13.0).fract();
    let tone = mix(a, b, id);
    let tone = if own > 0.93 { mul(tone, 0.66) } else if own < 0.07 { mix(tone, m, 0.35) } else { tone };
    // Обжиг неровный и внутри штуки: где огонь доставал, глина темнее и лиловее, одна грань светлее другой.
    let fire = step(0.42, 0.78, swirl(u + own * 0.37, v + id * 0.61, 11, s + 13));
    let tone = mix(tone, [tone[0] * 0.67, tone[1] * 0.63, tone[2] * 0.65], fire * (0.25 + 0.6 * (own * 5.0).fract()));
    let tone = mul(tone, 1.0 + 0.16 * (x - 0.5) * (own * 9.0).fract());
    let (g, sand) = (fbm(u, v, 40, 3, 22), noise(u, v, 512, 512, s + 3));
    let press = noise(u, v, 34, 460, s + 4);
    // Обожжённая глина шершавая, а не дырявая: раковины мелкие и редкие.
    let hole = pores(u, v, 230, 0.10, s + 5) * 0.8;
    let rough = swirl(u, v, 110, s + 11) * 0.6 + swirl(u, v, 260, s + 12) * 0.4;
    let brick = mul(tone, (0.62 + 0.30 * g + 0.10 * press + 0.12 * sand + 0.22 * rough) * (1.0 - 0.45 * hole) * (0.82 + 0.18 * round));
    // Раствор считаем только там, где он виден.
    let seam = k < 1.0;
    let lime = mul(m, (0.58 + 0.34 * g + 0.30 * sand) * if seam { 1.0 - 0.25 * pores(u, v, 210, 0.3, s + 6) } else { 1.0 });
    // Белёсый налёт соли пятнами.
    let salt = step(0.60, 0.80, fbm(u, v, 5, 4, s + 7)) * noise(u, v, 200, 200, s + 8);
    let c = mix(mix(lime, brick, k), rgb(0xb5afa4), salt * 0.22);
    // Раствор местами затёрт на кирпич, местами выкрошился.
    let brink = step(0.024, 0.008, dx.min(dy)) * k;
    let smear = if brink > 0.0 { step(0.63, 0.80, swirl(u, v, 17, s + 14)) * brink * (0.5 + 0.5 * sand) } else { 0.0 };
    let c = mix(c, lime, smear * 0.65);
    let (lost, lumpy) = if seam { (step(0.60, 0.78, swirl(u, v, 23, s + 15)) * (1.0 - k), swirl(u, v, 90, s + 16)) } else { (0.0, 0.0) };
    let c = mul(c, 1.0 - 0.45 * lost);
    let split = cracks(u, v, 5, 0.007, 0.16, s + 9);
    // Штука стоит не вровень с соседней и чуть развёрнута.
    let tilt = ((own * 17.0).fract() - 0.5) * (x - 0.5) * 0.010 + ((id * 23.0).fract() - 0.5) * (y - 0.5) * 0.006;
    px(mul(c, (0.90 + 0.16 * fbm(u, v, 3, 4, 23)) * (1.0 - 0.6 * split)), k * (0.009 + 0.005 * own + tilt) + (1.0 - k) * (sand * 0.0012 + lumpy * 0.0030) - lost * 0.004 + smear * 0.0015 + round * 0.003 + g * 0.002 + sand * 0.0007 + rough * 0.0022 - hole * 0.0020 - split * 0.005, 0.92 - 0.08 * k)
}

/// Камень, бетон, штукатурка: песок, раковины, волосяные трещины поверх рисунка слоя.
fn stony(mut p: Px, u: f32, v: f32, share: f32, s: u32) -> Px {
    let sand = noise(u, v, 512, 512, s) * 0.6 + noise(u, v, 256, 256, s + 1) * 0.4;
    // Крупных раковин единицы и только местами: ровная россыпь точек смотрелась сыром.
    let some = step(0.42, 0.72, slopes(u, v, 6, 6, s + 7));
    let big = if some > 0.0 { pores(u, v, 70, share * 0.35, s + 2) * some } else { 0.0 };
    let hole = big.max(pores(u, v, 210, share * 0.8, s + 3) * (0.25 + 0.45 * some));
    let hair = cracks(u, v, 6, 0.012, 0.42, s + 4).max(cracks(u, v, 19, 0.030, 0.26, s + 5) * 0.7);
    p.c = mul(p.c, (0.88 + 0.24 * sand) * (1.0 - 0.34 * hole) * (1.0 - 0.45 * hair) * (0.94 + 0.12 * fbm(u, v, 11, 3, s + 6)));
    p.h += sand * 0.0016 - hole * 0.0040 - hair * 0.006;
    p.r = (p.r + 0.06 * (sand - 0.5)).min(1.0);
    p
}
/// Штукатурка набрызгом: зерно крупнее, чем у бетона.
fn cast(mut p: Px, u: f32, v: f32, s: u32) -> Px {
    let (big, small) = (step(0.42, 0.75, swirl(u, v, 120, s)), swirl(u, v, 260, s + 1));
    // Под карнизом потёки, где-то стену затирали заново.
    let wash = step(0.50, 0.80, slopes(u, v, 30, 3, s + 2)) * noise(u, v, 5, 5, s + 3);
    p.h += big * 0.0030 + small * 0.0022;
    p.c = mul(p.c, (0.90 + 0.10 * big + 0.12 * small) * (1.0 - 0.16 * wash));
    stony(p, u, v, 0.05, s + 5)
}
/// Дерево: волокно вдоль V, поры, трещины усушки. swap — волокно вдоль U.
fn woody(mut p: Px, u: f32, v: f32, swap: bool, deep: f32, s: u32) -> Px {
    let (u, v) = if swap { (v, u) } else { (u, v) };
    let (g, pore) = fibre(u, v, s);
    let split = step(0.90, 0.97, noise(u, v, 120, 4, s + 9)) * noise(u, v, 30, 7, s + 10);
    p.c = mul(p.c, (0.78 + 0.42 * g) * (1.0 - 0.30 * pore * deep) * (1.0 - 0.55 * split * deep));
    p.h += (g * 0.0022 - pore * 0.0014 - split * 0.005) * deep;
    p.r += 0.10 * (g - 0.5) + 0.1 * split;
    p
}
/// Гвозди по два на доску и сучки с кольцами. n — досок по U.
fn nailed(mut p: Px, u: f32, v: f32, n: i32, s: u32) -> Px {
    let x = u * n as f32;
    let (k, f) = (x.floor() as i32, x.fract());
    for j in 0..2 {
        let y = v - hash(k, j, s) * 0.02 - 0.24 - 0.5 * j as f32;
        for a in [0.2, 0.8] {
            let d = ((f - a) / n as f32).hypot(y);
            p.c = mix(p.c, rgb(0x4b2f1f), step(0.010, 0.003, d) * 0.45);
            p.c = mix(p.c, rgb(0x54504c), step(0.0042, 0.0032, d));
            p.h += 0.0012 * step(0.0042, 0.0025, d);
        }
    }
    for j in (0..2).filter(|&j| hash(k, j, s + 1) < 0.55) {
        let (cx, cy) = (0.25 + 0.5 * hash(k, j, s + 2), 0.1 + 0.35 * hash(k, j, s + 3) + 0.5 * j as f32);
        let y = v - cy;
        let d = ((f - cx) / n as f32).hypot((y - y.round()) * 0.6);
        let (ring, core) = (((d * 900.0).sin() * 0.5 + 0.5) * step(0.030, 0.008, d), step(0.0115, 0.0065, d));
        p.c = mix(mul(p.c, 1.0 - 0.25 * ring), rgb(0x4a2f1b), core * 0.8);
        p.h -= 0.002 * core;
    }
    p
}
/// Ткань: видно каждую нить.
fn cloth(mut p: Px, u: f32, v: f32, n: i32, deep: f32, s: u32) -> Px {
    let (lit, h) = weave(u, v, n, s);
    p.c = mul(p.c, 1.0 + (lit - 0.95) * deep + 0.10 * (noise(u, v, 512, 512, s + 2) - 0.5));
    p.h += h * 0.0022 * deep;
    p
}
/// Ворс ковра и вязки: пучки нитей.
fn pile(mut p: Px, u: f32, v: f32, f: i32, s: u32) -> Px {
    let (d, e, id) = cells(u, v, f, f, s);
    let knot = step(0.0, 0.55, e - d);
    p.c = mul(p.c, 0.74 + 0.30 * knot + 0.16 * id);
    p.h += knot * 0.005;
    p
}
/// Бумага: волокна в обе стороны.
fn papery(mut p: Px, u: f32, v: f32, s: u32) -> Px {
    let fib = noise(u, v, 420, 160, s) * 0.5 + noise(u, v, 160, 420, s + 1) * 0.5;
    p.c = mul(p.c, 0.94 + 0.12 * fib);
    p.h += fib * 0.0007;
    p
}
/// Обои: стыки полос через полметра, у стыков надрывы до стены.
fn hung(p: Px, u: f32, v: f32, s: u32) -> Px {
    let mut p = papery(p, u, v, s);
    let x = u * 4.0 + (noise(u, v, 4, 24, s + 2) - 0.5) * 0.004;
    let d = (x - x.round()) * 0.5;
    // Край полосы чуть отстал и ловит грязь.
    p.c = mul(p.c, 1.0 - 0.38 * step(0.0022, 0.0006, d.abs()) - 0.08 * step(0.018, 0.0, d.abs()));
    p.h += 0.0016 * step(0.012, 0.0, d) * step(-0.0006, 0.0006, d);
    let k = fbm(u, v, 9, 5, s + 3) + 0.10 * step(0.05, 0.0, d.abs());
    let torn = step(0.74, 0.75, k);
    p.c = mix(mix(p.c, rgb(0xcfc8b6), (step(0.72, 0.74, k) - torn).max(0.0) * 0.8), mul(rgb(0x9a9388), 0.8 + 0.3 * noise(u, v, 300, 300, s + 4)), torn);
    p.h -= torn * 0.0022;
    p
}
/// Крашеное железо: царапины, пыль, рыхлая ржавчина. Ржавчину крупными пятнами даёт сам слой.
fn sheet(mut p: Px, u: f32, v: f32, s: u32) -> Px {
    let rust = step(0.55, 0.8, p.r);
    let pit = noise(u, v, 300, 300, s) * 0.6 + noise(u, v, 150, 150, s + 1) * 0.4;
    p.c = mix(p.c, mul(mix(rgb(0x4a2816), rgb(0x9a5a2e), pit), 0.85), rust * 0.7);
    p.h += rust * pit * 0.004;
    let (line, dust) = (scratch(u, v) * (1.0 - rust), noise(u, v, 512, 512, s + 4));
    p.c = mul(mix(p.c, rgb(0x9a9a96), line * 0.30), 0.97 + 0.06 * dust);
    p.r = (p.r + 0.14 * line + 0.05 * (dust - 0.5)).clamp(0.05, 1.0);
    p
}
/// Глазурь: паутина трещинок, отбитые углы, песок в швах. n — плиток на слой.
fn glazed(mut p: Px, u: f32, v: f32, n: i32, s: u32) -> Px {
    let (x, y, id) = courses(u, v, n, n, 0.0, s);
    let edge = x.min(1.0 - x).min(y.min(1.0 - y));
    let (seam, sand) = (step(0.035, 0.015, edge), noise(u, v, 512, 512, s + 6));
    let craze = if id > 0.55 { cracks(u, v, n * 5, 0.05, 0.9, s + 3) } else { 0.0 };
    let corner = step(0.86, 0.90, noise(u, v, n * 7, n * 7, s + 5)) * step(0.14, 0.05, edge);
    p.c = mul(mix(p.c, rgb(0x8a8272), corner * 0.7), (1.0 - 0.16 * craze) * (1.0 + (sand - 0.5) * (0.05 + 0.3 * seam)));
    // Край плитки скруглён.
    p.h += 0.0018 * step(0.03, 0.09, edge) - corner * 0.003 + seam * sand * 0.001;
    p.r += 0.35 * corner + 0.1 * craze;
    p
}
/// Масляная краска и побелка: следы кисти, паутинка.
fn brushed(mut p: Px, u: f32, v: f32, s: u32) -> Px {
    let hairs = noise(u, v, 26, 420, s) * 0.5 + noise(u, v, 420, 26, s + 1) * 0.5;
    let net = cracks(u, v, 34, 0.05, 0.40, s + 2);
    p.c = mul(p.c, (0.95 + 0.08 * hairs + 0.04 * noise(u, v, 512, 512, s + 3)) * (1.0 - 0.32 * net));
    p.h += hairs * 0.0009 - net * 0.0014 - pores(u, v, 80, 0.12, s + 4) * 0.003;
    p
}
/// Полотно двери и дверцы. Ручки и замки гладкие: по ним волокна нет.
fn joinery(mut p: Px, u: f32, v: f32, s: u32) -> Px {
    if p.r < 0.34 {
        p.c = mul(p.c, 0.92 + 0.12 * noise(u, v, 256, 256, s));
        p.r += 0.12 * scratch(u, v);
        return p;
    }
    let mut p = woody(p, u, v, false, 0.7, s);
    p.c = mul(mix(p.c, rgb(0xb09a78), scratch(v, u) * 0.22), 1.0 - 0.2 * cracks(u, v, 40, 0.06, 0.4, s + 20));
    p
}
/// Лакированное дерево исцарапано.
fn worn(mut p: Px, u: f32, v: f32, k: f32) -> Px {
    let line = scratch(u, v);
    p.c = mix(p.c, rgb(0xb39a78), line * k);
    p.r += 0.17 * line;
    p
}

/// Земля: комья всех размеров, пыль, редкие камешки, сухие травинки.
fn soil(u: f32, v: f32) -> Px {
    // Комок — складка шума: выпуклый, с узкой тенью вокруг. Соседние размеры сидят друг на друге.
    let lump = |f: i32, s: u32| 1.0 - (swirl(u, v, f, s) * 2.0 - 1.0).abs() * 1.9;
    let (a, b, c) = (lump(17, 440).max(0.0), lump(47, 441).max(0.0), lump(120, 442).max(0.0));
    let grit = 0.55 * noise(u, v, 512, 512, 443) + 0.45 * noise(u, v, 230, 230, 444);
    let dry = fbm(u, v, 5, 4, 445);
    let clod = 1.0 - (a * a * 0.36 + b * b * 0.36 + c * c * 0.28);
    let tone = mix(rgb(0x39301f), rgb(0x6d6146), 0.15 + 0.55 * dry + 0.35 * clod);
    let mut p = px(mul(tone, (0.62 + 0.42 * clod) * (0.84 + 0.32 * grit)), clod * 0.022 + dry * 0.01 + grit * 0.003, 0.97);
    // Камешки лежат порознь, у каждого своя форма и цвет.
    for (f, share, s) in [(46, 0.16, 450), (130, 0.12, 455)] {
        let (d, _, id) = cells(u, v, f, f, s);
        if id < share {
            let own = (id / share * 11.0).fract();
            let r = (0.16 + 0.20 * own) * (0.6 + 0.8 * swirl(u, v, f * 2, s + 2));
            let k = step(r, r * 0.82, d);
            p.c = mix(mul(p.c, 1.0 - 0.35 * step(r * 1.5, r, d)), mul(mix(rgb(0x6c665b), rgb(0xa09684), (own * 7.0).fract()), 0.72 + 0.34 * grit), k);
            p.h += k * (1.0 - (d / r).min(1.0).powi(2)) * 0.9 / f as f32;
        }
    }
    // Травинки: тонкие светлые царапины.
    let straw = scratch(u, v) * step(0.45, 0.65, dry);
    p.c = mix(p.c, rgb(0x9a8a5e), straw * 0.45);
    p.h += straw * 0.002;
    p
}
/// Кора: продольные гребни, между ними рваные борозды, которые сходятся и расходятся. На гребнях поперечные трещинки и лишайник.
fn bark(u: f32, v: f32) -> Px {
    let wave = (slopes(u, v, 9, 4, 460) - 0.5) * 0.050 + (slopes(u, v, 40, 18, 461) - 0.5) * 0.010;
    let u2 = u + wave;
    // Борозда — там, где шум проходит середину: линия вытянута вдоль ствола.
    let line = |fu: i32, fv: i32, s: u32| ((slopes(u2, v, fu, fv, s) - 0.5).abs() * 4.0).min(1.0);
    // Там, где борозда расплылась бы пятном, второй рисунок делит её надвое.
    let (a, b) = (line(17, 3, 462).max(0.55 * line(29, 5, 465)), line(38, 8, 463));
    let ridge = step(0.0, 0.42, a) * (0.62 + 0.38 * step(0.0, 0.40, b));
    let (g, pore) = fibre(u2, v, 464);
    let nick = step(0.10, 0.02, line(26, 60, 466)) * step(0.5, 0.9, ridge) * step(0.42, 0.6, noise(u, v, 20, 20, 467));
    let grit = noise(u, v, 512, 512, 468);
    let tone = mix(rgb(0x2a211a), mix(rgb(0x5d4d3d), rgb(0x857462), fbm(u, v, 6, 4, 469)), ridge * 0.92);
    let lichen = step(0.60, 0.74, fbm(u, v, 7, 5, 470)) * step(0.4, 0.8, ridge) * (0.5 + 0.5 * grit);
    let c = mix(mul(tone, (0.72 + 0.44 * g) * (0.88 + 0.24 * grit) * (1.0 - 0.25 * pore) * (1.0 - 0.5 * nick)), rgb(0x7f8a68), lichen * 0.35);
    px(c, ridge * 0.024 + g * 0.004 + grit * 0.002 - nick * 0.005, 0.95)
}

/// Точка слоя со всей мелкой подробностью. u вправо, v вниз, обе 0..1.
pub fn rich(l: L, u: f32, v: f32) -> Px {
    // Эти слои рисуются целиком здесь.
    let whole = matches!(l, L::Grass | L::Moss | L::GrassSide | L::Tuft | L::Sprig | L::Twig | L::Bloom | L::Crop | L::Leaves | L::Pine | L::Hedge | L::Asphalt | L::MarkX | L::MarkZ | L::Brick | L::Clinker | L::BrickW | L::BrickY | L::Gravel | L::Livery | L::Dirt | L::Bark);
    let p = if whole { px([0.0; 3], 0.0, 0.0) } else { paint(l, u, v) };
    // У половинок одной двери и у родственных слоёв мелочь общая.
    let s = 500 + l as u32 * 31;
    match l {
        L::Grass => sward::turf(u, v, false),
        L::Moss => sward::turf(u, v, true),
        L::GrassSide => {
            let edge = 0.12 + 0.12 * noise(u, 0.0, 24, 1, 3) + 0.10 * noise(u, 0.0, 90, 1, 4) + 0.10 * noise(u, 0.0, 200, 1, 5);
            let (d, g) = (rich(L::Dirt, u * 0.25, v * 0.25), sward::turf(u * 0.25, v * 0.25, false));
            let k = step(edge + 0.012, edge - 0.012, v);
            px(mul(mix(d.c, g.c, k), 1.0 - 0.35 * step(edge + 0.09, edge, v) * (1.0 - k)), d.h + k * 0.02, 0.95)
        }
        L::Tuft => sward::tuft(u, v),
        L::Sprig => sward::sprig(u, v),
        L::Twig => sward::twig(u, v),
        L::Bloom => sward::bloom(u, v),
        L::Crop => sward::crop(u, v),
        L::Leaves => sward::crown(u, v, Crown::Leaves),
        L::Pine => sward::crown(u, v, Crown::Pine),
        L::Hedge => sward::crown(u, v, Crown::Hedge),
        L::Bark => bark(u, v),
        L::Dirt => {
            soil(u, v)
        }
        L::Sand => {
            let mut p = p;
            let (_, _, id) = cells(u, v, 420, 420, 447);
            let (d, _, id2) = cells(u, v, 70, 70, 448);
            // Ракушки и галька.
            let shell = if id2 > 0.90 { step(0.20, 0.12, d) } else { 0.0 };
            p.c = mix(mul(p.c, 0.84 + 0.30 * id), mix(rgb(0x8c8172), rgb(0xd9d0bc), (id2 * 31.0).fract()), shell);
            p.h += id * 0.0016 + shell * 0.006;
            p
        }
        L::Asphalt => tarmac(u, v),
        L::MarkX => stripe(u, v, v),
        L::MarkZ => stripe(u, v, u),
        L::Walk | L::Paver => {
            let (nu, nv, shift, seed) = if l == L::Walk { (4, 4, 0.0, 14) } else { (8, 16, 0.5, 118) };
            let (x, y, id) = courses(u, v, nu, nv, shift, seed);
            // До края плитки, метры.
            let edge = (x.min(1.0 - x) * 2.0 / nu as f32).min(y.min(1.0 - y) * 2.0 / nv as f32);
            let chip = step(0.74, 0.88, noise(u, v, 60, 60, s)) * step(0.05, 0.008, edge);
            let mut p = stony(p, u, v, 0.09, s + 1);
            // Одна плитка из шести лопнула: трещина тонкая и глубокая.
            if l == L::Walk && id > 0.84 {
                let torn = cracks(u, v, 7, 0.030, 1.0, s + 15);
                p.c = mul(p.c, 1.0 - 0.62 * torn);
                p.h -= torn * 0.010;
            }
            // В швах песок и мох, по кромке фаска.
            let moss = step(0.5, 0.66, fbm(u, v, 6, 3, s + 9)) * step(0.030, 0.006, edge + 0.012 * noise(u, v, 110, 110, s + 10));
            p.c = mix(mix(p.c, rgb(0x55514a), chip * 0.7), mul(rgb(0x4a5a2e), 0.7 + 0.6 * noise(u, v, 400, 400, s + 11)), moss * 0.75);
            let gum = pores(u, v, 26, 0.10, s + 13);
            p.c = mul(p.c, (1.0 + 0.10 * (id - 0.5) + 0.10 * step(0.010, 0.016, edge) * step(0.026, 0.016, edge)) * (1.0 - 0.35 * gum));
            p.h += 0.004 * step(0.008, 0.022, edge) - chip * 0.006 + moss * 0.004 + step(0.012, 0.006, edge) * noise(u, v, 512, 512, s + 12) * 0.002;
            p
        }
        L::Concrete | L::Kerb => stony(p, u, v, 0.14, s),
        L::Panel | L::PanelB => {
            // Каменная крошка: светлые и тёмные зёрна в растворе.
            let mut p = p;
            let (d, e, id) = cells(u, v, 150, 150, s);
            // Зерно сидит в растворе порознь: круглое, с просветом, а не мозаикой впритык.
            let size = 0.24 + 0.22 * (id * 9.0).fract();
            let (crumb, tar) = (step(size, size * 0.55, d + 0.10 * (0.5 - swirl(u, v, 300, s + 2))) * step(0.02, 0.10, e - d), inner(u, v, 0.03, 0.03));
            p.c = mul(p.c, 1.0 + tar * (crumb * (0.52 * id - 0.18) - 0.08 * (1.0 - crumb)));
            p.h += crumb * 0.0024 * (0.4 + 0.6 * id) * tar;
            stony(p, u, v, 0.12, s + 5)
        }
        L::Brick => brickwork(u, v, [0x673629, 0x8c5441, 0x86807a], s),
        L::Clinker => brickwork(u, v, [0x3e2b28, 0x5f443b, 0x6e6963], s),
        L::BrickW => brickwork(u, v, [0x9a968c, 0xb8b4aa, 0x7c7871], s),
        L::BrickY => brickwork(u, v, [0x9c8860, 0xb7a47d, 0x8a8578], s),
        L::Stucco | L::StuccoG | L::StuccoR | L::StuccoB | L::StuccoY => cast(p, u, v, s),
        L::Plaster => stony(brushed(p, u, v, s), u, v, 0.14, s + 9),
        L::Granite => {
            let mut p = p;
            let (d, e, id) = cells(u, v, 260, 260, s);
            let mica = step(0.0, 0.3, e - d);
            p.c = mul(p.c, 0.82 + 0.40 * id * mica + if id > 0.95 { 0.5 } else { 0.0 });
            p.r = (p.r - 0.12 * id + 0.12 * scratch(u, v)).max(0.2);
            p.h += mica * 0.0006;
            p
        }
        L::Rail if (v - 0.5).abs() <= 0.09 => {
            let mut p = p;
            p.c = mul(p.c, 0.86 + 0.24 * noise(u, v, 12, 300, s));
            p
        }
        L::Rail => rich(L::Gravel, u * 0.5, v * 0.5),
        L::Gravel => {
            let (d, e, id) = cells(u, v, 36, 36, 450);
            let (d2, e2, id2) = cells(u, v, 110, 110, 453);
            let k = if id > 0.34 { step(0.02, 0.16, e - d) } else { 0.0 };
            let small = step(0.0, 0.3, e2 - d2);
            let face = noise(u, v, 130, 130, 456);
            let tone = |i: f32| mix(rgb(0x66625b), rgb(0xa8a196), i);
            let c = mix(mul(tone(id2), 0.34 + 0.44 * small), mul(tone((id * 7.0).fract()), 0.62 + 0.30 * (1.0 - d) + 0.22 * face), k);
            px(mul(c, 1.07 + 0.12 * noise(u, v, 512, 512, 457)), small * 0.008 + k * (0.018 + 0.026 * (1.0 - d * d) + 0.006 * face), 0.92)
        }
        L::Siding => {
            // Старая краска на досках шелушится чешуйками.
            let mut p = woody(p, u, v, true, 0.8, s);
            let (d, e, id) = cells(u, v, 60, 26, s + 30);
            let flake = step(0.60, 0.72, fbm(u, v, 9, 4, 117)) * step(0.10, 0.03, e - d);
            p.c = mul(p.c, (1.0 - 0.45 * flake) * (0.97 + 0.06 * id));
            p.h -= flake * 0.003;
            p
        }
        L::Wood | L::WoodD => nailed(woody(p, u, v, false, 1.0, s), u, v, 8, s + 20),
        L::Lining => woody(p, u, v, false, 0.7, s),
        L::Floor => worn(woody(p, u, v, false, 0.6, s), u, v, 0.20),
        L::Parquet => {
            let turn = ((u * 8.0).floor() as i32 + (v * 8.0).floor() as i32) & 1 == 0;
            worn(woody(p, u, v, !turn, 0.6, s), v, u, 0.20)
        }
        L::Board | L::LogIn => woody(p, u, v, true, 1.0, s),
        L::LogEnd => {
            let r = (u - 0.5).hypot(v - 0.5);
            if r > 0.46 {
                return rich(L::Bark, u * 0.5, v * 0.5);
            }
            // Торец растрескался от середины, видно следы пилы.
            let mut p = p;
            let a = (v - 0.5).atan2(u - 0.5) / TAU + 0.5;
            let (split, saw) = (step(0.90, 0.97, noise(a, 0.5, 26, 1, s)) * step(0.02, 0.2, r), noise(u, v, 30, 400, s + 1));
            p.c = mul(p.c, (0.98 + 0.2 * saw) * (1.0 - 0.6 * split));
            p.h += saw * 0.0014 - split * 0.01;
            p
        }
        L::Veneer | L::VeneerD => worn(woody(p, u, v, false, 0.35, s), u, v, 0.18),
        L::Crate | L::CabinetFront | L::WardrobeFront | L::WardrobeB => joinery(p, u, v, s),
        // Дверь в два блока: половины продолжают друг друга.
        L::DoorLow | L::LockLow | L::PlankLow => joinery(p, u, v * 0.5 + 0.5, 1700),
        L::DoorTop | L::LockTop | L::PlankTop => joinery(p, u, v * 0.5, 1700),
        L::SteelLow => sheet(p, u, v * 0.5 + 0.5, 1760),
        L::SteelTop => sheet(p, u, v * 0.5, 1760),
        L::CabinetB | L::Trim | L::Picket | L::DadoG | L::DadoB | L::DadoT | L::Paint | L::Ceiling => brushed(p, u, v, s),
        L::Roof => {
            let mut p = p;
            let grit = noise(u, v, 512, 512, s);
            p.c = mul(p.c, (0.80 + 0.42 * grit) * (1.0 - 0.4 * cracks(u, v, 14, 0.04, 0.45, s + 3)));
            p.h += grit * 0.0022 + pores(u, v, 18, 0.25, s + 1) * 0.006;
            p
        }
        L::RoofR => {
            let mut p = stony(p, u, v, 0.18, s);
            let moss = step(0.60, 0.74, fbm(u, v, 8, 4, s + 9)) * noise(u, v, 256, 256, s + 10);
            p.c = mix(p.c, rgb(0x5d6640), moss * 0.7);
            p.h += moss * 0.005;
            p
        }
        L::Metal | L::Profile | L::Tin | L::Fence | L::Iron | L::Grille | L::Ladder | L::LockerFront => sheet(p, u, v, s),
        L::CarA | L::CarB | L::CarC | L::CarD | L::CarE | L::CarF | L::CarG | L::CarH => {
            let mut p = sheet(p, u, v, s);
            // Дорожная пыль разводами.
            let dust = step(0.42, 0.75, fbm(u, v, 5, 4, s + 9)) * (0.6 + 0.4 * noise(u, v, 90, 8, s + 10));
            p.c = mix(p.c, rgb(0x8b8171), dust * 0.16);
            p.r = (p.r - 0.10 * step(0.8, 0.5, p.r) + 0.22 * dust).clamp(0.12, 1.0);
            p
        }
        L::Enamel | L::Plastic | L::FridgeFront | L::MedFront | L::Hob | L::Oven => sheet(p, u, v, s),
        L::CarSoot => {
            let mut p = p;
            let (d, e, id) = cells(u, v, 90, 90, s);
            let scale = step(0.0, 0.25, e - d);
            p.c = mul(p.c, 0.66 + 0.32 * scale + 0.3 * id);
            p.h += scale * 0.003 + noise(u, v, 300, 300, s + 3) * 0.002;
            p
        }
        L::Burnt => {
            // Обугленное дерево лопается кубиками.
            let mut p = p;
            let (d, e, id) = cells(u, v, 110, 80, s);
            let coal = step(0.0, 0.2, e - d);
            p.c = mul(p.c, 0.45 + 0.55 * coal + 0.3 * id * coal);
            p.h += coal * 0.007;
            p.r -= 0.25 * coal * id;
            p
        }
        L::Livery => {
            let mut p = sheet(px(livery(u, v, true), 0.0, 0.45), u, v, s);
            p.c = mul(p.c, 0.84 + 0.2 * fbm(u, v, 9, 4, 110));
            p
        }
        L::Glass => {
            // Подтёки и брызги на стекле, рама в волокне и облупленной краске.
            let mut p = p;
            let frame = step(0.6, 0.76, p.r);
            let drip = noise(u, v, 70, 3, s) * noise(u, v, 26, 2, s + 1);
            let dust = (step(0.30, 0.6, drip) * 0.10 + pores(u, v, 60, 0.35, s + 2) * 0.14) * (1.0 - frame);
            p.a = (p.a + dust).min(1.0);
            p.r += dust * 1.5;
            if frame > 0.0 {
                let q = woody(p, u, v, u.min(1.0 - u) > v.min(1.0 - v), 0.9, s + 5);
                p.c = mul(q.c, 1.0 - 0.35 * cracks(u, v, 30, 0.07, 0.6, s + 9));
                p.h = q.h;
            }
            p
        }
        L::CarGlass => {
            // Пыль, которую дворник разогнал дугой, и засохшие капли.
            let mut p = p;
            let r = (u - 0.5).hypot(v + 0.2);
            let arc = noise(r, 0.5, 60, 1, s) * step(0.5, 0.62, fbm(u, v, 3, 3, s + 1));
            let dust = 0.30 * arc + 0.12 * pores(u, v, 70, 0.4, s + 2) + 0.10 * noise(u, v, 256, 256, s + 4);
            p.c = mix(p.c, rgb(0x7d786c), dust * 0.55);
            p.r = (p.r + dust * 0.5).min(1.0);
            p
        }
        L::Tire => {
            let mut p = p;
            let g = noise(u, v, 256, 256, s);
            p.c = mix(mul(p.c, 0.8 + 0.4 * g), rgb(0x5a5145), 0.22 * fbm(u, v, 9, 3, s + 1));
            p.h = 0.004 * noise(u, v, 40, 40, 95) + g * 0.0016;
            p
        }
        L::HeadLight => {
            // Рассеиватель с рёбрами, за ним отражатель и лампа.
            let mut p = p;
            let (a, b) = ((u * 14.0).fract() - 0.5, (v * 5.0).fract() - 0.5);
            let d = (u - 0.5).hypot((v - 0.5) * 0.77);
            p.c = mix(mul(p.c, 0.78 + 0.36 * (1.0 - a.abs() * 2.0) + 0.10 * (1.0 - b.abs() * 2.0)), rgb(0xf5f2e2), step(0.16, 0.05, d) * 0.7);
            p.h = -a * a * 0.012 - b * b * 0.004;
            p
        }
        L::TailLight => {
            let mut p = p;
            let q = 0.5 - ((u * 16.0).fract() - 0.5).abs().max(((v * 12.0).fract() - 0.5).abs());
            p.c = mul(p.c, 0.9 + 0.6 * q);
            p.h = q * 0.008;
            p
        }
        L::PanelT => glazed(p, u, v, 24, s),
        L::Tile => glazed(p, u, v, 6, s),
        L::TileW | L::TileB => glazed(p, u, v, 14, s),
        L::Lino => {
            let mut p = p;
            let line = scratch(u, v);
            p.c = mul(mix(p.c, rgb(0xa79d86), line * 0.3), 0.94 + 0.12 * noise(u, v, 512, 512, s));
            p.r += 0.2 * line;
            p.h -= line * 0.0006;
            p
        }
        L::PaperA | L::PaperB | L::PaperC | L::PaperD | L::PaperE | L::PaperF | L::PaperG | L::PaperH | L::PaperI | L::PaperJ => hung(p, u, v, s),
        L::Art => papery(p, u, v, s),
        L::Carton => {
            // Гофра проступает сквозь верхний лист.
            let mut p = papery(p, u, v, s);
            let rib = (u * 110.0 * TAU).sin() * 0.5 + 0.5;
            p.c = mul(p.c, 0.95 + 0.06 * rib);
            p.h += rib * 0.0006;
            p
        }
        L::Books => {
            // Потёртая ткань корешков, полоски сверху и снизу.
            let mut p = p;
            let line = noise(u, v, 256, 40, s);
            let k = (u * 9.0).floor() as i32;
            let band = step(0.012, 0.006, (v - 0.40 - 0.1 * hash(k, 5, 98)).abs()).max(step(0.012, 0.006, (v - 0.90).abs()));
            let word = rect((u * 9.0).fract(), v, [0.42, 0.57, 0.58, 0.66], 0.01) * step(0.35, 0.5, noise(u, v, 9, 60, s + 1));
            p.c = mul(mix(mix(p.c, rgb(0xb9a063), band * 0.5), rgb(0x3a3024), word * 0.8), 0.86 + 0.24 * line);
            p.h += line * 0.002 + band * 0.004;
            p
        }
        L::Carpet => pile(p, u, v, 170, s),
        L::Rug => pile(p, u, v, 210, s),
        L::BlanketC => pile(p, u, v, 120, s),
        L::Blanket => cloth(p, u, v, 190, 0.9, s),
        L::BlanketB => {
            // Строчка по ромбам.
            let mut p = cloth(p, u, v, 256, 0.4, s);
            let (a, b) = ((u * 10.0 + v * 10.0).fract() - 0.5, (u * 10.0 - v * 10.0).rem_euclid(1.0) - 0.5);
            let q = 0.5 - a.abs().max(b.abs());
            p.c = mix(p.c, rgb(0x93a2ae), step(0.02, 0.008, q) * step(0.2, 0.4, (((u + v) * 160.0).fract() - 0.5).abs() * 2.0) * 0.6);
            p
        }
        L::Sofa | L::SofaB | L::SofaC => {
            // Обивка: полотно и катышки.
            let mut p = cloth(p, u, v, 160, 0.9, s);
            let ball = pores(u, v, 60, 0.16, s + 5);
            p.c = mul(p.c, 1.0 + 0.14 * ball);
            p.h += ball * 0.002;
            p
        }
        L::Cloth | L::DrapeA => cloth(p, u, v, 200, 0.8, s),
        L::Sheet | L::DrapeB => {
            // Мятые складки острее, чем у шерсти.
            let mut p = cloth(p, u, v, 256, 0.35, s);
            let crease = (fbm(u, v, 7, 3, s + 5) - 0.5).abs();
            p.c = mul(p.c, 1.0 - 0.12 * step(0.03, 0.0, crease));
            p.h -= 0.004 * step(0.05, 0.0, crease);
            p
        }
        L::Slime => {
            let mut p = p;
            let (d, e, id) = cells(u, v, 60, 60, s);
            let blob = step(0.0, 0.5, e - d);
            p.c = mul(p.c, 0.72 + 0.36 * blob);
            p.h += blob * 0.014 * (0.4 + 0.6 * id) + pores(u, v, 120, 0.3, s + 3) * 0.004;
            p
        }
        L::Snow => {
            let mut p = p;
            let g = noise(u, v, 512, 512, s);
            p.c = mul(p.c, 0.95 + 0.07 * g);
            p.h += g * 0.002;
            p.r = if g > 0.93 { 0.35 } else { p.r };
            p
        }
        L::Hollow | L::Leftover | L::Cold | L::ColdLeft => woody(p, u, v, (0.06..0.94).contains(&u), 0.5, s),
        // Вода, пламя, воск, ровные краски и экран мелочей не просят.
        L::Water | L::Flame | L::Wax | L::Swatch | L::Screen => p,
    }
}
