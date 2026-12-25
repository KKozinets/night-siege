//! Оружие: удары, выстрелы, перезарядка, осечки, луки и полёт стрел. Числа в data/weapons.ron.
use crate::rules::Weapon;
use crate::*;

/// Стрела или болт в полёте.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Shaft {
    pub p: V3,
    pub v: V3,
    pub item: Item,
    pub damage: f32,
    pub stealth: f32,
    pub by: usize,
}

/// Замах холодным оружием: пошёл, но ещё не долетел.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Blow {
    /// Сколько секунд до касания.
    pub left: f32,
    /// Сила: 1 у здорового и отдохнувшего.
    pub force: f32,
    /// Что было в руках. Сменил оружие — замах пропал.
    pub with: Option<Item>,
}

/// Достанет ли удар этим оружием тело с ногами в `foot`: сколько до него вдоль взгляда и на какой высоте от ног касание.
/// Тело достают в любом месте от голеней до головы: со ступеньки выше грудь дальше, чем голова.
fn meets(w: &Weapon, o: V3, d: V3, foot: V3) -> Option<(f32, f32)> {
    [1.1, 1.6, 0.6].into_iter().find_map(|h| {
        let v: V3 = [foot[0] - o[0], foot[1] + h - o[1], foot[2] - o[2]];
        let along = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
        let miss = (v.iter().map(|x| x * x).sum::<f32>() - along * along).max(0.0).sqrt();
        (along > 0.0 && along < w.reach && miss < w.aim).then_some((along, o[1] + d[1] * along - foot[1]))
    })
}

/// Во что упрётся удар: тело (номер, сколько до него вдоль взгляда, высота касания) или блок (клетка, расстояние).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Body(usize, f32, f32),
    Block(Cell, f32),
    Air,
}
/// Что достанет удар этим оружием из точки `o` по взгляду `d`. `bodies` — номера и ноги живых тел.
/// По этому же правилу клиент показывает у прицела, что тело в пределах удара, и ведёт руку до цели.
pub fn touch(w: &Weapon, world: &World, o: V3, d: V3, bodies: impl Iterator<Item = (usize, V3)>) -> Touch {
    let mut best: Option<(f32, usize, f32)> = None;
    for (i, p) in bodies {
        if math::hypot(p[0] - o[0], p[2] - o[2]) > w.reach + w.aim {
            continue;
        }
        let foot = [p[0], p[1] + ground::lift(&|c| world.get(c), p), p[2]];
        if let Some((along, h)) = meets(w, o, d, foot)
            && best.is_none_or(|x| along < x.0)
        {
            best = Some((along, i, h));
        }
    }
    let wall = world.ray(o, d, w.reach, |b| b.solid() && !b.rail() && !b.leafy());
    match (best, wall) {
        (Some((along, i, h)), wall) if wall.is_none_or(|w| w.2 > along - 0.4) => Touch::Body(i, along, h),
        (_, Some((c, _, t))) => Touch::Block(c, t),
        _ => Touch::Air,
    }
}

/// Куда попали.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Head,
    Torso,
    Leg,
}
impl Zone {
    /// По высоте над ногами тела.
    fn at(h: f32) -> Self {
        if h > 1.42 {
            Zone::Head
        } else if h < 0.75 {
            Zone::Leg
        } else {
            Zone::Torso
        }
    }
}

impl Player {
    /// Оружие в руках со своим состоянием.
    pub fn armed(&self) -> Option<&Thing> {
        self.weapon.and_then(|w| self.things.iter().find(|t| t.item == w))
    }
    fn armed_mut(&mut self) -> Option<&mut Thing> {
        self.weapon.and_then(|w| self.things.iter_mut().find(|t| t.item == w))
    }
    /// Во сколько раз поднятое к глазам оружие и ход меняют разброс.
    fn sway(&self, w: &Weapon) -> f32 {
        (1.0 - (1.0 - w.steady) * self.sight) * if self.moving { 1.8 } else { 1.0 }
    }
    /// На сколько радиан пуля может уйти от прицела сейчас: увод после выстрелов, раны, ход, поза и прицеливание.
    pub fn spread(&self, w: &Weapon) -> f32 {
        (w.spread + self.kick) * self.sway(w) / self.health.grip() * if self.crouch { 0.7 } else { 1.0 }
    }
}

