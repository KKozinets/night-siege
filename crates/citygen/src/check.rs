//! Валидатор города: до всего ли, что задумано доступным, можно добраться от старта.
//! Проходит город дважды: телом улья (граф `Nav`: шаги на один блок, двери любые) и человеком. Человек умеет больше:
//! вскрывает замки, снимает доски, бьёт окна, лазает по `B::Ladder`, плавает, запрыгивает на блок, спрыгивает на этаж ниже.
//! Правила движения и руки повторяют `sim::player` и `sim::hands`. Прыжки через провалы не считаются: на них нельзя рассчитывать.
use crate::*;
use std::fmt;
use world::*;

/// Спрыгнуть почти без ушиба можно на один этаж: дальше путём это не считается.
const DROP: i32 = FLOOR;
/// А чтобы выбраться, человек прыгнет и с крыши в два этажа: половина здоровья, но живой.
const HURT: i32 = 2 * FLOOR + 1;
/// Дальность руки и высота глаз стоя и сидя, как в `sim`.
const HAND: f32 = 3.0;
const EYES: [f32; 2] = [1.62, 1.05];
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// Сколько примеров каждой беды печатает отчёт.
const SHOWN: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Why {
    /// На месте ящика уже другой блок.
    Stale,
    /// Рядом с ящиком негде встать.
    Buried,
    /// Встать можно, но к этому месту нет пути.
    Cut,
    /// Подойти можно, но ящик загорожен от руки.
    Hidden,
}
impl Why {
    fn text(self) -> &'static str {
        match self {
            Why::Stale => "ящик затёрт другим блоком",
            Why::Buried => "рядом негде встать",
            Why::Cut => "нет пути",
            Why::Hidden => "загорожен, рукой не достать",
        }
    }
}

/// Место, до которого не добраться: где, почему и в каком здании.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Miss {
    pub at: Cell,
    pub why: Why,
    pub place: Option<usize>,
}

/// Сколько было и что потеряно.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub all: usize,
    pub lost: Vec<Miss>,
}

/// Отчёт о городе. Пустые списки значат, что всё в порядке.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Ящики, которые человек может обыскать.
    pub boxes: Tally,
    /// Ящики, к которым не подойти вплотную: достать можно только через угол.
    pub cramped: Tally,
    /// Клетки пола в зданиях, выше земли.
    pub rooms: Tally,
    /// Клетки подвалов, погребов и колодцев.
    pub cellars: Tally,
    /// Входные двери квартир: к двери можно подойти и войти за неё.
    pub flats: Tally,
    /// Клетки, откуда человек уже не вернётся к старту. Кроны деревьев не считаются.
    pub traps: Tally,
    /// Мосты, ворота, гнёзда, машина: туда улей обязан дойти ногами.
    pub posts: Tally,
    /// Всё для побега на самолёте: вещи, самолёт, хлам на полосе, доски, генератор, проёмы. Дойти можно, не ломая ни одной двери.
    pub plane: Tally,
    /// Квартиры с одинаковыми номерами в одном здании: здание и номер.
    pub repeats: Vec<(usize, u32)>,
    /// Проёмы, которые откроет только взрывчатка. Потерян тот, за которым ничего нет.
    pub sealed: Tally,
    /// Ящики, записанные дважды.
    pub twins: Vec<Cell>,
    /// Мебель, которую обыскивают, но в списке ящиков её нет.
    pub orphans: Vec<Cell>,
    /// Записки не в ящике.
    pub stray_notes: Vec<Cell>,
    /// Записки о месте, до которого не добраться.
    pub false_notes: Vec<Cell>,
    /// Куда улей не дойдёт ногами: комнаты и подвалы. Это не ошибка для погребов и колодцев с лестницей.
    pub hive_rooms: Tally,
    pub hive_cellars: Tally,
    names: Vec<String>,
}

