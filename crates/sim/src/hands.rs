//! Руки выжившего: двери, ящики, замки, машина, еда, оружие, бутылки.
use crate::*;

/// Задевает ли стоящий в точке p столб высотой h над клеткой c. Плечи — 0,3 в каждую сторону.
fn overlaps(p: V3, c: Cell, h: f32) -> bool {
    [0, 2].iter().all(|&a| (p[a] - c[a] as f32 - 0.5).abs() < 0.8) && p[1] < c[1] as f32 + h && p[1] + 1.75 > c[1] as f32
}

impl Game {
    /// Блок, на который смотрит игрок, в пределах руки.
    /// Лестницу рука не замечает: из шахты с лестницей иначе не открыть ни одной двери, взгляд упирается в свою же клетку.
    pub fn target(&self, k: usize) -> Option<(Cell, B)> {
        let me = &self.players[k];
        let (c, _, _) = self.c.w.ray(me.eye(), me.dir(), 3.0, B::grab)?;
        let b = self.c.w.get(c);
        // За распахнутой дверью шкаф, которым её подпёрли: дело в нём, а не в створке.
        if b.ajar()
            && let Some((c, _, _)) = self.c.w.ray(me.eye(), me.dir(), 3.0, |b| b.grab() && !b.ajar()).filter(|h| self.c.w.get(h.0) == B::Prop)
        {
            return Some((c, B::Prop));
        }
        Some((c, b))
    }
    pub fn at_car(&self, c: Cell) -> bool {
        let k = self.c.car;
        (0..2).contains(&(c[0] - k[0])) && (0..4).contains(&(c[2] - k[2])) && (0..2).contains(&(c[1] - k[1]))
    }
    /// Нижняя клетка двери.
    pub(crate) fn door_base(&self, c: Cell) -> Cell {
        let d = [c[0], c[1] - 1, c[2]];
        if self.c.w.get(d).door() { d } else { c }
    }
    /// Задевает ли кто-нибудь столб высотой h над клеткой c. Человек but не в счёт.
    fn inside(&self, c: Cell, h: f32, but: Option<usize>) -> bool {
        let men = self.players.iter().enumerate().filter(|(n, p)| Some(*n) != but && p.away.is_none()).map(|(_, p)| p.p);
        men.chain(self.horde.bodies.iter().filter(|b| b.alive()).map(|b| b.p)).any(|p| overlaps(p, c, h))
    }
    /// Освободить проём двери, которую закрывает игрок k: его самого створка сдвигает на ближнюю сторону. Ложь — закрыть нельзя.
    fn leave_doorway(&mut self, k: usize, c: Cell) -> bool {
        if self.inside(c, 2.0, Some(k)) {
            return false;
        }
        let me = &self.players[k];
        if !overlaps(me.p, c, 2.0) {
            return true;
        }
        let mut out: Vec<V3> = [0, 2].into_iter().flat_map(|a| [c[a] as f32 - 0.301, c[a] as f32 + 1.301].map(|v| { let mut p = me.p; p[a] = v; p })).collect();
        out.sort_by(|a, b| dist(*a, me.p).total_cmp(&dist(*b, me.p)));
        let Some(p) = out.into_iter().find(|p| crate::player::fits_at(&self.c.w, me, *p)) else { return false };
        self.players[k].p = p;
        true
    }
    pub(crate) fn corpse(&self, k: usize) -> Option<usize> {
        self.horde.corpse(self.players[k].p, 1.9)
    }
    /// Деталь, которую игрок может поставить в машину сейчас.
    fn part_to_fit(&self, k: usize) -> Option<usize> {
        let car = &self.rules.car;
        (0..car.len()).find(|&n| (self.setup.aim == Aim::Car) && self.parts[n] < car[n].1 && self.players[k].has(car[n].0) > 0)
    }
    fn car_ready(&self) -> bool {
        (self.setup.aim == Aim::Car) && self.rules.car.iter().zip(&self.parts).all(|(need, have)| *have >= need.1)
    }