impl Game {
    /// Ближайшее тело на луче: расстояние, номер, место попадания. Тело — столб с головой.
    pub(crate) fn trace(&self, o: V3, d: V3, max: f32) -> Option<(f32, usize, Zone)> {
        let mut best: Option<(f32, usize, Zone)> = None;
        let flat = d[0] * d[0] + d[2] * d[2];
        for (i, b) in self.horde.bodies.iter().enumerate() {
            if !b.alive() {
                continue;
            }
            let v = [b.p[0] - o[0], b.p[2] - o[2]];
            // Ближайшая точка луча к оси тела, вид сверху.
            let t = if flat > 1e-6 { ((v[0] * d[0] + v[1] * d[2]) / flat).max(0.0) } else { 0.0 };
            if t > max + 0.3 || best.is_some_and(|b| b.0 <= t) {
                continue;
            }
            let miss = math::hypot(d[0] * t - v[0], d[2] * t - v[1]);
            if miss >= 0.3 {
                continue;
            }
            // Тело стоит на нарисованной земле, туда и целятся.
            let h = o[1] + d[1] * t - b.p[1] - ground::lift(&|c| self.c.w.get(c), b.p);
            let zone = Zone::at(h);
            let wide = if zone == Zone::Head { 0.17 } else { 0.3 };
            if (0.0..1.78).contains(&h) && miss < wide {
                best = Some((t, i, zone));
            }
        }
        best
    }

    /// Урон телу от человека k. melee — у холодного: насколько сильнее обычного оно сбивает с толку. Возвращает, убито ли тело.
    pub(crate) fn wound_body(&mut self, k: usize, i: usize, damage: f32, zone: Zone, stealth: f32, melee: Option<f32>) -> bool {
        let z = self.rules.zones.clone();
        let b = &self.horde.bodies[i];
        let unaware = b.aware < 0.5 && b.mode != Mode::Chase;
        let sure = unaware && stealth > 0.0 && self.rng.chance(stealth);
        let mul = match zone {
            Zone::Head if melee.is_some() => z.head_melee,
            Zone::Head => z.head,
            Zone::Torso => 1.0,
            Zone::Leg => z.leg,
        } * match zone {
            // Каска и бронежилет.
            Zone::Head => self.rules.horde.breeds.of(b.breed).head,
            Zone::Torso => self.rules.horde.breeds.of(b.breed).torso,
            Zone::Leg => 1.0,
        } * if unaware && stealth > 0.0 { z.back } else { 1.0 };
        let s = self.hive(|h, env| h.strike(i, damage * mul, sure, melee.unwrap_or(1.0), env));
        if s.dead {
            self.players[k].kills += 1;
        } else if zone == Zone::Leg {
            let b = &mut self.horde.bodies[i];
            let kind = self.rules.horde.breeds.of(b.breed);
            b.stun = b.stun.max(z.leg_stun * kind.daze);
            let k = damage * z.leg / kind.hp * z.leg_lame;
            self.horde.maim(i, k);
        }
        s.dead
    }

    /// Ход оружия за кадр: удар, выстрел, натяжение лука.
    pub(crate) fn arms(&mut self, k: usize, dt: f32, i: &Input) {
        if let Some(force) = landing(&mut self.players[k], dt) {
            self.connect(k, force);
        }
        let w = self.players[k].weapon.and_then(|w| self.rules.weapon(w)).cloned();
        match (pull(&mut self.players[k], w.as_ref(), dt, i), &w) {
            (Pull::Busy, _) => return,
            (Pull::Loose(drawn), Some(w)) => {
                self.loose(k, w, w.ammo[0], drawn);
                return;
            }
            _ => {}
        }
        if i.reload {
            self.reload(k);
        }
        if i.attack && self.players[k].swing <= 0.0 {
            self.attack(k, w);
        }
    }

