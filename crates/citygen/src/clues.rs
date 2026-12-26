//! Истории, которые ведут из дома в дом: переезд по новому адресу, машина у подъезда, гнездо напротив, пролом к соседям.
//!
//! Дома уже получили свои истории в `stories`. Здесь к ним добавляют ещё, не больше одной на дом, и каждого вида за город
//! несколько: меньше, чем для него написано текстов, поэтому в другом городе записки другие. Случай свой.
use crate::autos::{Auto, Model, State};
use crate::city::*;
use crate::events::Event;
use crate::roads::Bridge;
use crate::tales::{self, Tale, Told, Trace, Words};
use lang::{base, code, list};
use std::collections::HashSet;
use world::*;

/// Квартира, где ещё ничего не случилось: свободные клетки, номер и этаж.
struct Home {
    cells: Vec<Cell>,
    words: Words,
}

const STASH: (B, Theme) = (B::Crate, Theme::Stash);
const FOOD: (B, Theme) = (B::Crate, Theme::Hoarder);
const CANDLE: (B, Theme) = (B::Candle, Theme::Plain);
const BED: (B, Theme) = (B::Bed, Theme::Plain);
const CHAIR: (B, Theme) = (B::Chair, Theme::Plain);
const TABLE: (B, Theme) = (B::Table, Theme::Plain);

impl City {
    pub(crate) fn clues(&mut self, traces: &[Trace]) -> Told {
        let own = Rng::new(self.r.0 ^ 0xC1E5);
        let main = std::mem::replace(&mut self.r, own);
        let mut told = Told::new();
        let mut used = HashSet::new();
        for (tale, n) in [(Tale::Breach, 5), (Tale::Passage, 5), (Tale::Plank, 4)] {
            self.trail(traces, tale, n, &mut used, &mut told);
        }
        type Make = fn(&mut City, usize, &mut Told) -> bool;
        let flat = |p: &Place| p.kind == Kind::Flat;
        let tall = |p: &Place| p.kind == Kind::Flat && p.floors >= 5;
        let home = |p: &Place| matches!(p.kind, Kind::Flat | Kind::Village) && !p.name.starts_with(base!("place.hut"));
        let house = |p: &Place| p.kind == Kind::Village && !p.name.starts_with(base!("place.hut"));
        let hut = |p: &Place| p.name.starts_with(base!("place.hut"));
        let shop = |p: &Place| p.kind == Kind::Market;
        let class = |p: &Place| [base!("place.school"), base!("place.college"), base!("place.nursery")].iter().any(|s| p.name.starts_with(s));
        type Fits<'a> = &'a dyn Fn(&Place) -> bool;
        let list: [(Make, i32, Fits); 16] = [
            (City::watch, 5, &tall),
            (City::radio, 4, &tall),
            (City::signal, 3, &tall),
            (City::crossing, 4, &flat),
            (City::moved, 6, &flat),
            (City::dacha, 4, &flat),
            (City::nurse, 5, &flat),
            (City::thief, 5, &flat),
            (City::sealed, 5, &flat),
            (City::feast, 5, &flat),
            (City::trunk, 6, &home),
            (City::grave, 5, &home),
            (City::still, 4, &house),
            (City::depot, 3, &shop),
            (City::lesson, 3, &class),
            (City::deserter, 3, &hut),
        ];
        for (make, n, fits) in list {
            let mut can: Vec<usize> = (0..self.places.len()).filter(|&i| fits(&self.places[i])).collect();
            let mut left = n;
            // Место подходит не всякое: пробуем дом за домом.
            for _ in 0..60 {
                if left == 0 || can.is_empty() {
                    break;
                }
                let k = self.r.range(0, can.len() as i32) as usize;
                let i = can.swap_remove(k);
                if !used.contains(&i) && make(self, i, &mut told) {
                    used.insert(i);
                    left -= 1;
                }
            }
        }
        self.r = main;
        told
    }

