//! Последняя осада (docs/story.md): мотор самолёта слышно всему городу, и улей идёт к нему.
//!
//! Зомби приходят волнами, и число их от дня не зависит. От дня зависит умение (ступень от 1 до 6):
//! 1 — идут кто откуда, как услышали; 2 — собираются в темноте и выходят разом с двух сторон; 3 — с трёх, и ещё ждут,
//! пока люди отойдут от мотора; 4 — первыми посылают тех, кто глушит генератор прожекторов; 5 — со всех четырёх сторон,
//! а самые крепкие идут ломать доски.
//!
//! Пока идёт осада, приказов разума улей не слушает: все заняты самолётом.
use crate::*;

/// Собравшихся отдельно не ждут дольше этого, секунд.
const LATE: f32 = 40.0;
/// Собравшиеся не бросаются на человека, пока он дальше: ждут своих.
pub(crate) const HOLD: f32 = 15.0;
/// Люди так далеко от мотора, что самое время идти.
const LEFT: f32 = 22.0;
/// На столько клеток от самолёта отходят места сбора.
const OUT: i32 = 46;

/// Сколько тел придёт. Считает игра: по числу людей и плотности.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub bodies: usize,
    pub waves: usize,
    /// Секунд между волнами.
    pub every: f32,
    /// Ступень умения улья, от 1.
    pub skill: u32,
}

/// Что улей слышит у самолёта на этом шаге.
#[derive(Clone, Copy, Debug)]
pub struct Motor {
    pub on: bool,
    /// Прогрет: самолёт вот-вот взлетит, ждать больше нечего.
    pub hot: bool,
    /// Горят ли прожекторы.
    pub lamps: bool,
    /// Мотор молчит столько секунд — осада расходится.
    pub quiet: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Aim {
    Motor,
    Lamps,
}

/// Часть волны: одна стая, одно место сбора.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Party {
    g: usize,
    wave: usize,
    aim: Aim,
    post: u32,
    /// Пошла на приступ.
    out: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Raid {
    skill: u32,
    /// Кого ещё не позвали: по волнам, ближние раньше.
    left: Vec<Vec<usize>>,
    every: f32,
    parties: Vec<Party>,
    /// Секунд с начала осады и когда позвали последнюю волну.
    t: f32,
    last: f32,
    /// Сколько секунд мотор молчит.
    still: f32,
}
impl Raid {
    /// Стая ждёт сигнала: на дальнего человека не бросается.
    pub(crate) fn holds(&self, g: usize) -> bool {
        self.parties.iter().any(|p| p.g == g && !p.out)
    }
    /// Сколько волн уже позвали и сколько всего.
    pub fn waves(&self) -> (usize, usize) {
        let gone = self.parties.last().map_or(0, |p| p.wave + 1);
        (gone, gone + self.left.len())
    }
}

/// Клетки, стоя в которых тело мешает мотору: вокруг корпуса, спереди раньше, чем у хвоста.
fn nose(env: &Env) -> Vec<u32> {
    let f = &env.city.field;
    let (at, way) = f.plane;
    let d = ahead(way);
    let front = [at[0] + d[0] * 9, at[1], at[2] + d[1] * 9];
    let mut v: Vec<(i32, u32)> = vec![];
    for x in -11i32..=11 {
        for z in -11i32..=11 {
            let c = [at[0] + x, G + 1, at[2] + z];
            // Вплотную к корпусу: под крылом тоже.
            if f.hull.iter().any(|h| (h[0] - c[0]).abs() + (h[2] - c[2]).abs() == 1)
                && let Some(n) = env.nav.at(c).filter(|&n| env.links[n as usize] != FAR) {
                    v.push(((c[0] - front[0]).abs() + (c[2] - front[2]).abs(), n));
                }
        }
    }
    v.sort_unstable();
    v.into_iter().map(|x| x.1).take(PER * 3).collect()
}
/// Шаг в сторону way: 0 север, 1 юг, 2 запад, 3 восток.
fn ahead(way: u8) -> [i32; 2] {
    [[0, -1], [0, 1], [-1, 0], [1, 0]][way as usize]
}

/// Места сбора в темноте: за полосой, по концам полосы и за воротами части. Порядок — по нему стороны добавляются с умением.
fn posts(env: &Env) -> Vec<u32> {
    let f = &env.city.field;
    let (at, way) = f.plane;
    let (d, side) = (ahead(way), [ahead(way)[1].abs(), ahead(way)[0].abs()]);
    let gate = f.gaps[0][0];
    let off = |a: i32, b: i32| [at[0] + d[0] * a + side[0] * b, G + 1, at[2] + d[1] * a + side[1] * b];
    // Ворота с другой стороны от носа: за ними дорога.
    let back = [gate[0] - d[0] * 12, G + 1, gate[2] - d[1] * 12];
    let want = [off(18, OUT), off(18, -OUT), back, off(OUT, 0)];
    want.iter().filter_map(|&c| {
        (0..12).find_map(|r| {
            // На кочке или в кустах не встать: ищем рядом.
            (-r..=r).flat_map(|x| [-r, r].map(|z| (x, z))).chain((-r..=r).flat_map(|z| [-r, r].map(|x| (x, z)))).find_map(|(x, z)| {
                (-3..=6).find_map(|y| env.nav.at([c[0] + x, c[1] + y, c[2] + z])).filter(|&n| env.links[n as usize] != FAR)
            })
        })
    }).collect()
}

impl Horde {
    /// Мотор завели. Если прошлая осада ещё не разошлась, к ней добавляются новые, чтобы вместе вышло не больше call.bodies.
    pub fn raid(&mut self, env: &mut Env, call: Call) {
        let plane = mid(env.city.field.plane.0);
        let old = self.raid.take();
        let busy = |b: &Body| old.as_ref().is_some_and(|r| r.parties.iter().any(|p| p.g == b.group));
        let here = self.bodies.iter().filter(|b| b.alive() && busy(b)).count();
        let mut free: Vec<(f32, usize)> = self.bodies.iter().enumerate().filter(|(_, b)| b.alive() && !busy(b)).map(|(i, b)| (dist(b.p, plane), i)).collect();
        free.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        free.truncate(call.bodies.saturating_sub(here));
        let size = free.len().div_ceil(call.waves.max(1)).max(1);
        let left = free.chunks(size).map(|c| c.iter().map(|x| x.1).collect()).collect();
        let mut parties = old.map_or(vec![], |r| r.parties);
        // Кто остался с прошлого раза, идёт сразу.
        parties.iter_mut().for_each(|p| p.wave = 0);
        self.raid = Some(Raid { skill: call.skill.max(1), left, every: call.every, parties, t: 0.0, last: -call.every, still: 0.0 });
        for k in 0..self.raid.as_ref().map_or(0, |r| r.parties.len()) {
            self.storm(env, k);
        }
    }