    fn attack(&mut self, k: usize, w: Option<Weapon>) {
        let Some(w) = w.filter(|w| !w.melee() && w.draw <= 0.0) else {
            let w = self.players[k].weapon.and_then(|i| self.rules.weapon(i)).filter(|w| w.melee()).cloned();
            self.blow(k, w);
            return;
        };
        let me = &self.players[k];
        let t = *me.armed().expect("оружие в руках есть в сумке");
        if t.jammed {
            self.players[k].swing = 0.3;
            let p = self.players[k].p;
            self.fx.push((Fx::Click, p));
            self.say(k, "Заклинило. Перезарядка выбросит патрон");
            return;
        }
        if t.load == 0 {
            if w.ammo.iter().any(|a| me.has(*a) > 0) {
                self.reload(k);
            } else {
                // Патронов нет: бьют чем есть.
                self.blow(k, None);
            }
            return;
        }
        self.fire(k, &w, t);
    }

    fn fire(&mut self, k: usize, w: &Weapon, t: Thing) {
        let round = t.round.unwrap_or(w.ammo[0]);
        let jam = w.jam * (1.0 - t.wear) * (1.0 - t.wear);
        let jammed = jam > 0.0 && self.rng.chance(jam);
        let shots = self.rules.item(Item::Silencer).uses.max(1) as f32;
        let me = &mut self.players[k];
        let (o, d, p) = (me.eye(), me.dir(), me.p);
        let spread = me.spread(w);
        shoot(me, w);
        let gun = me.armed_mut().expect("оружие в руках есть в сумке");
        gun.load -= 1;
        gun.jammed = jammed;
        gun.wear -= w.wear;
        let muffled = gun.muffler.is_some();
        if let Some(m) = &mut gun.muffler {
            *m -= 1.0 / shots;
            if *m <= 0.0 {
                gun.muffler = None;
            }
        }
        let (broke, lost) = (gun.wear <= 0.0, muffled && gun.muffler.is_none());
        if w.speed > 0.0 {
            self.fx.push((Fx::Bow, p));
            self.launch(k, w, round, 1.0, spread);
        } else {
            self.fx.push((Fx::Shot, p));
            self.horde.traces.leave(Clue::Shells, cell(p), self.time);
            let spec = self.rules.rounds[round as usize].clone().expect("патрон описан в weapons.ron");
            for _ in 0..spec.pellets {
                let d = self.scatter(d, spread + spec.spread);
                self.bullet(k, o, d, w.damage * spec.damage, spec.near, w.reach);
            }
        }
        if let Some(s) = w.sound {
            let r = self.rules.sound(s).radius * if muffled { self.rules.muffled } else { 1.0 };
            self.noise(p, s, r);
        }
        if lost {
            self.say(k, "Глушитель прогорел");
        }
        if broke {
            self.snap(k);
        }
    }

