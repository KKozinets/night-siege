//! Рельеф города поверх блоков: ровные скаты вместо лесенок, прямая кромка улиц, тонкие плиты балконов и карнизов.
//! Отделка стен — пояса, наличники, водостоки — в `trim`.
//!
//! Мир и столкновения остаются из блоков. Что рисовать в клетке, решают только блоки вокруг неё и её координаты,
//! поэтому соседние чанки сходятся, а разбитый блок забирает свой рельеф с собой.
//!
//! Земля гладкая: высоты углов её клеток считает `world::ground`, тем же числом сдвинуты ноги и вещи на ней.
//! Граница двух грунтов неровная, её рисует шейдер по доле второго грунта в углах клетки.
//!
//! `Shell` заранее отмечает клетки, которые куб занимает не целиком: их рисует этот модуль, а соседи показывают свои грани.
use crate::blocks::*;
use crate::mesher::{Buf, ChunkMesh, Detail, Light, PAD, Region, S, W, at, lid, trunk};
use std::collections::{HashMap, HashSet};
use world::ground::{self, Corner};
use world::*;

/// Долей в блоке: углы лежат на общей сетке, поэтому между соседями нет щелей.
pub(crate) const Q: i32 = 64;
/// Толщина кровли.
const THICK: i32 = 14;
/// На столько блоков от излома выпрямляется кромка двух покрытий.
const EASE: i32 = 6;

/// Чем занята клетка, если не целым кубом.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Plain,
    /// Кровля ската.
    Slope,
    /// Скат лежит на стене, под ним сплошная кладка.
    SlopeOnWall,
    /// Плита балкона или козырька.
    Slab,
    /// Дно застеклённого балкона и эркера.
    Base,
    Cornice,
    /// Козырёк над входом во двор.
    Hood,
    /// Куча обломков.
    Heap,
    /// Стриженый куст: покатый верх и скруглённые углы.
    Bush,
    /// Мостки над водой: настил на сваях.
    Deck,
    /// Угол дома со снятой фаской.
    Bevel,
    /// Край моста, который идёт наискосок.
    Brink,
    /// Окно в скате.
    Hatch,
    /// Перила балкона.
    Rail,
    /// Земля, которую рисует рельеф: склон, кромка другого покрытия или граница двух грунтов.
    Edge,
    /// Кровля купола или шатра: их рисует крест на вершине.
    Dome,
    /// Краска разметки: рисуется полосой поверх асфальта или газона.
    Paint,
}
impl Kind {
    pub fn slope(self) -> bool {
        matches!(self, Kind::Slope | Kind::SlopeOnWall)
    }
    pub fn shelf(self) -> bool {
        matches!(self, Kind::Slab | Kind::Base | Kind::Cornice | Kind::Hood | Kind::Heap | Kind::Bush | Kind::Deck)
    }
}

/// Скат в клетке: высота кровли над дном клетки в девяти точках (углы, середины сторон, середина), в долях блока.
type Heights = [i32; 9];

/// Разметка столба чанков: особые клетки и формы скатов.
pub struct Shell {
    x: i32,
    z: i32,
    kind: Vec<Kind>,
    /// Особые клетки по порядку, вместе с рядом клеток за краем столба.
    list: Vec<Cell>,
    roof: HashMap<Cell, Heights>,
    /// Купола: клетка креста и луковица это или шатёр.
    domes: Vec<(Cell, bool)>,
    /// Клетки земли с наклоном: высоты четырёх углов.
    land: HashMap<Cell, [Corner; 4]>,
    /// Пустые клетки, куда заходит край моста.
    over: Vec<Cell>,
    /// Склоны дали крупными кусками и клетки, которые они закрыли.
    sheets: Vec<Bank>,
    under: HashSet<Cell>,
}
/// Кусок склона вместо n×n клеток: углы (0,0), (1,0), (1,1), (0,1).
struct Bank {
    /// Клетки, в чьих углах лежат углы куска, и сами углы: высота в мире и наклон.
    at: [Cell; 4],
    h: [Corner; 4],
    n: i32,
    layer: L,
    /// Стороны по порядку углов, где соседние клетки отходят от прямой: там нужна юбка, иначе в щель видно небо.
    loose: [bool; 4],
}
/// Сторона куска и на сколько земля внутри может от него отойти, м. С сотни метров это меньше двух точек экрана.
const BANKS: [(i32, f32); 2] = [(4, 0.35), (2, 0.2)];

pub(crate) fn up(c: Cell, n: i32) -> Cell {
    [c[0], c[1] + n, c[2]]
}
pub(crate) fn far(c: Cell, d: Cell, n: i32) -> Cell {
    [c[0] + d[0] * n, c[1] + d[1] * n, c[2] + d[2] * n]
}
/// Стороны по горизонтали, номера те же, что у граней.
pub(crate) const SIDES: [usize; 4] = [0, 1, 4, 5];
/// Стороны поперёк данной.
pub(crate) fn across(d: Cell) -> [Cell; 2] {
    [[d[2], 0, d[0]], [-d[2], 0, -d[0]]]
}

// ---------- Скаты ----------

/// Из чего бывают скаты. Голубая и зелёная штукатурка — купола и кровли церквей.
fn tiles(b: B) -> bool {
    matches!(b, B::RoofR | B::Roof | B::Metal | B::WoodD | B::StuccoB | B::StuccoG)
}
/// Верх кровли: над клеткой пусто. Пол чердака из того же материала — не кровля: она выше.
fn top(r: &Region, c: Cell, b: B) -> bool {
    r.get(c) == b && !full(r.get(up(c, 1))) && !(2..=12).any(|h| r.get(up(c, h)) == b)
}
/// На сколько выше или ниже кровля в соседнем столбце. None — её там нет.
fn step(r: &Region, c: Cell, b: B, d: Cell) -> Option<i32> {
    let n = add(c, d);
    [0, 1, -1, 2, -2].into_iter().find(|&s| top(r, up(n, s), b))
}
/// То же, но ступень в два блока считается скатом, только если с другой стороны он продолжается: у зубьев цеха там отвесное окно.
fn rise(r: &Region, c: Cell, b: B, d: Cell) -> Option<i32> {
    let s = step(r, c, b, d)?;
    if s.abs() < 2 {
        return Some(s);
    }
    match step(r, c, b, [-d[0], 0, -d[2]]) {
        Some(o) => (o * s < 0 || s == -2 && o == -2).then_some(s),
        None => (s > 0).then_some(s),
    }
}
/// Кровля поднимается с одной стороны и опускается с другой.
fn steep(r: &Region, c: Cell, b: B) -> bool {
    [[1, 0, 0], [0, 0, 1]].into_iter().any(|d| {
        let run = |s: i32| {
            let d = [d[0] * s, 0, d[2] * s];
            (0..3).map(|n| step(r, far(c, d, n), b, d)).find(|v| *v != Some(0)).flatten()
        };
        matches!((run(1), run(-1)), (Some(a), Some(b)) if a * b < 0)
    })
}
/// Короткий навес: в поперечнике одна ступень, с обеих сторон край, под нижним рядом пусто.
fn awning(r: &Region, c: Cell, b: B) -> bool {
    [[1, 0, 0], [0, 0, 1]].into_iter().any(|d| {
        // Сколько клеток до первой ступени или края в эту сторону и что там.
        let walk = |from: Cell, s: i32| {
            let d = [d[0] * s, 0, d[2] * s];
            let n = (0..4).find(|&n| step(r, far(from, d, n), b, d) != Some(0))?;
            Some((far(from, d, n), step(r, far(from, d, n), b, d)))
        };
        let (Some((p, a)), Some((q, z))) = (walk(c, 1), walk(c, -1)) else { return false };
        // Нижний ряд: его дальний край и сторона подъёма.
        let low = match (a, z) {
            (Some(1), None) => q,
            (None, Some(1)) => p,
            (Some(-1), None) => match walk(up(add(p, d), -1), 1) {
                Some((e, None)) => e,
                _ => return false,
            },
            (None, Some(-1)) => match walk(up(far(q, d, -1), -1), -1) {
                Some((e, None)) => e,
                _ => return false,
            },
            _ => return false,
        };
        let below = up(low, -1);
        !full(r.get(below)) || r.get(below) == B::Log
    })
}
/// Клетка принадлежит скату: рядом есть подъём или спуск, и он не случайный. Угол вальмы видит скат только через клетку.
fn sloped(r: &Region, c: Cell) -> bool {
    let b = r.get(c);
    if !tiles(b) || !top(r, c, b) {
        return false;
    }
    let (mut near, mut steps) = (false, steep(r, c, b) || awning(r, c, b));
    let mut look = |c: Cell, reach: i32| {
        let mut found = [None; 9];
        for (k, f) in found.iter_mut().enumerate() {
            let d = [k as i32 % 3 - 1, 0, k as i32 / 3 - 1];
            if k != 4 && let Some(s) = step(r, c, b, d) {
                near |= s != 0;
                let n = up(add(c, d), s);
                steps = steps || steep(r, n, b) || reach == 0 && awning(r, n, b);
                *f = Some(n);
            }
        }
        found
    };
    let around = look(c, 0);
    for k in [0, 2, 6, 8] {
        if let Some(n) = around[k] {
            look(n, 1);
        }
    }
    near && steps
}

/// Высоты ската. Высота в углу зависит только от кровли вокруг него, поэтому у соседних клеток она одна.
/// Между углами скат ровный, а конёк и ендова в одну клетку проходят через её середину.
fn heights(r: &Region, c: Cell) -> Heights {
    let b = r.get(c);
    // Кровля в соседнем столбце относительно этой клетки.
    let hop = |s: i32, at: Cell, d: Cell| rise(r, up(add(c, at), s), b, d).map(|t| s + t);
    // Скат за краем кровли продолжается так же, как шёл. d — в сторону края.
    let past = |s: i32, at: Cell, d: Cell| {
        let back = [-d[0], 0, -d[2]];
        let next = |s: i32, n: i32| {
            let p = up(add(c, far(at, back, n)), s);
            if d[0] == 0 || d[2] == 0 {
                return rise(r, p, b, back);
            }
            let by = |e: Cell, f: Cell| rise(r, p, b, e).and_then(|t| rise(r, up(add(p, e), t), b, f).map(|u| t + u));
            by([back[0], 0, 0], [0, 0, back[2]]).or_else(|| by([0, 0, back[2]], [back[0], 0, 0]))
        };
        s + match next(s, 0) {
            // Две клетки на ступень: у края либо вся ступень, либо её половина.
            Some(0) => next(s, 1).map_or(0, |t| -t.signum()),
            Some(t) if next(s + t, 1) == Some(0) && next(s + t, 2).is_some_and(|u| u * t > 0) => 0,
            Some(t) => -t.signum(),
            None => 0,
        }
    };
    let corner = |x: i32, z: i32| -> i32 {
        let (dx, dz) = ([x, 0, 0], [0, 0, z]);
        let (a, e) = (hop(0, [0; 3], dx), hop(0, [0; 3], dz));
        let q = a.and_then(|s| hop(s, dx, dz)).or_else(|| e.and_then(|s| hop(s, dz, dx)));
        let mut all = vec![0];
        all.extend([a, e, q].into_iter().flatten());
        // Соседа с одной стороны может не быть, а клетка за углом есть: тогда край считаем от обеих.
        let zero = [0; 3];
        if a.is_none() {
            all.push(past(0, zero, dx));
            if let Some(s) = q {
                all.push(past(s, [x, 0, z], [0, 0, -z]));
            }
        }
        if e.is_none() {
            all.push(past(0, zero, dz));
            if let Some(s) = q {
                all.push(past(s, [x, 0, z], [-x, 0, 0]));
            }
        }
        if q.is_none() {
            if let Some(s) = a {
                all.push(past(s, dx, dz));
            }
            if let Some(s) = e {
                all.push(past(s, dz, dx));
            }
            if a.is_none() && e.is_none() {
                all.push(past(0, zero, [x, 0, z]));
            }
        }
        let (lo, hi) = (all.iter().min().copied().unwrap_or(0), all.iter().max().copied().unwrap_or(0));
        Q + (lo + hi) * Q / 2
    };
    let v = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)];
    // Середина стороны между двумя углами: через неё проходит конёк, если обе клетки выше или ниже углов.
    let side = |d: Cell, p: i32, q: i32| {
        let own = match hop(0, [0; 3], d) {
            Some(s) => Q + s * Q / 2,
            // На краю кровли излом бывает только у конька и ендовы: кровля в обе стороны идёт вниз или в обе вверх.
            None => match across(d).map(|e| hop(0, [0; 3], e)) {
                [Some(a), Some(b)] if a * b > 0 => Q + past(0, [0; 3], d) * Q / 2,
                _ => return (p + q) / 2,
            },
        };
        if own > p.max(q) || own < p.min(q) { own } else { (p + q) / 2 }
    };
    let (n, e, s, w) = (side([0, 0, -1], v[0], v[1]), side([1, 0, 0], v[1], v[2]), side([0, 0, 1], v[2], v[3]), side([-1, 0, 0], v[3], v[0]));
    let (lo, hi) = (v.iter().min().copied().unwrap_or(Q), v.iter().max().copied().unwrap_or(Q));
    let mid = if Q > hi || Q < lo {
        Q
    } else if (v[0] - v[2]).abs() >= (v[1] - v[3]).abs() {
        // Ребро вальмы и ендова идут по той диагонали, вдоль которой высота меняется.
        (v[0] + v[2]) / 2
    } else {
        (v[1] + v[3]) / 2
    };
    [v[0], n, v[1], w, mid, e, v[3], s, v[2]]
}

/// Окно в скате: стекло на месте кровли, выше и ниже по скату она продолжается. Даёт сторону подъёма.
fn hatch(r: &Region, c: Cell) -> Option<Cell> {
    if r.get(c) != B::Glass || full(r.get(up(c, 1))) || full(r.get(up(c, -1))) {
        return None;
    }
    SIDES.into_iter().map(|d| DIRS[d]).find(|d| {
        let b = r.get(add(up(c, 1), *d));
        tiles(b) && top(r, add(up(c, 1), *d), b) && top(r, [c[0] - d[0], c[1] - 1, c[2] - d[2]], b)
    })
}

// ---------- Плиты ----------

