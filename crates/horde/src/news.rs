//! Передача по улью: тело заметило шум, след или труп и через `Tuning::send` секунд об этом знает весь улей.
//! Убитое раньше тело ничего не передаст, а след или труп останется лежать для других.
use crate::*;

/// Что тело сейчас передаёт.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum News {
    /// Шум слышали несколько тел: у них один номер, доходит первая весть.
    /// all — такой громкий, что на него сходится вся округа.
    Noise { id: u32, what: String, quiet: bool, at: Cell, near: bool, err: f32, all: bool },
    Door(Cell),
    Box(Cell),
    Clue(Clue, Cell),
    Work(Cell),
    /// Номер мёртвого тела.
    Corpse(usize),
}

/// Пятна крови ближе этого к найденному и старше его уже не нужны.
const TRAIL: f32 = 8.0;

#[derive(Serialize, Deserialize)]
pub(crate) struct Note {
    pub body: usize,
    pub left: f32,
    pub news: News,
}

impl Horde {
    pub(crate) fn note(&mut self, env: &Env, body: usize, news: News) {
        self.notes.push(Note { body, left: env.tune.send, news });
    }

    /// Об этом уже кто-то передаёт.
    pub(crate) fn sent(&self, f: impl Fn(&News) -> bool) -> bool {
        self.notes.iter().any(|n| f(&n.news))
    }

    /// Вести, которые успели дойти, становятся событиями для разума и поднимают ближайших свободных тел.
    pub(crate) fn deliver(&mut self, env: &mut Env, dt: f32) {
        let bodies = &self.bodies;
        self.notes.retain(|n| bodies[n.body].alive());
        for n in self.notes.iter_mut().filter(|n| bodies[n.body].stun <= 0.0) {
            n.left -= dt;
        }
        while let Some(k) = self.notes.iter().position(|n| n.left <= 0.0) {
            let Note { body, news, .. } = self.notes.remove(k);
            let g = self.bodies[body].group;
            match news {
                News::Noise { id, what, quiet, at, near, err, all } => {
                    self.notes.retain(|n| !matches!(n.news, News::Noise { id: o, .. } if o == id));
                    env.events.push(Event::Noise { what, quiet, at, g, near, err });
                    let Reflex { bodies, radius } = env.tune.reflex;
                    let act = &env.tune.hearing.act;
                    if all {
                        self.rush(env, at, act.gather.most, act.district);
                    } else if !quiet {
                        self.rush(env, at, bodies, radius);
                    }
                }
                News::Door(c) => {
                    self.traces.doors.retain(|d| *d != c);
                    env.events.push(Event::Trace { g, at: c, what: "открытая дверь, улей такие закрывает".into() });
                }
                News::Box(c) => {
                    self.traces.boxes.retain(|d| *d != c);
                    env.events.push(Event::Trace { g, at: c, what: "выпотрошенный ящик".into() });
                }
                News::Clue(kind, c) => {
                    let marks = &mut self.traces.marks;
                    let t = marks.iter().find(|m| m.kind == kind && m.at == c).map_or(env.time, |m| m.t);
                    // Кровь ведёт к человеку: старые пятна рядом больше ничего не скажут, свежие зовут дальше.
                    marks.retain(|m| m.kind != kind || m.at != c && (kind != Clue::Blood || m.t > t || dist(mid(m.at), mid(c)) > TRAIL));
                    env.events.push(Event::Trace { g, at: c, what: kind.name().into() });
                }
                News::Work(at) => env.events.push(Event::Trace { g, at, what: if at == env.city.car { "машина, которую кто-то чинит" } else { "самолёт, который кто-то готовит к вылету" }.into() }),
                News::Corpse(i) => {
                    let b = &mut self.bodies[i];
                    if b.missed {
                        b.missed = false;
                        let (at, age) = (cell(b.p), env.time - b.since);
                        env.events.push(Event::Corpse { g, at, age });
                        self.rush(env, at, env.tune.reflex.bodies, env.tune.reflex.radius);
                    }
                }
            }
        }
    }

    /// Рефлекс стаи: ближайшие свободные тела, не дальше radius, идут проверить место, пока там не станет bodies. Засада с места не сходит.
    fn rush(&mut self, env: &Env, at: Cell, bodies: usize, radius: f32) {
        let p = mid(at);
        let there = |b: &Body| matches!(b.mode, Mode::Look { at, .. } if dist(mid(env.nav.cells[at as usize]), p) < 16.0);
        let need = bodies.saturating_sub(self.bodies.iter().filter(|b| b.alive() && there(b)).count());
        let mut free: Vec<(f32, usize)> = self
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.mode == Mode::Duty && !b.asleep && !matches!(self.groups[b.group].task, Task::Ambush))
            .map(|(i, b)| (dist(b.p, p), i))
            .filter(|b| b.0 < radius)
            .collect();
        free.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some(n) = env.nav.snap(at).filter(|_| need > 0 && !free.is_empty()) else { return };
        let spots = around(env.nav, n, need, 6);
        for (k, (_, i)) in free.into_iter().take(need).enumerate() {
            self.leave(i);
            self.bodies[i].check(spots[k % spots.len()], 6.0, false);
        }
    }
}
