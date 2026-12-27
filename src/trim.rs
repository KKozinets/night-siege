//! Отделка домов снаружи: цоколь, пояса и карнизы, углы, наличники и отливы, козырьки, водостоки, парапеты, вентиляция и антенны.
//! Что ставить, зависит от материала стены: у панельного дома отливы и кондиционеры, у оштукатуренного русты, у деревянного доски.
use crate::blocks::*;
use crate::mesher::{S, SKY, trunk};
use crate::relief::*;
use world::*;

/// Чем отделана стена.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Panel,
    /// Белый кирпич пятиэтажек: из отделки только отливы.
    Plain,
    Brick,
    Stucco,
    Wood,
}
fn style(b: B) -> Option<Style> {
    Some(match b {
        B::Panel | B::PanelB | B::PanelT | B::Concrete => Style::Panel,
        B::BrickW => Style::Plain,
        B::Brick | B::BrickY | B::Clinker => Style::Brick,
        B::Stucco | B::StuccoG | B::StuccoR | B::StuccoB | B::StuccoY | B::Granite => Style::Stucco,
        B::Wood | B::WoodD | B::Siding => Style::Wood,
        _ => return None,
    })
}

impl Ctx<'_> {
    /// Клетка на улице: не комната и не тёмный зал.
    fn street(&self, f: Cell) -> bool {
        !full(self.get(f)) && !pane(self.get(f)) && !is_door(self.get(f)) && self.l.of(self.r, f).0 >= 9 && indoors(f, &|c| self.r.get(c)).is_none()
    }
    /// Стена, которую рисует куб. Отдельный столб — брус тоньше клетки: доски вокруг него висели бы в воздухе.
    fn wall(&self, c: Cell) -> Option<Style> {
        self.style(c).filter(|_| !self.k.carved(c) && !trunk(self.r, c))
    }
    /// Отделка клетки. Столб в углу деревянного дома — та же обшивка.
    fn style(&self, c: Cell) -> Option<Style> {
        let b = self.get(c);
        if b == B::Log && post(c, &|c| self.r.get(c)) { Some(Style::Wood) } else { style(b) }
    }
}

/// Полоса вдоль стены: низ, верх, вынос внизу и вверху в долях блока и слой.
/// Под узкой ступенькой тень видна только вблизи, где карта теней подробная, и на ходу она то пропадает, то появляется. Поэтому вместо ступенек у пояса скос.
type Belt = (i32, i32, i32, i32, L);

/// Какие пояса идут по этой клетке стены со стороны dir.
fn belts(x: &Ctx, c: Cell, dir: usize) -> &'static [Belt] {
    let f = add(c, DIRS[dir]);
    let foot = c[1] == G + 1;
    if !foot && (c[1] % FLOOR != 0 || c[1] <= G) || full(x.get(f)) {
        return &[];
    }
    let Some(s) = x.wall(c).filter(|_| x.street(f)) else { return &[] };
    if foot {
        // Цоколь стоит на земле.
        return if !full(x.get(up(f, -1))) {
            &[]
        } else if x.get(c) == B::Granite {
            &[(0, 40, 4, 4, L::Granite)]
        } else {
            // Выступает дальше досок и рустов, которые в него упираются.
            &[(0, 26, 4, 4, L::Concrete)]
        };
    }
    let (above, next) = (up(c, 1), up(c, 2));
    let crown = x.k.of(above).slope() || !full(x.get(above)) && !pane(x.get(above)) || !full(x.get(next)) && !pane(x.get(next)) && !is_door(x.get(next));
    let b = x.get(c);
    let belt = b != x.get(above) && b != x.get(up(c, -1)) && full(x.get(above));
    match s {
        Style::Stucco | Style::Brick if crown => &[(34, 55, 3, 16, L::Trim), (55, 64, 16, 16, L::Trim)],
        Style::Stucco | Style::Brick if c[1] == G + FLOOR || belt => &[(44, 53, 2, 8, L::Trim), (53, 58, 8, 8, L::Trim)],
        Style::Plain | Style::Panel if crown => &[(48, 64, 6, 6, L::Concrete)],
        Style::Plain if belt => &[(50, 58, 5, 5, L::Trim)],
        Style::Wood if crown || c[1] == G + FLOOR => &[(40, 56, 3, 3, L::Trim)],
        _ => &[],
    }
}

