//! Следы катастрофы: кордоны и баррикады поперёк улиц, госпитальные палатки, рухнувший подъезд. Блокпосты у мостов ставит `parks`.
//!
//! Место выбирают в готовом городе, поэтому каждое сначала проверяет себя: рядом нет дверей и машин, а перегороженную
//! улицу можно обойти. Случай здесь свой, остальной город от этих мест почти не сдвигается.
use crate::autos::{Auto, Model, State};
use crate::city::*;
use crate::roads::*;
use crate::tales::{Tale, Told};
use std::collections::{HashMap, HashSet, VecDeque};
use world::*;

/// Что случилось на этом месте.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Event {
    /// Блокпост у моста.
    Post,
    /// Оцепление поперёк улицы: сетка на бетоне, в ней один проход.
    Cordon,
    /// Жильцы перегородили улицу мебелью, прохода нет.
    Barricade,
    /// Полевой госпиталь: две палатки за сеткой.
    Camp,
    /// Подъезд сложился от взрыва газа.
    Ruin,
}
impl Event {
    pub fn name(self) -> &'static str {
        ["блокпост", "кордон", "баррикада", "госпиталь", "развалины"][self as usize]
    }
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// Ближе друг к другу такие места не ставят.
const APART: i32 = 48;
/// Самый длинный обход перегороженной улицы, шагов.
const AROUND: i32 = 170;

/// Улица поперёк: клетки от стены до стены и куда она идёт.
struct Row {
    /// Клетка на оси улицы.
    x: i32,
    z: i32,
    /// Улица идёт вдоль Z, ряд вдоль X.
    along: bool,
    /// Первая и последняя клетка ряда по отношению к оси.
    a: i32,
    b: i32,
}
impl Row {
    /// s вдоль ряда, k поперёк него, вдоль улицы.
    fn at(&self, s: i32, k: i32) -> (i32, i32) {
        if self.along { (self.x + s, self.z + k) } else { (self.x + k, self.z + s) }
    }
}

impl City {
    pub(crate) fn events(&mut self) -> Told {
        let own = Rng::new(self.r.0 ^ 0xE7E7);
        let main = std::mem::replace(&mut self.r, own);
        self.collapse();
        self.camp();
        self.block_street(Event::Cordon);
        for _ in 0..self.r.range(1, 3) {
            self.block_street(Event::Barricade);
        }
        let told = self.event_notes();
        self.r = main;
        told
    }

    /// Далеко ли от других таких мест.
    fn alone(&self, x: i32, z: i32) -> bool {
        self.events.iter().all(|(_, c)| (c[0] - x).abs().max((c[2] - z).abs()) >= APART)
    }
    /// Ровная сухая земля, над ней пусто на h клеток.
    fn flat_ground(&self, x: i32, z: i32, h: i32) -> bool {
        use B::*;
        matches!(self.w.get([x, G, z]), Grass | Dirt | Asphalt | Mark | Paver | Walk | Sand | Gravel | Granite) && (1..=h).all(|y| self.w.get([x, G + y, z]) == Air) && !self.roofed(x, z) && !self.wet(x, z, 3)
    }
    /// Рядом спуск в подвал или приямок: на краю ямы ничего не ставят.
    fn pitted(&self, x: i32, z: i32) -> bool {
        (-2..=2).any(|a| (-2..=2).any(|b| self.w.get([x + a, G, z + b]).pass()))
    }

    // ---------- Поперёк улицы ----------

