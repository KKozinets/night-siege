//! Участок вокруг частного дома и то, по чему достаток квартала виден с улицы: мощёные дорожки, клумбы, гаражи и
//! бассейны в богатом; вытоптанная земля, хлам, дощатый туалет, забитые окна и заплаты на стенах в бедном.
//!
//! Каждый участок и каждый дом разыгрывается своими числами (`apart`): новая вещь на одном не меняет остальной город.
use crate::autos::Auto;
use crate::city::*;
use crate::entries::masonry;
use crate::roads::Part;
use crate::villa::Villa;
use world::*;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Участок в осях чертежа: u вдоль улицы, v от неё вглубь.
#[derive(Clone, Copy)]
pub(crate) struct Lot {
    pub p: Pen,
    pub face: u8,
    pub w: i32,
    pub d: i32,
    /// Дом.
    pub house: Rect,
    /// Столбец калитки и столбец ворот гаража.
    pub gate: i32,
    pub car: Option<i32>,
    pub style: Villa,
}

impl City {
    /// Всё на участке, кроме дома.
    pub(crate) fn lay_lot(&mut self, l: &Lot) {
        self.hedge_in(l);
        self.paths(l);
        match self.rich {
            0 => self.slum(l),
            2 => self.estate(l),
            _ => self.garden(l),
        }
    }

    /// Забор с проёмами напротив калитки и ворот. Кованый, штакетник или сетка, профлист с заплатами.
    fn hedge_in(&mut self, l: &Lot) {
        let open = |u: i32, v: i32| v == 0 && ((u - l.gate).abs() <= 1 || l.car.is_some_and(|c| (u - c).abs() <= 1));
        for u in 0..l.w {
            for v in 0..l.d {
                if u != 0 && u != l.w - 1 && v != 0 && v != l.d - 1 || open(u, v) {
                    continue;
                }
                let b = match self.rich {
                    0 => match self.r.range(0, 24) {
                        0 => B::WoodD,
                        1 => B::Fence,
                        2 | 3 => B::Picket,
                        _ => B::Profile,
                    },
                    2 => B::Iron,
                    _ => if l.style == Villa::Dacha { B::Fence } else { B::Picket },
                };
                self.put(l.p, u, G + 1, v, b);
            }
        }
    }

    /// Дорожка к крыльцу и подъезд к гаражу.
    fn paths(&mut self, l: &Lot) {
        let (walk, drive, half) = match self.rich {
            0 => (B::Dirt, B::Gravel, 0),
            2 => (B::Paver, B::Paver, 1),
            _ => (B::Gravel, B::Gravel, 0),
        };
        for v in 0..l.house.z0 + 4 {
            for (at, with, half) in [(Some(l.gate), walk, half), (l.car, drive, 1)] {
                let Some(at) = at else { continue };
                for u in at - half..=at + half {
                    if matches!(self.look(l.p, u, G, v), B::Grass | B::Dirt) && !l.house.has(u, v) && !self.look(l.p, u, G + 1, v).solid() {
                        self.put(l.p, u, G, v, with);
                    }
                }
            }
        }
    }

    /// Прямоугольник w на d с проходом вокруг: ровная земля, пусто, рядом нет дверей. Ищет среди строк от v0 до v1.
    fn spot(&mut self, l: &Lot, (w, d): (i32, i32), (v0, v1): (i32, i32)) -> Option<(i32, i32)> {
        let ok = |c: &City, a: i32, b: i32| {
            (a - 1..=a + w).all(|u| (b - 1..=b + d).all(|v| {
                let (x, z) = l.p.at(u, v);
                let own = u >= a && u < a + w && v >= b && v < b + d;
                let ground = c.look(l.p, u, G, v);
                c.w.stand([x, G + 1, z]) && (!own || matches!(ground, B::Grass | B::Dirt) && (1..6).all(|h| c.look(l.p, u, G + h, v) == B::Air) && !c.by_door(x, G + 1, z, 2))
            }))
        };
        let can: Vec<(i32, i32)> = (2..l.w - 1 - w).flat_map(|a| (v0.max(2)..=v1.min(l.d - 2 - d)).map(move |b| (a, b))).filter(|c| ok(self, c.0, c.1)).collect();
        if can.is_empty() { None } else { Some(self.r.pick(&can)) }
    }
    fn at_spot(&self, l: &Lot, (u, v): (i32, i32), (w, d): (i32, i32)) -> Rect {
        l.p.rect((u, v), (u + w - 1, v + d - 1))
    }

