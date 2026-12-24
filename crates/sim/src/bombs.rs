//! Брошенное, огонь, взрывы и ловушки. Числа в data/bombs.ron.
//! Звук ловушки идёт через тот же `Game::noise`, что и шум человека: тела не знают, кто шумел.
use crate::rules::{Blast, Throw, TrapKind};
use crate::*;

/// Брошенная вещь: летит или лежит и ждёт взрыва.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bottle {
    pub p: V3,
    pub v: V3,
    pub item: Item,
    /// Секунды до взрыва или следующего хлопка.
    pub fuse: f32,
    pub pops: u32,
    pub by: usize,
}

/// Горящее место.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Fire {
    pub p: V3,
    pub t: f32,
    pub by: usize,
}

/// Поставленная ловушка.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Trap {
    pub item: Item,
    pub p: V3,
    pub by: usize,
    /// Часы: сколько прошло с установки; сигнализация: сколько секунд ещё молчит.
    pub t: f32,
}

impl Game {
    pub(crate) fn throw(&mut self, k: usize) {
        let me = &self.players[k];
        let it = if me.has(me.toss) > 0 { me.toss } else { Item::Bottle };
        if me.has(it) == 0 {
            return;
        }
        let Some(&how) = self.rules.bombs.throws.get(&it) else { return };
        let (e, d, s, p) = (me.eye(), me.dir(), self.rules.bombs.throw_speed * me.health.grip(), me.p);
        self.players[k].take(it, self.time);
        let (fuse, pops) = match how {
            Throw::Pop { fuse, times } => (fuse, times),
            Throw::Fuse { secs, .. } => (secs, 0),
            _ => (0.0, 0),
        };
        self.bottles.push(Bottle { p: e, v: [d[0] * s, d[1] * s + 3.0, d[2] * s], item: it, fuse, pops, by: k });
        self.fx.push((Fx::Swing, p));
    }

    /// Полёт брошенного.
    pub(crate) fn flying(&mut self, dt: f32) {
        for mut b in std::mem::take(&mut self.bottles) {
            let how = self.rules.bombs.throws[&b.item];
            let timed = matches!(how, Throw::Pop { .. } | Throw::Fuse { .. });
            if timed {
                b.fuse -= dt;
                if b.fuse <= 0.0 {
                    match how {
                        Throw::Fuse { blast, .. } => {
                            self.blast(b.p, blast, b.by);
                            continue;
                        }
                        _ => {
                            self.fx.push((Fx::Pop, b.p));
                            self.sound(b.p, Sound::Firecracker);
                            b.pops -= 1;
                            b.fuse = 0.4;
                            if b.pops == 0 {
                                continue;
                            }
                        }
                    }
                }
            }
            if b.v == [0.0; 3] {
                self.bottles.push(b);
                continue;
            }
            b.v[1] -= 16.0 * dt;
            let l = b.v.iter().map(|v| v * v).sum::<f32>().sqrt();
            let d = b.v.map(|v| v / l);
            let wall = self.c.w.ray(b.p, d, l * dt, |b| b.solid());
            if let Some((_, i, _)) = self.trace(b.p, d, wall.map_or(l * dt, |w| w.2)) {
                let at = self.horde.bodies[i].p;
                self.wound_body(b.by, i, self.rules.bombs.hit, Zone::Torso, 0.0, Some(1.0));
                b.p = [at[0], b.p[1], at[2]];
                if !self.land(&mut b, how) {
                    self.bottles.push(b);
                }
            } else if let Some((c, prev, _)) = wall {
                if self.c.w.get(c) == B::Glass {
                    // Окно разбивается, вещь летит дальше медленнее.
                    self.smash(c);
                    self.sound(mid(c), Sound::Window);
                    b.v = b.v.map(|v| v * 0.6);
                    self.bottles.push(b);
                    continue;
                }
                b.p = mid(prev);
                if prev[1] > c[1] || !timed {
                    if !self.land(&mut b, how) {
                        self.bottles.push(b);
                    }
                } else {
                    // Граната отскакивает от стены.
                    b.v = [-b.v[0] * 0.3, b.v[1], -b.v[2] * 0.3];
                    self.bottles.push(b);
                }
            } else {
                b.p = std::array::from_fn(|i| b.p[i] + b.v[i] * dt);
                if b.p[1] > 1.0 {
                    self.bottles.push(b);
                }
            }
        }
    }
    /// Вещь упала. true — её больше нет.
    fn land(&mut self, b: &mut Bottle, how: Throw) -> bool {
        match how {
            Throw::Shatter => {
                self.fx.push((Fx::Glass, b.p));
                self.sound(b.p, Sound::Bottle);
                true
            }
            Throw::Knock => {
                self.sound(b.p, Sound::Stone);
                self.drops.push(Drop { p: b.p, item: b.item, n: 1, thing: None });
                true
            }
            Throw::Burn => {
                self.fx.push((Fx::Glass, b.p));
                self.sound(b.p, Sound::Bottle);
                self.ignite(b.p, b.by);
                true
            }
            Throw::Pop { .. } | Throw::Fuse { .. } => {
                b.v = [0.0; 3];
                false
            }
        }
    }

