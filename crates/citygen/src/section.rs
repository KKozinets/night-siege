//! Жилой дом в несколько этажей: один подъезд с лестничной клеткой, квартирами, магазинами внизу, подвалом и крышей.
//!
//! Этаж сначала сплошной, потом в нём вырезают лестницу, квартиры и залы: стены получаются там, где ничего не вырезано.
//! Тело дома у каждого этажа своё: верхние отступают от улицы или от торца, и на уступе терраса. Спереди к телу
//! приставляют выступы (`swell`): ризалит, эркер, круглую башенку.
use crate::chambers::ROOMY;
use crate::city::*;
use crate::houses::*;
use crate::roads;
use crate::roofs::*;
use crate::rooms::*;
use world::*;

/// Лестница и сколько у неё места.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Climb {
    /// Два марша с площадкой у задней стены.
    Deep,
    /// То же вдоль дома.
    Wide,
    /// Широкий марш в зале прямо за входом: так строили невысокие дома.
    Hall,
}

/// Лестничная клетка без стен.
#[derive(Clone, Copy)]
struct Core {
    kind: Climb,
    r: Rect,
}
impl Core {
    /// Откуда на этаже можно войти в квартиру.
    fn landing(&self) -> Vec<Rect> {
        let r = self.r;
        match self.kind {
            Climb::Deep => vec![Rect::new(r.x0, r.z0, r.x1, r.z0 + 1)],
            Climb::Wide => vec![Rect::new(r.x0, r.z0, r.x0 + 1, r.z1)],
            Climb::Hall => vec![Rect::new(r.x0 + 2, r.z0, r.x1, r.z1), Rect::new(r.x0, r.z0, r.x0 + 1, r.z0 + 1), Rect::new(r.x0, r.z0 + 5, r.x0 + 1, r.z1)],
        }
    }
    fn shell(&self) -> Rect {
        Rect::new(self.r.x0 - 1, self.r.z0 - 1, self.r.x1 + 1, self.r.z1 + 1)
    }
}

/// Квартира или магазин: части площади, у соседних общая стена.
struct Unit {
    parts: Vec<Rect>,
    shop: bool,
}

