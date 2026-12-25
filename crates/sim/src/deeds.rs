//! Дела, которые идут сами после нажатия (еда, лечение, перелезание), вода, сумка, сон.
//! Двери, ящики и оружие — в hands.rs.
use crate::arms::recoil;
use crate::player::fade;
use crate::*;

impl Game {
    pub(crate) fn deeds(&mut self, k: usize, dt: f32, i: &Input) {
        if let Some((it, n)) = i.drop {
            let n = n.min(self.players[k].has(it));
            if n > 0 {
                self.drop_item(k, it, n);
                self.tighten(k);
            }
        }
        if let Some((it, n)) = i.scrap {
            for _ in 0..n.min(self.players[k].has(it)) {
                self.players[k].take(it, self.time);
            }
            // Без рюкзака остальное могло перестать влезать.
            self.tighten(k);
        }
        if i.sleep {
            match self.cannot_sleep(k) {
                Some(why) => self.say(k, why),
                None => {
                    self.lie_down(k, false);
                    return;
                }
            }
        }
        if let Some(it) = i.item {
            self.begin(k, it);
        }
        let from = self.players[k].p;
        let Some(run) = carry_on(&mut self.players[k], &self.c.w, &self.rules, dt, i) else {
            self.hands(k, dt, i);
            return;
        };
        if run.stopped {
            if i.attack {
                self.hands(k, dt, i);
            }
            return;
        }
        let a = run.act;
        if matches!(a.job, Job::Board | Job::Wall(_)) && a.done as i32 != run.was as i32 {
            self.fx.push((Fx::Boards, mid(a.at)));
            self.sound(mid(a.at), Sound::Hammer);
        } else if a.job == Job::Prop && a.done as i32 != run.was as i32 {
            self.fx.push((Fx::Door, mid(a.at)));
            self.sound(mid(a.at), Sound::Drag);
        } else if (a.done / 2.0) as i32 != (run.was / 2.0) as i32 {
            self.sound(from, Sound::Rustle);
        }
        if a.done < a.need {
            return;
        }
        match a.job {
            Job::Use(it) => self.finish(k, it),
            Job::Reload => self.loaded(k),
            Job::Place(it) => self.place(k, it),
            Job::Board => self.boarded(k, a.at),
            Job::Wall(_) => self.story_done(k, a.job),
            Job::Prop => self.propped(k, a.at),
            Job::Rope => self.roped(k, a.at),
            Job::Vault => self.sound(from, Sound::Vault),
            _ => {}
        }
    }

    /// Начать использовать вещь. Оружие берут в руки сразу, даже бросив перезарядку прежнего.
    fn begin(&mut self, k: usize, it: Item) {
        let me = &mut self.players[k];
        if me.has(it) > 0 && me.weapon != Some(it) && self.rules.weapon(it).is_some() && me.act.is_some_and(|a| a.job == Job::Reload) {
            me.act = None;
        }
        let me = &self.players[k];
        if me.has(it) == 0 || me.act.is_some_and(|a| a.job.auto()) {
            return;
        }
        if self.rules.weapon(it).is_some() {
            let me = &mut self.players[k];
            if me.weapon != Some(it) {
                me.weapon = Some(it);
                me.sight = 0.0;
                me.draw = 0.0;
                me.swing = me.swing.max(0.35);
            }
            return;
        }
        if it == Item::Silencer {
            self.muffle(k);
            return;
        }
        if self.rules.rounds[it as usize].is_some() {
            self.choose_round(k, it);
            return;
        }
        if self.rules.bombs.throws.contains_key(&it) {
            self.players[k].toss = it;
            return;
        }
        if let Some(t) = self.rules.bombs.traps.get(&it) {
            let (at, need) = (cell(me.p), t.secs);
            self.players[k].act = Some(Act { at, job: Job::Place(it), done: 0.0, need });
            return;
        }
        if it == Item::Rope {
            self.begin_rope(k);
            return;
        }
        if it == Item::Tape {
            self.say(k, "Скотч клеят на закрытое окно снаружи, чтобы стекло не звенело");
            return;
        }
        let s = self.rules.item(it);
        if s.secs <= 0.0 {
            return;
        }
        let why = if s.cook && (me.has(Item::Burner) == 0 || me.has(Item::Water) + me.has(Item::RawWater) == 0) {
            Some("Чтобы сварить, нужны горелка и вода")
        } else if matches!(it, Item::Burner | Item::Tablets) && me.has(Item::RawWater) == 0 {
            Some("Нет сырой воды")
        } else if !s.eaten() && !matches!(it, Item::Burner | Item::Tablets) && !self.helps(k, it) {
            Some("Сейчас это не поможет")
        } else {
            None
        };
        if let Some(why) = why {
            self.say(k, why);
            return;
        }
        let (at, need) = (cell(me.p), s.secs);
        self.players[k].act = Some(Act { at, job: Job::Use(it), done: 0.0, need });
    }