fn belt(x: &Ctx, c: Cell, dir: usize, out: &mut Out) {
    let list = belts(x, c, dir);
    if list.is_empty() {
        return;
    }
    let (d, n, axis) = (DIRS[dir], dir / 2, 2 - dir / 2);
    let g = x.glow(add(c, d));
    let ends = across(d).map(|e| {
        let side = add(c, e);
        // Входящий угол упирается в стену, выступающий продолжается на вынос: там его встречает пояс другой стороны.
        let wrap = !full(x.get(side)) && x.street(side);
        let meets = full(x.get(add(side, d))) || wrap || belts(x, side, dir) == list;
        (e[axis] > 0, wrap, !meets)
    });
    for (k, &(y0, y1, foot, w, layer)) in list.iter().enumerate() {
        let base = c.map(|v| v * Q);
        if foot != w {
            slant(out, base, dir, (y0, y1), (foot, w), layer, g, ends);
            continue;
        }
        let (mut lo, mut hi) = ([base[0], base[1] + y0, base[2]], [base[0] + Q, base[1] + y1, base[2] + Q]);
        if dir.is_multiple_of(2) { (lo[n], hi[n]) = (hi[n], hi[n] + w) } else { (lo[n], hi[n]) = (lo[n] - w, lo[n]) }
        let mut skip = vec![dir ^ 1];
        // Низ закрыт скосом под ним.
        if k > 0 && list[k - 1].1 == y0 && list[k - 1].3 == w {
            skip.push(3);
        }
        for (front, wrap, cap) in ends {
            if wrap {
                if front { hi[axis] += w } else { lo[axis] -= w }
            }
            if !cap {
                skip.push(axis * 2 + usize::from(!front));
            }
        }
        if c[1] == G + 1 {
            skip.push(3);
        }
        out.bar(lo, hi, axis, layer, g, &skip);
    }
}

/// Скошенная часть пояса: внизу вынос foot, вверху head. ends — концы вдоль стены: в какую сторону, огибает ли угол, закрыт ли торцом.
fn slant(out: &mut Out, base: Cell, dir: usize, (y0, y1): (i32, i32), (foot, head): (i32, i32), layer: L, g: Glow, ends: [(bool, bool, bool); 2]) {
    let (n, axis) = (dir / 2, 2 - dir / 2);
    let out_of = |w: i32| if dir.is_multiple_of(2) { base[n] + Q + w } else { base[n] - w };
    // Точка на t вдоль стены, на высоте y и с выносом w.
    let at = |t: i32, y: i32, w: i32| {
        let mut p = [0; 3];
        (p[axis], p[1], p[n]) = (t, base[1] + y, out_of(w));
        p
    };
    let pair = |p: Cell| [p[(axis + 1) % 3], p[(axis + 2) % 3]];
    let way = DIRS[dir];
    let (low, high, wall) = (at(0, y0, foot), at(0, y1, head), at(0, y0, 0));
    let ab = (base[axis], base[axis] + Q);
    // Скос смотрит наружу и вниз.
    out.edge(axis, ab, pair(low), pair(high), pair([way[0], -1, way[2]]), layer, g, 205);
    out.edge(axis, ab, pair(wall), pair(low), pair([0, -1, 0]), layer, g, 150);
    for (front, wrap, cap) in ends {
        let (end, s) = if front { (base[axis] + Q, 1) } else { (base[axis], -1) };
        let mut side = [0.0; 3];
        side[axis] = s as f32;
        if wrap {
            // На угле две стороны сходятся по косой.
            let p = [at(end, y0, foot), at(end, y1, head), at(end + s * head, y1, head), at(end + s * foot, y0, foot)].map(real);
            out.facing(p, [way[0] as f32, -1.0, way[2] as f32], layer, g, 205);
            let p = [at(end, y0, 0), at(end, y0, foot), at(end + s * foot, y0, foot), at(end + s * foot, y0, 0)].map(real);
            out.facing(p, [0.0, -1.0, 0.0], layer, g, 150);
        } else if cap {
            out.facing([at(end, y0, 0), at(end, y0, foot), at(end, y1, head), at(end, y1, 0)].map(real), side, layer, g, 235);
        }
    }
}