    fn ignite(&mut self, p: V3, by: usize) {
        // Огонь растекается по полу под местом удара.
        let mut c = cell(p);
        while c[1] > 1 && !self.c.w.get([c[0], c[1] - 1, c[2]]).solid() {
            c[1] -= 1;
        }
        self.fires.push(Fire { p: mid(c), t: self.rules.bombs.fire.secs, by });
        self.fx.push((Fx::Fire, mid(c)));
    }
    /// Огонь жжёт тех, кто в нём стоит, дважды в секунду.
    pub(crate) fn burn(&mut self, dt: f32) {
        let r = self.rules.bombs.fire.clone();
        for mut f in std::mem::take(&mut self.fires) {
            let was = f.t;
            f.t -= dt;
            if (was * 2.0) as i32 != (f.t * 2.0) as i32 {
                let inside = |p: V3| math::hypot(p[0] - f.p[0], p[2] - f.p[2]) < r.radius && (p[1] - f.p[1]).abs() < 1.5;
                for i in 0..self.horde.bodies.len() {
                    if self.horde.bodies[i].alive() && inside(self.horde.bodies[i].p) {
                        self.wound_body(f.by, i, r.body * 0.5, Zone::Torso, 0.0, None);
                    }
                }
                for k in 0..self.players.len() {
                    // Товарищей свой огонь не трогает (M-01), самого бросившего — да.
                    if k == f.by && self.players[k].up() && inside(self.players[k].p) {
                        self.hurt(k, r.player * 0.5);
                        self.players[k].health.cause = Some(Cause::Fire);
                        let leg = if self.rng.chance(0.5) { Part::LegL } else { Part::LegR };
                        self.wound(k, leg, Hurt::Burn, 0.15);
                    }
                }
                for n in (0..self.traps.len()).rev() {
                    if n < self.traps.len() && matches!(self.kind(n), TrapKind::Tank { .. }) && inside(self.traps[n].p) {
                        self.set_off(n);
                    }
                }
                if (was / 3.0) as i32 != (f.t / 3.0) as i32 {
                    self.sound(f.p, Sound::Fire);
                }
            }
            if f.t > 0.0 {
                self.fires.push(f);
            }
        }
    }