impl Report {
    /// Всё задуманное доступным доступно человеку, номера и записки верны.
    pub fn ok(&self) -> bool {
        [&self.boxes, &self.cramped, &self.rooms, &self.cellars, &self.flats, &self.traps, &self.posts, &self.plane, &self.hive_rooms, &self.sealed].iter().all(|t| t.lost.is_empty())
            && self.repeats.is_empty()
            && [&self.twins, &self.orphans, &self.stray_notes, &self.false_notes].iter().all(|v| v.is_empty())
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let list = [
            ("ящики", &self.boxes),
            ("ящики без подхода", &self.cramped),
            ("комнаты", &self.rooms),
            ("подвалы", &self.cellars),
            ("квартиры", &self.flats),
            ("ловушки", &self.traps),
            ("мосты и ворота", &self.posts),
            ("самолёт", &self.plane),
            ("улью: комнаты", &self.hive_rooms),
            ("запечатано", &self.sealed),
        ];
        for (what, t) in list {
            writeln!(f, "  {what}: всего {}, недоступно {}", t.all, t.lost.len())?;
            // Примеры из разных зданий: соседние клетки одной комнаты ничего не добавляют.
            let (mut shown, mut last) = (0, None);
            for m in &t.lost {
                if shown < SHOWN && last != Some((m.place, m.why)) {
                    last = Some((m.place, m.why));
                    shown += 1;
                    writeln!(f, "    {:?} {}: {}", m.at, m.why.text(), m.place.map_or("вне зданий", |p| &self.names[p]))?;
                }
            }
        }
        // Погреба и колодцы с лестницей улью недоступны по замыслу.
        writeln!(f, "  улью: подвалы: всего {}, только по лестнице {}", self.hive_cellars.all, self.hive_cellars.lost.len())?;
        for (what, v) in [("ящики записаны дважды", &self.twins), ("мебель не в списке ящиков", &self.orphans), ("записки не в ящике", &self.stray_notes), ("записки о недоступном", &self.false_notes)] {
            if !v.is_empty() {
                writeln!(f, "  {what}: {} например {:?}", v.len(), &v[..v.len().min(SHOWN)])?;
            }
        }
        if !self.repeats.is_empty() {
            writeln!(f, "  номера квартир повторяются: {}, например {:?}", self.repeats.len(), &self.repeats[..self.repeats.len().min(SHOWN)])?;
        }
        Ok(())
    }
}

/// Куда человек доберётся: клетки ног. `true` в here — был, в back — отсюда можно вернуться к старту.
struct Walker<'a> {
    w: &'a World,
    here: Vec<bool>,
    back: Vec<bool>,
    order: Vec<u32>,
}

fn cell_of(i: usize) -> Cell {
    let (i, y) = (i as i32 / NY, i as i32 % NY);
    [i % NX, y, i / NX]
}