/// Капельник из жести по краю плоской крыши.
fn eave(x: &Ctx, c: Cell, out: &mut Out) {
    if x.get(c) != B::Roof || x.k.carved(c) || full(x.get(up(c, 1))) || !full(x.get(up(c, -1))) {
        return;
    }
    let base = c.map(|v| v * Q);
    for dir in SIDES.into_iter().filter(|d| x.street(add(c, DIRS[*d]))) {
        let (n, axis) = (dir / 2, 2 - dir / 2);
        let (mut lo, mut hi) = ([base[0], base[1] + 54, base[2]], [base[0] + Q, base[1] + Q + 4, base[2] + Q]);
        if dir.is_multiple_of(2) { (lo[n], hi[n]) = (hi[n] - 9, hi[n] + 6) } else { (lo[n], hi[n]) = (lo[n] - 6, lo[n] + 9) }
        for e in across(DIRS[dir]).into_iter().filter(|e| x.street(add(c, *e))) {
            if e[axis] > 0 { hi[axis] += 6 } else { lo[axis] -= 6 }
        }
        out.bar(lo, hi, axis, L::Tin, x.glow(add(c, DIRS[dir])), &[]);
    }
}

/// Крышка из жести на верхнем ряду стены: парапет, труба, забор.
fn coping(x: &Ctx, c: Cell, out: &mut Out) {
    let above = up(c, 1);
    if c[1] <= G + 1 || x.get(above) != B::Air || x.l.of(x.r, above).0 < 11 || !facade(x.get(c)) && x.get(c) != B::Concrete {
        return;
    }
    let base = c.map(|v| v * Q);
    let (mut lo, mut hi) = ([base[0], base[1] + Q, base[2]], [base[0] + Q, base[1] + Q + 5, base[2] + Q]);
    let mut skip = vec![];
    for dir in SIDES {
        let n = add(c, DIRS[dir]);
        if full(x.get(n)) {
            skip.push(dir);
        } else if dir.is_multiple_of(2) {
            hi[dir / 2] += 5;
        } else {
            lo[dir / 2] -= 5;
        }
    }
    if skip.len() < 4 {
        let axis = if skip.contains(&0) || skip.contains(&1) { 0 } else { 2 };
        out.bar(lo, hi, axis, L::Tin, x.glow(above), &skip);
    }
}

/// Выступающий угол дома: русты у оштукатуренного, доски у деревянного.
fn corner(x: &Ctx, c: Cell, s: Style, (a, b): (usize, usize), out: &mut Out) {
    let base = c.map(|v| v * Q);
    // Кусок угла на стороне dir: длина вдоль стены от угла, от y0 до y1, вынос w.
    let mut piece = |dir: usize, other: usize, len: i32, y0: i32, y1: i32, w: i32, flat: bool| {
        let (n, axis) = (dir / 2, other / 2);
        let (mut lo, mut hi) = (base, base.map(|v| v + Q));
        (lo[1], hi[1]) = (base[1] + y0, base[1] + y1);
        if dir.is_multiple_of(2) { (lo[n], hi[n]) = (hi[n], hi[n] + w) } else { (lo[n], hi[n]) = (lo[n] - w, lo[n]) }
        if other.is_multiple_of(2) { (lo[axis], hi[axis]) = (hi[axis] - len, hi[axis] + w) } else { (lo[axis], hi[axis]) = (lo[axis] - w, lo[axis] + len) }
        let g = x.glow(add(c, DIRS[dir]));
        for (d, ao) in [(dir, 240), (other ^ 1, 215), (3, 150)] {
            if d != 3 || !flat {
                out.side(d, if flat { 1 } else if d == other ^ 1 { n } else { axis }, lo, hi, L::Trim, g, ao);
            }
        }
    };
    match s {
        Style::Wood => {
            piece(a, b, 10, 0, Q, 3, true);
            piece(b, a, 10, 0, Q, 3, true);
        }
        Style::Stucco if x.get(c) != B::Granite => {
            for j in 0..2 {
                let (la, lb) = if j == 0 { (38, 22) } else { (22, 38) };
                piece(a, b, la, j * 32 + 1, j * 32 + 29, 3, false);
                piece(b, a, lb, j * 32 + 1, j * 32 + 29, 3, false);
            }
        }
        _ => {}
    }
}

