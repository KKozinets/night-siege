//! Растения набора «Ультра»: дёрн, пучки травы, ветки и цветы в 1024 точки. Каждый стебель и лист — отдельная полоска.
use crate::textures::{Px, Rgb, cells, fbm, hash, mix, mul, noise, px, rgb, step};
use std::{
    f32::consts::{PI, TAU},
    sync::OnceLock,
};

/// Очертание полоски.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Stem,
    Leaf,
    /// Колос.
    Ear,
    /// Лист зубчиками.
    Saw,
}
/// Лист, стебель, царапина: вытянутая полоска на слое.
#[derive(Clone, Copy)]
pub struct Blade {
    /// Корень и единичное направление к концу, доли слоя.
    pub at: [f32; 2],
    pub dir: [f32; 2],
    pub long: f32,
    /// Половина ширины в самом широком месте.
    pub wide: f32,
    /// Насколько конец уходит вбок, доли длины.
    pub bend: f32,
    pub ink: Rgb,
    /// Кто выше, тот закрывает.
    pub top: f32,
    pub form: Form,
}
/// Полоски, разложенные по клеткам слоя: точка ищет свою среди немногих.
pub struct Meadow {
    n: usize,
    cells: Vec<Vec<Blade>>,
}
/// Чем накрыта точка: полоска, доля пути от корня к концу и место поперёк, −1..1.
pub struct Hit {
    pub b: Blade,
    pub t: f32,
    pub w: f32,
}
impl Meadow {
    /// wrap — рисунок сходится краями.
    pub fn new(n: usize, mut all: Vec<Blade>, wrap: bool) -> Self {
        all.sort_by(|a, b| b.top.total_cmp(&a.top));
        let mut cells = vec![vec![]; n * n];
        for b in all {
            let side = [-b.dir[1], b.dir[0]];
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for k in 0..=4 {
                let t = k as f32 / 4.0;
                for i in 0..2 {
                    let p = b.at[i] + b.dir[i] * t * b.long + side[i] * b.bend * b.long * t * t;
                    (lo[i], hi[i]) = (lo[i].min(p - b.wide), hi[i].max(p + b.wide));
                }
            }
            let [x0, y0] = lo.map(|v| (v * n as f32).floor() as i32);
            let [x1, y1] = hi.map(|v| (v * n as f32).floor() as i32);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (a, c) = (x.rem_euclid(n as i32), y.rem_euclid(n as i32));
                    if wrap || (a, c) == (x, y) {
                        cells[c as usize * n + a as usize].push(b);
                    }
                }
            }
        }
        Meadow { n, cells }
    }
    /// Верхняя полоска в точке.
    pub fn at(&self, u: f32, v: f32) -> Option<Hit> {
        let n = self.n;
        let cell = |a: f32| ((a.rem_euclid(1.0) * n as f32) as usize).min(n - 1);
        self.cells[cell(v) * n + cell(u)].iter().find_map(|b| {
            let (x, y) = (u - b.at[0], v - b.at[1]);
            // Через край слоя ближе с другой стороны.
            let (x, y) = if b.long < 0.45 { (x - x.round(), y - y.round()) } else { (x, y) };
            let t = (x * b.dir[0] + y * b.dir[1]) / b.long;
            if !(0.0..1.0).contains(&t) {
                return None;
            }
            let off = y * b.dir[0] - x * b.dir[1] - b.bend * b.long * t * t;
            let wide = b.wide
                * match b.form {
                    Form::Stem => (1.0 - t).powf(0.55) * (0.6 + 0.4 * (t * 5.0).min(1.0)),
                    Form::Leaf => (t * (1.0 - t) * 4.0).powf(0.7),
                    Form::Ear => (0.45 + 0.55 * (t * 16.0 * PI).sin().abs()) * (1.0 - t * t * t),
                    Form::Saw => (t * (1.0 - t) * 4.0).powf(0.75) * (0.84 + 0.16 * (t * 9.0).fract()),
                };
            (off.abs() < wide).then(|| Hit { b: *b, t, w: off / wide })
        })
    }
}
fn arrow(a: f32) -> [f32; 2] {
    [a.cos(), a.sin()]
}
/// Вверх по слою с наклоном a.
fn rise(a: f32) -> [f32; 2] {
    [a.sin(), -a.cos()]
}