/// Плита, которая держится за стену и выступает не дальше двух блоков.
fn ledge(r: &Region, c: Cell) -> Kind {
    let b = r.get(c);
    let low = r.get(up(c, -1));
    if c[1] % FLOOR != 0 || c[1] <= G || !full(b) || b.floor() || matches!(b, B::Log | B::Hedge) || full(low) || low == B::Water {
        return Kind::Plain;
    }
    let above = r.get(up(c, 1));
    let wall = |c: Cell| {
        let (b, low) = (r.get(c), r.get(up(c, -1)));
        full(b) && (full(low) || pane(low) || is_door(low))
    };
    // Ряд, у которого оба конца упираются в кладку, — это перемычка над окном или проломом, а не плита.
    let end = |e: Cell| (1..=8).map(|n| far(c, e, n)).find(|n| !full(r.get(*n)) || wall(*n)).is_some_and(wall);
    if [[1, 0, 0], [0, 0, 1]].into_iter().any(|e| end(e) && end([-e[0], 0, -e[2]])) {
        return Kind::Plain;
    }
    for d in SIDES.map(|d| DIRS[d]) {
        let out = |n: i32| far(c, d, n);
        let deep = if wall(out(-1)) {
            1
        } else if full(r.get(out(-1))) && !full(r.get(up(out(-1), -1))) && wall(out(-2)) {
            2
        } else {
            continue;
        };
        let reach = (1..=2).find(|&n| !full(r.get(out(n)))).unwrap_or(3) + deep - 1;
        if reach > 2 || full(r.get(up(out(1), 1))) {
            continue;
        }
        if full(above) {
            // Под стеной с окном: дно эркера или лоджии. Крайние столбцы у них глухие, поэтому смотрим и на соседей.
            let glazed = |c: Cell| pane(r.get(up(c, 2)));
            if glazed(c) || across(d).iter().any(|s| (1..=2).any(|n| glazed(far(c, *s, n)) && full(r.get(far(c, *s, n))))) {
                return Kind::Base;
            }
            continue;
        }
        // Над стеной парапет, а не ещё один этаж: это карниз.
        let crown = |c: Cell| full(r.get(up(c, 1))) && !full(r.get(up(c, 2))) && !pane(r.get(up(c, 2)));
        if deep == 1 && c[1] > G + FLOOR && (crown(out(-1)) || across(d).iter().any(|s| crown(add(out(-1), *s)))) {
            return Kind::Cornice;
        }
        return Kind::Slab;
    }
    Kind::Plain
}
/// Тонкая плита вместо куба: балкон, козырёк, карниз. Угол карниза стены не касается, он продолжает карниз двух сторон.
fn shelf(r: &Region, c: Cell) -> Kind {
    let b = r.get(c);
    let (above, below) = (full(r.get(up(c, 1))), full(r.get(up(c, -1))));
    if matches!(b, B::Metal | B::WoodD) && !above && !below && SIDES.iter().any(|d| full(r.get(add(c, DIRS[*d]))) && is_door(r.get(up(add(c, DIRS[*d]), -1)))) {
        return Kind::Hood;
    }
    let kind = ledge(r, c);
    if kind != Kind::Plain || c[1] % FLOOR != 0 || c[1] <= G || !full(b) || full(r.get(up(c, -1))) {
        return kind;
    }
    let turn = !full(r.get(up(c, 1)))
        && SIDES.map(|d| DIRS[d]).into_iter().any(|d| {
            let n = add(c, d);
            r.get(n) == b && !full(r.get(up(n, -1))) && !full(r.get(up(n, 1))) && ledge(r, n) == Kind::Cornice
        });
    if turn { Kind::Cornice } else { Kind::Plain }
}

// ---------- Купола ----------

/// Слои кровли под крестом сверху вниз: полуширина каждого.
const ONION: [i32; 7] = [0, 0, 1, 2, 3, 3, 3];
const TENT: [i32; 5] = [0, 0, 1, 1, 2];

/// Клетки кровли под крестом, если она цела. Луковица полая и без углов, шатёр сплошной.
fn dome(r: &Region, c: Cell) -> Option<(bool, Vec<Cell>)> {
    if r.get(c) != B::Cross {
        return None;
    }
    let b = r.get(up(c, -1));
    let whole = |onion: bool| {
        let mut all = vec![];
        for (i, &k) in if onion { &ONION[..] } else { &TENT[..] }.iter().enumerate() {
            for a in -k..=k {
                for e in -k..=k {
                    let far = a.abs() + e.abs();
                    let skin = a.abs() == k || e.abs() == k || far == k + 1;
                    if !onion || skin && !(far > k + 1 && k > 1) {
                        all.push([c[0] + a, c[1] - 1 - i as i32, c[2] + e]);
                    }
                }
            }
        }
        all.iter().all(|c| r.get(*c) == b).then_some((onion, all))
    };
    if !tiles(b) { None } else { whole(true).or_else(|| whole(false)) }
}

// ---------- Земля ----------

/// Покрытие, у которого есть кромка. Разметка — тот же асфальт или газон.
fn cover(r: &Region, c: Cell) -> Option<B> {
    let own = match r.get(c) {
        B::Mark => B::Asphalt,
        B::Chalk => B::Grass,
        // Бетон — покрытие только рядом с дорогой: разделительная полоса и край моста.
        B::Concrete if SIDES.iter().any(|d| (1..3).any(|n| matches!(r.get(far(c, DIRS[*d], n)), B::Asphalt | B::Mark | B::Walk))) => B::Concrete,
        b @ (B::Asphalt | B::Walk | B::Paver | B::Granite | B::Grass | B::Dirt | B::Gravel | B::Sand | B::Moss | B::Snow) => b,
        _ => return None,
    };
    let above = up(c, 1);
    (!full(r.get(above)) || trunk(r, above)).then_some(own)
}
/// Покрытие в столбце, даже если оно на ступень выше или ниже.
fn seen(r: &Region, c: Cell) -> Option<B> {
    cover(r, c).or_else(|| cover(r, up(c, -1))).or_else(|| cover(r, up(c, 1)))
}

/// Порядок покрытий от середины улицы к газону. Кромка двух покрытий делит все на «до» и «после»: бортовая полоса
/// в одну плитку срезается с обеих сторон, хотя за ней сразу третье покрытие. Все грунты по одну сторону.
fn rank(b: B) -> usize {
    [B::Asphalt, B::Walk, B::Paver, B::Granite, B::Concrete].iter().position(|x| *x == b).unwrap_or(5)
}
/// Граница этих покрытий неровная, без кромки: трава и земля, крошащийся край асфальта у гравия.
fn blends(a: B, b: B) -> bool {
    let earth = |b: B| rank(b) == 5;
    let worn = |a: B, b: B| a == B::Asphalt && earth(b) && b != B::Grass;
    a != b && (earth(a) && earth(b) || worn(a, b) || worn(b, a))
}
/// То же в соседнем столбце. Вровень с плиткой песок наносит на неё ветром, а у берега ступенью ниже кромка плитки ровная.
fn drifts(r: &Region, own: B, n: Cell) -> Option<B> {
    let by = seen(r, n)?;
    let tiled = |b: B| (1..5).contains(&rank(b));
    let sand = own == B::Sand && tiled(by) || by == B::Sand && tiled(own);
    (blends(own, by) || sand && cover(r, n).is_some()).then_some(by)
}
/// Второй грунт в клетке и его доля в углах (0,0), (1,0), (1,1), (0,1). В середине клетки всегда свой.
fn mixed(r: &Region, c: Cell) -> Option<(B, [f32; 4])> {
    let own = cover(r, c)?;
    let near: [Option<B>; 9] = std::array::from_fn(|k| seen(r, add(c, [k as i32 % 3 - 1, 0, k as i32 / 3 - 1])));
    // Соседи по стороне важнее угловых.
    let score = |b: B| (0..9).filter(|k| near[*k] == Some(b)).map(|k| 1 + k % 2).sum::<usize>();
    let by = (0..9).filter_map(|k| drifts(r, own, add(c, [k % 3 - 1, 0, k / 3 - 1]))).max_by_key(|b| (score(*b), *b))?;
    let part = [[0, 1, 3, 4], [1, 2, 4, 5], [4, 5, 7, 8], [3, 4, 6, 7]].map(|q| {
        let n = |b: B| q.iter().filter(|k| near[**k] == Some(b)).count() as f32;
        n(by) / (n(by) + n(own))
    });
    Some((by, part))
}

/// Срезанный угол покрытия: вершина угла, концы среза и чужое покрытие, которое его заменяет. Координаты клетки по X и Z.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bite {
    p: [f32; 2],
    a: [f32; 2],
    b: [f32; 2],
    by: B,
}
impl Bite {
    /// Расстояние от точки до среза: больше нуля — точка срезана.
    fn side(&self, q: [f32; 2]) -> f32 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let f = |q: [f32; 2]| (d[0] * (q[1] - self.a[1]) - d[1] * (q[0] - self.a[0])) / (d[0] * d[0] + d[1] * d[1]).sqrt();
        f(q) * f(self.p).signum()
    }
}

