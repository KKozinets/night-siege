//! Квартиры внутри: как площадь делится на комнаты, кому какая комната и чем она обставлена.
//!
//! Планировка чертится в своих осях: s — от входной двери вглубь, t — поперёк. Стены комнат по возможности встают
//! в простенки между окнами. Мебель ставится так, чтобы комната оставалась проходимой, а к ящикам был подход.
//! В каждой квартире есть где спать: сначала ставится кровать, потом остальное.
use crate::city::*;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub(crate) enum Role {
    Hall,
    Bath,
    Kitchen,
    Living,
    /// Спальня взрослых.
    Sleep,
    Kids,
    Study,
    Pantry,
    /// Единственная комната: и спят, и живут.
    Single,
    /// Всё вместе с кухней.
    Studio,
    /// Комната в коммуналке: чужая семья.
    Lodger,
}

/// Комната в координатах чертежа и клетки у дверей, которые нельзя загораживать.
#[derive(Clone)]
pub(crate) struct Room {
    pub r: Rect,
    pub keep: Vec<(i32, i32)>,
    pub role: Role,
    /// Выгороженный угол: ванная внутри большой комнаты.
    not: Option<Rect>,
}
impl Room {
    pub fn new(r: Rect, keep: Vec<(i32, i32)>) -> Self {
        Room { r, keep, role: Role::Studio, not: None }
    }
    fn has(&self, s: (i32, i32)) -> bool {
        self.r.has(s.0, s.1) && self.not.is_none_or(|n| !n.has(s.0, s.1))
    }
}

/// Чем живут хозяева: пол, набор мебели, порядок.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Taste {
    /// Стенка, ковёр, сервант.
    Soviet,
    Modern,
    /// Матрас на полу и табуретки.
    Poor,
    /// Ремонт: мебели почти нет, мешки и доски.
    Bare,
}

/// Вход в квартиру: дверной проём в стене, шаг внутрь и можно ли ставить стену комнаты напротив этого места фасада.
#[derive(Clone, Copy)]
pub(crate) struct Entry<'a> {
    /// Первая клетка за дверью.
    pub at: (i32, i32),
    pub dir: (i32, i32),
    /// Простенок: true вдоль u, false вдоль v.
    pub pier: &'a dyn Fn(bool, i32) -> bool,
    /// Комнаты сдают порознь.
    pub shared: bool,
}

/// Оси планировки.
#[derive(Clone, Copy)]
struct Axes {
    o: (i32, i32),
    a: (i32, i32),
    b: (i32, i32),
}
impl Axes {
    fn at(self, s: i32, t: i32) -> (i32, i32) {
        (self.o.0 + self.a.0 * s + self.b.0 * t, self.o.1 + self.a.1 * s + self.b.1 * t)
    }
    fn rect(self, s0: i32, t0: i32, s1: i32, t1: i32) -> Rect {
        let (p, q) = (self.at(s0, t0), self.at(s1, t1));
        Rect::new(p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1))
    }
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
fn step(s: (i32, i32), d: (i32, i32)) -> (i32, i32) {
    (s.0 + d.0, s.1 + d.1)
}
fn tall(b: B) -> bool {
    matches!(b, B::Fridge | B::Wardrobe | B::Shelf)
}

/// Делит n клеток на комнаты со стенами между ними: начало и конец каждой. Короче least не бывает, длиннее most — если иначе никак.
fn segments(r: &mut Rng, n: i32, least: i32, most: i32, ok: impl Fn(i32) -> bool) -> Vec<(i32, i32)> {
    let (mut out, mut at) = (vec![], 0);
    loop {
        let left = n - at;
        let can: Vec<i32> = (least..=most).filter(|k| left - k > least).collect();
        if can.is_empty() || (left <= most && r.chance(0.45)) {
            out.push((at, n - 1));
            return out;
        }
        let good: Vec<i32> = can.iter().copied().filter(|k| ok(at + k)).collect();
        let k = r.pick(if good.is_empty() { &can } else { &good });
        out.push((at, at + k - 1));
        at += k + 1;
    }
}

impl City {
    fn partition(&mut self, p: Pen, y: i32, c: (i32, i32)) {
        for h in 0..3 {
            self.put(p, c.0, y + h, c.1, B::Wallpaper);
        }
    }
    /// Проём между комнатами: дверь или, где она не нужна, просто арка.
    fn way(&mut self, p: Pen, y: i32, c: (i32, i32), arch: bool) {
        for h in 0..2 {
            self.put(p, c.0, y + h, c.1, if arch { B::Air } else { B::Door });
        }
    }

    /// Квартира целиком: планировка, назначение комнат, мебель.
    pub(crate) fn dwell(&mut self, p: Pen, y: i32, area: Rect, e: Entry, kind: Kind) {
        let mut rooms = self.lay(p, y, area, e);
        self.assign(p, y, &mut rooms, e.shared);
        self.dress(p, y, area, &rooms, kind);
    }

    /// Этаж дома на одну семью: внизу кухня и гостиная, наверху (up) спальни и ванная.
    pub(crate) fn level(&mut self, p: Pen, y: i32, area: Rect, e: Entry, up: bool) {
        let mut rooms = self.lay(p, y, area, e);
        let mut list: Vec<usize> = (0..rooms.len()).filter(|&i| rooms[i].role != Role::Hall).collect();
        list.sort_by_key(|&i| rooms[i].r.w() * rooms[i].r.d());
        let n = list.len();
        for (k, &i) in list.iter().enumerate() {
            let small = rooms[i].r.w() * rooms[i].r.d() < 7;
            rooms[i].role = match (up, n - 1 - k) {
                (true, 0) => Role::Sleep,
                (true, _) if k == 0 => Role::Bath,
                (true, _) if small => Role::Pantry,
                (true, _) => self.r.pick(&[Role::Kids, Role::Kids, Role::Study, Role::Sleep]),
                (false, 0) => Role::Living,
                (false, 1) => Role::Kitchen,
                (false, _) if k == 0 => Role::Bath,
                (false, _) => if small { Role::Pantry } else { Role::Study },
            };
        }
        self.dress(p, y, area, &rooms, Kind::Village);
    }

