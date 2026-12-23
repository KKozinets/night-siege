//! Укрытие: доски на дверях и окнах. Тела их выламывают (crates/horde/src/body.rs) и лезут внутрь.
//! Прочность лежит в `Game::boards` по нижней клетке проёма, числа — в data/needs.ron.
use crate::*;

impl Game {
    /// Нижняя клетка окна, если это окно: целое, выбитое или заколоченное.
    pub(crate) fn window_base(&self, c: Cell) -> Option<Cell> {
        let pane = |c: Cell| matches!(self.c.w.get(c), B::Glass | B::Planks | B::Sash);
        if pane(c) {
            let mut b = c;
            while pane([b[0], b[1] - 1, b[2]]) {
                b[1] -= 1;
            }
            return Some(b);
        }
        // На месте выбитого стекла пусто: помним, где было окно.
        (0..3).map(|y| [c[0], c[1] - y, c[2]]).find(|b| self.windows.contains_key(b)).filter(|_| self.c.w.get(c) == B::Air)
    }
    /// Окно, на которое смотрит игрок.
    pub fn window_at(&self, k: usize) -> Option<Cell> {
        let me = &self.players[k];
        let (e, d) = (me.eye(), me.dir());
        for s in 0..60 {
            let c = cell(std::array::from_fn(|i| e[i] + d[i] * s as f32 * 0.05));
            if let Some(b) = self.window_base(c) {
                return Some(b);
            }
            if self.c.w.get(c).solid() {
                return None;
            }
        }
        None
    }
    /// Клетки окна снизу вверх.
    pub(crate) fn panes(&self, base: Cell) -> Vec<Cell> {
        (0..3).map(|y| [base[0], base[1] + y, base[2]]).take_while(|c| matches!(self.c.w.get(*c), B::Glass | B::Planks | B::Sash | B::Air)).enumerate().filter(|(y, c)| *y < 2 || self.c.w.get(*c) != B::Air).map(|x| x.1).collect()
    }

