//! Замки, ключи и состояние квартир. Дома уже стоят и обставлены, здесь решается, чем закрыта каждая дверь:
//! железо, шкаф изнутри, вода по щиколотку, — и где лежит ключ. Доли — в data/locks.ron.
//!
//! Ключ лежит там, где его оставили бы на самом деле: под ковриком, в почтовом ящике, у соседей, у тела хозяина,
//! в багажнике у дома. Что это за ключ, видно по бирке, а на некоторых дверях висит записка.
//! Заваренные гаражи и заложенные кладовые открывает только взрывчатка; в них нет ничего, без чего нельзя обойтись.
use crate::city::*;
use serde::Deserialize;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Deserialize)]
struct Odds {
    steel: (f32, f32, f32),
    steel_locked: f32,
    barred: f32,
    flooded: f32,
    key: f32,
    spots: Spots,
    sign: f32,
    mat: f32,
    bundle: f32,
    booth: f32,
    welded: usize,
    bricked: usize,
}
#[derive(Deserialize)]
struct Spots {
    mat: f32,
    mail: f32,
    neighbour: f32,
    body: f32,
    trunk: f32,
}

/// Где лежит ключ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    Mat,
    Mail,
    Neighbour,
    Body,
    Trunk,
}

/// Записки на дверях: где ключ и что в них сказано. {кв} — номер соседней квартиры.
const SIGNS: [(Spot, &str); 16] = [
    (Spot::Neighbour, "Серёжа, ключ у тёти Вали в {кв}-й. Мы с Катей у бабушки, телефон там не ловит. Мама"),
    (Spot::Neighbour, "Дядь Миш, ваш ключ я отдал в {кв}-ю. Кота накормил. Лёша"),
    (Spot::Neighbour, "Слава! Ждали тебя до шести, больше нельзя. Ключ у Фоминых, квартира {кв}. Догоняй по Объездной"),
    (Spot::Neighbour, "Врачу. Я плохо слышу, не стучите. Ключ в {кв}-й, входите сами. Орлова"),
    (Spot::Neighbour, "Наташа, замок заедает, дверь тяни на себя. Ключ у Рашида, квартира {кв}"),
    (Spot::Neighbour, "Паша, я оставил ключ в {кв}-й, у них не заперто. Самих увезли во вторник"),
    (Spot::Mail, "Оля, ключ бросил в почтовый ящик внизу. Дверцу я отогнул. Папа"),
    (Spot::Mail, "Ира, мой ключ в почтовом ящике. Вернёшься раньше меня, полей фикус. Юля"),
    (Spot::Mail, "Хозяину. Съезжаем, ключ в почтовом ящике, как договаривались. За ноябрь мы в расчёте"),
    (Spot::Mail, "Витя, домофон умер, ключ внизу в почтовом ящике. Я у мамы"),
    (Spot::Mat, "Костик, ключ где всегда. И вытирай ноги"),
    (Spot::Mat, "Соцработнику. Ключ под ковриком, я сплю до обеда, звонок сломан. Зинаида Павловна"),
    (Spot::Trunk, "Андрей, ключ от квартиры в багажнике, машина у дома. Аккумулятор сел, ушли пешком. Лена"),
    (Spot::Trunk, "Дима, жду в машине до темноты. Если уйду без тебя, ключ будет в багажнике"),
    (Spot::Body, "Вышел к соседям за водой, вернусь через пять минут. Ключ при мне. Гена"),
    (Spot::Body, "Мам, я курю на лестнице. Дверь захлопнулась, ключ у меня. Стёпа"),
];

/// Квартира: дверь, клетка внутри за порогом, клетка снаружи перед ним и все клетки, где можно стоять.
struct Home {
    door: Cell,
    within: Cell,
    hall: Cell,
    cells: Vec<Cell>,
}