    /// Отдельный гараж сбоку от дома, если своего нет: ворота к улице, к ним полоса от забора.
    fn side_garage(&mut self, l: &Lot, wall: B, drive: B) {
        let (w, d) = (5, 7);
        let mut can = vec![];
        for u in [2, l.w - 2 - w] {
            for v in 3..=l.house.z0.max(4) {
                let m = u + w / 2;
                let clear = (u - 1..=u + w).all(|a| (1..=v + d).all(|b| {
                    let (x, z) = l.p.at(a, b);
                    self.w.stand([x, G + 1, z]) && (1..6).all(|h| self.look(l.p, a, G + h, b) == B::Air) && !self.by_door(x, G + 1, z, 1)
                }));
                if clear && (m - l.gate).abs() > 3 {
                    can.push((u, v, m));
                }
            }
        }
        if can.is_empty() {
            return;
        }
        let (u, v, m) = self.r.pick(&can);
        self.shed(self.at_spot(l, (u, v), (w, d)), l.face, wall, Kind::Garage);
        for a in m - 1..=m + 1 {
            for b in 0..v {
                self.put(l.p, a, G + 1, b, B::Air);
                self.put(l.p, a, G, b, drive);
            }
            // Ворота во всю ширину.
            self.door(l.p, a, G + 1, v);
        }
    }

    /// Машина во дворе. Ставится не на дорогу, поэтому место проверяется здесь: вокруг неё можно пройти.
    fn yard_car(&mut self, l: &Lot, old: bool) {
        let ((model, state, paint), flip) = { let at = l.p.at(l.gate, 0); (self.auto(at, 4), self.r.chance(0.5)) };
        let state = if old { self.r.pick(&[crate::State::Stripped, crate::State::Stripped, crate::State::Burnt, crate::State::Smashed]) } else { state };
        let mut can = vec![];
        for turn in [false, true] {
            let size = if turn { (model.long(), model.wide()) } else { (model.wide(), model.long()) };
            for u in 2..l.w - 1 - size.0 {
                for v in 1..=(l.house.z0 + 4).min(l.d - 2 - size.1) {
                    let clear = (u - 1..=u + size.0).all(|a| (v - 1..=v + size.1).all(|b| {
                        let (x, z) = l.p.at(a, b);
                        self.w.stand([x, G + 1, z]) && (1..5).all(|h| self.look(l.p, a, G + h, b) == B::Air) && !self.by_door(x, G + 1, z, 1)
                    }));
                    // По дорожке к крыльцу машину не ставят.
                    if clear && (l.gate < u - 1 || l.gate > u + size.0) {
                        can.push((u, v, size));
                    }
                }
            }
        }
        if can.is_empty() {
            return;
        }
        let (u, v, size) = self.r.pick(&can);
        let r = self.at_spot(l, (u, v), size);
        let a = Auto { at: [r.x0, G + 1, r.z0], model, state, paint, along: r.d() > r.w(), flip, yaw: 0 };
        for z in r.z0..=r.z1 {
            for x in r.x0..=r.x1 {
                self.w.put(x, G, z, if old { B::Dirt } else { B::Gravel });
            }
        }
        for (c, b) in a.cells() {
            self.w.put(c[0], c[1], c[2], b);
        }
        self.boxes.push((a.cell(0, 0, 0), Kind::Car, self.theme));
        self.cars.push(a);
    }