    /// Полы, кровати и мебель комнат, которым уже назначено, чем быть.
    fn dress(&mut self, p: Pen, y: i32, area: Rect, rooms: &[Room], kind: Kind) {
        let taste = self.r.pick(&match self.theme {
            Theme::Drunk => [Taste::Poor, Taste::Poor, Taste::Poor, Taste::Soviet, Taste::Soviet, Taste::Bare, Taste::Poor, Taste::Poor],
            Theme::Doctor => [Taste::Modern, Taste::Modern, Taste::Soviet, Taste::Soviet, Taste::Modern, Taste::Modern, Taste::Soviet, Taste::Modern],
            _ => [Taste::Soviet, Taste::Soviet, Taste::Soviet, Taste::Modern, Taste::Modern, Taste::Modern, Taste::Poor, Taste::Bare],
        });
        let base = match taste {
            Taste::Soviet => self.r.pick(&[B::Parquet, B::Floor, B::Lino]),
            Taste::Modern => self.r.pick(&[B::Parquet, B::Lino, B::Parquet]),
            Taste::Poor => self.r.pick(&[B::Floor, B::Lino]),
            Taste::Bare => B::Floor,
        };
        let wet = self.r.pick(&[B::Tile, B::Tile, B::Lino]);
        for u in area.x0..=area.x1 {
            for v in area.z0..=area.z1 {
                self.put(p, u, y - 1, v, base);
            }
        }
        for rm in rooms {
            let b = match rm.role {
                Role::Bath => B::Tile,
                Role::Kitchen => wet,
                _ => continue,
            };
            for u in rm.r.x0..=rm.r.x1 {
                for v in rm.r.z0..=rm.r.z1 {
                    self.put(p, u, y - 1, v, b);
                }
            }
        }
        // Сначала кровати: им нужно больше всего места. Если в спальне не встала, спят в другой комнате.
        let mut slept = false;
        for rm in rooms {
            slept |= self.sleeping(p, y, rm, taste);
        }
        if !slept {
            let mut other: Vec<&Room> = rooms.iter().filter(|r| r.role != Role::Bath).collect();
            other.sort_by_key(|r| std::cmp::Reverse(r.r.w() * r.r.d()));
            for rm in other {
                if self.bed(p, y, rm, false, false) {
                    break;
                }
            }
        }
        for rm in rooms {
            self.fill(p, y, rm, taste, kind);
        }
    }

    // ---------- Планировка ----------

    fn lay(&mut self, p: Pen, y: i32, area: Rect, e: Entry) -> Vec<Room> {
        let deep = e.dir.0 == 0;
        let (len, wide) = if deep { (area.d(), area.w()) } else { (area.w(), area.d()) };
        let o = (if e.dir.0 < 0 { area.x1 } else { area.x0 }, if e.dir.1 < 0 { area.z1 } else { area.z0 });
        let ax = Axes { o, a: e.dir, b: if deep { (1, 0) } else { (0, 1) } };
        let t0 = if deep { e.at.0 - area.x0 } else { e.at.1 - area.z0 };
        // Комната по бокам коридора: стена и хотя бы две клетки.
        let aside = [t0 >= 3, wide - 1 - t0 >= 3];
        let mut ways = vec![];
        if len >= 5 && (aside[0] || aside[1]) {
            ways.extend([0, 0, 0, 0]);
        }
        if len >= 5 && wide >= 7 {
            ways.extend([1, 1]);
        }
        if len.max(wide) >= 6 && len.min(wide) >= 3 && !e.shared {
            ways.push(2);
        }
        if len >= 5 && wide >= 4 && len * wide <= 48 && !e.shared {
            ways.push(3);
        }
        if ways.is_empty() {
            return if len.max(wide) >= 6 { self.suite(p, y, area, e) } else { vec![Room::new(area, vec![e.at])] };
        }
        match self.r.pick(&ways) {
            0 => self.passage(p, y, ax, (len, wide), t0, e),
            1 => self.across(p, y, ax, (len, wide), t0, e),
            2 => self.suite(p, y, area, e),
            _ => self.open_plan(p, y, ax, (len, wide), t0, e),
        }
    }

