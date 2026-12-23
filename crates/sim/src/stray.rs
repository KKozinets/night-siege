//! Шумы самого города: ветер хлопает дверью, лает собака, воет сигнализация (N-04). Тела слышат их как любой другой звук
//! и не знают, что человека там нет. Случайные числа свои: добыча и бой от этих шумов не сдвигаются. Числа в data/stray.ron.
use crate::rules::{Nook, StrayKind};
use crate::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stray {
    rng: Rng,
    /// Секунд до следующего шума.
    left: f32,
    /// Что ещё повторится.
    din: Vec<Din>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Din {
    /// Номер в stray.ron.
    kind: usize,
    at: V3,
    left: f32,
    times: u32,
}

/// Сколько раз искать подходящее место. Не нашлось — в этот раз тихо.
const TRIES: usize = 60;

impl Stray {
    pub fn new(seed: u64, r: &Rules) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EA1);
        let left = r.stray.every * (0.5 + rng.f());
        Stray { rng, left, din: vec![] }
    }
    /// Тот же город, но молчит. Для проверок, где слушают один звук.
    pub fn silent(&self) -> Self {
        Stray { rng: self.rng.clone(), left: f32::INFINITY, din: vec![] }
    }
    pub(crate) fn digest(&self, d: &mut Digest) {
        d.put(self.rng.0);
        d.f(self.left);
        for n in &self.din {
            d.v3(n.at);
            d.f(n.left);
        }
    }
    /// Номера шумов из файла описаны в этих данных.
    pub fn fits(&self, r: &Rules) -> bool {
        self.din.iter().all(|d| d.kind < r.stray.kinds.len())
    }
}

impl Game {
    pub(crate) fn stray_step(&mut self, dt: f32) {
        self.stray.left -= dt;
        if self.stray.left <= 0.0 {
            let law = &self.rules.stray;
            let part = |to: f32, k: f32| 1.0 + (to - 1.0) * k;
            let pause = law.every * part(law.night, 1.0 - self.sun()) * part(law.storm, self.weather.air.rain);
            let s = &mut self.stray;
            s.left = pause * (0.5 + s.rng.f());
            let mut k = s.rng.f() * law.kinds.iter().map(|n| n.weight).sum::<f32>();
            let kind = law.kinds.iter().position(|n| {
                k -= n.weight;
                k < 0.0
            });
            if let Some(kind) = kind
                && let Some(at) = nook(&self.c, &self.nav, &self.links, &mut s.rng, law.kinds[kind].at)
            {
                let times = law.kinds[kind].times.map_or(1, |(a, b)| s.rng.range(a as i32, b as i32 + 1) as u32);
                s.din.push(Din { kind, at, left: 0.0, times });
            }
        }
        for n in (0..self.stray.din.len()).rev() {
            let d = &mut self.stray.din[n];
            d.left -= dt;
            if d.left > 0.0 {
                continue;
            }
            d.times -= 1;
            let Din { kind, at, times, .. } = *d;
            let StrayKind { label, radius, fx, gap, breaks, .. } = self.rules.stray.kinds[kind].clone();
            d.left = gap;
            if times == 0 {
                self.stray.din.remove(n);
            }
            if breaks {
                // Окно правда разбито, и улей примет его за след.
                self.smash(cell(at));
            } else {
                self.fx.push((fx, at));
            }
            self.loud(at, radius, &label, false);
        }
    }
}

/// Случайное подходящее место города.
fn nook(c: &City, nav: &Nav, links: &[u16], r: &mut Rng, at: Nook) -> Option<V3> {
    let any = |r: &mut Rng| [r.range(20, NX - 20), r.range(20, NZ - 20)];
    let house = (!c.places.is_empty()).then(|| c.places[r.range(0, c.places.len() as i32) as usize].r);
    match at {
        Nook::Car => (!c.cars.is_empty()).then(|| {
            let a = c.cars[r.range(0, c.cars.len() as i32) as usize].at;
            [a[0] as f32 + 1.0, a[1] as f32, a[2] as f32 + 1.0]
        }),
        Nook::Yard => (0..TRIES).find_map(|_| {
            let [x, z] = any(r);
            // Земля в городе разной высоты: верхний блок столбца, если это не дом.
            let at = [x, c.w.column(x, z).iter().rposition(|b| b.solid())? as i32 + 1, z];
            (c.place_at(at).is_none() && nav.at(at).is_some_and(|n| links[n as usize] != FAR)).then(|| mid(at))
        }),
        Nook::Tree => (0..TRIES * 4).find_map(|_| {
            let [x, z] = any(r);
            c.w.column(x, z).iter().rposition(|b| matches!(b, B::Leaves | B::Pine)).map(|y| mid([x, y as i32, z]))
        }),
        Nook::Roof => house.and_then(|q| {
            let (x, z) = (r.range(q.x0, q.x1 + 1), r.range(q.z0, q.z1 + 1));
            // Верхний блок столбца, кроме деревьев.
            c.w.column(x, z).iter().rposition(|b| b.solid() && !matches!(b, B::Leaves | B::Pine | B::Log)).filter(|&y| y as i32 > G + 2).map(|y| mid([x, y as i32 + 1, z]))
        }),
        Nook::Kitchen => (0..TRIES).find_map(|_| (!c.boxes.is_empty()).then(|| r.pick(&c.boxes).0).filter(|&k| c.w.get(k) == B::Fridge).map(mid)),
        Nook::Door | Nook::Window => house.and_then(|q| {
            let fits = |b: B| if at == Nook::Window { b == B::Glass } else { matches!(b, B::Door | B::DoorOpen) };
            (0..TRIES).find_map(|_| {
                let (x, z) = (r.range(q.x0, q.x1 + 1), r.range(q.z0, q.z1 + 1));
                let col = c.w.column(x, z);
                // Нижние клетки проёмов на всех этажах.
                let all: Vec<usize> = (1..col.len()).filter(|&y| fits(col[y]) && !fits(col[y - 1])).collect();
                (!all.is_empty()).then(|| mid([x, r.pick(&all) as i32, z]))
            })
        }),
    }
}
