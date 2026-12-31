//! Спящие в домах (Z-01, T-04). Тысячи тел стоят в комнатах и ничего не делают, поэтому живут не телами, а строчками списка:
//! где стоит, лицом куда и какого вида. Телом спящий становится, когда рядом человек, и снова строчкой, когда все далеко ушли.
//!
//! Спящий не видит. Он слышит шаги и шум, но хуже обычного, и просыпается насовсем: дальше это обычное тело ближайшей стаи.
use crate::*;

/// Дальше `Tuning::away` от всех людей тело считается раз в столько шагов.
pub(crate) const LAZY: u32 = 8;
/// Спящих больше этого в город не ставят, какой бы ни была плотность.
const MOST: usize = 8000;
/// Ближе этого к человеку спящий становится телом.
const NEAR: f32 = 44.0;
/// Если его при этом видно, он ждёт в списке, но не ближе этого.
const HERE: f32 = 14.0;
/// Место тела, до которого всем людям на столько дальше `Tuning::away`, можно отдать другому спящему: на экранах его давно нет.
const GONE: f32 = 40.0;
/// Проснувшийся идёт в стаю не дальше этого. Нет такой — начинает свою.
const PACK: f32 = 40.0;
/// Ближе этого к началу партии никто не спит.
const START: f32 = 40.0;
/// Спящие не ближе этого друг к другу.
const GAP: i32 = 3;
/// Место для спящего выбирают там, откуда ни в одну сторону не видно дальше этого: в окно его не разглядеть.
const DARK: f32 = 14.0;
/// В стольких направлениях это проверяют.
const ROSE: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sleeper {
    pub node: u32,
    pub yaw: f32,
    pub breed: Breed,
}

