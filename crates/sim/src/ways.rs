//! Способы войти: замки, железные двери, подпёртые двери, окна, стены, верёвка с крыши. Время, шум и инструмент каждого — в data/ways.ron.
//! Доски на дверях и окнах — в shelter.rs, взрывчатка — в bombs.rs.
use crate::*;

/// Преграда перед игроком. Что против неё помогает, записано в data/ways.ron.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Gate {
    /// Запертая деревянная дверь.
    Lock,
    /// Запертая железная.
    Steel,
    /// Дверь подпёрта шкафом: снаружи и со стороны шкафа.
    Prop,
    Shove,
    /// Окно, которое открывается ручкой: изнутри любое, снаружи незапертое.
    Latch,
    /// Закрытое окно снаружи.
    Pane,
    /// Окно за решёткой.
    Bars,
    /// Перегородка и дощатая стена.
    Partition,
    Planking,
    /// Запертая дверь со стороны хозяев: замок открывают рукой.
    Bolt,
}
/// Чем открывают.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum By {
    Hands,
    Key,
    Tool(Item),
}

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Шаги до клетки, которая открылась уже в партии: по ним сверка узнаёт, что в целом городе сюда было не попасть.
pub(crate) const LATE: u16 = FAR - 1;

/// После взрыва и пролома клетки, куда раньше было не попасть, становятся частью города: туда дойдут и тела.
/// links — шаги от старта, base — сколько клеток было у графа при постройке.
pub fn relink(nav: &Nav, links: &mut [u16]) {
    let mut q: Vec<u32> = (nav.base() as u32..nav.cells.len() as u32).filter(|&n| links[n as usize] != FAR).collect();
    while let Some(n) = q.pop() {
        for m in nav.near[n as usize].into_iter().filter(|&m| m != NONE) {
            if links[m as usize] == FAR {
                links[m as usize] = LATE;
                q.push(m);
            }
        }
    }
}

