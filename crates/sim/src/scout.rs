//! Выживший-программа для проверки баланса: обыскивает дома, прячется, лечится, спит и бежит от улья.
//! Знает только то, что видел бы человек: не заглядывает в закрытые ящики и не чувствует тел за стеной.
//! Осторожный (`Style::Careful`) не выходит ночью и обходит опасные места, рисковый (`Style::Bold`) делает и то и другое.
use crate::*;
use citygen::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Careful,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Goal {
    /// Обыскать ящик.
    Box(Cell),
    /// Набрать воды: ванна или берег.
    Water(Cell),
    /// Уйти от погони.
    Flee,
    /// Переждать ночь или погоню под крышей.
    Hide,
}

pub struct Scout {
    pub style: Style,
    goal: Option<Goal>,
    path: Vec<u32>,
    /// Ящики и места, к которым не подойти, и время, до которого о них не вспоминать.
    bad: Map<Cell, f32>,
    /// Время следующего решения.
    think: f32,
    since: f32,
    stuck: f32,
    press: f32,
    calm: f32,
    /// На сколько клеток обходит тела. Если долго не выйти, решается пройти ближе.
    margin: f32,
}

/// Насколько далеко по шагам ищет цель.
const LOOK: u16 = 220;

impl Scout {
    pub fn new(style: Style) -> Self {
        Scout { style, goal: None, path: vec![], bad: Map::default(), think: 0.0, since: 0.0, stuck: 0.0, press: 0.0, calm: 0.0, margin: if style == Style::Careful { 20.0 } else { 12.0 } }
    }