    fn block_street(&mut self, what: Event) {
        let mut can = vec![];
        for road in &self.plan.roads {
            let fits = match what {
                Event::Cordon => matches!(road.way, Way::Avenue | Way::Street),
                _ => matches!(road.way, Way::Street | Way::Lane | Way::Foot),
            };
            if !fits || road.bridge.is_some() {
                continue;
            }
            for p in road.line.windows(2) {
                let d = [(p[1][0] - p[0][0]).abs(), (p[1][1] - p[0][1]).abs()];
                if d[0].min(d[1]) < d[0].max(d[1]) * 0.35 {
                    can.push((p[0][0] as i32, p[0][1] as i32, d[1] > d[0]));
                }
            }
        }
        // Обход считается долго, поэтому попыток немного: сперва отсеивают места, где и ряд не встаёт.
        let mut tries = 30;
        for _ in 0..4000 {
            if can.is_empty() || tries == 0 {
                return;
            }
            let i = self.r.range(0, can.len() as i32) as usize;
            let (x, z, along) = can.swap_remove(i);
            let from = (x - self.core.0).abs().max((z - self.core.1).abs());
            if what == Event::Cordon && !(45..230).contains(&from) || !self.alone(x, z) {
                continue;
            }
            let Some(row) = self.street_row(x, z, along) else { continue };
            // Баррикаду строят жильцы: их дома должны стоять рядом.
            let homes = self.places.iter().filter(|p| p.kind == Kind::Flat && p.r.x0 < x + 26 && p.r.x1 > x - 26 && p.r.z0 < z + 26 && p.r.z1 > z - 26).count();
            if what == Event::Barricade && homes < 2 {
                continue;
            }
            tries -= 1;
            if self.around(&row).is_none_or(|n| n < 14) {
                continue;
            }
            let at = if what == Event::Cordon { self.cordon(&row) } else { self.barricade(&row) };
            if let Some(at) = at {
                self.events.push((what, at));
                return;
            }
        }
    }

    /// Ряд поперёк улицы от стены до стены. По обе стороны от него свободно: иначе на преграду залезут с лавки.
    fn street_row(&self, x: i32, z: i32, along: bool) -> Option<Row> {
        let mut r = Row { x, z, along, a: 0, b: 0 };
        let wall = |c: (i32, i32)| self.roofed(c.0, c.1) && (1..=2).all(|y| self.w.get([c.0, G + y, c.1]).solid());
        let clear = |r: &Row, s: i32| {
            let c = r.at(s, 0);
            let post = matches!(self.w.get([c.0, G + 1, c.1]), B::Post | B::Log);
            (post || self.flat_ground(c.0, c.1, 3)) && !self.by_door(c.0, G + 1, c.1, 2) && !self.pitted(c.0, c.1) && [-2, -1, 1, 2].iter().all(|&k| { let n = r.at(s, k); self.w.get([n.0, G + 1, n.1]) == B::Air && self.w.stand([n.0, G + 1, n.1]) })
        };
        for sign in [-1, 1] {
            let mut s = 0;
            while !wall(r.at(s + sign, 0)) {
                s += sign;
                if s.abs() > 13 || !clear(&r, s) {
                    return None;
                }
            }
            if sign < 0 { r.a = s } else { r.b = s }
        }
        (clear(&r, 0) && r.b - r.a >= 5).then_some(r)
    }

    /// Сколько шагов в обход ряда, если он закрыт. Дома не в счёт: через чужие двери ходить не обязаны.
    fn around(&self, row: &Row) -> Option<i32> {
        let shut: HashSet<(i32, i32)> = (row.a..=row.b).map(|s| row.at(s, 0)).collect();
        let (from, to) = (row.at(0, -1), row.at(0, 1));
        let (mut seen, mut q) = (HashSet::from([from]), VecDeque::from([(from, 0)]));
        while let Some((c, n)) = q.pop_front() {
            if c == to {
                return Some(n);
            }
            if n == AROUND {
                return None;
            }
            for (a, b) in SIDES {
                let m = (c.0 + a, c.1 + b);
                let at = [m.0, G + 1, m.1];
                if !shut.contains(&m) && self.w.stand(at) && !matches!(self.w.get(at), B::Door | B::Locked | B::Boards) && seen.insert(m) {
                    q.push_back((m, n + 1));
                }
            }
        }
        None
    }

    /// Клетка на сторону k от ряда, где вещь никому не помешает.
    fn free_spot(&self, row: &Row, k: i32) -> Option<(i32, i32)> {
        let mut can: Vec<i32> = (row.a + 1..row.b).collect();
        can.sort_by_key(|s| (s.abs() < 2, s.abs()));
        can.into_iter().map(|s| row.at(s, k)).find(|c| (-1..=1).all(|a| (-1..=1).all(|b| self.flat_ground(c.0 + a, c.1 + b, 3))) && !self.by_door(c.0, G + 1, c.1, 2))
    }