    /// Отклонить направление в пределах разброса.
    fn scatter(&mut self, d: V3, spread: f32) -> V3 {
        let (a, r) = (self.rng.f() * std::f32::consts::TAU, self.rng.f().sqrt() * spread);
        let (s, c) = math::sin_cos(a);
        // Два направления поперёк взгляда.
        let l = math::hypot(d[0], d[2]).max(1e-4);
        let side = [d[2] / l, 0.0, -d[0] / l];
        let up = [-d[1] * d[0] / l, l, -d[1] * d[2] / l];
        let v: V3 = std::array::from_fn(|i| d[i] + (side[i] * c + up[i] * s) * r);
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / l)
    }

    /// Пуля летит мгновенно: бьёт стёкла на пути, взрывает баллоны, попадает в тело или в стену.
    fn bullet(&mut self, k: usize, o: V3, d: V3, damage: f32, near: f32, reach: f32) {
        for _ in 0..4 {
            let wall = self.c.w.ray(o, d, reach, |b| b.solid() && !b.rail() && !b.leafy());
            let far = wall.map_or(reach, |w| w.2);
            let body = self.trace(o, d, far);
            if let Some(n) = self.tank_on_ray(o, d, body.map_or(far, |b| b.0)) {
                self.set_off(n);
                return;
            }
            if let Some((t, i, zone)) = body {
                let fall = near / near.max(t);
                self.wound_body(k, i, damage * fall, zone, 0.0, None);
                return;
            }
            match wall {
                Some((c, ..)) if self.c.w.get(c) == B::Glass => self.break_glass(c),
                Some((_, _, t)) => {
                    self.fx.push((Fx::Chip, into(o, d, t)));
                    return;
                }
                None => return,
            }
        }
    }

    /// На сколько блоков от себя человек достаёт тем, что в руках: для ботов. Стреляющим без патронов бьют, как кулаком.
    pub(crate) fn arm(&self, k: usize) -> f32 {
        let w = self.players[k].weapon.and_then(|w| self.rules.weapon(w)).filter(|w| w.melee());
        // Целят в грудь, она ниже глаз: по земле выходит чуть меньше.
        w.unwrap_or(&self.rules.fists).reach - 0.1
    }

    /// Начать удар холодным оружием или кулаком. Урон наносит `connect`, когда оружие долетит.
    fn blow(&mut self, k: usize, w: Option<Weapon>) {
        let w = w.unwrap_or_else(|| self.rules.fists.clone());
        let me = &mut self.players[k];
        swing(me, &w);
        let p = me.p;
        self.fx.push((Fx::Swing, p));
    }

    /// Оружие долетело: ближайшее тело перед глазами получает удар.
    fn connect(&mut self, k: usize, force: f32) {
        let me = &self.players[k];
        let own = me.weapon.and_then(|i| self.rules.weapon(i)).filter(|w| w.melee()).cloned();
        let w = own.clone().unwrap_or_else(|| self.rules.fists.clone());
        let own = own.is_some();
        let (o, d) = (me.eye(), me.dir());
        let bodies = self.horde.bodies.iter().enumerate().filter(|b| b.1.alive()).map(|(i, b)| (i, b.p));
        match touch(&w, &self.c.w, o, d, bodies) {
            Touch::Body(i, _, h) => {
                let at = self.horde.bodies[i].p;
                self.wound_body(k, i, w.damage * force, Zone::at(h), w.stealth, Some(w.daze));
                if w.thud > 0.0 {
                    self.noise(at, Sound::Thud, w.thud);
                }
                if own {
                    let t = self.players[k].armed_mut().expect("оружие в руках есть в сумке");
                    t.wear -= w.wear;
                    if t.wear <= 0.0 {
                        self.snap(k);
                    }
                }
            }
            Touch::Block(c, _) if self.c.w.get(c) == B::Glass => self.break_glass(c),
            Touch::Block(_, t) => self.fx.push((Fx::Knock, into(o, d, t))),
            Touch::Air => {}
        }
    }

    /// Оружие в руках сломалось совсем.
    fn snap(&mut self, k: usize) {
        let Some(w) = self.players[k].weapon else { return };
        let me = &mut self.players[k];
        if let Some(n) = me.things.iter().position(|t| t.item == w) {
            me.things.remove(n);
            me.bag[w as usize] -= 1;
        }
        if me.has(w) == 0 {
            me.weapon = None;
        }
        let name = self.rules.item(w).name.clone();
        self.say(k, format!("Сломалось: {}", name.to_lowercase()));
    }

    fn break_glass(&mut self, c: Cell) {
        self.smash(c);
        self.sound(mid(c), Sound::Window);
    }

    // Перезарядка.

    pub(crate) fn reload(&mut self, k: usize) {
        let me = &mut self.players[k];
        let Some(act) = reloading(me, &self.rules) else { return };
        me.act = Some(act);
        let p = me.p;
        self.fx.push((Fx::Reload, p));
        self.sound(p, Sound::Reload);
    }
    /// Время перезарядки вышло.
    pub(crate) fn loaded(&mut self, k: usize) {
        let time = self.time;
        let round = round_for(&self.players[k], &self.rules);
        let me = &mut self.players[k];
        let Some(w) = me.weapon.and_then(|w| self.rules.weapon(w)).cloned() else { return };
        let Some(t) = me.armed_mut() else { return };
        if t.jammed {
            t.jammed = false;
            t.load = t.load.saturating_sub(1);
            return;
        }
        let Some(r) = round else { return };
        // Другой патрон: старые возвращаются в сумку.
        let back = if t.round == Some(r) { 0 } else { std::mem::take(&mut t.load) };
        let old = t.round.replace(r);
        let free = w.mag - t.load;
        if back > 0
            && let Some(o) = old
        {
            me.bag[o as usize] += back;
        }
        let n = if w.single { 1 } else { free }.min(me.has(r)).min(free);
        for _ in 0..n {
            me.take(r, time);
        }
        let t = me.armed_mut().expect("оружие в руках есть в сумке");
        t.load += n;
        // По одному патрону: продолжает, пока не полно.
        if w.single && t.load < w.mag && me.has(r) > 0 {
            self.reload(k);
        }
    }
    /// Выбрать патрон для оружия в руках: старые вернутся в сумку при перезарядке.
    pub(crate) fn choose_round(&mut self, k: usize, r: Item) {
        let me = &self.players[k];
        let fits = me.weapon.and_then(|w| self.rules.weapon(w)).is_some_and(|w| w.mag > 0 && w.ammo.contains(&r));
        let Some(t) = me.armed().copied().filter(|_| fits) else { return };
        if t.round != Some(r) {
            if let Some(old) = t.round {
                self.players[k].bag[old as usize] += t.load;
            }
            let t = self.players[k].armed_mut().expect("оружие в руках есть в сумке");
            t.load = 0;
            t.round = Some(r);
        }
        self.reload(k);
    }
    /// Надеть или снять глушитель.
    pub(crate) fn muffle(&mut self, k: usize) {
        let ok = self.players[k].weapon.and_then(|w| self.rules.weapon(w)).is_some_and(|w| w.muffle);
        let Some(t) = self.players[k].armed().copied().filter(|_| ok) else {
            self.say(k, "На это глушитель не надеть");
            return;
        };
        let time = self.time;
        let me = &mut self.players[k];
        if let Some(m) = t.muffler {
            me.armed_mut().expect("оружие").muffler = None;
            me.put(Item::Silencer, 1, Some(Thing { wear: m, ..Thing::new(Item::Silencer) }));
        } else if let Some(Some(s)) = me.take(Item::Silencer, time) {
            me.armed_mut().expect("оружие").muffler = Some(s.wear);
        }
    }

    // Стрелы.

    fn loose(&mut self, k: usize, w: &Weapon, ammo: Item, drawn: f32) {
        let time = self.time;
        let me = &mut self.players[k];
        me.take(ammo, time);
        release(me, w);
        let shake = if me.stamina < 20.0 { 2.5 } else { 1.0 } * me.sway(w) / me.health.grip();
        let p = me.p;
        if let Some(t) = me.armed_mut() {
            t.wear -= w.wear;
        }
        let broke = me.armed().is_some_and(|t| t.wear <= 0.0);
        self.fx.push((Fx::Bow, p));
        self.launch(k, w, ammo, drawn, w.spread * shake);
        if let Some(s) = w.sound {
            self.sound(p, s);
        }
        if broke {
            self.snap(k);
        }
    }
    fn launch(&mut self, k: usize, w: &Weapon, item: Item, power: f32, spread: f32) {
        let me = &self.players[k];
        let (o, d) = (me.eye(), me.dir());
        let d = self.scatter(d, spread);
        self.shafts.push(Shaft { p: o, v: d.map(|x| x * w.speed * power), item, damage: w.damage * power, stealth: w.stealth, by: k });
    }
    pub(crate) fn shafts_fly(&mut self, dt: f32) {
        for mut s in std::mem::take(&mut self.shafts) {
            s.v[1] -= 9.8 * dt;
            let l = (s.v[0] * s.v[0] + s.v[1] * s.v[1] + s.v[2] * s.v[2]).sqrt();
            let d = s.v.map(|x| x / l);
            let wall = self.c.w.ray(s.p, d, l * dt, |b| b.solid() && !b.rail() && !b.leafy());
            let far = wall.map_or(l * dt, |w| w.2);
            let odds = self.rules.arrow_break.clone();
            if let Some((_, i, zone)) = self.trace(s.p, d, far) {
                let at = self.horde.bodies[i].p;
                self.wound_body(s.by, i, s.damage, zone, s.stealth, None);
                if !self.rng.chance(odds.body) {
                    self.drops.push(Drop { p: at, item: s.item, n: 1, thing: None });
                }
            } else if let Some((c, prev, t)) = wall {
                if self.c.w.get(c) == B::Glass {
                    self.break_glass(c);
                    s.p = std::array::from_fn(|i| s.p[i] + d[i] * t);
                    s.v = s.v.map(|x| x * 0.7);
                    self.shafts.push(s);
                } else if !self.rng.chance(odds.wall) {
                    let hit: V3 = std::array::from_fn(|i| s.p[i] + d[i] * (t - 0.05).max(0.0));
                    let p = if cell(hit) == prev { hit } else { mid(prev) };
                    self.drops.push(Drop { p, item: s.item, n: 1, thing: None });
                }
            } else {
                s.p = std::array::from_fn(|i| s.p[i] + s.v[i] * dt);
                if s.p[1] > 0.0 {
                    self.shafts.push(s);
                }
            }
        }
    }
}

