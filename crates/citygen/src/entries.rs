//! Входы в готовые дома: чёрный ход, спуск в подвал со двора, пожарная лестница мимо балконов, пролом, рампа склада, дверца на чердак.
//!
//! Дом уже стоит и обставлен, поэтому вход ищут по месту: снаружи есть где подойти, внутри за стеной пустая клетка.
//! Считает пути `exits`; каждому дому их добавляют, пока не наберётся два, большому три. Из подходящих видов берут тот,
//! которого нет у соседей, поэтому стоящие рядом дома обходят по-разному.
use crate::city::*;
use crate::exits::*;
use crate::flow::Chart;
use crate::rooms::Role;
use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// Дверь подъезда или общего коридора во двор, с площадки между этажами — с крыльцом.
    Back,
    /// Дверь из комнаты или квартиры первого этажа.
    Side,
    /// Траншея со ступенями и дверь в подвал.
    Cellar,
    /// Приямок: окно подвала выбито, под ним ящик.
    Pit,
    /// Лестница по стене: на балконы и на крышу.
    Ladder,
    /// Дверь с пожарной лестницы на этаж.
    Landing,
    Breach,
    /// Рампа с воротами.
    Dock,
    /// Лестница к дверце под коньком.
    Attic,
}
const ALL: [Way; 9] = [Way::Back, Way::Side, Way::Cellar, Way::Pit, Way::Ladder, Way::Landing, Way::Breach, Way::Dock, Way::Attic];
const SIDES: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// Место у стены: столбец стены и шаг наружу.
#[derive(Clone, Copy)]
struct Spot {
    x: i32,
    z: i32,
    out: (i32, i32),
}
impl Spot {
    /// k клеток вдоль стены, n наружу; внутри n отрицательное.
    fn at(self, k: i32, y: i32, n: i32) -> Cell {
        [self.x + self.out.0 * n + self.out.1.abs() * k, y, self.z + self.out.1 * n + self.out.0.abs() * k]
    }
}

/// Возможный вход: где, на сколько блоков пол выше земли, насколько место хорошо.
#[derive(Clone, Copy)]
struct Idea {
    s: Spot,
    /// Для лестницы 1 — до крыши.
    lift: i32,
    /// Для лестницы — до какой высоты; для крыльца и спуска — в какую сторону ступени.
    y: i32,
    score: f32,
}

/// Из этого складывают наружные стены.
pub(crate) fn masonry(b: B) -> bool {
    use B::*;
    matches!(b, Panel | PanelB | PanelT | Brick | BrickY | BrickW | Clinker | Stucco | StuccoG | StuccoR | StuccoB | StuccoY | Siding | Granite | Concrete | Wood | WoodD | Log | Metal | Glass)
}

impl City {
    pub(crate) fn entries(&mut self) {
        let plan = plots(self);
        let mut had: Vec<(Rect, u32)> = vec![];
        for i in 0..self.places.len() {
            let p = self.places[i].clone();
            if p.floors < 1 || matches!(p.kind, Kind::Garage | Kind::Gas | Kind::Car) || p.name.starts_with("развалины") {
                continue;
            }
            let out = Outside::near(&self.w, p.r);
            let e = exits_of(self, &out, &plan, i);
            let gap = |q: &Rect| (p.r.x0.max(q.x0) - p.r.x1.min(q.x1)).max(p.r.z0.max(q.z0) - p.r.z1.min(q.z1));
            let near: Vec<u32> = had.iter().filter(|h| gap(&h.0) <= 8).map(|h| h.1).collect();
            let large = p.floors >= 5 || p.r.w() * p.r.d() >= 420 || !matches!(p.kind, Kind::Flat | Kind::Village | Kind::Factory | Kind::Yard);
            let mut have = e.ways();
            let need = (if large { 3 } else { 2 }).max(have) + u32::from(self.r.chance(0.35));
            let bit = |w: Way, on: u32| u32::from(on > 0) << w as u32;
            let mut mine = bit(Way::Cellar, e.cellar) | bit(Way::Ladder, e.ladders) | bit(Way::Breach, e.holes);
            let spots = self.walls(p.r, &out);
            let lobby = self.lobby(p.r);
            if p.kind == Kind::Flat && p.floors > 1 {
                self.shop_door(&spots, &lobby);
            }
            let mut left = vec![];
            for w in ALL {
                let odds = match w {
                    Way::Back => 0.45,
                    Way::Breach => if matches!(p.kind, Kind::Hospital | Kind::Police) { -0.6 } else { -0.15 },
                    Way::Dock => 0.5,
                    Way::Landing => 0.25,
                    Way::Attic => 0.2,
                    _ => 0.0,
                };
                let twins = near.iter().filter(|m| *m >> w as u32 & 1 > 0).count();
                left.push((w, odds + self.r.f() - 0.45 * twins as f32));
            }
            left.sort_by(|a, b| b.1.total_cmp(&a.1));
            // Второй круг — для дома, зажатого соседями: дверь встанет и рядом с чужой ступенью или ящиком.
            for (gap, need) in [(2, need), (1, 2)] {
                for &(w, _) in &left {
                    if have >= need {
                        break;
                    }
                    if gap == 1 && mine & bit(w, 1) > 0 {
                        continue;
                    }
                    if let Some(idea) = self.idea(w, &p, &spots, &lobby, (&out, &e, gap)) {
                        self.open_way(w, idea, &p);
                        mine |= bit(w, 1);
                        have += 1;
                    }
                }
            }
            had.push((p.r, mine));
        }
    }