impl Game {
    /// Преграда, на которую смотрит игрок: её нижняя клетка и вид.
    pub fn gate(&self, k: usize) -> Option<(Cell, Gate)> {
        let me = &self.players[k];
        if let Some((c, b)) = self.target(k) {
            match b {
                B::Locked | B::SteelLocked => {
                    let at = self.door_base(c);
                    let gate = if self.within(k, at) { Gate::Bolt } else if b == B::Locked { Gate::Lock } else { Gate::Steel };
                    return Some((at, gate));
                }
                B::Prop => {
                    let at = self.prop_base(c);
                    if self.parked(at) {
                        return None;
                    }
                    return Some((at, if self.before_prop(k, at) { Gate::Prop } else { Gate::Shove }));
                }
                B::Grate => return Some((self.grate(c)[0], Gate::Bars)),
                b if b.partition() => {
                    let at = [c[0], cell(me.p)[1], c[2]];
                    let gate = if b.planking() { Gate::Planking } else { Gate::Partition };
                    // Пробивают проход в рост, поэтому выше и ниже должна быть такая же стена.
                    let fits = (0..2).all(|h| { let b = self.c.w.get([at[0], at[1] + h, at[2]]); b.partition() || b == B::Air }) && (at[1]..at[1] + 2).contains(&c[1]);
                    return (fits && !self.ways(k, at, gate).is_empty()).then_some((at, gate));
                }
                _ => {}
            }
        }
        let at = self.window_at(k).filter(|&at| self.c.w.get(at) == B::Glass)?;
        Some((at, if self.framed(at) && (self.indoors(k) || self.unlatched(at)) { Gate::Latch } else { Gate::Pane }))
    }
    /// Способы, которые сейчас доступны игроку против этой преграды, номера в `rules.ways.list`.
    pub fn ways(&self, k: usize, at: Cell, gate: Gate) -> Vec<usize> {
        let me = &self.players[k];
        let wall = matches!(gate, Gate::Partition | Gate::Planking);
        let can = |by: By| match by {
            By::Hands => true,
            By::Key => me.keys.contains(&at),
            By::Tool(i) => if wall { me.weapon == Some(i) } else { me.has(i) > 0 },
        };
        (0..self.rules.ways.list.len()).filter(|&n| { let w = &self.rules.ways.list[n]; w.gates.contains(&gate) && can(w.by) }).collect()
    }
    /// Каким из них игрок откроет: тем, что выбрал сам, иначе первым по списку.
    pub fn way(&self, k: usize, all: &[usize]) -> Option<usize> {
        let picked = self.players[k].way.map(usize::from);
        all.iter().copied().find(|n| Some(*n) == picked).or(all.first().copied())
    }
    fn next_way(&self, k: usize, all: &[usize]) -> Option<usize> {
        let at = all.iter().position(|n| Some(*n) == self.way(k, all))?;
        (all.len() > 1).then(|| all[(at + 1) % all.len()])
    }
    /// Взяться за следующий способ.
    pub(crate) fn switch(&mut self, k: usize) {
        if let Some((at, gate)) = self.gate(k)
            && let Some(n) = self.next_way(k, &self.ways(k, at, gate))
        {
            self.players[k].way = Some(n as u8);
            self.players[k].act = None;
        }
    }
    pub(crate) fn gate_hint(&self, k: usize) -> Option<String> {
        let (at, gate) = self.gate(k)?;
        let all = self.ways(k, at, gate);
        let door = |what: &str| self.c.flats.get(&at).map_or(what.to_string(), |n| format!("Квартира {n}, {}", what.to_lowercase()));
        let head = match gate {
            Gate::Lock => self.c.flats.get(&at).map_or("Дверь заперта".into(), |n| format!("Квартира {n} заперта")),
            Gate::Steel if all.is_empty() => {
                // Ключи бывают от квартир и от армейской оружейной. От оружейной в полиции ключа в городе нет, и искать его не посылаем.
                let need = if self.c.flats.contains_key(&at) || self.c.field.armory.contains(&at) { "Нужен ключ или отмычка" } else { "Нужна отмычка" };
                return Some(format!("{}. {need}, иначе только взрывчатка", door("Железная дверь на замке")));
            }
            Gate::Bolt => "Дверь заперта на замок".into(),
            Gate::Bars if all.is_empty() => return Some("Окно за решёткой. Нужна монтировка или кувалда".into()),
            Gate::Bars => "Окно за решёткой".into(),
            Gate::Steel => door("Железная дверь на замке"),
            Gate::Prop => "Дверь изнутри подпёрта шкафом".into(),
            _ => String::new(),
        };
        // Стекло голыми руками только разбить: об этом скажет подсказка окна.
        let now = &self.rules.ways.list[self.way(k, &all)?];
        let mut s = if head.is_empty() { String::new() } else { format!("{head}. ") };
        s += &format!("Держите E: {}{}", now.how, if now.noise > 10.0 { ", будет шумно" } else { "" });
        if let Some(n) = self.next_way(k, &all) {
            s += &format!(".  X: другой способ: {}", self.rules.ways.list[n].how);
        } else if gate == Gate::Pane {
            s += ".  Удар: разбить окно, будет шумно";
        }
        if matches!(gate, Gate::Latch | Gate::Pane) && self.players[k].has(Item::Boards) > 0 {
            s += ".  B: заколотить";
        }
        Some(s)
    }
    /// Способ сработал.
    pub(crate) fn passed(&mut self, k: usize, at: Cell, n: usize) {
        let w = self.rules.ways.list[n].clone();
        let b = self.c.w.get(at);
        if let By::Tool(tool) = w.by {
            if self.rules.item(tool).uses > 0 {
                self.spend(k, tool);
            } else if w.breaks > 0.0 && self.rng.chance(w.breaks) {
                // Инструмент иногда ломается, но замок уже открыт.
                self.players[k].take(tool, self.time);
                let name = self.rules.item(tool).name.clone();
                self.say(k, format!("{name} сломалась, но замок открыт"));
            }
        }
        if !w.knock {
            self.noise(mid(at), w.sound, w.noise);
        }
        match b {
            b if b.locked() => {
                self.boards.remove(&at);
                self.c.w.set_door(at, if w.open { b.opened() } else { b.closed() });
                if w.open {
                    self.horde.traces.doors.push(at);
                }
                self.fx.push((if w.open { Fx::Boards } else { Fx::Door }, mid(at)));
            }
            B::Prop => self.prop_aside(k, at),
            B::Grate => {
                self.unbar(at);
                self.horde.traces.leave(Clue::Breach, at, self.time);
                self.fx.push((Fx::Clang, mid(at)));
            }
            B::Glass if w.by == By::Hands => self.swing_sash(at, true),
            B::Glass => {
                self.break_pane(at);
                self.fx.push((Fx::Boards, mid(at)));
            }
            _ => {
                for h in 0..2 {
                    let c = [at[0], at[1] + h, at[2]];
                    if self.c.w.get(c).partition() {
                        self.c.w.set(c, B::Air);
                    }
                }
                self.passage(&[at]);
                self.horde.traces.leave(Clue::Breach, at, self.time);
                self.fx.push((Fx::Boards, mid(at)));
            }
        }
    }
    /// На месте блока теперь проход: его увидят и человек, и улей.
    pub(crate) fn passage(&mut self, at: &[Cell]) {
        for c in at {
            for _ in self.nav.open(&self.c.w, *c) {
                self.links.push(1);
            }
        }
        relink(&self.nav, &mut self.links);
        self.horde.new_paths();
    }