impl<'a> Walker<'a> {
    fn new(w: &'a World, start: Cell) -> Self {
        let size = (NX * NY * NZ) as usize;
        let mut s = Walker { w, here: vec![false; size], back: vec![false; size], order: vec![] };
        let start = s.land(start).unwrap_or(start);
        s.here[idx(start)] = true;
        s.order.push(idx(start) as u32);
        let mut k = 0;
        while k < s.order.len() {
            let from = s.order[k];
            k += 1;
            let y = from as i32 % NY;
            s.moves(cell_of(from as usize), &mut |s, to| {
                let i = idx(to);
                if !s.here[i] && y - to[1] <= DROP {
                    s.here[i] = true;
                    s.order.push(i as u32);
                }
            });
        }
        // Кто может вернуться: клетка, из которой есть шаг туда, откуда возвращаются. Обход шёл от старта,
        // поэтому почти всех видно с первого прохода туда и второго обратно, дальше остаются только спуски без подъёма.
        s.back[s.order[0] as usize] = true;
        let mut rest = s.order.clone();
        loop {
            let had = rest.len();
            rest.retain(|&i| {
                let mut home = s.back[i as usize];
                if !home {
                    s.moves(cell_of(i as usize), &mut |s, to| home |= s.back[idx(to)]);
                    s.back[i as usize] = home;
                }
                !home
            });
            if rest.len() == had {
                break;
            }
            rest.reverse();
        }
        s
    }
    /// Блок пропускает человека, если нужно, после взлома или удара.
    fn opens(&self, c: Cell) -> bool {
        inside(c) && {
            let b = self.w.get(c);
            !b.solid() || b.door() || b.sealed() || matches!(b, B::Planks | B::Glass | B::Prop)
        }
    }
    fn fits(&self, c: Cell) -> bool {
        self.opens(c) && self.opens([c[0], c[1] + 1, c[2]])
    }
    fn rung(&self, c: Cell) -> bool {
        self.w.get(c) == B::Ladder || self.w.get([c[0], c[1] - 1, c[2]]) == B::Ladder
    }
    /// Здесь человек держится: на твёрдом, на лестнице или на воде.
    fn holds(&self, c: Cell) -> bool {
        self.w.get([c[0], c[1] - 1, c[2]]).solid() || self.rung(c) || self.w.get(c) == B::Water
    }
    /// Где окажется тот, кто шагнул в клетку c: на месте или ниже после падения.
    fn land(&self, c: Cell) -> Option<Cell> {
        (0..=HURT).map(|k| [c[0], c[1] - k, c[2]]).take_while(|n| self.opens(*n)).find(|n| self.holds(*n))
    }
    fn moves(&mut self, c: Cell, go: &mut impl FnMut(&mut Self, Cell)) {
        let up = |c: Cell, k: i32| [c[0], c[1] + k, c[2]];
        for (x, z) in SIDES {
            let n = [c[0] + x, c[1], c[2] + z];
            if self.fits(n) {
                if let Some(n) = self.land(n) {
                    go(self, n);
                }
            } else if self.fits(up(n, 1)) && self.opens(up(c, 2)) && self.w.get(n).solid() {
                go(self, up(n, 1));
            }
        }
        let water = self.w.get(c) == B::Water;
        for n in [up(c, 1), up(c, -1)] {
            let swim = water && self.w.get(n) == B::Water;
            let climb = self.rung(c) && self.rung(n);
            if self.fits(n) && (swim || climb) {
                go(self, n);
            }
        }
    }
    /// Стоя в c, человек дотягивается взглядом и рукой до ящика.
    fn grabs(&self, c: Cell, at: Cell) -> bool {
        let tall = self.w.get([at[0], at[1] + 1, at[2]]) == self.w.get(at);
        EYES.iter().any(|h| {
            (0..=tall as i32).any(|k| {
                let (o, t) = (mid(c), [at[0], at[1] + k, at[2]]);
                let (o, g) = ([o[0], o[1] + h, o[2]], [t[0] as f32 + 0.5, t[1] as f32 + 0.5, t[2] as f32 + 0.5]);
                let l = dist(o, g).max(1e-3);
                let d = std::array::from_fn(|i| (g[i] - o[i]) / l);
                self.w.ray(o, d, HAND, B::grab).is_some_and(|hit| hit.0 == t)
            })
        })
    }
    fn box_state(&self, at: Cell) -> Option<Why> {
        if !self.w.get(at).loot() {
            return Some(Why::Stale);
        }
        let (mut stand, mut near) = (false, false);
        // Сначала вплотную: так почти всегда и сразу находится.
        for r in 1..=2i32 {
            for x in -r..=r {
                for z in -r..=r {
                    if x.abs().max(z.abs()) != r {
                        continue;
                    }
                    for y in [0, -1, 1, -2] {
                        let c = [at[0] + x, at[1] + y, at[2] + z];
                        if !inside(c) || !self.fits(c) || !self.holds(c) {
                            continue;
                        }
                        let sees = self.grabs(c, at);
                        stand |= sees;
                        if self.here[idx(c)] {
                            near = true;
                            if sees {
                                return None;
                            }
                        }
                    }
                }
            }
        }
        Some(if stand { Why::Cut } else if near { Why::Hidden } else { Why::Buried })
    }
}