    /// Столбцы наружных стен, к которым можно подойти с улицы или со двора.
    fn walls(&self, r: Rect, out: &Outside) -> Vec<Spot> {
        let mut v = vec![];
        for d in SIDES {
            let (n, deep) = if d.0 == 0 { (r.w(), r.d()) } else { (r.d(), r.w()) };
            for k in 1..n - 1 {
                let at = |t: i32| match d {
                    (0, -1) => (r.x0 + k, r.z0 + t),
                    (0, _) => (r.x0 + k, r.z1 - t),
                    (-1, _) => (r.x0 + t, r.z0 + k),
                    _ => (r.x1 - t, r.z0 + k),
                };
                // Стена бывает и глубже края участка: углы срезаны, крыло короче.
                let hit = (-1..deep / 2).map(at).find(|&(x, z)| !self.w.get([x, G + 1, z]).pass());
                let Some((x, z)) = hit else { continue };
                let s = Spot { x, z, out: d };
                if masonry(self.w.get([x, G + 1, z])) && (1..=2).all(|n| out.has(s.at(0, G + 1, n))) {
                    v.push(s);
                }
            }
        }
        v
    }

    /// Клетки первого этажа у лестницы: подъезд, общий коридор, площадка между этажами.
    pub(crate) fn lobby(&self, r: Rect) -> Set<Cell> {
        let mut seen: Set<Cell> = Set::default();
        let walk = |c: Cell| self.w.stand(c) && !shut(self.w.get(c));
        let mut q: Vec<Cell> = vec![];
        for x in r.x0 + 1..r.x1 {
            for z in r.z0 + 1..r.z1 {
                // Подъезд узнают по нижней ступени марша.
                if self.w.get([x, G + 1, z]) == B::Stair && walk([x, G + 2, z]) {
                    q.push([x, G + 2, z]);
                }
            }
        }
        while let Some(c) = q.pop() {
            if !r.has(c[0], c[2]) || seen.len() > 900 || !seen.insert(c) {
                continue;
            }
            for s in SIDES {
                q.extend((-1..=1).map(|h| [c[0] + s.0, c[1] + h, c[2] + s.1]).filter(|&n| (G + 1..=G + 3).contains(&n[1]) && walk(n)));
            }
        }
        seen
    }

    /// Служебная дверь между магазином внизу и подъездом: дом проходят насквозь через торговый зал.
    fn shop_door(&mut self, spots: &[Spot], lobby: &Set<Cell>) {
        let mut seen: Set<Cell> = Set::default();
        for s in spots {
            let (door, i) = (s.at(0, G + 1, 0), s.at(0, G + 1, -1));
            // На первом этаже без номера только двери магазинов и подъезда.
            if !shut(self.w.get(door)) || self.flats.contains_key(&door) || lobby.contains(&i) || !seen.insert(i) || !self.r.chance(0.6) {
                continue;
            }
            let (mut q, mut can) = (vec![i], vec![]);
            while let Some(c) = q.pop() {
                for d in SIDES {
                    let (a, b) = ([c[0] + d.0, c[1], c[2] + d.1], [c[0] + 2 * d.0, c[1], c[2] + 2 * d.1]);
                    let wall = (0..3).all(|h| self.w.get([a[0], a[1] + h, a[2]]) == B::Wallpaper);
                    if wall && lobby.contains(&b) && self.w.get(b) == B::Air && self.w.get(c) == B::Air && !self.by_door(a[0], a[1], a[2], 1) {
                        can.push(a);
                    }
                    if self.w.stand(a) && !shut(self.w.get(a)) && !lobby.contains(&a) && seen.len() < 400 && seen.insert(a) {
                        q.push(a);
                    }
                }
            }
            if !can.is_empty() {
                let c = self.r.pick(&can);
                (0..2).for_each(|h| self.w.put(c[0], c[1] + h, c[2], B::Door));
            }
        }
    }