    /// Грядки за домом.
    fn beds(&mut self, l: &Lot, u1: i32, grown: f32) {
        for v in l.house.z1 + 3..l.d - 2 {
            for u in 2..u1 {
                if u % 3 != 0 && self.look(l.p, u, G + 1, v) == B::Air && self.look(l.p, u, G, v) == B::Grass {
                    self.put(l.p, u, G, v, B::Dirt);
                    if self.r.chance(grown) {
                        self.put(l.p, u, G + 1, v, B::Crop);
                    }
                }
            }
        }
    }
    fn back_shed(&mut self, l: &Lot, wall: B) {
        let s = l.p.rect((l.w - 5, l.d - 5), (l.w - 2, l.d - 2));
        // Перед дверью может стоять машина.
        let step = l.p.at(l.w - 3, l.d - 6);
        if self.w.get([step.0, G + 1, step.1]).pass() && l.d - l.house.z1 - 3 >= 4 && (s.z0..=s.z1).all(|z| (s.x0..=s.x1).all(|x| self.w.get([x, G + 1, z]).pass() && self.w.get([x, G + 3, z]) == B::Air)) {
            self.shed(s, l.face, wall, Kind::Yard);
        }
    }

    /// Обычный участок: сбоку баня, теплица или сад, за домом чаще всего грядки и сарай.
    fn garden(&mut self, l: &Lot) {
        let (h, back) = (l.house, l.house.z1 + 3);
        if l.car.is_none() && self.r.chance(0.35) {
            self.side_garage(l, B::Brick, B::Gravel);
        }
        for r in [Rect::new(h.x1 + 2, 2, l.w - 2, l.d - 2), Rect::new(1, 2, h.x0 - 2, l.d - 2)] {
            if r.w() >= 5 && self.r.chance(0.7) {
                self.plot(l.p, r, l.face);
            }
        }
        let beds = self.r.chance(0.65);
        if beds {
            self.beds(l, l.w - 6, 0.6);
        } else if l.d - 6 - back >= 5 {
            self.plot(l.p, Rect::new(1, back, l.w - 6, l.d - 2), l.face);
        }
        self.back_shed(l, B::WoodD);
    }

    /// Богатый участок: фонари у калитки, живая изгородь, газон вместо грядок, бассейн или беседка, деревья.
    fn estate(&mut self, l: &Lot) {
        for u in [l.gate - 2, l.gate + 2] {
            let (x, z) = l.p.at(u, 1);
            if u > 1 && u < l.w - 2 && self.w.get([x, G, z]) == B::Grass && self.free(Rect::new(x, z, x, z)) && !self.by_door(x, G + 1, z, 1) {
                self.lantern(x, z, 2);
            }
        }
        if l.car.is_none() {
            self.side_garage(l, B::BrickW, B::Paver);
        }
        if self.r.chance(0.6) {
            self.yard_car(l, false);
        }
        // Изгородь вдоль забора с обеих сторон от калитки.
        if self.r.chance(0.55) {
            for u in 1..l.w - 1 {
                let (x, z) = l.p.at(u, 1);
                if self.w.get([x, G, z]) == B::Grass && self.look(l.p, u, G + 1, 1) == B::Air && self.look(l.p, u, G + 1, 2) == B::Air && !self.by_door(x, G + 1, z, 2) {
                    self.put(l.p, u, G + 1, 1, B::Hedge);
                }
            }
        }
        let back = (l.house.z1 + 2, l.d);
        let mut left = 2;
        if self.r.chance(0.6) {
            for (w, d) in [(9, 6), (7, 5), (5, 7), (6, 4)] {
                if let Some((u, v)) = self.spot(l, (w, d), back) {
                    self.basin(l, (u, v), (w, d));
                    left -= 1;
                    break;
                }
            }
        }
        if self.r.chance(0.6) && let Some((u, v)) = self.spot(l, (5, 5), back) {
            self.arbour(self.at_spot(l, (u, v), (5, 5)));
            left -= 1;
        }
        if left > 0 && let Some((u, v)) = self.spot(l, (5, 5), back) {
            let r = self.at_spot(l, (u, v), (5, 5));
            self.shed(r, l.face, B::BrickW, Kind::Yard);
        }
        for _ in 0..2 {
            if let Some((u, v)) = self.spot(l, (3, 3), (2, l.d)) {
                let (x, z) = l.p.at(u + 1, v + 1);
                if !self.by_door(x, G + 1, z, 3) {
                    self.tree(x, z);
                }
            }
        }
        if let Some((u, v)) = self.spot(l, (2, 1), back) {
            (u..u + 2).for_each(|u| self.put(l.p, u, G + 1, v, B::Bench));
        }
    }

