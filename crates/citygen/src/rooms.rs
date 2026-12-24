//! Квартиры внутри: как площадь делится на комнаты, кому какая комната и чем она обставлена.
//!
//! Планировка чертится в своих осях: s — от входной двери вглубь, t — поперёк. Стены комнат по возможности встают
//! в простенки между окнами. Мебель ставится так, чтобы комната оставалась проходимой, а к ящикам был подход.
//! В каждой квартире есть где спать: сначала ставится кровать, потом остальное.
use crate::chambers::ROOMY;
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
    /// Кухня и гостиная одной большой комнатой, спят в других.
    Salon,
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
    pub not: Option<Rect>,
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
pub(crate) enum Taste {
    /// Стенка, ковёр, сервант.
    Soviet,
    Modern,
    /// Матрас на полу и табуретки.
    Poor,
    /// Ремонт: мебели почти нет, мешки и доски.
    Bare,
    /// Дорогая отделка: паркет, плитка, два дивана, книжная стена.
    Luxe,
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
    /// Части квартиры за углом: комната над подъездом, крыло. У каждой общая стена с квартирой или с другой частью.
    pub more: &'a [Rect],
}

/// Оси планировки.
#[derive(Clone, Copy)]
pub(crate) struct Axes {
    o: (i32, i32),
    pub a: (i32, i32),
    pub b: (i32, i32),
}
impl Axes {
    pub fn at(self, s: i32, t: i32) -> (i32, i32) {
        (self.o.0 + self.a.0 * s + self.b.0 * t, self.o.1 + self.a.1 * s + self.b.1 * t)
    }
    pub fn rect(self, s0: i32, t0: i32, s1: i32, t1: i32) -> Rect {
        let (p, q) = (self.at(s0, t0), self.at(s1, t1));
        Rect::new(p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1))
    }
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
fn step(s: (i32, i32), d: (i32, i32)) -> (i32, i32) {
    (s.0 + d.0, s.1 + d.1)
}
fn tall(b: B) -> bool {
    b.high() || matches!(b, B::Fridge | B::Wardrobe | B::Shelf)
}

/// Самая узкая комната при такой глубине: площадь не меньше `ROOMY`, и пройти мимо мебели можно.
pub(crate) fn least(deep: i32) -> i32 {
    ((ROOMY + deep - 1) / deep.max(1)).max(3)
}