/// Водосточная труба у угла: от карниза до земли, если стена на всём пути цела и ничто не выступает.
fn drain(x: &Ctx, c: Cell, (a, b): (usize, usize), out: &mut Out) {
    let h = hash([c[0], 0, c[2]]);
    if c[1] != G + 1 || h % 5 > 2 {
        return;
    }
    let (dir, other) = if h & 8 == 0 { (a, b) } else { (b, a) };
    let front = |y: i32| add([c[0], y, c[2]], DIRS[dir]);
    let top = (c[1]..NY - 2).find(|&y| !full(x.get([c[0], y, c[2]])) || x.get(front(y)) != B::Air || x.k.carved([c[0], y, c[2]])).unwrap_or(NY - 2);
    if top - c[1] < 3 || !full(x.get(front(G))) {
        return;
    }
    let g = x.glow(front((c[1] + top) / 2));
    let (n, axis) = (dir / 2, other / 2);
    let sign = |d: usize| 1 - 2 * (d as i32 % 2);
    let edge = |d: usize| (c[d / 2] + (d as i32 + 1) % 2) * Q;
    let mut mid = [0; 3];
    mid[n] = edge(dir) + sign(dir) * 9;
    mid[axis] = edge(other) - sign(other) * 24;
    // Шесть граней: у оси Y плоскость (z, x).
    let ring = [(5, 0), (3, 4), (-3, 4), (-5, 0), (-3, -4), (3, -4)].map(|(p, q)| [mid[2] + p, mid[0] + q]);
    let (y0, y1) = (c[1] * Q + 12, top * Q);
    for k in 0..6 {
        let (p, q) = (ring[k], ring[(k + 1) % 6]);
        out.edge(1, (y0, y1), p, q, [p[0] + q[0] - 2 * mid[2], p[1] + q[1] - 2 * mid[0]], L::Tin, g, 235);
    }
    let mut bar = |r: i32, y0: i32, y1: i32, push: i32| {
        let (mut lo, mut hi) = (mid, mid);
        for i in [0, 2] {
            (lo[i], hi[i]) = (mid[i] - r, mid[i] + r);
        }
        (lo[1], hi[1]) = (y0, y1);
        if dir.is_multiple_of(2) { hi[n] += push } else { lo[n] -= push }
        out.bar(lo, hi, axis, L::Tin, g, &[]);
    };
    // Отвод внизу, воронка наверху, хомуты.
    bar(5, y0 - 8, y0 + 2, 10);
    bar(8, y1 - 12, y1, 0);
    for y in (c[1] + 2..top - 1).step_by(3) {
        bar(6, y * Q, y * Q + 3, 0);
    }
}

/// Проём в стене: окно или дверь. Первая клетка, размер, ось вдоль стены.
struct Gap {
    c: Cell,
    w: i32,
    h: i32,
    axis: usize,
}