    /// Бассейн в один блок глубиной, с плиточным бортом. Хозяев нет: в части воды уже не осталось.
    fn basin(&mut self, l: &Lot, (u0, v0): (i32, i32), (w, d): (i32, i32)) {
        let full = self.r.chance(0.6);
        for u in 0..w {
            for v in 0..d {
                let rim = u == 0 || v == 0 || u == w - 1 || v == d - 1;
                self.put(l.p, u0 + u, G - 1, v0 + v, if rim { B::Concrete } else { B::Tile });
                self.put(l.p, u0 + u, G, v0 + v, if rim { B::Tile } else if full { B::Water } else { B::Air });
            }
        }
        self.build(l.p.rect((u0, v0), (u0 + w - 1, v0 + d - 1)));
    }

    /// Бедный участок: вытоптано, у дома хлам, туалет на улице, сарай из чего нашлось, машина без колёс.
    fn slum(&mut self, l: &Lot) {
        self.trample(l.p.rect((1, 1), (l.w - 2, l.d - 2)), None, 0.34);
        if self.r.chance(0.4) {
            self.yard_car(l, true);
        }
        let wall = self.r.pick(&[B::WoodD, B::Metal, B::WoodD, B::Wood]);
        self.back_shed(l, wall);
        // Дощатый туалет в углу подальше от дома.
        if self.r.chance(0.75) && let Some((u, v)) = self.spot(l, (3, 4), (l.house.z1 + 2, l.d)) {
            self.outhouse(l, (u, v));
        }
        if self.r.chance(0.5) {
            self.beds(l, l.w - 6, 0.25);
        }
        for _ in 0..self.r.range(3, 7) {
            let what = self.r.range(0, 7);
            let size = [(3, 1), (2, 1), (2, 2), (1, 1), (1, 1), (2, 1), (1, 1)][what as usize];
            if let Some(at) = self.spot(l, size, (2, l.d)) {
                self.litter(l, what, at);
            }
        }
    }
    /// Куча хлама на своём месте: брёвна, старый диван, лист железа с досками, бочка, ящик, ванна, телевизор.
    fn litter(&mut self, l: &Lot, what: i32, (u, v): (i32, i32)) {
        let (p, y) = (l.p, G + 1);
        match what {
            0 => (0..3).for_each(|k| self.put(p, u + k, y, v, B::Log)),
            1 => (0..2).for_each(|k| self.put(p, u + k, y, v, B::Sofa)),
            2 => {
                for (k, b) in [((0, 0), B::Metal), ((1, 0), B::WoodD), ((0, 1), B::WoodD)] {
                    self.put(p, u + k.0, y, v + k.1, b);
                }
            }
            3 => self.put(p, u, y, v, B::Bin),
            4 => self.loot(p, u, y, v, B::Crate, Kind::Yard),
            5 => (0..2).for_each(|k| self.put(p, u + k, y, v, B::Metal)),
            _ => self.put(p, u, y, v, B::Tv),
        }
    }
    fn outhouse(&mut self, l: &Lot, (u0, v0): (i32, i32)) {
        for u in 0..3 {
            for v in 0..4 {
                let inner = u == 1 && (v == 1 || v == 2);
                self.put(l.p, u0 + u, G, v0 + v, if inner { B::WoodD } else { B::Dirt });
                (1..3).for_each(|h| self.put(l.p, u0 + u, G + h, v0 + v, if inner { B::Air } else { B::Wood }));
                self.put(l.p, u0 + u, G + 3, v0 + v, B::Metal);
            }
        }
        self.door(l.p, u0 + 1, G + 1, v0);
        self.put(l.p, u0 + 1, G + 1, v0 + 2, B::Toilet);
        self.build(l.p.rect((u0, v0), (u0 + 2, v0 + 3)));
    }

