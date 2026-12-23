//! Человек, который сейчас не играет: пропала связь, вышел или не зашёл в продолженную партию.
//! В городе его нет: улей его не видит, голод и время лежачего стоят, вещи при нём. Вернётся на то же место.
use crate::*;

impl Game {
    /// Убрать человека из города. `soon` — связь пропала только что, и он может вернуться: если остальных свалят,
    /// партия ещё `health.revive.wait` секунд не кончается.
    pub fn leave(&mut self, k: usize, soon: bool) {
        let wait = if soon { self.rules.health.revive.wait } else { 0.0 };
        let me = &mut self.players[k];
        me.away = Some(wait);
        me.act = None;
        me.asleep = None;
        me.running = false;
        me.moving = false;
        me.draw = 0.0;
        // Нужное всем не должно пропасть вместе с ним.
        self.lay_needed(k);
    }

    /// Человек снова в игре.
    pub fn back(&mut self, k: usize) {
        if self.players[k].away.take().is_none() {
            return;
        }
        // Пока его не было, место могли заколотить или закрыть дверью.
        if player::fits(&self.c.w, &self.players[k]) {
            return;
        }
        let near = self.nav.snap(cell(self.players[k].p)).map(|n| horde::around(&self.nav, n, 200, 1)).unwrap_or_default();
        for n in near {
            let me = &mut self.players[k];
            (me.p, me.vy) = (mid(self.nav.cells[n as usize]), 0.0);
            if player::fits(&self.c.w, me) {
                return;
            }
        }
    }

    /// Кто-то ещё может продолжить партию: он на ногах или вот-вот вернётся.
    pub(crate) fn hope(&self) -> bool {
        self.players.iter().any(|p| p.up() || !p.down && p.fallen.is_none() && p.away.is_some_and(|t| t > 0.0))
    }
}