/// Дёрн: кустики стеблей врассыпную. moss — лесная подстилка: трава реже, между ней мох.
fn sod(moss: bool) -> &'static Meadow {
    static ALL: [OnceLock<Meadow>; 2] = [const { OnceLock::new() }; 2];
    ALL[usize::from(moss)].get_or_init(|| {
        let s = 300 + u32::from(moss) * 20;
        let mut all = vec![];
        let (a, b) = if moss { (rgb(0x3f5a30), rgb(0x6b8a4c)) } else { (rgb(0x4a6824), rgb(0x86a43f)) };
        for k in 0..if moss { 620 } else { 2100 } {
            let r = |j: i32| hash(k, j, s);
            let (cx, cy, size) = (r(0), r(1), 0.6 + 0.7 * r(2));
            let lean = r(3) * TAU;
            for i in 0..18 {
                let q = |j: i32| hash(k * 32 + i, j, s + 1);
                let g = (i as f32 + q(0)) / 18.0 * TAU;
                // Кустик завален в одну сторону: туда стебли длиннее.
                let long = (0.013 + 0.014 * q(1)) * size * (1.0 + 0.45 * (g - lean).cos());
                let c = mix(a, b, 0.25 + 0.5 * r(4) + 0.5 * (q(2) - 0.5));
                let c = if q(3) > 0.90 { mix(c, rgb(0xa3935c), 0.75) } else if q(3) < 0.05 { mix(c, rgb(0x6c5a38), 0.7) } else { c };
                all.push(Blade { at: [cx + 0.004 * g.cos(), cy + 0.004 * g.sin()], dir: arrow(g), long, wide: 0.0011 + 0.0009 * q(4), bend: (q(5) - 0.5) * 0.9, ink: c, top: q(6), form: Form::Stem });
            }
        }
        // Мелкие широкие листья: подорожник, одуванчик.
        for k in 0..if moss { 60 } else { 110 } {
            let r = |j: i32| hash(k, j, s + 2);
            let n = 4 + (r(2) * 4.0) as i32;
            for i in 0..n {
                let g = (i as f32 + 0.6 * hash(k, i, s + 3)) / n as f32 * TAU;
                all.push(Blade { at: [r(0), r(1)], dir: arrow(g), long: 0.011 + 0.008 * r(3), wide: 0.0032 + 0.0015 * r(4), bend: 0.2 * (hash(k, i, s + 4) - 0.5), ink: mix(rgb(0x4a6a30), rgb(0x6f8c48), r(5)), top: 0.55 + 0.4 * r(6), form: Form::Leaf });
            }
        }
        Meadow::new(160, all, true)
    })
}
pub fn turf(u: f32, v: f32, moss: bool) -> Px {
    let patch = fbm(u, v, 4, 4, 1);
    let dry = step(0.56, 0.72, fbm(u, v, 5, 3, 7));
    let fine = noise(u, v, 420, 420, 320);
    // Земля с прошлогодней травой, в тени под стеблями она тёмная.
    let soil = mul(mix(rgb(0x2f2a1c), rgb(0x5a4e34), noise(u, v, 300, 300, 321) * 0.7 + 0.3 * fine), 0.72);
    let mut p = if moss {
        // Подушки мха, а на них мелкие веточки: ровной чешуи нет.
        let (wu, wv) = (u + (noise(u, v, 90, 90, 323) - 0.5) * 0.012, v + (noise(u, v, 90, 90, 324) - 0.5) * 0.012);
        let (d, _, id) = cells(wu, wv, 44, 44, 322);
        let (puff, hair) = (step(0.75, 0.1, d), noise(u, v, 512, 200, 325) * 0.5 + noise(u, v, 200, 512, 326) * 0.5);
        px(mul(mix(mix(rgb(0x33502a), rgb(0x64823f), 0.35 * id + 0.65 * hair), soil, step(0.55, 0.7, patch) * 0.6), 0.62 + 0.34 * puff + 0.34 * (hair - 0.4)), puff * 0.016 + hair * 0.006, 0.95)
    } else {
        px(soil, fine * 0.004, 0.97)
    };
    if let Some(Hit { b, t, w }) = sod(moss).at(u, v) {
        // Стебель желобком: одна половина светлее, корень в тени соседей.
        let lit = (0.54 + 0.38 * b.top + 0.28 * t) * (0.94 + 0.16 * w) * (1.0 - 0.18 * step(0.25, 0.0, w.abs()));
        // Крупные пятна еле заметны: слой повторяется через четыре метра, и с высоты они сложились бы в сетку.
        let c = mix(b.ink, rgb(0x968a55), dry * 0.16);
        p = px(mul(c, lit * (0.95 + 0.12 * patch)), 0.006 + b.top * 0.016 + (1.0 - w * w) * 0.003, 0.82);
    }
    p
}