    /// Часть волны идёт на приступ.
    fn storm(&mut self, env: &mut Env, k: usize) {
        let Some(r) = &mut self.raid else { return };
        let p = &mut r.parties[k];
        p.out = true;
        let (g, lamps) = (p.g, p.aim == Aim::Lamps);
        let spots = if lamps {
            env.city.field.gen_set.first().and_then(|c| env.nav.snap([c[0], c[1], c[2] + 1])).map(|n| around(env.nav, n, PER, 1)).unwrap_or_default()
        } else {
            nose(env)
        };
        self.send(env, g, spots);
    }

    /// Стая идёт на эти места и стоит там.
    fn send(&mut self, env: &mut Env, g: usize, spots: Vec<u32>) {
        self.leave_route(g);
        self.groups[g] = Group::new(Task::Ambush, String::new(), spots, None, false);
        for b in self.bodies.iter_mut().filter(|b| b.group == g && b.mode == Mode::Duty) {
            b.path.clear();
            b.want = None;
            b.rest = env.rng.f() * 0.6;
        }
    }

    /// Шаг осады. Вызывать до `step`.
    pub fn raid_step(&mut self, env: &mut Env, humans: &[Human], m: Motor, dt: f32) {
        let Some(r) = &mut self.raid else { return };
        r.t += dt;
        r.still = if m.on { 0.0 } else { r.still + dt };
        if r.still > m.quiet {
            // Мотор молчит: расходятся по округе.
            for p in std::mem::take(&mut r.parties) {
                self.leave_route(p.g);
                let s = &mut self.groups[p.g];
                (s.task, s.arrived, s.drift) = (Task::Rest, true, env.rng.f() * DRIFT);
            }
            self.raid = None;
            return;
        }
        if m.on && !r.left.is_empty() && r.t - r.last >= r.every {
            r.last = r.t;
            self.wave(env, m);
        }
        // Дважды в секунду: пора ли на приступ.
        let Some(r) = &self.raid else { return };
        if (r.t * 2.0) as i32 == ((r.t - dt) * 2.0) as i32 {
            return;
        }
        let plane = mid(env.city.field.plane.0);
        // Люди ушли от мотора: этого и ждут с третьей ступени.
        let alone = r.skill >= 3 && humans.iter().filter(|h| h.alive).all(|h| dist(h.p, plane) > LEFT);
        let waited = r.t - r.last;
        let ready = |p: &Party| {
            let (mut all, mut near) = (0, 0);
            for b in self.bodies.iter().filter(|b| b.alive() && b.group == p.g) {
                all += 1;
                near += (b.mode != Mode::Duty || dist(b.p, mid(env.nav.cells[p.post as usize])) < 12.0) as usize;
            }
            near * 3 >= all * 2
        };
        let last = r.parties.iter().map(|p| p.wave).max();
        // Части одной волны выходят вместе. Те, кто идёт к генератору, выходят раньше: в темноте остальным легче.
        let mine: Vec<&Party> = r.parties.iter().filter(|p| !p.out).collect();
        let now = m.hot || alone || mine.iter().all(|p| ready(p));
        let go: Vec<usize> = (0..r.parties.len()).filter(|&k| {
            let p = &r.parties[k];
            !p.out && (now || Some(p.wave) != last || waited > r.every.min(LATE + 20.0) || p.aim == Aim::Lamps && ready(p) && waited > 5.0)
        }).collect();
        // Генератор молчит: его стая идёт к мотору.
        let done: Vec<usize> = (0..r.parties.len()).filter(|&k| r.parties[k].aim == Aim::Lamps && r.parties[k].out && !m.lamps).collect();
        for k in go {
            self.storm(env, k);
        }
        for k in done {
            if let Some(r) = &mut self.raid {
                r.parties[k].aim = Aim::Motor;
            }
            self.storm(env, k);
        }
    }