    /// Подсказка, что сделает E.
    pub fn hint(&self, k: usize) -> Option<String> {
        let r = &self.rules;
        if let Some(s) = self.revive_hint(k) {
            return Some(s);
        }
        if let Some(n) = self.looking_at_drop(k) {
            let d = &self.drops[n];
            let name = crate::item::whom(&self.label(d.item, d.thing.as_ref()));
            return Some(if d.n > 1 { format!("E: взять {name}, {}", d.n) } else { format!("E: взять {name}") });
        }
        if let Some(n) = self.looking_at_trap(k) {
            return Some(format!("E: снять {}", crate::item::whom(&r.item(self.traps[n].item).name.to_lowercase())));
        }
        if let Some(s) = self.story_hint(k) {
            return Some(s);
        }
        if let Some((c, b)) = self.target(k) {
            if self.setup.aim == Aim::Car && self.at_car(c) {
                if let Some(n) = self.part_to_fit(k) {
                    return Some(format!("E: поставить {}", crate::item::whom(&r.item(r.car[n].0).name.to_lowercase())));
                }
                let lack: Vec<String> = r.car.iter().enumerate().filter(|(n, need)| self.parts[*n] < need.1).map(|(n, need)| format!("{} ({} из {})", r.item(need.0).name.to_lowercase(), self.parts[n], need.1)).collect();
                return Some(if lack.is_empty() { "Держите E: завести. Услышит весь квартал".into() } else { format!("Машине нужны: {}", lack.join(", ")) });
            }
            match b {
                B::Door => return Some("E: открыть.  B: заколотить".into()),
                B::Steel => return Some("E: открыть".into()),
                b if b.ajar() => return Some(if self.players[k].keys.contains(&self.door_base(c)) { "E: закрыть на ключ" } else { "E: закрыть" }.into()),
                B::Welded => return Some("Дверь заварена листом железа. Откроет только взрывчатка".into()),
                B::Bricked => return Some("Проём заложен кирпичом. Пробьёт только взрывчатка".into()),
                B::Gravel if self.players[k].has(Item::Stone) < 3 => return Some("Держите E: взять камень".into()),
                B::Boards => return Some(if self.players[k].has(Item::Boards) > 0 { "Держите E: снять доску.  B: прибить ещё одну" } else { "Держите E: снять доску" }.into()),
                B::Bed | B::Sofa => {
                    let what = if b == B::Bed { "Кровать" } else { "Диван" };
                    return Some(match self.cannot_sleep(k) {
                        Some(why) => format!("{what}. {why}"),
                        None => "E: лечь спать. Шум рядом разбудит".into(),
                    });
                }
                b if b.loot() => {
                    let base = self.box_at(c)?;
                    let push = if b == B::Wardrobe && self.prop_spot(k).is_some() { ".  B: подпереть им дверь" } else { "" };
                    return Some(if self.bare(base) { format!("Пусто{push}") } else if !self.opened.contains(&base) { format!("Держите E: обыскать {}{push}", b.name()) } else if self.loot[&base].is_empty() { format!("Уже обыскано, пусто{push}") } else { format!("Держите E: взять оставшееся: {}{push}", self.names(&self.loot[&base])) });
                }
                _ => {}
            }
        }
        if self.mat_at(k).is_some() {
            return Some("Держите E: посмотреть под ковриком".into());
        }
        if let Some(s) = self.gate_hint(k) {
            // Шкаф, отодвинутый от двери, придвигают обратно.
            return Some(if self.prop_spot(k).is_some() { format!("{s}.  B: подпереть им дверь") } else { s });
        }
        if self.rope_top(k).is_some() {
            return Some("Держите E: смотать верёвку".into());
        }
        if self.target(k).is_none() && self.players[k].has(Item::Rope) > 0 && self.drop_line(k).is_some() {
            return Some("B: спустить верёвку".into());
        }
        if let Some(s) = self.opening_hint(k) {
            return Some(s);
        }
        if let Some(s) = self.water_hint(k) {
            return Some(s);
        }
        if self.players[k].slime < 5.0 && self.corpse(k).is_some() {
            let secs = self.rules.needs.slime.smear / self.rules.needs.slime.fade;
            return Some(format!("Держите E: измазаться слизью. {secs:.0} с зомби не узнают вас, если идти шагом"));
        }
        None
    }
    /// Высокая мебель занимает две клетки, вещи лежат в нижней.
    pub(crate) fn box_at(&self, c: Cell) -> Option<Cell> {
        [c, [c[0], c[1] - 1, c[2]]].into_iter().find(|c| self.loot.contains_key(c))
    }

