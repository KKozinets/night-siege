//! Рост улья (P-01): со временем приходят новые стаи и обостряется слух.
use crate::*;

impl Horde {
    /// Вызывать каждый шаг. lived — прожитые секунды партии, groups — сколько стай было в её начале.
    pub fn grow(&mut self, env: &mut Env, humans: &[Human], lived: f64, groups: usize, dt: f32) {
        let t = &env.tune.growth;
        self.sharp = t.hearing * t.power(lived);
        let every = t.every * GROUPS as f32 / groups.max(1) as f32;
        // Место ищется раз в секунду: если люди стоят у всех гнёзд, стая подождёт.
        if (lived / every as f64) as u32 <= self.grown || lived as u64 == (lived - dt as f64).max(0.0) as u64 {
            return;
        }
        if self.bodies.iter().filter(|b| b.alive() && !b.asleep).count() + PER > (t.most as f32 * env.city.size.share()) as usize {
            // Место в городе кончилось: убитых заменит следующая стая, долг не копится.
            self.grown += 1;
            return;
        }
        let doors: Vec<Cell> = env.city.nests.iter().chain(&env.city.gates).copied().collect();
        if doors.is_empty() {
            return;
        }
        let from = env.rng.range(0, doors.len() as i32) as usize;
        let hidden = |n: u32| {
            let p = mid(env.nav.cells[n as usize]);
            humans.iter().filter(|h| h.alive).all(|h| dist(h.p, p) >= t.near && ![1.6, 0.8].iter().any(|y| env.city.w.sees(h.eye, [p[0], p[1] + y, p[2]])))
        };
        // Прошлая стая могла ещё не разойтись: на неё новую не ставят.
        let full: Set<u32> = self.bodies.iter().filter(|b| b.alive()).map(|b| b.node).collect();
        let at = (0..doors.len()).filter_map(|k| env.nav.snap(doors[(from + k) % doors.len()])).filter(|&n| env.links[n as usize] != FAR).find(|&n| Self::ground(env, n, &Task::Rest).into_iter().all(|n| hidden(n) && !full.contains(&n)));
        if let Some(at) = at {
            self.grown += 1;
            self.pack(env, at, Task::Rest, PER);
        }
    }
}