    /// Коридор от двери вглубь, комнаты по бокам и, бывает, ещё одна в конце.
    fn passage(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let along = ax.a.0 != 0;
        let pier = |s: i32| (e.pier)(along, if along { ax.at(s, 0).0 } else { ax.at(s, 0).1 });
        let c0 = if t0 >= 3 { t0 } else { 0 };
        let c1 = if wide - 1 - t0 >= 3 { t0 } else { wide - 1 };
        let mut hall = Room { r: ax.rect(0, c0, 0, c1), keep: vec![ax.at(0, t0)], role: Role::Hall, not: None };
        let mut out = vec![];
        // Комната в конце во всю ширину.
        let mut stop = len - 1;
        let ends: Vec<i32> = (3..=5).filter(|n| len - 1 - n >= 3).map(|n| len - 1 - n).collect();
        if !ends.is_empty() && self.r.chance(0.65) {
            let good: Vec<i32> = ends.iter().copied().filter(|s| pier(*s)).collect();
            let s = self.r.pick(if good.is_empty() { &ends } else { &good });
            let t = self.r.range(c0, c1 + 1);
            (0..wide).for_each(|t| self.partition(p, y, ax.at(s, t)));
            let arch = self.r.chance(0.3);
            self.way(p, y, ax.at(s, t), arch);
            hall.keep.push(ax.at(s - 1, t));
            out.push(Room::new(ax.rect(s + 1, 0, len - 1, wide - 1), vec![ax.at(s + 1, t)]));
            stop = s - 1;
        }
        hall.r = ax.rect(0, c0, stop, c1);
        let mut small = true;
        for (wall, near, t_far) in [(c0 - 1, c0 - 2, 0), (c1 + 1, c1 + 2, wide - 1)] {
            if wall < 1 || wall > wide - 2 {
                continue;
            }
            (0..=stop).for_each(|s| self.partition(p, y, ax.at(s, wall)));
            // Ванная бывает в две клетки, жилая комната не уже трёх.
            let least = if small { 2 } else { 3 };
            small = false;
            let most = if e.shared { 4 } else { 6 };
            let parts = segments(&mut self.r, stop + 1, least.min(stop + 1), most, pier);
            for (i, &(a, b)) in parts.iter().enumerate() {
                if i > 0 {
                    for t in near.min(t_far)..=near.max(t_far) {
                        self.partition(p, y, ax.at(a - 1, t));
                    }
                }
                let s = self.r.range(a, b + 1);
                self.way(p, y, ax.at(s, wall), false);
                hall.keep.push(ax.at(s, if wall < t0 { wall + 1 } else { wall - 1 }));
                out.push(Room::new(ax.rect(a, near, b, t_far), vec![ax.at(s, near)]));
            }
        }
        out.push(hall);
        out
    }

    /// Прихожая вдоль стены с дверью, комнаты в ряд за ней.
    fn across(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let along = ax.b.0 != 0;
        let pier = |t: i32| (e.pier)(along, if along { ax.at(0, t).0 } else { ax.at(0, t).1 });
        let deep = if len >= 8 && self.r.chance(0.5) { 2 } else { 1 };
        let mut hall = Room { r: ax.rect(0, 0, deep - 1, wide - 1), keep: vec![ax.at(0, t0)], role: Role::Hall, not: None };
        (0..wide).for_each(|t| self.partition(p, y, ax.at(deep, t)));
        let mut out = vec![];
        for (i, &(a, b)) in segments(&mut self.r, wide, 2, if e.shared { 4 } else { 6 }, pier).iter().enumerate() {
            if i > 0 {
                (deep + 1..len).for_each(|s| self.partition(p, y, ax.at(s, a - 1)));
            }
            let t = self.r.range(a, b + 1);
            self.way(p, y, ax.at(deep, t), false);
            hall.keep.push(ax.at(deep - 1, t));
            out.push(Room::new(ax.rect(deep + 1, a, len - 1, b), vec![ax.at(deep + 1, t)]));
        }
        out.push(hall);
        out
    }

    /// Одна большая комната и ванная в углу.
    fn open_plan(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let (n, m) = (2, self.r.range(2, 4).min(wide - 2));
        // Угол подальше от двери, у входа или в глубине.
        let low = t0 > m || (t0 >= wide - 1 - m && t0 != 0);
        let near = self.r.chance(0.5);
        let (s0, s1, ws) = if near { (0, n - 1, n) } else { (len - n, len - 1, len - n - 1) };
        let (a, b, wt) = if low { (0, m - 1, m) } else { (wide - m, wide - 1, wide - m - 1) };
        let area = ax.rect(0, 0, len - 1, wide - 1);
        if near && (a.min(wt)..=b.max(wt)).contains(&t0) {
            return self.suite(p, y, area, e);
        }
        for t in a.min(wt)..=b.max(wt) {
            self.partition(p, y, ax.at(ws, t));
        }
        for s in s0..=s1 {
            self.partition(p, y, ax.at(s, wt));
        }
        let t = self.r.range(a, b + 1);
        self.way(p, y, ax.at(ws, t), false);
        let out = ax.at(if near { ws + 1 } else { ws - 1 }, t);
        let inn = ax.at(if near { ws - 1 } else { ws + 1 }, t);
        vec![Room::new(ax.rect(s0, a, s1, b), vec![inn]), Room { not: Some(ax.rect(s0, a, s1, b)), ..Room::new(area, vec![ax.at(0, t0), out]) }]
    }

    /// Старая планировка без коридора: из комнаты в комнату.
    fn suite(&mut self, p: Pen, y: i32, area: Rect, e: Entry) -> Vec<Room> {
        let mut done: Vec<Room> = vec![];
        let mut todo = vec![Room::new(area, vec![e.at])];
        while let Some(rm) = todo.pop() {
            let (w, d) = (rm.r.w(), rm.r.d());
            let wide = w > d || (w == d && self.r.chance(0.5));
            let len = w.max(d);
            let cut: Vec<i32> = (2..len - 2)
                .map(|i| if wide { rm.r.x0 + i } else { rm.r.z0 + i })
                .filter(|&c| rm.keep.iter().all(|k| (if wide { k.0 } else { k.1 }) != c))
                .collect();
            if len < 6 || w * d < 18 || cut.is_empty() || (w * d < 28 && self.r.chance(0.35)) {
                done.push(rm);
                continue;
            }
            let good: Vec<i32> = cut.iter().copied().filter(|&c| (e.pier)(wide, c)).collect();
            let c = self.r.pick(if good.is_empty() { &cut } else { &good });
            let (mut a, mut b) = (rm.clone(), rm.clone());
            let at = if wide { self.r.range(rm.r.z0, rm.r.z1 + 1) } else { self.r.range(rm.r.x0, rm.r.x1 + 1) };
            for i in 0..if wide { d } else { w } {
                self.partition(p, y, if wide { (c, rm.r.z0 + i) } else { (rm.r.x0 + i, c) });
            }
            let arch = self.r.chance(0.25);
            if wide {
                (a.r.x1, b.r.x0) = (c - 1, c + 1);
                self.way(p, y, (c, at), arch);
                a.keep.push((c - 1, at));
                b.keep.push((c + 1, at));
            } else {
                (a.r.z1, b.r.z0) = (c - 1, c + 1);
                self.way(p, y, (at, c), arch);
                a.keep.push((at, c - 1));
                b.keep.push((at, c + 1));
            }
            a.keep.retain(|k| a.r.has(k.0, k.1));
            b.keep.retain(|k| b.r.has(k.0, k.1));
            todo.push(a);
            todo.push(b);
        }
        done
    }