/// Проём, у которого эта клетка — нижний левый угол.
fn gap(x: &Ctx, c: Cell, same: fn(B) -> bool) -> Option<Gap> {
    let get = |c: Cell| x.r.get(c);
    let axis = if wall_along_x(c, &get, same) { 0 } else { 2 };
    let e = if axis == 0 { [1, 0, 0] } else { [0, 0, 1] };
    let is = |a: i32, h: i32| same(get(up(far(c, e, a), h)));
    if is(-1, 0) || is(0, -1) {
        return None;
    }
    let w = (1..12).find(|&a| !is(a, 0)).unwrap_or(12);
    let h = (1..4).find(|&h| !(0..w).all(|a| is(a, h))).unwrap_or(4);
    Some(Gap { c, w, h, axis })
}
impl Gap {
    /// Брусок на стене вокруг проёма: вдоль от a0 до a1, по высоте от y0 до y1, наружу от t0 до t1.
    fn bar(&self, out: &mut Out, dir: usize, (a0, a1): (i32, i32), (y0, y1): (i32, i32), (t0, t1): (i32, i32), layer: L, g: Glow, skip: &[usize]) {
        let (n, axis) = (dir / 2, self.axis);
        let (mut lo, mut hi) = ([0; 3], [0; 3]);
        (lo[axis], hi[axis]) = (self.c[axis] * Q + a0, self.c[axis] * Q + a1);
        (lo[1], hi[1]) = (self.c[1] * Q + y0, self.c[1] * Q + y1);
        let p = self.c[n] * Q;
        if dir.is_multiple_of(2) { (lo[n], hi[n]) = (p + Q + t0, p + Q + t1) } else { (lo[n], hi[n]) = (p - t1, p - t0) }
        out.bar(lo, hi, if y1 - y0 > a1 - a0 { 1 } else { axis }, layer, g, skip);
    }
    /// Стороны, с которых проём видно с улицы.
    fn fronts(&self, x: &Ctx) -> Vec<usize> {
        let n = 2 - self.axis;
        [n * 2, n * 2 + 1].into_iter().filter(|&d| x.street(add(self.c, DIRS[d]))).collect()
    }
    /// Стена с обеих сторон.
    fn framed(&self, x: &Ctx) -> bool {
        let e = DIRS[self.axis * 2];
        full(x.get(far(self.c, e, -1))) && full(x.get(far(self.c, e, self.w)))
    }
}

/// Наличник: боковые доски и верхняя. Доска идёт вверх, пока рядом стена: у балконной двери дальше начинается окно.
fn casing(q: &Gap, x: &Ctx, out: &mut Out, dir: usize, (wide, thick, head): (i32, i32, i32), layer: L, g: Glow) {
    let (w, h) = (q.w * Q, q.h * Q);
    if wide > 0 {
        for (a, b, n) in [(-wide, 0, -1), (w, w + wide, q.w)] {
            let side = far(q.c, DIRS[q.axis * 2], n);
            // Круглый столб стеной не считается, а в углу место доски занимает соседняя стена.
            let firm = |c: Cell| full(x.get(c)) && !trunk(x.r, c) && !full(x.get(add(c, DIRS[dir])));
            let y = (0..q.h).take_while(|y| firm(up(side, *y))).count() as i32;
            q.bar(out, dir, (a, b), (0, y * Q), (0, thick), layer, g, &if y < q.h { vec![dir ^ 1, 3] } else { vec![dir ^ 1, 2, 3] });
        }
    }
    if head > 0 {
        // Верхняя доска заходит за бока, только если там стена, а не соседнее окно.
        let past = |n: i32| {
            let side = far(q.c, DIRS[q.axis * 2], n);
            if full(x.get(up(side, q.h))) && full(x.get(up(side, q.h - 1))) { wide + 3 } else { 0 }
        };
        // Под выступающей плитой доске места нет, а на стекле над дверью ей не за что держаться.
        let above = |a: i32| up(far(q.c, DIRS[q.axis * 2], a), q.h);
        if (0..q.w).any(|a| !full(x.get(above(a))) || full(x.get(add(above(a), DIRS[dir])))) {
            return;
        }
        q.bar(out, dir, (-past(-1), w + past(q.w)), (h, h + head), (0, thick + 2), layer, g, &[dir ^ 1]);
    }
}

