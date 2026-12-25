//! Раскладка вещей по ящикам города по таблицам из data/loot.ron. Нужное для побега есть всегда, если побег включён.
use crate::*;

impl Game {
    /// Вынесли ли ящик до игроков: его ещё не обыскивали, а внутри пусто. Ящик с запиской или ключом не в счёт: их надо найти.
    pub fn bare(&self, c: Cell) -> bool {
        !self.opened.contains(&c) && self.loot.get(&c).is_some_and(Vec::is_empty) && !self.c.notes.contains_key(&c) && !self.keys.contains_key(&c)
    }
    /// Обыскан, но часть вещей не влезла в сумку и лежит дальше.
    pub fn kept(&self, c: Cell) -> bool {
        self.opened.contains(&c) && self.loot.get(&c).is_some_and(|v| !v.is_empty())
    }
    pub(crate) fn fill(&mut self) {
        let l = self.rules.loot.clone();
        let r = &mut self.rng;
        for &(at, kind, theme) in &self.c.boxes {
            let b = self.c.w.get(at);
            let table = l.tables.iter().find(|t| t.block == b && (t.places.is_empty() || t.places.contains(&kind))).map_or(&[][..], |t| &t.items[..]);
            let extra = l.themes.iter().filter(|t| t.theme == theme && (t.blocks.is_empty() || t.blocks.contains(&b))).flat_map(|t| t.items.iter().copied());
            let poor = if theme == citygen::Theme::Robbed { l.robbed } else { 1.0 };
            let mut v: Vec<Item> = table.iter().map(|t| (t.0, t.1 * poor)).chain(extra).filter(|t| r.chance(t.1)).map(|t| t.0).collect();
            if l.pick.places.contains(&kind) && r.chance(l.pick.chance) {
                v.push(Item::Pick);
            }
            self.loot.insert(at, v);
        }
        // Ключи в квартире на том же берегу, не в стартовом доме.
        let s = self.c.start;
        let bank = |c: &City, x: i32, z: i32| x < c.river_x(z);
        let home = self.c.place_at(s);
        let can: Vec<Cell> = self
            .c
            .boxes
            .iter()
            .map(|b| b.0)
            // За железом и кладкой ничего обязательного не лежит.
            .filter(|b| !self.c.guarded.contains(b))
            .filter(|b| {
                let d = (b[0] - s[0]).abs() + (b[2] - s[2]).abs();
                self.c.w.get(*b) == l.key.block && (l.key.min..l.key.max).contains(&d) && bank(&self.c, b[0], b[2]) == bank(&self.c, s[0], s[2]) && self.c.place_at(*b) != home
            })
            .collect();
        let k = if can.is_empty() { self.c.boxes[0].0 } else { self.rng.pick(&can) };
        self.loot.get_mut(&k).expect("ящик с ключами").push(Item::Key);
        self.key_at = (self.c.place_at(k).unwrap_or(0), (k[1] - G - 1) / FLOOR + 1);
        for sp in &l.spread {
            let spots: Vec<Cell> = self.c.boxes.iter().filter(|b| sp.places.contains(&b.1) && !self.c.guarded.contains(&b.0)).map(|b| b.0).collect();
            let have = spots.iter().filter(|s| self.loot[*s].contains(&sp.item)).count();
            for _ in have..sp.count {
                if !spots.is_empty() {
                    let at = self.rng.pick(&spots);
                    self.loot.get_mut(&at).expect("ящик").push(sp.item);
                }
            }
        }
        // Участок полиции без единого ствола — обман ожиданий: дежурный пистолет лежит в одном из железных шкафов.
        for p in self.c.places.iter().filter(|p| l.duty.places.contains(&p.kind)) {
            let spots: Vec<Cell> = self.c.boxes.iter().map(|b| b.0).filter(|b| p.r.has(b[0], b[2])).collect();
            let armed = spots.iter().any(|s| self.loot[s].iter().any(|i| self.rules.weapon(*i).is_some_and(|w| w.gun())));
            let spots: Vec<Cell> = spots.into_iter().filter(|s| self.c.w.get(*s) == l.duty.block).collect();
            if !armed && !spots.is_empty() {
                let at = self.rng.pick(&spots);
                self.loot.get_mut(&at).expect("ящик").push(l.duty.item);
            }
        }
        // Запас главного участка: по кругу во все его железные шкафы, до которых доходят без взрывчатки.
        if let Some(p) = self.c.police() {
            let mut spots: Vec<Cell> = self.c.boxes.iter().map(|b| b.0).filter(|b| p.r.has(b[0], b[2]) && self.c.w.get(*b) == l.duty.block && !self.c.guarded.contains(b)).collect();
            spots.sort_unstable();
            let all = l.arsenal.iter().flat_map(|a| std::iter::repeat_n(a.0, a.1 as usize));
            for (at, i) in spots.iter().cycle().zip(all) {
                self.loot.get_mut(at).expect("ящик").push(i);
            }
        }
        // Немного вещей рядом со стартом.
        let mut near: Vec<Cell> = self.c.boxes.iter().map(|b| b.0).filter(|b| !self.c.guarded.contains(b)).collect();
        near.sort_by_key(|b| (b[0] - s[0]).pow(2) + (b[2] - s[2]).pow(2) + (b[1] - s[1]).pow(2) * 9);
        for (b, i) in near.iter().zip(&l.start) {
            self.loot.get_mut(b).expect("ящик").push(*i);
        }
        // Без побега детали машины ни к чему. Убираются после раскладки, чтобы остальное лежало одинаково в обоих режимах.
        if self.setup.aim != Aim::Car {
            let car = &self.rules.car;
            self.loot.values_mut().for_each(|v| v.retain(|i| car.iter().all(|c| c.0 != *i)));
        }
    }
}