    /// Кому какая комната. Меньшая — ванная, следующая — кухня, спальня есть всегда.
    fn assign(&mut self, p: Pen, y: i32, rooms: &mut [Room], shared: bool) {
        let bright = |c: &City, r: Rect| (r.x0 - 1..=r.x1 + 1).any(|u| (r.z0 - 1..=r.z1 + 1).any(|v| !r.has(u, v) && c.look(p, u, y + 1, v) == B::Glass));
        let mut list: Vec<usize> = (0..rooms.len()).filter(|&i| rooms[i].role != Role::Hall).collect();
        // Тёмная комната скорее станет ванной, чем такая же с окном.
        list.sort_by_key(|&i| rooms[i].r.w() * rooms[i].r.d() * 2 + if bright(self, rooms[i].r) { 5 } else { 0 });
        if list.len() == 1 {
            rooms[list[0]].role = Role::Studio;
            return;
        }
        rooms[list[0]].role = Role::Bath;
        if list.len() == 2 {
            rooms[list[1]].role = Role::Studio;
            return;
        }
        rooms[list[1]].role = Role::Kitchen;
        let rest = &list[2..];
        if rest.len() == 1 {
            rooms[rest[0]].role = Role::Single;
            return;
        }
        if shared {
            rest.iter().for_each(|&i| rooms[i].role = Role::Lodger);
            return;
        }
        // Большая — гостиная, но бывает, что в ней спят, а в маленькой едят.
        let (last, others) = rest.split_last().expect("комнат не меньше двух");
        rooms[*last].role = Role::Living;
        for (n, &i) in others.iter().rev().enumerate() {
            let area = rooms[i].r.w() * rooms[i].r.d();
            rooms[i].role = if n == 0 {
                Role::Sleep
            } else if area < 7 {
                Role::Pantry
            } else {
                self.r.pick(&[Role::Kids, Role::Kids, Role::Study, Role::Sleep])
            };
        }
    }

    // ---------- Обстановка ----------

    /// Кровати комнаты. true, если хоть одна встала.
    fn sleeping(&mut self, p: Pen, y: i32, rm: &Room, taste: Taste) -> bool {
        use Role::*;
        let area = rm.r.w() * rm.r.d();
        let poor = matches!(taste, Taste::Poor | Taste::Bare);
        match rm.role {
            Sleep => {
                let double = !poor && rm.r.w().min(rm.r.d()) >= 3 && area >= 9;
                self.bed(p, y, rm, double, taste == Taste::Bare)
            }
            Kids => {
                let one = self.bed(p, y, rm, false, false);
                if area >= 12 && self.r.chance(0.6) {
                    self.bed(p, y, rm, false, false);
                }
                one
            }
            Single | Studio | Lodger => {
                let double = taste == Taste::Modern && area >= 20;
                let mat = taste == Taste::Bare || (taste == Taste::Poor && self.r.chance(0.5));
                self.bed(p, y, rm, double, mat)
            }
            _ => false,
        }
    }