    /// Взрыв: ранит всех рядом, выносит двери, окна и доски, подрывает другие заряды.
    pub(crate) fn blast(&mut self, p: V3, b: Blast, by: usize) {
        self.fx.push((Fx::Blast, p));
        self.sound(p, Sound::Blast);
        let from = [p[0], p[1] + 0.5, p[2]];
        // За стеной достаётся меньше.
        let force = |g: &Game, q: V3| {
            let d = dist(p, q);
            if d >= b.radius {
                return 0.0;
            }
            let open = g.c.w.sees(from, [q[0], q[1] + 1.0, q[2]]) || g.c.w.sees(from, [q[0], q[1] + 0.3, q[2]]);
            b.damage * (1.0 - d / b.radius) * if open { 1.0 } else { 0.25 }
        };
        for i in 0..self.horde.bodies.len() {
            let f = force(self, self.horde.bodies[i].p);
            if f > 0.0 && self.horde.bodies[i].alive() && !self.wound_body(by, i, f, Zone::Torso, 0.0, None) {
                self.horde.bodies[i].stun = 2.5;
            }
        }
        for k in 0..self.players.len() {
            let f = force(self, self.players[k].p) * 0.7;
            // Игроки не ранят друг друга (M-01), но себя подорвать можно.
            if k == by && f > 0.0 && self.players[k].up() {
                self.hurt(k, f);
                self.players[k].health.cause = Some(Cause::Blast);
                self.wound(k, Part::Chest, Hurt::Cut, (f / 90.0).min(1.0));
            }
        }
        let r = (b.radius * 0.6) as i32;
        let c = cell(p);
        for x in -r..=r {
            for y in -r..=r {
                for z in -r..=r {
                    let q = [c[0] + x, c[1] + y, c[2] + z];
                    if x * x + y * y + z * z > r * r {
                        continue;
                    }
                    match self.c.w.get(q) {
                        B::Glass => self.smash(q),
                        B::Grate => {
                            self.c.w.set(q, B::Glass);
                            self.smash(q);
                        }
                        B::Planks => {
                            self.boards.remove(&q);
                            self.c.w.set(q, B::Air);
                        }
                        B::Door | B::Locked | B::Boards | B::Steel => {
                            self.boards.remove(&q);
                            self.c.w.set(q, if self.c.field.gap(q).is_some() { B::Air } else { self.c.w.get(q).opened() });
                        }
                        B::Prop => {
                            self.boards.remove(&q);
                            self.c.w.set(q, B::Air);
                        }
                        _ => {}
                    }
                }
            }
        }
        self.breach(c, b.breach);
        // Соседние заряды и баллоны срабатывают следом.
        while let Some(n) = (0..self.traps.len()).find(|&n| dist(self.traps[n].p, p) < b.radius * 0.7 && matches!(self.kind(n), TrapKind::Tank { .. } | TrapKind::Remote { .. } | TrapKind::Mine { .. })) {
            self.set_off(n);
        }
    }

    /// Рядом со взрывом рушатся стены в рост человека, вылетают железные двери, сварка и кладка.
    fn breach(&mut self, c: Cell, far: f32) {
        let r = far as i32;
        let mut holes = vec![];
        for x in -r..=r {
            for z in -r..=r {
                if far <= 0.0 || (x * x + z * z) as f32 > far * far || !(3..NX - 3).contains(&(c[0] + x)) || !(3..NZ - 3).contains(&(c[2] + z)) {
                    continue;
                }
                let low = [c[0] + x, c[1], c[2] + z];
                let mut hole = false;
                for q in [low, [low[0], low[1] + 1, low[2]]] {
                    let b = self.c.w.get(q);
                    if b == B::SteelLocked {
                        self.boards.remove(&q);
                        self.c.w.set(q, b.opened());
                    } else if b.sealed() || b.bearing() || b.partition() {
                        self.c.w.set(q, B::Air);
                        hole = true;
                    }
                }
                if hole {
                    holes.push(low);
                }
            }
        }
        if let Some(&at) = holes.first() {
            self.horde.traces.leave(Clue::Breach, at, self.time);
            self.passage(&holes);
        }
    }

