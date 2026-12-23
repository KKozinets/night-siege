//! Решётки на окнах первого этажа (B-09). Тела их не выламывают, человек снимает инструментом или взрывом.
//! Чем, за сколько и с каким шумом — `bars` в data/needs.ron.
use crate::*;

impl Game {
    /// Вся решётка окна, на которую смотрит игрок, начиная с нижнего угла.
    pub fn grate_at(&self, k: usize) -> Option<Vec<Cell>> {
        let (c, _) = self.target(k).filter(|t| t.1 == B::Grate)?;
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
        Some(all)
    }
    /// Первый по списку инструмент, который есть у игрока.
    fn grate_tool(&self, k: usize) -> Option<&rules::BarRule> {
        self.rules.needs.bars.iter().find(|b| self.players[k].has(b.tool) > 0)
    }
    pub(crate) fn grate_hint(&self, k: usize) -> String {
        match self.grate_tool(k) {
            Some(b) => format!("Окно за решёткой. Держите E: {}, будет шумно", b.how),
            None => "Окно за решёткой. Нужна монтировка или кувалда".into(),
        }
    }
    pub(crate) fn grate_job(&self, k: usize) -> Option<(Cell, Job, f32)> {
        Some((self.grate_at(k)?[0], Job::Bars, self.grate_tool(k)?.secs))
    }
    /// Удары по железу слышно каждые полторы секунды.
    pub(crate) fn grate_blow(&mut self, k: usize, at: Cell) {
        let Some(r) = self.grate_tool(k).map(|b| b.noise) else { return };
        self.fx.push((Fx::Clang, mid(at)));
        self.noise(mid(at), Sound::Knock, r);
    }
    /// Решётка снята: за ней обычное окно.
    pub(crate) fn unbarred(&mut self, k: usize) {
        for c in self.grate_at(k).unwrap_or_default() {
            self.c.w.set(c, B::Glass);
        }
    }
}