    /// Бетонные блоки с сеткой, один проход у оси; за ними пост под навесом, шкаф и грузовик.
    fn cordon(&mut self, row: &Row) -> Option<Cell> {
        let side = if self.r.chance(0.5) { 1 } else { -1 };
        let hut = [4, 5, 6].into_iter().find_map(|k| self.free_spot(row, side * k))?;
        let gap = self.r.range(-1, 2);
        for s in row.a..=row.b {
            let (x, z) = row.at(s, 0);
            if s == gap || self.w.get([x, G + 1, z]) != B::Air {
                continue;
            }
            // Столбы сетки стоят через каждые четыре блока.
            self.w.put(x, G + 1, z, B::Concrete);
            self.w.put(x, G + 2, z, if (s - gap) % 4 == 1 || s == row.a || s == row.b || s == gap - 1 { B::Concrete } else { B::Fence });
        }
        let at = [hut.0, G + 1, hut.1];
        self.w.put(at[0], G + 1, at[2], B::Locker);
        self.w.put(at[0], G + 2, at[2], B::Locker);
        self.boxes.push((at, Kind::Police, Theme::Plain));
        for (k, n) in [(3, B::Table), (3, B::Chair)] {
            if let Some((x, z)) = self.free_spot(row, side * k) {
                self.w.put(x, G + 1, z, n);
            }
        }
        let paint = 3;
        for k in [8, 9, 10, 11, 12] {
            let (x, z) = row.at(self.r.range(-3, 2), side * k);
            let a = Auto { at: [x, G + 1, z], model: Model::Truck, state: State::DoorOpen, paint, along: row.along, flip: side < 0, yaw: 0 };
            if self.stand_auto(a, false).is_some() {
                break;
            }
        }
        Some(at)
    }

    /// Мебель и доски в два роста от стены до стены. За ней ящик тех, кто её строил.
    fn barricade(&mut self, row: &Row) -> Option<Cell> {
        let side = if self.r.chance(0.5) { 1 } else { -1 };
        let hut = [3, 4, 5].into_iter().find_map(|k| self.free_spot(row, side * k))?;
        let mut low = B::WoodD;
        for s in row.a..=row.b {
            let (x, z) = row.at(s, 0);
            if self.w.get([x, G + 1, z]) != B::Air {
                continue;
            }
            // Диван и железный лист занимают не одну клетку.
            if s.rem_euclid(2) == 0 {
                low = self.r.pick(&[B::WoodD, B::Sofa, B::Sofa, B::Metal, B::Stove, B::Wood]);
            }
            let top = if matches!(low, B::Sofa | B::Stove) { self.r.pick(&[B::Table, B::WoodD]) } else { self.r.pick(&[B::WoodD, B::WoodD, B::Wood, B::Metal, B::Table]) };
            self.w.put(x, G + 1, z, low);
            self.w.put(x, G + 2, z, top);
        }
        let at = [hut.0, G + 1, hut.1];
        self.w.put(at[0], G + 1, at[2], B::Crate);
        self.boxes.push((at, Kind::Yard, Theme::Stash));
        if let Some((x, z)) = self.free_spot(row, side * 3) {
            self.w.put(x, G + 1, z, B::Bench);
        }
        Some(at)
    }

    // ---------- Госпиталь ----------