/// Прозрачная точка: цвет под ней идёт в уменьшенные копии.
fn void(c: u32) -> Px {
    Px { a: 0.0, ..px(rgb(c), 0.0, 0.9) }
}

/// Пучок травы: стебли на кустик, у части колоски, понизу листья.
pub fn tuft(u: f32, v: f32) -> Px {
    static ALL: OnceLock<Meadow> = OnceLock::new();
    let m = ALL.get_or_init(|| {
        let mut all = vec![];
        for k in 0..84 {
            let r = |j: i32| hash(k, j, 340);
            let out = r(0) - 0.5;
            // Крайние стебли ниже и сильнее отклонены наружу. Корни на разной высоте: снизу нет ровного среза.
            let foot = 0.08 * r(6) + 0.10 * out.abs();
            let long = (0.97 - 0.62 * r(1)) * (1.0 - 0.45 * out.abs()) - foot;
            let lean = out * 0.75 + (r(2) - 0.5) * 0.4;
            let (a, bend) = (lean * 0.42, lean * 0.42);
            let c = mix(mix(rgb(0x4a6c24), rgb(0x8aa83f), r(4)), rgb(0xa8a058), step(0.86, 0.94, r(3)) * 0.7);
            let (root, dir) = ([0.5 + out * 0.46, 1.0 - foot], rise(a));
            all.push(Blade { at: root, dir, long, wide: 0.0052 + 0.0042 * r(5), bend, ink: c, top: r(7), form: Form::Stem });
            if k % 9 == 0 {
                // Колосок на конце соломины.
                let side = [-dir[1], dir[0]];
                let tip: [f32; 2] = std::array::from_fn(|i| root[i] + dir[i] * long * 0.93 + side[i] * bend * long * 0.86);
                all.push(Blade { at: tip, dir: rise(a + bend * 1.8), long: (0.07 + 0.05 * r(8)).min(tip[1] - 0.01).max(0.01), wide: 0.0085, bend: 0.2 * lean, ink: mix(rgb(0x8b8456), rgb(0xb3a26c), r(9)), top: 1.0, form: Form::Ear });
            }
        }
        for k in 0..22 {
            let r = |j: i32| hash(k, j, 341);
            let a = (r(0) - 0.5) * 2.3;
            all.push(Blade { at: [0.5 + (r(1) - 0.5) * 0.4, 0.985 - 0.05 * r(2)], dir: rise(a), long: 0.12 + 0.12 * r(3), wide: 0.014 + 0.008 * r(4), bend: a * 0.25, ink: mix(rgb(0x37502b), rgb(0x5c7a3c), r(5)), top: 0.4 + 0.5 * r(6), form: Form::Leaf });
        }
        // Жёлтые головки сурепки и лютика среди стеблей.
        for k in 0..5 {
            let r = |j: i32| hash(k, j, 342);
            let at = [0.5 + (r(0) - 0.5) * 0.7, 0.30 + 0.34 * r(1)];
            all.push(Blade { at: [at[0], at[1] + 0.01], dir: [0.0, 1.0], long: 0.97 - at[1], wide: 0.0035, bend: (r(2) - 0.5) * 0.2, ink: rgb(0x6f8f3a), top: 0.5, form: Form::Stem });
            for i in 0..5 {
                all.push(Blade { at, dir: arrow((i as f32 + r(3)) / 5.0 * TAU), long: 0.021, wide: 0.0085, bend: 0.0, ink: mix(rgb(0xc9a81e), rgb(0xe0c93a), r(4)), top: 1.0, form: Form::Leaf });
            }
        }
        Meadow::new(48, all, false)
    });
    let Some(Hit { b, t, w }) = m.at(u, v) else { return void(0x5f7f2e) };
    // Сверху стебель желтеет, посередине жилка.
    let c = if b.form == Form::Leaf && b.top == 1.0 { b.ink } else { mix(b.ink, rgb(0xa9b254), 0.30 * t * t) };
    let vein = 1.0 - 0.22 * step(0.22, 0.0, w.abs());
    let deep = 0.62 + 0.38 * step(0.0, 0.35, 1.0 - v) + 0.18 * (b.top - 0.5);
    px(mul(c, vein * (0.96 + 0.14 * w) * deep), (1.0 - w * w) * 0.006, 0.7)
}