    /// Время вышло: вещь потрачена и подействовала.
    fn finish(&mut self, k: usize, it: Item) {
        if self.players[k].has(it) == 0 {
            return;
        }
        let time = self.time;
        let s = self.rules.item(it).clone();
        let p = self.players[k].p;
        if matches!(it, Item::Burner | Item::Tablets) {
            // Пока кипело, воду могли выбросить.
            if self.players[k].take(Item::RawWater, time).is_none() {
                return;
            }
            self.players[k].put(Item::Water, 1, None);
            self.spend(k, it);
            self.fx.push((Fx::Drink, p));
            self.say(k, "Воду можно пить");
            return;
        }
        if s.cook {
            let w = if self.players[k].has(Item::RawWater) > 0 { Item::RawWater } else { Item::Water };
            if self.players[k].take(w, time).is_none() {
                return;
            }
            self.give_back(k, Item::Bottle);
            self.spend(k, Item::Burner);
        }
        let thing = self.players[k].take(it, time).flatten();
        if !s.eaten() {
            self.cure(k, it);
            self.fx.push((Fx::Loot, p));
            return;
        }
        let bad = thing.is_some_and(|t| t.rotten(time));
        let me = &mut self.players[k];
        me.food = (me.food + s.food * if bad { 0.5 } else { 1.0 }).min(100.0);
        me.water = (me.water + s.water).min(100.0);
        if let Some(e) = s.empty {
            self.give_back(k, e);
        }
        if s.raw || bad {
            let t = if s.raw { self.rules.needs.raw.clone() } else { self.rules.needs.rotten.clone() };
            self.taint(k, &t);
        }
        self.fx.push((Fx::Drink, p));
    }

    fn taint(&mut self, k: usize, t: &rules::Taint) {
        if self.rng.chance(t.chance) {
            let h = &mut self.players[k].health;
            h.poison = (h.poison + t.dose).min(100.0);
            self.say(k, "Крутит живот. Поможет активированный уголь");
        }
    }

    /// Потратить одну часть горелки или пачки таблеток.
    pub(crate) fn spend(&mut self, k: usize, it: Item) {
        let uses = self.rules.item(it).uses.max(1) as f32;
        let me = &mut self.players[k];
        let Some(n) = me.pick_thing(it, self.time) else { return };
        me.things[n].wear -= 1.0 / uses;
        if me.things[n].wear < 0.5 / uses {
            me.take(it, self.time);
            self.say(k, match it {
                Item::Burner => "Газ в горелке кончился",
                Item::Tape => "Скотч кончился",
                _ => "Таблетки для воды кончились",
            });
        }
    }

    /// Положить в сумку, а если нет места — под ноги.
    pub(crate) fn give_back(&mut self, k: usize, it: Item) {
        if self.gain(k, it, 1) > 0 {
            self.drops.push(Drop { p: self.players[k].p, item: it, n: 1, thing: None });
        }
    }
    /// Сняли рюкзак: лишнее падает на землю, начиная с самого объёмного.
    fn tighten(&mut self, k: usize) {
        loop {
            let me = &self.players[k];
            if me.litres(&self.rules) <= me.room(&self.rules) + 1e-3 {
                return;
            }
            let big = ALL_ITEMS.into_iter().filter(|i| me.has(*i) > 0 && self.rules.item(*i).l > 0.0 && me.weapon != Some(*i)).max_by(|a, b| self.rules.item(*a).l.total_cmp(&self.rules.item(*b).l));
            let Some(i) = big else { return };
            self.drop_item(k, i, 1);
        }
    }

