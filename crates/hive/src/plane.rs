//! Мотор самолёта заведён (docs/story.md): улей знает место в ту же секунду и посылает всех.
//! Сколько стай идёт, от дня не зависит. От ступени умения зависит, как они идут:
//! 1 — каждая своей дорогой, как услышала; со 2-й ближние ждут в темноте и выходят разом, с двух сторон, потом с трёх и с четырёх;
//! с 4-й часть сначала гасит генератор прожекторов.
use crate::orders::Order;
use horde::{Task, around};
use serde::{Deserialize, Serialize};
use sim::Game;
use world::*;

/// Стая ближе этого к самолёту сначала ждёт остальных на своей стороне.
const CLOSE: f32 = 260.0;
/// Столько секунд ждут, потом идут все.
const MUSTER: f32 = 70.0;
/// На столько клеток от самолёта стоят те, кто ждёт.
const OUT: i32 = 48;

/// Приступ, пока мотор работает.
#[derive(Clone, Serialize, Deserialize)]
pub struct Rush {
    at: Cell,
    since: f32,
    /// По номеру стаи: куда уже послана.
    sent: Vec<Option<Leg>>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Wait,
    Lamps,
    Hull,
}

impl Rush {
    pub fn new(at: Cell, since: f32) -> Self {
        Rush { at, since, sent: vec![] }
    }

    /// Раз в мысль: кому пора дальше. Приказы идут мимо доли послушных стай: самолёт важнее всего.
    pub fn think(&mut self, g: &mut Game, skill: u32, jobs: &mut [Option<Order>]) {
        self.sent.resize(g.horde.groups.len(), None);
        let f = &g.c.field;
        let snap = |c: Cell| g.nav.snap(c).filter(|&n| g.links[n as usize] != FAR);
        // Вплотную к корпусу: оттуда глушат мотор.
        let mut hull: Vec<u32> = f.hull.iter().filter(|c| c[1] == G + 1).flat_map(|c| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| [c[0] + d.0, c[1], c[2] + d.1])).filter_map(|c| g.nav.at(c)).filter(|&n| g.links[n as usize] != FAR).collect();
        hull.sort_unstable();
        hull.dedup();
        let lamp: Vec<u32> = f.gen_set.first().and_then(|c| snap([c[0], c[1], c[2] + 1])).map(|n| around(&g.nav, n, 12, 1)).unwrap_or_default();
        let posts: Vec<u32> = [(OUT, 0), (-OUT, 0), (0, OUT), (0, -OUT)].iter().filter_map(|d| snap([self.at[0] + d.0, G + 1, self.at[2] + d.1])).collect();
        let sides = match skill { 0 | 1 => 0, 2 => 2, 3 => 3, _ => 4 }.min(posts.len());
        let lamps = g.story.lamps > 0.0;
        let wait = g.time - self.since < MUSTER;
        let mut go = vec![];
        for k in 0..g.horde.groups.len() {
            let mut b = g.horde.bodies.iter().filter(|b| b.group == k && b.alive());
            let Some(first) = b.next() else { continue };
            let near = dist(first.p, mid(self.at)) < CLOSE;
            let leg = match self.sent[k] {
                Some(Leg::Hull) => continue,
                Some(Leg::Lamps) if lamps => continue,
                // Каждая пятая стая сначала идёт к генератору.
                None if skill >= 4 && lamps && k % 5 == 0 && !lamp.is_empty() => Leg::Lamps,
                None | Some(Leg::Wait) if sides > 0 && near && wait => Leg::Wait,
                _ => Leg::Hull,
            };
            if self.sent[k] != Some(leg) {
                go.push((k, leg));
            }
        }
        for (k, leg) in go {
            self.sent[k] = Some(leg);
            let (what, spots) = match leg {
                Leg::Wait => ("ждать у самолёта", around(&g.nav, posts[k % sides], 24, 4)),
                Leg::Lamps => ("к генератору прожекторов", lamp.clone()),
                Leg::Hull => ("к самолёту", hull.clone()),
            };
            if spots.is_empty() {
                continue;
            }
            // Прежний приказ разума этой стае больше не в силе.
            if let Some(j) = jobs.get_mut(k) {
                *j = None;
            }
            g.horde.order(&mut g.rng, k, Task::Ambush, what.into(), spots, None);
        }
    }
}