/// Место в кроне дерева или в просвете под ней. Листва держит человека, поэтому с крыши можно сойти на дерево
/// и провалиться между ветвями на клетку, откуда не шагнуть. К городу это не относится.
fn crown(w: &World, c: Cell) -> bool {
    let leaf = |c: Cell| matches!(w.get(c), B::Leaves | B::Pine);
    leaf([c[0], c[1] - 1, c[2]]) || SIDES.iter().any(|(x, z)| (0..=2).any(|y| leaf([c[0] + x, c[1] + y, c[2] + z])))
}

/// Места, куда человек залезет, а тела улья не достанут: крыши без лестницы, уступы. Клетка и сколько там места.
/// Окна считаются выбитыми, если их убрать из мира и графа до вызова: человек сам открывает этим путём дорогу телам.
pub fn havens(c: &City, nav: &Nav) -> Vec<(Cell, usize)> {
    let w = &c.w;
    let man = Walker::new(w, c.start);
    let hive = nav.snap(c.start).map_or(vec![FAR; nav.cells.len()], |n| nav.field(n, FAR - 1));
    // Рука тела достаёт на соседнюю клетку и на два блока вверх.
    let near = |c: Cell| (-1..=1).any(|x| (-1..=1).any(|z| (-2..=1).any(|y| nav.at([c[0] + x, c[1] + y, c[2] + z]).is_some_and(|n| hive[n as usize] != FAR))));
    let free: Set<Cell> = man.order.iter().map(|&i| cell_of(i as usize)).filter(|&c| w.get([c[0], c[1] - 1, c[2]]).solid() && w.get(c) != B::Water && !crown(w, c) && !near(c)).collect();
    let mut left = free.clone();
    let mut out = vec![];
    let mut all: Vec<Cell> = free.iter().copied().collect();
    all.sort_unstable();
    for c in all {
        if !left.remove(&c) {
            continue;
        }
        let (mut q, mut n) = (vec![c], 0);
        while let Some(c) = q.pop() {
            n += 1;
            for (x, z) in SIDES {
                for y in -1..=1 {
                    let m = [c[0] + x, c[1] + y, c[2] + z];
                    if left.remove(&m) {
                        q.push(m);
                    }
                }
            }
        }
        out.push((c, n));
    }
    out.sort_by_key(|h| std::cmp::Reverse(h.1));
    out
}

/// Замкнутая комната, где стоит эта клетка: из неё не выйти ни в одну дверь. None — отсюда есть выход.
fn behind_wall(w: &World, from: Cell) -> Option<Vec<Cell>> {
    let (mut v, mut k) = (vec![from], 0);
    while k < v.len() {
        let c = v[k];
        k += 1;
        for (x, z) in SIDES {
            let n = [c[0] + x, c[1], c[2] + z];
            if w.stand(n) && !v.contains(&n) {
                v.push(n);
            }
        }
        if v.len() > 60 {
            return None;
        }
    }
    w.stand(from).then_some(v)
}