    // Окна.

    /// Обычное окно с подоконником. Витрина начинается от пола и не открывается.
    fn framed(&self, at: Cell) -> bool {
        (at[1] - G - 1).rem_euclid(FLOOR) != 0
    }
    /// Хозяева не заперли это окно. Ответ зависит только от города и места.
    pub fn unlatched(&self, at: Cell) -> bool {
        Rng::new(self.setup.seed ^ (idx(at) as u64) << 8).f() < self.rules.ways.loose
    }
    /// Игрок стоит на полу комнаты: до оконной ручки он дотянется.
    fn indoors(&self, k: usize) -> bool {
        let c = cell(self.players[k].p);
        let under = self.c.w.get([c[0], c[1] - 1, c[2]]);
        self.roofed(c) && (under.floor() || matches!(under, B::Burnt | B::Slime | B::Dirt))
    }
    /// Распахнуть или закрыть створку.
    pub(crate) fn swing_sash(&mut self, at: Cell, open: bool) {
        for c in self.panes(at) {
            self.c.w.set(c, if open { B::Sash } else { B::Glass });
        }
        self.windows.insert(at, true);
        if open {
            self.passage(&[at]);
        }
        self.fx.push((Fx::Door, mid(at)));
    }

    /// Игрок стоит за этой дверью со стороны хозяев: в квартире, а не на площадке, или в доме, а не на улице.
    fn within(&self, k: usize, door: Cell) -> bool {
        let p = self.players[k].p;
        let near = |a: Cell, b: Cell| dist(p, mid(a)) < dist(p, mid(b));
        if self.c.flats.contains_key(&door) {
            return self.c.sides(door, |c| self.roofed(c)).is_some_and(|(within, hall)| near(within, hall));
        }
        // У прочих дверей с улицы дом там, где крыша. Будку на крыше запирали от жильцов, она не в счёт.
        door[1] == G + 1
            && SIDES.iter().any(|(x, z)| {
                let (a, b) = ([door[0] + x, door[1], door[2] + z], [door[0] - x, door[1], door[2] - z]);
                self.c.w.stand(a) && self.c.w.stand(b) && self.roofed(a) && !self.roofed(b) && near(a, b)
            })
    }

    // Шкаф у двери.