/// Выступающий угол кромки у клетки: вершина в её координатах, стороны, длина обеих и ступенька ли это.
struct Nook {
    p: [f32; 2],
    s: Cell,
    e: Cell,
    /// Сколько клеток от этой до угла.
    k: i32,
    la: i32,
    lb: i32,
    zig: bool,
}
/// Углы кромки, которая идёт вдоль стороны s клетки c. is — лежит ли клетка по эту сторону кромки или по ту.
fn nooks(c: Cell, s: Cell, is: &dyn Fn(Cell, bool) -> bool) -> Vec<Nook> {
    let mut out = vec![];
    for e in across(s) {
        let back = [-e[0], 0, -e[2]];
        let Some(k) = (1..=EASE).find(|&k| !(is(far(c, e, k), true) && is(add(far(c, e, k), s), false))) else { continue };
        // Угол выпуклый: дальше с трёх сторон чужое. Сам угол виден с двух сторон, берём его один раз.
        let last = far(c, e, k - 1);
        if !is(add(last, e), false) || !is(add(add(last, e), s), false) || k == 1 && s[0] == 0 {
            continue;
        }
        let run = |to: Cell, out: Cell| (1..12).find(|&n| !(is(far(last, to, n), true) && is(add(far(last, to, n), out), false))).unwrap_or(12);
        let inside = [-s[0], 0, -s[2]];
        let (la, lb) = (run(back, s), run(inside, e));
        // Короткая сторона ступени: на другом её конце кромка поворачивает обратно.
        let zig = |n: i32, to: Cell, out: Cell| n == 1 && is(add(last, to), true) && is(add(add(last, to), out), true);
        let zig = zig(la, back, s) || zig(lb, inside, e);
        let p = [0, 2].map(|i| 0.5 + (last[i] - c[i]) as f32 + (e[i] + s[i]) as f32 * 0.5);
        out.push(Nook { p, s, e, k, la, lb, zig });
    }
    out
}
impl Nook {
    /// Срез ступени: прямая через середины соседних ступеней. None — до этой клетки он не дошёл.
    fn cut(&self, by: B) -> Option<Bite> {
        let leg = |n: i32| (n as f32 / 2.0).min(EASE as f32);
        let (ta, tb, p) = (leg(self.la), leg(self.lb), self.p);
        let to = |d: Cell, t: f32| [p[0] - d[0] as f32 * t, p[1] - d[2] as f32 * t];
        (ta > (self.k - 1) as f32).then(|| Bite { p, a: to(self.e, ta), b: to(self.s, tb), by })
    }
    /// Дуга вместо настоящего угла, не шире most.
    fn arc(&self, most: f32, by: B) -> Vec<Bite> {
        let round = (self.la.min(self.lb) as f32 / 2.0).min(most);
        if round < 0.7 {
            return vec![];
        }
        let n = if round > 1.0 { 4 } else { 2 };
        let (p, s, e) = (self.p, self.s, self.e);
        let at = |k: i32| {
            let (u, v) = (k as f32 / n as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            [0, 2].map(|i| p[i / 2] + round * (s[i] as f32 * (v - 1.0) + e[i] as f32 * (u - 1.0)))
        };
        (0..n).map(|k| Bite { p, a: at(k), b: at(k + 1), by }).filter(|b| SQUARE.iter().any(|q| b.side(*q) > 1e-3)).collect()
    }
}

/// Срезы, которые проходят через клетку. Кромка улицы под углом идёт ступенями: один блок вбок на несколько вдоль.
/// Прямая через середины ступеней срезает каждый выступающий угол. Углы улиц и площадок скругляются.
fn bites(r: &Region, c: Cell) -> Vec<Bite> {
    let mut out = vec![];
    let Some(own) = cover(r, c) else { return out };
    for s in SIDES.map(|d| DIRS[d]) {
        let Some(by) = seen(r, add(c, s)).filter(|b| *b != own && drifts(r, own, add(c, s)).is_none()) else { continue };
        let line = rank(own).max(rank(by));
        // Лежит ли клетка по ту же сторону кромки, что и покрытие b.
        let is = |c: Cell, mine: bool| seen(r, c).is_some_and(|x| (rank(x) >= line) == (rank(if mine { own } else { by }) >= line));
        for n in nooks(c, s, &is) {
            if n.zig {
                out.extend(n.cut(by));
            } else {
                // У перекрёстка дуга широкая.
                let most = if [own, by].iter().any(|b| matches!(b, B::Granite | B::Concrete)) { 0.0 } else if own == B::Asphalt || by == B::Asphalt { 3.0 } else { 1.0 };
                out.extend(n.arc(most, by));
            }
        }
    }
    out
}

/// Край моста с перилами: по одну сторону настил, по другую вода или пустота.
fn span(r: &Region, c: Cell) -> Option<bool> {
    if cover(r, c).is_some() {
        Some(true)
    } else {
        (r.get(c) == B::Air && !full(r.get(up(c, -1)))).then_some(false)
    }
}
/// Срезы края моста в клетке настила или в пустой клетке рядом с ним. Перила стоят на самом краю,
/// поэтому за них не ступить, хотя настил и заходит на полклетки в пустоту.
fn brink(r: &Region, c: Cell) -> Vec<Bite> {
    let Some(own) = span(r, c) else { return vec![] };
    let railed = |c: Cell| fencing(r.get(up(c, 1))) && !full(r.get(up(c, -1)));
    let mut out = vec![];
    for s in SIDES.map(|d| DIRS[d]) {
        let n = add(c, s);
        if span(r, n) != Some(!own) || !railed(if own { c } else { n }) {
            continue;
        }
        let by = if own { B::Air } else { r.get(n) };
        out.extend(nooks(c, s, &|c, mine| span(r, c) == Some(mine == own)).iter().filter(|n| n.zig).filter_map(|n| n.cut(by)));
    }
    out
}

/// Часть выпуклого многоугольника с нужной стороны среза.
fn clip(poly: &[[f32; 2]], bite: &Bite, cut: bool) -> Vec<[f32; 2]> {
    let f = |q: [f32; 2]| if cut { bite.side(q) } else { -bite.side(q) };
    let mut out = vec![];
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (a, b) = (f(p), f(q));
        if a >= -1e-5 {
            out.push(p);
        }
        if a > 1e-5 && b < -1e-5 || a < -1e-5 && b > 1e-5 {
            let t = a / (a - b);
            out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }
    out
}

/// Высоты углов земли, если клетка не ровная.
fn slant(r: &Region, c: Cell) -> Option<[Corner; 4]> {
    let get = |c: Cell| r.get(c);
    if ground::level_around(&get, c) || !ground::top(&get, c) {
        return None;
    }
    let h = ground::corners(&get, c);
    h.iter().any(|h| *h != Corner::default()).then_some(h)
}
/// Высота и нормаль внутри клетки по её углам.
fn surface(h: &[Corner; 4], q: [f32; 2]) -> (f32, V3) {
    let w = [(1.0 - q[0]) * (1.0 - q[1]), q[0] * (1.0 - q[1]), q[0] * q[1], (1.0 - q[0]) * q[1]];
    let sum = |f: &dyn Fn(&Corner) -> f32| (0..4).map(|k| f(&h[k]) * w[k]).sum::<f32>();
    (sum(&|c| c.h), unit([-sum(&|c| c.lean[0]), 1.0, -sum(&|c| c.lean[1])]))
}

/// Фаска на углу дома, доли блока.
const CUT: i32 = 8;
/// Выступающий угол стены из панели, кирпича или бетона: две стороны, между которыми снята фаска.
/// У оштукатуренных углов русты, у деревянных доски, у столбов и проёмов угол остаётся.
fn beveled(r: &Region, c: Cell) -> Option<(usize, usize)> {
    if !matches!(r.get(c), B::Panel | B::PanelB | B::PanelT | B::Brick | B::BrickY | B::BrickW | B::Clinker) || !full(r.get(up(c, 1))) || !full(r.get(up(c, -1))) {
        return None;
    }
    let wall = |d: usize| (1..3).all(|n| full(r.get(far(c, DIRS[d], n))));
    let open = |d: usize| (1..4).all(|n| !full(r.get(far(c, DIRS[d], n)))) && !shaped(r.get(add(c, DIRS[d])));
    let side = |a: usize| [a, a ^ 1].into_iter().find(|&d| open(d) && wall(d ^ 1));
    let (a, b) = (side(0)?, side(4)?);
    // Косо за углом тоже улица, а не соседний дом впритык.
    (!full(r.get(add(add(c, DIRS[a]), DIRS[b]))) && indoors(add(c, DIRS[a]), &|c| r.get(c)).is_none()).then_some((a, b))
}

/// Обломки у пролома: щебень кучей поверх земли, а не насыпь.
fn rubble(r: &Region, c: Cell) -> bool {
    r.get(c) == B::Gravel && !full(r.get(up(c, 1))) && full(r.get(up(c, -1))) && SIDES.iter().filter(|d| full(r.get(add(c, DIRS[**d])))).count() < 2 && SIDES.iter().all(|d| r.get(add(c, DIRS[*d])) != B::Gravel)
}

/// Клетки одной полосы разметки. None — это не полоса: разметка стоянки или поля.
fn dash(r: &Region, c: Cell) -> Option<Vec<Cell>> {
    let mut all = vec![c];
    let mut i = 0;
    while i < all.len() {
        for k in 0..9 {
            let n = add(all[i], [k % 3 - 1, 0, k / 3 - 1]);
            if r.get(n) == B::Mark && !full(r.get(up(n, 1))) && !all.contains(&n) {
                all.push(n);
            }
        }
        i += 1;
        if all.len() > 6 {
            return None;
        }
    }
    all.sort_unstable();
    Some(all)
}

// ---------- Разметка столба ----------

impl Shell {
    /// Без особых клеток: одни кубы.
    pub fn empty(r: &Region) -> Self {
        Shell { x: r.x, z: r.z, kind: vec![Kind::Plain; (W * W * NY) as usize], list: vec![], roof: HashMap::new(), domes: vec![], land: HashMap::new(), over: vec![], sheets: vec![], under: HashSet::new() }
    }
    /// bevel — снимать ли фаски с углов домов: это видно только вблизи.
    pub fn new(r: &Region, bevel: bool) -> Self {
        let mut k = Shell::empty(r);
        for z in r.z - 1..=r.z + S {
            for x in r.x - 1..=r.x + S {
                for y in 1..NY - 2 {
                    let c = [x, y, z];
                    let b = r.get(c);
                    if b == B::Air || full(r.get(up(c, 1))) && full(r.get(up(c, -1))) && !(r.get(up(c, 1)) == B::Log && cover(r, c).is_some()) {
                        continue;
                    }
                    let kind = if b == B::Glass {
                        hatch(r, c).map_or(Kind::Plain, |_| Kind::Hatch)
                    } else if !full(b) {
                        Kind::Plain
                    } else if rubble(r, c) {
                        Kind::Heap
                    } else if b == B::Hedge {
                        Kind::Bush
                    } else if b == B::WoodD && r.get(up(c, -1)) == B::Water && !full(r.get(up(c, 1))) {
                        Kind::Deck
                    } else if bevel && beveled(r, c).is_some() {
                        Kind::Bevel
                    } else if cover(r, c).is_some() {
                        let tilt = slant(r, c);
                        let bent = tilt.is_some();
                        if let Some(h) = tilt {
                            k.land.insert(c, h);
                        }
                        if fencing(r.get(up(c, 1))) && !full(r.get(up(c, -1))) && !brink(r, c).is_empty() {
                            Kind::Brink
                        } else if bent || !r.coarse && mixed(r, c).is_some() || !bites(r, c).is_empty() {
                            Kind::Edge
                        } else if b == B::Chalk || b == B::Mark && dash(r, c).is_some() {
                            Kind::Paint
                        } else {
                            Kind::Plain
                        }
                    } else if sloped(r, c) {
                        k.roof.insert(c, heights(r, c));
                        if full(r.get(up(c, -1))) && !trunk(r, up(c, -1)) { Kind::SlopeOnWall } else { Kind::Slope }
                    } else {
                        shelf(r, c)
                    };
                    if kind != Kind::Plain {
                        k.set(c, kind);
                    }
                }
            }
        }
        for z in r.z - 4..r.z + S + 4 {
            for x in r.x - 4..r.x + S + 4 {
                for y in G + 8..NY - 1 {
                    let Some((onion, cells)) = dome(r, [x, y, z]) else { continue };
                    for c in cells {
                        if k.near(c) {
                            k.roof.remove(&c);
                            k.set(c, Kind::Dome);
                        }
                    }
                    if (r.x..r.x + S).contains(&x) && (r.z..r.z + S).contains(&z) {
                        k.domes.push(([x, y, z], onion));
                    }
                }
            }
        }
        for i in 0..k.list.len() {
            if k.of(k.list[i]) != Kind::Brink {
                continue;
            }
            for d in 0..9 {
                let c = add(k.list[i], [d % 3 - 1, 0, d / 3 - 1]);
                if r.get(c) == B::Air && !k.over.contains(&c) && !brink(r, c).is_empty() {
                    k.over.push(c);
                }
            }
        }
        // Перила переезжают на край плиты, на которой стоят.
        for i in 0..k.list.len() {
            let c = up(k.list[i], 1);
            if k.of(k.list[i]) == Kind::Slab && r.get(c) == B::Fence {
                k.set(c, Kind::Rail);
            }
        }
        if r.coarse {
            k.smooth(r);
        }
        k
    }
    /// Собрать склоны в крупные куски.
    fn smooth(&mut self, r: &Region) {
        let mut land: HashMap<(i32, i32), Vec<(Cell, [Corner; 4])>> = HashMap::new();
        for (c, h) in &self.land {
            if self.of(*c) == Kind::Edge && bites(r, *c).is_empty() {
                land.entry((c[0], c[2])).or_default().push((*c, h.map(|q| Corner { h: q.h + (c[1] + 1) as f32, ..q })));
            }
        }
        // Порядок в таблице случайный, а сетка должна выходить одна и та же.
        land.values_mut().for_each(|v| v.sort_unstable_by_key(|c| c.0));
        for (n, most) in BANKS {
            for (x, z) in (0..(S / n) * (S / n)).map(|i| (r.x + i % (S / n) * n, r.z + i / (S / n) * n)) {
                for first in land.get(&(x, z)).cloned().unwrap_or_default() {
                    if let Some((b, cells)) = self.bank(r, &land, first, n, most) {
                        self.under.extend(cells);
                        self.sheets.push(b);
                    }
                }
            }
        }
    }
    fn bank(&self, r: &Region, land: &HashMap<(i32, i32), Vec<(Cell, [Corner; 4])>>, first: (Cell, [Corner; 4]), n: i32, most: f32) -> Option<(Bank, Vec<Cell>)> {
        let at = |i: i32, j: i32| (j * n + i) as usize;
        let layer = carpet(r, first.0, r.get(first.0));
        let mut all: Vec<(Cell, [Corner; 4])> = Vec::with_capacity((n * n) as usize);
        for (i, j) in (0..n * n).map(|k| (k % n, k / n)) {
            // Склон идёт дальше там, где у соседа общий с ним угол на той же высоте.
            let c = match (i, j) {
                (0, 0) => first,
                (_, 0) => *land.get(&(first.0[0] + i, first.0[2]))?.iter().find(|c| (c.1[0].h - all[at(i - 1, 0)].1[1].h).abs() < 1e-3)?,
                _ => *land.get(&(first.0[0] + i, first.0[2] + j))?.iter().find(|c| (c.1[0].h - all[at(i, j - 1)].1[3].h).abs() < 1e-3)?,
            };
            if self.under.contains(&c.0) || carpet(r, c.0, r.get(c.0)) != layer {
                return None;
            }
            all.push(c);
        }
        let ends = [all[at(0, 0)], all[at(n - 1, 0)], all[at(n - 1, n - 1)], all[at(0, n - 1)]];
        let h: [Corner; 4] = std::array::from_fn(|k| ends[k].1[k]);
        // Насколько угол (k) клетки (i, j) отходит от куска.
        let miss = |i: i32, j: i32, k: usize| {
            let q = [(i + i32::from(k == 1 || k == 2)) as f32 / n as f32, (j + i32::from(k >= 2)) as f32 / n as f32];
            (surface(&h, q).0 - all[at(i, j)].1[k].h).abs()
        };
        if (0..n * n).any(|v| (0..4).any(|k| miss(v % n, v / n, k) > most)) {
            return None;
        }
        let side = |k: usize| (0..n).any(|v| {
            let (i, j) = [(v, 0), (n - 1, v), (v, n - 1), (0, v)][k];
            miss(i, j, k) > 0.01 || miss(i, j, (k + 1) % 4) > 0.01
        });
        Some((Bank { at: ends.map(|e| e.0), h, n, layer, loose: std::array::from_fn(side) }, all.into_iter().map(|c| c.0).collect()))
    }
    fn index(&self, c: Cell) -> usize {
        at(c[0] - self.x + PAD, c[1], c[2] - self.z + PAD)
    }
    fn set(&mut self, c: Cell, kind: Kind) {
        let i = self.index(c);
        if self.kind[i] == Kind::Plain {
            self.list.push(c);
        }
        self.kind[i] = kind;
    }
    fn near(&self, c: Cell) -> bool {
        let near = |v: i32, o: i32| (o - 1..=o + S).contains(&v);
        near(c[0], self.x) && near(c[2], self.z) && (0..NY).contains(&c[1])
    }
    pub fn of(&self, c: Cell) -> Kind {
        if self.near(c) { self.kind[self.index(c)] } else { Kind::Plain }
    }
    /// До какой высоты над дном клетки под ней стоит столб, если в клетке скат: до его подшивки. Отсчёт от дна клетки столба.
    pub fn roof_at(&self, c: Cell) -> Option<f32> {
        self.roof.get(&c).map(|h| 1.0 + (h[4] - THICK / 2) as f32 / Q as f32)
    }
    /// Блок в клетке целиком рисует рельеф.
    pub fn carved(&self, c: Cell) -> bool {
        let k = self.of(c);
        k.slope() || k.shelf() || matches!(k, Kind::Hatch | Kind::Rail | Kind::Dome | Kind::Bevel | Kind::Brink)
    }
    /// Видна ли сквозь клетку грань соседа, которая смотрит на неё стороной dir.
    pub fn open(&self, c: Cell, dir: usize) -> bool {
        match self.of(c) {
            Kind::Slope | Kind::Dome => true,
            Kind::SlopeOnWall => dir != 2,
            k => k.shelf() && dir != 3,
        }
    }
    /// Верх клетки рисует рельеф: там сходятся два покрытия.
    pub fn split(&self, c: Cell) -> bool {
        self.of(c) == Kind::Edge
    }
    /// На сколько поверхность клетки земли выше её верха в точке x, z внутри клетки.
    pub fn lift(&self, c: Cell, x: f32, z: f32) -> f32 {
        self.land.get(&c).map_or(0.0, |h| surface(h, [x, z]).0)
    }
    /// На сколько сдвинуто то, что стоит на земле в этом столбце: столб с фонарём едет целиком.
    pub fn stand(&self, r: &Region, c: Cell) -> f32 {
        if self.land.is_empty() {
            return 0.0;
        }
        let foot = (1..8).map(|n| up(c, -n)).find(|c| !shaped(r.get(*c))).unwrap_or(c);
        self.lift(foot, 0.5, 0.5)
    }
    /// Боковая грань между двумя клетками земли: её высоту знает рельеф. c — верхняя, f — клетка перед гранью.
    pub fn joined(&self, r: &Region, c: Cell, f: Cell) -> bool {
        let low = up(f, -1);
        let get = |c: Cell| r.get(c);
        !self.land.is_empty() && (self.land.contains_key(&c) || self.land.contains_key(&low)) && ground::top(&get, c) && ground::top(&get, low)
    }
    /// Берег у воды, часть которого ниже её поверхности: вода заходит на эту клетку.
    pub fn flooded(&self, r: &Region, c: Cell) -> bool {
        self.land.get(&c).is_some_and(|h| h.iter().any(|h| h.h < -0.12)) && r.get(up(c, 1)) == B::Air && (0..9).any(|k| r.get(add(c, [k % 3 - 1, 0, k / 3 - 1])) == B::Water)
    }
    /// Под полосой разметки обычный асфальт или газон.
    pub fn painted(&self, c: Cell) -> bool {
        self.of(c) == Kind::Paint
    }
    /// Место внутри клетки земли отошло другому покрытию: трава там не растёт.
    pub fn lost(&self, r: &Region, c: Cell, x: f32, z: f32) -> bool {
        self.split(c) && (bites(r, c).iter().any(|b| b.side([x, z]) > -0.1) || self.flooded(r, c) || mixed(r, c).is_some_and(|(by, w)| patchy([c[0] as f32 + x, c[2] as f32 + z], share(&w, [x, z]), carpet(r, c, r.get(c)) < carpet(r, c, by)) > 0.42))
    }
    /// Клетки, которым свет одалживают соседи: сами они для света глухие.
    pub fn borrowers(&self) -> impl Iterator<Item = Cell> + '_ {
        self.list.iter().copied().filter(|c| self.of(*c).slope() || self.of(*c).shelf() || self.of(*c) == Kind::Dome)
    }
}