    /// Раздаёт листкам тексты: без повторов на весь город. Кому не хватило, у того записки нет.
    pub(crate) fn letters(&mut self, mut told: Told) {
        // Дом могло снести вместе с письмом.
        told.retain(|t| self.notes.contains_key(&t.0));
        for ((at, ..), text) in told.iter().zip(tales::deal(self.r.0, &told)) {
            if let (Some(text), Some(page)) = (text, self.notes.get_mut(at)) {
                page.0 = text;
            }
        }
        self.notes.retain(|_, page| !page.0.is_empty());
    }

    /// Пустой листок в доме i. not — тайник, о котором речь: в нём самом записка ни к чему.
    fn page(&mut self, i: usize, not: Option<Cell>, about: Cell, tale: Tale, words: Words, told: &mut Told) -> bool {
        let page = self.note(i, not, String::new(), Some(about));
        told.extend(page.map(|c| (c, tale, words)));
        page.is_some()
    }

    /// Следы, которые уже есть в городе: проломы в стенах и доски между крышами.
    fn trail(&mut self, traces: &[Trace], tale: Tale, n: usize, used: &mut HashSet<usize>, told: &mut Told) {
        let mut can: Vec<&Trace> = traces.iter().filter(|t| t.0 == tale).collect();
        let mut left = n;
        while left > 0 && !can.is_empty() {
            let k = self.r.range(0, can.len() as i32) as usize;
            let &(_, i, j, at) = can.swap_remove(k);
            // Дом или его соседа могло снести, пролом могло заставить, а на иную крышу не попасть.
            let whole = [i, j].iter().all(|&k| self.places[k].kind == Kind::Flat) && self.w.stand(at) && (tale != Tale::Plank || self.roof_way(at));
            if !whole || used.contains(&i) {
                continue;
            }
            let words = vec![("floor", ((at[1] - G - 1) / FLOOR + 1).to_string()), ("address", self.address(j))];
            if self.page(i, None, at, tale, words, told) {
                used.insert(i);
                left -= 1;
            }
        }
    }