    fn prop_base(&self, c: Cell) -> Cell {
        let d = [c[0], c[1] - 1, c[2]];
        if self.c.w.get(d) == B::Prop { d } else { c }
    }
    /// Игрок стоит со стороны двери, а не в комнате со шкафом.
    fn before_prop(&self, k: usize, at: Cell) -> bool {
        let p = self.players[k].p;
        SIDES.iter().any(|(x, z)| {
            let d = [at[0] + x, at[1], at[2] + z];
            self.c.w.get(d).door() && dist(p, mid(d)) < dist(p, mid(at))
        })
    }
    /// Здесь можно поставить шкаф: пусто в рост, и никто не стоит.
    fn vacant(&self, c: Cell) -> bool {
        self.c.w.stand(c) && [c, [c[0], c[1] + 1, c[2]]].iter().all(|c| matches!(self.c.w.get(*c), B::Air | B::Mat | B::Puddle)) && !self.blocked(c)
    }
    /// Шкаф перед игроком и клетка за порогом ближней двери, куда его придвинуть.
    pub(crate) fn prop_spot(&self, k: usize) -> Option<(Cell, Cell)> {
        let (c, b) = self.target(k).filter(|t| matches!(t.1, B::Wardrobe | B::Prop))?;
        let low = [c[0], c[1] - 1, c[2]];
        let from = if self.c.w.get(low) == b { low } else { c };
        // Шкаф у двери уже стоит.
        if b == B::Prop && SIDES.iter().any(|(x, z)| self.c.w.get([from[0] + x, from[1], from[2] + z]).door()) {
            return None;
        }
        // Тащат по комнате: от игрока к двери, не через другие двери. Сам шкаф дорогу не загораживает.
        let start = cell(self.players[k].p);
        let (mut seen, mut q, mut n) = (Set::from_iter([start]), vec![(start, 0)], 0);
        while n < q.len() {
            let (c, steps) = q[n];
            n += 1;
            for (x, z) in SIDES {
                let to = [c[0] + x, c[1], c[2] + z];
                if self.c.w.get(to).latched() && c != start && self.vacant(c) {
                    return Some((from, c));
                }
                if steps < self.rules.ways.prop.reach && (to == from || self.c.w.stand(to) && !self.c.w.get(to).door() && self.c.w.get(to) != B::Prop) && seen.insert(to) {
                    q.push((to, steps + 1));
                }
            }
        }
        None
    }
    /// Начать двигать шкаф. true — игрок смотрел на шкаф, и доски тут ни при чём.
    pub(crate) fn begin_prop(&mut self, k: usize) -> bool {
        let Some((from, _)) = self.prop_spot(k) else { return false };
        if self.loot.get(&from).is_some_and(|v| !v.is_empty()) || self.loot.contains_key(&from) && !self.opened.contains(&from) {
            self.say(k, "Шкаф набит вещами, не сдвинуть. Сначала обыщите его");
        } else {
            self.players[k].act = Some(Act { at: from, job: Job::Prop, done: 0.0, need: self.rules.ways.prop.secs });
        }
        true
    }
    /// Шкаф придвинут.
    pub(crate) fn propped(&mut self, k: usize, from: Cell) {
        // Пока двигали, дверь могли открыть или встать в проёме.
        let Some((_, to)) = self.prop_spot(k).filter(|s| s.0 == from) else { return };
        self.shift(from, to);
        self.loot.remove(&from);
    }
    fn shift(&mut self, from: Cell, to: Cell) {
        let hp = self.boards.remove(&from);
        for h in 0..2 {
            let c = [from[0], from[1] + h, from[2]];
            if matches!(self.c.w.get(c), B::Wardrobe | B::Prop) {
                self.c.w.set(c, B::Air);
            }
            self.c.w.set([to[0], to[1] + h, to[2]], B::Prop);
        }
        if let Some(hp) = hp {
            self.boards.insert(to, hp);
        }
        self.passage(&[from]);
        self.fx.push((Fx::Door, mid(to)));
    }
    /// Шкаф в клетке c мешал бы пройти: стоит у двери или делит проход надвое. gone — клетка, которую он освободил.
    fn plugs(&self, c: Cell, gone: Cell) -> bool {
        const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        let free = RING.map(|(x, z)| {
            let n = [c[0] + x, c[1], c[2] + z];
            n == gone || self.c.w.stand(n)
        });
        // Кусок считается, если к нему можно шагнуть прямо, а не наискось.
        let runs = (0..8).filter(|&i| free[i] && !free[(i + 7) % 8]).filter(|&i| (0..8).take_while(|k| free[(i + k) % 8]).any(|k| (i + k) % 2 == 0)).count();
        runs > 1 || SIDES.iter().any(|(x, z)| self.c.w.get([c[0] + x, c[1], c[2] + z]).door())
    }
    /// Шкаф стоит в стороне и никому не мешает: двигать его снова незачем.
    pub(crate) fn parked(&self, c: Cell) -> bool {
        self.c.w.get(c) == B::Prop && !self.plugs(c, c)
    }
    /// Отодвинуть шкаф от двери: туда, где он не загородит проход, лучше к стене. Совсем некуда — он разваливается.
    fn prop_aside(&mut self, k: usize, at: Cell) {
        let wall = |c: Cell| SIDES.iter().filter(|(x, z)| self.c.w.get([c[0] + x, c[1], c[2] + z]).solid()).count();
        let round = |c: Cell| SIDES.map(|(x, z)| [c[0] + x, c[1], c[2] + z]);
        // Обычно хватает клетки рядом, из узкого коридора толкают дальше.
        let (mut all, mut n) = (vec![(at, 0)], 0);
        while n < all.len() {
            let (c, d) = all[n];
            n += 1;
            for to in round(c) {
                if d < 6 && self.c.w.stand(to) && !self.c.w.get(to).door() && !all.iter().any(|a| a.0 == to) {
                    all.push((to, d + 1));
                }
            }
        }
        let best = all.into_iter().filter(|&(c, d)| d > 0 && self.vacant(c) && !self.plugs(c, at)).max_by_key(|&(c, d)| (d <= 2, wall(c), std::cmp::Reverse(d), std::cmp::Reverse(c))).map(|a| a.0);
        match best {
            Some(to) => self.shift(at, to),
            None => {
                self.boards.remove(&at);
                (0..2).for_each(|h| self.c.w.set([at[0], at[1] + h, at[2]], B::Air));
                self.horde.new_paths();
                self.fx.push((Fx::Boards, mid(at)));
                self.say(k, "Шкаф развалился");
            }
        }
    }