fn window(x: &Ctx, c: Cell, out: &mut Out) {
    let Some(q) = gap(x, c, pane) else { return };
    let e = DIRS[q.axis * 2];
    let (w, h) = (q.w * Q, q.h * Q);
    let g = x.glow(c);
    // Переплёт: бруски на стыках стёкол, видны и из комнаты.
    let glass = |a: i32, y: i32| x.get(up(far(c, e, a), y)) != B::Planks;
    let dir = (2 - q.axis) * 2;
    for a in 1..q.w {
        if (0..q.h).all(|y| glass(a - 1, y) && glass(a, y)) {
            q.bar(out, dir, (a * Q - 4, a * Q + 4), (0, h), (-Q / 2 - 4, -Q / 2 + 4), L::Trim, g, &[2, 3]);
        }
    }
    if q.h == 2 && (0..q.w).all(|a| glass(a, 0) && glass(a, 1)) {
        // Поперечина уходит вместе со створкой: в распахнутом столбце её нет.
        let shut = |a: &i32| x.get(far(c, e, *a)) != B::Sash;
        let mut a = 0;
        while a < q.w {
            let n = (a..q.w).take_while(shut).count() as i32;
            if n > 0 {
                q.bar(out, dir, (a * Q, (a + n) * Q), (Q - 3, Q + 4), (-Q / 2 - 4, -Q / 2 + 4), L::Trim, g, &[q.axis * 2, q.axis * 2 + 1]);
            }
            a += n.max(1);
        }
    }
    if !q.framed(x) || q.h > 3 {
        return;
    }
    let Some(s) = x.style(far(c, e, -1)).or_else(|| x.style(up(c, -1))) else { return };
    for dir in q.fronts(x) {
        let g = x.glow(add(c, DIRS[dir]));
        // У стекла от самой земли и над балконной дверью отлива нет.
        let low = full(x.get(up(add(c, DIRS[dir]), -1))) || (0..q.w).any(|a| !full(x.get(up(far(c, e, a), -1))));
        let sill = |out: &mut Out, side: i32, high: i32, deep: i32, l: L| if !low { q.bar(out, dir, (-side, w + side), (-high, 0), (0, deep), l, g, &[dir ^ 1]) };
        match s {
            Style::Wood => {
                casing(&q, x, out, dir, (9, 3, 11), L::Trim, g);
                sill(out, 11, 5, 7, L::Trim);
            }
            Style::Stucco => {
                casing(&q, x, out, dir, (8, 3, 9), L::Trim, g);
                sill(out, 10, 6, 8, L::Trim);
            }
            Style::Brick => {
                casing(&q, x, out, dir, (0, 2, 12), L::Trim, g);
                sill(out, 6, 6, 8, L::Trim);
            }
            Style::Plain | Style::Panel => {
                sill(out, 3, 3, 7, L::Tin);
                // Кондиционер под окном, у редкой квартиры.
                let low = add(up(c, -1), DIRS[dir]);
                if c[1] > G + FLOOR && hash(c).is_multiple_of(11) && x.get(low) == B::Air && full(x.get(up(c, -1))) {
                    q.bar(out, dir, (6, 58), (-50, -14), (3, 22), L::Enamel, g, &[dir ^ 1]);
                    q.bar(out, dir, (10, 54), (-46, -18), (22, 23), L::Tin, g, &[dir ^ 1]);
                }
            }
        }
    }
}

fn doorway(x: &Ctx, c: Cell, out: &mut Out) {
    let Some(q) = gap(x, c, is_door).filter(|q| q.h >= 2 && q.framed(x)) else { return };
    let Some(s) = x.style(far(c, DIRS[q.axis * 2], -1)) else { return };
    for dir in q.fronts(x) {
        let (d, e) = (DIRS[dir], DIRS[q.axis * 2]);
        let g = x.glow(add(c, d));
        casing(&q, x, out, dir, if s == Style::Wood { (8, 3, 10) } else { (7, 3, 8) }, if matches!(s, Style::Panel | Style::Plain) { L::Concrete } else { L::Trim }, g);
        // Козырёк, если его не построил сам дом: наклонный лист на двух подкосах.
        let bare = (-1..=q.w).all(|a| (0..3).all(|h| !full(x.get(add(up(far(c, e, a), 1 + h), d)))));
        if c[1] != G + 1 || !bare || !full(x.get(up(c, 2))) || !full(x.get(up(c, 3))) {
            continue;
        }
        let (n, axis) = (dir / 2, q.axis);
        let sign = 1 - 2 * (dir as i32 % 2);
        let plane = (c[n] + (dir as i32 + 1) % 2) * Q;
        // Точка профиля: вынос от стены и высота над дверью.
        let at = |t: i32, y: i32| {
            let (t, y) = (plane + sign * t, (c[1] + q.h) * Q + y);
            if axis == 0 { [y, t] } else { [t, y] }
        };
        let want = |t: i32, y: i32| if axis == 0 { [y, t * sign] } else { [t * sign, y] };
        let (a, b) = (c[axis] * Q - 16, (c[axis] + q.w) * Q + 16);
        out.edge(axis, (a, b), at(0, 34), at(54, 22), want(0, 1), L::Tin, g, 255);
        out.edge(axis, (a, b), at(0, 30), at(54, 18), want(0, -1), L::Tin, g, 150);
        out.edge(axis, (a, b), at(54, 18), at(54, 22), want(1, 0), L::Tin, g, 235);
        for a in [a + 6, b - 10] {
            out.edge(axis, (a, a + 4), at(0, 2), at(44, 20), want(1, -1), L::Tin, g, 170);
            out.edge(axis, (a, a + 4), at(0, 2), at(44, 20), want(-1, 1), L::Tin, g, 170);
        }
    }
}

