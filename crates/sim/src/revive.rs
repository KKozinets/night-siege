//! Упавший игрок: минуту его может поднять товарищ бинтом или аптечкой, потом смерть до конца партии. Сначала тратится то, что есть у самого упавшего.
use crate::*;

impl Game {
    /// Кто упал, кто умер и не кончилась ли партия.
    pub(crate) fn settle(&mut self, dt: f32) {
        let secs = self.rules.health.revive.secs;
        for k in 0..self.players.len() {
            // Пока товарищ перевязывает, время не идёт.
            let held = self.players.iter().any(|p| p.up() && p.act.is_some_and(|a| a.job == Job::Revive(k)));
            let me = &mut self.players[k];
            if let Some(t) = &mut me.away {
                *t -= dt;
                continue;
            }
            if let Some(t) = &mut me.fallen {
                if !held {
                    *t -= dt;
                }
                if *t <= 0.0 {
                    self.die(k);
                }
            } else if me.hp <= 0.0 && !me.down {
                me.hp = 0.0;
                me.asleep = None;
                me.act = None;
                me.blow = None;
                me.running = false;
                me.moving = false;
                // От заражения бинт не спасает.
                if me.health.cause == Some(Cause::Infection) {
                    self.die(k);
                    continue;
                }
                me.fallen = Some(secs);
                me.prone = true;
                me.crouch = true;
                if self.hope() {
                    // Своё у лежащего есть — товарищу не нужно искать.
                    let own = self.kit(k);
                    self.say(k, match own {
                        Some(Item::Bandage) => "Вы упали. Вас могут поднять вашим бинтом",
                        Some(_) => "Вы упали. Вас могут поднять вашей аптечкой",
                        None => "Вы упали. Вас могут поднять с бинтом или аптечкой",
                    });
                    let need = own.map_or("нужен бинт или аптечка".into(), |i| format!("{} есть у упавшего", self.rules.item(i).name.to_lowercase()));
                    for m in 0..self.players.len() {
                        if m != k && self.players[m].up() {
                            self.say(m, format!("Игрок {} упал. Поднимите за минуту, {need}", k + 1));
                        }
                    }
                }
            }
        }
        // Поднимать некому: партия кончается сразу.
        if !self.hope() {
            for k in 0..self.players.len() {
                // Кого в городе не было, тот не погиб.
                if self.players[k].away.is_none() {
                    self.die(k);
                }
            }
            self.end = Some(End::Taken);
        }
    }
    fn die(&mut self, k: usize) {
        let me = &mut self.players[k];
        if me.down {
            return;
        }
        me.fallen = None;
        me.down = true;
        me.fell = Some(self.lived);
        self.spill_all(k);
    }

    /// Упавший товарищ, до которого игрок дотягивается и на которого смотрит.
    pub fn fallen_mate(&self, k: usize) -> Option<usize> {
        let me = &self.players[k];
        let (e, d) = (me.eye(), me.dir());
        (0..self.players.len())
            .filter(|m| *m != k && self.players[*m].fallen.is_some() && self.players[*m].away.is_none())
            .filter_map(|m| {
                let p = self.players[m].p;
                let v = [p[0] - e[0], p[1] + 0.3 - e[1], p[2] - e[2]];
                let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                let along = (v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) / l.max(0.01);
                (dist(p, me.p) < 1.9 && along > 0.75 && self.c.w.sees(e, [p[0], p[1] + 0.3, p[2]])).then_some((l, m))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }
    /// Чем игрок может поднять или быть поднят: бинт дешевле, поэтому он первый.
    fn kit(&self, k: usize) -> Option<Item> {
        [Item::Bandage, Item::Medkit].into_iter().find(|i| self.players[k].has(*i) > 0)
    }
    /// Чем k поднимет m и у кого это взять: сначала у самого упавшего, потом у того, кто поднимает.
    pub fn revive_with(&self, k: usize, m: usize) -> Option<(usize, Item)> {
        [m, k].into_iter().find_map(|p| Some((p, self.kit(p)?)))
    }
    pub(crate) fn revive_job(&self, k: usize, m: usize) -> Option<(Cell, Job, f32)> {
        self.revive_with(k, m)?;
        Some((cell(self.players[m].p), Job::Revive(m), self.rules.health.revive.work))
    }
    pub(crate) fn revive_hint(&self, k: usize) -> Option<String> {
        let m = self.fallen_mate(k)?;
        let left = self.players[m].fallen?.ceil() as i32;
        Some(match self.revive_with(k, m) {
            Some((p, i)) => format!("Держите E: поднять, уйдёт {}{}. Осталось {left} с", self.rules.item(i).name.to_lowercase(), if p == m { " упавшего" } else { "" }),
            None => format!("Чтобы поднять, нужен бинт или аптечка. Осталось {left} с"),
        })
    }
    pub(crate) fn revived(&mut self, k: usize, m: usize) {
        let Some((p, i)) = self.revive_with(k, m).filter(|_| self.players[m].fallen.is_some()) else { return };
        self.players[p].take(i, self.time);
        let r = self.rules.health.revive.clone();
        let me = &mut self.players[m];
        me.fallen = None;
        me.hp = if i == Item::Medkit { r.medkit } else { r.bandage };
        me.stamina = me.stamina.min(30.0);
        // Кровь остановлена, иначе он упадёт снова.
        for w in me.health.wounds.iter_mut().filter(|w| w.bleeds()) {
            w.dressed = true;
        }
        let p = me.p;
        self.fx.push((Fx::Loot, p));
        self.say(m, "Вас подняли. Здоровья мало, отойдите от тел");
        self.say(k, format!("Игрок {} на ногах", m + 1));
    }
}