    fn fill(&mut self, p: Pen, y: i32, rm: &Room, taste: Taste, kind: Kind) {
        use Role::*;
        let area = rm.r.w() * rm.r.d();
        let poor = matches!(taste, Taste::Poor | Taste::Bare);
        let spare = if self.theme == Theme::Robbed { 0.55 } else { 1.0 };
        let odds = |c: &mut City, k: f32| c.r.chance(k * spare);
        // Вещи того, кто здесь жил.
        let more: &[(B, f32)] = match (self.theme, rm.role) {
            (Theme::Doctor, Bath | Kitchen | Living | Single | Studio) => &[(B::MedBox, 1.0), (B::MedBox, 0.5)],
            (Theme::Hunter, Living | Single | Studio) => &[(B::Locker, 1.0)],
            (Theme::Hoarder, Kitchen | Kids | Pantry | Single | Studio) => &[(B::Shelf, 1.0), (B::Shelf, 0.8), (B::Crate, 0.7)],
            (Theme::Master, Living | Kids | Study | Single | Studio) => &[(B::Crate, 1.0), (B::Crate, 0.6)],
            _ => &[],
        };
        for &(b, k) in more {
            if odds(self, k) {
                self.wallside(p, y, rm, b, kind);
            }
        }
        match rm.role {
            Bath => {
                self.long(p, y, rm, B::Bath);
                self.wallside(p, y, rm, B::Toilet, kind);
                if self.r.chance(0.8) {
                    self.wallside(p, y, rm, B::Sink, kind);
                }
                if odds(self, 0.6) {
                    self.wallside(p, y, rm, B::MedBox, kind);
                }
            }
            Kitchen => {
                self.counter(p, y, rm, taste, kind);
                if self.r.chance(0.85) {
                    let n = self.r.range(1, 4);
                    self.table(p, y, rm, n);
                }
                if self.theme == Theme::Hoarder || odds(self, 0.25) {
                    self.wallside(p, y, rm, B::Shelf, kind);
                }
            }
            Living => match taste {
                Taste::Soviet => {
                    // Стенка во всю сторону, диван напротив, ковёр между ними.
                    let unit = self.r.pick(&[[B::Wardrobe, B::Shelf, B::Tv, B::Shelf], [B::Shelf, B::Tv, B::Cabinet, B::Wardrobe], [B::Cabinet, B::Tv, B::Shelf, B::Wardrobe]]);
                    self.row(p, y, rm, &unit, kind);
                    self.long(p, y, rm, B::Sofa);
                    self.rug(p, y, rm);
                    if self.r.chance(0.5) {
                        self.table(p, y, rm, 2);
                    }
                }
                Taste::Modern => {
                    self.long(p, y, rm, B::Sofa);
                    self.wallside(p, y, rm, B::Tv, kind);
                    if area >= 16 && self.r.chance(0.5) {
                        self.long(p, y, rm, B::Sofa);
                    }
                    self.table(p, y, rm, 0);
                    if odds(self, 0.7) {
                        self.wallside(p, y, rm, B::Shelf, kind);
                    }
                    if self.r.chance(0.35) {
                        self.rug(p, y, rm);
                    }
                }
                Taste::Poor => {
                    self.long(p, y, rm, B::Sofa);
                    if self.r.chance(0.5) {
                        self.wallside(p, y, rm, B::Tv, kind);
                    }
                    self.table(p, y, rm, 3);
                    if odds(self, 0.4) {
                        self.wallside(p, y, rm, B::Crate, kind);
                    }
                }
                Taste::Bare => self.repair(p, y, rm, kind),
            },
            Sleep => {
                if odds(self, 0.9) {
                    self.wallside(p, y, rm, if poor { B::Crate } else { B::Wardrobe }, kind);
                }
                if odds(self, 0.5) {
                    self.wallside(p, y, rm, B::Cabinet, kind);
                }
                if taste == Taste::Soviet && self.r.chance(0.6) {
                    self.rug(p, y, rm);
                }
            }
            Kids => {
                self.table(p, y, rm, 1);
                if odds(self, 0.7) {
                    self.wallside(p, y, rm, B::Shelf, kind);
                }
                if odds(self, 0.5) {
                    self.wallside(p, y, rm, B::Wardrobe, kind);
                }
                if self.r.chance(0.5) {
                    self.rug(p, y, rm);
                }
            }
            Study => {
                if self.r.chance(0.4) {
                    self.long(p, y, rm, B::Sofa);
                }
                self.table(p, y, rm, 1);
                self.row(p, y, rm, &[B::Shelf, B::Shelf, B::Cabinet][..if spare < 1.0 { 1 } else { 3 }], kind);
            }
            Pantry => {
                for b in [B::Shelf, B::Crate, B::Shelf] {
                    if odds(self, 0.6) {
                        self.wallside(p, y, rm, b, kind);
                    }
                }
            }
            Single | Studio | Lodger => {
                if rm.role != Single {
                    if rm.role == Studio {
                        self.counter(p, y, rm, taste, kind);
                    } else if odds(self, 0.5) {
                        self.wallside(p, y, rm, B::Fridge, kind);
                    }
                }
                if odds(self, 0.8) {
                    self.wallside(p, y, rm, if poor { B::Cabinet } else { B::Wardrobe }, kind);
                }
                if area >= 14 && self.r.chance(0.5) {
                    self.long(p, y, rm, B::Sofa);
                }
                let n = self.r.range(1, 3);
                self.table(p, y, rm, n);
                if self.r.chance(0.5) {
                    self.wallside(p, y, rm, B::Tv, kind);
                }
                if taste == Taste::Soviet {
                    self.rug(p, y, rm);
                }
                if taste == Taste::Bare {
                    self.repair(p, y, rm, kind);
                }
            }
            Hall => {
                if odds(self, 0.45) {
                    let b = self.r.pick(&[B::Wardrobe, B::Cabinet, B::Shelf]);
                    self.wallside(p, y, rm, b, kind);
                }
                if self.r.chance(0.2) {
                    self.wallside(p, y, rm, B::Chair, kind);
                }
            }
        }
    }

    /// Ремонт: ящики, штабеля досок, козлы.
    fn repair(&mut self, p: Pen, y: i32, rm: &Room, kind: Kind) {
        for b in [B::Crate, B::WoodD, B::Table, B::WoodD] {
            if self.r.chance(0.5) {
                self.wallside(p, y, rm, b, kind);
            }
        }
    }