    /// Следующая волна: тела делятся на части и идут каждая к своему месту сбора.
    fn wave(&mut self, env: &mut Env, m: Motor) {
        let posts = posts(env);
        let Some(r) = &mut self.raid else { return };
        let bodies = r.left.remove(0);
        let (skill, n) = (r.skill, r.waves().0);
        // Первая ступень идёт без сбора, одной толпой.
        let sides = match skill { 1 => 1, 2 => 2, 3 | 4 => 3, _ => 4 }.min(posts.len()).min(bodies.len().max(1));
        // Каждый раз с других сторон.
        let side = |k: usize| posts.get((n + k) % posts.len().max(1)).copied();
        let mut parts: Vec<Vec<usize>> = vec![vec![]; sides];
        // Крепкие ломают доски: идут через ворота, туда, где заложено.
        let gate = (0..sides).find(|&k| posts.len() > 2 && side(k) == Some(posts[2])).filter(|_| skill >= 5);
        let strong = |i: usize| env.tune.breeds.of(self.bodies[i].breed).force > 1.0;
        let mut k = 0;
        for i in bodies {
            // Убитых, пока до них не дошла очередь, не заменяют.
            if !self.bodies[i].alive() {
                continue;
            }
            match gate.filter(|_| strong(i)) {
                Some(g) => parts[g].push(i),
                None => {
                    parts[k % sides].push(i);
                    k += 1;
                }
            }
        }
        for (k, part) in parts.into_iter().enumerate().filter(|p| !p.1.is_empty()) {
            let g = self.groups.len();
            let post = side(k).unwrap_or(0);
            let spots = around(env.nav, post, PER * 2, 4);
            self.groups.push(Group::new(Task::Ambush, String::new(), spots.clone(), None, false));
            for i in part {
                self.leave(i);
                self.bodies[i].group = g;
            }
            self.send(env, g, spots);
            let aim = if skill >= 4 && k == 0 && m.lamps { Aim::Lamps } else { Aim::Motor };
            let Some(r) = &mut self.raid else { return };
            r.parties.push(Party { g, wave: n, aim, post, out: false });
            if skill == 1 {
                let last = r.parties.len() - 1;
                self.storm(env, last);
            }
        }
    }
}
