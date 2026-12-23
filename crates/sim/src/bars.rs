//! Решётки на окнах первого этажа (B-09). Тела их не выламывают, человек снимает инструментом или взрывом.
//! Чем, за сколько и с каким шумом — строки `Bars` в data/ways.ron.
use crate::*;

impl Game {
    /// Вся решётка окна, на которую смотрит игрок, начиная с нижнего угла.
    pub fn grate_at(&self, k: usize) -> Option<Vec<Cell>> {
        self.target(k).filter(|t| t.1 == B::Grate).map(|t| self.grate(t.0))
    }
    pub(crate) fn grate(&self, c: Cell) -> Vec<Cell> {
        let mut all = vec![c];
        let mut n = 0;
        while n < all.len() {
            let c = all[n];
            for i in 0..3 {
                for s in [-1, 1] {
                    let mut q = c;
                    q[i] += s;
                    if self.c.w.get(q) == B::Grate && !all.contains(&q) {
                        all.push(q);
                    }
                }
            }
            n += 1;
        }
        all.sort_unstable_by_key(|c| (c[1], c[0], c[2]));
        all
    }
    /// Решётка снята: за ней обычное окно.
    pub(crate) fn unbar(&mut self, at: Cell) {
        for c in self.grate(at) {
            self.c.w.set(c, B::Glass);
        }
    }
}