    /// Можно ли занять клетки: комната остаётся проходимой, у ящиков остаётся подход.
    fn fits(&self, p: Pen, y: i32, rm: &Room, spots: &[(i32, i32)], b: B) -> bool {
        let r = rm.r;
        let air = |s: (i32, i32)| rm.has(s) && self.look(p, s.0, y, s.1) == B::Air;
        if !spots.iter().all(|&s| air(s) && !rm.keep.contains(&s) && (!tall(b) || self.look(p, s.0, y + 1, s.1) == B::Air)) {
            return false;
        }
        // Все свободные клетки по-прежнему связаны.
        let (w, n) = (r.w(), (r.w() * r.d()) as usize);
        let slot = |s: (i32, i32)| ((s.1 - r.z0) * w + s.0 - r.x0) as usize;
        let mut open: Vec<bool> = (0..n as i32).map(|i| (r.x0 + i % w, r.z0 + i / w)).map(|s| air(s) && !spots.contains(&s)).collect();
        let mut left = open.iter().filter(|o| **o).count();
        let from = rm.keep.first().copied().unwrap_or((r.x0, r.z0));
        if !open[slot(from)] {
            return false;
        }
        open[slot(from)] = false;
        left -= 1;
        let mut q = vec![from];
        while let Some(s) = q.pop() {
            for n in SIDES.map(|d| step(s, d)) {
                if r.has(n.0, n.1) && open[slot(n)] {
                    open[slot(n)] = false;
                    left -= 1;
                    q.push(n);
                }
            }
        }
        if left > 0 {
            return false;
        }
        let free = |n: (i32, i32)| air(n) && !spots.contains(&n);
        let shut = |s: (i32, i32)| !SIDES.iter().any(|&d| free(step(s, d)));
        if spots.iter().any(|&s| b.loot() && shut(s)) {
            return false;
        }
        // К прежним ящикам и к кровати тоже надо подойти. У кровати хватает одного свободного места сбоку.
        let mut old = spots.iter().flat_map(|s| SIDES.map(|d| step(*s, d))).filter(|n| r.has(n.0, n.1) && !spots.contains(n));
        !old.any(|n| match self.look(p, n.0, y, n.1) {
            B::Bed => {
                let mut bed = vec![n];
                let mut k = 0;
                while k < bed.len() {
                    for d in SIDES {
                        let m = step(bed[k], d);
                        if !bed.contains(&m) && r.has(m.0, m.1) && self.look(p, m.0, y, m.1) == B::Bed {
                            bed.push(m);
                        }
                    }
                    k += 1;
                }
                bed.into_iter().all(shut)
            }
            b => b.loot() && shut(n),
        })
    }
    fn set(&mut self, p: Pen, y: i32, s: (i32, i32), b: B, kind: Kind) {
        self.put(p, s.0, y, s.1, b);
        if tall(b) {
            self.put(p, s.0, y + 1, s.1, b);
        }
        if b.loot() {
            let (x, z) = p.at(s.0, s.1);
            self.boxes.push(([x, y, z], kind, self.theme));
        }
    }
    /// Клетки вдоль стен комнаты.
    fn rim(rm: &Room) -> Vec<(i32, i32)> {
        let r = rm.r;
        (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).filter(|s| s.0 == r.x0 || s.0 == r.x1 || s.1 == r.z0 || s.1 == r.z1).collect()
    }
    /// За клеткой окно: высокая мебель его закроет.
    fn window(&self, p: Pen, y: i32, s: (i32, i32)) -> bool {
        SIDES.iter().any(|&d| self.look(p, s.0 + d.0, y + 1, s.1 + d.1) == B::Glass)
    }

    /// Предмет к стене.
    pub(crate) fn wallside(&mut self, p: Pen, y: i32, rm: &Room, b: B, kind: Kind) -> bool {
        let mut can = Self::rim(rm);
        can.retain(|&s| self.look(p, s.0, y, s.1) == B::Air && !(tall(b) && self.window(p, y, s)));
        for _ in 0..24 {
            if can.is_empty() {
                return false;
            }
            let i = self.r.range(0, can.len() as i32) as usize;
            let s = can.swap_remove(i);
            if self.fits(p, y, rm, &[s], b) {
                self.set(p, y, s, b, kind);
                return true;
            }
        }
        false
    }
    /// Диван или ванна: две клетки вдоль стены.
    fn long(&mut self, p: Pen, y: i32, rm: &Room, b: B) -> bool {
        let r = rm.r;
        let mut can: Vec<[(i32, i32); 2]> = vec![];
        for s in Self::rim(rm) {
            for d in [(1, 0), (0, 1)] {
                let n = step(s, d);
                let wall = if d.0 == 1 { s.1 == r.z0 || s.1 == r.z1 } else { s.0 == r.x0 || s.0 == r.x1 };
                if wall && r.has(n.0, n.1) {
                    can.push([s, n]);
                }
            }
        }
        self.first(p, y, rm, b, can)
    }
    /// Первое подходящее место из списка в случайном порядке. Вплотную к такой же вещи не ставит: они срослись бы в одну.
    fn first<const N: usize>(&mut self, p: Pen, y: i32, rm: &Room, b: B, mut can: Vec<[(i32, i32); N]>) -> bool {
        while !can.is_empty() {
            let i = self.r.range(0, can.len() as i32) as usize;
            let spots = can.swap_remove(i);
            let twin = spots.iter().any(|s| SIDES.iter().any(|&d| self.look(p, s.0 + d.0, y, s.1 + d.1) == b));
            if !twin && self.fits(p, y, rm, &spots, b) {
                for s in spots {
                    self.put(p, s.0, y, s.1, b);
                }
                return true;
            }
        }
        false
    }
    /// Кровать изголовьем к стене; если негде — матрас на полу. Изголовье рисуется со стороны меньших x и z.
    pub(crate) fn bed(&mut self, p: Pen, y: i32, rm: &Room, double: bool, mat: bool) -> bool {
        let r = rm.r;
        let cells: Vec<(i32, i32)> = (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).collect();
        let solid = |c: &City, x: i32, z: i32| !matches!(c.w.get([x, y, z]), B::Air | B::Door | B::Locked);
        // Две клетки кровати, изголовье первым. Клетка за изголовьем — стена.
        let pairs = |c: &City, strict: bool| -> Vec<[(i32, i32); 2]> {
            let mut out = vec![];
            for &s in &cells {
                for d in SIDES {
                    let n = step(s, d);
                    let (a, b) = (p.at(s.0, s.1), p.at(n.0, n.1));
                    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
                    if dx + dz == 1 && r.has(n.0, n.1) && (!strict || solid(c, a.0 - dx, a.1 - dz)) {
                        out.push([s, n]);
                    }
                }
            }
            out
        };
        if !mat {
            if double {
                // Рядом вторая половина: рисунок сложится, только если обе лежат вдоль x.
                let mut can = vec![];
                for [a, b] in pairs(self, true) {
                    let (wa, wb) = (p.at(a.0, a.1), p.at(b.0, b.1));
                    if wb.0 - wa.0 != 1 {
                        continue;
                    }
                    for d in SIDES {
                        let (c, e) = (step(a, d), step(b, d));
                        let wc = p.at(c.0, c.1);
                        if wc.1 - wa.1 == 1 && r.has(c.0, c.1) && r.has(e.0, e.1) && solid(self, wc.0 - 1, wc.1) {
                            can.push([a, b, c, e]);
                        }
                    }
                }
                if self.first(p, y, rm, B::Bed, can) {
                    return true;
                }
            }
            for strict in [true, false] {
                let mut can = pairs(self, strict);
                // Сбоку или в ногах тоже стена: посреди комнаты кровать не стоит.
                can.retain(|c| c.iter().any(|s| s.0 == r.x0 || s.0 == r.x1 || s.1 == r.z0 || s.1 == r.z1));
                if self.first(p, y, rm, B::Bed, can) {
                    return true;
                }
            }
        }
        let can = Self::rim(rm).into_iter().map(|s| [s]).collect();
        self.first(p, y, rm, B::Bed, can)
    }