    /// На крышу у этой доски есть выход: будка с дверью, люк или лестница по стене.
    fn roof_way(&self, at: Cell) -> bool {
        let (mut seen, mut q) = (HashSet::from([at]), vec![at]);
        while let Some(c) = q.pop() {
            if self.by_door(c[0], c[1], c[2], 1) {
                return true;
            }
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(n) = [0, 1, -1].iter().map(|y| [c[0] + a, c[1] + y, c[2] + b]).find(|n| self.w.stand(*n))
                    && seen.len() < 1500
                    && seen.insert(n)
                {
                    q.push(n);
                }
            }
        }
        false
    }

    /// Квартира без чужих тайников и гнёзд, не ниже этажа low.
    fn quiet_home(&mut self, i: usize, low: i32) -> Option<Home> {
        for _ in 0..4 {
            let (door, cells, n) = self.flat_of(i, low)?;
            let set: HashSet<Cell> = cells.iter().copied().collect();
            let near = |c: Cell| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| set.contains(&[c[0] + a, c[1], c[2] + b]));
            let taken = self.boxes.iter().any(|b| matches!(b.2, Theme::Stash) && near(b.0)) || self.nests.iter().any(|c| set.contains(c));
            if !taken && cells.len() >= 12 {
                return Some(Home { cells, words: vec![("flat", n.to_string()), ("floor", ((door[1] - G - 1) / FLOOR + 1).to_string())] });
            }
        }
        None
    }
    /// Ставит в квартиру вещи; первая из них — ящик, о котором пишут.
    fn furnish(&mut self, i: usize, low: i32, what: &[(B, Theme)]) -> Option<(Cell, Words)> {
        let home = self.quiet_home(i, low)?;
        let at = self.scatter(&home.cells, &what[..1], self.places[i].kind).first().copied()?;
        self.scatter(&home.cells, &what[1..], self.places[i].kind);
        Some((at, home.words))
    }
    /// То же на первом этаже дома без квартир.
    fn stock(&mut self, i: usize, what: &[(B, Theme)]) -> Option<Cell> {
        let cells = self.floor_cells(i, 0);
        let at = self.scatter(&cells, &what[..1], self.places[i].kind).first().copied()?;
        self.scatter(&cells, &what[1..], self.places[i].kind);
        Some(at)
    }
    /// Случайное здание не ближе near и не дальше far клеток от i.
    fn other(&mut self, i: usize, (near, far): (i32, i32), ok: &dyn Fn(&Place) -> bool) -> Option<usize> {
        let r = self.places[i].r;
        let gap = |q: &Rect| (q.x0 - r.x1).max(r.x0 - q.x1).max(q.z0 - r.z1).max(r.z0 - q.z1);
        let can: Vec<usize> = (0..self.places.len()).filter(|&j| j != i && ok(&self.places[j]) && (near..=far).contains(&gap(&self.places[j].r))).collect();
        (!can.is_empty()).then(|| self.r.pick(&can))
    }

    // ---------- Квартиры ----------

    fn nurse(&mut self, i: usize, told: &mut Told) -> bool {
        let Some((at, words)) = self.furnish(i, 0, &[(B::MedBox, Theme::Doctor), BED, BED, (B::Crate, Theme::Doctor), CANDLE]) else { return false };
        self.page(i, Some(at), at, Tale::Nurse, words, told)
    }
    fn thief(&mut self, i: usize, told: &mut Told) -> bool {
        let Some((at, words)) = self.furnish(i, 1, &[FOOD, (B::Crate, Theme::Plain), (B::Shelf, Theme::Plain), (B::Crate, Theme::Plain), FOOD]) else { return false };
        self.page(i, Some(at), at, Tale::Thief, words, told)
    }
    fn feast(&mut self, i: usize, told: &mut Told) -> bool {
        let Some((at, words)) = self.furnish(i, 0, &[FOOD, TABLE, TABLE, CHAIR, CHAIR, CHAIR, CANDLE, CANDLE]) else { return false };
        self.page(i, Some(at), at, Tale::Feast, words, told)
    }
    /// Комната, куда ведёт одна дверь: её забили, внутри слизь и ящик.
    fn sealed(&mut self, i: usize, told: &mut Told) -> bool {
        let Some(home) = self.quiet_home(i, 0) else { return false };
        let set: HashSet<Cell> = home.cells.iter().copied().collect();
        let mut best: Option<(Cell, Vec<Cell>)> = None;
        for &c in &home.cells {
            for (a, b) in [(1, 0), (0, 1)] {
                let (d, n) = ([c[0] + a, c[1], c[2] + b], [c[0] + 2 * a, c[1], c[2] + 2 * b]);
                if self.w.get(d) != B::Door || self.flats.contains_key(&d) || !set.contains(&n) {
                    continue;
                }
                for from in [c, n] {
                    // Комната по эту сторону двери, если в неё нет другого входа.
                    let (mut seen, mut q) = (HashSet::from([from, d]), vec![from]);
                    let mut out = false;
                    while let Some(m) = q.pop() {
                        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let k = [m[0] + x, m[1], m[2] + z];
                            if self.w.stand(k) && seen.insert(k) {
                                out |= self.flats.contains_key(&k) || !set.contains(&k);
                                q.push(k);
                            }
                        }
                        if out || seen.len() > 60 {
                            break;
                        }
                    }
                    seen.remove(&d);
                    if !out && (8..=60).contains(&seen.len()) && best.as_ref().is_none_or(|b| b.1.len() < seen.len()) {
                        let mut room: Vec<Cell> = seen.into_iter().collect();
                        room.sort_unstable();
                        best = Some((d, room));
                    }
                }
            }
        }
        let Some((door, room)) = best else { return false };
        let Some(&at) = self.scatter(&room, &[STASH], self.places[i].kind).first() else { return false };
        for y in 0..2 {
            self.w.put(door[0], door[1] + y, door[2], B::Boards);
        }
        for c in room {
            if self.w.get([c[0], c[1] - 1, c[2]]).floor() && self.r.chance(0.3) {
                self.w.put(c[0], c[1] - 1, c[2], B::Slime);
            }
        }
        self.page(i, Some(at), at, Tale::Sealed, home.words, told)
    }

    /// Рация в квартире, антенна на крыше. Слышно было то место, где стоит госпиталь или пост.
    fn radio(&mut self, i: usize, told: &mut Told) -> bool {
        let camp = told.iter().any(|t| t.1 == Tale::RadioCamp);
        let heard: Vec<(Event, Cell)> = self.events.iter().copied().filter(|e| if camp { matches!(e.0, Event::Post | Event::Cordon) } else { e.0 == Event::Camp }).collect();
        // Если госпиталя в городе нет, эфир всё равно не пустой.
        let heard = if heard.is_empty() { self.events.iter().copied().filter(|e| matches!(e.0, Event::Post | Event::Cordon)).collect() } else { heard };
        if heard.is_empty() {
            return false;
        }
        let (what, at) = self.r.pick(&heard);
        let Some(mark) = self.beacon(at) else { return false };
        let roof = self.open_roof(i);
        if roof.is_empty() {
            return false;
        }
        let Some((_, mut words)) = self.furnish(i, 1, &[STASH, TABLE, CHAIR, (B::Tv, Theme::Plain)]) else { return false };
        let mast = self.r.pick(&roof);
        for y in 0..7 {
            self.w.put(mast[0], mast[1] + y, mast[2], B::Post);
        }
        for (a, b) in [(1, 0), (-1, 0)] {
            self.w.put(mast[0] + a, mast[1] + 6, mast[2] + b, B::Fence);
        }
        words.push(("address", self.address(mark)));
        self.page(i, None, at, if what == Event::Camp { Tale::RadioCamp } else { Tale::RadioPost }, words, told)
    }
    /// Клетки плоской крыши под открытым небом, вокруг которых тоже пусто.
    fn open_roof(&self, i: usize) -> Vec<Cell> {
        let clear = |c: Cell| self.w.get([c[0], c[1] - 1, c[2]]) == B::Roof && (0..5).all(|y| self.w.get([c[0], c[1] + y, c[2]]) == B::Air);
        self.floor_cells(i, self.places[i].floors).into_iter().filter(|c| (-1..=1).all(|a| (-1..=1).all(|b| clear([c[0] + a, c[1], c[2] + b])))).collect()
    }
    /// Три буквы белым по кровле: видны с соседних крыш и с вертолёта.
    fn signal(&mut self, i: usize, told: &mut Told) -> bool {
        const ROWS: [[u8; 11]; 5] = [*b"### ### ###", *b"#   # # #  ", *b"### # # ###", *b"  # # #   #", *b"### ### ###"];
        let open: HashSet<Cell> = self.open_roof(i).into_iter().collect();
        let mut can = vec![];
        for &c in &open {
            for along in [true, false] {
                if (0..11).all(|u| (0..5).all(|v| open.contains(&if along { [c[0] + u, c[1], c[2] + v] } else { [c[0] - v, c[1], c[2] + u] }))) {
                    can.push((c, along));
                }
            }
        }
        if can.is_empty() {
            return false;
        }
        can.sort_unstable();
        let (c, along) = self.r.pick(&can);
        for (v, row) in ROWS.iter().enumerate() {
            for (u, ink) in row.iter().enumerate() {
                if *ink == b'#' {
                    let (u, v) = (u as i32, v as i32);
                    let at = if along { [c[0] + u, c[1], c[2] + v] } else { [c[0] - v, c[1], c[2] + u] };
                    self.w.put(at[0], at[1] - 1, at[2], B::Snow);
                }
            }
        }
        self.page(i, None, c, Tale::Signal, vec![], told)
    }

    // ---------- Другой адрес ----------

    fn moved(&mut self, i: usize, told: &mut Told) -> bool {
        let Some(j) = self.other(i, (30, 220), &|p| p.kind == Kind::Flat) else { return false };
        let Some((at, mut words)) = self.furnish(j, 0, &[STASH, FOOD, BED]) else { return false };
        words.push(("address", self.address(j)));
        self.page(i, None, at, Tale::Moved, words, told)
    }
    fn dacha(&mut self, i: usize, told: &mut Told) -> bool {
        let (lo, hi) = (self.size.lo(), self.size.hi());
        let out = |r: &Rect| r.x1 < lo || r.x0 > hi || r.z1 < lo || r.z0 > hi;
        let Some(j) = self.other(i, (40, 700), &|p| p.kind == Kind::Village && out(&p.r) && !p.name.starts_with(base!("place.hut"))) else { return false };
        let Some(at) = self.stock(j, &[STASH, FOOD]) else { return false };
        let words = vec![("address", self.address(j))];
        self.page(i, None, at, Tale::Dacha, words, told)
    }
    fn depot(&mut self, i: usize, told: &mut Told) -> bool {
        let Some(j) = self.other(i, (10, 500), &|p| p.name.starts_with(base!("place.garages"))) else { return false };
        let Some(at) = self.stock(j, &[FOOD, FOOD, STASH]) else { return false };
        let words = vec![("address", self.address(j))];
        self.page(i, None, at, Tale::Depot, words, told)
    }
    fn lesson(&mut self, i: usize, told: &mut Told) -> bool {
        let Some(j) = self.places.iter().position(|p| p.name.starts_with(base!("place.library"))) else { return false };
        // Библиотека одна: второй школе своих коек там не ставят, пишет другой человек о том же месте.
        let had = told.iter().find(|t| t.1 == Tale::Lesson).and_then(|t| self.notes.get(&t.0)).and_then(|n| n.1);
        let Some(at) = had.or_else(|| self.stock(j, &[FOOD, BED, BED, BED, CANDLE])) else { return false };
        let words = vec![("address", self.address(j))];
        self.page(i, None, at, Tale::Lesson, words, told)
    }
    /// Дом с гнездом, который видно из окна.
    fn watch(&mut self, i: usize, told: &mut Told) -> bool {
        let r = self.places[i].r;
        let near: Vec<(Cell, usize)> = self
            .nests
            .iter()
            .filter(|n| (25..110).contains(&(r.x0 - n[0]).max(n[0] - r.x1).max(r.z0 - n[2]).max(n[2] - r.z1)))
            .filter_map(|n| self.place_at(*n).map(|p| (*n, p)))
            .filter(|(n, p)| *p != i && !told.iter().any(|t| t.1 == Tale::Watch && self.notes.get(&t.0).is_some_and(|m| m.1 == Some(*n))))
            .collect();
        if near.is_empty() {
            return false;
        }
        let (nest, j) = self.r.pick(&near);
        let words = vec![("address", self.address(j)), ("floor", ((nest[1] - G - 1) / FLOOR + 1).to_string())];
        self.page(i, None, nest, Tale::Watch, words, told)
    }
    /// Один мост рухнул, до другого подсказывают дорогу.
    fn crossing(&mut self, i: usize, told: &mut Told) -> bool {
        let r = self.places[i].r;
        let c = [(r.x0 + r.x1) / 2, G + 1, (r.z0 + r.z1) / 2];
        let far = |s: &Cell| (s[0] - c[0]).abs() + (s[2] - c[2]).abs();
        let pick = |broken: bool| self.spans.iter().filter(|s| if broken { s.1 == Bridge::Broken } else { matches!(s.1, Bridge::Road | Bridge::Foot) }).map(|s| s.0).min_by_key(|s| far(s));
        let (Some(gone), Some(whole)) = (pick(true), pick(false)) else { return false };
        if far(&gone) > 130 {
            return false;
        }
        let (Some(a), Some(b)) = (self.beacon(gone), self.beacon(whole)) else { return false };
        if a == b {
            return false;
        }
        let words = vec![("fell", self.address(a)), ("whole", self.address(b))];
        self.page(i, None, whole, Tale::Crossing, words, told)
    }

    // ---------- Двор, частный дом, лес ----------

    /// Машина у дома: в багажник сложили вещи, а уехать не вышло.
    fn trunk(&mut self, i: usize, told: &mut Told) -> bool {
        let r = self.places[i].r;
        let near = |a: &Auto| (r.x0 - a.at[0]).max(a.at[0] - r.x1).max(r.z0 - a.at[2]).max(a.at[2] - r.z1) <= 12;
        let list: Vec<Auto> = self.cars.iter().copied().filter(|a| a.at[1] == G + 1 && near(a) && a.state != State::Burnt).collect();
        for a in list {
            let what = match a.model {
                Model::Sedan | Model::Limo => code!("car.body.sedan"),
                Model::Hatch => code!("car.body.hatch"),
                Model::Wagon => code!("car.body.wagon"),
                Model::Jeep => code!("car.body.jeep"),
                Model::Van => code!("car.body.van"),
                Model::Pickup => code!("car.body.pickup"),
                Model::Minibus => code!("car.body.minibus"),
                _ => continue,
            };
            let at = a.cell(0, 0, 0);
            // Второй такой же у дома сбил бы с толку.
            let twins = self.cars.iter().filter(|b| near(b) && b.model == a.model && b.paint == a.paint).count();
            let Some(k) = self.boxes.iter().position(|b| b.0 == at && b.1 == Kind::Car && b.2 != Theme::Stash) else { continue };
            if twins > 1 || self.notes.contains_key(&at) {
                continue;
            }
            let paint = list!("car.paint").key(a.paint as usize % 8).code(&[]);
            if self.page(i, Some(at), at, Tale::Trunk, vec![("car", code!("car.full", paint, body = what))], told) {
                self.boxes[k].2 = Theme::Stash;
                return true;
            }
        }
        false
    }
    /// Холмик с крестом во дворе, рядом ящик с вещами.
    fn grave(&mut self, i: usize, told: &mut Told) -> bool {
        let r = self.places[i].r;
        for _ in 0..200 {
            let (x, z) = (self.r.range(r.x0 - 9, r.x1 + 10), self.r.range(r.z0 - 9, r.z1 + 10));
            let soil = |x: i32, z: i32| matches!(self.w.get([x, G, z]), B::Grass | B::Dirt) && (1..5).all(|y| self.w.get([x, G + y, z]) == B::Air) && self.w.stand([x, G + 1, z]) && !self.roofed(x, z);
            if r.has(x, z) || !(-2..=2).all(|a| (-2..=3).all(|b| soil(x + a, z + b))) || self.by_door(x, G + 1, z, 4) {
                continue;
            }
            for k in 1..=2 {
                self.w.put(x, G, z + k, B::Dirt);
            }
            self.w.put(x, G + 1, z, B::Cross);
            let at = [x + 1, G + 1, z];
            self.put_box(at, B::Crate, Kind::Yard, Theme::Stash);
            return self.page(i, None, at, Tale::Grave, vec![], told);
        }
        false
    }
    fn still(&mut self, i: usize, told: &mut Told) -> bool {
        let Some(at) = self.stock(i, &[(B::Shelf, Theme::Drunk), (B::Cabinet, Theme::Drunk), FOOD]) else { return false };
        self.page(i, Some(at), at, Tale::Still, vec![], told)
    }
    /// Солдат бросил пост и отсиживается в лесу. Пишет о посте.
    fn deserter(&mut self, i: usize, told: &mut Told) -> bool {
        let posts: Vec<Cell> = self.events.iter().filter(|e| matches!(e.0, Event::Post | Event::Cordon)).map(|e| e.1).collect();
        if posts.is_empty() {
            return false;
        }
        let post = self.r.pick(&posts);
        let Some(mark) = self.beacon(post) else { return false };
        if self.stock(i, &[(B::Locker, Theme::Stash), BED]).is_none() {
            return false;
        }
        let words = vec![("address", self.address(mark))];
        self.page(i, None, post, Tale::Deserter, words, told)
    }
}