// ---------- Сборка граней ----------

/// Полоса вдоль оси: отрезок p–q в плоскости двух следующих осей, вытянутый от a до b. Лицо слева от хода p → q.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Strip {
    axis: usize,
    p: [i32; 2],
    q: [i32; 2],
    layer: u8,
    /// Доски поперёк: волокно идёт вдоль полосы.
    grain: bool,
    tint: [u8; 3],
    a: i32,
    b: i32,
}

/// Свет куска: небо и лампы.
pub(crate) type Glow = [u8; 2];

pub(crate) struct Out<'a> {
    pub m: &'a mut ChunkMesh,
    strips: Vec<Strip>,
    /// Угол чанка.
    o: Cell,
    /// Стекло непрозрачное, без тонких поручней: так простой набор рисует то, что вдали.
    solid: bool,
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    a.map(|v| v / l)
}
/// Развёртка по миру для любой плоскости: вправо и вниз по ней. На стенах и полу совпадает с развёрткой кубов.
fn unroll(p: V3, n: V3, span: f32) -> [f32; 2] {
    if n[1].abs() > 0.95 {
        return [p[0] / span, p[2] / span];
    }
    let right = unit([n[2], 0.0, -n[0]]);
    let down = cross(right, n);
    let dot = |a: V3| a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
    [dot(right) / span, dot(down) / span]
}
/// Доли блока в координаты мира.
pub(crate) fn real(p: Cell) -> V3 {
    p.map(|v| v as f32 / Q as f32)
}

impl Out<'_> {
    /// Плоский четырёхугольник в координатах мира, против часовой стрелки с лица. Треугольник — с повтором последнего угла.
    pub fn quad(&mut self, p: [V3; 4], layer: L, grain: bool, tint: [[u8; 3]; 4]) {
        let (a, b) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(p[2], p[0]), sub(p[3], p[0])));
        let n = unit(std::array::from_fn(|i| a[i] + b[i]));
        let uv = p.map(|p| {
            let v = unroll(p, n, layer.span());
            if grain { [v[1], v[0]] } else { v }
        });
        let o = self.o.map(|v| v as f32);
        let buf: &mut Buf = match layer {
            L::Fence => &mut self.m.cut,
            L::Glass if !self.solid => &mut self.m.clear,
            _ => &mut self.m.solid,
        };
        buf.quad(p.map(|p| sub(p, o)), n, uv, tint.map(|t| [t[0], t[1], t[2], layer as u8]));
    }
    pub fn plain(&mut self, p: [V3; 4], layer: L, g: Glow, ao: u8) {
        self.quad(p, layer, false, [[g[0], g[1], ao]; 4]);
    }
    /// То же, но лицо смотрит в сторону n, как бы ни шёл обход.
    pub fn facing(&mut self, p: [V3; 4], n: V3, layer: L, g: Glow, ao: u8) {
        let c = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let ok = c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.0;
        self.plain(if ok { p } else { [p[1], p[0], p[3], p[2]] }, layer, g, ao);
    }
    pub fn strip(&mut self, axis: usize, (a, b): (i32, i32), p: [i32; 2], q: [i32; 2], layer: L, grain: bool, g: Glow, ao: u8) {
        if a < b && p != q {
            self.strips.push(Strip { axis, p, q, layer: layer as u8, grain, tint: [g[0], g[1], ao], a, b });
        }
    }
    /// Полоса, которая смотрит в сторону want в плоскости двух следующих осей.
    pub fn edge(&mut self, axis: usize, ab: (i32, i32), p: [i32; 2], q: [i32; 2], want: [i32; 2], layer: L, g: Glow, ao: u8) {
        let ok = (p[1] - q[1]) * want[0] + (q[0] - p[0]) * want[1] > 0;
        let (p, q) = if ok { (p, q) } else { (q, p) };
        self.strip(axis, ab, p, q, layer, false, g, ao);
    }
    /// Грань бруска: полоса вдоль оси axis.
    pub fn side(&mut self, dir: usize, axis: usize, lo: Cell, hi: Cell, layer: L, g: Glow, ao: u8) {
        let n = dir / 2;
        let front = dir.is_multiple_of(2);
        let plane = if front { hi[n] } else { lo[n] };
        let o = 3 - n - axis;
        let (p, q) = if o == (axis + 1) % 3 { ([lo[o], plane], [hi[o], plane]) } else { ([plane, hi[o]], [plane, lo[o]]) };
        let (p, q) = if front { (p, q) } else { (q, p) };
        let grain = matches!(layer, L::Wood | L::WoodD) && axis != 1;
        self.strip(axis, (lo[axis], hi[axis]), p, q, layer, grain, g, ao);
    }
    /// Брусок вдоль оси axis, размеры в долях блока. skip — номера граней, которых не видно.
    pub fn bar(&mut self, lo: Cell, hi: Cell, axis: usize, layer: L, g: Glow, skip: &[usize]) {
        for dir in (0..6).filter(|d| !skip.contains(d)) {
            let a = if dir / 2 == axis { (axis + 1) % 3 } else { axis };
            self.side(dir, a, lo, hi, layer, g, SHADE[dir]);
        }
    }
    /// Соседние полосы одного вида становятся одной.
    fn flush(&mut self) {
        let mut all = std::mem::take(&mut self.strips);
        all.sort_unstable();
        let mut i = 0;
        while i < all.len() {
            let mut s = all[i];
            i += 1;
            while i < all.len() && all[i].a <= s.b && (Strip { a: s.a, b: s.b, ..all[i] }) == s {
                s.b = s.b.max(all[i].b);
                i += 1;
            }
            let v = |t: i32, w: [i32; 2]| {
                let mut p = [0; 3];
                (p[s.axis], p[(s.axis + 1) % 3], p[(s.axis + 2) % 3]) = (t, w[0], w[1]);
                real(p)
            };
            self.quad([v(s.a, s.p), v(s.b, s.p), v(s.b, s.q), v(s.a, s.q)], ALL[s.layer as usize], s.grain, [s.tint; 4]);
        }
    }
}
/// Затенение граней бруска по сторонам: низ темнее.
const SHADE: [u8; 6] = [235, 235, 255, 150, 235, 235];

/// Всё, что нужно формам одной клетки.
pub(crate) struct Ctx<'a> {
    pub r: &'a Region,
    pub l: &'a Light,
    pub k: &'a Shell,
    pub fine: bool,
}
impl Ctx<'_> {
    pub fn get(&self, c: Cell) -> B {
        self.r.get(c)
    }
    pub fn glow(&self, c: Cell) -> Glow {
        let v = self.l.of(self.r, c);
        if self.fine { [v.0 * 20, v.1 * 20] } else { [v.0.div_ceil(3) * 60, v.1.div_ceil(3) * 60] }
    }
    pub fn layer(&self, c: Cell, dir: usize) -> L {
        face(self.get(c), dir, c, &|c| self.r.get(c))
    }
}

// ---------- Рисование ----------

/// Чем обшит край крыши.
fn fascia(b: B) -> L {
    match b {
        B::RoofR => L::Trim,
        B::WoodD => L::WoodD,
        _ => L::Tin,
    }
}

fn slope(x: &Ctx, c: Cell, out: &mut Out) {
    let h = x.k.roof[&c];
    let b = x.get(c);
    let tile = x.layer(c, 2);
    let cap = if tile == L::RoofR { L::RoofR } else { L::Tin };
    let wall = x.k.of(c) == Kind::SlopeOnWall;
    let base = c.map(|v| v * Q);
    // Точка по номеру из девяти, со сдвигом по высоте.
    let at = |i: usize, dy: i32| [base[0] + i as i32 % 3 * Q / 2, base[1] + h[i] + dy, base[2] + i as i32 / 3 * Q / 2];
    let (above, below) = (x.glow(up(c, 1)), x.glow(up(c, -1)));
    // Издалека подшивку свеса видно, а изнанку чердака нет.
    let lined = !wall && (x.fine || below[0] >= 120);
    // Вдоль X или вдоль Z высота не меняется: такой кусок сливается с соседними.
    let along = if (0..3).all(|i| h[i] == h[i + 3] && h[i] == h[i + 6]) {
        Some(2)
    } else if (0..3).all(|i| h[i * 3] == h[i * 3 + 1] && h[i * 3] == h[i * 3 + 2]) {
        Some(0)
    } else {
        None
    };
    if let Some(axis) = along {
        let points = if axis == 0 { [0, 3, 6] } else { [0, 1, 2] };
        let bent = h[points[0]] + h[points[2]] != 2 * h[points[1]];
        let (a, z) = (base[axis], base[axis] + Q);
        // Плоскость двух других осей: у оси X это (y, z), у оси Z — (x, y). Обход разный, чтобы лицо смотрело вверх.
        let flat = |p: Cell| if axis == 0 { [p[1], p[2]] } else { [p[0], p[1]] };
        let lay = |out: &mut Out, p: Cell, q: Cell, layer: L, ao: u8, g: Glow, down: bool| {
            let (p, q) = if (axis == 0) != down { (flat(q), flat(p)) } else { (flat(p), flat(q)) };
            out.strip(axis, (a, z), p, q, layer, false, g, ao);
        };
        for &(i, j) in if bent { &[(0, 1), (1, 2)][..] } else { &[(0, 2)] } {
            let (i, j) = (points[i], points[j]);
            lay(out, at(i, 0), at(j, 0), tile, 255, above, false);
            if lined {
                lay(out, at(i, -THICK), at(j, -THICK), L::Wood, 170, below, true);
            }
        }
        if bent && x.fine && h[points[1]] > h[points[0]] {
            // Конёк: накладка поверх стыка скатов.
            let w = |t: i32, dy: i32| {
                let (mid, end) = (at(points[1], dy), at(points[if t < 0 { 0 } else { 2 }], dy));
                std::array::from_fn(|i| mid[i] + (end[i] - mid[i]) * t.abs() / (Q / 2))
            };
            for (p, q) in [(w(-12, 0), w(-12, 4)), (w(-12, 4), w(0, 6)), (w(0, 6), w(12, 4)), (w(12, 4), w(12, 0))] {
                lay(out, p, q, cap, 245, above, false);
            }
        }
    } else {
        // Вальма: два треугольника по диагонали, если этого хватает, иначе восемь.
        let flat = |a: usize, m: usize, b: usize| h[a] + h[b] == 2 * h[m];
        let ring = [0, 1, 2, 5, 8, 7, 6, 3];
        let rim = flat(0, 1, 2) && flat(2, 5, 8) && flat(6, 7, 8) && flat(0, 3, 6);
        let list: Vec<[usize; 3]> = if rim && flat(0, 4, 8) {
            vec![[0, 6, 8], [0, 8, 2]]
        } else if rim && flat(2, 4, 6) {
            vec![[2, 0, 6], [2, 6, 8]]
        } else {
            (0..8).map(|i| [4, ring[(i + 1) % 8], ring[i]]).collect()
        };
        for t in &list {
            let p = t.map(|i| real(at(i, 0)));
            out.plain([p[0], p[1], p[2], p[2]], tile, above, 255);
            if lined {
                let p = t.map(|i| real(at(i, -THICK)));
                out.plain([p[0], p[2], p[1], p[1]], L::Wood, below, 170);
            }
        }
        // Ребро вальмы.
        let (a, z, s) = if list[0][0] == 0 { (0, 8, [2, 6]) } else { (2, 6, [0, 8]) };
        if list.len() == 2 && x.fine && h[s[0]] + h[s[1]] < 2 * h[4] {
            for s in s {
                let (p, q, m, s) = (real(at(a, 5)), real(at(z, 5)), real(at(4, 3)), real(at(s, 3)));
                let off = |p: V3| std::array::from_fn(|i| p[i] + (s[i] - m[i]) * 0.24 - if i == 1 { 0.03 } else { 0.0 });
                out.facing([p, q, off(q), off(p)], [0.0, 1.0, 0.0], cap, above, 245);
            }
        }
    }
    // Торцы: свес, фронтон, край у трубы.
    for dir in SIDES {
        let front = add(c, DIRS[dir]);
        // Точки края слева направо, если смотреть снаружи, и та же сторона глазами соседа.
        let (edge, twin): ([usize; 3], [usize; 3]) = match dir {
            0 => ([8, 5, 2], [6, 3, 0]),
            1 => ([0, 3, 6], [2, 5, 8]),
            4 => ([6, 7, 8], [0, 1, 2]),
            _ => ([2, 1, 0], [8, 7, 6]),
        };
        let own = edge.map(|i| h[i]);
        let next = [0, 1, -1, 2, -2].into_iter().map(|s| (s, up(front, s))).find(|(s, n)| x.k.roof.get(n).is_some_and(|v| twin.map(|i| v[i] + s * Q) == own));
        let solid = |c: Cell| full(x.get(c)) && !x.k.carved(c);
        if solid(front) && (solid(up(front, 1)) || own.iter().all(|v| *v <= Q)) {
            continue;
        }
        let g = match x.glow(front) {
            [0, 0] => above,
            g => g,
        };
        // Полоса между двумя линиями над дном клетки.
        let mut band = |lo: [i32; 3], hi: [i32; 3], layer: L, ao: u8| {
            let v = |i: usize, y: i32| [at(edge[i], 0)[0], base[1] + y, at(edge[i], 0)[2]];
            let straight = |v: [i32; 3]| v[0] + v[2] == 2 * v[1];
            for &(i, j) in if straight(lo) && straight(hi) { &[(0, 2)][..] } else { &[(0, 1), (1, 2)] } {
                if lo[i] >= hi[i] && lo[j] >= hi[j] {
                    continue;
                }
                let (p, q) = (v(i, lo[i]), v(j, hi[j].max(lo[j])));
                if lo[i] == lo[j] && hi[i] == hi[j] {
                    out.side(dir, 2 - dir / 2, std::array::from_fn(|i| p[i].min(q[i])), std::array::from_fn(|i| p[i].max(q[i])), layer, g, ao);
                } else {
                    out.plain([p, v(j, lo[j]), q, v(i, hi[i].max(lo[i]))].map(real), layer, g, ao);
                }
            }
        };
        if next.is_none() {
            // Доска по краю вровень с подшивкой: ниже неё сквозь изнанку доски было бы видно небо.
            let l = if wall && x.get(up(c, -1)) == b { tile } else { fascia(b) };
            band(own.map(|v| (v - THICK).max(0)), own, l, 230);
        }
        if wall && next.is_none() && solid(front) {
            // Кровля веранды у стены выше подоконника: из окна второго этажа виден её торец, а не пустота под ней.
            band([Q; 3], own.map(|v| (v - THICK).max(Q)), x.layer(c, 2), 215);
        }
        if wall && !solid(front) && next.is_none_or(|n| x.k.of(n.1) != Kind::SlopeOnWall) {
            band([0; 3], own.map(|v| (v - THICK).max(0)), x.layer(up(c, -1), dir), 215);
        }
    }
}