    /// Ряд вещей вплотную вдоль одной стены. Что не влезло, остаётся за дверью.
    fn row(&mut self, p: Pen, y: i32, rm: &Room, what: &[B], kind: Kind) -> usize {
        let r = rm.r;
        for n in (1..=what.len()).rev() {
            let mut can: Vec<((i32, i32), (i32, i32))> = vec![];
            for (o, d, len) in [((r.x0, r.z0), (1, 0), r.w()), ((r.x0, r.z1), (1, 0), r.w()), ((r.x0, r.z0), (0, 1), r.d()), ((r.x1, r.z0), (0, 1), r.d())] {
                for k in 0..=len - n as i32 {
                    let a = (o.0 + d.0 * k, o.1 + d.1 * k);
                    can.push((a, d));
                    let z = n as i32 - 1;
                    can.push(((a.0 + d.0 * z, a.1 + d.1 * z), (-d.0, -d.1)));
                }
            }
            while !can.is_empty() {
                let i = self.r.range(0, can.len() as i32) as usize;
                let (a, d) = can.swap_remove(i);
                let spots: Vec<(i32, i32)> = (0..n as i32).map(|k| (a.0 + d.0 * k, a.1 + d.1 * k)).collect();
                let blind = spots.iter().zip(what).any(|(s, b)| tall(*b) && (self.window(p, y, *s) || self.look(p, s.0, y + 1, s.1) != B::Air));
                // Проверяем как ящики: к каждому нужен подход.
                if !blind && self.fits(p, y, rm, &spots, B::Crate) {
                    for (s, b) in spots.into_iter().zip(what) {
                        self.set(p, y, s, *b, kind);
                    }
                    return n;
                }
            }
        }
        0
    }
    /// Кухонный ряд.
    fn counter(&mut self, p: Pen, y: i32, rm: &Room, taste: Taste, kind: Kind) {
        let robbed = self.theme == Theme::Robbed;
        let list: &[B] = match taste {
            Taste::Bare => &[B::Stove, B::Sink],
            Taste::Poor => &[B::Fridge, B::Stove, B::Sink, B::Cabinet],
            _ if self.r.chance(0.5) => &[B::Fridge, B::Cabinet, B::Stove, B::Sink, B::Cabinet],
            _ => &[B::Cabinet, B::Sink, B::Cabinet, B::Stove, B::Fridge],
        };
        let list: Vec<B> = list.iter().copied().filter(|b| !(robbed && *b == B::Fridge)).collect();
        let n = self.row(p, y, rm, &list, kind);
        for b in &list[n..] {
            self.wallside(p, y, rm, *b, kind);
        }
    }
    /// Стол и стулья вокруг.
    pub(crate) fn table(&mut self, p: Pen, y: i32, rm: &Room, chairs: i32) -> bool {
        let r = rm.r;
        let can = (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| [(u, v)])).collect();
        if !self.first(p, y, rm, B::Table, can) {
            return false;
        }
        // Стол поставлен последним: ищем его рядом со свободными клетками.
        let at: Vec<(i32, i32)> = (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).filter(|s| self.look(p, s.0, y, s.1) == B::Table).collect();
        for t in at {
            let mut n = SIDES.iter().filter(|d| self.look(p, t.0 + d.0, y, t.1 + d.1) == B::Chair).count() as i32;
            for d in SIDES {
                let s = step(t, d);
                if n < chairs && r.has(s.0, s.1) && self.fits(p, y, rm, &[s], B::Chair) {
                    self.put(p, s.0, y, s.1, B::Chair);
                    n += 1;
                }
            }
        }
        true
    }
    /// Ковёр посередине комнаты.
    fn rug(&mut self, p: Pen, y: i32, rm: &Room) {
        let r = rm.r;
        if r.w() < 3 || r.d() < 3 {
            return;
        }
        let (a, b) = (r.w().min(6) / 2, r.d().min(6) / 2);
        let (u0, v0) = (r.x0 + (r.w() - a) / 2, r.z0 + (r.d() - b) / 2);
        for u in u0..u0 + a {
            for v in v0..v0 + b {
                self.put(p, u, y - 1, v, B::Carpet);
            }
        }
    }

    // ---------- Не жильё ----------

    pub(crate) fn office(&mut self, p: Pen, y: i32, rm: Room, kind: Kind) {
        let r = rm.r;
        let area = r.w() * r.d();
        match kind {
            Kind::Hospital => match self.r.range(0, 5) {
                // Палата: койки в ряд, тумбочки.
                0..=2 => {
                    for _ in 0..(area / 9).clamp(1, 4) {
                        self.bed(p, y, &rm, false, false);
                    }
                    for (b, k) in [(B::Cabinet, 0.7), (B::MedBox, 0.7), (B::Sink, 0.5), (B::Chair, 0.5)] {
                        if self.r.chance(k) {
                            self.wallside(p, y, &rm, b, kind);
                        }
                    }
                }
                // Процедурная.
                3 => {
                    self.bed(p, y, &rm, false, false);
                    for b in [B::MedBox, B::MedBox, B::Shelf, B::Sink, B::Cabinet] {
                        self.wallside(p, y, &rm, b, kind);
                    }
                }
                // Кабинет врача.
                _ => {
                    self.table(p, y, &rm, 2);
                    for b in [B::MedBox, B::Shelf, B::Sofa] {
                        if b == B::Sofa { self.long(p, y, &rm, b) } else { self.wallside(p, y, &rm, b, kind) };
                    }
                }
            },
            Kind::Police => match self.r.range(0, 4) {
                // Комната отдыха дежурной смены.
                0 => {
                    self.bed(p, y, &rm, false, false);
                    self.wallside(p, y, &rm, B::Cabinet, kind);
                    self.table(p, y, &rm, 2);
                }
                _ => {
                    self.table(p, y, &rm, 2);
                    for (b, k) in [(B::Locker, 0.5), (B::Cabinet, 0.6), (B::Shelf, 0.5), (B::Chair, 0.7)] {
                        if self.r.chance(k) {
                            self.wallside(p, y, &rm, b, kind);
                        }
                    }
                }
            },
            _ => match self.r.range(0, 5) {
                // Класс: парты рядами, за каждой стул.
                0..=2 if area >= 16 => {
                    let turn = self.r.chance(0.5);
                    for u in (r.x0 + 1..r.x1).step_by(2) {
                        for v in (r.z0 + 1..r.z1).step_by(2) {
                            let chair = if turn { (u, v + 1) } else { (u, v - 1) };
                            if self.fits(p, y, &rm, &[(u, v)], B::Table) {
                                self.put(p, u, y, v, B::Table);
                                if self.fits(p, y, &rm, &[chair], B::Chair) {
                                    self.put(p, chair.0, y, chair.1, B::Chair);
                                }
                            }
                        }
                    }
                    if self.r.chance(0.7) {
                        self.wallside(p, y, &rm, B::Shelf, kind);
                    }
                }
                3 => {
                    // Библиотека.
                    self.row(p, y, &rm, &[B::Shelf, B::Shelf, B::Shelf], kind);
                    self.table(p, y, &rm, 3);
                }
                _ => {
                    self.table(p, y, &rm, 2);
                    for (b, k) in [(B::Shelf, 0.7), (B::Cabinet, 0.6), (B::Chair, 0.6)] {
                        if self.r.chance(k) {
                            self.wallside(p, y, &rm, b, kind);
                        }
                    }
                }
            },
        }
    }

    /// Торговый зал или склад: ряды полок вдоль или поперёк.
    pub(crate) fn shelves(&mut self, p: Pen, y: i32, rm: Room, kind: Kind) {
        let r = rm.r;
        let across = r.w() >= 6 && r.d() >= 6 && self.r.chance(0.5);
        let (from, to) = if across { (r.z0 + 2, r.z1 - 1) } else { (r.x0 + 1, r.x1) };
        for a in (from..to).step_by(3) {
            let (lo, hi) = if across { (r.x0 + 1, r.x1) } else { (r.z0 + 2, r.z1 - 1) };
            for b in lo..hi {
                let (u, v) = if across { (b, a) } else { (a, b) };
                // Разрывы в рядах и проходы у дверей.
                if (b - lo) % 8 == 5 || rm.keep.iter().any(|k| (k.0 - u).abs() + (k.1 - v).abs() < 2) {
                    continue;
                }
                // Почти всё давно вынесли: обыскать можно каждую четвёртую полку.
                if self.r.chance(0.24) {
                    self.loot(p, u, y, v, if kind == Kind::Factory { B::Crate } else { B::Shelf }, kind);
                } else if kind != Kind::Factory || self.r.chance(0.35) {
                    self.put(p, u, y, v, B::Wood);
                }
            }
        }
    }
    /// Кафе, парикмахерская, мастерская: небольшое помещение на первом этаже.
    pub(crate) fn parlour(&mut self, p: Pen, y: i32, rm: Room) {
        let kind = Kind::Shop;
        match self.r.range(0, 4) {
            0 | 1 => {
                // Кафе: стойка у стены и столики.
                self.row(p, y, &rm, &[B::Fridge, B::Cabinet, B::Stove, B::Shelf], kind);
                let r = rm.r;
                for u in (r.x0 + 1..=r.x1).step_by(3) {
                    for v in (r.z0 + 1..=r.z1).step_by(3) {
                        if self.fits(p, y, &rm, &[(u, v)], B::Table) {
                            self.put(p, u, y, v, B::Table);
                            for d in [(1, 0), (-1, 0)] {
                                let s = step((u, v), d);
                                if r.has(s.0, s.1) && self.fits(p, y, &rm, &[s], B::Chair) {
                                    self.put(p, s.0, y, s.1, B::Chair);
                                }
                            }
                        }
                    }
                }
            }
            2 => {
                // Аптека.
                self.row(p, y, &rm, &[B::Shelf, B::Shelf, B::Shelf], kind);
                self.wallside(p, y, &rm, B::MedBox, kind);
                self.wallside(p, y, &rm, B::MedBox, kind);
                self.table(p, y, &rm, 1);
            }
            _ => {
                for b in [B::Chair, B::Sink, B::Chair, B::Cabinet, B::Chair, B::Shelf] {
                    self.wallside(p, y, &rm, b, kind);
                }
            }
        }
    }
}