    pub(crate) fn names(&self, v: &[Item]) -> String {
        v.iter().map(|i| self.rules.item(*i).name.to_lowercase()).collect::<Vec<_>>().join(", ")
    }

    /// Забрать из ящика всё, что влезает. Остальное лежит там дальше.
    pub(crate) fn rummage(&mut self, k: usize, c: Cell, note: bool) {
        let got = self.loot.get_mut(&c).map(std::mem::take).unwrap_or_default();
        if got.is_empty() && !note {
            self.say(k, "Пусто");
        }
        let mut left = vec![];
        // Пачки одних и тех же патронов называются одной строкой.
        let mut packs: Vec<(Item, u32)> = vec![];
        for it in got {
            if self.players[k].fits(it, &self.rules) == 0 {
                left.push(it);
                continue;
            }
            // Патроны и стрелы лежат россыпью: от одной штуки до pack.
            let n = self.rng.range(1, self.rules.item(it).pack as i32 + 1) as u32;
            let extra = self.gain(k, it, n);
            if extra > 0 {
                self.drops.push(Drop { p: self.players[k].p, item: it, n: extra, thing: None });
            }
            if self.rules.weapon(it).is_some_and(|w| w.equip) && self.players[k].weapon.is_none() {
                self.players[k].weapon = Some(it);
            }
            if self.rules.item(it).pack > 1 {
                match packs.iter_mut().find(|p| p.0 == it) {
                    Some(p) => p.1 += n,
                    None => packs.push((it, n)),
                }
                continue;
            }
            let old = self.players[k].things.last().filter(|t| t.item == it).copied();
            let name = self.label(it, old.as_ref());
            self.say(k, format!("Нашли: {name}"));
        }
        for (it, n) in packs {
            let name = self.label(it, None);
            self.say(k, if n > 1 { format!("Нашли: {name}, {n}") } else { format!("Нашли: {name}") });
        }
        if !left.is_empty() {
            let mut once = left.clone();
            once.sort_unstable_by_key(|i| *i as usize);
            once.dedup();
            self.say(k, format!("Не влезло: {}", self.names(&once)));
            self.loot.insert(c, left);
        }
    }

    /// Вода перед игроком: клетка и признак «из крана».
    fn water_at(&self, k: usize) -> Option<(Cell, bool)> {
        let me = &self.players[k];
        let (c, _, _) = self.c.w.ray(me.eye(), me.dir(), 3.0, |b| b == B::Water || b.grab())?;
        match self.c.w.get(c) {
            B::Water => Some((c, false)),
            B::Bath | B::Sink if self.time < self.rules.needs.tap => Some((c, true)),
            _ => None,
        }
    }
    pub(crate) fn water_job(&self, k: usize) -> Option<(Cell, Job, f32)> {
        let (c, tap) = self.water_at(k)?;
        let me = &self.players[k];
        if me.has(Item::Bottle) > 0 {
            Some((c, Job::Fill(tap), 2.5))
        } else {
            (me.water < 95.0).then_some((c, Job::Sip(tap), 2.0))
        }
    }
    pub(crate) fn water_hint(&self, k: usize) -> Option<String> {
        let (_, job, _) = self.water_job(k)?;
        Some(
            match job {
                Job::Fill(true) => "Держите E: набрать воды. Скоро её отключат",
                Job::Fill(_) => "Держите E: набрать речной воды. Сырую пить опасно",
                Job::Sip(true) => "Держите E: пить из крана",
                _ => "Держите E: пить из реки, можно отравиться",
            }
            .into(),
        )
    }
    pub(crate) fn fill_bottle(&mut self, k: usize, tap: bool) {
        self.players[k].take(Item::Bottle, self.time);
        self.players[k].put(if tap { Item::Water } else { Item::RawWater }, 1, None);
        let p = self.players[k].p;
        self.fx.push((Fx::Drink, p));
    }
    pub(crate) fn sip(&mut self, k: usize, tap: bool) {
        let sip = self.rules.needs.sip;
        let me = &mut self.players[k];
        me.water = (me.water + sip).min(100.0);
        let p = me.p;
        self.fx.push((Fx::Drink, p));
        if !tap {
            let t = self.rules.needs.raw.clone();
            self.taint(k, &t);
        }
    }
}