impl City {
    pub(crate) fn locks(&mut self) {
        let odds: Odds = ron::from_str(include_str!("../data/locks.ron")).expect("данные о замках");
        self.brick_up(odds.bricked);
        self.weld(odds.welded);
        let mut signs = SIGNS.to_vec();
        for i in 0..self.places.len() {
            if self.places[i].kind == Kind::Flat {
                self.lock_house(i, &odds, &mut signs);
            }
        }
        self.keys.values_mut().for_each(|v| v.sort_unstable());
    }

    /// Квартира за дверью: та сторона, откуда не выйти на лестницу и к чужим дверям.
    fn home_of(&self, door: Cell) -> Option<Home> {
        let mut best: Option<Home> = None;
        for (dx, dz) in SIDES {
            let within = [door[0] + dx, door[1], door[2] + dz];
            let hall = [door[0] - dx, door[1], door[2] - dz];
            if !self.w.stand(within) || !self.w.stand(hall) {
                continue;
            }
            let (mut seen, mut cells, mut k, mut out) = (Set::from_iter([within, door]), vec![within], 0, false);
            while k < cells.len() && !out {
                let c = cells[k];
                k += 1;
                for (x, z) in SIDES {
                    let n = [c[0] + x, c[1], c[2] + z];
                    if self.w.get(n) == B::Stair || n != door && self.flats.contains_key(&n) || self.w.stand(n) && !self.roofed(n[0], n[2]) {
                        out = true;
                    } else if self.w.stand(n) && cells.len() < 420 && seen.insert(n) {
                        cells.push(n);
                    }
                }
            }
            if !out && best.as_ref().is_none_or(|b| cells.len() < b.cells.len()) {
                best = Some(Home { door, within, hall, cells });
            }
        }
        best
    }