    pub(crate) fn hands(&mut self, k: usize, dt: f32, i: &Input) {
        if i.throw {
            self.throw(k);
        }
        if i.trigger {
            self.trigger(k);
        }
        self.arms(k, dt, i);
        // Началась перезарядка: руки заняты.
        if self.players[k].act.is_some_and(|a| a.job.auto()) {
            return;
        }
        let t = self.target(k);
        if let Some((c, _)) = t.filter(|t| t.1.door()) {
            self.read_sign(k, self.door_base(c));
        }
        if i.switch {
            self.switch(k);
        }
        if i.board {
            self.board_up(k);
            // Дальше дело идёт само.
            if self.players[k].act.is_some_and(|a| a.job.auto()) {
                return;
            }
        }
        if i.press {
            if let Some(n) = self.looking_at_drop(k) {
                self.pick_up(k, n);
                return;
            }
            if let Some(n) = self.looking_at_trap(k) {
                let it = self.traps.remove(n).item;
                self.give_back(k, it);
                return;
            }
            if self.story_press(k) {
                return;
            }
            match t {
                Some((c, b)) if b.latched() => {
                    let c = self.door_base(c);
                    self.c.w.set_door(c, b.opened());
                    self.horde.traces.doors.push(c);
                    self.fx.push((Fx::Door, mid(c)));
                    let s = self.rules.sound(Sound::Door);
                    let r = if self.players[k].crouch { s.crouch.unwrap_or(s.radius) } else { s.radius };
                    self.noise(mid(c), Sound::Door, r);
                    return;
                }
                Some((_, B::Bed | B::Sofa)) => {
                    match self.cannot_sleep(k) {
                        Some(why) => self.say(k, why),
                        None => self.lie_down(k, false),
                    }
                    return;
                }
                Some((c, b)) if b.ajar() => {
                    let c = self.door_base(c);
                    if !self.leave_doorway(k, c) {
                        self.say(k, "Дверь не закрыть: в проёме стоят");
                        return;
                    }
                    // Со своим ключом дверь за собой запирают.
                    self.c.w.set_door(c, if self.players[k].keys.contains(&c) { b.bolted() } else { b.closed() });
                    self.horde.door_closed(c);
                    self.fx.push((Fx::Door, mid(c)));
                    return;
                }
                Some((c, _)) if self.at_car(c) => {
                    if let Some(n) = self.part_to_fit(k) {
                        let item = self.rules.car[n].0;
                        self.players[k].take(item, self.time);
                        self.parts[n] += 1;
                        self.horde.traces.work = Some(self.c.car);
                        let p = self.players[k].p;
                        self.fx.push((Fx::Loot, p));
                        let name = self.rules.item(item).name.to_lowercase();
                        self.say(k, format!("Готово: {name}"));
                        return;
                    }
                }
                Some((c, B::Sash)) => {
                    if let Some(at) = self.window_base(c).filter(|at| !self.blocked(*at) && !self.panes(*at).iter().any(|c| self.inside(*c, 1.0, None))) {
                        self.swing_sash(at, false);
                    }
                    return;
                }
                _ => {}
            }
        }
        // Действия с удержанием.
        let me = &self.players[k];
        let job: Option<(Cell, Job, f32)> = if !i.hold {
            None
        } else if let Some(m) = self.fallen_mate(k) {
            self.revive_job(k, m)
        } else if let Some(j) = self.story_job(k) {
            Some(j)
        } else {
            match t {
                Some((c, _)) if self.at_car(c) => self.car_ready().then_some((self.c.car, Job::StartCar, 18.0)),
                Some((c, B::Boards)) => Some((self.door_base(c), Job::Unboard, 2.5)),
                Some((_, B::Planks)) => self.window_at(k).map(|b| (b, Job::Unboard, 2.5)),
                Some((c, b)) if b.loot() => self.box_at(c).filter(|b| !self.opened.contains(b) || !self.loot[b].is_empty()).map(|b| (b, Job::Search, self.rules.loot.search)),
                Some((c, B::Gravel)) if self.players[k].has(Item::Stone) < 3 => Some((c, Job::Stone, 1.0)),
                _ if self.mat_at(k).is_some() => self.mat_at(k).map(|c| (c, Job::Mat, self.rules.ways.mat)),
                _ if self.water_job(k).is_some() => self.water_job(k),
                _ if self.gate(k).is_some_and(|(at, g)| !self.ways(k, at, g).is_empty()) => {
                    let (at, g) = self.gate(k).expect("преграда только что была");
                    self.way(k, &self.ways(k, at, g)).map(|n| (at, Job::Lock(n), self.rules.ways.list[n].secs))
                }
                _ if self.rope_top(k).is_some() => self.rope_top(k).map(|c| (c, Job::Coil, self.rules.ways.rope.coil)),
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
        self.story_work(k, job, c, had, dt);
        if matches!(job, Job::Search | Job::Revive(_)) && (had / 2.0) as i32 != ((had - dt) / 2.0) as i32 {
            self.sound(mid(c), Sound::Rustle);
        }
        if let Job::Lock(w) = job {
            // Удары слышно каждые полторы секунды.
            let l = &self.rules.ways.list[w];
            if l.knock && (had / 1.5) as i32 != ((had - dt) / 1.5) as i32 {
                let (r, s) = (l.noise, l.sound);
                self.fx.push((if self.c.w.get(c) == B::Grate { Fx::Clang } else { Fx::Boards }, mid(c)));
                self.noise(mid(c), s, r);
            }
        }
        if had < need {
            return;
        }
        self.players[k].act = None;
        match job {
            Job::StartCar => self.end = Some(End::Won),
            Job::Lock(w) => self.passed(k, c, w),
            Job::Mat => self.lift_mat(k, c),
            Job::Coil => self.coil(k, c),
            Job::Unboard => self.unboarded(k, c),
            Job::Search => {
                let first = self.opened.insert(c);
                self.horde.traces.boxes.push(c);
                self.fx.push((Fx::Loot, mid(c)));
                let note = self.c.notes.remove(&c);
                let keys = first && self.keys.contains_key(&c);
                self.rummage(k, c, note.is_some() || keys);
                if keys {
                    self.take_keys(k, c);
                }
                if let Some(n) = note {
                    self.share_note(k, n);
                }
            }
            Job::Fill(tap) => self.fill_bottle(k, tap),
            Job::Sip(tap) => self.sip(k, tap),
            // Эти идут без удержания, см. deeds.rs.
            Job::Use(_) | Job::Vault | Job::Reload | Job::Place(_) | Job::Board | Job::Prop | Job::Rope => {}
            Job::Revive(m) => self.revived(k, m),
            Job::Stone => self.give_back(k, Item::Stone),
            Job::Haul(_) | Job::Wall(_) | Job::Lamps | Job::Ignite => self.story_done(k, job),
            Job::Smear => {
                self.players[k].slime = self.rules.needs.slime.smear;
                self.say(k, "От вас пахнет ульем. Не бегайте и не подходите вплотную");
            }
        }
    }

    /// Окно разбито: теперь через него пролезет и человек, и улей.
    pub(crate) fn smash(&mut self, c: Cell) {
        self.break_pane(c);
        self.fx.push((Fx::Glass, mid(c)));
    }
    /// Стекло вынуто или выбито.
    pub(crate) fn break_pane(&mut self, c: Cell) {
        // Запомнить нижнюю клетку: окно потом можно заколотить.
        let mut low = c;
        while self.c.w.get([low[0], low[1] - 1, low[2]]) == B::Glass && low[1] > c[1] - 1 {
            low[1] -= 1;
        }
        self.windows.insert(low, false);
        self.horde.traces.leave(Clue::Window, low, self.time);
        for y in [c[1] - 1, c[1], c[1] + 1] {
            let k = [c[0], y, c[2]];
            if self.c.w.get(k) == B::Glass {
                self.c.w.set(k, B::Air);
            }
        }
        self.passage(&[c]);
    }
}