/// Клетка, куда можно залезть: перед игроком препятствие ровно в два блока, сверху свободно.
pub(crate) fn ledge(me: &Player, w: &World, r: &Rules, i: &Input) -> Option<Cell> {
    if !me.ground || me.crouch || i.go[1] <= 0.1 || me.stamina < r.needs.stamina.vault || !me.health.can_run() {
        return None;
    }
    let (s, c) = math::sin_cos(me.yaw);
    let y = (me.p[1] + 0.02).floor() as i32;
    let f = cell([me.p[0] - s * 0.75, y as f32, me.p[2] - c * 0.75]);
    let solid = |c: Cell| w.get(c).solid();
    let here = cell(me.p);
    let open = |b: B| b.solid() && !b.door() && !matches!(b, B::Planks | B::Glass | B::Prop);
    let two = open(w.get([f[0], y + 1, f[2]])) && solid([f[0], y, f[2]]);
    let clear = !solid([f[0], y + 2, f[2]]) && !solid([f[0], y + 3, f[2]]) && !solid([here[0], y + 2, here[2]]) && !solid([here[0], y + 3, here[2]]);
    (two && clear).then_some([f[0], y + 2, f[2]])
}

/// Шаг дела, которое идёт само. Дело кончилось, когда `act.done` дошло до `act.need`.
struct Run {
    act: Act,
    /// Сколько было сделано до этого шага.
    was: f32,
    stopped: bool,
}

/// Перелезание и прочие дела, которые идут сами: начало, ход, прерывание. None — ничего само не идёт.
fn carry_on(me: &mut Player, w: &World, r: &Rules, dt: f32, i: &Input) -> Option<Run> {
    if i.jump
        && me.act.is_none_or(|a| !a.job.auto())
        && let Some(top) = ledge(me, w, r, i)
    {
        me.act = Some(Act { at: top, job: Job::Vault, done: 0.0, need: 0.9 });
        me.stamina -= r.needs.stamina.vault;
    }
    let a = me.act.filter(|a| a.job.auto())?;
    // Руки заняты другим: начатый замах пропал.
    me.blow = None;
    // Прервать можно ударом, новым действием или шагом; удар по игроку прерывает сам.
    let go = i.go[0].abs() + i.go[1].abs() > 0.1;
    let hit = me.hurt > 0.9;
    // Из пустого или заклинившего оружия не выстрелить: удержание огня перезарядке не мешает.
    let shoot = i.attack && !(a.job == Job::Reload && me.armed().is_some_and(|t| t.load == 0 || t.jammed));
    let stop = match a.job {
        Job::Vault => hit,
        j => hit || shoot || i.press || (go && a.done > 0.3 && !j.mobile(r)),
    };
    if stop {
        me.act = None;
        return Some(Run { act: a, was: a.done, stopped: true });
    }
    let act = Act { done: a.done + dt, ..a };
    me.act = Some(act).filter(|a| a.done < a.need);
    if me.act.is_none() && a.job == Job::Vault {
        me.p = mid(a.at);
        me.vy = 0.0;
    }
    Some(Run { act, was: a.done, stopped: false })
}

/// Шаг одного человека без остальной партии: движение, силы, замах, отдача, натяжение лука, перелезание —
/// всё, что не зависит от случая и от других. Клиент в сети предсказывает этим свои движения, пока не пришёл
/// ответ сервера. Совпадение с настоящим шагом проверяет tests/foresee.rs.
pub fn foresee(me: &mut Player, w: &World, r: &Rules, dt: f32, i: &Input, out: &mut Vec<Made>) {
    if !me.up() {
        return;
    }
    let asleep = me.asleep.is_some();
    let i = if asleep { Input::idle(me) } else { *i };
    let from = out.len();
    walk(me, w, r, dt, &i, out);
    if out[from..].iter().any(|m| matches!(m, Made::Fall(..))) {
        me.hurt = 1.0;
    }
    fade(me, r, dt);
    if asleep || carry_on(me, w, r, dt, &i).is_some_and(|run| !(run.stopped && i.attack)) {
        return;
    }
    recoil(me, r, dt, &i);
    if !i.hold && me.act.is_some_and(|a| !a.job.auto()) {
        me.act = None;
    }
}
