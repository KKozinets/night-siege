//! Постановщик: устраивает бои и падения и не даёт партии кончиться раньше срока.
use horde::{Task, around};
use sim::*;
use world::*;

const SEC: u32 = 30;
/// Раз в столько секунд бой, а через FALL после него кто-то падает.
const FIGHT: u32 = 300;
const FALL: u32 = 150;

#[derive(Default, Clone, Copy, Debug)]
pub struct Score {
    pub fights: u32,
    /// Упали, подняты товарищем, подняты постановщиком: товарищ не успел.
    pub falls: u32,
    pub raised: u32,
    pub helped: u32,
}

#[derive(Default, Clone)]
pub struct Director {
    steps: u32,
    pub score: Score,
    down: [bool; MAX_PLAYERS],
}

impl Director {
    pub fn new(score: Score) -> Self {
        Director { score, ..Default::default() }
    }
    /// После каждого шага партии.
    pub fn step(&mut self, g: &mut Game) {
        self.steps += 1;
        for k in 0..g.players.len() {
            let fallen = g.players[k].fallen;
            match (self.down[k], fallen) {
                (false, Some(_)) => self.score.falls += 1,
                (true, None) if g.players[k].up() => self.score.raised += 1,
                _ => {}
            }
            self.down[k] = fallen.is_some();
            if g.players[k].away.is_some() {
                continue;
            }
            let last = (0..g.players.len()).all(|m| m == k || !g.players[m].up() || g.players[m].away.is_some());
            let me = &mut g.players[k];
            if fallen.is_some_and(|t| t < 5.0) {
                (me.fallen, me.hp, me.health) = (None, 70.0, Health::default());
                self.down[k] = false;
                self.score.helped += 1;
            }
            // Последнего на ногах не убить: иначе партия кончится.
            if last && me.up() && me.hp < 45.0 {
                me.hp = 100.0;
                me.health = Health::default();
            }
            if me.health.germ > 80.0 {
                me.health = Health::default();
            }
            (me.food, me.water) = (me.food.max(20.0), me.water.max(20.0));
        }
        if g.players.len() < 2 || self.steps < SEC * 20 || g.players.iter().any(|p| p.away.is_some()) {
            return;
        }
        let t = self.steps % (FIGHT * SEC);
        if t == SEC * 30 {
            self.fight(g);
        } else if t == SEC * (30 + FALL) {
            self.fall(g);
        }
    }

    /// Ставит второго рядом с первым и даёт обоим бинты.
    fn together(g: &mut Game) {
        for p in &mut g.players {
            p.asleep = None;
            if p.has(Item::Bandage) < 3 {
                p.put(Item::Bandage, 3, None);
            }
        }
        if dist(g.players[0].p, g.players[1].p) > 8.0
            && let Some(n) = g.nav.snap(cell(g.players[0].p)) {
                let spots = around(&g.nav, n, 8, 2);
                g.players[1].p = mid(g.nav.cells[spots[spots.len() / 2] as usize]);
                g.players[1].vy = 0.0;
            }
    }

    /// Оружие в руки, ближние стаи — к людям, рядом горит и гремит.
    fn fight(&mut self, g: &mut Game) {
        self.score.fights += 1;
        Self::together(g);
        for p in &mut g.players {
            p.hp = 100.0;
            if p.has(Item::Pistol) == 0 {
                p.put(Item::Pistol, 1, Some(Thing { load: 8, round: Some(Item::Ammo), ..Thing::new(Item::Pistol) }));
            }
            p.put(Item::Ammo, 30, None);
        }
        let at = g.players[0].p;
        let Some(n) = g.nav.snap(cell(at)) else { return };
        let mut near: Vec<(i32, usize)> = (0..g.horde.groups.len())
            .filter(|k| !g.horde.groups[*k].lair)
            .filter_map(|k| g.horde.bodies.iter().filter(|b| b.group == k && b.alive()).map(|b| dist(b.p, at) as i32).min().map(|d| (d, k)))
            .collect();
        near.sort();
        for (_, k) in near.into_iter().take(4) {
            let spots = around(&g.nav, n, 24, 2);
            g.horde.order(&mut g.rng, k, Task::Go, "к людям".into(), spots, None);
        }
        let by = 0;
        g.traps.push(Trap { item: Item::Alarm, p: at, by, t: 12.0 });
        g.fires.push(Fire { p: [at[0] + 3.0, at[1], at[2]], t: 9.0, by });
// Граната — в толпу, подальше от людей.
        if let Some(p) = g.horde.bodies.iter().filter(|b| b.alive()).map(|b| b.p).find(|p| (18.0..60.0).contains(&dist(*p, at))) {
            g.bottles.push(Bottle { p: [p[0], p[1] + 1.5, p[2]], v: [0.0; 3], item: Item::Grenade, fuse: 1.0, pops: 0, by });
        }
    }

    fn fall(&mut self, g: &mut Game) {
        // Кто-то уже лежит: второе падение кончило бы партию.
        if g.players.iter().any(|p| !p.up()) {
            return;
        }
        Self::together(g);
        let k = self.score.fights as usize % 2;
        g.players[1 - k].hp = 100.0;
        g.harm(k, 1000.0, Cause::Thirst);
    }
}