// Правила оружия, для которых хватает самого человека: по ним же клиент предсказывает (`foresee`).

/// Что с луком в этот шаг.
enum Pull {
    /// Натягивается или отдыхает: больше оружие ничего не делает.
    Busy,
    /// Тетиву отпустили на такой доле натяжения.
    Loose(f32),
    /// В руках не лук или нет стрел.
    Free,
}

fn pull(me: &mut Player, w: Option<&Weapon>, dt: f32, i: &Input) -> Pull {
    me.kick = (me.kick - dt * 0.12).max(0.0);
    let Some(w) = w.filter(|w| w.draw > 0.0) else {
        me.draw = 0.0;
        return Pull::Free;
    };
    let arrows = me.has(w.ammo[0]) > 0;
    if i.attack && me.swing <= 0.0 && arrows {
        me.draw = (me.draw + dt / w.draw * me.health.grip()).min(1.0);
        // Держать натянутым тяжело.
        me.stamina = (me.stamina - dt * 6.0).max(0.0);
        return Pull::Busy;
    }
    let drawn = std::mem::take(&mut me.draw);
    if drawn > 0.35 && !i.attack {
        Pull::Loose(drawn)
    } else if arrows {
        Pull::Busy
    } else {
        Pull::Free
    }
}
fn release(me: &mut Player, w: &Weapon) {
    me.swing = w.cooldown;
    me.stamina = (me.stamina - w.stamina).max(0.0);
}
fn shoot(me: &mut Player, w: &Weapon) {
    me.swing = w.cooldown;
    // Приклад в плече, оружие у глаз: ствол уводит слабее.
    me.kick = (me.kick + w.kick * (1.0 - (1.0 - w.steady) * 0.6 * me.sight)).min(0.2);
}
/// Замах холодным оружием: без сил он дольше, а удар слабее; больная рука тоже бьёт слабее.
fn swing(me: &mut Player, w: &Weapon) {
    let tired = if me.stamina < w.stamina { 0.6 } else { 1.0 };
    me.swing = w.cooldown / tired;
    me.stamina = (me.stamina - w.stamina).max(0.0);
    me.blow = Some(Blow { left: w.lead / tired, force: me.health.grip() * tired, with: me.weapon });
}
/// Ход замаха. Сила удара, если оружие в этот шаг долетело.
fn landing(me: &mut Player, dt: f32) -> Option<f32> {
    let b = me.blow.filter(|b| b.with == me.weapon).map(|b| Blow { left: b.left - dt, ..b });
    me.blow = b.filter(|b| b.left > 0.0);
    b.filter(|b| b.left <= 0.0).map(|b| b.force)
}
/// Точка чуть в глубине того, во что упёрся луч: по ней видно и блок, и место на нём.
fn into(o: V3, d: V3, t: f32) -> V3 {
    std::array::from_fn(|i| o[i] + d[i] * (t + 0.03))
}
/// Долетит ли замах за этот шаг: сервер перед этим ставит тела туда, где их видит бьющий.
pub fn lands(me: &Player, dt: f32) -> bool {
    me.blow.is_some_and(|b| b.left - dt <= 0.0)
}