    // Верёвка.

    /// Куда спустить верёвку: столбец за краем крыши, балкона или подоконника, верхняя клетка и сколько клеток вниз.
    pub(crate) fn drop_line(&self, k: usize) -> Option<(Cell, i32)> {
        let me = &self.players[k];
        if !me.ground {
            return None;
        }
        let (s, c) = math::sin_cos(me.yaw);
        let d = if s.abs() > c.abs() { [-s.signum() as i32, 0] } else { [0, -c.signum() as i32] };
        let foot = cell([me.p[0], me.p[1] + 0.02, me.p[2]]);
        let air = |c: Cell| self.c.w.get(c) == B::Air;
        let at = |n: i32, y: i32| [foot[0] + d[0] * n, foot[1] + y, foot[2] + d[1] * n];
        // Край сразу под ногами или за парапетом и подоконником в один блок.
        let top = if air(at(1, 0)) && air(at(1, -1)) {
            at(1, 0)
        } else if self.c.w.get(at(1, 0)).solid() && matches!(self.c.w.get(at(1, 1)), B::Air | B::Sash) && air(at(2, 1)) && air(at(2, 0)) {
            at(2, 1)
        } else {
            return None;
        };
        let len = (0..self.rules.ways.rope.len).take_while(|h| air([top[0], top[1] - h, top[2]])).count() as i32;
        (len > FLOOR).then_some((top, len))
    }
    pub(crate) fn begin_rope(&mut self, k: usize) {
        match self.drop_line(k) {
            Some((at, _)) => self.players[k].act = Some(Act { at, job: Job::Rope, done: 0.0, need: self.rules.ways.rope.secs }),
            None => self.say(k, "Верёвку спускают с края крыши, с балкона или из открытого окна. Встаньте к нему лицом"),
        }
    }
    pub(crate) fn roped(&mut self, k: usize, at: Cell) {
        let Some((top, len)) = self.drop_line(k).filter(|l| l.0 == at) else { return };
        if self.players[k].take(Item::Rope, self.time).is_none() {
            return;
        }
        (0..len).for_each(|h| self.c.w.set([top[0], top[1] - h, top[2]], B::Rope));
        self.fx.push((Fx::Door, mid(top)));
        if (0..2).all(|h| self.c.w.get([top[0], top[1] - len - h, top[2]]) == B::Air) {
            self.say(k, "Верёвка не достаёт до земли");
        }
    }
    /// Верхняя клетка верёвки, если до неё можно дотянуться сверху.
    pub(crate) fn rope_top(&self, k: usize) -> Option<Cell> {
        let me = &self.players[k];
        let (c, _, _) = self.c.w.ray(me.eye(), me.dir(), 3.0, |b| b == B::Rope || b.solid()).filter(|h| self.c.w.get(h.0) == B::Rope)?;
        let top = (c[1]..NY).take_while(|&y| self.c.w.get([c[0], y, c[2]]) == B::Rope).last()?;
        // Снизу и с самой верёвки её не отвязать.
        let held = self.players.iter().any(|p| { let q = cell(p.p); p.up() && (q[0], q[2]) == (c[0], c[2]) });
        (!held && me.ground && me.p[1] > top as f32 - 2.1).then_some([c[0], top, c[2]])
    }
    pub(crate) fn coil(&mut self, k: usize, top: Cell) {
        let mut c = top;
        while self.c.w.get(c) == B::Rope {
            self.c.w.set(c, B::Air);
            c[1] -= 1;
        }
        self.give_back(k, Item::Rope);
    }