/// Ветка: прутья веером из середины, на них листья с зубчатым краем и жилками.
pub fn sprig(u: f32, v: f32) -> Px {
    static ALL: OnceLock<Meadow> = OnceLock::new();
    let m = ALL.get_or_init(|| {
        let mut all = vec![];
        // Прутики ветвятся как попало, а не звездой из середины: иначе крона складывается из одинаковых розеток.
        for k in 0..9 {
            let r = |j: i32| hash(k, j, 350);
            let (a, far) = (r(0) * TAU, 0.22 * r(1));
            let at = [0.5 + far * a.cos(), 0.5 + far * a.sin()];
            all.push(Blade { at, dir: arrow(a + (r(2) - 0.5) * 2.4), long: 0.16 + 0.10 * r(3), wide: 0.0040, bend: (r(4) - 0.5) * 0.6, ink: rgb(0x4a3a29), top: 0.3, form: Form::Stem });
        }
        // Листья гроздьями, к краю реже: край рваный, внутри просветы.
        for k in 0..430 {
            let q = |i: i32| hash(k, i, 351);
            let bunch = |i: i32| hash(k % 23, i, 352);
            let (a, far) = (bunch(0) * TAU, 0.36 * bunch(1).sqrt());
            let (b, off) = (q(0) * TAU, 0.105 * q(1).sqrt());
            let at = [0.5 + far * a.cos() + off * b.cos(), 0.5 + far * a.sin() + off * b.sin()];
            let c = mix(rgb(0x426420), rgb(0x86a340), q(2));
            let c = if q(3) > 0.975 { mix(c, rgb(0xb3a546), 0.6) } else { c };
            all.push(Blade { at: at.map(|v| v.clamp(0.05, 0.95)), dir: arrow(b + (q(4) - 0.5) * 2.6), long: 0.036 + 0.018 * q(5), wide: 0.0090 + 0.0045 * q(6), bend: (q(7) - 0.5) * 0.5, ink: mul(c, 0.80 + 0.30 * bunch(2)), top: 0.4 + 0.6 * q(8), form: Form::Saw });
        }
        Meadow::new(40, all, false)
    });
    let Some(Hit { b, t, w }) = m.at(u, v) else { return void(0x47622a) };
    if b.form == Form::Stem {
        return px(mul(b.ink, 0.75 + 0.35 * w), 0.004, 0.95);
    }
    // Главная жилка и боковые наискосок.
    let rib = step(0.10, 0.02, w.abs()).max(0.6 * step(0.16, 0.05, ((t * 9.0 - w.abs() * 2.4).rem_euclid(1.0) - 0.5).abs()));
    px(mul(b.ink, (0.80 + 0.22 * b.top) * (1.0 + 0.10 * w) * (1.0 - 0.16 * rib)), 0.010 * b.top + (1.0 - w * w) * 0.005 - rib * 0.0015, 0.62)
}