/// Купол-луковица или гранёный шатёр на колокольне. c — клетка креста.
fn lathe(x: &Ctx, c: Cell, onion: bool, out: &mut Out) {
    // Профиль снизу вверх: радиус и высота под крестом. У шатра радиус — до угла.
    const BULB: [(f32, f32); 11] = [(2.75, -7.0), (2.75, -6.75), (2.3, -6.6), (3.05, -6.0), (3.45, -5.2), (3.3, -4.3), (2.6, -3.3), (1.6, -2.3), (0.8, -1.4), (0.32, -0.6), (0.12, 0.1)];
    const SPIRE: [(f32, f32); 6] = [(3.95, -5.05), (3.95, -4.9), (2.9, -4.3), (1.6, -2.4), (0.6, -0.8), (0.12, 0.1)];
    let (line, n) = match (onion, x.fine) {
        (true, true) => (&BULB[..], 16),
        (true, false) => (&BULB[..], 8),
        _ => (&SPIRE[..], 4),
    };
    let layer = match x.layer(up(c, -1), 0) {
        L::Metal => L::Tin,
        l => l,
    };
    let (g, turn) = (x.glow(c), std::f32::consts::TAU / n as f32);
    let v = |(r, h): (f32, f32), k: i32| {
        let a = (k as f32 + 0.5) * turn;
        [c[0] as f32 + 0.5 + a.cos() * r, c[1] as f32 + h, c[2] as f32 + 0.5 + a.sin() * r]
    };
    for k in 0..n {
        for w in line.windows(2) {
            out.plain([v(w[0], k + 1), v(w[0], k), v(w[1], k), v(w[1], k + 1)], layer, g, 255);
        }
        let mid = v((0.0, line[0].1), k);
        out.plain([v(line[0], k), v(line[0], k + 1), mid, mid], L::Wood, x.glow(up(c, line[0].1 as i32 - 1)), 170);
    }
}

/// Стекло в скате: рама с четырёх сторон и наклонное окно.
fn hatchway(x: &Ctx, c: Cell, out: &mut Out) {
    let Some(d) = hatch(x.r, c) else { return };
    let g = x.glow(up(c, 1));
    let [s, _] = across(d);
    // Точка: вдоль подъёма, поперёк, над стеклом.
    let v = |t: f32, u: f32, h: f32| -> V3 {
        let mid = [c[0] as f32 + 0.5, c[1] as f32 + 0.5 + t + h, c[2] as f32 + 0.5];
        std::array::from_fn(|i| mid[i] + d[i] as f32 * (t - 0.5) + s[i] as f32 * (u - 0.5))
    };
    for (t0, t1, u0, u1, h, l) in [(0.0, 1.0, 0.0, 1.0, -0.06, L::Glass), (0.0, 0.09, 0.0, 1.0, 0.03, L::Tin), (0.91, 1.0, 0.0, 1.0, 0.03, L::Tin), (0.0, 1.0, 0.0, 0.07, 0.03, L::Tin), (0.0, 1.0, 0.93, 1.0, 0.03, L::Tin)] {
        for n in [1.0, -1.0] {
            out.facing([v(t0, u0, h), v(t0, u1, h), v(t1, u1, h), v(t1, u0, h)], [0.0, n, 0.0], l, g, 255);
        }
    }
}

/// Плита. У карниза три ступени профиля: каждая ниже и ближе к стене.
fn plate(x: &Ctx, c: Cell, out: &mut Out) {
    let kind = x.k.of(c);
    // Низ, верх и отступ от края.
    let steps: &[(i32, i32, i32)] = match kind {
        Kind::Cornice if x.fine => &[(52, 64, 0), (38, 52, 12), (16, 38, 34)],
        Kind::Cornice => &[(46, 64, 4)],
        Kind::Base => &[(42, 64, 0)],
        Kind::Hood => &[(2, 10, 0)],
        _ => &[(48, 64, 0)],
    };
    let side = |dir: usize| {
        let n = add(c, DIRS[dir]);
        (full(x.get(n)), x.k.of(n) == kind)
    };
    let axis = if side(0).1 || side(1).1 { 0 } else { 2 };
    let base = c.map(|v| v * Q);
    let under = x.glow(up(c, -1));
    for (i, &(y0, y1, inset)) in steps.iter().enumerate() {
        let (mut lo, mut hi) = ([base[0], base[1] + y0, base[2]], [base[0] + Q, base[1] + y1, base[2] + Q]);
        for dir in SIDES.into_iter().filter(|d| !side(*d).0) {
            if dir % 2 == 0 { hi[dir / 2] -= inset } else { lo[dir / 2] += inset }
        }
        for dir in 0..6 {
            let (solid, same) = side(dir);
            let n = add(c, DIRS[dir]);
            let hidden = match dir {
                2 => i > 0 || full(x.get(n)),
                3 => false,
                _ => same || solid && !x.k.carved(n),
            };
            if hidden {
                continue;
            }
            let g = if dir == 3 || solid { under } else { x.glow(n) };
            let a = if dir / 2 == axis { 2 - axis } else { axis };
            out.side(dir, a, lo, hi, x.layer(c, dir), g, SHADE[dir]);
        }
    }
}

/// Край моста наискосок: верх без срезанных углов или с добавкой от соседа и стенка вдоль среза.
fn verge(x: &Ctx, c: Cell, out: &mut Out) {
    let own = x.get(c);
    let top = |q: [f32; 2]| [c[0] as f32 + q[0], (c[1] + 1) as f32, c[2] as f32 + q[1]];
    let (g, side) = (x.glow(up(c, 1)), x.glow(up(c, -1)));
    let g = if own == B::Air { x.glow(c) } else { g };
    let mut lay = |poly: &[[f32; 2]], b: B| {
        let l = carpet(x.r, c, b);
        for i in (1..poly.len().saturating_sub(1)).step_by(2) {
            out.facing([poly[0], poly[i], poly[i + 1], poly[(i + 2).min(poly.len() - 1)]].map(top), [0.0, 1.0, 0.0], l, g, 255);
        }
        // Стенки: по срезу и по сторонам клетки, за которыми пусто.
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let n = [q[1] - p[1], p[0] - q[0]];
            if n[0].abs() + n[1].abs() < 1e-3 {
                continue;
            }
            let rim = SIDES.into_iter().find(|&d| {
                let at = if d / 2 == 0 { mid[0] } else { mid[1] };
                (at - if d.is_multiple_of(2) { 1.0 } else { 0.0 }).abs() < 1e-3
            });
            if rim.is_some_and(|d| own == B::Air || full(x.get(add(c, DIRS[d])))) {
                continue;
            }
            // Наружу от середины куска.
            let heart = poly.iter().fold([0.0; 2], |a, p| [a[0] + p[0] / poly.len() as f32, a[1] + p[1] / poly.len() as f32]);
            let away = if (mid[0] - heart[0]) * n[0] + (mid[1] - heart[1]) * n[1] > 0.0 { n } else { n.map(|v| -v) };
            let low = |p: V3| [p[0], p[1] - 1.0, p[2]];
            let l = face(b, if n[0].abs() > n[1].abs() { 0 } else { 4 }, c, &|c| x.r.get(c));
            out.facing([top(p), top(q), low(top(q)), low(top(p))], [away[0], 0.0, away[1]], l, side, 225);
        }
    };
    let mut rest = SQUARE.to_vec();
    for b in &brink(x.r, c) {
        if own == B::Air {
            lay(&clip(&rest, b, true), b.by);
        }
        rest = clip(&rest, b, false);
    }
    if own != B::Air {
        lay(&rest, own);
    }
}

/// Угол дома: две укороченные стороны и фаска между ними. Свет в вершинах тот же, что у соседних граней.
fn bevel(x: &Ctx, c: Cell, out: &mut Out) {
    let Some((a, b)) = beveled(x.r, c) else { return };
    let o = c.map(|v| v as f32);
    let cut = CUT as f32 / Q as f32;
    let one = |d: usize| if d.is_multiple_of(2) { 1.0 } else { 0.0 };
    // Точка на стороне dir: вдоль стены от угла и по высоте.
    let spot = |dir: usize, other: usize, t: f32, y: f32| -> V3 {
        let mut p = o;
        p[dir / 2] += one(dir);
        p[other / 2] += one(other) + if other.is_multiple_of(2) { -t } else { t };
        p[1] += y;
        p
    };
    let light = |dir: usize, other: usize, t: f32, y: f32| {
        let l = crate::mesher::pane_light(x.r, x.l, c, dir);
        // Углы ключа: вдоль горизонтали стены и вверх.
        let u = if other.is_multiple_of(2) { 1.0 - t } else { t };
        let w = [(1.0 - u) * (1.0 - y), u * (1.0 - y), u * y, (1.0 - u) * y];
        std::array::from_fn(|i| (0..4).map(|k| l[k][i] as f32 * w[k]).sum::<f32>().round() as u8)
    };
    let mut lay = |p: [V3; 4], t: [[u8; 3]; 4], n: V3, layer: L| {
        let e = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let ok = e[0] * n[0] + e[1] * n[1] + e[2] * n[2] > 0.0;
        if ok { out.quad(p, layer, false, t) } else { out.quad([p[1], p[0], p[3], p[2]], layer, false, [t[1], t[0], t[3], t[2]]) }
    };
    for (d, e) in [(a, b), (b, a)] {
        let q = [(cut, 0.0), (1.0, 0.0), (1.0, 1.0), (cut, 1.0)];
        lay(q.map(|(t, y)| spot(d, e, t, y)), q.map(|(t, y)| light(d, e, t, y)), DIRS[d].map(|v| v as f32), x.layer(c, d));
    }
    let (n, m) = (DIRS[a], DIRS[b]);
    let p = [spot(a, b, cut, 0.0), spot(b, a, cut, 0.0), spot(b, a, cut, 1.0), spot(a, b, cut, 1.0)];
    lay(p, [light(a, b, cut, 0.0), light(b, a, cut, 0.0), light(b, a, cut, 1.0), light(a, b, cut, 1.0)], [(n[0] + m[0]) as f32, 0.0, (n[2] + m[2]) as f32], x.layer(c, a));
    // Там, где угол над или под клеткой целый, срез закрыт треугольником.
    let g = x.glow(add(c, DIRS[a]));
    for (d, y, layer) in [(1, 1.0, L::Concrete), (-1, 0.0, L::Concrete)] {
        if beveled(x.r, up(c, d)).is_none() {
            let y = if y == 0.0 && c[1] == G + 1 { 26.0 / Q as f32 } else { y };
            let tip = spot(a, b, 0.0, y);
            out.facing([spot(a, b, cut, y), tip, spot(b, a, cut, y), spot(b, a, cut, y)], [0.0, -d as f32, 0.0], layer, g, 200);
        }
    }
}