    fn lock_house(&mut self, i: usize, odds: &Odds, signs: &mut Vec<(Spot, &str)>) {
        let (r, floors) = (self.places[i].r, self.places[i].floors);
        // Будка на крыше.
        let top = G + 1 + floors * FLOOR;
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                if self.w.get([x, top, z]) == B::Door && self.w.get([x, top + 1, z]) == B::Door && self.r.chance(odds.booth) {
                    self.leaf_of([x, top, z], B::Locked);
                }
            }
        }
        let mut doors: Vec<Cell> = self.flats.keys().copied().filter(|c| r.has(c[0], c[2]) && self.place_at(*c) == Some(i)).collect();
        doors.sort_unstable();
        let mut homes: Vec<Home> = doors.into_iter().filter_map(|d| self.home_of(d)).collect();
        homes.retain(|h| !h.cells.contains(&self.start) && !h.cells.iter().any(|c| self.nests.contains(c)));
        for h in &homes {
            self.shut_home(h, odds);
        }
        let near: Vec<Cell> = self.boxes.iter().filter(|b| r.x0 - 24 <= b.0[0] && b.0[0] <= r.x1 + 24 && r.z0 - 24 <= b.0[2] && b.0[2] <= r.z1 + 24 && !self.guarded.contains(&b.0)).map(|b| b.0).collect();
        let trunks: Vec<Cell> = near.iter().copied().filter(|c| self.w.get(*c) == B::Trunk).collect();
        // Ящики незапертых квартир: туда соседям занесли ключ.
        let open: Vec<(Cell, u32, Vec<Cell>)> = homes
            .iter()
            .filter(|h| self.w.get(h.door) == B::Door && self.w.get(h.within) != B::Prop)
            .map(|h| (h.door, self.flats[&h.door], self.boxes_in(&h.cells, &near)))
            .filter(|h| !h.2.is_empty())
            .collect();
        let lobby: Vec<Cell> = {
            let mut v: Vec<Cell> = self.lobby(r).into_iter().filter(|c| c[1] == G + 1).collect();
            v.sort_unstable();
            v
        };
        let mut mail: Option<Option<Cell>> = None;
        for h in homes.iter().filter(|h| self.w.get(h.door).locked()).map(|h| (h.door, h.hall)).collect::<Vec<_>>() {
            if !self.r.chance(odds.key) {
                continue;
            }
            let s = &odds.spots;
            let mut order = [(Spot::Mat, s.mat), (Spot::Mail, s.mail), (Spot::Neighbour, s.neighbour), (Spot::Body, s.body), (Spot::Trunk, s.trunk)].map(|(k, w)| (self.r.f() / w.max(1e-3), k));
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, spot) in order {
                let mut flat = 0;
                let at = match spot {
                    Spot::Mat => self.lay_mat(h.1).then_some(h.1),
                    Spot::Mail => {
                        if mail.is_none() {
                            mail = Some(self.stand_by_wall(&lobby, B::Mail, Kind::Flat));
                        }
                        mail.flatten()
                    }
                    Spot::Neighbour => {
                        let can: Vec<&(Cell, u32, Vec<Cell>)> = open.iter().filter(|o| (o.0[1] - h.0[1]).abs() <= FLOOR).collect();
                        (!can.is_empty()).then(|| {
                            let o = can[self.r.range(0, can.len() as i32) as usize];
                            flat = o.1;
                            self.r.pick(&o.2)
                        })
                    }
                    Spot::Body => {
                        let hall = self.landing(h.1);
                        self.stand_by_wall(&hall, B::Remains, Kind::Flat)
                    }
                    Spot::Trunk => (!trunks.is_empty()).then(|| self.r.pick(&trunks)),
                };
                let Some(at) = at else { continue };
                self.keys.entry(at).or_default().push(h.0);
                if self.r.chance(odds.sign)
                    && let Some(k) = signs.iter().position(|s| s.0 == spot)
                {
                    // Из подходящих по месту любая, а не первая.
                    let all: Vec<usize> = (k..signs.len()).filter(|&k| signs[k].0 == spot).collect();
                    let k = self.r.pick(&all);
                    self.signs.insert(h.0, signs.remove(k).1.replace("{кв}", &flat.to_string()));
                }
                break;
            }
        }
        // Управдом не ушёл: на поясе связка от всего дома.
        let wooden: Vec<Cell> = homes.iter().map(|h| h.door).filter(|d| self.w.get(*d) == B::Locked).collect();
        if wooden.len() >= 6
            && self.r.chance(odds.bundle)
            && let Some(at) = self.stand_by_wall(&lobby, B::Remains, Kind::Flat)
        {
            self.keys.insert(at, wooden);
        }
        for h in &homes {
            if self.r.chance(odds.mat) {
                self.lay_mat(h.hall);
            }
        }
    }

    /// Состояние одной квартиры.
    fn shut_home(&mut self, h: &Home, odds: &Odds) {
        if !matches!(self.w.get(h.door), B::Door | B::Locked) {
            return;
        }
        let steel = [odds.steel.0, odds.steel.1, odds.steel.2][self.wealth(h.door[0], h.door[2]).min(2) as usize];
        let (x, lock) = (self.r.f(), self.r.chance(odds.steel_locked));
        let boxes = self.boxes_in(&h.cells, &self.boxes.iter().map(|b| b.0).filter(|b| b[1] == h.door[1]).collect::<Vec<_>>());
        let stock = |c: &mut City| {
            // Кто так запирался, тот запасался. Записки и чужие тайники остаются как были.
            let can: Vec<Cell> = boxes.iter().copied().filter(|b| c.w.get(*b) != B::Remains).collect();
            if !can.is_empty() {
                let at = c.r.pick(&can);
                c.boxes.iter_mut().filter(|b| b.0 == at && b.2 != Theme::Stash).for_each(|b| b.2 = Theme::Hoarder);
            }
        };
        if x < steel {
            self.leaf_of(h.door, if lock { B::SteelLocked } else { B::Steel });
            if lock {
                self.guarded.extend(boxes.iter().copied());
                stock(self);
            }
        } else if x < steel + odds.barred {
            let free = (0..2).all(|k| self.w.get([h.within[0], h.within[1] + k, h.within[2]]) == B::Air);
            // У порога стоит чужой ящик: за шкафом до него не дотянуться.
            let crowded = SIDES.iter().any(|(x, z)| self.w.get([h.within[0] + x, h.within[1], h.within[2] + z]).loot());
            if !free || crowded {
                return;
            }
            self.leaf_of(h.door, B::Door);
            self.leaf_of(h.within, B::Prop);
            stock(self);
            // Хозяин остался внутри.
            let far: Vec<Cell> = h.cells.iter().copied().filter(|c| (c[0] - h.within[0]).abs() + (c[2] - h.within[2]).abs() > 3 && self.w.get([c[0], c[1] - 1, c[2]]).floor()).collect();
            self.stand_by_wall(&far, B::Remains, Kind::Flat);
        } else if x < steel + odds.barred + odds.flooded {
            for c in &h.cells {
                if self.w.get(*c) == B::Air && self.w.get([c[0], c[1] - 1, c[2]]).floor() {
                    self.w.put(c[0], c[1], c[2], B::Puddle);
                }
            }
            // Что стояло внизу, пропало.
            let all: Set<Cell> = boxes.into_iter().collect();
            self.boxes.iter_mut().filter(|b| all.contains(&b.0) && !matches!(b.2, Theme::Stash | Theme::Hunter)).for_each(|b| b.2 = Theme::Robbed);
        }
    }

    /// Блок в две клетки высотой.
    fn leaf_of(&mut self, c: Cell, b: B) {
        (0..2).for_each(|h| self.w.put(c[0], c[1] + h, c[2], b));
    }
    /// Ящики, к которым подходят из этих клеток.
    fn boxes_in(&self, cells: &[Cell], all: &[Cell]) -> Vec<Cell> {
        let set: Set<Cell> = cells.iter().copied().collect();
        all.iter().copied().filter(|b| SIDES.iter().any(|(x, z)| set.contains(&[b[0] + x, b[1], b[2] + z]))).collect()
    }
    fn lay_mat(&mut self, c: Cell) -> bool {
        let under = self.w.get([c[0], c[1] - 1, c[2]]);
        let ok = self.w.get(c) == B::Air && under.solid() && under != B::Stair && self.roofed(c[0], c[2]) && c != self.start && !self.keys.contains_key(&c);
        if ok {
            self.w.put(c[0], c[1], c[2], B::Mat);
        }
        ok
    }
    /// Клетки коридора или площадки рядом с дверью.
    fn landing(&self, from: Cell) -> Vec<Cell> {
        let (mut seen, mut v, mut k) = (Set::from_iter([from]), vec![from], 0);
        while k < v.len() && v.len() < 60 {
            let c = v[k];
            k += 1;
            for (x, z) in SIDES {
                let n = [c[0] + x, c[1], c[2] + z];
                if self.w.stand(n) && !self.w.get(n).door() && !matches!(self.w.get(n), B::Ladder) && self.roofed(n[0], n[2]) && seen.insert(n) {
                    v.push(n);
                }
            }
        }
        v
    }
    /// Ставит вещь с ящиком у стены так, чтобы проход остался: почтовые ящики или тело.
    fn stand_by_wall(&mut self, cells: &[Cell], b: B, kind: Kind) -> Option<Cell> {
        let wall = |c: &City, n: Cell| (0..2).all(|h| { let b = c.w.get([n[0], n[1] + h, n[2]]); b.solid() && !b.loot() && !b.pass() && b != B::Glass });
        let can: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|&c| {
                self.w.get(c) == B::Air
                    && self.w.get([c[0], c[1] - 1, c[2]]) != B::Stair
                    && c != self.start
                    && self.spare(c)
                    && SIDES.iter().any(|(x, z)| wall(self, [c[0] + x, c[1], c[2] + z]))
                    && !SIDES.iter().any(|(x, z)| { let b = self.w.get([c[0] + x, c[1], c[2] + z]); b.door() || matches!(b, B::Prop | B::Stair) || b.loot() })
            })
            .collect();
        if can.is_empty() {
            return None;
        }
        let c = self.r.pick(&can);
        if b == B::Mail { self.leaf_of(c, b) } else { self.w.put(c[0], c[1], c[2], b) }
        self.boxes.push((c, kind, Theme::Plain));
        Some(c)
    }

    /// Комната с единственной дверью и без окон: её клетки, если таких не больше most. None — отсюда есть и другой выход.
    fn closet(&self, door: Cell, from: Cell, most: usize) -> Option<Vec<Cell>> {
        let (mut seen, mut v, mut k) = (Set::from_iter([from, door]), vec![from], 0);
        while k < v.len() {
            let c = v[k];
            k += 1;
            for (x, z) in SIDES {
                let n = [c[0] + x, c[1], c[2] + z];
                if seen.contains(&n) {
                    continue;
                }
                // Окно, вторая дверь, лестница или пролом над головой: заваривать нет смысла.
                let leak = (0..3).any(|h| { let b = self.w.get([n[0], n[1] + h, n[2]]); b == B::Glass || b.door() || matches!(b, B::Ladder | B::Stair) });
                if leak || v.len() > most {
                    return None;
                }
                if self.w.stand(n) {
                    seen.insert(n);
                    v.push(n);
                }
            }
        }
        let covered = v.iter().all(|c| (2..5).any(|h| self.w.get([c[0], c[1] + h, c[2]]).solid()));
        (covered && !v.contains(&self.start)).then_some(v)
    }
    /// В ящиках этой комнаты нет записок, и ни одна записка о них не говорит.
    fn unspoken(&self, boxes: &[Cell]) -> bool {
        !self.notes.iter().any(|(at, n)| boxes.contains(at) || n.1.is_some_and(|a| boxes.contains(&a)))
    }

    /// Кладовые в подвалах, дверь которых заложили кирпичом.
    fn brick_up(&mut self, count: usize) {
        let y = G - 3;
        let mut can: Vec<(usize, Cell, Vec<Cell>, Vec<Cell>)> = vec![];
        let low: Vec<Cell> = self.boxes.iter().map(|b| b.0).filter(|b| b[1] == y).collect();
        for (i, p) in self.places.iter().enumerate().filter(|p| p.1.kind == Kind::Flat) {
            for x in p.r.x0 + 1..p.r.x1 {
                for z in p.r.z0 + 1..p.r.z1 {
                    let d = [x, y, z];
                    if !matches!(self.w.get(d), B::Door | B::Locked) || self.w.get([x, y - 1, z]).pass() {
                        continue;
                    }
                    for (a, b) in SIDES {
                        // Дверца в дощатой перегородке.
                        if ![1, -1].iter().all(|k| self.w.get([x + b * k, y, z + a * k]) == B::WoodD) {
                            continue;
                        }
                        if let Some(room) = self.closet(d, [x + a, y, z + b], 8).filter(|v| v.len() >= 3) {
                            let boxes = self.boxes_in(&room, &low);
                            if !boxes.is_empty() && self.unspoken(&boxes) {
                                can.push((i, d, room, boxes));
                                break;
                            }
                        }
                    }
                }
            }
        }
        let mut used = vec![];
        while used.len() < count && !can.is_empty() {
            let k = self.r.range(0, can.len() as i32) as usize;
            let (i, d, room, boxes) = can.swap_remove(k);
            if used.contains(&i) {
                continue;
            }
            used.push(i);
            let inside: Set<Cell> = room.iter().copied().collect();
            for c in &room {
                for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
                    for h in 0..3 {
                        let n = [c[0] + x, y + h, c[2] + z];
                        if self.w.get(n) == B::WoodD && !inside.contains(&[n[0], y, n[2]]) {
                            self.w.put(n[0], n[1], n[2], B::Concrete);
                        }
                    }
                }
            }
            self.leaf_of(d, B::Bricked);
            self.hoard(d, &room, &boxes);
        }
    }

    /// Гаражи и сараи с одной дверью: створку заварили листом железа.
    fn weld(&mut self, count: usize) {
        let mut can = vec![];
        let ground: Vec<Cell> = self.boxes.iter().filter(|b| b.1 == Kind::Garage && b.0[1] == G + 1).map(|b| b.0).collect();
        for &b in ground.iter().filter(|b| self.w.get(**b) == B::Locker) {
            // Дверь гаража где-то на стене комнаты с этим шкафом.
            let doors = (-9..=9).flat_map(|x| (-9..=9).map(move |z| [b[0] + x, b[1], b[2] + z])).filter(|c| self.w.get(*c) == B::Door);
            for d in doors {
                let room = SIDES.iter().find_map(|(x, z)| {
                    let (n, o) = ([d[0] + x, d[1], d[2] + z], [d[0] - x, d[1], d[2] - z]);
                    // Наружу дверь выходит под открытое небо.
                    let street = self.w.stand(o) && (2..FLOOR + 2).all(|h| !self.w.get([o[0], o[1] + h, o[2]]).solid());
                    (street && self.w.stand(n)).then(|| self.closet(d, n, 45)).flatten()
                });
                let Some(room) = room else { continue };
                let boxes = self.boxes_in(&room, &ground);
                if boxes.contains(&b) && self.unspoken(&boxes) {
                    can.push((d, room, boxes));
                    break;
                }
            }
        }
        for _ in 0..count {
            if can.is_empty() {
                break;
            }
            let k = self.r.range(0, can.len() as i32) as usize;
            let (d, room, boxes) = can.swap_remove(k);
            if self.w.get(d) != B::Door {
                continue;
            }
            self.leaf_of(d, B::Welded);
            self.hoard(d, &room, &boxes);
        }
    }

    /// Запечатанная комната: в одном её ящике тайник, рядом ещё один, если есть место.
    fn hoard(&mut self, door: Cell, room: &[Cell], boxes: &[Cell]) {
        self.boxes.iter_mut().filter(|b| b.0 == boxes[0]).for_each(|b| b.2 = Theme::Stash);
        let by_door = |c: &Cell| (c[0] - door[0]).abs() + (c[2] - door[2]).abs() < 2;
        let free: Vec<Cell> = room.iter().copied().filter(|c| self.w.get(*c) == B::Air && !by_door(c)).collect();
        // К старому ящику остаётся подход.
        let ok = |c: &Cell| {
            let rest: Vec<Cell> = room.iter().copied().filter(|r| r != c && self.w.get(*r) == B::Air).collect();
            self.reaches(door, &rest) && boxes.iter().chain([c]).all(|b| SIDES.iter().any(|(x, z)| rest.contains(&[b[0] + x, b[1], b[2] + z])))
        };
        let spots: Vec<Cell> = free.into_iter().filter(ok).collect();
        let mut all = boxes.to_vec();
        if !spots.is_empty() {
            let c = self.r.pick(&spots);
            self.w.put(c[0], c[1], c[2], B::Crate);
            self.boxes.push((c, Kind::Yard, Theme::Stash));
            all.push(c);
        }
        self.guarded.extend(all);
        self.sealed.push(door);
    }
    /// Все эти клетки связаны между собой, и к двери из них есть шаг.
    fn reaches(&self, door: Cell, cells: &[Cell]) -> bool {
        let set: Set<Cell> = cells.iter().copied().collect();
        let Some(&from) = cells.iter().find(|c| (c[0] - door[0]).abs() + (c[2] - door[2]).abs() == 1) else { return false };
        let (mut seen, mut q) = (Set::from_iter([from]), vec![from]);
        while let Some(c) = q.pop() {
            for (x, z) in SIDES {
                let n = [c[0] + x, c[1], c[2] + z];
                if set.contains(&n) && seen.insert(n) {
                    q.push(n);
                }
            }
        }
        seen.len() == set.len()
    }
}