/// На плоской крыше, где просторно: вентиляционный короб с зонтом или телевизионная антенна.
fn rooftop(x: &Ctx, c: Cell, out: &mut Out) {
    let k = hash([c[0], c[1] + 7, c[2]]) % 150;
    let clear = |n: i32| (-n..=n).all(|a| (-n..=n).all(|b| x.get(add(c, [a, 0, b])) == B::Roof && (1..4).all(|h| x.get(add(c, [a, h, b])) == B::Air)));
    if k > 3 || c[1] < G + 2 * FLOOR || !clear(1) || x.l.of(x.r, up(c, 1)).0 < SKY {
        return;
    }
    let base = [c[0] * Q + 32, (c[1] + 1) * Q, c[2] * Q + 32];
    let g = x.glow(up(c, 1));
    let mut bar = |a: Cell, b: Cell, l: L| out.bar(add(base, a), add(base, b), if b[0] - a[0] >= b[2] - a[2] { 0 } else { 2 }, l, g, &[]);
    if k > 0 {
        bar([-14, 0, -14], [14, 42, 14], L::Concrete);
        bar([-9, 42, -9], [9, 50, 9], L::Roof);
        bar([-20, 50, -20], [20, 55, 20], L::Tin);
    } else {
        bar([-2, 0, -2], [2, 178, 2], L::Tin);
        for (y, r) in [(168, 22), (152, 28), (136, 34)] {
            bar([-r, y, -1], [r, y + 2, 1], L::Tin);
        }
        bar([-1, 151, -30], [1, 153, 30], L::Tin);
    }
}

/// Вся отделка чанка, который начинается на высоте y0.
pub(crate) fn build(x: &Ctx, y0: i32, out: &mut Out) {
    for z in x.r.z..x.r.z + S {
        for u in x.r.x..x.r.x + S {
            for y in y0.max(G + 1)..(y0 + S).min(NY - 4) {
                let c = [u, y, z];
                let b = x.get(c);
                if b == B::Air || x.k.carved(c) {
                    continue;
                }
                if pane(b) {
                    window(x, c, out);
                } else if is_door(b) {
                    doorway(x, c, out);
                } else if b == B::Roof {
                    rooftop(x, c, out);
                    eave(x, c, out);
                }
                let Some(s) = x.wall(c) else { continue };
                let bare = SIDES.map(|d| !full(x.get(add(c, DIRS[d]))));
                if bare == [false; 4] {
                    continue;
                }
                for (i, dir) in SIDES.into_iter().enumerate() {
                    if bare[i] {
                        belt(x, c, dir, out);
                    }
                }
                coping(x, c, out);
                for a in 0..2 {
                    for b in 2..4 {
                        let (da, db) = (SIDES[a], SIDES[b]);
                        // Откос разбитого окна или двери тоже угол, но за проёмом стена продолжается.
                        let open = |d: usize| x.street(add(c, DIRS[d])) && (2..5).all(|n| !full(x.get(far(c, DIRS[d], n))));
                        if bare[a] && bare[b] && open(da) && open(db) {
                            corner(x, c, s, (da, db), out);
                            drain(x, c, (da, db), out);
                        }
                    }
                }
            }
        }
    }
}