    /// Трава вытоптана пятнами: k — какая часть. id — квартал: чужую землю в прямоугольнике не трогает.
    pub(crate) fn trample(&mut self, r: Rect, id: Option<u16>, k: f32) {
        let q = [self.r.f() * 6.3, self.r.f() * 6.3];
        for z in r.z0..=r.z1 {
            for x in r.x0..=r.x1 {
                let wave = 0.5 + 0.25 * math::sin(x as f32 * 0.61 + q[0]) + 0.25 * math::sin(z as f32 * 0.53 + x as f32 * 0.17 + q[1]);
                let own = id.is_none_or(|id| self.plan.zone(x, z) == id);
                if own && self.w.get([x, G, z]) == B::Grass && !self.w.get([x, G + 1, z]).solid() && wave + (self.r.f() - 0.5) * 0.25 < k {
                    self.w.put(x, G, z, B::Dirt);
                }
            }
        }
    }

    // ---------- Стены и клумбы, когда дома уже стоят ----------

    /// Заплаты на стенах, забитые окна и латаные крыши в бедных кварталах.
    pub(crate) fn wear(&mut self) {
        for i in 0..self.places.len() {
            let (r, kind, floors) = (self.places[i].r, self.places[i].kind, self.places[i].floors);
            if !matches!(kind, Kind::Flat | Kind::Village) || self.wealth((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2) != 0 {
                continue;
            }
            self.apart(r.x0, r.z0, |c| c.wear_house(r, floors));
        }
    }
    fn wear_house(&mut self, r: Rect, floors: i32) {
        let top = G + floors * FLOOR;
        let mut wall: Vec<(Cell, (i32, i32))> = vec![];
        for x in r.x0..=r.x1 {
            for z in r.z0..=r.z1 {
                for y in G + 1..=top {
                    let b = self.w.get([x, y, z]);
                    if masonry(b) && let Some(d) = SIDES.into_iter().find(|d| self.w.get([x + d.0, y, z + d.1]) == B::Air && !r.has(x + d.0, z + d.1)) {
                        wall.push(([x, y, z], d));
                    }
                }
            }
        }
        if wall.is_empty() {
            return;
        }
        // Обвалившаяся штукатурка и бетонные заплаты: чаще у земли.
        for _ in 0..wall.len() / 45 + 1 {
            let (c, d) = self.r.pick(&wall);
            let b = self.w.get(c);
            if c[1] > G + 5 && self.r.chance(0.4) {
                continue;
            }
            let patch = match b {
                B::Panel | B::PanelB | B::PanelT | B::Siding => B::Concrete,
                B::Stucco | B::StuccoG | B::StuccoR | B::StuccoB | B::StuccoY => B::Brick,
                B::Brick | B::BrickW | B::BrickY => B::Concrete,
                B::Wood => B::WoodD,
                B::WoodD => B::Wood,
                _ => continue,
            };
            let along = (d.1.abs(), d.0.abs());
            for _ in 0..self.r.range(2, 6) {
                let (k, h) = (self.r.range(-1, 2), self.r.range(-1, 2));
                let q = [c[0] + along.0 * k, c[1] + h, c[2] + along.1 * k];
                if self.w.get(q) == b && self.w.get([q[0] + d.0, q[1], q[2] + d.1]) == B::Air {
                    self.w.put(q[0], q[1], q[2], patch);
                }
            }
        }
        // Окна: внизу зашиты фанерой или заложены, выше заколочены досками.
        for (c, d) in wall {
            let low = c[1] < G + 4;
            // За окном комната, а не пустота зала в два этажа.
            if !self.w.get([c[0] - d.0, c[1] - 2, c[2] - d.1]).solid() {
                continue;
            }
            let sill = [c[0], c[1] - 1, c[2]];
            if self.w.get(c) != B::Glass || !masonry(self.w.get(sill)) || self.w.get(sill) == B::Glass || !self.r.chance(if low { 0.09 } else { 0.05 }) {
                continue;
            }
            let with = if low { self.r.pick(&[B::WoodD, B::WoodD, B::Brick]) } else { B::Planks };
            let along = (d.1.abs(), d.0.abs());
            for k in -2..=2i32 {
                // Окно целиком: клетки подряд от этой.
                let near = (k.min(0)..=k.max(0)).all(|k| matches!(self.w.get([c[0] + along.0 * k, c[1], c[2] + along.1 * k]), b if b == B::Glass || b == with));
                for h in 0..2 {
                    let q = [c[0] + along.0 * k, c[1] + h, c[2] + along.1 * k];
                    if near && self.w.get(q) == B::Glass {
                        self.w.put(q[0], q[1], q[2], with);
                    }
                }
            }
        }
        // Крыша: листы железа и рубероида поверх старых.
        let tiles: Vec<Cell> = (r.x0 - 1..=r.x1 + 1).flat_map(|x| (r.z0 - 1..=r.z1 + 1).map(move |z| (x, z))).filter_map(|(x, z)| (top..top + 14).rev().find(|&y| self.w.get([x, y, z]) != B::Air).map(|y| [x, y, z])).filter(|c| c[1] > top && matches!(self.w.get(*c), B::Metal | B::Roof | B::RoofR | B::WoodD)).collect();
        if floors > 3 || tiles.is_empty() {
            return;
        }
        for _ in 0..self.r.range(2, 6) {
            let c = self.r.pick(&tiles);
            let old = self.w.get(c);
            let with = self.r.pick(&[B::Metal, B::Roof, B::WoodD]);
            for q in tiles.iter().filter(|q| (q[0] - c[0]).abs() <= 1 && (q[2] - c[2]).abs() <= 1) {
                if self.w.get(*q) == old {
                    self.w.put(q[0], q[1], q[2], with);
                }
            }
        }
    }

    /// Клумбы. Последними: по ним ходят, но ни дверь, ни ящик в них уже не поставят.
    /// В богатом квартале цветы вдоль фасадов и мощёных дорожек, в обычном — палисадник у некоторых домов.
    pub(crate) fn bloom(&mut self) {
        for i in 0..self.places.len() {
            let (r, kind) = (self.places[i].r, self.places[i].kind);
            if !matches!(kind, Kind::Flat | Kind::Village) {
                continue;
            }
            let rich = self.wealth((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2);
            if rich > 0 {
                self.apart(r.x0, r.z0, |c| c.flower_beds(r, rich, kind == Kind::Village));
            }
        }
    }
    fn flower_beds(&mut self, r: Rect, rich: u8, villa: bool) {
        if rich < 2 && !self.r.chance(0.35) {
            return;
        }
        let shift = self.r.range(0, 9);
        let far = if villa && rich == 2 { 8 } else { 3 };
        for z in r.z0 - far..=r.z1 + far {
            for x in r.x0 - far..=r.x1 + far {
                let ground = self.w.get([x, G, z]);
                let near = |c: &City, k: i32, f: fn(B) -> bool, y: i32| SIDES.iter().any(|d| (1..=k).any(|k| f(c.w.get([x + d.0 * k, y, z + d.1 * k]))));
                if self.w.get([x, G + 1, z]) != B::Air || self.w.get([x, G + 2, z]) != B::Air || self.by_door(x, G + 1, z, 1) || self.wet(x, z, 2) {
                    continue;
                }
                let wall = near(self, 1, masonry, G + 2) && near(self, 1, masonry, G + 1);
                let path = villa && near(self, 1, |b| b == B::Paver, G);
                // В мощёном дворе земля под клумбой открыта полосами между входами.
                let paved = matches!(ground, B::Paver) && !villa && wall && self.plan.part(x, z) == Part::None && (x + z + shift).rem_euclid(9) < 6;
                let k = if ground == B::Grass && (wall || path && rich == 2) { if rich == 2 { 0.9 } else { 0.6 } } else if paved && rich == 2 { 1.0 } else { 0.0 };
                if k > 0.0 && self.r.chance(k) {
                    self.w.put(x, G, z, B::Grass);
                    self.w.put(x, G + 1, z, B::Flowers);
                }
            }
        }
    }
}