/// Чем зарядить: выбранным, иначе первым подходящим из сумки.
fn round_for(me: &Player, r: &Rules) -> Option<Item> {
    let w = me.weapon.and_then(|w| r.weapon(w))?;
    let want = me.armed().and_then(|t| t.round).filter(|r| me.has(*r) > 0);
    want.or_else(|| w.ammo.iter().copied().find(|a| me.has(*a) > 0))
}
/// Перезарядка, если она нужна и руки свободны.
fn reloading(me: &Player, r: &Rules) -> Option<Act> {
    let w = me.weapon.and_then(|w| r.weapon(w)).filter(|w| w.mag > 0)?;
    let t = me.armed()?;
    if me.act.is_some_and(|a| a.job.auto()) {
        return None;
    }
    let need = if t.jammed {
        1.2
    } else if t.load < w.mag && round_for(me, r).is_some() {
        w.reload
    } else {
        return None;
    };
    Some(Act { at: cell(me.p), job: Job::Reload, done: 0.0, need: need / me.health.grip() })
}

/// То же, что `Game::arms` делает с самим человеком: замах, отдача, натяжение, начало перезарядки.
pub(crate) fn recoil(me: &mut Player, r: &Rules, dt: f32, i: &Input) {
    landing(me, dt);
    let w = me.weapon.and_then(|w| r.weapon(w));
    match (pull(me, w, dt, i), w) {
        (Pull::Busy, _) => return,
        (Pull::Loose(_), Some(w)) => return release(me, w),
        _ => {}
    }
    if i.reload {
        me.act = reloading(me, r).or(me.act);
    }
    if !i.attack || me.swing > 0.0 {
        return;
    }
    let gun = w.filter(|w| !w.melee() && w.draw <= 0.0).and_then(|w| Some((w, *me.armed()?)));
    match gun {
        Some((_, t)) if t.jammed => me.swing = 0.3,
        Some((w, t)) if t.load > 0 => shoot(me, w),
        Some((w, _)) if w.ammo.iter().any(|a| me.has(*a) > 0) => me.act = reloading(me, r).or(me.act),
        Some(_) => swing(me, &r.fists),
        None => swing(me, w.filter(|w| w.melee()).unwrap_or(&r.fists)),
    }
}