    /// Лучшее место для входа такого вида или None.
    fn idea(&mut self, w: Way, p: &Place, spots: &[Spot], lobby: &Set<Cell>, (out, e, gap): (&Outside, &Exits, i32)) -> Option<Idea> {
        let mut can: Vec<Idea> = vec![];
        let get = |c: Cell| self.w.get(c);
        let bare = |c: Cell| get(c) == B::Air;
        let framed = |s: Spot, y: i32, wide: i32| self.framed(s, y, wide);
        let top = G + 1 + p.floors * FLOOR;
        let rooms: Vec<Chart> = self.rooms.iter().filter(|q| p.r.has(q.at[0], q.at[2])).copied().collect();
        // Рядом уже есть вход: второй такой же ни к чему.
        let lone = |s: Spot, gap: i32| {
            (-gap..=gap).all(|k| {
                (G - 3..=G + 5).all(|y| {
                    (0..=1).all(|n| {
                        let b = get(s.at(k, y, n));
                        !shut(b) && b != B::Ladder && b != B::Stair
                    })
                })
            })
        };
        for &s in spots {
            match w {
                Way::Back | Way::Side => {
                    for lift in 0..=2 {
                        let i = s.at(0, G + 1 + lift, -1);
                        let hall = lobby.contains(&i);
                        // Стул или плиту у стены ради двери уберут, ящик и кровать нет.
                        let junk = matches!(get(i), B::Chair | B::Table | B::Stove | B::Sink | B::Tv | B::Bench) && bare([i[0], i[1] + 1, i[2]]) && get([i[0], i[1] - 1, i[2]]).floor();
                        if !(self.w.stand(i) && bare(i) || junk) || out.has(i) || hall != (w == Way::Back) || !hall && lift == 2 {
                            continue;
                        }
                        // Из ванной и кладовой на улицу дверей не делают, из спальни редко.
                        let role = rooms.iter().filter(|r| r.has(i)).min_by_key(|r| r.area()).map(|r| r.role);
                        if matches!(role, Some(Role::Bath | Role::Pantry)) {
                            continue;
                        }
                        let odd = if matches!(role, Some(Role::Sleep | Role::Kids | Role::Lodger)) { 0.9 } else { 0.0 };
                        let deep = SIDES.iter().filter(|d| self.w.stand([i[0] + d.0, i[1], i[2] + d.1])).count();
                        let wall = (0..=1 + lift).all(|h| masonry(get(s.at(0, G + 1 + h, 0))));
                        let free = (1..=2 + lift).all(|h| bare(s.at(0, G + h, 1))) && (1..=3).all(|h| bare(s.at(0, G + h, 2)));
                        // Ступени к высокой двери идут вдоль стены.
                        let side = [1, -1].into_iter().find(|t| lift < 2 || (1..=2).all(|k| out.has(s.at(k * t, G + 1, 1)) && (1..=5).all(|h| bare(s.at(k * t, G + h, 1)))));
                        if deep >= 1 && wall && free && framed(s, G + 1 + lift, 1) && lone(s, gap) && let Some(t) = side {
                            can.push(Idea { s, lift, y: t, score: deep as f32 * 0.1 - odd - if junk { 0.8 } else { 0.0 } });
                        }
                    }
                }
                Way::Breach => {
                    let i = s.at(0, G + 1, -1);
                    let wall = (0..=2).all(|h| masonry(get(s.at(0, G + 1 + h, 0))) && get(s.at(0, G + 1 + h, 0)) != B::Glass);
                    if p.floors < 7 && self.w.stand(i) && bare(i) && !out.has(i) && wall && lone(s, gap) && bare(s.at(0, G + 3, 1)) {
                        can.push(Idea { s, lift: 0, y: 0, score: 0.0 });
                    }
                }
                Way::Cellar | Way::Pit => {
                    let steps = if w == Way::Cellar { 4 } else { 3 };
                    let soft = |c: Cell| matches!(get(c), B::Grass | B::Gravel | B::Walk | B::Dirt | B::Paver);
                    let i = s.at(0, G - 3, -1);
                    // Под окном приямка ящик, рядом с ним остаётся проход.
                    let into = self.w.stand(i) && bare(i) && (w == Way::Cellar || bare(s.at(0, G - 1, -1)) && self.spare(i));
                    if !into || (G - 3..G).any(|y| get(s.at(0, y, 0)) != B::Concrete) {
                        continue;
                    }
                    for t in [1, -1] {
                        // Вокруг спуска остаётся проход, над ним ничего.
                        let clear = (-1..=steps + 1).all(|k| (1..=2).all(|n| soft(s.at(-k * t, G, n)) && (1..4).all(|h| bare(s.at(-k * t, G + h, n)))));
                        let solid = (0..steps).all(|k| (G - 4..G).all(|y| get(s.at(-k * t, y, 1)).solid()));
                        let doors = (-1..=steps).any(|k| shut(get(s.at(-k * t, G + 1, 0))) || shut(get(s.at(-k * t, G - 3, 0))));
                        if clear && solid && !doors {
                            can.push(Idea { s, lift: 0, y: t, score: 0.0 });
                        }
                    }
                }
                Way::Ladder => {
                    if e.ladders > 0 || p.floors < 2 {
                        continue;
                    }
                    let up = (G + 1..=top + 1).find(|&y| !bare(s.at(0, y, 1))).unwrap_or(top + 2) - 1;
                    let deck = |y: i32| [1, -1].iter().any(|&k| self.w.stand(s.at(k, y, 1)) && bare(s.at(k, y, 1)));
                    let decks: Vec<i32> = (1..p.floors).map(|f| G + 1 + f * FLOOR).filter(|&y| y < up && deck(y)).collect();
                    // Плоская крыша: парапет в один блок, за ним есть куда ступить, внутрь ведёт будка.
                    let roof = up > top && e.roof && self.w.stand(s.at(0, top, -1)) && masonry(get(s.at(0, top, 0))) && get(s.at(0, top + 1, 0)).pass() && get(s.at(0, top - 1, 0)).solid();
                    let to = if roof { top } else { decks.last().copied().unwrap_or(0) };
                    if to > G + 1 && lone(s, 1) && (G + 1..to).all(|y| get(s.at(0, y, 0)).solid()) {
                        let glass = (G + 1..to).filter(|&y| get(s.at(0, y, 0)) == B::Glass).count();
                        can.push(Idea { s, lift: i32::from(roof), y: to, score: decks.len() as f32 - glass as f32 * 0.5 });
                    }
                }
                Way::Landing => {}
                Way::Dock => {
                    if !matches!(p.kind, Kind::Market | Kind::Factory) || p.r.w().min(p.r.d()) < 8 {
                        continue;
                    }
                    let inner = (0..2).all(|k| (0..4).all(|h| bare(s.at(k, G + 1 + h, -1))) && self.w.stand(s.at(k, G + 1, -1)) && self.w.stand(s.at(k, G + 1, -2)));
                    let wall = (0..2).all(|k| (0..4).all(|h| masonry(get(s.at(k, G + 1 + h, 0)))));
                    let clear = (-2..=3).all(|k| (1..=3).all(|n| out.has(s.at(k, G + 1, n)) && (1..6).all(|h| bare(s.at(k, G + h, n)))));
                    if inner && wall && clear && framed(s, G + 2, 2) && lone(s, 3) {
                        can.push(Idea { s, lift: 1, y: 0, score: 0.0 });
                    }
                }
                Way::Attic => {
                    if p.floors > 3 || e.roof {
                        continue;
                    }
                    for y in [top, top + 1] {
                        let i = s.at(0, y, -1);
                        let wall = (0..2).all(|h| masonry(get(s.at(0, y + h, 0)))) && (G + 1..y).all(|y| get(s.at(0, y, 0)).solid());
                        if self.w.stand(i) && bare(i) && wall && framed(s, y, 1) && (G + 1..=y + 1).all(|y| bare(s.at(0, y, 1))) && lone(s, 1) && self.way_down(i) {
                            can.push(Idea { s, lift: 0, y, score: 0.0 });
                        }
                    }
                }
            }
        }
        if w == Way::Landing {
            can = self.landings(p);
        }
        // Чёрный ход — не рядом с парадным: сторона, где дверей ещё нет.
        let taken: Vec<(i32, i32)> = SIDES.into_iter().filter(|&d| spots.iter().filter(|s| s.out == d).any(|s| (-2..=2).any(|k| shut(self.w.get(s.at(k, G + 1, 0)))))).collect();
        for i in &mut can {
            i.score += self.r.f() * 0.4 - if taken.contains(&i.s.out) { 0.6 } else { 0.0 };
        }
        can.into_iter().max_by(|a, b| a.score.total_cmp(&b.score))
    }

