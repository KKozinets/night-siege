//! Толпа: тела не стоят друг в друге. Соседей ищет сетка из клеток мира, поэтому цена растёт с числом тел, а не с квадратом.
use crate::*;

/// Ближе этого тела расталкиваются.
const NEAR: f32 = 0.6;
/// Стоящие расступаются шагом не быстрее этого.
const SHUFFLE: f32 = 0.7;
/// И не дальше этого от середины своей клетки: место в кольце или у двери остаётся за телом.
const STRAY: f32 = 0.95;
/// Полтела: до стены не ближе.
const HALF: f32 = 0.28;

impl Horde {
    pub(crate) fn jostle(&mut self, w: &World, nav: &Nav, dt: f32) {
        // Тела по клеткам, строка за строкой. Номер тела в ключе делает порядок одинаковым на любой машине.
        let row = NX as u32;
        let mut grid: Vec<(u32, u32)> = self.bodies.iter().enumerate().filter(|(_, b)| b.alive()).map(|(i, b)| (b.p[2].max(0.0) as u32 * row + b.p[0].max(0.0) as u32, i as u32)).collect();
        grid.sort_unstable();
        // Начало следующей строки соседей: только растёт вместе с ключом.
        let mut below = 0;
        for a in 0..grid.len() {
            let (key, i) = grid[a];
            let same = grid[a + 1..].iter().take_while(|o| o.0 <= key + 1);
            while below < grid.len() && grid[below].0 + 1 < key + row {
                below += 1;
            }
            let next = grid[below..].iter().take_while(|o| o.0 <= key + row + 1);
            for &(_, j) in same.chain(next) {
                push(w, nav, &mut self.bodies, i as usize, j as usize, dt);
            }
        }
    }
}

/// Стоит без дела: такое тело само с занятого места не уйдёт.
fn idle(b: &Body) -> bool {
    b.path.is_empty() && b.want.is_none() && b.mode != Mode::Chase && !b.asleep && b.stun <= 0.0
}

/// Тело переступает в сторону, если там есть пол и нет стены. Упёрлось одним боком — идёт вдоль стены в полный шаг,
/// иначе на крыльце и у косяка двое так и стоят друг в друге.
fn shuffle(w: &World, nav: &Nav, b: &mut Body, v: [f32; 2], step: f32) {
    let along = |k: f32| if k < 0.0 { -step } else { step };
    if !(shift(w, nav, b, [v[0] * step, v[1] * step]) || shift(w, nav, b, [0.0, along(v[1])])) {
        shift(w, nav, b, [along(v[0]), 0.0]);
    }
}
fn shift(w: &World, nav: &Nav, b: &mut Body, v: [f32; 2]) -> bool {
    let p = [b.p[0] + v[0], b.p[1], b.p[2] + v[1]];
    let m = mid(nav.cells[b.node as usize]);
    let clear = [[-HALF, -HALF], [HALF, -HALF], [HALF, HALF], [-HALF, HALF]].iter().all(|o| {
        let c = cell([p[0] + o[0], p[1] + 0.1, p[2] + o[1]]);
        w.get(c) == B::Air && w.stand(c)
    });
    let fits = clear && (p[0] - m[0]).abs() < STRAY && (p[2] - m[2]).abs() < STRAY;
    if fits {
        b.p = p;
    }
    fits
}

fn push(w: &World, nav: &Nav, bodies: &mut [Body], i: usize, j: usize, dt: f32) {
    let (a, b) = (&bodies[i], &bodies[j]);
    let v = [a.p[0] - b.p[0], a.p[2] - b.p[2]];
    let l = v[0] * v[0] + v[1] * v[1];
    if l < NEAR * NEAR && (a.p[1] - b.p[1]).abs() < 1.0 {
        let l = l.sqrt().max(0.05);
        for (n, s) in [(i, 1.0), (j, -1.0)] {
            for a in 0..2 {
                let o = &mut bodies[n].off[a];
                *o = (*o + s * v[a] / l * dt * 0.8).clamp(-0.3, 0.3);
            }
        }
        // Стоящие расходятся сами. Кто стоит ровно на соседе, выбирает сторону по номеру.
        let v = if l > 0.06 { [v[0] / l, v[1] / l] } else { [math::cos(i as f32 * 2.4), math::sin(i as f32 * 2.4)] };
        for (n, s) in [(i, 1.0), (j, -1.0)] {
            if idle(&bodies[n]) {
                shuffle(w, nav, &mut bodies[n], [v[0] * s, v[1] * s], SHUFFLE * dt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сетка находит те же пары, что полный перебор.
    #[test]
    fn grid_finds_every_pair() {
        let mut r = Rng::new(7);
        let mut h = Horde::default();
        for i in 0..400 {
            h.bodies.push(Body::new([100.0 + r.f() * 12.0, 9.0 + (i % 3) as f32, 200.0 + r.f() * 12.0], 0, 0, &mut r));
            h.bodies[i].off = [0.0; 2];
            // Погоня с места не сходит, поэтому город ей не нужен.
            h.bodies[i].mode = Mode::Chase;
        }
        let near: Vec<bool> = (0..400).map(|i| (0..400).any(|j| i != j && (h.bodies[i].p[1] - h.bodies[j].p[1]).abs() < 1.0 && math::hypot(h.bodies[i].p[0] - h.bodies[j].p[0], h.bodies[i].p[2] - h.bodies[j].p[2]) < NEAR)).collect();
        let w = World::empty();
        h.jostle(&w, &Nav::new(&w), 1.0 / 30.0);
        for (i, b) in h.bodies.iter().enumerate() {
            assert_eq!(b.off != [0.0; 2], near[i], "тело {i} в {:?}", b.p);
        }
        assert!(near.iter().filter(|n| **n).count() > 100);
    }
}