    /// Начать заколачивать дверь или окно перед игроком.
    pub(crate) fn board_up(&mut self, k: usize) {
        if self.wall_up(k) || self.begin_prop(k) {
            return;
        }
        let door = match self.target(k) {
            Some((c, B::Door | B::Boards)) => Some(self.door_base(c)),
            _ => None,
        };
        let Some(at) = door.or_else(|| self.window_at(k)) else {
            if self.target(k).is_none() && self.players[k].has(Item::Rope) > 0 && self.drop_line(k).is_some() {
                self.begin_rope(k);
            }
            return;
        };
        let b = self.rules.needs.boards.clone();
        if self.players[k].has(Item::Boards) == 0 {
            self.say(k, "Нет досок");
        } else if self.boards.get(&at).is_some_and(|hp| *hp > b.hp * (b.layers - 1) as f32) {
            self.say(k, "Крепче уже не заколотить");
        } else if self.blocked(at) {
            self.say(k, "В проёме кто-то есть");
        } else {
            self.players[k].act = Some(Act { at, job: Job::Board, done: 0.0, need: b.secs });
        }
    }
    /// В проёме стоит человек или живое тело.
    pub(crate) fn blocked(&self, at: Cell) -> bool {
        let q = mid(at);
        self.players.iter().filter(|p| !p.down && p.away.is_none()).map(|p| p.p).chain(self.horde.bodies.iter().filter(|b| b.alive()).map(|b| b.p)).any(|p| dist(p, q) < 0.75)
    }
    /// Доска прибита.
    pub(crate) fn boarded(&mut self, k: usize, at: Cell) {
        let b = self.rules.needs.boards.clone();
        let now = self.c.w.get(at);
        // Пока стучали, дверь могли открыть или выломать.
        if self.blocked(at) || !matches!(now, B::Door | B::Boards | B::Glass | B::Planks | B::Sash | B::Air) || self.players[k].take(Item::Boards, self.time).is_none() {
            return;
        }
        match now {
            B::Door => self.c.w.set_door(at, B::Boards),
            B::Glass | B::Sash | B::Air => {
                self.windows.insert(at, now != B::Air);
                for c in self.panes(at) {
                    self.c.w.set(c, B::Planks);
                }
                self.passable(&[at]);
            }
            _ => {}
        }
        self.horde.new_paths();
        let hp = self.boards.entry(at).or_insert(0.0);
        *hp = (*hp + b.hp).min(b.hp * b.layers as f32);
        self.fx.push((Fx::Boards, mid(at)));
    }
    /// Доска снята. Избитая в щепки в сумку не возвращается.
    pub(crate) fn unboarded(&mut self, k: usize, at: Cell) {
        let full = self.rules.needs.boards.hp;
        let hp = self.boards.get(&at).copied().unwrap_or(full);
        let left = ((hp / full).ceil() - 1.0).max(0.0) * full;
        if hp - left > full * 0.5 {
            self.give_back(k, Item::Boards);
        } else {
            self.say(k, "Доска раскололась");
        }
        if left > 0.0 {
            self.boards.insert(at, left);
            return;
        }
        self.boards.remove(&at);
        self.horde.traces.leave(Clue::Boards, at, self.time);
        if self.c.w.get(at) == B::Boards {
            // В воротах и проломе у самолёта двери нет.
            self.c.w.set_door(at, if self.c.field.gap(at).is_some() { B::Air } else { B::Door });
        } else {
            let whole = self.windows.get(&at).copied().unwrap_or(false);
            for c in self.panes(at) {
                self.c.w.set(c, if whole { B::Glass } else { B::Air });
            }
        }
    }
    pub(crate) fn opening_hint(&self, k: usize) -> Option<String> {
        let at = self.window_at(k)?;
        let boards = if self.players[k].has(Item::Boards) > 0 { "  B: заколотить" } else { "" };
        Some(match self.c.w.get(at) {
            B::Planks => format!("Держите E: снять доску.{}", if boards.is_empty() { "" } else { "  B: прибить ещё одну" }),
            B::Glass => format!("Удар: разбить окно, будет шумно.{boards}"),
            B::Sash => format!("E: закрыть окно.{boards}"),
            _ if boards.is_empty() => return None,
            _ => "B: заколотить окно".into(),
        })
    }

    /// Окна становятся путём для тел: стекло и доски они выбивают по дороге.
    pub(crate) fn passable(&mut self, at: &[Cell]) {
        // Граф строится по проходимым блокам, поэтому стекло на время убирается.
        let mut was = vec![];
        for b in at {
            for y in 0..3 {
                let c = [b[0], b[1] + y, b[2]];
                let now = self.c.w.get(c);
                if matches!(now, B::Glass | B::Planks) {
                    was.push((c, now));
                    self.c.w.put(c[0], c[1], c[2], B::Air);
                }
            }
        }
        for b in at {
            for _ in self.nav.open(&self.c.w, *b) {
                self.links.push(1);
            }
        }
        self.horde.new_paths();
        for (c, b) in was {
            self.c.w.put(c[0], c[1], c[2], b);
        }
    }
    /// За человеком гонятся, а он в доме: ближние окна, до которых тело достаёт с земли, больше не преграда.
    pub(crate) fn windows_give_way(&mut self, k: usize) {
        let r = self.rules.needs.boards.reach;
        if self.horde.hunting(k) == 0 || !self.roofed(cell(self.players[k].p)) {
            return;
        }
        let c = cell(self.players[k].p);
        let mut at = vec![];
        for x in -r..=r {
            for z in -r..=r {
                for y in -1..=2 {
                    let b = [c[0] + x, c[1] + y, c[2] + z];
                    let low = [b[0], b[1] - 1, b[2]];
                    if self.c.w.get(b) == B::Glass && self.c.w.get(low) != B::Glass && self.c.w.get(low).solid() {
                        at.push(b);
                    }
                }
            }
        }
        if at.iter().any(|b| self.nav.at(*b).is_none()) {
            for b in &at {
                self.windows.entry(*b).or_insert(true);
            }
            self.passable(&at);
        }
    }
}