    /// По обе стороны проёма шириной wide стена во всю высоту двери: створка не повиснет рядом с дырой.
    fn framed(&self, s: Spot, y: i32, wide: i32) -> bool {
        [-1, wide].iter().all(|&k| (y..y + 2).all(|y| { let b = self.w.get(s.at(k, y, 0)); b.solid() && !b.door() && !b.rail() }))
    }

    /// С чердака есть спуск в дом: проём над маршем или стремянка.
    fn way_down(&self, i: Cell) -> bool {
        let (mut seen, mut q) = (Set::default(), vec![i]);
        while let Some(c) = q.pop() {
            if seen.len() > 260 || !seen.insert(c) {
                continue;
            }
            if self.w.rung(c) || self.w.get([c[0], c[1] - 1, c[2]]) == B::Stair {
                return true;
            }
            for s in SIDES {
                q.extend([0, -1].map(|h| [c[0] + s.0, c[1] + h, c[2] + s.1]).into_iter().filter(|&n| self.w.stand(n) || self.w.rung(n)));
            }
        }
        false
    }

    /// Лестница уже стоит у стены: с неё можно прорезать дверь в комнату этажа.
    fn landings(&self, p: &Place) -> Vec<Idea> {
        let mut can = vec![];
        let (r, get) = (p.r, |c: Cell| self.w.get(c));
        let line = (r.x0..=r.x1).flat_map(|x| [(x, r.z0, SIDES[0]), (x, r.z1, SIDES[1])]).chain((r.z0..=r.z1).flat_map(|z| [(r.x0, z, SIDES[2]), (r.x1, z, SIDES[3])]));
        for (x, z, out) in line {
            let s = Spot { x, z, out };
            if p.kind == Kind::Village || get(s.at(0, G + 2, 1)) != B::Ladder {
                continue;
            }
            for y in (1..p.floors).map(|f| G + 1 + f * FLOOR) {
                let i = s.at(0, y, -1);
                if get(s.at(0, y, 1)) == B::Ladder && self.role_at(i) != Some(Role::Bath) && self.w.stand(i) && get(i) == B::Air && (0..2).all(|h| masonry(get(s.at(0, y + h, 0)))) && self.framed(s, y, 1) {
                    can.push(Idea { s, lift: 0, y, score: 0.0 });
                }
            }
        }
        can
    }

