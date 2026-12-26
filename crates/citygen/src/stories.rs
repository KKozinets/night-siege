//! У каждого здания своя история: находка, опасность или новый проход, и записка о нём.
use crate::city::*;
use crate::rooms::Role;
use crate::tales::{Facts, Tale, Told, Trace};
use world::*;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum S {
    Cellar,
    Roof,
    Fire,
    Survivor,
    Nest,
    Garden,
    Cult,
    Hatch,
    Well,
    Hunter,
    Shelter,
    Armory,
    Quarantine,
    Workshop,
}

const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

/// Из этого складывают наружные стены, перегородки внутри оклеены обоями.
pub(crate) fn outer_wall(b: B) -> bool {
    use B::*;
    matches!(b, Panel | PanelB | PanelT | Brick | BrickY | BrickW | Clinker | Stucco | StuccoG | StuccoR | StuccoB | StuccoY | Siding | Granite | Concrete)
}

impl City {
    /// Отдаёт пустые листки, на которых ещё писать, и следы без записки: проломы и доски между домами.
    pub(crate) fn stories(&mut self) -> (Told, Vec<Trace>) {
        let mut traces = vec![];
        self.bridges_between(&mut traces);
        let mut told = Told::new();
        for i in 0..self.places.len() {
            let (k, floors) = (self.places[i].kind, self.places[i].floors);
            let big = self.places[i].r.w().max(self.places[i].r.d()) > 30;
            let r = self.places[i].r;
            let list: Vec<S> = match k {
                // Гостиница и общежитие: комнаты есть, а квартир нет.
                Kind::Flat if !self.flats.keys().any(|c| r.has(c[0], c[2])) => {
                    let mut all = vec![S::Shelter, S::Shelter, S::Garden, S::Cult, S::Nest, S::Fire, S::Roof, S::Roof];
                    (0..3)
                        .map(|_| {
                            let s = self.r.pick(&all);
                            all.retain(|x| *x != s);
                            s
                        })
                        .collect()
                }
                Kind::Flat => {
                    let mut all = vec![S::Cellar, S::Survivor, S::Survivor, S::Garden, S::Cult, S::Nest];
                    if floors >= 3 {
                        all.extend([S::Fire, S::Fire, S::Roof, S::Roof]);
                    }
                    if big {
                        all.retain(|s| *s != S::Cellar);
                    }
                    let n = if big { 4 } else if floors > 6 { 2 } else { 1 };
                    (0..n)
                        .map(|_| {
                            let s = self.r.pick(&all);
                            all.retain(|x| *x != s);
                            s
                        })
                        .collect()
                }
                Kind::Village => vec![self.r.pick(&[S::Hatch, S::Hatch, S::Well, S::Hunter, S::Survivor, S::Garden, S::Cult])],
                Kind::Hospital => vec![S::Quarantine, S::Shelter],
                Kind::Police => vec![S::Armory],
                // Школы забиты с начала беды; театр, бассейн и библиотека — у каждого своя судьба.
                Kind::School if ["школа", "институт", "техникум", "детский сад"].iter().any(|s| self.places[i].name.starts_with(s)) => vec![S::Shelter, S::Nest],
                Kind::School => vec![self.r.pick(&[S::Shelter, S::Shelter, S::Hatch, S::Nest])],
                Kind::Factory | Kind::Garage => vec![S::Workshop],
                // Записки части пишет army.
                Kind::Army => vec![],
                // И у особенных зданий записки свои.
                _ if self.civic_notes(i) => vec![],
                _ => vec![S::Hatch],
            };
            // Пожар первым: он уничтожает на этаже ящики, а с ними и чужие записки.
            let (fire, rest): (Vec<S>, Vec<S>) = list.into_iter().partition(|s| *s == S::Fire);
            for s in fire.into_iter().chain(rest) {
                self.tell(i, s, &mut told);
            }
            if k == Kind::Flat {
                self.breach(i, &mut traces);
                self.roof_things(i);
            }
        }
        (told, traces)
    }