/// Проверка готового города. nav — граф тел этого же мира.
pub fn check(c: &City, nav: &Nav) -> Report {
    let w = &c.w;
    let man = Walker::new(w, c.start);
    let hive = nav.snap(c.start).map_or(vec![FAR; nav.cells.len()], |n| nav.field(n, FAR - 1));
    // Здание каждого столбца; если перекрываются, верно первое, как в place_at.
    let mut plan = vec![u32::MAX; (NX * NZ) as usize];
    for (i, p) in c.places.iter().enumerate().rev() {
        for z in p.r.z0.max(0)..=p.r.z1.min(NZ - 1) {
            for x in p.r.x0.max(0)..=p.r.x1.min(NX - 1) {
                plan[(z * NX + x) as usize] = i as u32;
            }
        }
    }
    let place = |c: Cell| Some(plan[(c[2] * NX + c[0]) as usize]).filter(|p| *p != u32::MAX).map(|p| p as usize);
    let mut r = Report { names: c.places.iter().map(|p| p.name.clone()).collect(), ..Default::default() };

    // Ящики.
    r.boxes.all = c.boxes.len();
    r.cramped.all = c.boxes.len();
    let mut known = Set::default();
    for &(at, ..) in &c.boxes {
        if !known.insert(at) {
            r.twins.push(at);
        }
        if let Some(why) = man.box_state(at) {
            r.boxes.lost.push(Miss { at, why, place: place(at) });
        }
        if !SIDES.iter().any(|(x, z)| [0, -1].iter().any(|y| nav.at([at[0] + x, at[1] + y, at[2] + z]).is_some())) {
            r.cramped.lost.push(Miss { at, why: Why::Buried, place: place(at) });
        }
    }
    let lost: Set<Cell> = r.boxes.lost.iter().map(|m| m.at).collect();
    for (at, b) in w.blocks() {
        if b.loot() {
            // Высокая мебель занимает две клетки, вещи в нижней.
            if !known.contains(&at) && !known.contains(&[at[0], at[1] - 1, at[2]]) && !c.at_car(at) {
                r.orphans.push(at);
            }
        }
    }

    // Запечатанные комнаты: человек входит туда со взрывчаткой, улей не входит вовсе.
    let mut vault: Set<Cell> = Set::default();
    r.sealed.all = c.sealed.len();
    for &d in &c.sealed {
        let rooms = SIDES.map(|(x, z)| behind_wall(w, [d[0] + x, d[1], d[2] + z]));
        match rooms.into_iter().flatten().min_by_key(|v| v.len()) {
            Some(v) if w.get(d).sealed() => vault.extend(v),
            _ => r.sealed.lost.push(Miss { at: d, why: Why::Stale, place: place(d) }),
        }
    }

    // Комнаты и подвалы.
    // Бетон и гранит здесь не стена: из них полы гаражей, цехов и проездов.
    let masonry = |c: Cell| Some(w.get([c[0], c[1] - 1, c[2]])).is_some_and(|b| crate::stories::outer_wall(b) && !matches!(b, B::Concrete | B::Granite));
    for (i, &at) in nav.cells.iter().enumerate() {
        let p = place(at);
        let low = at[1] <= G - 2;
        // Частный дом бывает на цоколе: пол в нём на блок выше.
        let story = (at[1] - G - 1) % FLOOR == 0 || (at[1] - G - 1) % FLOOR == 1 && w.get([at[0], at[1] - 1, at[2]]).floor();
        let room = p.is_some_and(|p| at[1] > G && story && (at[1] - G - 1) / FLOOR < c.places[p].floors)
            // Без потолка это не комната, а крыша или карниз соседнего дома.
            && (at[1] + 2..NY).any(|y| w.get([at[0], y, at[2]]) != B::Air)
            // И козырёк крыльца под свесом тоже.
            && (w.get([at[0], at[1] - 1, at[2]]) != B::Metal || w.get([at[0], at[1] - 2, at[2]]) != B::Air)
            // И верх чужого эркера в срезанном углу дома, под балконом соседа: стоят на стене, а пола рядом нет.
            && !(masonry(at) && SIDES.iter().map(|(x, z)| [at[0] + x, at[1], at[2] + z]).all(|n| masonry(n) || !w.get([n[0], n[1] - 1, n[2]]).solid()));
        if !low && !room {
            continue;
        }
        let (a, b) = if low { (&mut r.cellars, &mut r.hive_cellars) } else { (&mut r.rooms, &mut r.hive_rooms) };
        a.all += 1;
        b.all += 1;
        let miss = Miss { at, why: Why::Cut, place: p };
        if !man.here[idx(at)] {
            a.lost.push(miss);
        }
        if hive[i] == FAR && !vault.contains(&at) {
            b.lost.push(miss);
        }
    }

    // Квартиры и их номера.
    let mut doors: Vec<(Cell, u32)> = c.flats.iter().map(|(c, n)| (*c, *n)).collect();
    doors.sort_unstable();
    let mut seen = Set::default();
    r.flats.all = doors.len();
    for (at, n) in doors {
        let p = place(at);
        if let Some(p) = p
            && !seen.insert((p, n)) {
                r.repeats.push((p, n));
            }
        let ways = |a: (i32, i32)| [1, -1].iter().all(|k| man.here[idx([at[0] + a.0 * k, at[1], at[2] + a.1 * k])]);
        if !w.get(at).door() {
            r.flats.lost.push(Miss { at, why: Why::Stale, place: p });
        } else if !man.here[idx(at)] || !(ways((1, 0)) || ways((0, 1))) {
            r.flats.lost.push(Miss { at, why: Why::Cut, place: p });
        }
    }

    // Откуда не выбраться.
    r.traps.all = man.order.len();
    r.traps.lost = man.order.iter().filter(|i| !man.back[**i as usize]).map(|&i| cell_of(i as usize)).filter(|&c| !crown(w, c)).map(|at| Miss { at, why: Why::Cut, place: place(at) }).collect();

    // Места, которые улей и правила называют напрямую.
    let posts: Vec<Cell> = c.bridges.iter().chain(&c.gates).chain(&c.nests).chain([&c.start, &c.car]).copied().collect();
    r.posts.all = posts.len();
    r.posts.lost = posts.into_iter().filter(|&at| nav.snap(at).is_none_or(|n| hive[n as usize] == FAR)).map(|at| Miss { at, why: Why::Cut, place: place(at) }).collect();

    // Самолёт: до всего нужного человек дойдёт с улицы, не ломая дверей. Дверь своей квартиры бывает заперта: её он откроет изнутри.
    let shut = |n: u32| matches!(w.get(nav.cells[n as usize]), B::Locked | B::Boards | B::Planks | B::Glass | B::Grate);
    let mut open = vec![false; nav.cells.len()];
    let mut order: Vec<u32> = nav.at(c.field.stand).into_iter().collect();
    order.iter().for_each(|&n| open[n as usize] = true);
    let mut k = 0;
    while k < order.len() {
        for n in nav.near[order[k] as usize] {
            if n != NONE && !open[n as usize] && !shut(n) {
                open[n as usize] = true;
                order.push(n);
            }
        }
        k += 1;
    }
    let f = &c.field;
    let on = |at: Cell| nav.at(at).is_some_and(|n| open[n as usize]) && man.here[idx(at)] && man.back[idx(at)];
    // Рядом с прямоугольником на земле есть где встать.
    let beside = |r: Rect| (r.x0 - 1..=r.x1 + 1).any(|x| (r.z0 - 1..=r.z1 + 1).any(|z| !r.has(x, z) && on([x, G + 1, z])));
    let mut need = |at: Cell, ok: bool, why: Why| {
        r.plane.all += 1;
        if !ok {
            r.plane.lost.push(Miss { at, why, place: place(at) });
        }
    };
    for x in &f.relics {
        need(x.at, on(x.at), Why::Cut);
    }
    for at in [f.stand, f.planks].into_iter().chain(f.gaps.iter().flatten().copied()) {
        need(at, on(at), Why::Cut);
    }
    for j in &f.junk {
        need([j.r.x0, G + 1, j.r.z0], beside(j.r), Why::Buried);
    }
    for g in &f.gen_set {
        need(*g, beside(Rect::new(g[0], g[2], g[0], g[2])), Why::Buried);
    }
    // Каждая вещь лежит в городе хотя бы в двух местах, в части только запасная канистра; хлама хватает, чтобы полосу было что расчищать.
    for n in [Need::Magneto, Need::Battery, Need::Fuel] {
        let of = |army: bool| f.relics.iter().filter(|x| x.need == n && army == (x.room == Room::Hangar)).count();
        need(f.stand, of(false) >= 2 && of(true) == usize::from(n == Need::Fuel), Why::Stale);
    }
    need(f.stand, f.junk.len() >= 10 && f.gaps.len() == 2, Why::Stale);

    // Записки.
    let mut notes: Vec<(Cell, Option<Cell>)> = c.notes.iter().map(|(k, v)| (*k, v.1)).collect();
    notes.sort_unstable();
    for (at, about) in notes {
        if !known.contains(&at) || !w.get(at).loot() {
            r.stray_notes.push(at);
        }
        let real = |a: Cell| if known.contains(&a) { !lost.contains(&a) } else { man.here[idx(a)] };
        if about.is_some_and(|a| !real(a)) {
            r.false_notes.push(at);
        }
    }
    r
}