/// Чем отличается дом, кроме облика и высоты.
#[derive(Clone, Copy, Default)]
pub(crate) struct Build {
    pub shops: bool,
    /// Стоит сам по себе: окна есть и в торцах, углы бывают срезаны.
    pub lone: bool,
    /// Сколько клеток перед фасадом свободно под выступы и крыльцо.
    pub yard: i32,
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

impl City {
    fn carve(&mut self, p: Pen, y: i32, r: Rect, inner: &dyn Fn(i32, i32) -> bool) {
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                if inner(u, v) {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, B::Air));
                }
            }
        }
    }

    /// Два марша шириной в две клетки и площадка на полпути. o — первая ступень с краю, a — куда идёт первый марш, b — поперёк.
    /// Приходят на следующий этаж рядом с тем местом, откуда ушли.
    pub(crate) fn turn(&mut self, p: Pen, y: i32, o: (i32, i32), a: (i32, i32), b: (i32, i32)) {
        for k in 0..5 {
            for i in 0..4 {
                let c = (o.0 + a.0 * i + b.0 * k, o.1 + a.1 * i + b.1 * k);
                self.put(p, c.0, y + 3, c.1, B::Air);
                if i > 1 {
                    self.put(p, c.0, y + 1, c.1, B::Tile);
                } else if k == 2 {
                    // Стена между маршами.
                    (0..4).for_each(|h| self.put(p, c.0, y + h, c.1, B::Wallpaper));
                } else {
                    self.put(p, c.0, y + if k < 2 { i } else { 3 - i }, c.1, B::Stair);
                }
                // В самом низу под первым маршем и площадкой глухо.
                if y < G && (i > 1 || i == 1 && k < 2) {
                    self.put(p, c.0, y, c.1, B::Concrete);
                }
            }
        }
    }
    fn climb(&mut self, p: Pen, y: i32, core: &Core) {
        let r = core.r;
        match core.kind {
            Climb::Deep => self.turn(p, y, (r.x0, r.z0 + 2), (0, 1), (1, 0)),
            Climb::Wide => self.turn(p, y, (r.x0 + 2, r.z1), (1, 0), (0, -1)),
            Climb::Hall => (0..2).for_each(|k| self.flight(p, y, (r.x0 + k, r.z0 + 2), (0, 1))),
        }
    }

    /// Двери, через которые с площадки попадают в прямоугольник: клетка двери и шаг внутрь.
    fn doors_to(&self, p: Pen, y: i32, halls: &[Rect], area: Rect) -> Vec<((i32, i32), (i32, i32))> {
        let mut out = vec![];
        for h in halls {
            for u in h.x0..=h.x1 {
                for v in h.z0..=h.z1 {
                    for d in SIDES {
                        let (w, n) = ((u + d.0, v + d.1), (u + 2 * d.0, v + 2 * d.1));
                        if !halls.iter().any(|h| h.has(w.0, w.1)) && area.has(n.0, n.1) && self.look(p, n.0, y, n.1) == B::Air && self.look(p, w.0, y, w.1) == B::Wallpaper {
                            out.push((w, d));
                        }
                    }
                }
            }
        }
        out
    }

    /// Подъезд жилого дома.
    pub(crate) fn section(&mut self, r: Rect, face: u8, floors: i32, look: &Look, own: Build) {
        self.build(r);
        let Build { shops, lone, yard } = own;
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let mut p = Pen::new(r, face);
        if self.r.chance(0.5) {
            p = p.mirror(w);
        }
        let sloped = look.pitched();
        let mut can = vec![];
        if d >= 13 && w >= 14 {
            can.extend([Climb::Deep; 4]);
        }
        if d >= 12 && w >= 16 {
            can.extend([Climb::Wide; 2]);
        }
        if floors <= 4 || can.is_empty() {
            can.extend([Climb::Hall; 4]);
        }
        let kind = self.r.pick(&can);
        let (cw, ch) = match kind {
            Climb::Deep => (5, 6),
            Climb::Wide => (6, 5),
            Climb::Hall => (4, if d >= 14 { 7 } else { d - 2 }),
        };
        let cv = if kind == Climb::Hall { 1 } else { d - 1 - ch };
        // Лестница между двумя сторонами дома, если в каждой встанет просторная квартира, иначе с краю: на этаже одна квартира.
        let cu = if w >= cw + 19 && self.r.chance(0.8) { self.r.range(9, w - 8 - cw) } else { 1 };
        let core = Core { kind, r: Rect::new(cu, cv, cu + cw - 1, cv + ch - 1) };
        // Над лестницей у края вальма слишком низкая, а в узком доме и пологий скат: на чердак не выйти.
        let look = &Look { top: if cu == 1 && look.top == Top::Hip { Top::Gable } else { look.top }, soft: look.soft && d >= 13, ..*look };
        // Последний столбец левой стороны и первый правой.
        let (lr, rl) = (cu - 2, cu + cw + 1);
        let place = if floors <= 2 && !shops { Kind::Village } else { Kind::Flat };

        // Уступы: с какого этажа дом уже слева и справа (башня между низкими крыльями) или отходит от улицы.
        let never = floors + 1;
        let low = |c: &mut City, k: f32| if floors >= 5 && c.r.chance(k) { floors - c.r.range(1, 2 + floors / 3) } else { never };
        let sl = if cu > 1 { low(self, 0.25) } else { never };
        let sr = if cu > 1 && kind == Climb::Deep { low(self, 0.18) } else { never };
        let step = if d >= 15 && kind != Climb::Hall && floors >= 4 && self.r.chance(0.3) { floors - self.r.range(1, 3) } else { never };
        let set = self.r.range(2, d - 11).min(4);
        let body = |f: i32| {
            let f = f.min(floors - 1);
            Rect::new(if f >= sl { cu - 1 } else { 0 }, if f >= step { set } else { 0 }, if f >= sr { cu + cw } else { w - 1 }, d - 1)
        };
        // Углы фасада: срезаны наискось или уступом.
        let nick = |c: &mut City| (lone && c.r.chance(0.4)).then(|| (c.r.range(2, 4), c.r.chance(0.35)));
        let nicks = [if cu > 1 { nick(self) } else { None }, nick(self)];
        let turret = lone && nicks[1].is_none() && sr == never && step == never && w - 2 - rl >= 5 && floors < 12 && self.r.chance(0.45);
        let cut = |f: i32, u: i32, v: i32| [(nicks[0], u), (nicks[1], w - 1 - u)].iter().any(|(n, a)| n.is_some_and(|(k, notch)| f < step && if notch { *a < k && v < k } else { a + v < k }));
        let inside = |f: i32, u: i32, v: i32| body(f).has(u, v) && !cut(f.min(floors - 1), u, v);
        let edge = |f: i32, u: i32, v: i32| (-1..=1).any(|a| (-1..=1).any(|b| !inside(f, u + a, v + b)));

        // Как этаж делится на квартиры, одинаково по всей высоте: стены встают друг на друга.
        let split = self.r.range(cu + 1, cu + cw - 1);
        // Чаще по квартире на сторону, в большом доме бывает третья.
        let tpl = if w * d >= 440 { self.r.pick(&[0, 0, 0, 2, 3]) } else { 0 };
        let over = self.r.chance(0.5);
        // Проезд во двор, в большом доме в два этажа высотой.
        let arch = (floors > 2 && lr >= 9 && nicks[0].is_none() && self.r.chance(0.2)).then(|| (self.r.range(3, 5), if floors > 4 && self.r.chance(0.6) { 2 } else { 1 }));
        let shop = [shops && self.r.chance(0.75), shops && self.r.chance(0.6)];
        // Магазин в два света.
        let high = [0, 1].into_iter().find(|&s| shop[s] && kind == Climb::Deep && floors >= 3 && sl.min(sr).min(step) > 1 && (s == 1 || cu > 1 && arch.is_none()) && w - 2 - rl >= 4 && self.r.chance(0.35));
        let pier = |along: bool, k: i32| if along { !look.panes.at(k, w) } else { !(lone && look.panes.at(k, d)) };
        let (pa, pb) = match kind {
            Climb::Deep => if cu == 1 { (1, 3) } else { (cu + 1, cu + 3) },
            _ => (cu, cu + 1),
        };
        let mut made: Vec<(i32, Rect)> = vec![];

        for f in 0..=floors {
            let y = G + 1 + f * FLOOR;
            let b = body(f);
            if f > 0 && f < floors {
                // Терраса на крыше нижнего этажа.
                for u in 0..w {
                    for v in 0..d {
                        if inside(f - 1, u, v) && !b.has(u, v) {
                            let rim = edge(f - 1, u, v);
                            self.put(p, u, y - 1, v, if rim { look.trim } else { B::Roof });
                            if rim {
                                self.put(p, u, y, v, look.wall);
                            }
                        }
                    }
                }
            }
            for u in b.x0..=b.x1 {
                for v in b.z0..=b.z1 {
                    if !inside(f, u, v) {
                        continue;
                    }
                    if !edge(f, u, v) {
                        self.put(p, u, y - 1, v, if f == floors && !sloped { B::Roof } else { B::Floor });
                        if f < floors {
                            (0..3).for_each(|h| self.put(p, u, y + h, v, B::Wallpaper));
                        }
                        continue;
                    }
                    let (x, z) = (!inside(f, u - 1, v) || !inside(f, u + 1, v), !inside(f, u, v - 1) || !inside(f, u, v + 1));
                    let (k, len) = if z { (u, w) } else { (v, d) };
                    let blind = !z && (!lone && (u == 0 || u == w - 1) || u != 0 && u != w - 1 && v > cv - 3);
                    let bay = if blind { Bay::Blind } else if x != z && look.panes.at(k, len) { Bay::Pane } else { Bay::Pier };
                    self.put(p, u, y - 1, v, look.skin(k, len, f.min(floors - 1), if f == floors { 2 } else { -1 }, floors, bay));
                    if f < floors {
                        for h in 0..3 {
                            self.put(p, u, y + h, v, if h > 0 && bay == Bay::Pane { B::Glass } else { look.skin(k, len, f, h, floors, bay) });
                        }
                    }
                }
            }
            if f == floors {
                break;
            }
            let inner = |u: i32, v: i32| inside(f, u, v) && !edge(f, u, v);
            let i0 = arch.filter(|a| f < a.1).map_or(b.x0 + 1, |a| a.0 + 2);
            let (i1, i2) = (b.x1 - 1, b.z0 + 1);
            let mut halls = core.landing();
            let mut units: Vec<Unit> = vec![];
            let mut void = None;
            self.carve(p, y, core.r, &inner);
            let (left, right) = (lr - i0 >= 2, i1 - rl >= 2);
            if kind == Climb::Hall {
                let (back, end) = (ch + 2, d - 2);
                let deep = end - back >= 2;
                let whole = |a: i32, b: i32| Rect::new(a, i2, b, end);
                let near = |a: i32, b: i32| Rect::new(a, i2, b, ch);
                let mid = Rect::new(cu, back, cu + cw - 1, end);
                let mut add = |parts: Vec<Rect>, shop: bool| units.push(Unit { parts, shop: shop && f == 0 });
                if deep && tpl % 3 == 1 && end - back >= 3 {
                    add(vec![Rect::new(i0, back, i1, end)], false);
                    add(vec![near(i0, lr)], shop[0]);
                    add(vec![near(rl, i1)], shop[1]);
                } else if deep && tpl % 3 == 2 {
                    add(vec![whole(i0, lr)], shop[0]);
                    add(vec![Rect::new(cu, back, i1, end)], false);
                    add(vec![near(rl, i1)], shop[1]);
                } else {
                    let to = if left && (over || !right) { 0 } else { 1 };
                    for (s, a, b) in [(0, i0, lr), (1, rl, i1)] {
                        add(if deep && s == to { vec![whole(a, b), mid] } else { vec![whole(a, b)] }, shop[s]);
                    }
                }
            } else {
                let front = |a: i32, b: i32| Rect::new(a, i2, b, cv - 2);
                let rear = |a: i32, b: i32| Rect::new(a, cv, b, d - 2);
                let wide = kind == Climb::Wide;
                if f == 0 {
                    halls.push(Rect::new(pa, 1, pb, cv - 1));
                    for (s, a, b, q, some) in [(0, i0, pa - 2, rear(i0, lr), left), (1, pb + 2, i1, rear(rl, i1), right)] {
                        if b - a < 2 {
                            continue;
                        }
                        let one = wide && s == 1 || !shop[s] || self.r.chance(0.5);
                        units.push(Unit { parts: if some && one { vec![front(a, b), q] } else { vec![front(a, b)] }, shop: shop[s] });
                        if some && !one {
                            units.push(Unit { parts: vec![q], shop: false });
                        }
                    }
                } else if let Some(s) = high.filter(|_| f == 1) {
                    void = Some(if s == 0 { front(i0, pa - 2) } else { front(pb + 2, i1) });
                    for r in [if s == 0 { front(pa, i1) } else { front(i0, pb) }, rear(i0, lr), rear(rl, i1)] {
                        units.push(Unit { parts: vec![r], shop: false });
                    }
                } else {
                    let mid = front(cu, cu + cw - 1);
                    let whole = |a: i32, b: i32| Rect::new(a, i2, b, d - 2);
                    let mut add = |parts: Vec<Rect>| units.push(Unit { parts, shop: false });
                    if wide {
                        // К правой задней части с площадки не подойти: она за углом у передней.
                        if left && tpl % 2 == 0 {
                            add(vec![front(i0, i1), rear(rl, i1)]);
                            add(vec![rear(i0, lr)]);
                        } else {
                            if left {
                                add(vec![whole(i0, lr)]);
                            }
                            add(vec![front(cu, i1), rear(rl, i1)]);
                        }
                    } else {
                        match if left && right { tpl } else if left || right { if w >= 28 { [10, 12, 12, 12][tpl as usize] } else { 10 } } else { 20 } {
                            0 => {
                                add(if over { vec![whole(i0, lr), mid] } else { vec![whole(i0, lr)] });
                                add(if over { vec![whole(rl, i1)] } else { vec![whole(rl, i1), mid] });
                            }
                            1 => {
                                add(vec![front(i0, split - 1)]);
                                add(vec![front(split + 1, i1)]);
                                add(vec![rear(i0, lr)]);
                                add(vec![rear(rl, i1)]);
                            }
                            2 => {
                                add(vec![front(i0, i1)]);
                                add(vec![rear(i0, lr)]);
                                add(vec![rear(rl, i1)]);
                            }
                            3 => {
                                add(vec![whole(i0, lr)]);
                                add(vec![front(cu, i1)]);
                                add(vec![rear(rl, i1)]);
                            }
                            10 => add(vec![if left { whole(i0, lr) } else { whole(rl, i1) }, mid]),
                            20 => add(vec![mid]),
                            _ => {
                                add(vec![front(i0, i1)]);
                                add(vec![if left { rear(i0, lr) } else { rear(rl, i1) }]);
                            }
                        }
                    }
                }
            }
            units.iter_mut().for_each(|q| q.parts.retain(|r| r.w() >= 3 && r.d() >= 3 && r.w() * r.d() >= ROOMY));
            units.retain(|q| !q.parts.is_empty());
            for h in &halls {
                self.carve(p, y, *h, &inner);
                for u in h.x0..=h.x1 {
                    (h.z0..=h.z1).for_each(|v| self.put(p, u, y - 1, v, B::Tile));
                }
            }
            for q in units.iter().flat_map(|u| &u.parts).chain(&void) {
                self.carve(p, y, *q, &inner);
            }
            if let Some(q) = void {
                // Верхний свет зала: пола нет, витрина тянется вверх.
                for u in q.x0..=q.x1 {
                    for v in q.z0..=q.z1 {
                        if inner(u, v) {
                            self.put(p, u, y - 1, v, B::Air);
                        }
                    }
                    if (u - q.x0) % 5 != 4 && inner(u, 1) {
                        (-1..2).for_each(|h| self.put(p, u, y + h, 0, B::Glass));
                    }
                }
            }
            if let Some((n, _)) = arch.filter(|a| f < a.1) {
                self.gap(p, y, n, d, look.base, f == 0);
            }
            // Окно, в которое упёрлась стена, закладывают.
            for u in b.x0..=b.x1 {
                for v in b.z0..=b.z1 {
                    if self.look(p, u, y + 1, v) == B::Glass && edge(f, u, v) && !SIDES.iter().any(|s| inner(u + s.0, v + s.1) && self.look(p, u + s.0, y + 1, v + s.1) == B::Air) {
                        let (k, len) = if v == b.z0 || v == b.z1 { (u, w) } else { (v, d) };
                        (1..3).for_each(|h| self.put(p, u, y + h, v, look.skin(k, len, f, h, floors, Bay::Pier)));
                    }
                }
            }
            for q in units {
                let Some((n, ways)) = (0..q.parts.len()).map(|i| (i, self.doors_to(p, y, &halls, q.parts[i]))).find(|c| !c.1.is_empty()) else { continue };
                let area = q.parts[n];
                let more: Vec<Rect> = (0..q.parts.len()).filter(|i| *i != n).map(|i| q.parts[i]).collect();
                if q.shop && area.z0 == 1 {
                    self.storefront(p, y, area, &more, high == Some(usize::from(area.x0 > cu)));
                    continue;
                }
                let (door, dir) = self.r.pick(&ways);
                self.home(p, door.0, y, door.1);
                let at = (door.0 + dir.0, door.1 + dir.1);
                let shared = area.w() * area.d() >= 60 && sloped && place == Kind::Flat && self.r.chance(0.3);
                self.dwell(p, y, area, Entry { at, dir, pier: &pier, shared, inner: false, more: &more }, place);
                // Выход на террасу из передней квартиры.
                if f == step && area.z0 == i2 {
                    // Снаружи двери должна быть сама терраса, а не её угол.
                    let open = |c: &City, u: i32, v: i32| !c.wet_room(p, u, y, v) && [v, b.z0 - 1].iter().all(|v| (0..2).all(|h| c.look(p, u, y + h, *v) == B::Air)) && c.look(p, u, y - 1, b.z0 - 1) == B::Roof;
                    let mut can: Vec<i32> = (area.x0..=area.x1).filter(|&u| open(self, u, i2)).collect();
                    if can.is_empty() {
                        // Вся стена заставлена: мебель перед дверью убирают.
                        can = (area.x0..=area.x1).filter(|&u| self.look(p, u, y, i2) != B::Wallpaper && open(self, u, i2 + 1)).collect();
                    }
                    if !can.is_empty() {
                        let u = self.r.pick(&can);
                        self.door(p, u, y, b.z0);
                        self.clear_away(p, u, y, i2);
                    }
                }
                made.push((f, area));
                made.extend(more.iter().map(|r| (f, *r)));
                self.theme = Theme::Plain;
            }
            // На боковую террасу дверь с площадки.
            for (at, u) in [(sl, cu - 1), (sr, cu + cw)] {
                if f == at {
                    self.door(p, u, y, cv);
                }
            }
        }
        if !lone && floors > 1 {
            self.sides.extend([(0, -1, sl), (w - 1, 1, sr)].map(|(u, out, k)| Side { p, u, out, d, floors: floors.min(k), look: *look }));
        }
        self.basement(p, (w, d), &core, arch.is_some());
        for f in -1..floors {
            let y = G + 1 + f * FLOOR;
            self.climb(p, y, &core);
            // Окно на площадке между этажами.
            if kind == Climb::Deep && f >= 0 {
                for u in cu + 1..cu + 4 {
                    (3..if f + 1 < floors { 5 } else { 4 }).for_each(|h| self.put(p, u, y + h, d - 1, B::Glass));
                }
            }
        }

        // Выступы фасада: ризалит от земли или эркер со второго этажа, по одному на сторону.
        let mut parts = vec![Part::new(body(floors), look.top, look.soft)];
        let bays = look.oriel || yard > 1 && self.r.chance(0.55);
        let (same, deep) = (self.r.chance(0.6), if yard > 1 && self.r.chance(0.7) { 2 } else { 1 });
        let size = self.r.range(5, 9);
        for (s, a, b, top) in [(0, 1, lr, sl), (1, rl, w - 2, sr)] {
            let shift = nicks[s].map_or(0, |n: (i32, bool)| n.0);
            if !bays || b - a + 1 - shift < 4 || arch.is_some() && s == 0 || turret && s == 1 || !same && self.r.chance(0.4) {
                continue;
            }
            let (a, b) = if s == 0 { (a + shift, b) } else { (a, b - shift) };
            let n = size.min(b - a + 1);
            let a = a + (b - a + 1 - n) / 2;
            let ground = !shop[s] && yard > 1 && (!look.oriel || self.r.chance(0.3));
            let (f0, f1) = (i32::from(!ground), top.min(step).min(floors));
            if f1 - f0 < 1 {
                continue;
            }
            let k = if ground { deep } else { 1 + i32::from(yard > 2 && n > 5) };
            let clip = k == 2 && n > 5 && self.r.chance(0.5);
            let zone = Rect::new(a, -k, a + n - 1, -1);
            let m = |u: i32, v: i32| zone.has(u, v) && !(clip && v == -2 && (u == zone.x0 || u == zone.x1));
            if !self.swell(p, look, (f0, f1, floors), zone, &m, &|u, v| inside(0, u, v)) {
                continue;
            }
            if f1 == floors && sloped {
                // Щипец над выступом врезается в скат.
                parts.push(Part::new(Rect::new(a, -k, a + n - 1, d / 2), Top::Across, look.soft));
            } else if f1 == floors {
                // Стенка над карнизом.
                let y = G + 1 + floors * FLOOR;
                for u in zone.x0..=zone.x1 {
                    for v in zone.z0..=zone.z1 {
                        if m(u, v) && !m(u, v - 1) {
                            self.put(p, u, y, v, look.trim);
                            if u > zone.x0 && u < zone.x1 {
                                self.put(p, u, y + 1, v, look.wall);
                            }
                        }
                    }
                }
            }
        }
        if turret {
            self.turret(p, (w - 1, 0), (i32::from(yard < 2 || shop[1]), floors), look, &|u, v| inside(0, u, v));
        }
        for (f, area) in made.iter().filter(|m| m.0 > 0) {
            self.porch(p, G + 1 + f * FLOOR, *area, d, *f, look);
        }
        let gate = if cu == 1 && kind != Climb::Hall { pa + 1 } else { cu + 2 - i32::from(kind == Climb::Wide) };
        self.entry(p, gate, G + 1, 0, if place == Kind::Village { 0.3 } else { 0.35 });
        self.gateway(p, gate, yard, look);

        // Крыша начинается там, где кончается верхний этаж.
        let y = G + 1 + floors * FLOOR;
        let b = body(floors);
        let s = core.shell();
        if sloped {
            let n = if look.top == Top::Shed { 0 } else { self.r.range(0, 1 + b.w() / 7) };
            for k in 0..n {
                let u = b.x0 + 3 + (b.w() - 6) * (2 * k + 1) / (2 * n);
                let v = if self.r.chance(0.6) { b.z0 + 1 } else { b.z1 - 1 };
                // Над лестницей и там, где уже есть щипец, окна нет.
                if !(v > b.z0 + 1 && (s.x0 - 1..=s.x1 + 1).contains(&u)) && parts[1..].iter().all(|t| u + 2 < t.r.x0 || u - 2 > t.r.x1) {
                    parts.push(Part::dormer(u, v, (b.z0 + b.z1) / 2, look.soft));
                }
            }
            self.cap(p, &parts, y, (look.tiles, look.wall), false, &|_, _| false);
            self.skylights(p, b, y, look.tiles);
            self.attics(p, (w, d), y, look.wall, &|u, v| b.has(u, v));
            self.loft(p, b, y, s, place);
            return;
        }
        for u in b.x0..=b.x1 {
            for v in b.z0..=b.z1 {
                if inside(floors, u, v) && edge(floors, u, v) {
                    self.put(p, u, y, v, look.wall);
                }
            }
        }
        if look.top == Top::Cornice {
            for u in b.x0 - 1..=b.x1 + 1 {
                for v in [b.z0 - 1, d] {
                    if self.look(p, u, y - 1, v) == B::Air && !cut(floors - 1, u.clamp(b.x0, b.x1), v.clamp(b.z0, b.z1)) {
                        self.put(p, u, y - 1, v, look.trim);
                        self.over(p, u, v);
                    }
                }
            }
        }
        if floors > 2 && sl.min(sr) > floors && self.r.chance(0.6) {
            let u = if self.r.chance(0.5) { 1 } else { w - 2 };
            self.escape(p, u, d, floors);
        }
        // Будка над лестницей.
        let end = if kind == Climb::Hall { s.z1.min(8) } else { s.z1 };
        for u in s.x0..=s.x1 {
            for v in s.z0..=end {
                if u == s.x0 || u == s.x1 || v == s.z0 || v == end {
                    (0..3).for_each(|h| self.put(p, u, y + h, v, look.wall));
                }
                self.put(p, u, y + 3, v, B::Roof);
            }
        }
        match kind {
            Climb::Deep => self.door(p, cu + 2, y, cv - 1),
            Climb::Wide => self.door(p, cu, y, cv - 1),
            // Сбоку: в неглубоком доме будка достаёт до задней стены.
            Climb::Hall => {
                self.door(p, cu + cw, y, 6);
                if end >= d - 1 && cu > 1 {
                    self.door(p, cu - 1, y, 6);
                }
            }
        }
    }

    /// Проезд во двор под домом: n клеток от торца, стены по бокам остаются. low — этаж на земле.
    fn gap(&mut self, p: Pen, y: i32, n: i32, d: i32, wall: B, low: bool) {
        for v in 0..d {
            for u in 1..=n {
                self.put(p, u, y - 1, v, if low { B::Asphalt } else { B::Air });
                (0..3).for_each(|h| self.put(p, u, y + h, v, B::Air));
            }
            for h in 0..3 {
                if self.look(p, n + 1, y + h, v) != B::Glass {
                    self.put(p, n + 1, y + h, v, wall);
                }
            }
        }
    }

    /// Выступ тела дома с этажа f0 до f1: m — его клетки снаружи дома, body — дом. Стены и окна выступа, а комнаты
    /// за ним выходят в него во всю ширину. false, если место занято.
    pub(crate) fn swell(&mut self, p: Pen, look: &Look, (f0, f1, floors): (i32, i32, i32), zone: Rect, m: &dyn Fn(i32, i32) -> bool, body: &dyn Fn(i32, i32) -> bool) -> bool {
        let cells: Vec<(i32, i32)> = (zone.x0..=zone.x1).flat_map(|u| (zone.z0..=zone.z1).map(move |v| (u, v))).filter(|c| m(c.0, c.1) && !body(c.0, c.1)).collect();
        let near = |c: (i32, i32)| (-1..=1).flat_map(move |a| (-1..=1).map(move |b| (c.0 + a, c.1 + b)));
        let all = |c: (i32, i32)| m(c.0, c.1) || body(c.0, c.1);
        let clear = cells.iter().all(|&c| {
            let (x, z) = p.at(c.0, c.1);
            let road = f0 == 0 && self.plan.part(x, z) != roads::Part::None;
            !road && !self.wet(x, z, 3) && !self.w.get([x, G, z]).pass() && (G + f0 * FLOOR..=G + 2 + f1 * FLOOR).all(|y| y == G || self.w.get([x, y, z]) == B::Air)
        });
        if !clear || cells.is_empty() {
            return false;
        }
        // Клетки фасада, которые оказались внутри, и комната за каждой.
        let mut gate: Vec<((i32, i32), (i32, i32))> = vec![];
        for u in zone.x0 - 1..=zone.x1 + 1 {
            for v in zone.z0 - 1..=zone.z1 + 1 {
                if body(u, v) && near((u, v)).all(all) && SIDES.iter().any(|s| m(u + s.0, v + s.1) && !body(u + s.0, v + s.1)) {
                    let deep = |c: (i32, i32)| near(c).all(|n| body(n.0, n.1));
                    if let Some(n) = SIDES.iter().map(|s| (u + s.0, v + s.1)).find(|c| deep(*c)) {
                        gate.push(((u, v), n));
                    }
                }
            }
        }
        if gate.is_empty() {
            return false;
        }
        for &(u, v) in &cells {
            self.over(p, u, v);
        }
        let shell = |c: (i32, i32)| !near(c).all(all);
        for f in f0..=f1 {
            let y = G + 1 + f * FLOOR;
            for &c in &cells {
                let rim = shell(c);
                let pane = rim && SIDES.iter().map(|s| (c.0 + s.0, c.1 + s.1)).any(|n| m(n.0, n.1) && !body(n.0, n.1) && !shell(n) || gate.iter().any(|g| g.0 == n));
                // Простенок посередине широкого выступа.
                let post = zone.x1 - zone.x0 > 5 && c.0 == (zone.x0 + zone.x1) / 2;
                self.put(p, c.0, y - 1, c.1, if rim || f == f0 && f > 0 { look.trim } else if f == f1 { B::Roof } else { B::Floor });
                if f < f1 {
                    for h in 0..3 {
                        self.put(p, c.0, y + h, c.1, if !rim { B::Air } else if h > 0 && pane && !post { B::Glass } else if f == 0 && floors > 1 { look.base } else { look.wall });
                    }
                }
            }
            if f == f1 {
                break;
            }
            // Перегородка между комнатами продолжается в выступ.
            let mut open = vec![];
            for &(g, n) in &gate {
                let s = (g.0 - n.0, g.1 - n.1);
                if (0..3).all(|h| self.look(p, n.0, y + h, n.1) == B::Wallpaper) {
                    let mut c = (g.0 + s.0, g.1 + s.1);
                    while m(c.0, c.1) && !shell(c) {
                        (0..3).for_each(|h| self.put(p, c.0, y + h, c.1, B::Wallpaper));
                        c = (c.0 + s.0, c.1 + s.1);
                    }
                } else if (0..2).all(|h| self.look(p, n.0, y + h, n.1) == B::Air) {
                    open.push((g, n));
                }
            }
            for &(g, n) in &open {
                (0..3).for_each(|h| self.put(p, g.0, y + h, g.1, B::Air));
                let floor = self.look(p, n.0, y - 1, n.1);
                self.put(p, g.0, y - 1, g.1, if floor == B::Carpet { B::Floor } else { floor });
            }
            // Каждой части выступа нужен хотя бы один проход.
            let mut left: Vec<(i32, i32)> = cells.iter().copied().filter(|&c| !shell(c) && self.look(p, c.0, y, c.1) == B::Air).collect();
            while let Some(c) = left.pop() {
                let (mut q, mut k) = (vec![c], 0);
                while k < q.len() {
                    for s in SIDES {
                        let n = (q[k].0 + s.0, q[k].1 + s.1);
                        if let Some(i) = left.iter().position(|l| *l == n) {
                            q.push(left.swap_remove(i));
                        }
                    }
                    k += 1;
                }
                let touch: Vec<_> = gate.iter().copied().filter(|(g, _)| SIDES.iter().any(|s| q.contains(&(g.0 + s.0, g.1 + s.1)))).collect();
                let ways: Vec<(i32, i32)> = touch.iter().filter(|(g, _)| self.look(p, g.0, y, g.1) == B::Air).map(|t| t.1).collect();
                if !ways.is_empty() {
                    self.unblock(p, ways, y, body);
                    continue;
                }
                match touch.iter().find(|(_, n)| self.look(p, n.0, y + 2, n.1) == B::Air) {
                    Some(&(g, n)) => {
                        self.clear_away(p, n.0, y, n.1);
                        (0..3).for_each(|h| self.put(p, g.0, y + h, g.1, B::Air));
                        self.put(p, g.0, y - 1, g.1, B::Floor);
                        self.unblock(p, vec![n], y, body);
                    }
                    None => q.iter().for_each(|c| (0..3).for_each(|h| self.put(p, c.0, y + h, c.1, look.wall))),
                }
            }
        }
        true
    }

    /// Комната за выступом отрезана от дома мебелью: её убирают, пока не откроется проход. ways — клетки комнаты у выступа.
    fn unblock(&mut self, p: Pen, ways: Vec<(i32, i32)>, y: i32, body: &dyn Fn(i32, i32) -> bool) {
        for _ in 0..3 {
            let (mut q, mut k) = (ways.clone(), 0);
            while k < q.len() && q.len() <= 5 + ways.len() {
                for s in SIDES {
                    let t = (q[k].0 + s.0, q[k].1 + s.1);
                    if body(t.0, t.1) && self.look(p, t.0, y, t.1).pass() && !q.contains(&t) {
                        q.push(t);
                    }
                }
                k += 1;
            }
            let thing = |c: &(i32, i32)| body(c.0, c.1) && !self.look(p, c.0, y, c.1).pass() && self.look(p, c.0, y + 2, c.1) == B::Air;
            let Some(c) = q.iter().flat_map(|c| SIDES.map(|s| (c.0 + s.0, c.1 + s.1))).find(thing).filter(|_| q.len() <= 5 + ways.len()) else { return };
            self.clear_away(p, c.0, y, c.1);
        }
    }

    /// Круглая башенка на углу дома с шатром.
    pub(crate) fn turret(&mut self, p: Pen, (cu, cv): (i32, i32), (f0, f1): (i32, i32), look: &Look, body: &dyn Fn(i32, i32) -> bool) -> bool {
        let rad = self.r.range(2, 4);
        let m = |u: i32, v: i32| (u - cu).pow(2) + (v - cv).pow(2) <= rad * rad + rad;
        let zone = Rect::new(cu - rad, cv - rad, cu + rad, cv + rad);
        if !self.swell(p, look, (f0, f1, f1), zone, &m, body) {
            return false;
        }
        // Над карнизом ещё ярус с узкими окнами.
        let y = G + 1 + f1 * FLOOR;
        for u in zone.x0..=zone.x1 {
            for v in zone.z0..=zone.z1 {
                if m(u, v) && !SIDES.iter().all(|s| m(u + s.0, v + s.1)) {
                    for h in 0..3 {
                        self.put(p, u, y + h, v, if h == 1 && (u + v) % 2 == 0 { B::Glass } else { look.wall });
                    }
                }
            }
        }
        self.cone(p, (cu, cv), rad, y + 3, look.tiles);
        true
    }

    /// Вход в подъезд: тамбур, козырёк на столбах или портал. u — столбец двери, yard — сколько места перед домом.
    pub(crate) fn gateway(&mut self, p: Pen, u: i32, yard: i32, look: &Look) {
        // Рядом бывает дверь магазина.
        let shop = (u - 2..=u + 2).any(|a| a != u && self.look(p, a, G + 1, 0) == B::Door);
        let empty = |c: &City, k: i32| !shop && (u - 2..=u + 2).all(|u| (1..=k).all(|v| (1..5).all(|h| c.look(p, u, G + h, -v) == B::Air) && !c.look(p, u, G, -v).pass()));
        let street = |c: &City, k: i32| (1..=k).any(|v| (u - 2..=u + 2).any(|u| { let (x, z) = p.at(u, -v); c.plan.part(x, z) != roads::Part::None }));
        let roof = self.r.pick(&[B::Concrete, B::Metal, look.trim, look.trim]);
        match self.r.range(0, 4) {
            0 if yard > 2 && empty(self, 3) && !street(self, 3) => {
                // Тамбур со своей дверью.
                for a in u - 2..=u + 2 {
                    for v in 1..=2 {
                        let wall = (a - u).abs() == 2 || v == 2;
                        for h in 1..4 {
                            self.put(p, a, G + h, -v, if !wall { B::Air } else if h == 2 && v == 2 && (a - u).abs() == 1 { B::Glass } else { look.base });
                        }
                        self.put(p, a, G, -v, B::Tile);
                    }
                    (1..4).for_each(|v| self.put(p, a, G + 4, -v, roof));
                    self.put(p, a, G, -3, B::Granite);
                }
                self.door(p, u, G + 1, -2);
                self.build(p.rect((u - 2, -3), (u + 2, -1)));
            }
            1 | 2 if yard > 1 && empty(self, 2) && !street(self, 2) => {
                // Козырёк на столбах, под ним плиты и лавка.
                for a in u - 2..=u + 2 {
                    for v in 1..=2 {
                        self.put(p, a, G + 4, -v, roof);
                        self.put(p, a, G, -v, B::Granite);
                    }
                }
                for a in [u - 2, u + 2] {
                    (1..4).for_each(|h| self.put(p, a, G + h, -2, B::Post));
                }
                self.put(p, u + 2, G + 1, -1, B::Bench);
                self.build(p.rect((u - 2, -2), (u + 2, -1)));
            }
            _ if empty(self, 1) => {
                // Портал: столбы по бокам и плита над дверью.
                let road = street(self, 1);
                let post = !road && self.r.chance(0.5);
                for a in u - 2..=u + 2 {
                    if post && (a - u).abs() == 2 {
                        (1..4).for_each(|h| self.put(p, a, G + h, -1, look.trim));
                    }
                    if !road {
                        self.put(p, a, G, -1, B::Granite);
                    }
                    self.put(p, a, G + 4, -1, roof);
                    self.over(p, a, -1);
                }
            }
            _ => {}
        }
    }

    /// Подвал: кладовки жильцов вдоль фасада, коридор, общие помещения. Вход с лестницы и со двора.
    fn basement(&mut self, p: Pen, (w, d): (i32, i32), core: &Core, arch: bool) {
        let y = G - 3;
        let s = core.shell();
        for u in 0..w {
            for v in 0..d {
                let wall = u == 0 || u == w - 1 || v == 0 || v == d - 1 || s.has(u, v) && !core.r.has(u, v);
                self.put(p, u, y - 1, v, B::Concrete);
                (0..3).for_each(|h| self.put(p, u, y + h, v, if wall { B::Concrete } else { B::Air }));
                if self.look(p, u, G, v) == B::Air {
                    self.put(p, u, G, v, B::Floor);
                }
            }
        }
        let zones = if core.kind == Climb::Hall { vec![(1, s.x0 - 1), (s.x1 + 1, w - 2)] } else { vec![(1, w - 2)] };
        // Кладовки: у каждой своя дверца.
        for &(a, b) in zones.iter().filter(|z| z.1 - z.0 > 1) {
            for u in a..=b {
                (0..3).for_each(|h| self.put(p, u, y + h, 3, B::WoodD));
                if (u - a) % 4 == 3 {
                    (1..3).for_each(|v| (0..3).for_each(|h| self.put(p, u, y + h, v, B::WoodD)));
                }
            }
            for u in (a..=b).step_by(4) {
                self.entry(p, u, y, 3, 0.4);
                if self.r.chance(0.8) {
                    let b = self.r.pick(&[B::Crate, B::Shelf, B::Crate]);
                    self.loot(p, u, y, 1, b, Kind::Yard);
                }
            }
        }
        match core.kind {
            Climb::Deep => self.door(p, core.r.x0 + 2, y, s.z0),
            Climb::Wide => self.door(p, core.r.x0, y, s.z0),
            Climb::Hall => {
                for u in [s.x0, s.x1] {
                    if u > 0 && u < w - 1 {
                        self.door(p, u, y, core.r.z0 + 5);
                    }
                }
            }
        }
        for (a, b) in [(1, s.x0 - 1), (s.x1 + 1, w - 2)] {
            // Общие помещения по бокам лестницы.
            if b - a >= 3 {
                let rm = Room::new(Rect::new(a, 5, b, d - 2), vec![(a, 5), (b, 5), (a, 6), (b, 6), (a, d - 2), (b, d - 2)]);
                for _ in 0..self.r.range(1, 5) {
                    let b = self.r.pick(&[B::Crate, B::Shelf, B::WoodD, B::Crate]);
                    self.wallside(p, y, &rm, b, Kind::Yard);
                }
            }
        }
        // Спуск со двора: траншея из четырёх ступеней вдоль задней стены.
        for (a, b) in [(2, s.x0 - 1), (s.x1 + 2, w - 2)] {
            let ground = (a..a + 5).all(|u| (0..2).all(|v| (1..3).all(|h| self.look(p, u, G + h, d + v) == B::Air) && matches!(self.look(p, u, G, d + v), B::Grass | B::Gravel | B::Walk | B::Dirt | B::Paver)));
            if b - a < 4 || arch && a == 2 || !ground {
                continue;
            }
            for i in 1..=4 {
                for k in 0..=i {
                    self.put(p, a + i, G - k, d, if k == i { B::Stair } else { B::Air });
                }
            }
            self.clear_away(p, a + 4, y, d - 2);
            self.entry(p, a + 4, y, d - 1, 0.3);
            break;
        }
    }
}