    /// Свободные клетки этажа внутри здания.
    pub(crate) fn floor_cells(&self, i: usize, f: i32) -> Vec<Cell> {
        let r = self.places[i].r;
        let y = G + 1 + f * FLOOR;
        let (mut v, mut up) = (vec![], vec![]);
        for x in r.x0 + 1..r.x1 {
            for z in r.z0 + 1..r.z1 {
                let c = [x, y, z];
                if self.w.get(c) == B::Air && self.w.stand(c) && self.w.get([x, y - 1, z]) != B::Stair {
                    v.push(c);
                }
                // Дом на цоколе: пол на блок выше.
                let c = [x, y + 1, z];
                if self.w.get(c) == B::Air && self.w.stand(c) && self.w.get([x, y, z]).floor() {
                    up.push(c);
                }
            }
        }
        if up.is_empty() { v } else { up }
    }
    /// Одна комната первого этажа: в большом здании историю не размазывают по всему этажу.
    fn one_room(&mut self, i: usize) -> Vec<Cell> {
        let cells = self.floor_cells(i, 0);
        let mut best = vec![];
        for _ in 0..12 {
            if cells.is_empty() {
                break;
            }
            let (mut v, mut k) = (vec![self.r.pick(&cells)], 0);
            while k < v.len() && v.len() < 200 {
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let n = [v[k][0] + x, v[k][1], v[k][2] + z];
                    if cells.binary_search(&n).is_ok() && !v.contains(&n) {
                        v.push(n);
                    }
                }
                k += 1;
            }
            if (12..90).contains(&v.len()) {
                return v;
            }
            if best.is_empty() || v.len() < best.len() && v.len() > 8 {
                best = v;
            }
        }
        best
    }
    /// Клетку можно занять, не перегородив проход.
    pub(crate) fn spare(&self, c: Cell) -> bool {
        // Ствол лифта и проём над ступенями не проход: пола там нет.
        let open: Vec<bool> = RING.iter().map(|(x, z)| [c[0] + x, c[1], c[2] + z]).map(|n| self.w.stand(n) && self.w.get(n) != B::Ladder).collect();
        // К двери и к лестнице на чердак подход не занимаем.
        let doors = RING.iter().step_by(2).any(|(x, z)| matches!(self.w.get([c[0] + x, c[1], c[2] + z]), B::Door | B::Locked | B::Boards | B::Ladder));
        let turns = (0..8).filter(|&k| open[k] != open[(k + 1) % 8]).count();
        // Соседний ящик не должен остаться без подхода.
        let shut = RING.iter().step_by(2).any(|(x, z)| {
            let n = [c[0] + x, c[1], c[2] + z];
            // Свеча не мешает ходить, но загораживает ящик от руки.
            let near = |a: i32, b: i32| [n[0] + a, n[1], n[2] + b];
            self.w.get(n).loot() && !RING.iter().step_by(2).any(|(a, b)| (*a, *b) != (-x, -z) && self.w.stand(near(*a, *b)) && self.w.get(near(*a, *b)) != B::Candle)
        });
        // Последняя клетка перед ванной или кроватью: за ящиком до них не добраться.
        let side = |k: usize| self.w.get([c[0] + RING[k].0, c[1], c[2] + RING[k].1]);
        let last = (0..8).step_by(2).filter(|&k| open[k]).count() < 2 && (0..8).step_by(2).any(|k| matches!(side(k), B::Bath | B::Bed));
        // Куда сходят с марша и откуда на него встают, должно быть пусто.
        let flight = RING.iter().step_by(2).any(|(x, z)| [0, -2].iter().any(|h| self.w.get([c[0] + x, c[1] + h, c[2] + z]) == B::Stair));
        !doors && !shut && !last && !flight && turns == 2 && (0..8).step_by(2).any(|k| !open[k]) && (0..8).step_by(2).any(|k| open[k])
    }
    pub(crate) fn put_box(&mut self, c: Cell, b: B, kind: Kind, theme: Theme) {
        self.w.put(c[0], c[1], c[2], b);
        self.boxes.push((c, kind, theme));
    }
    /// Ставит ящики в подходящие места из списка, возвращает где.
    pub(crate) fn scatter(&mut self, cells: &[Cell], what: &[(B, Theme)], kind: Kind) -> Vec<Cell> {
        let mut out = vec![];
        for &(b, t) in what {
            for _ in 0..40 {
                if cells.is_empty() {
                    break;
                }
                let c = self.r.pick(cells);
                if self.w.get(c) == B::Air && self.spare(c) && !self.nests.contains(&c) {
                    if b.loot() {
                        self.put_box(c, b, kind, t);
                    } else {
                        self.w.put(c[0], c[1], c[2], b);
                    }
                    out.push(c);
                    break;
                }
            }
        }
        out
    }
    /// Кладёт записку в случайный ящик здания, но не в сам тайник.
    pub(crate) fn note(&mut self, i: usize, not: Option<Cell>, text: String, about: Option<Cell>) -> Option<Cell> {
        let r = self.places[i].r;
        let can: Vec<Cell> = self.boxes.iter().map(|b| b.0).filter(|c| r.has(c[0], c[2]) && Some(*c) != not && !self.notes.contains_key(c)).collect();
        if can.is_empty() {
            return None;
        }
        let c = self.r.pick(&can);
        self.notes.insert(c, (text, about));
        Some(c)
    }
    /// Кладёт пустой листок: что на нём написано, решит `tales::deal`. Если тайнику `stash` не нашлось места,
    /// обещать нечего, и листок остаётся пустым. Врачи пишут не о тайнике.
    fn leaf(&mut self, i: usize, stash: Option<Cell>, about: Option<Cell>, tale: Tale, facts: Facts, told: &mut Told) {
        let page = self.note(i, stash, String::new(), about);
        if stash.is_some() || tale == Tale::Doctor {
            told.extend(page.map(|c| (c, tale, facts.words())));
        }
    }
    /// Комнаты квартиры за входной дверью: меньшая из двух сторон двери.
    pub(crate) fn behind(&self, door: Cell) -> Vec<Cell> {
        let mut best: Option<Vec<Cell>> = None;
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let s = [door[0] + dx, door[1], door[2] + dz];
            if !self.w.stand(s) {
                continue;
            }
            let (mut seen, mut q, mut hall) = (HashSet::from([s, door]), vec![s], false);
            let mut out = vec![];
            while let Some(c) = q.pop() {
                if self.w.get(c) == B::Air {
                    out.push(c);
                }
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let n = [c[0] + x, c[1], c[2] + z];
                    // На улицу из квартиры попадают через подъезд: сторона двери, откуда выходят наружу, не квартира.
                    if self.w.get(n) == B::Stair || self.flats.contains_key(&n) && n != door || self.w.stand(n) && !self.roofed(n[0], n[2]) {
                        hall = true;
                    } else if self.w.stand(n) && seen.insert(n) && seen.len() < 420 {
                        q.push(n);
                    }
                }
            }
            if !hall && !out.is_empty() && best.as_ref().is_none_or(|b| out.len() < b.len()) {
                best = Some(out);
            }
        }
        best.unwrap_or_default()
    }
    pub(crate) fn flat_of(&mut self, i: usize, low: i32) -> Option<(Cell, Vec<Cell>, u32)> {
        let r = self.places[i].r;
        let mut can: Vec<(Cell, u32)> = self.flats.iter().filter(|(c, _)| r.has(c[0], c[2]) && c[1] >= G + 1 + low * FLOOR && self.w.get(**c) != B::Boards).map(|(c, n)| (*c, *n)).collect();
        can.sort();
        for _ in 0..6 {
            if can.is_empty() {
                return None;
            }
            let (d, n) = self.r.pick(&can);
            let v = self.behind(d);
            if v.len() > 5 {
                return Some((d, v, n));
            }
        }
        None
    }

    fn tell(&mut self, i: usize, s: S, told: &mut Told) {
        let (r, floors, kind) = (self.places[i].r, self.places[i].floors, self.places[i].kind);
        let stash = (B::Crate, Theme::Stash);
        match s {
            S::Cellar => {
                let y = G - 3;
                let cells: Vec<Cell> = (r.x0 + 1..r.x1).flat_map(|x| (r.z0 + 1..r.z1).map(move |z| [x, y, z])).filter(|c| self.w.get(*c) == B::Air && self.w.stand(*c)).collect();
                if let Some(&c) = self.scatter(&cells, &[stash], kind).first() {
                    self.leaf(i, Some(c), Some(c), Tale::Cellar, Facts::default(), told);
                }
            }
            S::Roof => {
                let cells = self.floor_cells(i, floors);
                if cells.len() < 30 {
                    return;
                }
                // Палатка, свеча и припасы.
                for _ in 0..60 {
                    let c = self.r.pick(&cells);
                    let clear = (-2..=2).all(|x| (-2..=2).all(|z| self.w.get([c[0] + x, c[1], c[2] + z]) == B::Air && self.w.get([c[0] + x, c[1] - 1, c[2] + z]) == B::Roof));
                    if clear {
                        for z in -1..=1 {
                            for (x, y) in [(-1, 0), (1, 0), (0, 1)] {
                                self.w.put(c[0] + x, c[1] + y, c[2] + z, B::Cloth);
                            }
                        }
                        self.put_box([c[0], c[1], c[2] - 1], B::Crate, kind, Theme::Stash);
                        self.w.put(c[0] + 1, c[1], c[2] + 2, B::Candle);
                        let at = [c[0], c[1], c[2] - 1];
                        self.leaf(i, Some(at), Some(at), Tale::Roof, Facts::default(), told);
                        return;
                    }
                }
            }
            S::Fire => {
                let f = self.r.range(1, floors);
                self.burn(i, f);
                let cells = self.floor_cells(i, f);
                let c = self.scatter(&cells, &[(B::Locker, Theme::Stash)], kind).first().copied();
                self.leaf(i, c, c, Tale::Fire, Facts { floor: f + 1, ..Facts::default() }, told);
            }
            S::Survivor => {
                let door = if kind == Kind::Village { None } else { self.flat_of(i, 1) };
                let (cells, tale, facts) = match door {
                    Some((d, v, n)) => {
                        self.w.put(d[0], d[1], d[2], B::Boards);
                        self.w.put(d[0], d[1] + 1, d[2], B::Boards);
                        (v, Tale::Flat, Facts { flat: n, floor: (d[1] - G - 1) / FLOOR + 1, day: 0 })
                    }
                    None => (self.floor_cells(i, 0), Tale::House, Facts::default()),
                };
                let day = self.r.range(9, 40);
                let c = self.scatter(&cells, &[stash, (B::Candle, Theme::Plain), (B::Crate, Theme::Hoarder)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), tale, Facts { day, ..facts }, told);
            }
            S::Nest => {
                let f = if floors > 1 { self.r.range(0, floors) } else { 0 };
                let cells = self.floor_cells(i, f);
                if cells.is_empty() {
                    return;
                }
                for &c in &cells {
                    if self.r.chance(0.75) {
                        self.w.put(c[0], c[1] - 1, c[2], B::Slime);
                    }
                    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let n = [c[0] + x, c[1] + 1, c[2] + z];
                        if self.w.get(n) == B::Wallpaper && self.r.chance(0.35) {
                            self.w.put(n[0], n[1], n[2], B::Slime);
                        }
                    }
                }
                let c = self.scatter(&cells, &[stash, stash], kind);
                let mid = *cells[cells.len() / 2..].iter().chain(&cells).find(|c| self.w.stand(**c) && self.w.get(**c) == B::Air).unwrap_or(&cells[0]);
                self.nests.push(mid);
                self.leaf(i, c.first().copied(), Some(mid), if kind == Kind::Flat { Tale::Nest } else { Tale::Ward }, Facts { floor: f + 1, ..Facts::default() }, told);
            }
            S::Garden => {
                let cells = match self.flat_of(i, 0) {
                    Some((_, v, _)) => v,
                    None => self.one_room(i),
                };
                for &c in &cells {
                    if (c[0] + c[2]) % 2 == 0 && self.spare(c) {
                        self.w.put(c[0], c[1] - 1, c[2], B::Dirt);
                        self.w.put(c[0], c[1], c[2], B::Crop);
                    }
                }
                let c = self.scatter(&cells, &[(B::Crate, Theme::Hoarder), (B::Shelf, Theme::Hoarder), (B::Candle, Theme::Plain)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Garden, Facts::default(), told);
            }
            S::Cult => {
                let cells = match self.flat_of(i, 0) {
                    Some((_, v, _)) => v,
                    None => self.one_room(i),
                };
                self.scatter(&cells, &[(B::Candle, Theme::Plain); 5], kind);
                let c = self.scatter(&cells, &[(B::Crate, Theme::Doctor)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Cult, Facts::default(), told);
            }
            S::Hatch => {
                let cells = self.floor_cells(i, 0);
                for _ in 0..60 {
                    if cells.is_empty() {
                        return;
                    }
                    let c = self.r.pick(&cells);
                    if !self.spare(c) {
                        continue;
                    }
                    let Some(at) = self.pit(c, 2, kind) else { continue };
                    let shop = ["супермаркет", "продукты", "хозтовары", "крытый рынок", "рынок", "заправка"].iter().any(|n| self.places[i].name.starts_with(n));
                    let tale = if kind == Kind::Village { Tale::Hatch } else if shop { Tale::Store } else { Tale::Vault };
                    self.leaf(i, Some(at), Some(at), tale, Facts::default(), told);
                    return;
                }
            }
            S::Well => {
                for _ in 0..200 {
                    let c = [self.r.range(r.x0 - 4, r.x1 + 5), G + 1, self.r.range(r.z0 - 6, r.z1 + 9)];
                    let clear = (-1..=1).all(|x| (-1..=1).all(|z| self.w.get([c[0] + x, c[1], c[2] + z]) == B::Air && matches!(self.w.get([c[0] + x, G, c[2] + z]), B::Grass | B::Dirt)));
                    // Над срубом нужен свободный верх: через него перелезают.
                    let open = (-2..=2).all(|x| (-2..=2).all(|z| (2..6).all(|y| self.w.get([c[0] + x, G + y, c[2] + z]) == B::Air)));
                    if !clear || !open || self.by_door(c[0], G + 1, c[2], 3) {
                        continue;
                    }
                    let Some(at) = self.pit(c, 1, kind) else { continue };
                    for x in -1..=1 {
                        for z in -1..=1 {
                            self.w.put(c[0] + x, G + 1, c[2] + z, if (x, z) == (0, 0) { B::Ladder } else { B::Concrete });
                        }
                    }
                    self.leaf(i, Some(at), Some(at), Tale::Well, Facts::default(), told);
                    return;
                }
            }
            S::Hunter => {
                let cells = self.floor_cells(i, 0);
                let c = self.scatter(&cells, &[(B::Locker, Theme::Hunter), (B::Locker, Theme::Stash)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Hunter, Facts::default(), told);
            }
            S::Shelter => {
                let cells = self.floor_cells(i, floors - 1);
                self.scatter(&cells, &[(B::Bed, Theme::Plain); 6], kind);
                let c = self.scatter(&cells, &[stash, (B::Crate, Theme::Hoarder), (B::Candle, Theme::Plain), (B::Candle, Theme::Plain)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Shelter, Facts { floor: floors, ..Facts::default() }, told);
            }
            S::Armory => {
                let f = self.r.range(0, floors);
                let mut cells = self.floor_cells(i, f);
                // Оружие держат в комнатах со шкафами, а не посреди коридора.
                let near: Vec<Cell> = self.boxes.iter().map(|b| b.0).filter(|c| r.has(c[0], c[2])).collect();
                cells.retain(|c| near.iter().any(|b| b[1] == c[1] && (b[0] - c[0]).abs() + (b[2] - c[2]).abs() < 3));
                let c = self.scatter(&cells, &[(B::Locker, Theme::Hunter), (B::Locker, Theme::Hunter), (B::Locker, Theme::Stash)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Armory, Facts { floor: f + 1, ..Facts::default() }, told);
            }
            S::Quarantine => {
                self.tell(i, S::Nest, told);
                let nest = self.nests.last().copied();
                self.leaf(i, None, nest, Tale::Doctor, Facts::default(), told);
            }
            S::Workshop => {
                let cells: Vec<Cell> = self.floor_cells(i, 0);
                let c = self.scatter(&cells, &[(B::Crate, Theme::Master), (B::Crate, Theme::Master), (B::Locker, Theme::Parts)], kind);
                self.leaf(i, c.first().copied(), c.first().copied(), Tale::Workshop, Facts::default(), told);
            }
        }
    }

    /// Лаз с лестницей и камера с тайником. None, если под землёй уже что-то есть: подвал, труба, чужой погреб.
    fn pit(&mut self, c: Cell, gap: i32, kind: Kind) -> Option<Cell> {
        let dir = if self.r.chance(0.5) { 1 } else { -1 };
        let side = [dir, -dir].into_iter().find(|dir| (-1..=gap + 2).all(|x| (-2..=2).all(|z| (G - 5..=G - 1).all(|y| matches!(self.w.get([c[0] + x * dir, y, c[2] + z]), B::Dirt)))))?;
        for x in 0..=gap + 1 {
            for z in -1..=1 {
                for y in G - 5..=G - 2 {
                    self.w.put(c[0] + x * side, y, c[2] + z, if y == G - 5 { B::Concrete } else { B::Air });
                }
            }
        }
        for y in G - 4..c[1] {
            self.w.put(c[0], y, c[2], B::Ladder);
        }
        let at = [c[0] + (gap + 1) * side, G - 4, c[2]];
        self.put_box(at, B::Crate, kind, Theme::Stash);
        self.w.put(at[0], at[1], at[2] + 1, B::Candle);
        Some(at)
    }

    fn burn(&mut self, i: usize, f: i32) {
        let r = self.places[i].r;
        let y = G + 1 + f * FLOOR;
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                // Под наружной стеной нет пола. По нему видно, что дерево здесь — стена или угол дома, а не мебель:
                // сгорев, оно оставило бы в срезанном углу дыру наружу и нишу, куда не попасть.
                let timber = !self.w.get([x, y - 1, z]).floor();
                let edge = x == r.x0 || x == r.x1 || z == r.z0 || z == r.z1;
                for h in 0..3 {
                    let c = [x, y + h, z];
                    let b = self.w.get(c);
                    // Наружная стена бывает и внутри прямоугольника: у террас, дворов-колодцев и выступов.
                    let edge = edge || outer_wall(b) || timber && matches!(b, B::Wood | B::WoodD);
                    let new = match b {
                        // Окно лестничной площадки начинается этажом ниже: без верхнего стекла в него можно свалиться.
                        B::Glass if h == 0 => b,
                        B::Glass => B::Air,
                        B::Air | B::Stair | B::Tile | B::Ladder | B::Fence | B::Log | B::Leaves => b,
                        // Железная дверь на балкон уцелела, комнатные сгорели.
                        B::Door | B::DoorOpen | B::Locked => if edge { b } else { B::Air },
                        // Огонь вырывался из окон: над проёмом стена чёрная, в простенках закопчена пятнами.
                        _ if edge => {
                            let hole = h == 2 && self.w.get([x, y + 1, z]) == B::Air;
                            if self.r.chance(if hole { 0.95 } else { [0.04, 0.12, 0.25][h as usize] }) { B::Burnt } else { b }
                        }
                        B::Wallpaper => if h > 0 && self.r.chance(0.3) { B::Air } else { B::Burnt },
                        b if b.loot() => B::Air,
                        _ => if self.r.chance(0.6) { B::Air } else { B::Burnt },
                    };
                    // Стена без опоры сверху не висит.
                    self.w.put(x, y + h, z, new);
                }
                if self.w.get([x, y - 1, z]).floor() {
                    self.w.put(x, y - 1, z, B::Burnt);
                }
            }
        }
        self.boxes.retain(|b| !(r.has(b.0[0], b.0[2]) && (y..y + 3).contains(&b.0[1])));
        self.flats.retain(|c, _| !(r.has(c[0], c[2]) && c[1] == y));
        // Провал на этаж ниже.
        let cells = self.floor_cells(i, f);
        for _ in 0..80 {
            if cells.is_empty() {
                return;
            }
            let c = self.r.pick(&cells);
            let land = [c[0], c[1] - FLOOR, c[2]];
            let all = RING.iter().all(|(x, z)| self.w.stand([c[0] + x, c[1], c[2] + z]));
            if all && self.w.stand(land) {
                self.w.put(c[0], c[1] - 1, c[2], B::Air);
                return;
            }
        }
    }

    /// Доски между крышами и проломы в общих стенах соседних домов.
    fn bridges_between(&mut self, traces: &mut Vec<Trace>) {
        for i in 0..self.places.len() {
            for j in i + 1..self.places.len() {
                let (p, q) = (self.places[i].clone(), self.places[j].clone());
                if p.kind != Kind::Flat || q.kind != Kind::Flat || p.floors.min(q.floors) < 3 {
                    continue;
                }
                let along_x = p.r.z0.max(q.r.z0) + 2 < p.r.z1.min(q.r.z1) - 1;
                let along_z = p.r.x0.max(q.r.x0) + 2 < p.r.x1.min(q.r.x1) - 1;
                if along_x == along_z {
                    continue;
                }
                let (a, b) = if (along_x && p.r.x0 < q.r.x0) || (along_z && p.r.z0 < q.r.z0) { (&p, &q) } else { (&q, &p) };
                let (from, to) = if along_x { (a.r.x1, b.r.x0) } else { (a.r.z1, b.r.z0) };
                let gap = to - from - 1;
                let (lo, hi) = if along_x { (p.r.z0.max(q.r.z0) + 1, p.r.z1.min(q.r.z1)) } else { (p.r.x0.max(q.r.x0) + 1, p.r.x1.min(q.r.x1)) };
                let at = |k: i32, y: i32, s: i32| if along_x { [k, y, s] } else { [s, y, k] };
                if gap == 0 && self.r.chance(0.6) {
                    let y = G + 1 + FLOOR * self.r.range(0, p.floors.min(q.floors));
                    let can: Vec<i32> = (lo..hi).filter(|&s| [from - 1, to + 1].iter().all(|&k| self.w.get(at(k, y, s)) == B::Air && self.w.stand(at(k, y, s)))).collect();
                    if !can.is_empty() {
                        let s = self.r.pick(&can);
                        for k in [from, to] {
                            for h in 0..2 {
                                let c = at(k, y + h, s);
                                self.w.put(c[0], c[1], c[2], B::Air);
                            }
                        }
                        traces.push((Tale::Passage, i, j, at(from, y, s)));
                    }
                } else if (3..=9).contains(&gap) && p.floors == q.floors && self.r.chance(0.55) {
                    let y = G + p.floors * FLOOR;
                    let s = self.r.range(lo, hi);
                    // С обеих сторон плоская крыша: на скат доску не кладут.
                    let flat = [from - 1, to + 1].iter().all(|&k| self.w.get(at(k, y, s)) == B::Roof && self.w.get(at(k, y + 1, s)) == B::Air);
                    if flat && (from + 1..to).all(|k| (0..4).all(|h| self.w.get(at(k, y + h, s)) == B::Air)) {
                        for k in from..=to {
                            let c = at(k, y, s);
                            self.w.put(c[0], c[1], c[2], B::WoodD);
                            self.w.put(c[0], c[1] + 1, c[2], B::Air);
                        }
                        traces.push((Tale::Plank, i, j, at((from + to) / 2, y + 1, s)));
                    }
                }
            }
        }
    }

    /// Проломы между соседними квартирами: мародёры не ломали двери, а шли сквозь стены.
    fn breach(&mut self, i: usize, traces: &mut Vec<Trace>) {
        let floors = self.places[i].floors;
        if floors < 3 || !self.r.chance(0.45) {
            return;
        }
        for _ in 0..self.r.range(1, 2 + floors / 3) {
            let f = self.r.range(1, floors);
            let y = G + 1 + f * FLOOR;
            let r = self.places[i].r;
            let mut can = vec![];
            for x in r.x0 + 2..r.x1 - 1 {
                for z in r.z0 + 2..r.z1 - 1 {
                    if (0..3).any(|h| self.w.get([x, y + h, z]) != B::Wallpaper) {
                        continue;
                    }
                    for (a, b) in [(1, 0), (0, 1)] {
                        let sides = [[x + a, y, z + b], [x - a, y, z - b]];
                        let ends = [[x + b, y, z + a], [x - b, y, z - a]];
                        let solid = ends.iter().all(|&c| self.w.get(c) == B::Wallpaper);
                        if solid && sides.iter().all(|&c| self.w.stand(c) && self.w.get(c) == B::Air && !self.by_door(c[0], y, c[2], 1) && self.role_at(c) != Some(Role::Bath)) {
                            can.push([x, y, z]);
                        }
                    }
                }
            }
            if can.is_empty() {
                continue;
            }
            let c = self.r.pick(&can);
            for h in 0..2 {
                self.w.put(c[0], y + h, c[2], B::Air);
            }
            traces.push((Tale::Breach, i, i, c));
        }
    }

    /// Баки, антенны, будки: крыши не должны быть пустыми.
    fn roof_things(&mut self, i: usize) {
        let floors = self.places[i].floors;
        let mut cells = self.floor_cells(i, floors);
        // Под открытым небом: в будке над лестницей антенна перегородит выход.
        cells.retain(|c| self.w.get([c[0], c[1] - 1, c[2]]) == B::Roof && (1..5).all(|y| self.w.get([c[0], c[1] + y, c[2]]) == B::Air));
        if cells.len() < 25 {
            return;
        }
        let flat = |c: &Self, p: Cell, n: i32| (0..n).all(|x| (0..n).all(|z| c.w.get([p[0] + x, p[1], p[2] + z]) == B::Air && c.w.get([p[0] + x, p[1] - 1, p[2] + z]) == B::Roof));
        for _ in 0..3 {
            let (c, what) = (self.r.pick(&cells), self.r.range(0, 5));
            let round = (-1..4).all(|x| (-1..4).all(|z| matches!(self.w.get([c[0] + x, c[1], c[2] + z]), B::Air)));
            match what {
                // Водяной бак на ножках.
                0 if flat(self, c, 3) && round => {
                    for x in 0..3 {
                        for z in 0..3 {
                            for y in 0..5 {
                                let leg = x != 1 && z != 1;
                                let b = if y < 2 { if leg { B::Metal } else { B::Air } } else if y == 4 { B::Roof } else { B::WoodD };
                                self.w.put(c[0] + x, c[1] + y, c[2] + z, b);
                            }
                        }
                    }
                }
                1 | 2 if self.spare(c) || flat(self, c, 1) && round => {
                    for y in 0..self.r.range(3, 7) {
                        self.w.put(c[0], c[1] + y, c[2], B::Fence);
                    }
                }
                3 if flat(self, c, 2) && round => {
                    for x in 0..2 {
                        for z in 0..2 {
                            self.w.put(c[0] + x, c[1], c[2] + z, B::Metal);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