    /// Строит вход.
    fn open_way(&mut self, w: Way, i: Idea, p: &Place) {
        let s = i.s;
        let mut set = |c: Cell, b: B| self.w.put(c[0], c[1], c[2], b);
        match w {
            Way::Back | Way::Side => {
                let y = G + 1 + i.lift;
                let wall = self.w.get(s.at(0, G + 1, 0));
                let wood = matches!(wall, B::Wood | B::WoodD | B::Log);
                let lock = match self.r.f() {
                    f if f < 0.3 => B::Locked,
                    f if f < 0.4 => B::Boards,
                    _ => B::Door,
                };
                let mut set = |c: Cell, b: B| self.w.put(c[0], c[1], c[2], b);
                (0..2).for_each(|h| set(s.at(0, y + h, 0), lock));
                set(s.at(0, y, -1), B::Air);
                let step = if wood { B::WoodD } else { B::Concrete };
                match i.lift {
                    0 => set(s.at(0, G, 1), if wood { B::WoodD } else { B::Granite }),
                    1 => set(s.at(0, G + 1, 1), step),
                    _ => {
                        (1..=2).for_each(|h| set(s.at(0, G + h, 1), step));
                        set(s.at(i.y, G + 1, 1), B::Stair);
                    }
                }
                // Козырёк: по нему вход видно издалека. Под карнизом и балконом он не нужен.
                let c = s.at(0, y + 2, 1);
                if (c[1]..c[1] + 8).all(|y| self.w.get([c[0], y, c[2]]) == B::Air) {
                    self.w.put(c[0], c[1], c[2], if wood { B::WoodD } else { B::Metal });
                }
                // Над дверью стена, а не полоска стекла.
                if self.w.get(s.at(0, y + 2, 0)) == B::Glass {
                    let c = s.at(0, y + 2, 0);
                    self.w.put(c[0], c[1], c[2], if wall == B::Glass { B::Concrete } else { wall });
                }
            }
            Way::Breach => {
                (0..2).for_each(|h| set(s.at(0, G + 1 + h, 0), B::Air));
                set(s.at(0, G, 1), B::Gravel);
                // Рваный край и обломки стены снаружи.
                let t = if self.r.chance(0.5) { 1 } else { -1 };
                if masonry(self.w.get(s.at(t, G + 2, 0))) && self.w.get(s.at(t, G + 2, -1)) == B::Air {
                    let c = s.at(t, G + 2, 0);
                    self.w.put(c[0], c[1], c[2], B::Air);
                }
                for c in [s.at(t, G, 1), s.at(-t, G, 1)] {
                    if matches!(self.w.get(c), B::Grass | B::Dirt | B::Walk | B::Asphalt) {
                        self.w.put(c[0], c[1], c[2], B::Gravel);
                    }
                }
                let heap = s.at(t, G + 1, 1);
                if self.w.stand(heap) && self.w.get(heap) == B::Air && (0..2).all(|k| self.w.stand(s.at(t * k, G + 1, 2))) {
                    self.w.put(heap[0], heap[1], heap[2], B::Gravel);
                }
            }
            Way::Cellar | Way::Pit => {
                let n = if w == Way::Cellar { 4 } else { 3 };
                for k in 0..n {
                    let deep = n - k;
                    (0..deep).for_each(|h| set(s.at(-k * i.y, G - h, 1), B::Air));
                    set(s.at(-k * i.y, G - deep, 1), if k == 0 { B::Concrete } else { B::Stair });
                }
                if w == Way::Cellar {
                    let lock = if self.r.chance(0.35) { B::Locked } else { B::Door };
                    (0..2).for_each(|h| set(s.at(0, G - 3 + h, 0), lock));
                } else {
                    (0..2).for_each(|h| set(s.at(0, G - 2 + h, 0), B::Air));
                    set(s.at(0, G - 3, -1), B::WoodD);
                }
            }
            Way::Ladder => {
                (G + 1..=i.y).for_each(|y| set(s.at(0, y, 1), B::Ladder));
                if i.lift > 0 {
                    // Лаз в парапете.
                    set(s.at(0, i.y, 0), B::Air);
                }
            }
            Way::Landing => {
                (0..2).for_each(|h| set(s.at(0, i.y + h, 0), B::Door));
                let c = s.at(0, i.y + 2, 0);
                if self.w.get(c) == B::Glass {
                    self.w.put(c[0], c[1], c[2], B::Metal);
                }
            }
            Way::Dock => {
                for k in -1..=2 {
                    for n in 1..=2 {
                        set(s.at(k, G + 1, n), B::Concrete);
                        set(s.at(k, G + 5, n), B::Metal);
                    }
                }
                [-2, 3].into_iter().for_each(|k| set(s.at(k, G + 1, 1), B::Stair));
                for k in 0..2 {
                    (0..2).for_each(|h| set(s.at(k, G + 2 + h, 0), B::Door));
                    set(s.at(k, G + 4, 0), B::Metal);
                }
                let c = s.at(self.r.pick(&[-1, 2]), G + 2, 2);
                self.w.put(c[0], c[1], c[2], B::Crate);
                self.boxes.push((c, p.kind, Theme::Plain));
            }
            Way::Attic => {
                (G + 1..=i.y).for_each(|y| set(s.at(0, y, 1), B::Ladder));
                (0..2).for_each(|h| set(s.at(0, i.y + h, 0), B::Door));
            }
        }
    }
}