/// Стриженый куст: стенки чуть наклонены, верх покатый, углы скруглены. Соседние кусты сходятся в ряд.
fn bush(x: &Ctx, c: Cell, out: &mut Out) {
    let same = |d: usize| {
        let n = add(c, DIRS[d]);
        x.get(n) == B::Hedge || full(x.get(n)) && !x.k.carved(n)
    };
    let free = SIDES.map(|d| !same(d));
    let g = SIDES.iter().filter(|d| !same(**d)).map(|d| x.glow(add(c, DIRS[*d]))).chain([x.glow(up(c, 1))]).fold([0, 0], |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
    let roof = full(x.get(up(c, 1)));
    // Высота, отступ открытых сторон, затенение.
    let rows: &[(f32, f32, u8)] = if roof { &[(0.0, 0.03, 150), (1.0, 0.03, 220)] } else { &[(0.0, 0.03, 150), (0.62, 0.05, 220), (0.88, 0.14, 240), (1.0, 0.32, 255)] };
    // Восемь точек по кругу: углы открытых сторон срезаны.
    let ring = |(y, inset, _): (f32, f32, u8)| -> [V3; 8] {
        let lo = [if free[1] { inset } else { 0.0 }, if free[3] { inset } else { 0.0 }];
        let hi = [1.0 - if free[0] { inset } else { 0.0 }, 1.0 - if free[2] { inset } else { 0.0 }];
        let cut = |a: bool, b: bool| if a && b { 0.17 } else { 0.0 };
        let (q, w, e, r) = (cut(free[1], free[3]), cut(free[0], free[3]), cut(free[0], free[2]), cut(free[1], free[2]));
        [[lo[0] + q, lo[1]], [hi[0] - w, lo[1]], [hi[0], lo[1] + w], [hi[0], hi[1] - e], [hi[0] - e, hi[1]], [lo[0] + r, hi[1]], [lo[0], hi[1] - r], [lo[0], lo[1] + q]].map(|p| [c[0] as f32 + p[0], c[1] as f32 + y, c[2] as f32 + p[1]])
    };
    let mid = [c[0] as f32 + 0.5, c[1] as f32 + 0.3, c[2] as f32 + 0.5];
    for w in rows.windows(2) {
        let (a, b) = (ring(w[0]), ring(w[1]));
        for k in 0..8 {
            let e = (k + 1) % 8;
            // Стенки к соседнему кусту нет.
            let inner = |f: [bool; 4]| (k == 0 && !f[3]) || (k == 2 && !f[0]) || (k == 4 && !f[2]) || (k == 6 && !f[1]);
            let flat = (0..3).all(|i| (a[k][i] - a[e][i]).abs() < 1e-4);
            if inner(free) || flat {
                continue;
            }
            let p = [a[k], a[e], b[e], b[k]];
            let n = sub(std::array::from_fn(|i| p.iter().map(|p| p[i]).sum::<f32>() / 4.0), mid);
            let ok = {
                let d = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                d[0] * n[0] + d[1] * n[1] + d[2] * n[2] > 0.0
            };
            let (lo, hi) = ([g[0], g[1], w[0].2], [g[0], g[1], w[1].2]);
            if ok { out.quad(p, L::Hedge, false, [lo, lo, hi, hi]) } else { out.quad([p[1], p[0], p[3], p[2]], L::Hedge, false, [lo, lo, hi, hi]) }
        }
    }
    if !roof {
        let t = ring(rows[rows.len() - 1]);
        for k in [1, 3, 5] {
            out.facing([t[0], t[k], t[k + 1], t[(k + 2).min(7)]], [0.0, 1.0, 0.0], L::Hedge, g, 255);
        }
    }
}

/// Мостки: доски настила в ладонь толщиной, по краям балка и сваи до дна.
fn deck(x: &Ctx, c: Cell, out: &mut Out) {
    let base = c.map(|v| v * Q);
    let (above, below) = (x.glow(up(c, 1)), x.glow(up(c, -1)));
    out.side(2, 0, base, base.map(|v| v + Q), x.layer(c, 2), above, 255);
    out.side(3, 0, [base[0], base[1] + 54, base[2]], base.map(|v| v + Q), L::WoodD, below, 150);
    for dir in SIDES.into_iter().filter(|d| !full(x.get(add(c, DIRS[*d])))) {
        let (n, axis) = (dir / 2, 2 - dir / 2);
        let g = x.glow(add(c, DIRS[dir]));
        out.side(dir, axis, [base[0], base[1] + 54, base[2]], base.map(|v| v + Q), L::WoodD, g, 235);
        let (mut lo, mut hi) = ([base[0], base[1] + 38, base[2]], [base[0] + Q, base[1] + 54, base[2] + Q]);
        if dir.is_multiple_of(2) { (lo[n], hi[n]) = (hi[n] - 14, hi[n] - 5) } else { (lo[n], hi[n]) = (lo[n] + 5, lo[n] + 14) }
        out.bar(lo, hi, axis, L::WoodD, g, &[2]);
        if c[axis].rem_euclid(3) == 0 {
            let foot = (1..8).find(|n| full(x.get(up(c, -n)))).unwrap_or(8);
            (lo[axis], hi[axis]) = (base[axis] + 26, base[axis] + 38);
            (lo[1], hi[1]) = ((c[1] - foot + 1) * Q - 32, base[1] + 54);
            out.bar(lo, hi, 1, L::WoodD, g, &[2, 3]);
        }
    }
}

/// Куча обломков: три пояса, которые сходятся кверху, у каждой свои неровности.
fn heap(x: &Ctx, c: Cell, out: &mut Out) {
    const N: usize = 8;
    let g = x.glow(up(c, 1));
    let ring = |t: usize| -> [V3; N] {
        let (r, y) = [(0.62, 0.0), (0.50, 0.34), (0.32, 0.62), (0.10, 0.74)][t];
        std::array::from_fn(|k| {
            let h = hash([c[0] + k as i32, c[1] + t as i32, c[2]]);
            let (s, q) = (k as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            // Внизу куча почти квадратная и доходит до краёв клетки.
            let far = (r * (0.82 + (h & 15) as f32 / 80.0) / s.abs().max(q.abs())).min(r * 1.12);
            let at = |v: f32| (0.5 + v * far).clamp(0.01, 0.99);
            [c[0] as f32 + at(q), c[1] as f32 + if t == 0 { 0.0 } else { y + (h >> 4 & 7) as f32 / 60.0 }, c[2] as f32 + at(s)]
        })
    };
    let rows = [ring(0), ring(1), ring(2), ring(3)];
    for t in 0..3 {
        for k in 0..N {
            let e = (k + 1) % N;
            let p = [rows[t][k], rows[t][e], rows[t + 1][e], rows[t + 1][k]];
            let mid = |i: usize| p.iter().map(|p| p[i]).sum::<f32>() / 4.0;
            out.facing(p, [mid(0) - c[0] as f32 - 0.5, 0.25, mid(2) - c[2] as f32 - 0.5], L::Gravel, g, [170, 215, 245][t]);
        }
    }
    let top = rows[3];
    for k in (0..N - 2).step_by(2) {
        out.facing([top[0], top[k + 1], top[k + 2], top[(k + 3).min(N - 1)]], [0.0, 1.0, 0.0], L::Gravel, g, 255);
    }
}

/// Перила по краю балконной плиты.
fn railing(x: &Ctx, c: Cell, out: &mut Out) {
    let g = x.glow(c);
    let base = c.map(|v| v * Q);
    let rail = |d: Cell| x.k.of(add(c, d)) == Kind::Rail;
    let open = |d: Cell| !full(x.get(add(c, d))) && !full(x.get(up(add(c, d), -1)));
    for dir in SIDES {
        let d = DIRS[dir];
        if !open(d) || rail(d) {
            continue;
        }
        let (n, axis) = (dir / 2, 2 - dir / 2);
        let (mut lo, mut hi) = (base, base.map(|v| v + Q));
        let w = if dir % 2 == 0 { hi[n] - 6 } else { lo[n] + 6 };
        // На углу перила двух сторон сходятся и дальше не торчат.
        for side in across(d).into_iter().filter(|s| open(*s) && !rail(*s)) {
            if side[axis] > 0 { hi[axis] -= 6 } else { lo[axis] += 6 }
        }
        (lo[n], hi[n]) = (w - 3, w + 3);
        let v = |a: i32, y: i32| {
            let mut p = [0; 3];
            (p[axis], p[1], p[n]) = (a, y, w);
            real(p)
        };
        let q = [v(lo[axis], base[1]), v(hi[axis], base[1]), v(hi[axis], hi[1]), v(lo[axis], hi[1])];
        out.plain(q, L::Fence, g, 255);
        out.plain([q[1], q[0], q[3], q[2]], L::Fence, g, 255);
        if out.solid {
            continue;
        }
        out.bar([lo[0], hi[1] - 3, lo[2]], [hi[0], hi[1] + 2, hi[2]], axis, L::Tin, g, &[]);
    }
}

const SQUARE: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

/// Кусок склона вдали.
fn bank(x: &Ctx, b: &Bank, out: &mut Out) {
    let from = b.at[0];
    let tint: [[u8; 4]; 4] = std::array::from_fn(|k| { let [s, l, a] = slope_light(x, b.at[k])[k]; [s, l, a, b.layer as u8] });
    let p: [V3; 4] = std::array::from_fn(|k| [(from[0] + i32::from(k == 1 || k == 2) * b.n) as f32, b.h[k].h, (from[2] + i32::from(k >= 2) * b.n) as f32]);
    let uv = p.map(|p| [p[0] / b.layer.span(), p[2] / b.layer.span()]);
    let n = b.h.map(|h| unit([-h.lean[0], 1.0, -h.lean[1]]));
    let o = out.o.map(|v| v as f32);
    let p = p.map(|p| sub(p, o));
    let ring = if (b.h[0].h - b.h[2].h).abs() <= (b.h[1].h - b.h[3].h).abs() { [0, 3, 2, 1] } else { [3, 2, 1, 0] };
    out.m.solid.patch(ring.map(|k| p[k]), ring.map(|k| n[k]), ring.map(|k| uv[k]), ring.map(|k| tint[k]));
    for (k, e) in (0..4).map(|k| (k, (k + 1) % 4)).filter(|s| b.loose[s.0]) {
        // Против часовой стрелки сторона идёт от большего номера к меньшему.
        let low = |q: usize| [p[q][0], p[q][1] - BANKS[0].1 * 1.5, p[q][2]];
        out.m.solid.patch([low(e), low(k), p[k], p[e]], [n[e], n[k], n[k], n[e]], [uv[e], uv[k], uv[k], uv[e]], [tint[e], tint[k], tint[k], tint[e]]);
    }
}

/// Доля второго грунта в точке клетки: в середине его нет.
fn share(w: &[f32; 4], q: [f32; 2]) -> f32 {
    let edge = (q[0] - 0.5).abs().max((q[1] - 0.5).abs()) * 2.0;
    let (x, z) = if edge > 0.0 { ((q[0] - 0.5) / edge + 0.5, (q[1] - 0.5) / edge + 0.5) } else { (0.5, 0.5) };
    edge * (w[0] * (1.0 - x) * (1.0 - z) + w[1] * x * (1.0 - z) + w[2] * x * z + w[3] * (1.0 - x) * z)
}
/// Та же неровная граница, что рисует block.wesl: больше половины — второй грунт. Нужна, чтобы трава росла только на траве.
fn patchy(p: [f32; 2], w: f32, first: bool) -> f32 {
    let hash = |x: f32, z: f32| {
        let q = [x, 0.0, z].map(|v| (v * 0.1031).rem_euclid(1.0));
        let d = q[0] * (q[2] + 31.32) + q[1] * (q[1] + 31.32) + q[2] * (q[0] + 31.32);
        ((q[0] + q[1] + 2.0 * d) * (q[2] + d)).rem_euclid(1.0)
    };
    let noise = |x: f32, z: f32| {
        let (i, k) = (x.floor(), z.floor());
        let (s, t) = ((x - i), (z - k));
        let (s, t) = (s * s * (3.0 - 2.0 * s), t * t * (3.0 - 2.0 * t));
        let (a, b) = (hash(i, k) * (1.0 - s) + hash(i + 1.0, k) * s, hash(i, k + 1.0) * (1.0 - s) + hash(i + 1.0, k + 1.0) * s);
        a * (1.0 - t) + b * t
    };
    w + (noise(p[0] * 1.1, p[1] * 1.1) * 0.65 + noise(p[0] * 4.3, p[1] * 4.3) * 0.35 - 0.5) * if first { ROUGH } else { -ROUGH }
}
/// Слой верха покрытия. Разметка ложится поверх обычного асфальта.
fn carpet(r: &Region, c: Cell, b: B) -> L {
    if b == B::Mark { L::Asphalt } else { face(b, 2, c, &|c| r.get(c)) }
}
/// Насколько рвётся граница грунтов. То же число в block.wesl.
const ROUGH: f32 = 1.1;

/// Свет в углах наклонной клетки: у каждого столбца своя высота, поэтому на ступеньке нет тёмной полосы.
fn slope_light(x: &Ctx, c: Cell) -> [[u8; 3]; 4] {
    [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[sx, sz]| {
        let (mut sky, mut lamp, mut n, mut shut) = (0u32, 0u32, 0u32, 0u8);
        for k in 0..4 {
            let q = add(c, [sx - 1 + k % 2, 0, sz - 1 + k / 2]);
            let q = [0, 1, -1].map(|s| up(q, s)).into_iter().find(|q| cover(x.r, *q).is_some()).unwrap_or(q);
            let above = up(q, 1);
            if full(x.get(above)) && !trunk(x.r, above) {
                shut += 1;
                continue;
            }
            let v = if trunk(x.r, above) { x.l.of(x.r, up(c, 1)) } else { x.l.of(x.r, above) };
            (sky, lamp, n) = (sky + u32::from(v.0), lamp + u32::from(v.1), n + 1);
        }
        let n = n.max(1);
        if x.fine { [(sky * 20 / n) as u8, (lamp * 20 / n) as u8, 255 - 85 * shut.min(3)] } else { [(sky / n).div_ceil(3) as u8 * 60, (lamp / n).div_ceil(3) as u8 * 60, 255] }
    })
}

/// Клетка земли: склон, кромка другого покрытия, граница грунтов и стенки к соседям, если высоты у края разошлись.
fn ground(x: &Ctx, c: Cell, out: &mut Out) {
    let land = x.k.land.get(&c);
    let level = [Corner::default(); 4];
    let h = land.unwrap_or(&level);
    let light = if land.is_some() || full(x.get(up(c, 1))) { slope_light(x, c) } else { lid(x.r, x.l, up(c, 1), x.fine) };
    let o = out.o.map(|v| v as f32);
    let spot = |q: [f32; 2]| {
        let (y, n) = surface(h, q);
        ([c[0] as f32 + q[0], (c[1] + 1) as f32 + y, c[2] as f32 + q[1]], n)
    };
    let tint = |q: [f32; 2], l: L| -> [u8; 4] {
        let w = [(1.0 - q[0]) * (1.0 - q[1]), q[0] * (1.0 - q[1]), q[0] * q[1], (1.0 - q[0]) * q[1]];
        let v = |i: usize| (0..4).map(|k| light[k][i] as f32 * w[k]).sum::<f32>().round() as u8;
        [v(0), v(1), v(2), l as u8]
    };
    let layer = |b: B| carpet(x.r, c, b);
    let two = if x.r.coarse { None } else { mixed(x.r, c) };
    let mut lay = |t: [[f32; 2]; 4], b: B| {
        let l = layer(b);
        let v = t.map(spot);
        let uv: [[f32; 2]; 4] = match two {
            // Второй грунт и его доля вместо развёртки: шейдер берёт её по месту в мире.
            Some((by, w)) if b == x.get(c) => {
                let k = layer(by);
                let code = MIXED + (k as u8 as f32) * 4.0 + if l.span() < 3.0 { 1.0 } else { 0.0 } + if k.span() < 3.0 { 2.0 } else { 0.0 };
                t.map(|q| [code, share(&w, q)])
            }
            _ => v.map(|v| [v.0[0] / l.span(), v.0[2] / l.span()]),
        };
        out.m.solid.patch(v.map(|v| sub(v.0, o)), v.map(|v| v.1), uv, t.map(|q| tint(q, l)));
    };
    let cuts = bites(x.r, c);
    if x.k.under.contains(&c) {
        // Верх уже закрыт крупным куском.
    } else if cuts.is_empty() {
        let [a, d, e, b] = SQUARE;
        if two.is_some() {
            let mid = [0.5, 0.5];
            lay([mid, a, d, e], x.get(c));
            lay([mid, e, b, a], x.get(c));
        } else if (h[0].h - h[2].h).abs() <= (h[1].h - h[3].h).abs() {
            lay(SQUARE, x.get(c));
        } else {
            lay([d, e, b, a], x.get(c));
        }
    } else {
        let mut fill = |poly: &[[f32; 2]], b: B| {
            for i in (1..poly.len().saturating_sub(1)).step_by(2) {
                lay([poly[0], poly[i], poly[i + 1], poly[(i + 2).min(poly.len() - 1)]], b);
            }
        };
        let mut own = SQUARE.to_vec();
        for b in &cuts {
            fill(&clip(&own, b, true), b.by);
            own = clip(&own, b, false);
        }
        fill(&own, x.get(c));
    }
    // Стенка между своей кромкой и кромкой соседа ступенью ниже или выше.
    for dir in SIDES {
        let front = add(c, DIRS[dir]);
        for (s, low) in [(-1, true), (1, false)] {
            let n = up(front, s);
            // Соседа выше рисует он сам, если он в списке: ровный в список не попал, и стенку к нему ставим здесь.
            let (top, foot) = if low { (c, n) } else { (n, c) };
            if !low && x.k.land.contains_key(&n) || !x.k.joined(x.r, top, up(foot, 1)) {
                continue;
            }
            let (p, q): ([usize; 2], [usize; 2]) = match dir {
                0 => ([2, 1], [3, 0]),
                1 => ([0, 3], [1, 2]),
                4 => ([3, 2], [0, 1]),
                _ => ([1, 0], [2, 3]),
            };
            let there = x.k.land.get(&n).unwrap_or(&level);
            let (a, b) = (p.map(|k| (c[1] + 1) as f32 + h[k].h), q.map(|k| (n[1] + 1) as f32 + there[k].h));
            if (0..2).all(|i| (a[i] - b[i]).abs() < 1e-3) {
                continue;
            }
            let at = |i: usize, y: f32| [c[0] as f32 + SQUARE_XZ[p[i]][0], y, c[2] as f32 + SQUARE_XZ[p[i]][1]];
            let (hi, lo) = if low { (a, b) } else { (b, a) };
            let d = if low { dir } else { dir ^ 1 };
            let g = x.glow(up(if low { front } else { c }, if low { 0 } else { 1 }));
            out.facing([at(0, lo[0]), at(1, lo[1]), at(1, hi[1].max(lo[1])), at(0, hi[0].max(lo[0]))], DIRS[d].map(|v| v as f32), x.layer(top, d), g, 215);
        }
    }
}
/// С этого числа в развёртке начинается номер второго грунта. То же число в block.wesl.
const MIXED: f32 = 4096.0;
/// Углы клетки по X и Z в порядке `Corner`.
const SQUARE_XZ: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// Полоса разметки одним куском по направлению улицы. Рисует её первая клетка полосы.
fn paint(x: &Ctx, c: Cell, out: &mut Out) {
    let Some(cells) = dash(x.r, c).filter(|a| a[0] == c) else { return };
    let mid = [0, 2].map(|i| cells.iter().map(|c| c[i] as f32 + 0.5).sum::<f32>() / cells.len() as f32);
    let off = |n: &Cell| [n[0] as f32 + 0.5 - mid[0], n[2] as f32 + 0.5 - mid[1]];
    // Главная ось облака точек вокруг середины полосы.
    let axis = |v: &[Cell]| {
        let [xx, zz, xz] = v.iter().map(off).fold([0.0f32; 3], |s, v| [s[0] + v[0] * v[0], s[1] + v[1] * v[1], s[2] + v[0] * v[1]]);
        let t = 0.5 * (2.0 * xz).atan2(xx - zz);
        [t.cos(), t.sin()]
    };
    let mut d = axis(&cells);
    let split = |d: [f32; 2], v: [f32; 2]| (v[0] * d[0] + v[1] * d[1], v[1] * d[0] - v[0] * d[1]);
    // Направление точнее видно по соседним полосам той же линии.
    let mut wide = cells.clone();
    for k in 0..17 * 17 {
        let n = add(c, [k % 17 - 8, 0, k / 17 - 8]);
        let (l, s) = split(d, off(&n));
        if cells.len() > 1 && x.get(n) == B::Mark && !cells.contains(&n) && s.abs() < 0.3 * l.abs() {
            wide.push(n);
        }
    }
    d = axis(&wide);
    let reach = cells.iter().map(|c| split(d, off(c)).0.abs()).fold(0.0, f32::max) + 0.4;
    let v = |t: f32, w: f32| {
        let p = [mid[0] + d[0] * t - d[1] * w, mid[1] + d[1] * t + d[0] * w];
        // На склоне конец полосы лежит на своей клетке, она может быть ступенью выше или ниже.
        let n = [p[0].floor() as i32, c[1], p[1].floor() as i32];
        let n = [0, 1, -1].map(|s| up(n, s)).into_iter().find(|n| cover(x.r, *n).is_some()).unwrap_or(c);
        [p[0], (n[1] + 1) as f32 + 0.012 + x.k.lift(n, p[0] - n[0] as f32, p[1] - n[2] as f32), p[1]]
    };
    let g = x.glow(up(c, 1));
    let o = out.o.map(|v| v as f32);
    let p = [v(-reach, 0.08), v(reach, 0.08), v(reach, -0.08), v(-reach, -0.08)];
    // Краска на слое разметки лежит посередине текстуры.
    let uv = [[0.0, 0.59], [reach * 2.0, 0.59], [reach * 2.0, 0.41], [0.0, 0.41]];
    out.m.solid.quad(p.map(|p| sub(p, o)), [0.0, 1.0, 0.0], uv, [[g[0], g[1], 255, L::MarkX as u8]; 4]);
}

/// Линия на газоне: побелка от точки в этой клетке к точкам соседних. Каждый отрезок рисует одна клетка из двух.
fn chalk(x: &Ctx, c: Cell, out: &mut Out) {
    const HALF: f32 = 0.07;
    let g = x.glow(up(c, 1));
    let on = |b: B| b == B::Chalk;
    let get = |c: Cell| x.r.get(c);
    let point = |c: Cell| {
        let p = bend(c, &get, on);
        [c[0] as f32 + p[0], c[2] as f32 + p[1]]
    };
    let a = point(c);
    for (i, n) in chain(c, &get, on).into_iter().enumerate().filter(|(_, n)| *n > c) {
        let b = point(n);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-3);
        let d = d.map(|v| v / len);
        // Каждое направление на миллиметр выше прошлого: на стыке краска не мерцает.
        let y = (c[1] + 1) as f32 + 0.012 + i as f32 * 0.001;
        // Концы заходят за точку на полширины: углы получаются целыми.
        let v = |t: f32, w: f32| [a[0] + d[0] * t - d[1] * w, y, a[1] + d[1] * t + d[0] * w];
        let (lo, hi) = (-HALF * 0.9, len + HALF * 0.9);
        out.facing([v(lo, HALF), v(hi, HALF), v(hi, -HALF), v(lo, -HALF)], [0.0, 1.0, 0.0], L::Ceiling, g, 255);
    }
}

/// Бордюр по краю проезжей части: вдоль прямых улиц и по срезу на косых.
fn kerb(x: &Ctx, c: Cell, out: &mut Out) {
    const HIGH: i32 = 7;
    const WIDE: i32 = 10;
    let raised = |b: B| matches!(b, B::Walk | B::Grass | B::Paver);
    let Some(own) = cover(x.r, c) else { return };
    if !raised(own) && own != B::Asphalt {
        return;
    }
    let g = x.glow(up(c, 1));
    let cuts = if x.k.split(c) { bites(x.r, c) } else { vec![] };
    for dir in SIDES {
        let n = add(c, DIRS[dir]);
        // На склоне дорога рядом бывает на ступень ниже или выше.
        if !raised(own) || (if x.k.land.contains_key(&c) { seen(x.r, n) } else { cover(x.r, n) }) != Some(B::Asphalt) {
            continue;
        }
        // Сколько края забрали срезы этой клетки и соседней.
        let axis = 2 - dir / 2;
        let line = (c[dir / 2] + (dir as i32 + 1) % 2) as f32;
        let (mut a, mut b) = (0.0f32, 1.0f32);
        let theirs = if x.k.split(n) { bites(x.r, n) } else { vec![] };
        for (at, q) in cuts.iter().map(|q| (c, q)).chain(theirs.iter().map(|q| (n, q))) {
            // Точка среза вдоль края и поперёк него.
            let near = |v: [f32; 2]| (v[axis / 2] + (at[axis] - c[axis]) as f32, (v[1 - axis / 2] + at[dir / 2] as f32 - line).abs() < 0.01);
            let ((p, on), (e, far), (f, last)) = (near(q.p), near(q.a), near(q.b));
            if !far && !last {
                // Средний отрезок дуги до края не доходит.
                continue;
            }
            let e = if far { e } else { f };
            if on && p > e {
                b = b.min(e.max(0.0));
            } else if on {
                a = a.max(e.min(1.0));
            }
        }
        if a >= b {
            continue;
        }
        let base = c.map(|v| v * Q);
        let (mut lo, mut hi) = ([base[0], base[1] + Q, base[2]], [base[0] + Q, base[1] + Q + HIGH, base[2] + Q]);
        if dir % 2 == 0 { lo[dir / 2] = hi[dir / 2] - WIDE } else { hi[dir / 2] = lo[dir / 2] + WIDE }
        (lo[axis], hi[axis]) = (base[axis] + (a * Q as f32) as i32, base[axis] + (b * Q as f32) as i32);
        if x.k.land.contains_key(&c) {
            // На склоне камень идёт вдоль земли.
            let v = |i: usize, t: i32, y: i32| {
                let mut p = [0; 3];
                (p[axis], p[dir / 2]) = (if i == 0 { lo[axis] } else { hi[axis] }, t);
                let mut p = real(p);
                p[1] = (c[1] + 1) as f32 + y as f32 / Q as f32 + x.k.lift(c, p[0] - c[0] as f32, p[2] - c[2] as f32);
                p
            };
            let (s, t) = (lo[dir / 2], hi[dir / 2]);
            out.facing([v(0, s, HIGH), v(1, s, HIGH), v(1, t, HIGH), v(0, t, HIGH)], [0.0, 1.0, 0.0], L::Kerb, g, 255);
            for (t, d) in [(s, dir | 1), (t, dir & !1)] {
                out.facing([v(0, t, -4), v(1, t, -4), v(1, t, HIGH), v(0, t, HIGH)], DIRS[d].map(|v| v as f32), L::Kerb, g, 205);
            }
            continue;
        }
        for d in [dir, dir ^ 1, 2] {
            out.side(d, axis, lo, hi, L::Kerb, g, if d == 2 { 255 } else { 205 });
        }
        // Там, где дальше идёт срез, у камня виден торец.
        for (d, cut) in [(axis * 2, b < 1.0), (axis * 2 + 1, a > 0.0)] {
            if cut {
                out.side(d, dir / 2, lo, hi, L::Kerb, g, 205);
            }
        }
    }
    for q in &cuts {
        // Камень лежит на той стороне среза, где не едут.
        let stone = if raised(own) && q.by == B::Asphalt {
            -1.0
        } else if raised(q.by) && own == B::Asphalt {
            1.0
        } else {
            continue;
        };
        // Часть отрезка внутри клетки.
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for i in 0..2 {
            let d = q.b[i] - q.a[i];
            if d.abs() > 1e-6 {
                let (u, v) = (-q.a[i] / d, (1.0 - q.a[i]) / d);
                (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
            } else if !(-1e-4..=1.0001).contains(&q.a[i]) {
                t1 = -1.0;
            }
        }
        if t1 <= t0 {
            continue;
        }
        let [a, b] = [t0, t1].map(|t| [0, 1].map(|i| q.a[i] + (q.b[i] - q.a[i]) * t));
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len < 0.02 {
            continue;
        }
        let mut n = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
        if ((q.p[0] - a[0]) * n[0] + (q.p[1] - a[1]) * n[1]) * stone < 0.0 {
            n = n.map(|v| -v);
        }
        let v = |p: [f32; 2], w: i32, h: i32| {
            // Внутренний край камня длиннее: на повороте он достаёт до следующего камня.
            let past = if w > 0 { 0.06 * if p == a { -1.0 } else { 1.0 } / len } else { 0.0 };
            let p = [p[0] + (b[0] - a[0]) * past, p[1] + (b[1] - a[1]) * past];
            let w = w as f32 / Q as f32;
            [c[0] as f32 + p[0] + n[0] * w, (c[1] + 1) as f32 + h as f32 / Q as f32 + x.k.lift(c, p[0], p[1]), c[2] as f32 + p[1] + n[1] * w]
        };
        out.facing([v(a, 0, HIGH), v(b, 0, HIGH), v(b, WIDE, HIGH), v(a, WIDE, HIGH)], [0.0, 1.0, 0.0], L::Kerb, g, 255);
        for (w, s) in [(0, -1.0), (WIDE, 1.0)] {
            out.facing([v(a, w, 0), v(b, w, 0), v(b, w, HIGH), v(a, w, HIGH)], [n[0] * s, 0.0, n[1] * s], L::Kerb, g, 205);
        }
    }
}

/// Рельеф одного чанка. rich — с мелкими деталями: на слабом наборе остаются только скаты, плиты и кромки.
pub fn build(r: &Region, l: &Light, k: &Shell, level: usize, detail: Detail, rich: bool, m: &mut ChunkMesh) {
    let y0 = level as i32 * S;
    let x = Ctx { r, l, k, fine: detail.fine() };
    let mut out = Out { m, strips: vec![], o: [r.x, y0, r.z], solid: !rich && !x.fine };
    if level == 0 {
        k.sheets.iter().for_each(|b| bank(&x, b, &mut out));
    }
    let here = |c: Cell| (r.x..r.x + S).contains(&c[0]) && (r.z..r.z + S).contains(&c[2]) && (y0..y0 + S).contains(&c[1]);
    for &c in k.list.iter().filter(|c| here(**c)) {
        match k.of(c) {
            Kind::Slope | Kind::SlopeOnWall => slope(&x, c, &mut out),
            Kind::Slab | Kind::Base | Kind::Cornice | Kind::Hood => plate(&x, c, &mut out),
            Kind::Heap => heap(&x, c, &mut out),
            Kind::Bush => bush(&x, c, &mut out),
            Kind::Deck => deck(&x, c, &mut out),
            Kind::Bevel => bevel(&x, c, &mut out),
            Kind::Brink => verge(&x, c, &mut out),
            Kind::Hatch => hatchway(&x, c, &mut out),
            Kind::Rail => railing(&x, c, &mut out),
            Kind::Edge => ground(&x, c, &mut out),
            Kind::Paint | Kind::Dome | Kind::Plain => {}
        }
        if r.get(c) == B::Chalk {
            chalk(&x, c, &mut out);
        } else if k.of(c) == Kind::Paint || k.of(c) == Kind::Edge && r.get(c) == B::Mark {
            paint(&x, c, &mut out);
        }
    }
    for &c in k.over.iter().filter(|c| here(**c)) {
        verge(&x, c, &mut out);
    }
    for &(c, onion) in k.domes.iter().filter(|d| here(d.0)) {
        lathe(&x, c, onion, &mut out);
    }
    if rich && x.fine {
        for z in r.z..r.z + S {
            for u in r.x..r.x + S {
                for y in y0.max(1)..(y0 + S).min(NY - 2) {
                    kerb(&x, [u, y, z], &mut out);
                }
            }
        }
        crate::trim::build(&x, y0, &mut out);
    }
    out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesher::{self, tests::region};

    /// Дом x 8..20, z 8..18 со стенами до y=13 и кровлей поверх. rise — высота ряда кровли по расстоянию от свеса, hip — вальма.
    fn house(rise: fn(i32) -> i32, hip: bool) -> Region {
        region(move |[x, y, z]| {
            let (u, v) = ((x - 7).min(20 - x), (z - 7).min(18 - z));
            let i = if hip { u.min(v) } else { v };
            let top = 12 + rise(i);
            let edge = u == 1 || v == 1;
            if y <= G {
                B::Asphalt
            } else if u < 0 || v < 0 {
                B::Air
            } else if y == top {
                B::RoofR
            } else if y < top && u >= 1 && v >= 1 && edge {
                B::Brick
            } else {
                B::Air
            }
        })
    }
    /// Ближайшая грань на луче и смотрит ли она на его начало.
    fn hit(list: &[[V3; 3]], o: V3, d: V3) -> Option<(f32, bool)> {
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut best: Option<(f32, bool)> = None;
        for t in list {
            let (e, f) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let (p, s) = (cross(d, f), sub(o, t[0]));
            let det = dot(e, p);
            if det.abs() < 1e-7 {
                continue;
            }
            let q = cross(s, e);
            let (u, v, w) = (dot(s, p) / det, dot(d, q) / det, dot(f, q) / det);
            // Запас на округление: луч может прийти точно в шов двух граней.
            if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && w > 1e-4 && best.is_none_or(|b| w < b.0) {
                best = Some((w, det > 0.0));
            }
        }
        best
    }
    fn triangles(r: &Region, detail: Detail) -> Vec<[V3; 3]> {
        let mut out = vec![];
        // До нахлёста: грани, зашедшие друг на друга на доли миллиметра, лучу кажутся изнанкой.
        for (level, m) in mesher::exact(r, detail, crate::decor::Trim::None, true).iter().enumerate() {
            let v = |i: u32| {
                let p = m.solid.pos[i as usize];
                [p[0], p[1] + (level as i32 * S) as f32, p[2]]
            };
            out.extend(m.solid.index.chunks(3).map(|t| [v(t[0]), v(t[1]), v(t[2])]));
        }
        out
    }

    /// Из чердака не видно неба, снаружи не видно чердака: любой луч упирается в лицевую грань.
    #[test]
    fn slopes_have_no_holes() {
        let forms: [(&str, fn(i32) -> i32); 4] = [("один к одному", |i| i), ("один к двум", |i| i / 2), ("один к двум, свес шире", |i| (i + 1) / 2), ("мансарда", |i| [0, 3, 4][i.clamp(0, 2) as usize])];
        for (name, rise) in forms {
            for hip in &[false, true] {
                let r = house(rise, *hip);
                for detail in [Detail::Far, Detail::Fine] {
                    let all = triangles(&r, detail);
                    for k in 0..4000 {
                        // Направления равномерно по сфере.
                        let y = 1.0 - (k as f32 + 0.5) / 2000.0;
                        let (a, w) = (k as f32 * 2.399_963, (1.0 - y * y).sqrt());
                        let d = [a.cos() * w, y, a.sin() * w];
                        for o in [[13.43, 13.21, 12.87], [10.31, 11.6, 10.77]] {
                            // Вдали изнанку чердака и тёмных стен не рисуем: туда не заглянуть.
                            if detail == Detail::Fine {
                                let h = hit(&all, o, d);
                                assert!(h.is_some_and(|h| h.1), "{name}, вальма {hip}: дыра из {o:?} в сторону {d:?}: {h:?}");
                            }
                            // Навстречу, с улицы. Луч из-под земли ничего не значит.
                            let from: V3 = std::array::from_fn(|i| o[i] + d[i] * 30.0);
                            if from[1] > 9.5 {
                                let h = hit(&all, from, d.map(|v| -v));
                                assert!(h.is_some_and(|h| h.1), "{name}, вальма {hip}, {detail:?}: снаружи видна изнанка, луч {d:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// Скат один к одному — плоскость: конёк и свес на своих местах, края соседних клеток совпадают.
    #[test]
    fn slope_is_flat() {
        let k = Shell::new(&house(|i| i, true), false);
        assert!(!k.roof.is_empty());
        for (c, h) in &k.roof {
            for (dir, own, twin) in [(0, [2, 5, 8], [0, 3, 6]), (4, [6, 7, 8], [0, 1, 2])] {
                let n = add(*c, DIRS[dir]);
                if let Some((s, v)) = [0, 1, -1].into_iter().find_map(|s| k.roof.get(&up(n, s)).map(|v| (s, v))) {
                    assert_eq!(own.map(|i| h[i]), twin.map(|i| v[i] + s * Q), "шов {c:?} сторона {dir}");
                }
            }
        }
    }

    /// Клетки у шва два соседних столба разбирают одинаково: в настоящем городе, со всеми домами и улицами.
    #[test]
    fn seams_match_between_columns() {
        let w = citygen::City::new(5).w;
        let mut seen = 0;
        for (x, z) in [(256, 416), (384, 544), (736, 416), (672, 320), (384, 576), (288, 224)] {
            let r = Region::cut(&w, x, z);
            let a = Shell::new(&r, true);
            for (dx, dz) in [(S, 0), (0, S)] {
                let q = Region::cut(&w, x + dx, z + dz);
                let b = Shell::new(&q, true);
                for &c in a.list.iter().chain(&b.list).filter(|c| a.near(**c) && b.near(**c)) {
                    seen += 1;
                    assert_eq!(a.of(c), b.of(c), "{c:?}");
                    assert_eq!(a.roof.get(&c), b.roof.get(&c), "{c:?}");
                    assert_eq!(bites(&r, c), bites(&q, c), "{c:?}");
                }
            }
        }
        assert!(seen > 300, "мало клеток на швах: {seen}");
    }

    /// Склоны дали: куски закрывают каждую клетку один раз, не уходят от земли дальше обещанного и их намного меньше, чем клеток.
    #[test]
    fn far_slopes_follow_the_ground() {
        let w = citygen::City::new(5).w;
        let (mut cells, mut sheets) = (0, 0);
        for (x, z) in (0..NX / S).flat_map(|x| [(x * S, 0), (x * S, NZ - S)]) {
            let mut r = Region::cut(&w, x, z);
            r.coarse = true;
            let k = Shell::new(&r, false);
            assert_eq!(k.sheets.iter().map(|b| b.n * b.n).sum::<i32>() as usize, k.under.len());
            (cells, sheets) = (cells + k.under.len(), sheets + k.sheets.len());
            for b in &k.sheets {
                let most = BANKS.iter().find(|s| s.0 == b.n).unwrap().1;
                for c in k.under.iter().filter(|c| (0..b.n).contains(&(c[0] - b.at[0][0])) && (0..b.n).contains(&(c[2] - b.at[0][2]))) {
                    let h = k.land[c];
                    let q = [(c[0] - b.at[0][0]) as f32 / b.n as f32, (c[2] - b.at[0][2]) as f32 / b.n as f32];
                    let (own, far) = ((c[1] + 1) as f32 + h[0].h, surface(&b.h, q).0);
                    // Под мостом и насыпью бывает второй склон: он не из этого куска.
                    assert!((own - far).abs() <= most + 1e-3 || (own - far).abs() > 2.0, "{c:?}: {own} и {far}");
                }
            }
        }
        assert!(cells > 5000 && sheets * 6 < cells, "клеток {cells}, кусков {sheets}");
    }

    /// Косая кромка: срезы делят клетку без остатка, и линия идёт прямо через границы клеток.
    #[test]
    fn slanted_edge_is_straight() {
        for run in 2..=8 {
            let r = region(|[x, y, z]| if y > G { B::Air } else if z > (x + 40).div_euclid(run) - 40 / run + 12 { B::Walk } else { B::Asphalt });
            let area = |p: &[[f32; 2]]| (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f32>().abs() / 2.0;
            let mut cut = 0;
            for c in (0..S).flat_map(|x| (0..S).map(move |z| [x, G, z])) {
                let mut own = SQUARE.to_vec();
                let mut sum = 0.0;
                for b in bites(&r, c) {
                    cut += 1;
                    sum += area(&clip(&own, &b, true));
                    own = clip(&own, &b, false);
                    // Точки среза лежат на прямой с наклоном один к run.
                    let line = |p: [f32; 2]| (c[2] as f32 + p[1]) * run as f32 - (c[0] as f32 + p[0]);
                    assert!((line(b.a) - line(b.b)).abs() < 1e-3, "наклон один к {run}: {b:?}");
                }
                assert!((sum + area(&own) - 1.0).abs() < 1e-4);
            }
            assert!(cut > 0);
        }
    }

    /// Разбитое окно забирает с собой переплёт и наличник, снесённая стена — пояса.
    #[test]
    fn relief_goes_with_its_block() {
        let count = |glass: B, wall: B| {
            let r = region(move |[x, y, z]| {
                if y <= G {
                    B::Asphalt
                } else if z == 12 && (4..20).contains(&x) && y < 17 {
                    if (10..12).contains(&x) && (10..12).contains(&y) { glass } else { wall }
                } else {
                    B::Air
                }
            });
            mesher::build(&r, Detail::Fine, crate::decor::Trim::None, true)[0].solid.tint.iter().filter(|t| t[3] == L::Trim as u8).count()
        };
        let (whole, broken) = (count(B::Glass, B::Stucco), count(B::Air, B::Stucco));
        assert!(whole > broken && broken > 0, "{whole} {broken}");
        assert_eq!(count(B::Air, B::Air), 0);
    }

    /// Перемычка над разбитым окном остаётся кирпичом, а балкон становится тонкой плитой.
    #[test]
    fn lintel_is_not_a_slab() {
        let r = region(|[x, y, z]| {
            if y <= G {
                B::Asphalt
            } else if z == 12 && (2..30).contains(&x) && y < 25 {
                if x == 8 && (9..12).contains(&y) { B::Air } else { B::Brick }
            } else if z == 13 && x == 8 && y < 25 {
                B::Brick
            } else if z == 11 && (14..18).contains(&x) && y == 12 {
                B::Concrete
            } else {
                B::Air
            }
        });
        let k = Shell::new(&r, true);
        assert_eq!(k.of([8, 12, 12]), Kind::Plain);
        assert_eq!(k.of([15, 12, 11]), Kind::Slab);
    }

    /// Линия поля лежит на траве, козырёк над дверью тонкий, обломки — куча, а потолок под скатной крышей плоский.
    #[test]
    fn small_forms_are_not_cubes() {
        let r = region(|[x, y, z]| match [x, y, z] {
            [_, G, 5] => B::Chalk,
            [_, 0..=G, _] => B::Grass,
            [10, 9 | 10, 20] => B::Door,
            [8..=12, 9..=13, 20] => B::Brick,
            [10, 11, 19] => B::Metal,
            [4, 9, 19] => B::Gravel,
            // Дом с крышей того же материала, что и потолок.
            [16..=29, 12, 10..=22] => B::Roof,
            [16..=29, y, z] if y == 13 + (z - 10).min(22 - z) && (10..=22).contains(&z) => B::Roof,
            _ => B::Air,
        });
        let k = Shell::new(&r, true);
        assert_eq!([k.of([7, G, 5]), k.of([10, 11, 19]), k.of([4, 9, 19])], [Kind::Paint, Kind::Hood, Kind::Heap]);
        assert_eq!(cover(&r, [7, G, 5]), Some(B::Grass));
        assert!((12..21).all(|z| !k.of([22, 12, z]).slope() && k.of([22, 13 + (z - 10).min(22 - z), z]).slope()));
    }
}