/// Чья крона.
#[derive(Clone, Copy, PartialEq)]
pub enum Crown {
    Leaves,
    Pine,
    /// Стриженая изгородь: просветов нет.
    Hedge,
}
/// Сплошная листва куба и живой изгороди: листья внахлёст, в глубине темно.
pub fn crown(u: f32, v: f32, kind: Crown) -> Px {
    static ALL: [OnceLock<Meadow>; 3] = [const { OnceLock::new() }; 3];
    let (a, b) = match kind {
        // Вдали листва того же цвета, что ветки вблизи с их просветами и тенью.
        Crown::Leaves => (rgb(0x354919), rgb(0x768133)),
        Crown::Pine => (rgb(0x213a27), rgb(0x4d7048)),
        Crown::Hedge => (rgb(0x2c4322), rgb(0x587539)),
    };
    let m = ALL[kind as usize].get_or_init(|| {
        let all = (0..[4600, 9500, 8200][kind as usize])
            .map(|k| {
                let r = |j: i32| hash(k, j, 360 + kind as u32 * 7);
                let (long, wide, form) = match kind {
                    Crown::Pine => (0.034 + 0.022 * r(3), 0.0026, Form::Stem),
                    Crown::Leaves => (0.022 + 0.014 * r(3), 0.0062 + 0.003 * r(4), Form::Saw),
                    Crown::Hedge => (0.016 + 0.010 * r(3), 0.0046 + 0.002 * r(4), Form::Leaf),
                };
                Blade { at: [r(0), r(1)], dir: arrow(r(2) * TAU), long, wide, bend: (r(7) - 0.5) * 0.6, ink: mix(a, b, r(5) * 0.75 + 0.2 * r(6)), top: r(6), form }
            })
            .collect();
        Meadow::new(96, all, true)
    });
    let holes = kind != Crown::Hedge;
    let deep = fbm(u, v, 9, 2, 366);
    let mut p = Px { a: if holes { 0.0 } else { 1.0 }, ..px(mul(a, 0.42), 0.0, 0.95) };
    if let Some(Hit { b, t, w }) = m.at(u, v) {
        let rib = step(0.12, 0.03, w.abs());
        p = px(mul(b.ink, (0.52 + 0.66 * b.top) * (0.80 + 0.5 * deep) * (1.0 + 0.10 * w) * (0.9 + 0.12 * t) * (1.0 - 0.14 * rib)), b.top * 0.022 + (1.0 - w * w) * 0.004, 0.7);
        if holes && b.top < 0.30 * deep {
            p.a = 0.0;
        }
    }
    p
}