    /// Что бот делает сейчас, для дневника.
    pub fn plan(&self) -> String {
        format!("{:?}, осталось {} клеток, застрял {:.1}", self.goal, self.path.len(), self.stuck)
    }
    pub fn next(&self, g: &Game) -> Option<Cell> {
        self.path.last().map(|n| g.nav.cells[*n as usize])
    }
    /// Опасные места: там больше добычи и чаще стоят стаи.
    fn risky(k: Kind) -> bool {
        matches!(k, Kind::Hospital | Kind::Police | Kind::Army | Kind::Market | Kind::Factory | Kind::School | Kind::Gas | Kind::Station | Kind::Mall | Kind::Circus | Kind::Jail)
    }
    /// Тела, которых человек видит или слышит рядом.
    fn seen(g: &Game, k: usize) -> Vec<(f32, V3, bool)> {
        let me = &g.players[k];
        let e = me.eye();
        g.horde
            .bodies
            .iter()
            .filter(|b| b.alive())
            .filter_map(|b| {
                let d = dist(b.p, me.p);
                let hunts = b.mode == Mode::Chase && b.target == Some(k);
                (d < 45.0 && (d < 5.0 || hunts || d < 9.0 && b.speed > 0.5 && (b.p[1] - me.p[1]).abs() < 4.0 || g.c.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]]))).then_some((d, b.p, hunts))
            })
            .collect()
    }

    /// Дорога от человека до клетки, шаги с конца. Связи графа бывают в одну сторону (сойти с лестницы на стене можно не везде,
    /// где можно на неё встать), поэтому дорога идёт по тем же шагам, какими `around` дошёл, а не спускается по числам обратно:
    /// иначе она обрывается на полпути, и бот идёт к её началу напрямик через край крыши.
    fn trail(from: &[u32], to: u32) -> Vec<u32> {
        let mut v = vec![to];
        while let Some(&m) = v.last().map(|n| &from[*n as usize])
            && m != NONE
        {
            v.push(m);
        }
        v.pop();
        v
    }
    /// Шаги от человека в обход тел: через них не пробежать. Второе — из какой клетки в эту пришёл.
    fn around(g: &Game, here: u32, far: u16, foes: &[V3]) -> (Vec<u16>, Vec<u32>) {
        let (mut f, mut from) = (vec![FAR; g.nav.cells.len()], vec![NONE; g.nav.cells.len()]);
        f[here as usize] = 0;
        let mut q = std::collections::VecDeque::from([here]);
        while let Some(n) = q.pop_front() {
            let d = f[n as usize];
            if d >= far {
                break;
            }
            for m in g.nav.near[n as usize].into_iter().filter(|m| *m != NONE) {
                if f[m as usize] == FAR && (foes.is_empty() || foes.iter().all(|t| dist(*t, mid(g.nav.cells[m as usize])) > 1.9)) {
                    f[m as usize] = d + 1;
                    from[m as usize] = n;
                    q.push_back(m);
                }
            }
        }
        (f, from)
    }
    /// Клетка рядом с целью, откуда до неё достать рукой, ближайшая по шагам.
    fn beside(g: &Game, field: &[u16], c: Cell) -> Option<(u16, u32)> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .flat_map(|(x, z)| [0, -1, 1].map(|y| [c[0] + x, c[1] + y, c[2] + z]))
            .filter_map(|q| g.nav.at(q))
            .map(|n| (field[n as usize], n))
            .filter(|x| x.0 != FAR)
            .min()
    }

    fn night(&self, g: &Game) -> bool {
        self.style == Style::Careful && !(6.0..20.0).contains(&g.clock)
    }

    fn decide(&mut self, g: &Game, k: usize, seen: &[(f32, V3, bool)]) {
        let me = &g.players[k];
        let Some(here) = g.nav.snap(cell(me.p)) else { return };
        self.path.clear();
        self.since = g.time;
        self.stuck = 0.0;
        let hunted = seen.iter().any(|s| s.2);
        // Услышал тела рядом, пока прятался: уходит тихо, не дожидаясь, пока найдут.
        let foes: Vec<V3> = seen.iter().filter(|s| s.2 || !hunted && s.0 < 12.0).map(|s| s.1).collect();
        if hunted || self.goal == Some(Goal::Hide) && seen.iter().any(|s| s.0 < 9.0) {
            self.goal = Some(Goal::Flee);
            let (field, from) = Self::around(g, here, 120, &foes);
            // Туда, где погоня потеряет из виду: за угол, в дом. Тела бросают погоню, когда не видят человека пару секунд.
            let foe = |p: V3| foes.iter().map(|s| dist(*s, p)).fold(f32::MAX, f32::min);
            let step = (g.nav.cells.len() / 6000).max(1);
            let mut list: Vec<(i32, u32)> = (0..g.nav.cells.len())
                .filter(|n| (field[*n] as usize + n / 7).is_multiple_of(step.min(23)) && (12..100).contains(&field[*n]))
                .map(|n| {
                    let p = mid(g.nav.cells[n]);
                    // Насколько погоня отстаёт к этому месту.
                    let lead = foe(p) * 1.3 - field[n] as f32;
                    ((lead.min(30.0) * 2.0 - field[n] as f32 * 0.4 + if g.roofed(g.nav.cells[n]) { 10.0 } else { 0.0 }) as i32, n as u32)
                })
                .collect();
            list.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            let hidden = |n: u32| {
                let c = mid(g.nav.cells[n as usize]);
                foes.iter().all(|s| !g.c.w.sees([s[0], s[1] + 1.6, s[2]], [c[0], c[1] + 1.4, c[2]]))
            };
            if let Some((_, n)) = list.iter().take(400).find(|x| hidden(x.1)).or(list.first()) {
                self.path = Self::trail(&from, *n);
            }
            return;
        }
        let near = Self::around(g, here, LOOK, &[]);
        let (field, from) = (&near.0, &near.1);
        // Не идти туда, где стоят тела.
        let clear = |v: &[u32]| v.iter().rev().take(40).all(|n| seen.iter().all(|s| dist(s.1, mid(g.nav.cells[*n as usize])) > self.margin));
        if self.night(g) || self.calm > g.time || me.tired > 80.0 {
            self.goal = Some(Goal::Hide);
            if g.roofed(cell(me.p)) {
                return;
            }
            let roof = (0..g.nav.cells.len()).filter(|n| field[*n] < 150 && g.roofed(g.nav.cells[*n]) && g.c.place_at(g.nav.cells[*n]).is_some()).min_by_key(|n| (field[*n], *n));
            if let Some(n) = roof {
                self.path = Self::trail(&from, n as u32);
            }
            return;
        }
        // Вода: кран в первые сутки, речную пьёт рисковый или тот, кому есть чем очистить.
        let clean = me.has(Item::Burner) + me.has(Item::Tablets) > 0;
        let tap = g.time < g.rules.needs.tap;
        let dry = me.water < 45.0 && me.has(Item::Water) == 0;
        let river = !tap && dry && me.has(Item::RawWater) == 0 && (clean || self.style == Style::Bold);
        if (tap && (me.has(Item::Bottle) > 0 || me.water < 60.0)) || river {
            let c = cell(me.p);
            let mut best: Option<(u16, Cell, u32)> = None;
            let r = if tap { 14 } else { 90 };
            for x in -r..=r {
                for z in -r..=r {
                    for y in if tap { -5..=5 } else { -8..=2 } {
                        let q = [c[0] + x, c[1] + y, c[2] + z];
                        if g.c.w.get(q) != if tap { B::Bath } else { B::Water } || self.bad.get(&q).is_some_and(|t| *t > g.time) {
                            continue;
                        }
                        if let Some((d, n)) = Self::beside(g, field, q)
                            && best.is_none_or(|b| d < b.0)
                        {
                            best = Some((d, q, n));
                        }
                    }
                }
            }
            if let Some((_, q, n)) = best {
                let v = Self::trail(from, n);
                if clear(&v) {
                    self.goal = Some(Goal::Water(q));
                    self.path = v;
                    return;
                }
            }
        }
        // Ближайший необысканный ящик; еда и вода вероятнее на кухне, лекарства в аптечке.
        let hurt = me.health.bleeding() || me.health.germ > 0.0 || me.hp < 50.0;
        let hungry = me.food < 50.0 || me.water < 60.0;
        // Рядом ничего нет, как в лесу у стены или в обысканном квартале: ищет дальше.
        let mut far = None;
        for wide in [false, true] {
            let (reach, (field, from)) = if wide { (400.0, &*far.insert(Self::around(g, here, 700, &[]))) } else { (130.0, &near) };
            let mut list: Vec<(i32, Cell, u32)> = vec![];
            for (c, kind, _) in &g.c.boxes {
                if g.opened.contains(c) || self.bad.get(c).is_some_and(|t| *t > g.time) || dist(mid(*c), me.p) > reach {
                    continue;
                }
                if self.style == Style::Careful && Self::risky(*kind) {
                    continue;
                }
                let Some((d, n)) = Self::beside(g, field, *c) else { continue };
                let b = g.c.w.get(*c);
                let bonus = match b {
                    B::Fridge | B::Cabinet if hungry => 25,
                    B::Shelf if hungry && matches!(kind, Kind::Market | Kind::Shop) => 60,
                    B::Crate if hungry && *kind == Kind::Grain => 60,
                    B::Locker if hungry && *kind == Kind::Bank => 25,
                    B::MedBox if hurt => if matches!(kind, Kind::Hospital | Kind::Mall) { 80 } else { 30 },
                    B::Shelf if *kind == Kind::Flat => -12,
                    _ => 0,
                };
                list.push((d as i32 - bonus, *c, n));
            }
            list.sort();
            let none = list.is_empty();
            for (_, c, n) in list.into_iter().take(12) {
                let v = Self::trail(from, n);
                if clear(&v) {
                    self.goal = Some(Goal::Box(c));
                    self.path = v;
                    return;
                }
            }
            if !none {
                break;
            }
        }
        // Всё рядом обыскано или занято: переждать.
        self.goal = Some(Goal::Hide);
        self.calm = g.time + 20.0;
        self.margin = (self.margin - 3.0).max(5.0);
    }

    /// Чем помочь себе сейчас.
    fn care(&self, g: &Game, k: usize, safe: bool) -> Option<Item> {
        let me = &g.players[k];
        let have = |i: Item| me.has(i) > 0;
        if safe {
            for i in [Item::Bandage, Item::Medkit, Item::Tourniquet] {
                if me.health.bleeding() && have(i) && g.helps(k, i) {
                    return Some(i);
                }
            }
            for i in [Item::Splint, Item::Antibiotic] {
                if have(i) && g.helps(k, i) {
                    return Some(i);
                }
            }
            if me.health.poison > 15.0 && have(Item::Charcoal) {
                return Some(Item::Charcoal);
            }
            if me.hp < 45.0 && have(Item::Medkit) {
                return Some(Item::Medkit);
            }
            if have(Item::RawWater) && have(Item::Tablets) {
                return Some(Item::Tablets);
            }
            if have(Item::RawWater) && have(Item::Burner) {
                return Some(Item::Burner);
            }
            if me.food < 60.0 && have(Item::Grain) && have(Item::Burner) && me.has(Item::Water) > 1 {
                return Some(Item::Grain);
            }
        }
        // Пока рядом тела, руки заняты.
        if !safe {
            return None;
        }
        if me.water < 65.0 && have(Item::Water) {
            return Some(Item::Water);
        }
        if me.water < 25.0 && have(Item::RawWater) {
            return Some(Item::RawWater);
        }
        // Скоропортящееся раньше консервов.
        let fresh = |i: Item| me.pick_thing(i, g.time).is_some_and(|n| !me.things[n].rotten(g.time));
        for i in [Item::Sausage, Item::Bread] {
            if me.food < 92.0 && have(i) && fresh(i) {
                return Some(i);
            }
        }
        [Item::Rusk, Item::Can].into_iter().find(|i| me.food < 70.0 && have(*i))
    }

    /// Что выбросить, когда нет места: без чего бот обойдётся.
    fn junk(&self, g: &Game, k: usize) -> Option<(Item, u32)> {
        let me = &g.players[k];
        ALL_ITEMS.into_iter().find_map(|i| {
            let s = g.rules.item(i);
            let keep = match i {
                Item::Boards => 1,
                Item::Bottle => if g.time < g.rules.needs.tap { 2 } else { 1 },
                Item::Jacket | Item::Backpack | Item::Vest | Item::Burner | Item::Tablets | Item::Pick => 1,
                Item::Bandage => 4,
                Item::Painkiller => 0,
                _ if s.eaten() || s.medicine() || g.rules.rounds[i as usize].is_some() => 99,
                _ if me.weapon == Some(i) => 1,
                _ => 0,
            };
            (me.has(i) > keep && s.l > 0.0).then(|| (i, me.has(i) - keep))
        })
    }

    /// Самое сильное из того, чем можно бить сейчас.
    fn weapon(&self, g: &Game, k: usize) -> Option<Item> {
        let me = &g.players[k];
        let power = |i: Item| {
            let w = g.rules.weapon(i)?;
            let ready = w.melee() || (w.gun() && (me.things.iter().any(|t| t.item == i && t.load > 0) || w.ammo.iter().any(|a| me.has(*a) > 0)));
            (me.has(i) > 0 && ready).then_some((w.damage / w.cooldown) as i32 + if w.gun() { 100 } else { 0 })
        };
        ALL_ITEMS.into_iter().filter_map(|i| power(i).map(|p| (p, i))).max().map(|x| x.1)
    }

    /// Решение на один кадр.
    pub fn drive(&mut self, g: &Game, k: usize, dt: f32) -> Input {
        let me = &g.players[k];
        let mut i = Input { yaw: me.yaw, pitch: 0.0, ..Default::default() };
        if me.asleep.is_some() || me.down {
            return i;
        }
        self.press -= dt;
        let e = me.eye();
        let look = |i: &mut Input, p: V3| {
            let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
            i.yaw = math::atan2(-v[0], -v[2]);
            i.pitch = math::atan2(v[1], math::hypot(v[0], v[2]));
        };
        let seen = Self::seen(g, k);
        let near = seen.iter().map(|s| s.0).fold(99.0, f32::min);
        let hunted = seen.iter().any(|s| s.2);
        if hunted {
            self.calm = g.time + 40.0;
        }
        let safe = !hunted && near > 9.0;
        // Лечится и ест стоя.
        if me.act.is_some_and(|a| a.job.auto()) && safe {
            return i;
        }
        if let Some(it) = self.care(g, k, safe) {
            i.item = Some(it);
            if safe {
                return i;
            }
        } else if let Some(w) = self.weapon(g, k).filter(|w| me.weapon != Some(*w)) {
            i.item = Some(w);
        }
        // Сумка полна: лишнее на землю.
        if safe && i.item.is_none() && me.room(&g.rules) - me.litres(&g.rules) < 2.0 {
            i.drop = self.junk(g, k);
        }
        // Дерётся с одним-двумя, а от стаи бежит, пока есть куда.
        let pack = seen.iter().filter(|s| s.2 && s.0 < 7.0).count();
        let brave = pack <= 2 && me.hp > 45.0 && me.weapon.is_some();
        if hunted && !brave && self.think <= g.time && (self.goal != Some(Goal::Flee) || self.path.is_empty() || near < 3.0) {
            self.think = g.time + 0.7;
            self.decide(g, k, &seen);
        }
        let cornered = self.goal != Some(Goal::Flee) || self.path.is_empty();
        if (brave || cornered)
            && let Some(foe) = seen.iter().filter(|s| s.0 < if s.2 { 2.4 } else { 1.8 }).min_by(|a, b| a.0.total_cmp(&b.0)) {
            look(&mut i, [foe.1[0], foe.1[1] + 1.3, foe.1[2]]);
            i.attack = me.swing <= 0.0;
            i.go = [0.0, if foe.0 < 1.4 { -1.0 } else { 0.0 }];
            return i;
        }
        let gun = me.weapon.and_then(|w| g.rules.weapon(w)).is_some_and(|w| w.gun());
        if hunted
            && gun
            && near < 14.0
            && me.armed().is_some_and(|t| t.load > 0 && !t.jammed)
            && let Some(foe) = seen.iter().filter(|s| s.2).min_by(|a, b| a.0.total_cmp(&b.0))
        {
            look(&mut i, [foe.1[0], foe.1[1] + 1.2, foe.1[2]]);
            i.attack = me.swing <= 0.0;
            return i;
        }
        // Новое решение: погоня началась, цель достигнута, застрял или пора передумать.
        let fleeing = self.goal == Some(Goal::Flee);
        let stale = match self.goal {
            None => true,
            Some(Goal::Flee) => self.path.is_empty() || g.time - self.since > if hunted { 6.0 } else { 12.0 },
            Some(Goal::Box(c)) => g.opened.contains(&c) || g.time - self.since > 180.0,
            Some(Goal::Water(_)) => g.time - self.since > 60.0 || (me.has(Item::Bottle) == 0 && me.water > 90.0),
            Some(Goal::Hide) if near < 9.0 => true,
            Some(Goal::Hide) => self.path.is_empty() && !self.night(g) && self.calm <= g.time && me.tired < 80.0,
        } || (hunted && !fleeing);
        // Впереди показались тела: выбрать другую дорогу.
        let blocked = !hunted && !self.path.is_empty() && self.style == Style::Careful && self.path.iter().rev().take(14).any(|n| seen.iter().any(|s| dist(s.1, mid(g.nav.cells[*n as usize])) < self.margin * 0.6));
        if (stale || blocked || self.stuck > 4.0) && self.think <= g.time {
            if (self.stuck > 4.0 || g.time - self.since > 55.0 || blocked)
                && let Some(Goal::Box(c) | Goal::Water(c)) = self.goal
            {
                self.bad.insert(c, g.time + if blocked { 120.0 } else { 1e9 });
            }
            // Дело сделано: снова осторожничает.
            if matches!(self.goal, Some(Goal::Box(c)) if g.opened.contains(&c)) {
                self.margin = if self.style == Style::Careful { 20.0 } else { 12.0 };
            }
            self.think = g.time + 1.0;
            self.decide(g, k, &seen);
        }
        if let Some(&n) = self.path.last() {
            let t = mid(g.nav.cells[n as usize]);
            if let Some(to) = crate::bot::rungs(g, me, g.nav.cells[n as usize]) {
                look(&mut i, to);
                // Взгляд решает, вверх или вниз; полный шаг вперёд снял бы с лестницы там, где за ней нет стены.
                i.go = [0.0, 0.12];
                self.stuck += dt;
                return i;
            }
            // Сойти с лестницы боком: шаг вперёд на ней поднимает, и бот проехал бы мимо выхода.
            let (dx, dz) = (t[0] - me.p[0], t[2] - me.p[2]);
            if g.c.w.rung(cell([me.p[0], me.p[1] + 0.5, me.p[2]])) && me.p[1] >= t[1] - 0.02 && math::hypot(dx, dz) >= 0.3 && self.stuck < 2.5 {
                look(&mut i, [t[0], e[1], t[2]]);
                let next = g.nav.cells[n as usize];
                if [0, 1].iter().any(|y| g.c.w.get([next[0], next[1] + y, next[2]]) == B::Door) {
                    // Лаз закрыт дверцей: повернуться к ней и открыть.
                    i.press = self.press <= 0.0 && g.target(k).is_some_and(|t| t.1 == B::Door);
                    self.press = if i.press { 0.4 } else { self.press };
                } else if me.p[1] > t[1] + 0.15 {
                    // Ещё чуть вниз, иначе голова заденет притолоку.
                    i.go = [0.0, -0.12];
                } else {
                    i.yaw = math::atan2(-dz, dx);
                    i.go = [1.0, 0.0];
                }
                self.stuck += dt;
                return i;
            }
            look(&mut i, [t[0], e[1], t[2]]);
            if math::hypot(t[0] - me.p[0], t[2] - me.p[2]) < 0.3 {
                self.path.pop();
                self.stuck = 0.0;
            } else {
                self.stuck += dt;
            }
            i.go = [0.0, 1.0];
            i.run = hunted;
            i.crouch = !hunted && near < if self.style == Style::Careful { 42.0 } else { 30.0 };
            // Клетка пути не даётся: подпрыгнуть, а потом бросить эту цель.
            i.jump = self.stuck > 1.6 && self.stuck < 1.8;
            let ahead = g.target(k).map(|t| t.1);
            if ahead == Some(B::Door) && self.press <= 0.0 {
                i.press = true;
                self.press = 0.4;
            }
            // Дорога через окно: разбить и перелезть.
            if ahead == Some(B::Glass) && self.stuck > 0.2 {
                i.attack = me.swing <= 0.0;
            }
            i.jump |= t[1] > me.p[1] + 0.6 && self.stuck > 0.2 && ahead != Some(B::Glass);
            if matches!(ahead, Some(B::Locked | B::Boards)) {
                i.hold = true;
                i.go = [0.0; 2];
                self.stuck = 0.0;
            }
            return i;
        }
        match self.goal {
            Some(Goal::Box(c) | Goal::Water(c)) => {
                let water = matches!(self.goal, Some(Goal::Water(_)));
                look(&mut i, [c[0] as f32 + 0.5, c[1] as f32 + if water { 0.9 } else { 0.5 }, c[2] as f32 + 0.5]);
                i.hold = true;
                self.stuck = if me.act.is_some() { 0.0 } else { self.stuck + dt };
            }
            Some(Goal::Hide) if !hunted => {
                // Закрыться досками, если есть, и спать.
                if me.has(Item::Boards) > 0
                    && self.press <= 0.0
                    && let Some((c, _)) = Self::door_near(g, k)
                {
                    look(&mut i, [c[0] as f32 + 0.5, c[1] as f32 + 1.0, c[2] as f32 + 0.5]);
                    i.board = g.target(k).is_some_and(|t| t.1 == B::Door);
                    self.press = if i.board { 0.5 } else { 0.0 };
                    if i.board {
                        return i;
                    }
                }
                i.crouch = true;
                // Днём пережидает не засыпая, иначе проспит до утра.
                i.sleep = near > 8.0 && (me.tired > 60.0 || self.night(g)) && g.cannot_sleep(k).is_none();
            }
            _ => {}
        }
        i
    }
    /// Незаколоченная дверь на расстоянии руки.
    fn door_near(g: &Game, k: usize) -> Option<(Cell, B)> {
        let c = cell(g.players[k].p);
        for x in -2..=2 {
            for z in -2..=2 {
                let q = [c[0] + x, c[1], c[2] + z];
                if g.c.w.get(q) == B::Door {
                    return Some((q, B::Door));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый шаг дороги — сосед предыдущего, а первый — сосед клетки, где стоит бот: дорога не начинается через край крыши.
    #[test]
    fn trail_never_skips() {
        let g = Game::new(4);
        let near = |n: u32| g.nav.near[n as usize].into_iter().filter(|m| *m != NONE);
        // Клетки, откуда уйти можно, а вернуться тем же шагом нельзя.
        let odd: Vec<u32> = (0..g.nav.cells.len() as u32).filter(|&n| near(n).any(|m| !near(m).any(|k| k == n))).collect();
        assert!(!odd.is_empty(), "связей в одну сторону в городе нет, проверять нечего");
        for &here in odd.iter().step_by((odd.len() / 40).max(1)) {
            let (field, from) = Scout::around(&g, here, 60, &[]);
            for to in (0..field.len() as u32).filter(|n| (1..FAR).contains(&field[*n as usize])).step_by(97) {
                let v = Scout::trail(&from, to);
                assert_eq!(v.len(), field[to as usize] as usize, "дорога до {:?} оборвалась", g.nav.cells[to as usize]);
                assert!(v.last().is_some_and(|n| near(here).any(|m| m == *n)));
                assert!(v.windows(2).all(|w| near(w[1]).any(|m| m == w[0])));
            }
        }
    }
}
