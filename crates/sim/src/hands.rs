//! Руки выжившего: двери, ящики, замки, машина, еда, оружие, бутылки.
use crate::*;

impl Game {
    /// Блок, на который смотрит игрок, в пределах руки.
    pub fn target(&self, k: usize) -> Option<(Cell, B)> {
        let me = &self.players[k];
        let (c, _, _) = self.c.w.ray(me.eye(), me.dir(), 3.0, |b| !matches!(b, B::Air | B::Water | B::Crop))?;
        Some((c, self.c.w.get(c)))
    }
    pub fn at_car(&self, c: Cell) -> bool {
        let k = self.c.car;
        (0..2).contains(&(c[0] - k[0])) && (0..4).contains(&(c[2] - k[2])) && (0..2).contains(&(c[1] - k[1]))
    }
    /// Нижняя клетка двери.
    fn door_base(&self, c: Cell) -> Cell {
        let d = [c[0], c[1] - 1, c[2]];
        if matches!(self.c.w.get(d), B::Door | B::DoorOpen | B::Boards | B::Locked) { d } else { c }
    }
    fn corpse(&self, k: usize) -> Option<usize> {
        self.horde.corpse(self.players[k].p, 1.9)
    }
    /// Деталь, которую игрок может поставить в машину сейчас.
    fn part_to_fit(&self, k: usize) -> Option<usize> {
        let car = &self.rules.car;
        (0..car.len()).find(|&n| self.parts[n] < car[n].1 && self.players[k].has(car[n].0) > 0)
    }
    fn car_ready(&self) -> bool {
        self.rules.car.iter().zip(&self.parts).all(|(need, have)| *have >= need.1)
    }

    /// Подсказка, что сделает E.
    pub fn hint(&self, k: usize) -> Option<String> {
        let r = &self.rules;
        if let Some((c, b)) = self.target(k) {
            if self.at_car(c) {
                if let Some(n) = self.part_to_fit(k) {
                    return Some(format!("E: поставить: {}", r.item(r.car[n].0).name.to_lowercase()));
                }
                let lack: Vec<String> = r.car.iter().enumerate().filter(|(n, need)| self.parts[*n] < need.1).map(|(n, need)| format!("{} ({} из {})", r.item(need.0).name.to_lowercase(), self.parts[n], need.1)).collect();
                return Some(if lack.is_empty() { "Держите E: завести. Услышит весь квартал".into() } else { format!("Машине нужны: {}", lack.join(", ")) });
            }
            match b {
                B::Door => return Some("E: открыть.  B: заколотить".into()),
                B::DoorOpen => return Some("E: закрыть".into()),
                B::Locked => {
                    let n = self.c.flats.get(&self.door_base(c)).map_or("Дверь".into(), |n| format!("Квартира {n}"));
                    let l = &r.locks[self.lock_way(k)];
                    return Some(format!("{n} заперта. Держите E: {}{}", l.how, if l.noise > 10.0 { ", будет шумно" } else { "" }));
                }
                B::Glass => return Some("Удар: разбить окно, будет шумно".into()),
                B::Boards => return Some("Держите E: снять доски".into()),
                b if b.loot() => {
                    let base = self.box_at(c)?;
                    return Some(if self.opened.contains(&base) { "Пусто".into() } else { format!("Держите E: обыскать {}", b.name()) });
                }
                _ => {}
            }
        }
        if self.players[k].slime < 5.0 && self.corpse(k).is_some() {
            return Some("Держите E: измазаться слизью, улей примет за своего".into());
        }
        None
    }
    /// Как открыть замок: номер первого способа, для которого есть инструмент.
    fn lock_way(&self, k: usize) -> usize {
        let me = &self.players[k];
        let locks = &self.rules.locks;
        locks.iter().position(|l| l.tool.is_none_or(|t| me.has(t) > 0)).unwrap_or(locks.len() - 1)
    }
    /// Высокая мебель занимает две клетки, вещи лежат в нижней.
    fn box_at(&self, c: Cell) -> Option<Cell> {
        [c, [c[0], c[1] - 1, c[2]]].into_iter().find(|c| self.loot.contains_key(c))
    }