/// Лапа ели: стержни и отдельные иглы.
pub fn twig(u: f32, v: f32) -> Px {
    let mut p = void(0x27412b);
    for k in 0..7 {
        let r = |j: i32| hash(k, j, 370);
        let side = k as f32 - 3.0;
        let (sin, cos) = (side * 0.35 + (r(0) - 0.5) * 0.16).sin_cos();
        let (x, y) = (u - 0.5, v - 0.04);
        let along = x * sin + y * cos;
        let off = x * cos - y * sin - (r(2) - 0.5) * 0.12 * along * along;
        let long = 0.94 - 0.085 * side.abs();
        if !(0.0..long).contains(&along) {
            continue;
        }
        let t = along / long;
        let x = along * 78.0 - off.abs() * 40.0 + r(1) + 20.0;
        let (i, f) = (x.floor() as i32, (x.fract() - 0.5).abs());
        let own = hash(i, k * 2 + i32::from(off > 0.0), 371);
        let q = off.abs() / ((0.074 * (1.0 - t).powf(0.45) + 0.012) * (0.7 + 0.45 * own));
        if off.abs() < 0.0045 * (1.2 - t) {
            p = px(mul(rgb(0x4a3828), 0.8 + 0.4 * own), 0.008, 0.95);
        } else if q < 1.0 && f < 0.34 * (1.0 - q * q * 0.8) {
            let c = mix(rgb(0x223c28), rgb(0x587c52), 0.25 + 0.45 * t + 0.4 * (own - 0.5));
            p = px(mul(c, (0.62 + 0.45 * q) * (1.15 - f)), 0.008 * (1.0 - q), 0.6);
        }
    }
    p
}

/// Кустики клумбы: листья понизу, венчики с лепестками на разной высоте.
pub fn bloom(u: f32, v: f32) -> Px {
    const HEADS: i32 = 18;
    static ALL: OnceLock<Meadow> = OnceLock::new();
    // Место венчика, его размер, цвет и поворот.
    let head = |k: i32| {
        let r = |j: i32| hash(k, j, 380);
        ([0.09 + 0.82 * r(0), 0.56 - 0.44 * r(1)], 0.050 + 0.024 * r(2), r(3), r(4))
    };
    let m = ALL.get_or_init(|| {
        let mut all = vec![];
        for k in 0..HEADS {
            let (c, ..) = head(k);
            let (tall, lean) = (1.0 - c[1], (hash(k, 9, 380) - 0.5) * 0.1);
            // Стебель загибается к венчику: корень сдвинут на столько же назад.
            all.push(Blade { at: [c[0] - lean, 1.0], dir: [0.0, -1.0], long: tall, wide: 0.006, bend: lean / tall, ink: rgb(0x55753a), top: 0.3, form: Form::Stem });
            for j in 0..7 {
                let q = |i: i32| hash(k * 8 + j, i, 381);
                let (t, side) = (0.05 + 0.62 * q(0), if j % 2 == 0 { 1.0 } else { -1.0 });
                all.push(Blade { at: [c[0] - lean + lean * t * t, 1.0 - tall * t], dir: rise(side * (0.55 + 0.6 * q(1))), long: 0.09 + 0.08 * q(2), wide: 0.013 + 0.010 * q(3), bend: side * 0.35, ink: mix(rgb(0x3d5a2a), rgb(0x6d8c45), q(4)), top: 0.35 + 0.5 * q(5), form: Form::Leaf });
            }
        }
        Meadow::new(40, all, false)
    });
    let mut p = void(0x47602f);
    if let Some(Hit { b, t, w }) = m.at(u, v) {
        p = px(mul(b.ink, (0.66 + 0.4 * b.top) * (1.0 + 0.1 * w) * (0.9 + 0.15 * t) * (1.0 - 0.15 * step(0.12, 0.02, w.abs()))), (1.0 - w * w) * 0.005, 0.7);
    }
    for k in 0..HEADS {
        let (c, r, hue, turn) = head(k);
        let (x, y) = (u - c[0], (v - c[1]) * 1.25);
        let d = (x * x + y * y).sqrt() / r;
        if d > 1.0 {
            continue;
        }
        // Восемь лепестков с зазорами между ними.
        let f = ((y.atan2(x) / TAU * 8.0 + turn).rem_euclid(1.0) - 0.5).abs() * 2.0;
        if d < 0.26 {
            p = px(mul(rgb(0xb98a2c), 0.6 + 0.6 * noise(u, v, 300, 300, 382)), 0.010, 0.9);
        } else if d < 1.0 - 0.45 * f * f {
            let c = [rgb(0xb0453f), rgb(0xd9d2c0), rgb(0xa8558a), rgb(0xc98a35)][(hue * 3.99) as usize];
            p = px(mul(c, (0.70 + 0.34 * d) * (1.0 - 0.35 * step(0.75, 1.0, f))), 0.006 + 0.004 * d, 0.75);
        }
    }
    p
}