    // Ключи.

    /// Коврик под ногами перед взглядом игрока.
    pub fn mat_at(&self, k: usize) -> Option<Cell> {
        let me = &self.players[k];
        let (hit, prev, _) = self.c.w.ray(me.eye(), me.dir(), 3.0, B::grab)?;
        (self.c.w.get(prev) == B::Mat && hit == [prev[0], prev[1] - 1, prev[2]]).then_some(prev)
    }
    pub(crate) fn lift_mat(&mut self, k: usize, at: Cell) {
        self.c.w.set(at, B::Air);
        self.fx.push((Fx::Loot, mid(at)));
        if !self.take_keys(k, at) {
            self.say(k, "Пусто");
        }
    }
    /// Забрать ключи, которые лежали в этом месте. Каждый ключ в городе один: место обыскивают один раз.
    pub(crate) fn take_keys(&mut self, k: usize, at: Cell) -> bool {
        let Some(mut doors) = self.keys.get(&at).cloned() else { return false };
        let army = self.c.field.armory.clone();
        if doors.iter().any(|d| army.contains(d)) {
            doors.retain(|d| !army.contains(d));
            let me = &mut self.players[k];
            if !me.keys.contains(&army[0]) {
                me.journal.push(("Ключ с биркой «Оружейная». Подходит к обеим дверям, войсковая часть".into(), Some(army[0])));
                me.keys.extend(&army);
            }
            self.say(k, "Нашли ключ с биркой «Оружейная»");
            if doors.is_empty() {
                return true;
            }
        }
        let name = |g: &Game, d: Cell| g.c.place_at(d).map_or(String::new(), |p| g.c.places[p].name.clone());
        let (say, note) = if let [d] = doors[..] {
            let (n, floor) = (self.c.flats.get(&d).copied().unwrap_or(0), (d[1] - G - 1) / FLOOR + 1);
            (format!("Нашли ключ с биркой «{n}»"), format!("Ключ с биркой «{n}». Квартира {n}, этаж {floor}. {}", name(self, d)))
        } else {
            let mut n: Vec<u32> = doors.iter().filter_map(|d| self.c.flats.get(d).copied()).collect();
            n.sort_unstable();
            let n = n.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
            ("Нашли связку ключей управдома".to_string(), format!("Связка управдома, ключи от квартир {n}. {}", name(self, doors[0])))
        };
        let me = &mut self.players[k];
        me.journal.push((note, Some(doors[0])));
        for d in doors {
            if !me.keys.contains(&d) {
                me.keys.push(d);
            }
        }
        self.say(k, say);
        true
    }
    /// Записку на двери читают, как только подошли.
    pub(crate) fn read_sign(&mut self, k: usize, door: Cell) {
        let Some(text) = self.signs.get(&door) else { return };
        let page = format!("Записка на двери: «{text}»");
        if self.players[k].journal.iter().all(|n| n.0 != page) {
            self.say(k, page.clone());
            self.players[k].journal.push((page, Some(door)));
        }
    }
}
