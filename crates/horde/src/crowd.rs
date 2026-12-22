//! Толпа: тела не стоят друг в друге. Соседей ищет сетка из клеток мира, поэтому цена растёт с числом тел, а не с квадратом.
use crate::*;

/// Ближе этого тела расталкиваются.
const NEAR: f32 = 0.6;

impl Horde {
    pub(crate) fn jostle(&mut self, dt: f32) {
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
                push(&mut self.bodies, i as usize, j as usize, dt);
            }
        }
    }
}

fn push(bodies: &mut [Body], i: usize, j: usize, dt: f32) {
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
        }
        let near: Vec<bool> = (0..400).map(|i| (0..400).any(|j| i != j && (h.bodies[i].p[1] - h.bodies[j].p[1]).abs() < 1.0 && math::hypot(h.bodies[i].p[0] - h.bodies[j].p[0], h.bodies[i].p[2] - h.bodies[j].p[2]) < NEAR)).collect();
        h.jostle(1.0 / 30.0);
        for (i, b) in h.bodies.iter().enumerate() {
            assert_eq!(b.off != [0.0; 2], near[i], "тело {i} в {:?}", b.p);
        }
        assert!(near.iter().filter(|n| **n).count() > 100);
    }
}