/// Делит n клеток на комнаты со стенами между ними: начало и конец каждой. Короче least не бывает, длиннее most — если иначе никак.
pub(crate) fn segments(r: &mut Rng, n: i32, least: i32, most: i32, ok: impl Fn(i32) -> bool) -> Vec<(i32, i32)> {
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
    pub(crate) fn partition(&mut self, p: Pen, y: i32, c: (i32, i32)) {
        for h in 0..3 {
            self.put(p, c.0, y + h, c.1, B::Wallpaper);
        }
    }
    /// Проём между комнатами: дверь или, где она не нужна, просто арка.
    pub(crate) fn way(&mut self, p: Pen, y: i32, c: (i32, i32), arch: bool) {
        for h in 0..2 {
            self.put(p, c.0, y + h, c.1, if arch { B::Air } else { B::Door });
        }
    }

    /// В клетке можно стоять: ни стены, ни мебели.
    pub(crate) fn void(&self, p: Pen, y: i32, c: (i32, i32)) -> bool {
        (0..2).all(|h| self.look(p, c.0, y + h, c.1) == B::Air) && self.indoor(p, y, c)
    }
    /// Под клеткой пол дома, а не улица у срезанного угла и не пустота.
    pub(crate) fn indoor(&self, p: Pen, y: i32, c: (i32, i32)) -> bool {
        let b = self.look(p, c.0, y - 1, c.1);
        b.solid() && !matches!(b, B::Grass | B::Gravel | B::Walk | B::Dirt | B::Sand | B::Paver | B::Asphalt | B::Roof)
    }
    /// К части комнаты не поставить дверь: она становится толстой стеной.
    fn shut(&mut self, p: Pen, y: i32, r: Rect) {
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                if self.look(p, u, y, v) == B::Air && self.indoor(p, y, (u, v)) {
                    self.partition(p, y, (u, v));
                }
            }
        }
    }

    /// Квартира целиком: планировка, назначение комнат, мебель.
    pub(crate) fn dwell(&mut self, p: Pen, y: i32, area: Rect, e: Entry, kind: Kind) {
        let mut rooms = self.plan(p, y, area, e);
        self.assign(p, y, &mut rooms, e.shared);
        self.dress(p, y, area, e.more, &rooms, kind);
    }

    /// Комнаты квартиры вместе с частями за углом. Тесных комнат не бывает: чертёж, в котором такая вышла, стирают
    /// и чертят другой. Если не вышло ни разу, комнаты идут одна за другой, а в самом малом доме комната одна.
    fn plan(&mut self, p: Pen, y: i32, area: Rect, e: Entry) -> Vec<Room> {
        let all = e.more.iter().fold(area, |a, r| Rect::new(a.x0.min(r.x0), a.z0.min(r.z0), a.x1.max(r.x1), a.z1.max(r.z1)));
        let cells: Vec<[i32; 3]> = (all.x0 - 1..=all.x1 + 1).flat_map(|u| (all.z0 - 1..=all.z1 + 1).flat_map(move |v| (0..3).map(move |h| [u, y + h, v]))).collect();
        let was: Vec<B> = cells.iter().map(|c| self.look(p, c[0], c[1], c[2])).collect();
        for n in 0..40 {
            let mut rooms = match n {
                0..30 => self.lay(p, y, area, e),
                30..39 => self.suite(p, y, area, e),
                _ => vec![Room::new(area, vec![e.at])],
            };
            for r in e.more {
                self.attach(p, y, &mut rooms, *r, e, n < 39);
            }
            // Санузел выгораживают, если под него нет комнаты поменьше.
            let mut sizes: Vec<i32> = rooms.iter().filter(|r| r.role != Role::Hall).map(|r| r.r.w() * r.r.d()).collect();
            sizes.sort();
            if n < 39 && (sizes.len() < 3 || sizes[0] > 20) {
                self.nook(p, y, &mut rooms);
            }
            self.mend(p, y, &mut rooms, e);
            if n == 39 || self.spacious(p, y, &rooms) {
                return rooms;
            }
            for (c, b) in cells.iter().zip(&was) {
                if self.look(p, c[0], c[1], c[2]) != *b {
                    self.put(p, c[0], c[1], c[2], *b);
                }
            }
        }
        unreachable!("последний чертёж годится любой")
    }

    /// В каждой комнате хватает места, и ни одна не уже трёх клеток, а прихожая двух.
    fn spacious(&self, p: Pen, y: i32, rooms: &[Room]) -> bool {
        rooms.iter().all(|rm| {
            let r = rm.r;
            let n = (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).filter(|c| rm.has(*c) && self.void(p, y, *c)).count() as i32;
            n >= ROOMY && r.w().min(r.d()) >= if rm.role == Role::Hall { 2 } else { 3 }
        })
    }

    /// Срезанный угол дома может съесть комнату, через которую шла дверь. Отрезанным комнатам пробивают другую.
    fn mend(&mut self, p: Pen, y: i32, rooms: &mut [Room], e: Entry) {
        let front = (e.at.0 - e.dir.0, e.at.1 - e.dir.1);
        for _ in 0..8 {
            let mut near = vec![e.at];
            let mut k = 0;
            while k < near.len() {
                for d in SIDES {
                    let n = step(near[k], d);
                    if n != front && !near.contains(&n) && (self.void(p, y, n) || self.look(p, n.0, y, n.1) == B::Door) {
                        near.push(n);
                    }
                }
                k += 1;
            }
            let wall = near.iter().filter(|c| self.void(p, y, **c)).flat_map(|&c| SIDES.map(|d| (c, step(c, d), step(step(c, d), d)))).find(|&(_, w, n)| {
                self.look(p, w.0, y, w.1) == B::Wallpaper && !near.contains(&n) && self.void(p, y, n) && rooms.iter().any(|r| r.has(n))
            });
            let Some((c, w, n)) = wall else { return };
            self.way(p, y, w, false);
            for s in [c, n] {
                if let Some(r) = rooms.iter_mut().find(|r| r.has(s)) {
                    r.keep.push(s);
                }
            }
        }
    }

    /// Дверь из готовых комнат в часть квартиры за стеной. Большую часть делит дальше.
    fn attach(&mut self, p: Pen, y: i32, rooms: &mut Vec<Room>, r: Rect, e: Entry, split: bool) {
        let mut can = vec![];
        for u in r.x0..=r.x1 {
            for v in r.z0..=r.z1 {
                for d in SIDES {
                    let (s, wall) = ((u, v), step((u, v), d));
                    let n = step(wall, d);
                    if r.has(wall.0, wall.1) || !self.void(p, y, s) || !self.void(p, y, n) || self.look(p, wall.0, y, wall.1) != B::Wallpaper {
                        continue;
                    }
                    if let Some(i) = rooms.iter().position(|q| q.has(n)) {
                        can.push((i, s, wall, n));
                    }
                }
            }
        }
        if can.is_empty() {
            return self.shut(p, y, r);
        }
        // Лучше из прихожей, чем через спальню.
        let halls: Vec<_> = can.iter().copied().filter(|c| rooms[c.0].role == Role::Hall).collect();
        let (i, s, wall, n) = self.r.pick(if halls.is_empty() { &can } else { &halls });
        let arch = self.r.chance(0.3);
        self.way(p, y, wall, arch);
        rooms[i].keep.push(n);
        if split && r.w() * r.d() > 48 {
            let more = self.suite(p, y, r, Entry { at: s, ..e });
            rooms.extend(more);
        } else {
            rooms.push(Room::new(r, vec![s]));
        }
    }

    /// Без клеток zone комната остаётся одним куском.
    fn whole(&self, p: Pen, y: i32, rm: &Room, zone: Rect) -> bool {
        let mut left: Vec<(i32, i32)> = (rm.r.x0..=rm.r.x1).flat_map(|u| (rm.r.z0..=rm.r.z1).map(move |v| (u, v))).filter(|&c| rm.has(c) && !zone.has(c.0, c.1) && self.void(p, y, c)).collect();
        let mut q: Vec<(i32, i32)> = left.pop().into_iter().collect();
        while let Some(c) = q.pop() {
            for d in SIDES {
                if let Some(i) = left.iter().position(|l| *l == step(c, d)) {
                    q.push(left.swap_remove(i));
                }
            }
        }
        left.is_empty()
    }

    /// Санузел в углу комнаты: стены с двух сторон и дверь. Окна не закрывает.
    fn nook(&mut self, p: Pen, y: i32, rooms: &mut Vec<Room>) {
        let mut can = vec![];
        for (i, rm) in rooms.iter().enumerate().filter(|(_, r)| r.role != Role::Hall && r.not.is_none()) {
            let r = rm.r;
            for (n, m) in [(3, 4), (4, 3), (4, 4), (3, 5), (5, 3)] {
                if r.w() < n + 3 || r.d() < m + 3 {
                    continue;
                }
                for (left, near) in [(true, true), (true, false), (false, true), (false, false)] {
                    let c = Rect::new(if left { r.x0 } else { r.x1 - n + 1 }, if near { r.z0 } else { r.z1 - m + 1 }, if left { r.x0 + n - 1 } else { r.x1 }, if near { r.z0 + m - 1 } else { r.z1 });
                    let (wu, wv) = (if left { c.x1 + 1 } else { c.x0 - 1 }, if near { c.z1 + 1 } else { c.z0 - 1 });
                    let zone = Rect::new(c.x0.min(wu), c.z0.min(wv), c.x1.max(wu), c.z1.max(wv));
                    let clear = (zone.x0..=zone.x1).all(|u| (zone.z0..=zone.z1).all(|v| self.void(p, y, (u, v)))) && !rm.keep.iter().any(|k| zone.has(k.0, k.1));
                    let lit = (zone.x0 - 1..=zone.x1 + 1).any(|u| (zone.z0 - 1..=zone.z1 + 1).any(|v| self.look(p, u, y + 1, v) == B::Glass));
                    // Двери с обеих сторон, между ними стена.
                    let doors: Vec<_> = (c.x0..=c.x1).map(|u| ((u, wv), (0, wv - if near { c.z1 } else { c.z0 }))).chain((c.z0..=c.z1).map(|v| ((wu, v), (wu - if left { c.x1 } else { c.x0 }, 0)))).filter(|(w, d)| self.void(p, y, step(*w, *d)) && r.has(w.0 + d.0, w.1 + d.1)).collect();
                    if clear && !doors.is_empty() && self.whole(p, y, rm, zone) {
                        can.push((lit, r.w() * r.d() < 44, i, c, (wu, wv), doors));
                    }
                }
            }
        }
        let best = can.iter().map(|c| (c.0, c.1)).min();
        can.retain(|c| Some((c.0, c.1)) == best);
        if can.is_empty() {
            return;
        }
        let k = self.r.range(0, can.len() as i32) as usize;
        let (_, _, i, c, (wu, wv), doors) = can.swap_remove(k);
        for u in c.x0.min(wu)..=c.x1.max(wu) {
            self.partition(p, y, (u, wv));
        }
        for v in c.z0.min(wv)..=c.z1.max(wv) {
            self.partition(p, y, (wu, v));
        }
        let (w, d) = self.r.pick(&doors);
        self.way(p, y, w, false);
        rooms[i].not = Some(c);
        rooms[i].keep.push(step(w, d));
        rooms.push(Room::new(c, vec![(w.0 - d.0, w.1 - d.1)]));
    }

    /// Этаж дома на одну семью: внизу кухня и гостиная, наверху (up) спальни и ванная.
    pub(crate) fn level(&mut self, p: Pen, y: i32, area: Rect, e: Entry, up: bool) {
        let mut rooms = self.plan(p, y, area, e);
        let mut list: Vec<usize> = (0..rooms.len()).filter(|&i| rooms[i].role != Role::Hall).collect();
        list.sort_by_key(|&i| rooms[i].r.w() * rooms[i].r.d());
        let n = list.len();
        for (k, &i) in list.iter().enumerate() {
            let small = rooms[i].r.w() * rooms[i].r.d() < 16;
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
        self.dress(p, y, area, e.more, &rooms, Kind::Village);
    }

    /// Полы, кровати и мебель комнат, которым уже назначено, чем быть.
    fn dress(&mut self, p: Pen, y: i32, area: Rect, more: &[Rect], rooms: &[Room], kind: Kind) {
        let taste = self.r.pick(&match self.theme {
            Theme::Drunk => [Taste::Poor, Taste::Poor, Taste::Poor, Taste::Soviet, Taste::Soviet, Taste::Bare, Taste::Poor, Taste::Poor],
            Theme::Doctor => [Taste::Modern, Taste::Modern, Taste::Soviet, Taste::Soviet, Taste::Modern, Taste::Modern, Taste::Soviet, Taste::Modern],
            Theme::Rich => [Taste::Luxe, Taste::Luxe, Taste::Luxe, Taste::Luxe, Taste::Luxe, Taste::Luxe, Taste::Modern, Taste::Modern],
            _ if self.rich == 0 => [Taste::Poor, Taste::Poor, Taste::Poor, Taste::Poor, Taste::Soviet, Taste::Soviet, Taste::Soviet, Taste::Bare],
            _ if self.rich == 2 => [Taste::Modern, Taste::Modern, Taste::Modern, Taste::Modern, Taste::Luxe, Taste::Soviet, Taste::Soviet, Taste::Bare],
            _ => [Taste::Soviet, Taste::Soviet, Taste::Soviet, Taste::Modern, Taste::Modern, Taste::Modern, Taste::Poor, Taste::Bare],
        });
        let base = match taste {
            Taste::Soviet => self.r.pick(&[B::Parquet, B::Floor, B::Lino]),
            Taste::Modern => self.r.pick(&[B::Parquet, B::Lino, B::Parquet]),
            Taste::Poor => self.r.pick(&[B::Floor, B::Lino]),
            Taste::Bare => B::Floor,
            Taste::Luxe => B::Parquet,
        };
        let wet = self.r.pick(&[B::Tile, B::Tile, B::Lino]);
        for area in more.iter().chain([&area]) {
            for u in area.x0..=area.x1 {
                for v in area.z0..=area.z1 {
                    // Срезанный угол дома остаётся улицей.
                    if self.look(p, u, y - 1, v).floor() {
                        // Протёртый линолеум: местами видны доски.
                        let worn = taste == Taste::Poor && base == B::Lino && (u * 7 + v * 13 + u * v).rem_euclid(9) < 2;
                        self.put(p, u, y - 1, v, if worn { B::Floor } else { base });
                    }
                }
            }
        }
        for rm in rooms {
            let b = match rm.role {
                Role::Bath => B::Tile,
                Role::Hall if taste == Taste::Luxe => B::Tile,
                Role::Kitchen => wet,
                _ => continue,
            };
            for u in rm.r.x0..=rm.r.x1 {
                for v in rm.r.z0..=rm.r.z1 {
                    if self.look(p, u, y - 1, v).floor() {
                        self.put(p, u, y - 1, v, b);
                    }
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
        self.settle_in(p, y, rooms, taste, kind);
    }

    // ---------- Планировка ----------

    fn lay(&mut self, p: Pen, y: i32, area: Rect, e: Entry) -> Vec<Room> {
        let deep = e.dir.0 == 0;
        let (len, wide) = if deep { (area.d(), area.w()) } else { (area.w(), area.d()) };
        let o = (if e.dir.0 < 0 { area.x1 } else { area.x0 }, if e.dir.1 < 0 { area.z1 } else { area.z0 });
        let ax = Axes { o, a: e.dir, b: if deep { (1, 0) } else { (0, 1) } };
        let t0 = if deep { e.at.0 - area.x0 } else { e.at.1 - area.z0 };
        // Комната по бокам коридора: стена и хотя бы три клетки.
        let side = (t0 - 1).max(wide - 2 - t0);
        let mut ways = vec![];
        if len >= 6 && side >= 4 {
            ways.extend(if side <= 10 { &[0, 0, 0, 0][..] } else { &[0] });
        }
        if len >= 6 && wide >= 8 {
            ways.extend([1, 1, 1]);
        }
        if len.max(wide) >= 7 && len.min(wide) >= 3 && !e.shared {
            ways.push(2);
        }
        if len >= 7 && wide >= 7 && len * wide <= 72 && !e.shared {
            ways.push(3);
        }
        // Большая кухня-гостиная у входа, спальни за ней. В новых домах чаще.
        if len >= 9 && wide >= 5 && !e.shared {
            ways.extend([&[4][..], &[4], &[4, 4, 4]][self.rich.min(2) as usize]);
        }
        // Распашонка: гостиная насквозь посередине, по комнате или по две с каждого бока.
        if wide >= 12 && len >= 5 && (4..wide - 4).contains(&t0) && !e.shared {
            ways.extend([5, 5]);
        }
        ways.extend(crate::plans::more((len, wide), t0, e.shared));
        if ways.is_empty() {
            return if len.max(wide) >= 6 { self.suite(p, y, area, e) } else { vec![Room::new(area, vec![e.at])] };
        }
        match self.r.pick(&ways) {
            0 => self.passage(p, y, ax, (len, wide), t0, e),
            1 => self.across(p, y, ax, (len, wide), t0, e),
            2 => self.suite(p, y, area, e),
            4 => self.salon(p, y, ax, (len, wide), t0, e),
            5 => self.wings(p, y, ax, (len, wide), t0, e),
            n if n > 5 => self.other_plan(n, p, y, ax, (len, wide), t0, e),
            _ => self.open_plan(p, y, ax, (len, wide), t0, e),
        }
    }

    /// Коридор от двери вглубь, комнаты по бокам и, бывает, ещё одна в конце.
    fn passage(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let along = ax.a.0 != 0;
        let pier = |s: i32| (e.pier)(along, if along { ax.at(s, 0).0 } else { ax.at(s, 0).1 });
        // Коридор в две клетки, если комнатам по бокам места хватает.
        let mut c0 = if t0 >= 4 { t0 } else { 0 };
        let mut c1 = if wide - 1 - t0 >= 4 { t0 } else { wide - 1 };
        if c0 == c1 && c0 >= 5 && (wide - 1 - c1 < 6 || self.r.chance(0.5)) {
            c0 -= 1;
        } else if c0 == c1 && wide - 1 - c1 >= 5 {
            c1 += 1;
        }
        if c0 == c1 && c0 >= 5 {
            c0 -= 1;
        }
        // Проход до середины широкой прихожей не нужен: лишнее достаётся комнатам.
        if c1 - c0 > 2 && c0 == 0 && t0 < 2 {
            c1 = c1.min(2.max(t0));
        }
        let mut hall = Room { r: ax.rect(0, c0, 0, c1), keep: vec![ax.at(0, t0)], role: Role::Hall, not: None };
        let mut out = vec![];
        // Комната в конце во всю ширину.
        let mut stop = len - 1;
        let ends: Vec<i32> = (3..=6).filter(|n| n * wide >= ROOMY && len - 1 - n >= 6).map(|n| len - 1 - n).collect();
        let through = |c: &City, s: i32| (c0..=c1).filter(|&t| c.void(p, y, ax.at(s - 1, t)) && c.void(p, y, ax.at(s + 1, t))).collect::<Vec<i32>>();
        let ends: Vec<i32> = ends.into_iter().filter(|&s| !through(self, s).is_empty()).collect();
        if !ends.is_empty() && self.r.chance(0.65) {
            let good: Vec<i32> = ends.iter().copied().filter(|s| pier(*s)).collect();
            let s = self.r.pick(if good.is_empty() { &ends } else { &good });
            let t = self.r.pick(&through(self, s));
            (0..wide).for_each(|t| self.partition(p, y, ax.at(s, t)));
            let arch = self.r.chance(0.3);
            self.way(p, y, ax.at(s, t), arch);
            hall.keep.push(ax.at(s - 1, t));
            out.push(Room::new(ax.rect(s + 1, 0, len - 1, wide - 1), vec![ax.at(s + 1, t)]));
            stop = s - 1;
        }
        hall.r = ax.rect(0, c0, stop, c1);
        for (wall, near, t_far) in [(c0 - 1, c0 - 2, 0), (c1 + 1, c1 + 2, wide - 1)] {
            if wall < 1 || wall > wide - 2 {
                continue;
            }
            (0..=stop).for_each(|s| self.partition(p, y, ax.at(s, wall)));
            let far = (t_far - near).abs() + 1;
            if far > 10 {
                // Сторона глубже комнаты: за первой идут следующие.
                let (r, at) = (ax.rect(0, near, stop, t_far), self.r.range(0, stop + 1));
                self.way(p, y, ax.at(at, wall), false);
                hall.keep.push(ax.at(at, if wall < t0 { wall + 1 } else { wall - 1 }));
                let more = self.suite(p, y, r, Entry { at: ax.at(at, near), ..e });
                out.extend(more);
                continue;
            }
            // Чем глубже комната, тем она может быть уже.
            let parts = segments(&mut self.r, stop + 1, least(far).min(stop + 1), 7, pier);
            for (i, &(a, b)) in parts.iter().enumerate() {
                if i > 0 {
                    for t in near.min(t_far)..=near.max(t_far) {
                        self.partition(p, y, ax.at(a - 1, t));
                    }
                }
                let can: Vec<i32> = (a..=b).filter(|&s| self.void(p, y, ax.at(s, near)) && self.void(p, y, ax.at(s, 2 * wall - near))).collect();
                if can.is_empty() {
                    self.shut(p, y, ax.rect(a, near, b, t_far));
                    continue;
                }
                let s = self.r.pick(&can);
                self.way(p, y, ax.at(s, wall), false);
                hall.keep.push(ax.at(s, if wall < t0 { wall + 1 } else { wall - 1 }));
                out.push(Room::new(ax.rect(a, near, b, t_far), vec![ax.at(s, near)]));
            }
        }
        out.push(hall);
        out
    }

    /// Входят сразу в большую комнату с кухней, за ней поперёк стоят спальни. Ванную в углу выгородит `nook`.
    fn salon(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let (along, across) = (ax.a.0 != 0, ax.b.0 != 0);
        let pier = |s: i32| (e.pier)(along, if along { ax.at(s, 0).0 } else { ax.at(s, 0).1 });
        let split = |t: i32| (e.pier)(across, if across { ax.at(0, t).0 } else { ax.at(0, t).1 });
        let through = |c: &City, s: i32, (a, b): (i32, i32)| (a..=b).filter(|&t| c.void(p, y, ax.at(s - 1, t)) && c.void(p, y, ax.at(s + 1, t))).collect::<Vec<i32>>();
        // Спальням остаётся от трёх до пяти клеток глубины.
        let cuts: Vec<i32> = (len - 6..=len - 4).filter(|&s| s >= 5).collect();
        let good: Vec<i32> = cuts.iter().copied().filter(|s| pier(*s)).collect();
        let s = self.r.pick(if good.is_empty() { &cuts } else { &good });
        let parts = segments(&mut self.r, wide, least(len - 1 - s), 7, split);
        if parts.iter().any(|q| through(self, s, *q).is_empty()) {
            return self.suite(p, y, ax.rect(0, 0, len - 1, wide - 1), e);
        }
        (0..wide).for_each(|t| self.partition(p, y, ax.at(s, t)));
        let mut big = Room { role: Role::Salon, ..Room::new(ax.rect(0, 0, s - 1, wide - 1), vec![ax.at(0, t0)]) };
        let mut out = vec![];
        for (i, &(a, b)) in parts.iter().enumerate() {
            if i > 0 {
                (s + 1..len).for_each(|k| self.partition(p, y, ax.at(k, a - 1)));
            }
            let can: Vec<i32> = (a..=b).filter(|&t| self.void(p, y, ax.at(s + 1, t)) && self.void(p, y, ax.at(s - 1, t))).collect();
            let t = self.r.pick(&can);
            self.way(p, y, ax.at(s, t), false);
            big.keep.push(ax.at(s - 1, t));
            out.push(Room::new(ax.rect(s + 1, a, len - 1, b), vec![ax.at(s + 1, t)]));
        }
        out.push(big);
        out
    }

    /// Гостиная от входа до противоположной стены, двери в боковые комнаты прямо из неё.
    fn wings(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let (along, across) = (ax.a.0 != 0, ax.b.0 != 0);
        let pier = |s: i32| (e.pier)(along, if along { ax.at(s, 0).0 } else { ax.at(s, 0).1 });
        let split = |t: i32| (e.pier)(across, if across { ax.at(0, t).0 } else { ax.at(0, t).1 });
        // Стены гостиной: между ними от трёх до пяти клеток, по бокам не меньше трёх.
        let mut can: Vec<(i32, i32)> = (3..t0).flat_map(|a| (t0 + 1..wide - 3).map(move |b| (a, b))).filter(|(a, b)| (4..=7).contains(&(b - a))).collect();
        if can.is_empty() {
            return self.suite(p, y, ax.rect(0, 0, len - 1, wide - 1), e);
        }
        let best = can.iter().map(|c| i32::from(!split(c.0)) + i32::from(!split(c.1))).min();
        can.retain(|c| Some(i32::from(!split(c.0)) + i32::from(!split(c.1))) == best);
        let (l, r) = self.r.pick(&can);
        let mut mid = Room::new(ax.rect(0, l + 1, len - 1, r - 1), vec![ax.at(0, t0)]);
        let mut out = vec![];
        for (wall, near, far) in [(l, l - 1, 0), (r, r + 1, wide - 1)] {
            (0..len).for_each(|s| self.partition(p, y, ax.at(s, wall)));
            for (i, &(a, b)) in segments(&mut self.r, len, least((far - near).abs() + 1), 7, pier).iter().enumerate() {
                if i > 0 {
                    (near.min(far)..=near.max(far)).for_each(|t| self.partition(p, y, ax.at(a - 1, t)));
                }
                let can: Vec<i32> = (a..=b).filter(|&s| self.void(p, y, ax.at(s, near)) && self.void(p, y, ax.at(s, 2 * wall - near))).collect();
                if can.is_empty() {
                    self.shut(p, y, ax.rect(a, near, b, far));
                    continue;
                }
                let s = self.r.pick(&can);
                self.way(p, y, ax.at(s, wall), false);
                mid.keep.push(ax.at(s, 2 * wall - near));
                out.push(Room::new(ax.rect(a, near, b, far), vec![ax.at(s, near)]));
            }
        }
        out.push(mid);
        out
    }

    /// Прихожая вдоль стены с дверью, комнаты в ряд за ней.
    fn across(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let along = ax.b.0 != 0;
        let pier = |t: i32| (e.pier)(along, if along { ax.at(0, t).0 } else { ax.at(0, t).1 });
        let deep = 2;
        let mut hall = Room { r: ax.rect(0, 0, deep - 1, wide - 1), keep: vec![ax.at(0, t0)], role: Role::Hall, not: None };
        (0..wide).for_each(|t| self.partition(p, y, ax.at(deep, t)));
        let mut out = vec![];
        for (i, &(a, b)) in segments(&mut self.r, wide, least(len - deep - 1), 7, pier).iter().enumerate() {
            if i > 0 {
                (deep + 1..len).for_each(|s| self.partition(p, y, ax.at(s, a - 1)));
            }
            let can: Vec<i32> = (a..=b).filter(|&t| self.void(p, y, ax.at(deep + 1, t)) && self.void(p, y, ax.at(deep - 1, t))).collect();
            if can.is_empty() {
                self.shut(p, y, ax.rect(deep + 1, a, len - 1, b));
                continue;
            }
            let t = self.r.pick(&can);
            self.way(p, y, ax.at(deep, t), false);
            hall.keep.push(ax.at(deep - 1, t));
            out.push(Room::new(ax.rect(deep + 1, a, len - 1, b), vec![ax.at(deep + 1, t)]));
        }
        out.push(hall);
        out
    }

    /// Одна большая комната и ванная в углу.
    fn open_plan(&mut self, p: Pen, y: i32, ax: Axes, (len, wide): (i32, i32), t0: i32, e: Entry) -> Vec<Room> {
        let (n, m) = self.r.pick(&[(3, 4), (4, 3)]);
        // Угол подальше от двери, у входа или в глубине.
        let low = t0 > m || (t0 >= wide - 1 - m && t0 != 0);
        let near = self.r.chance(0.5);
        let (s0, s1, ws) = if near { (0, n - 1, n) } else { (len - n, len - 1, len - n - 1) };
        let (a, b, wt) = if low { (0, m - 1, m) } else { (wide - m, wide - 1, wide - m - 1) };
        let area = ax.rect(0, 0, len - 1, wide - 1);
        let clear = (s0.min(ws)..=s1.max(ws)).all(|s| (a.min(wt)..=b.max(wt)).all(|t| self.void(p, y, ax.at(s, t))));
        let doors: Vec<i32> = (a..=b).filter(|&t| self.void(p, y, ax.at(if near { ws + 1 } else { ws - 1 }, t))).collect();
        if near && (a.min(wt)..=b.max(wt)).contains(&t0) || !clear || doors.is_empty() {
            return self.suite(p, y, area, e);
        }
        for t in a.min(wt)..=b.max(wt) {
            self.partition(p, y, ax.at(ws, t));
        }
        for s in s0..=s1 {
            self.partition(p, y, ax.at(s, wt));
        }
        let t = self.r.pick(&doors);
        self.way(p, y, ax.at(ws, t), false);
        let out = ax.at(if near { ws + 1 } else { ws - 1 }, t);
        let inn = ax.at(if near { ws - 1 } else { ws + 1 }, t);
        vec![Room::new(ax.rect(s0, a, s1, b), vec![inn]), Room { not: Some(ax.rect(s0, a, s1, b)), ..Room::new(area, vec![ax.at(0, t0), out]) }]
    }

    /// Старая планировка без коридора: из комнаты в комнату.
    pub(crate) fn suite(&mut self, p: Pen, y: i32, area: Rect, e: Entry) -> Vec<Room> {
        let mut done: Vec<Room> = vec![];
        let mut todo = vec![Room::new(area, vec![e.at])];
        while let Some(rm) = todo.pop() {
            let (w, d) = (rm.r.w(), rm.r.d());
            let wide = w > d || (w == d && self.r.chance(0.5));
            let len = w.max(d);
            let edge = least(w.min(d)).max(if len >= 9 { 4 } else { 3 });
            let cut: Vec<i32> = (edge..len - edge)
                .map(|i| if wide { rm.r.x0 + i } else { rm.r.z0 + i })
                .filter(|&c| rm.keep.iter().all(|k| (if wide { k.0 } else { k.1 }) != c))
                .collect();
            if len < 7 || w * d < 32 || cut.is_empty() || (w * d < 56 && self.r.chance(0.5)) {
                done.push(rm);
                continue;
            }
            let good: Vec<i32> = cut.iter().copied().filter(|&c| (e.pier)(wide, c)).collect();
            let c = self.r.pick(if good.is_empty() { &cut } else { &good });
            let (mut a, mut b) = (rm.clone(), rm.clone());
            let line = if wide { rm.r.z0..=rm.r.z1 } else { rm.r.x0..=rm.r.x1 };
            let can: Vec<i32> = line.clone().filter(|&k| [-1, 1].iter().all(|s| self.void(p, y, if wide { (c + s, k) } else { (k, c + s) }))).collect();
            if can.is_empty() {
                // За стеной срезанный угол дома: дверь некуда ставить.
                done.push(rm);
                continue;
            }
            let at = self.r.pick(&can);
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
        if list.is_empty() {
            rooms.iter_mut().for_each(|r| r.role = Role::Studio);
            return;
        }
        if list.len() == 1 {
            rooms[list[0]].role = Role::Studio;
            return;
        }
        // Кухня уже есть: остальное, кроме ванной, спальни.
        if rooms.iter().any(|r| r.role == Role::Salon) {
            list.retain(|&i| rooms[i].role != Role::Salon);
            for (n, &i) in list.iter().rev().enumerate() {
                rooms[i].role = if n == 0 { Role::Sleep } else if n + 1 == list.len() { Role::Bath } else { self.r.pick(&[Role::Kids, Role::Kids, Role::Study, Role::Sleep]) };
            }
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
            } else if area < 16 && self.r.chance(0.4) {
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
                let double = matches!(taste, Taste::Modern | Taste::Luxe) && area >= 20;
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
            (Theme::Doctor, Bath | Kitchen | Living | Single | Studio | Salon) => &[(B::MedBox, 1.0), (B::MedBox, 0.5)],
            (Theme::Rich, Bath) => &[(B::MedBox, 1.0)],
            (Theme::Rich, Kitchen | Salon) => &[(B::Cabinet, 0.6)],
            (Theme::Hunter, Living | Single | Studio | Salon) => &[(B::Locker, 1.0)],
            (Theme::Hoarder, Kitchen | Kids | Pantry | Single | Studio | Salon) => &[(B::Shelf, 1.0), (B::Shelf, 0.8), (B::Crate, 0.7)],
            (Theme::Master, Living | Kids | Study | Single | Studio | Salon) => &[(B::Crate, 1.0), (B::Crate, 0.6)],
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
            Salon => {
                self.counter(p, y, rm, taste, kind);
                self.long(p, y, rm, B::Sofa);
                let n = self.r.range(2, 5);
                self.table(p, y, rm, n);
                self.wallside(p, y, rm, B::Tv, kind);
                if taste == Taste::Luxe || self.r.chance(0.4) {
                    self.rug(p, y, rm);
                }
                if odds(self, 0.6) {
                    self.wallside(p, y, rm, B::Shelf, kind);
                }
            }
            Living => match taste {
                Taste::Luxe => {
                    // Книжная стена, два дивана у ковра, обеденный стол на четверых.
                    self.row(p, y, rm, &[B::Shelf, B::Shelf, B::Tv, B::Shelf][..if spare < 1.0 { 1 } else { 4 }], kind);
                    self.long(p, y, rm, B::Sofa);
                    if area >= 14 {
                        self.long(p, y, rm, B::Sofa);
                    }
                    self.rug(p, y, rm);
                    if area >= 18 {
                        self.table(p, y, rm, 4);
                    }
                }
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
                if matches!(taste, Taste::Soviet | Taste::Luxe) && self.r.chance(0.6) {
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
    pub(crate) fn fits(&self, p: Pen, y: i32, rm: &Room, spots: &[(i32, i32)], b: B) -> bool {
        let r = rm.r;
        let air = |s: (i32, i32)| rm.has(s) && self.look(p, s.0, y, s.1) == B::Air && self.indoor(p, y, s);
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
    pub(crate) fn set(&mut self, p: Pen, y: i32, s: (i32, i32), b: B, kind: Kind) {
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
    pub(crate) fn rim(rm: &Room) -> Vec<(i32, i32)> {
        let r = rm.r;
        (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| (u, v))).filter(|s| s.0 == r.x0 || s.0 == r.x1 || s.1 == r.z0 || s.1 == r.z1).collect()
    }
    /// За клеткой окно: высокая мебель его закроет.
    pub(crate) fn window(&self, p: Pen, y: i32, s: (i32, i32)) -> bool {
        SIDES.iter().any(|&d| self.look(p, s.0 + d.0, y + 1, s.1 + d.1) == B::Glass)
    }

    /// Предмет к стене.
    pub(crate) fn wallside(&mut self, p: Pen, y: i32, rm: &Room, b: B, kind: Kind) -> bool {
        // Жилую комнату не заставляют: половина пола остаётся свободной.
        if matches!(kind, Kind::Flat | Kind::Village) && self.spare_cells(p, y, rm) * 2 <= rm.r.w() * rm.r.d() {
            return false;
        }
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
    pub(crate) fn first<const N: usize>(&mut self, p: Pen, y: i32, rm: &Room, b: B, mut can: Vec<[(i32, i32); N]>) -> bool {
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
            Taste::Luxe => &[B::Fridge, B::Cabinet, B::Sink, B::Cabinet, B::Stove, B::Cabinet],
            _ if self.r.chance(0.5) => &[B::Fridge, B::Cabinet, B::Stove, B::Sink, B::Cabinet],
            _ => &[B::Cabinet, B::Sink, B::Cabinet, B::Stove, B::Fridge],
        };
        let list: Vec<B> = list.iter().copied().filter(|b| !(robbed && *b == B::Fridge)).collect();
        let n = self.row(p, y, rm, &list, kind);
        for b in &list[n..] {
            self.wallside(p, y, rm, *b, kind);
        }
    }
    /// Стол и стулья вокруг. Посреди комнаты он стоит только в просторной, в остальных у стены.
    /// Перед дверью и в узком проходе между вещами его не бывает.
    pub(crate) fn table(&mut self, p: Pen, y: i32, rm: &Room, chairs: i32) -> bool {
        let r = rm.r;
        let wide = r.w().min(r.d()) >= 5;
        let busy = |c: &City, s: (i32, i32)| !r.has(s.0, s.1) || c.look(p, s.0, y, s.1) != B::Air;
        let mut can: Vec<[(i32, i32); 1]> = if wide { (r.x0..=r.x1).flat_map(|u| (r.z0..=r.z1).map(move |v| [(u, v)])).collect() } else { Self::rim(rm).into_iter().map(|s| [s]).collect() };
        can.retain(|&[s]| {
            let [a, b] = [((1, 0), (-1, 0)), ((0, 1), (0, -1))].map(|(d, e)| [busy(self, step(s, d)), busy(self, step(s, e))]);
            let gate = |a: [bool; 2], b: [bool; 2]| a == [true; 2] && b == [false; 2];
            !gate(a, b) && !gate(b, a) && rm.keep.iter().all(|k| (k.0 - s.0).abs() + (k.1 - s.1).abs() > 1)
        });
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
                // У срезанного угла прямоугольник комнаты заходит на стену и наружу.
                if self.look(p, u, y - 1, v).floor() {
                    self.put(p, u, y - 1, v, B::Carpet);
                }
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
            // Кабинет штаба: стол и бумаги. Железные шкафы в части стоят только в оружейной: по ним считается её добыча.
            Kind::Army => {
                self.table(p, y, &rm, 2);
                for (b, k) in [(B::Cabinet, 0.7), (B::Shelf, 0.5), (B::Cabinet, 0.2), (B::Chair, 0.7)] {
                    if self.r.chance(k) {
                        self.wallside(p, y, &rm, b, kind);
                    }
                }
            }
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
        self.fit_out(p, y, &rm, kind);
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
                    self.put(p, u, y, v, Self::leftover(kind, (u, v)));
                }
            }
        }
        self.fit_out(p, y, &rm, kind);
    }
    /// Кафе, парикмахерская, аптека: небольшое помещение на первом этаже. Возвращает, что вышло: 0 и 1 кафе, 2 аптека, 3 парикмахерская.
    pub(crate) fn parlour(&mut self, p: Pen, y: i32, rm: Room) -> i32 {
        let kind = Kind::Shop;
        let what = self.r.range(0, 4);
        match what {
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
        self.fit_out(p, y, &rm, kind);
        what
    }
}