    /// Две палатки за сеткой 19 на 13. Лучше всего на проезжей части недалеко от больницы: оттуда носили раненых.
    fn camp(&mut self) {
        const SIZE: (i32, i32) = (19, 13);
        let wards: Vec<Rect> = self.places.iter().filter(|p| p.kind == Kind::Hospital).map(|p| p.r).collect();
        let light = |b: B| matches!(b, B::Air | B::Bench | B::Bin | B::Flowers | B::Crop | B::Hedge);
        let mut best: Option<(i32, Rect, u8)> = None;
        // Дороги из деревень: лагерь поперёк такой её запрёт.
        let lanes: Vec<(i32, i32)> = self.plan.roads.iter().filter(|r| r.way == Way::Dirt).flat_map(|r| r.line.iter()).map(|p| (p[0] as i32, p[1] as i32)).collect();
        let (lo, hi) = (self.size.lo() + 4, self.size.hi() - 24);
        for z in (lo..hi).step_by(2) {
            for x in (lo..hi).step_by(2) {
                if self.roofed(x, z) || self.wet(x, z, 4) || self.w.get([x, G + 2, z]) != B::Air {
                    continue;
                }
                for face in [0, 2] {
                    let (w, d) = if face == 0 { SIZE } else { (SIZE.1, SIZE.0) };
                    let r = Rect::new(x, z, x + w - 1, z + d - 1);
                    let far = wards.iter().map(|h| (h.x0 - r.x1).max(r.x0 - h.x1).max(0) + (h.z0 - r.z1).max(r.z0 - h.z1).max(0)).min().unwrap_or(0);
                    let road = (r.z0..=r.z1).filter(|&z| self.plan.part((r.x0 + r.x1) / 2, z) == Part::Road).count() as i32;
                    let cost = far + if road >= 4 { 0 } else { 60 };
                    if best.as_ref().is_some_and(|b| b.0 <= cost) || !self.alone(x + w / 2, z + d / 2) {
                        continue;
                    }
                    let clear = |x: i32, z: i32| light(self.w.get([x, G + 1, z])) && (2..=5).all(|y| self.w.get([x, G + y, z]) == B::Air) && self.w.get([x, G, z]).solid() && self.w.get([x, G, z]) != B::Rail && !self.roofed(x, z) && !self.wet(x, z, 3);
                    // Кольцо вокруг свободно: лагерь обходят с любой стороны, и ничего он не отрезает.
                    if (r.z0 - 1..=r.z1 + 1).all(|z| (r.x0 - 1..=r.x1 + 1).all(|x| clear(x, z) && !self.pitted(x, z)))
                        && (r.z0 - 1..=r.z1 + 1).all(|z| (r.x0 - 1..=r.x1 + 1).all(|x| r.has(x, z) || self.w.stand([x, G + 1, z])))
                        && (r.z0..=r.z1).step_by(3).all(|z| (r.x0..=r.x1).step_by(3).all(|x| !self.by_door(x, G + 1, z, 3)))
                        && !lanes.iter().any(|l| (r.x0 - 3..=r.x1 + 3).contains(&l.0) && (r.z0 - 3..=r.z1 + 3).contains(&l.1))
                    {
                        best = Some((cost, r, face));
                    }
                }
            }
        }
        let Some((_, r, face)) = best else { return };
        let p = Pen::new(r, face);
        let (w, d) = SIZE;
        for u in 0..w {
            for v in 0..d {
                let rim = u == 0 || u == w - 1 || v == 0 || v == d - 1;
                let gate = (8..=10).contains(&u);
                for y in 1..=2 {
                    self.put(p, u, G + y, v, if rim && !gate { B::Fence } else { B::Air });
                }
            }
        }
        for u0 in [2, 10] {
            for a in 0..7i32 {
                let h = 4 - (a - 3).abs();
                for v in 2..d - 2 {
                    for k in 1..=h {
                        // Нижний край полога у самой земли, выше скат в один слой.
                        self.put(p, u0 + a, G + k, v, if k == h || k == 1 && h == 2 { B::Cloth } else { B::Air });
                    }
                }
            }
            // Слева койки, справа лекарства, посередине проход насквозь.
            for v in [3, 4, 6, 7] {
                self.put(p, u0 + 2, G + 1, v, B::Bed);
            }
            self.loot(p, u0 + 4, G + 1, 4, B::MedBox, Kind::Hospital);
            self.loot(p, u0 + 4, G + 1, 7, B::Crate, Kind::Hospital);
            self.put(p, u0 + 4, G + 1, 9, B::Table);
        }
        self.sign(r, face, Kind::Yard, 1, "полевой госпиталь");
        let (x, z) = p.at(6, 4);
        self.events.push((Event::Camp, [x, G + 1, z]));
    }

    // ---------- Рухнувший подъезд ----------