    pub(crate) fn hands(&mut self, k: usize, dt: f32, i: &Input) {
        if let Some(it) = i.item {
            self.consume(k, it);
        }
        if i.throw && self.players[k].has(Item::Bottle) > 0 {
            let me = &mut self.players[k];
            me.bag[Item::Bottle as usize] -= 1;
            let d = me.dir();
            self.bottles.push(Bottle { p: me.eye(), v: [d[0] * 15.0, d[1] * 15.0 + 3.0, d[2] * 15.0] });
            let p = me.p;
            self.fx.push((Fx::Swing, p));
        }
        if i.attack && self.players[k].swing <= 0.0 {
            self.attack(k);
        }
        let t = self.target(k);
        if i.board {
            if let Some((c, B::Door)) = t {
                if self.players[k].has(Item::Boards) > 0 {
                    let c = self.door_base(c);
                    self.players[k].bag[Item::Boards as usize] -= 1;
                    self.c.w.set_door(c, B::Boards);
                    self.boards.insert(c, 40.0);
                    self.fx.push((Fx::Boards, mid(c)));
                    self.sound(mid(c), Sound::Hammer);
                } else {
                    self.say(k, "Нет досок");
                }
            }
        }
        if i.press {
            match t {
                Some((c, B::Door)) => {
                    let c = self.door_base(c);
                    self.c.w.set_door(c, B::DoorOpen);
                    self.horde.traces.doors.push(c);
                    self.fx.push((Fx::Door, mid(c)));
                    let s = self.rules.sound(Sound::Door);
                    let r = if self.players[k].crouch { s.crouch.unwrap_or(s.radius) } else { s.radius };
                    self.noise(mid(c), Sound::Door, r);
                    return;
                }
                Some((c, B::DoorOpen)) => {
                    let c = self.door_base(c);
                    self.c.w.set_door(c, B::Door);
                    self.horde.door_closed(c);
                    self.fx.push((Fx::Door, mid(c)));
                    return;
                }
                Some((c, _)) if self.at_car(c) => {
                    if let Some(n) = self.part_to_fit(k) {
                        let item = self.rules.car[n].0;
                        self.players[k].bag[item as usize] -= 1;
                        self.parts[n] += 1;
                        self.horde.traces.car_work = true;
                        let p = self.players[k].p;
                        self.fx.push((Fx::Loot, p));
                        let name = self.rules.item(item).name.to_lowercase();
                        self.say(k, format!("Готово: {name}"));
                        return;
                    }
                }
                _ => {}
            }
        }
        // Действия с удержанием.
        let me = &self.players[k];
        let job: Option<(Cell, Job, f32)> = if !i.hold {
            None
        } else {
            match t {
                Some((c, _)) if self.at_car(c) => self.car_ready().then_some((self.c.car, Job::StartCar, 18.0)),
                Some((c, B::Locked)) => {
                    let w = self.lock_way(k);
                    Some((self.door_base(c), Job::Lock(w), self.rules.locks[w].secs))
                }
                Some((c, B::Boards)) => Some((self.door_base(c), Job::Unboard, 2.5)),
                Some((c, b)) if b.loot() => self.box_at(c).filter(|b| !self.opened.contains(b)).map(|b| (b, Job::Search, 1.3)),
                _ => (me.slime < 5.0).then(|| self.corpse(k)).flatten().map(|b| (cell(self.horde.bodies[b].p), Job::Smear, 2.0)),
            }
        };
        let Some((c, job, need)) = job else {
            self.players[k].act = None;
            return;
        };
        let had = self.players[k].act.filter(|a| a.at == c && a.job == job).map_or(0.0, |a| a.done) + dt;
        self.players[k].act = Some(Act { at: c, job, done: had, need });
        if job == Job::StartCar {
            self.engine += dt;
            if self.engine > 1.0 {
                self.engine = 0.0;
                self.fx.push((Fx::Engine, mid(c)));
                self.sound(mid(c), Sound::Engine);
            }
        }
        if let Job::Lock(w) = job {
            // Удары в дверь слышно каждые полторы секунды.
            let l = &self.rules.locks[w];
            if l.knock && (had / 1.5) as i32 != ((had - dt) / 1.5) as i32 {
                let r = l.noise;
                self.fx.push((Fx::Boards, mid(c)));
                self.noise(mid(c), Sound::Knock, r);
            }
        }
        if had < need {
            return;
        }
        self.players[k].act = None;
        match job {
            Job::StartCar => self.end = Some(End::Won),
            Job::Lock(w) => {
                let l = self.rules.locks[w].clone();
                // Инструмент иногда ломается, но замок уже открыт.
                if let Some(tool) = l.tool.filter(|_| l.breaks > 0.0) {
                    if self.rng.chance(l.breaks) {
                        self.players[k].bag[tool as usize] -= 1;
                        let name = self.rules.item(tool).name.clone();
                        self.say(k, format!("{name} сломалась, но замок открыт"));
                    }
                }
                if l.open {
                    self.c.w.set_door(c, B::DoorOpen);
                    self.horde.traces.doors.push(c);
                    self.fx.push((Fx::Boards, mid(c)));
                } else {
                    self.c.w.set_door(c, B::Door);
                    self.fx.push((Fx::Door, mid(c)));
                }
            }
            Job::Unboard => {
                self.boards.remove(&c);
                self.c.w.set_door(c, B::Door);
                self.players[k].bag[Item::Boards as usize] += 1;
            }
            Job::Search => {
                self.opened.insert(c);
                self.horde.traces.boxes.push(c);
                self.fx.push((Fx::Loot, mid(c)));
                let got = self.loot.get_mut(&c).map(std::mem::take).unwrap_or_default();
                let note = self.c.notes.remove(&c);
                if got.is_empty() && note.is_none() {
                    self.say(k, "Пусто");
                }
                if let Some(n) = note {
                    self.say(k, "Нашли записку. J: читать");
                    self.players[k].journal.push(n);
                }
                for it in got {
                    let spec = self.rules.item(it);
                    let (pack, name) = (spec.pack, spec.name.to_lowercase());
                    let equip = self.rules.weapon(it).is_some_and(|w| w.equip);
                    let me = &mut self.players[k];
                    me.bag[it as usize] += pack;
                    if equip && me.weapon.is_none() {
                        me.weapon = Some(it);
                    }
                    self.say(k, format!("Нашли: {name}"));
                }
            }
            Job::Smear => {
                self.players[k].slime = self.rules.needs.slime.smear;
                self.say(k, "От вас пахнет ульем. Не бегайте и не подходите вплотную");
            }
        }
    }