impl Horde {
    /// Уложить спящих по домам. k — плотность улья: 1 обычная. Людные места заняты жильцами (`settle`), туда не кладут.
    pub(crate) fn lull(&mut self, env: &mut Env, start: V3, k: f32) {
        let want = ((env.tune.sleep.bodies as f32 * k).round() as usize).min(MOST);
        self.dorm = Some(self.groups.len());
        self.groups.push(Group { lair: true, ..Group::new(Task::Ambush, String::new(), vec![], None, true) });
        let (w, nav) = (&env.city.w, env.nav);
        // Свои случайные числа: сколько бы ни спало, остальная партия на этом сиде та же.
        let mut r = Rng::new((nav.cells.len() as u64) << 32 ^ idx(cell(start)) as u64);
        let busy: Vec<bool> = env.city.places.iter().map(|p| env.tune.lairs.iter().any(|l| p.name.starts_with(&l.name))).collect();
        let mut near: Set<Cell> = Set::default();
        // Смесь видов одна на квартал: считать её у каждого тела долго.
        let mut mixes: Map<(i32, i32), Vec<(Breed, f32)>> = Map::default();
        let slot = |c: Cell| [c[0].div_euclid(GAP), c[1].div_euclid(GAP), c[2].div_euclid(GAP)];
        for _ in 0..want * 200 {
            if self.sleepers.len() >= want {
                break;
            }
            let n = r.range(0, nav.cells.len() as i32) as usize;
            let c = nav.cells[n];
            // Под крышей, на полу, куда можно дойти, и не посреди улицы.
            if env.links[n] == FAR || w.get(c) != B::Air || w.get([c[0], c[1] - 1, c[2]]).furniture() || dist(mid(c), start) < START || near.contains(&slot(c)) {
                continue;
            }
            if !(3..7).any(|y| w.get([c[0], c[1] + y, c[2]]).solid()) || env.city.place_at(c).is_none_or(|p| busy[p]) || !dark(w, c) {
                continue;
            }
            near.insert(slot(c));
            // Стоят лицом к стене, если она рядом.
            let wall = [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().find(|d| !w.get([c[0] + d[0], c[1] + 1, c[2] + d[1]]).clear());
            let yaw = wall.map_or(r.f() * std::f32::consts::TAU, |d| math::atan2(-d[0] as f32, -d[1] as f32));
            let mix = mixes.entry((c[0] >> 5, c[2] >> 5)).or_insert_with(|| env.tune.breeds.mix(env.city, mid(c), self.night));
            self.sleepers.push(Sleeper { node: n as u32, yaw, breed: Breeds::pick(mix, &mut r) });
        }
    }

    /// Спящие рядом с людьми становятся телами. Тело занимает место другого спящего, от которого все далеко ушли: так их число не растёт.
    pub(crate) fn stir(&mut self, env: &mut Env, humans: &[Human]) {
        if self.sleepers.is_empty() || !self.tick.is_multiple_of(LAZY) {
            return;
        }
        let (w, nav) = (&env.city.w, env.nav);
        let Some(dorm) = self.dorm else { return };
        let mut up = vec![];
        self.sleepers.retain(|s| {
            let p = mid(nav.cells[s.node as usize]);
            let d = nearest(humans, p);
            let seen = || humans.iter().any(|h| h.alive && [1.6, 0.8].iter().any(|y| w.sees(h.eye, [p[0], p[1] + y, p[2]])));
            // На чужой этаж не попасть, не потеряв его из виду: там ждать можно сколько угодно.
            let here = || humans.iter().any(|h| h.alive && dist(h.p, p) < HERE && (h.p[1] - p[1]).abs() < 3.0);
            let near = d < NEAR && (here() || !seen());
            if near {
                up.push(*s);
            }
            !near
        });
        let mut old = 0;
        for s in up {
            let mut b = Body::new(mid(nav.cells[s.node as usize]), dorm, s.node, &mut Rng::new(s.node as u64)).of(s.breed, env.tune);
            (b.yaw, b.turn, b.asleep) = (s.yaw, s.yaw, true);
            match (old..self.bodies.len()).find(|&i| self.bodies[i].asleep && self.bodies[i].alive() && nearest(humans, self.bodies[i].p) > env.tune.away + GONE) {
                Some(i) => {
                    let o = std::mem::replace(&mut self.bodies[i], b);
                    self.sleepers.push(Sleeper { node: o.node, yaw: o.yaw, breed: o.breed });
                    old = i + 1;
                }
                None => {
                    old = self.bodies.len();
                    self.bodies.push(b);
                }
            }
        }
    }

    /// Рёв самолёта будит спящих вокруг, до far клеток от него: встают все, рядом люди или нет.
    pub fn awaken(&mut self, env: &Env, at: V3, far: f32) {
        let Some(dorm) = self.dorm else { return };
        let nav = env.nav;
        let mut up = vec![];
        self.sleepers.retain(|s| {
            let near = dist(mid(nav.cells[s.node as usize]), at) < far;
            if near {
                up.push(*s);
            }
            !near
        });
        for s in up {
            let mut b = Body::new(mid(nav.cells[s.node as usize]), dorm, s.node, &mut Rng::new(s.node as u64)).of(s.breed, env.tune);
            (b.yaw, b.turn) = (s.yaw, s.yaw);
            self.bodies.push(b);
        }
        self.bodies.iter_mut().filter(|b| b.asleep && b.alive() && dist(b.p, at) < far).for_each(|b| b.asleep = false);
    }

    /// Проснувшиеся расходятся по стаям.
    pub(crate) fn rouse(&mut self, env: &Env) {
        let Some(dorm) = self.dorm else { return };
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.group != dorm || b.asleep || !b.alive() {
                continue;
            }
            let (p, node) = (b.p, b.node);
            let near = self.bodies.iter().filter(|o| o.alive() && !self.groups[o.group].lair).map(|o| (dist(o.p, p), o.group)).filter(|o| o.0 < PACK).min_by(|a, b| a.0.total_cmp(&b.0));
            self.bodies[i].group = near.map_or(self.groups.len(), |o| o.1);
            if near.is_none() {
                self.groups.push(Group::new(Task::Rest, String::new(), yard(&env.city.w, env.nav, node, PER * 5, SPREAD), None, true));
            }
        }
    }
}

/// До ближайшего человека.
pub(crate) fn nearest(humans: &[Human], p: V3) -> f32 {
    humans.iter().filter(|h| h.alive).map(|h| dist(h.p, p)).fold(f32::INFINITY, f32::min)
}

/// Из клетки никуда не видно дальше `DARK`: значит, и её издалека не видно.
fn dark(w: &World, c: Cell) -> bool {
    let eye = [c[0] as f32 + 0.5, c[1] as f32 + 1.6, c[2] as f32 + 0.5];
    (0..ROSE).all(|k| {
        let (s, c) = math::sin_cos(k as f32 * std::f32::consts::TAU / ROSE as f32);
        w.ray(eye, [s, 0.0, c], DARK, |b| !b.clear()).is_some()
    })
}
