//! Жильцы: стаи, которые с начала партии сидят в больнице, полиции, части. Разум их не гоняет, выходят они на шум и на человека.
use crate::*;

impl Horde {
    /// Расселить жильцов по `Tuning::lairs`. k — плотность улья: 1 обычная.
    pub(crate) fn settle(&mut self, env: &mut Env, start: V3, k: f32) {
        let homes: Vec<(usize, &Lair)> = env.city.places.iter().enumerate().filter_map(|(i, p)| env.tune.lairs.iter().find(|l| p.name.starts_with(&l.name)).map(|l| (i, l))).collect();
        if homes.is_empty() {
            return;
        }
        // Клетки каждого места за один проход по городу; под крышей и на дворе отдельно. На столах и шкафах не стоят.
        let mut cells: Vec<Vec<(i32, bool, u32)>> = vec![vec![]; homes.len()];
        for (n, c) in env.nav.cells.iter().enumerate() {
            if env.links[n] == FAR || env.city.w.get(*c) != B::Air || env.city.w.get([c[0], c[1] - 1, c[2]]).furniture() || dist(mid(*c), start) < NEAR {
                continue;
            }
            for (h, (i, _)) in homes.iter().enumerate() {
                if env.city.places[*i].r.has(c[0], c[2]) {
                    let open = !(c[1] + 2..NY).any(|y| env.city.w.get([c[0], y, c[2]]).solid());
                    // На крышах и вышках никто не живёт.
                    if !open || c[1] <= G + 1 {
                        cells[h].push((c[1], open, n as u32));
                    }
                }
            }
        }
        for ((i, lair), mut cells) in homes.into_iter().zip(cells) {
            // Этаж за этажом, на этаже соседи рядом: стая занимает свою часть этажа.
            cells.sort_by_key(|&(y, open, n)| (y, open, env.nav.cells[n as usize][0], n));
            for floor in cells.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
                let all = (floor.len() as f32 * k / lair.room).round() as usize;
                let packs = all.div_ceil(PER);
                let mix = env.tune.breeds.mix(env.city, mid(env.nav.cells[floor[0].2 as usize]), self.night);
                for p in 0..packs {
                    let part = &floor[floor.len() * p / packs..floor.len() * (p + 1) / packs];
                    let size = all * (p + 1) / packs - all * p / packs;
                    // Место, которое уже занято соседом, сдвигается на следующее: двое в одной клетке не стоят.
                    let mut spots: Vec<u32> = vec![];
                    for _ in 0..PER.min(part.len()) {
                        let k = env.rng.range(0, part.len() as i32) as usize;
                        spots.extend((0..part.len()).map(|d| part[(k + d) % part.len()].2).find(|n| !spots.contains(n)));
                    }
                    let g = self.groups.len();
                    for b in 0..size {
                        let n = spots[b % spots.len()];
                        let breed = lair.breed.unwrap_or_else(|| Breeds::pick(&mix, env.rng));
                        self.bodies.push(Body::new(mid(env.nav.cells[n as usize]), g, n, env.rng).of(breed, env.tune));
                    }
                    // Половина стоит, половина ходит по своей части этажа: за дверью слышно шаги.
                    let task = if p % 2 == 0 { Task::Ambush } else { Task::Guard };
                    self.groups.push(Group { lair: true, ..Group::new(task, String::new(), spots, Some(i), true) });
                }
            }
        }
    }
}

/// Ближе этого к началу партии жильцов нет.
const NEAR: f32 = 40.0;