    fn kind(&self, n: usize) -> TrapKind {
        self.rules.bombs.traps[&self.traps[n].item].kind
    }
    /// Взорвать ловушку номер n.
    pub(crate) fn set_off(&mut self, n: usize) {
        let kind = self.kind(n);
        let t = self.traps.remove(n);
        if let TrapKind::Tank { blast } | TrapKind::Remote { blast, .. } | TrapKind::Mine { blast, .. } = kind {
            self.blast(t.p, blast, t.by);
            if matches!(kind, TrapKind::Tank { .. }) {
                self.ignite(t.p, t.by);
            }
        }
    }
    /// Газовый баллон на пути пули.
    pub(crate) fn tank_on_ray(&self, o: V3, d: V3, far: f32) -> Option<usize> {
        (0..self.traps.len()).filter(|&n| matches!(self.kind(n), TrapKind::Tank { .. })).find(|&n| {
            let q = self.traps[n].p;
            let v = [q[0] - o[0], q[1] + 0.4 - o[1], q[2] - o[2]];
            let t = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
            t > 0.0 && t < far + 0.5 && (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] - t * t).max(0.0).sqrt() < 0.45
        })
    }

    /// Поставить ловушку под ноги.
    pub(crate) fn place(&mut self, k: usize, it: Item) {
        if self.players[k].take(it, self.time).is_none() {
            return;
        }
        let p = self.players[k].p;
        self.traps.push(Trap { item: it, p, by: k, t: 0.0 });
        self.fx.push((Fx::Trap, p));
    }
    /// Нажали кнопку на пульте: взрываются все свои заряды в пределах связи.
    pub(crate) fn trigger(&mut self, k: usize) {
        let p = self.players[k].p;
        let ready = |g: &Game| (0..g.traps.len()).find(|&n| g.traps[n].by == k && matches!(g.kind(n), TrapKind::Remote { range, .. } if dist(g.traps[n].p, p) < range));
        let mut any = false;
        while let Some(n) = ready(self) {
            any = true;
            self.set_off(n);
        }
        if !any {
            let far = self.traps.iter().any(|t| t.by == k && t.item == Item::Charge);
            self.say(k, if far { "Пульт не достаёт до заряда, подойдите ближе" } else { "Взрывать нечего, сначала поставьте заряд" });
        }
    }
    /// Ловушка, на которую смотрит игрок: её можно снять.
    pub fn looking_at_trap(&self, k: usize) -> Option<usize> {
        let me = &self.players[k];
        let (o, d) = (me.eye(), me.dir());
        (0..self.traps.len()).find(|&n| {
            let q = self.traps[n].p;
            let v = [q[0] - o[0], q[1] + 0.2 - o[1], q[2] - o[2]];
            let t = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
            t > 0.0 && t < 2.8 && (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] - t * t).max(0.0).sqrt() < 0.45
        })
    }

    /// Ловушки ждут тел и считают время.
    pub(crate) fn traps_step(&mut self, dt: f32) {
        let mut n = 0;
        while n < self.traps.len() {
            let t = self.traps[n];
            let near = |r: f32| self.horde.bodies.iter().position(|b| b.alive() && math::hypot(b.p[0] - t.p[0], b.p[2] - t.p[2]) < r && (b.p[1] - t.p[1]).abs() < 1.2);
            match self.kind(n) {
                TrapKind::Jaws { damage, hold } => {
                    if let Some(i) = near(0.6) {
                        self.traps.remove(n);
                        self.wound_body(t.by, i, damage, Zone::Leg, 0.0, None);
                        self.horde.bodies[i].stun = hold;
                        self.fx.push((Fx::Trap, t.p));
                        self.sound(t.p, Sound::Snare);
                        self.drops.push(Drop { p: t.p, item: t.item, n: 1, thing: None });
                        continue;
                    }
                }
                TrapKind::Mine { reach, .. } => {
                    if near(reach).is_some() {
                        self.set_off(n);
                        // Взрыв мог подорвать соседей: начать список заново.
                        n = 0;
                        continue;
                    }
                }
                TrapKind::Clock { delay, rings, sound } => {
                    let now = t.t + dt;
                    self.traps[n].t = now;
                    if now > delay && now as i32 != t.t as i32 {
                        self.fx.push((Fx::Alarm, t.p));
                        self.sound(t.p, sound);
                    }
                    if now > delay + rings {
                        self.traps.remove(n);
                        continue;
                    }
                }
                TrapKind::Siren { reach, rest } => {
                    self.traps[n].t = (t.t - dt).max(0.0);
                    if t.t <= 0.0 && near(reach).is_some() {
                        self.traps[n].t = rest;
                        self.fx.push((Fx::Alarm, t.p));
                        self.sound(t.p, Sound::Siren);
                    }
                }
                TrapKind::Remote { .. } | TrapKind::Tank { .. } => {}
            }
            n += 1;
        }
    }
}