    fn consume(&mut self, k: usize, it: Item) {
        if self.players[k].has(it) == 0 {
            return;
        }
        if self.rules.weapon(it).is_some() {
            self.players[k].weapon = Some(it);
            return;
        }
        let s = self.rules.item(it).clone();
        if !s.usable() {
            return;
        }
        let m = &mut self.players[k];
        if s.food > 0.0 {
            m.food = (m.food + s.food).min(100.0);
        }
        if s.water > 0.0 {
            m.water = (m.water + s.water).min(100.0);
        }
        if s.hp > 0.0 {
            m.hp = (m.hp + s.hp).min(100.0);
        }
        if let Some(e) = s.empty {
            m.bag[e as usize] += 1;
        }
        m.bag[it as usize] -= 1;
        let p = m.p;
        self.fx.push((if s.food > 0.0 || s.water > 0.0 { Fx::Drink } else { Fx::Loot }, p));
    }

    fn attack(&mut self, k: usize) {
        let me = &self.players[k];
        let (o, d) = (me.eye(), me.dir());
        // Без патронов пистолет не стреляет: бьют кулаком.
        let w = me.weapon.and_then(|i| self.rules.weapon(i)).filter(|w| w.ammo.is_none_or(|a| me.has(a) > 0)).unwrap_or(&self.rules.fists).clone();
        let gun = w.ammo.is_some();
        let armed = me.weapon.is_some();
        let p = me.p;
        self.players[k].swing = w.cooldown;
        self.fx.push((if gun { Fx::Shot } else { Fx::Swing }, p));
        if let Some(a) = w.ammo {
            self.players[k].bag[a as usize] -= 1;
        }
        if let Some(s) = w.sound {
            self.sound(p, s);
        }
        if w.stamina > 0.0 {
            let me = &mut self.players[k];
            me.stamina = (me.stamina - w.stamina).max(0.0);
        }
        let mut best: Option<(f32, usize)> = None;
        for (i, b) in self.horde.bodies.iter().enumerate() {
            if !b.alive() {
                continue;
            }
            let v: V3 = [b.p[0] - o[0], b.p[1] + 1.1 - o[1], b.p[2] - o[2]];
            let along = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
            let miss = (v.iter().map(|x| x * x).sum::<f32>() - along * along).max(0.0).sqrt();
            if along > 0.0 && along < w.reach && miss < w.aim && best.is_none_or(|x| along < x.0) {
                best = Some((along, i));
            }
        }
        let wall = self.c.w.ray(o, d, w.reach, |b| b.solid() && b != B::Fence);
        if let Some((_, i)) = best.filter(|b| wall.is_none_or(|w| w.2 > b.0 - 0.4)) {
            // Холодным оружием со спины — насмерть и тихо.
            let stealth = !gun && armed;
            let s = self.hive(|h, env| h.strike(i, w.damage, stealth, env));
            if s.dead {
                self.players[k].kills += 1;
            }
        } else if let Some((c, _, _)) = wall {
            if self.c.w.get(c) == B::Glass {
                self.smash(c);
                self.sound(mid(c), Sound::Window);
            }
        }
    }

    /// Окно разбито: теперь через него пролезет и человек, и улей.
    fn smash(&mut self, c: Cell) {
        for y in [c[1] - 1, c[1], c[1] + 1] {
            let k = [c[0], y, c[2]];
            if self.c.w.get(k) == B::Glass {
                self.c.w.set(k, B::Air);
            }
        }
        for _ in self.nav.open(&self.c.w, c) {
            self.links.push(1);
        }
        self.fx.push((Fx::Glass, mid(c)));
    }
}