    /// Один подъезд длинного дома сложился: между соседями гора обломков, по которой можно пройти насквозь.
    fn collapse(&mut self) {
        let near = |a: &Rect, b: &Rect| {
            let x = (a.x1 + 1 == b.x0 || b.x1 + 1 == a.x0) && a.z0.max(b.z0) + 5 < a.z1.min(b.z1);
            let z = (a.z1 + 1 == b.z0 || b.z1 + 1 == a.z0) && a.x0.max(b.x0) + 5 < a.x1.min(b.x1);
            (x, z)
        };
        let mut can = vec![];
        for i in 0..self.places.len() {
            let p = &self.places[i];
            if !(4..=10).contains(&p.floors) || !(p.name.starts_with("пятиэтажка") || p.name.starts_with("панельный дом")) || p.r.w().max(p.r.d()) > 24 {
                continue;
            }
            let r = p.r;
            let by: Vec<(bool, bool)> = self.places.iter().filter(|q| q.kind == Kind::Flat).map(|q| near(&r, &q.r)).filter(|n| n.0 != n.1).collect();
            let (x, z) = (by.iter().filter(|n| n.0).count(), by.iter().filter(|n| n.1).count());
            // Соседи с двух сторон, а не с торца и со двора сразу.
            if x.max(z) < 2 || x.min(z) > 0 || self.nests.iter().any(|n| r.has(n[0], n[2])) {
                continue;
            }
            // С крыши не переброшена доска, и дом выходит на улицу.
            let y = G + p.floors * FLOOR;
            let rim = |c: &City, k: i32, f: &dyn Fn(i32, i32) -> bool| (r.x0 - k..=r.x1 + k).any(|x| (r.z0 - k..=r.z1 + k).any(|z| !r.has(x, z) && f(x, z) && inside([x, 0, z]) && c.plan.inner(x, z)));
            let plank = rim(self, 2, &|x, z| self.w.get([x, y, z]) == B::WoodD && self.w.get([x, y - 1, z]) == B::Air);
            let street = rim(self, 6, &|x, z| matches!(self.plan.part(x, z), Part::Walk | Part::Road));
            if !plank && street && self.alone((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2) {
                can.push((i, x == 2));
            }
        }
        if can.is_empty() {
            return;
        }
        let (i, along_x) = self.r.pick(&can);
        self.raze(i, along_x);
    }

    /// Сносит дом i, соседи которого стоят вдоль X или вдоль Z.
    fn raze(&mut self, i: usize, along_x: bool) {
        let (r, floors) = (self.places[i].r, self.places[i].floors);
        let others: Vec<Rect> = self.places.iter().enumerate().filter(|(j, q)| *j != i && q.r.x0 <= r.x1 + 9 && q.r.x1 >= r.x0 - 9 && q.r.z0 <= r.z1 + 9 && q.r.z1 >= r.z0 - 9).map(|(_, q)| q.r).collect();
        let taken = |x: i32, z: i32| others.iter().any(|q| q.has(x, z));
        let top = G + floors * FLOOR + 14;
        // Обломки перекрытий кончаются двумя этажами ниже крыш: упав на них сверху, человек уже не выбрался бы.
        // Крыша соседа у самой стены бывает и террасой ниже остальной.
        let beside: Vec<(i32, i32)> = if along_x { (r.z0..=r.z1).flat_map(|z| [(r.x0 - 1, z), (r.x1 + 1, z)]).collect() } else { (r.x0..=r.x1).flat_map(|x| [(x, r.z0 - 1), (x, r.z1 + 1)]).collect() };
        let level = beside.iter().filter(|c| taken(c.0, c.1)).filter_map(|&(x, z)| (G..NY - 1).rev().find(|&y| self.w.get([x, y, z]) != B::Air)).map(|y| (y - G) / FLOOR).min().unwrap_or(floors).min(floors);
        let high = G + (level - 2) * FLOOR + 2;
        let wall = self.w.get([r.x0, G + 1, r.z0]);
        // До ближайшего соседа и до фасада.
        let side = |x: i32, z: i32| if along_x { (x - r.x0).min(r.x1 - x) } else { (z - r.z0).min(r.z1 - z) };
        let front = |x: i32, z: i32| if along_x { (z - r.z0).min(r.z1 - z) } else { (x - r.x0).min(r.x1 - x) };
        // Проломы, что вели к соседу, заложены: иначе человек шагнёт из них на обломок, с которого нет пути.
        for &(x, z) in beside.iter().filter(|c| taken(c.0, c.1)) {
            for y in G + 1..G + floors * FLOOR {
                if matches!(self.w.get([x, y, z]), B::Air | B::Glass) {
                    self.w.put(x, y, z, wall);
                }
            }
        }
        // Обломки держатся только на стене соседа: где он уже или сдвинут, там пусто.
        let held = |x: i32, z: i32, first: bool| match (along_x, first) {
            (true, true) => taken(r.x0 - 1, z),
            (true, false) => taken(r.x1 + 1, z),
            (false, true) => taken(x, r.z0 - 1),
            (false, false) => taken(x, r.z1 + 1),
        };
        let noise = self.r.0;
        let rough = |a: i32, b: i32, n: i32| (Rng::new(noise ^ ((a as u64) << 20) ^ ((b as u64) << 2)).next() >> 33) as i32 % n;

        // Дом: от перекрытий остаются зазубренные края у соседей, от фасада простенки.
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                let (t, e) = (side(x, z), front(x, z));
                let k = if along_x { z } else { x };
                let first = if along_x { x - r.x0 < r.x1 - x } else { z - r.z0 < r.z1 - z };
                // Подвал засыпан доверху.
                (G - 3..G).for_each(|y| self.w.put(x, y, z, B::Concrete));
                if !self.w.get([x, G, z]).solid() || self.w.get([x, G, z]).floor() {
                    self.w.put(x, G, z, B::Concrete);
                }
                for y in G + 1..=top.min(NY - 1) {
                    let b = self.w.get([x, y, z]);
                    let f = (y - G) / FLOOR;
                    let slab = (y - G) % FLOOR == 0;
                    let stays = held(x, z, first) && if t == 0 {
                        // Глухая стена, общая с соседом.
                        y <= high
                    } else if e == 0 {
                        y < G + ((high - G) * (4 - t)).max(0) / 4 + rough(t, 0, 3)
                    } else {
                        (G + 2 * FLOOR..=high).contains(&y) && t <= rough(f * 2 + i32::from(first), k / 3, 4) && (slab || b == B::Wallpaper && t == 1)
                    };
                    let keep = stays && b.solid() && !b.loot() && !matches!(b, B::Door | B::Locked | B::Boards | B::Glass | B::Stair | B::Ladder) && !(b == B::Wallpaper && t > 1);
                    if !keep {
                        self.w.put(x, y, z, B::Air);
                    }
                }
            }
        }
        // Что не держится ни за землю, ни за стену соседа, то упало.
        let solid = |w: &World, c: Cell| r.has(c[0], c[2]) && (G + 1..=high).contains(&c[1]) && w.get(c) != B::Air;
        let all: Vec<Cell> = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).flat_map(move |z| (G + 1..=high).map(move |y| [x, y, z]))).filter(|&c| solid(&self.w, c)).collect();
        let mut q: Vec<Cell> = all.iter().copied().filter(|c| c[1] == G + 1 || side(c[0], c[2]) == 0).collect();
        let mut firm: HashSet<Cell> = q.iter().copied().collect();
        while let Some(c) = q.pop() {
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                if solid(&self.w, n) && firm.insert(n) {
                    q.push(n);
                }
            }
        }
        for c in all.into_iter().filter(|c| !firm.contains(c)) {
            self.w.put(c[0], c[1], c[2], B::Air);
        }
        // Снаружи: балконы, крыльцо, лестница по стене.
        for x in r.x0 - 3..=r.x1 + 3 {
            for z in r.z0 - 3..=r.z1 + 3 {
                let lies = if along_x { (r.x0..=r.x1).contains(&x) } else { (r.z0..=r.z1).contains(&z) };
                if r.has(x, z) || !lies || taken(x, z) {
                    continue;
                }
                let tree = (1..8).any(|y| self.w.get([x, G + y, z]) == B::Log);
                for y in G + 1..=top.min(NY - 1) {
                    let b = self.w.get([x, y, z]);
                    let ours = y > G + 3 || self.roofed(x, z) || b == B::Ladder;
                    if ours && !tree && !matches!(b, B::Air | B::Leaves | B::Pine | B::Log | B::Post | B::Lamp) {
                        self.w.put(x, y, z, B::Air);
                    }
                }
            }
        }
        let gone = |w: &World, c: Cell| c[0] >= r.x0 - 3 && c[0] <= r.x1 + 3 && c[2] >= r.z0 - 3 && c[2] <= r.z1 + 3 && !taken(c[0], c[2]) && !w.get(c).loot();
        let w = &self.w;
        self.boxes.retain(|b| !gone(w, b.0));
        self.notes.retain(|c, _| !gone(w, *c));
        self.flats.retain(|c, _| !r.has(c[0], c[2]));
        self.shops.retain(|s| { let c = s.p.at(s.door, 0); !r.has(c.0, c.1) });

        // Гора: выше у соседей и посередине, языки на улицу и во двор. Нигде не круче ступени.
        let wave = [self.r.f() * 6.3, self.r.f() * 6.3];
        let mut h: HashMap<(i32, i32), i32> = HashMap::new();
        for x in r.x0 - 7..=r.x1 + 7 {
            for z in r.z0 - 7..=r.z1 + 7 {
                let bump = math::sin(x as f32 * 0.8 + wave[0]) + math::sin(z as f32 * 0.9 + wave[1]) + rough(x, z, 100) as f32 / 90.0;
                if r.has(x, z) {
                    if self.w.get([x, G + 1, z]) == B::Air {
                        let v = 2.4 + bump * 0.6 + if side(x, z) < 3 { 1.0 } else { 0.0 };
                        h.insert((x, z), (v as i32).clamp(1, 4));
                    }
                    continue;
                }
                let out = -front(x, z);
                let wide = -side(x, z);
                let v = 3.2 - out.max(wide * 2) as f32 * 0.55 + bump * 0.45;
                // Ящик и багажник не заваливаем: к ним потом не подойти.
                let goods = (-1..=1).any(|a| (-1..=1).any(|b| self.w.get([x + a, G + 1, z + b]).loot()));
                if v >= 1.0 && !goods && self.flat_ground(x, z, 6) && !self.by_door(x, G + 1, z, 2) && !self.pitted(x, z) {
                    h.insert((x, z), (v as i32).clamp(1, 3));
                }
            }
        }
        // На обломок стены в завале тоже встают: и с него нужен шаг не выше ступени.
        let settle = |w: &World, h: &mut HashMap<(i32, i32), i32>| {
            let mut keys: Vec<(i32, i32)> = h.keys().copied().collect();
            keys.sort_unstable();
            loop {
                let mut moved = false;
                for &(x, z) in &keys {
                    let low = SIDES.iter().filter_map(|(a, b)| {
                        let n = (x + a, z + b);
                        h.get(&n).copied().or_else(|| (0..4).find(|y| w.stand([n.0, G + 1 + y, n.1])))
                    });
                    let most = low.min().map_or(9, |l| l + 1);
                    if h[&(x, z)] > most {
                        h.insert((x, z), most);
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
        };
        settle(&self.w, &mut h);
        // Две площадки три на три: на них лежит то, что успели откопать.
        let ring: Vec<(i32, i32)> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))).collect();
        let mut pads: Vec<(i32, i32)> = vec![];
        for _ in 0..200 {
            if pads.len() == 2 {
                break;
            }
            let c = (self.r.range(r.x0 + 2, r.x1 - 1), self.r.range(r.z0 + 2, r.z1 - 1));
            let clear = ring.iter().all(|d| h.contains_key(&(c.0 + d.0, c.1 + d.1)) && (G + 1..G + 8).all(|y| self.w.get([c.0 + d.0, y, c.1 + d.1]) == B::Air));
            if clear && pads.iter().all(|p| (p.0 - c.0).abs().max((p.1 - c.1).abs()) > 4) {
                pads.push(c);
            }
        }
        for _ in 0..4 {
            for c in &pads {
                let low = ring.iter().map(|d| h[&(c.0 + d.0, c.1 + d.1)]).min().unwrap_or(1);
                ring.iter().for_each(|d| { h.insert((c.0 + d.0, c.1 + d.1), low); });
            }
            settle(&self.w, &mut h);
        }
        let mut heap: Vec<((i32, i32), i32)> = h.iter().map(|(k, v)| (*k, *v)).collect();
        heap.sort_unstable();
        for ((x, z), n) in heap {
            for y in 1..=n {
                let b = self.r.pick(&[B::Concrete, B::Concrete, B::Concrete, B::Gravel, B::Gravel, wall, wall, B::Burnt, B::WoodD]);
                self.w.put(x, G + y, z, b);
            }
        }
        let mut first = None;
        for (k, c) in pads.into_iter().enumerate() {
            let at = [c.0, G + 1 + h[&c], c.1];
            self.w.put(at[0], at[1], at[2], B::Crate);
            self.boxes.push((at, Kind::Flat, if k == 0 { Theme::Stash } else { Theme::Plain }));
            first = first.or(Some(at));
        }
        let p = &mut self.places[i];
        let street = p.name.split_once(", ").map_or(p.name.as_str(), |n| n.1);
        (p.name, p.kind, p.floors) = (format!("развалины, {street}"), Kind::Yard, 1);
        self.events.push((Event::Ruin, first.unwrap_or([(r.x0 + r.x1) / 2, G + 5, (r.z0 + r.z1) / 2])));
    }

    // ---------- Записки ----------

    /// Дом рядом с точкой: номер места, ближний первым. ok отбирает.
    pub(crate) fn nearby(&self, at: Cell, far: i32, ok: &dyn Fn(&Place) -> bool) -> Vec<usize> {
        let gap = |r: &Rect| (r.x0 - at[0]).max(at[0] - r.x1).max(0).max((r.z0 - at[2]).max(at[2] - r.z1));
        let mut out: Vec<(i32, usize)> = self.places.iter().enumerate().filter(|(_, p)| ok(p)).map(|(i, p)| (gap(&p.r), i)).filter(|n| n.0 <= far).collect();
        out.sort_unstable();
        out.into_iter().map(|n| n.1).collect()
    }
    /// Адрес здания без слова, что это: «Садовая 17».
    pub(crate) fn address(&self, i: usize) -> String {
        let name = &self.places[i].name;
        name.split_once(", ").map_or(name.as_str(), |n| n.1).into()
    }
    /// Дом, по которому люди находят место на улице.
    pub(crate) fn beacon(&self, at: Cell) -> Option<usize> {
        let list = self.nearby(at, 60, &|p| matches!(p.kind, Kind::Flat | Kind::Village | Kind::Market | Kind::School | Kind::Factory | Kind::Garage));
        list.first().copied()
    }

    /// Одну записку оставили на самом месте, вторую в доме по соседству: она туда ведёт.
    fn event_notes(&mut self) -> Told {
        let mut told = Told::new();
        for (what, at) in self.events.clone() {
            let (here, near) = match what {
                Event::Post => (Tale::Post, Tale::ByPost),
                Event::Cordon => (Tale::Cordon, Tale::ByCordon),
                Event::Barricade => (Tale::Barricade, Tale::ByBarricade),
                Event::Camp => (Tale::Camp, Tale::ByCamp),
                Event::Ruin => (Tale::Ruin, Tale::ByRuin),
            };
            let Some(mark) = self.beacon(at) else { continue };
            let words = vec![("адрес", self.address(mark))];
            if self.boxes.iter().any(|b| b.0 == at) && !self.notes.contains_key(&at) {
                self.notes.insert(at, (String::new(), Some(at)));
                told.push((at, here, words.clone()));
            }
            // Не в самом ближнем доме: письмо о месте, которое видно из окна, никуда не ведёт.
            let homes = self.nearby(at, 90, &|p| matches!(p.kind, Kind::Flat | Kind::Village));
            for i in homes.into_iter().filter(|&i| i != mark).skip(2).take(6) {
                if let Some(page) = self.note(i, None, String::new(), Some(at)) {
                    told.push((page, near, words));
                    break;
                }
            }
        }
        told
    }
}