/// Посев: солома, узкие листья, колосья с зерном.
pub fn crop(u: f32, v: f32) -> Px {
    static ALL: OnceLock<Meadow> = OnceLock::new();
    let m = ALL.get_or_init(|| {
        let mut all = vec![];
        for k in 0..56 {
            let r = |j: i32| hash(k, j, 390);
            let (tall, lean) = (0.5 + 0.38 * r(1), (r(2) - 0.5) * 0.22);
            let x = 0.03 + 0.94 * r(0);
            all.push(Blade { at: [x, 1.0], dir: [0.0, -1.0], long: tall, wide: 0.0058, bend: lean, ink: mix(rgb(0x7d7c3c), rgb(0xc3a75a), r(3)), top: 0.4 + 0.3 * r(4), form: Form::Stem });
            all.push(Blade { at: [x + lean * tall * 0.96, 1.0 - tall * 0.98], dir: rise(lean * 2.0), long: (0.10 + 0.05 * r(5)).min(0.99 - tall), wide: 0.013, bend: 0.4 * lean, ink: mix(rgb(0xb0964c), rgb(0xd0b46a), r(6)), top: 0.8 + 0.2 * r(4), form: Form::Ear });
            for j in 0..3 {
                let q = |i: i32| hash(k * 4 + j, i, 391);
                let (side, t) = (if q(0) > 0.5 { 1.0 } else { -1.0 }, 0.12 + 0.5 * q(1));
                all.push(Blade { at: [x + lean * tall * t * t, 1.0 - tall * t], dir: rise(side * (0.35 + 0.4 * q(2))), long: 0.14 + 0.12 * q(3), wide: 0.008, bend: side * 0.8, ink: mix(rgb(0x6c7a36), rgb(0xb39d58), q(4)), top: q(5) * 0.6, form: Form::Leaf });
            }
        }
        Meadow::new(40, all, false)
    });
    let Some(Hit { b, t, w }) = m.at(u, v) else { return void(0x9b8a45) };
    let grain = if b.form == Form::Ear { 0.75 + 0.35 * (t * 16.0 * PI).sin().abs() } else { 1.0 };
    px(mul(b.ink, (0.62 + 0.45 * b.top) * (1.0 + 0.16 * w) * (0.55 + 0.45 * step(0.0, 0.4, 1.0 - v)) * grain), (1.0 - w * w) * 0.006, 0.8)
}

/// Тонкие царапины во все стороны, чаще вдоль U: 0..1.
pub fn scratch(u: f32, v: f32) -> f32 {
    static ALL: OnceLock<Meadow> = OnceLock::new();
    let m = ALL.get_or_init(|| {
        let all = (0..150)
            .map(|k| {
                let r = |j: i32| hash(k, j, 430);
                let a = (r(2) - 0.5) * 1.1 + if r(3) > 0.8 { PI / 2.0 } else { 0.0 };
                Blade { at: [r(0), r(1)], dir: arrow(a), long: 0.02 + 0.16 * r(4) * r(4), wide: 0.0011 + 0.0008 * r(5), bend: (r(6) - 0.5) * 0.3, ink: [0.0; 3], top: r(7), form: Form::Leaf }
            })
            .collect();
        Meadow::new(48, all, true)
    });
    m.at(u, v).map_or(0.0, |h| (1.0 - h.w * h.w) * (0.35 + 0.65 * h.b.top))
}
