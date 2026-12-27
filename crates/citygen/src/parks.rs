//! Парки разного устройства и то, что стоит вдоль улиц: фонари, урны, лавки, столбы, автобусы, блокпосты.
use crate::autos::{Auto, Model, State};
use crate::city::*;
use crate::events::Event;
use crate::roads::*;
use world::*;

/// Как разбит парк.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Garden {
    /// Прямые дорожки, стриженые изгороди, фонтан.
    Formal,
    /// Пруд с островом и мостками.
    Pond,
    /// Лес посреди города: тропинки и поляна с кострищем.
    Grove,
    /// Аллея к стеле.
    Memorial,
    /// Круглая площадка со сценой-ракушкой и рядами лавок.
    Stage,
}

impl City {
    /// Газон квартала: своя земля, сверху пусто, до реки далеко.
    fn lawn(&self, b: &Block, x: i32, z: i32) -> bool {
        self.plan.zone(x, z) == b.id && matches!(self.w.get([x, G, z]), B::Grass | B::Dirt | B::Gravel) && (1..4).all(|y| self.w.get([x, G + y, z]) == B::Air) && !self.wet(x, z, 4)
    }
    /// Все клетки прямоугольника — газон.
    fn meadow(&self, b: &Block, (x, z): (i32, i32), r: i32) -> bool {
        (z - r..=z + r).all(|k| (x - r..=x + r).all(|i| self.lawn(b, i, k)))
    }
    /// Ставит столбик высотой в одну клетку, если тут газон и он не перегородит дверь.
    fn plant(&mut self, b: &Block, x: i32, z: i32, what: B) {
        if self.lawn(b, x, z) && !self.by_door(x, G + 1, z, 2) {
            self.w.put(x, G + 1, z, what);
        }
    }
    pub(crate) fn lantern(&mut self, x: i32, z: i32, h: i32) {
        for y in 1..h {
            self.w.put(x, G + y, z, B::Post);
        }
        self.w.put(x, G + h, z, B::Lamp);
    }

    /// Разбивает парк. Возвращает, сколько деревьев сажать на тысячу клеток.
    pub(crate) fn lay_park(&mut self, b: &Block) -> i32 {
        use Garden::*;
        let kinds = [Formal, Pond, Grove, Memorial, Stage];
        // Парки идут по кругу: в одном городе они разные.
        self.parks += 1;
        let first = (self.parks as usize + self.core.0 as usize) % kinds.len();
        let (x0, z0) = b.mid;
        let kind = (0..kinds.len()).map(|k| kinds[(first + k) % kinds.len()]).find(|k| {
            let need = match k {
                Formal => 6,
                Pond => 9,
                Memorial | Stage => 7,
                Grove => 0,
            };
            need == 0 || self.meadow(b, (x0, z0), need)
        });
        let kind = kind.unwrap_or(Grove);
        let (a, c) = (self.r.range(5, 12) as f32, self.r.range(0, 60) as f32);
        for z in b.r.z0..=b.r.z1 {
            for x in b.r.x0..=b.r.x1 {
                if !self.lawn(b, x, z) {
                    continue;
                }
                let (u, v) = (x - x0, z - z0);
                let r2 = u * u + v * v;
                let ring = |r: i32, w: i32| (r2 - r * r).abs() < r * w;
                let lay = match kind {
                    Formal => (u.abs() < 2 || v.abs() < 2 || u.abs() % 14 == 13 || v.abs() % 14 == 13 || r2 < 50).then_some(B::Paver),
                    Pond => ((u - v / 3).abs() < 2 && r2 > 64 || (v + u / 3).abs() < 2 && r2 > 64 || ring(10, 2)).then_some(B::Sand),
                    Grove => {
                        // Две петляющие тропы.
                        let s = math::sin_cos(v as f32 / a + c).0 * 6.0;
                        let t = math::sin_cos(u as f32 / a + c).0 * 6.0;
                        ((u as f32 - s).abs() < 1.2 || (v as f32 - t).abs() < 1.2 || r2 < 14).then_some(B::Dirt)
                    }
                    Memorial => {
                        let (u, v) = if b.r.w() > b.r.d() { (v, u) } else { (u, v) };
                        if u.abs() < 3 || r2 < 40 { Some(if u.abs() == 2 && r2 >= 40 { B::Paver } else { B::Granite }) } else { ((v.abs() % 20) == 12).then_some(B::Sand) }
                    }
                    Stage => ((u - v / 4).abs() < 2 || (v + u / 4).abs() < 2 || r2 < 50 || ring(14, 2)).then_some(B::Sand),
                };
                if let Some(l) = lay {
                    self.w.put(x, G, z, l);
                }
            }
        }
        match kind {
            Formal => {
                self.fountain(x0, z0);
                for z in b.r.z0..=b.r.z1 {
                    for x in b.r.x0..=b.r.x1 {
                        let (u, v) = (x - x0, z - z0);
                        let near = u * u + v * v < 70;
                        if near || u % 14 == 0 && v % 14 == 0 {
                            continue;
                        }
                        // Изгородь вдоль главных дорожек с проходами через каждые семь клеток.
                        if (u.abs() == 2 && v.abs() % 7 > 1 || v.abs() == 2 && u.abs() % 7 > 1) && u.abs() != v.abs() {
                            self.plant(b, x, z, B::Hedge);
                        } else if u.abs() == 3 && v.abs() % 14 == 5 || v.abs() == 3 && u.abs() % 14 == 5 {
                            self.plant(b, x, z, B::Bench);
                        }
                    }
                }
                for k in 0..4 {
                    let (u, v) = [(5, 5), (-5, 5), (5, -5), (-5, -5)][k];
                    self.lantern(x0 + u, z0 + v, 4);
                }
                self.landmark(b, "сквер");
                14
            }
            Pond => {
                self.pond(b, x0, z0);
                self.landmark(b, "парк с прудом");
                36
            }
            Grove => {
                for (u, v) in [(3, 0), (3, 1), (-3, 0), (-3, -1), (0, 3), (1, 3)] {
                    if self.w.get([x0 + u, G, z0 + v]) == B::Dirt || self.lawn(b, x0 + u, z0 + v) {
                        self.w.put(x0 + u, G + 1, z0 + v, B::Bench);
                    }
                }
                self.landmark(b, "роща");
                85
            }
            Memorial => {
                self.stele(x0, z0, 9);
                let wide = b.r.w() > b.r.d();
                for k in -60..=60 {
                    let at = |u: i32, v: i32| if wide { (x0 + v, z0 + u) } else { (x0 + u, z0 + v) };
                    if k * k < 64 {
                        continue;
                    }
                    for s in [-1, 1] {
                        let (x, z) = at(s * 5, k);
                        if k % 6 == 0 && self.meadow(b, (x, z), 1) && !self.by_door(x, G + 1, z, 2) {
                            self.tree(x, z);
                        }
                        let (x, z) = at(s * 3, k);
                        match k.rem_euclid(12) {
                            3 => self.plant(b, x, z, B::Bench),
                            9 if self.meadow(b, (x, z), 0) => self.lantern(x, z, 4),
                            _ => {}
                        }
                    }
                }
                self.landmark(b, "мемориал");
                12
            }
            Stage => {
                self.bandstand(x0, z0);
                self.landmark(b, "парк со сценой");
                34
            }
        }
    }

    /// Имя парка держится за его середину: по нему ищут дорогу.
    fn landmark(&mut self, b: &Block, what: &str) {
        let (x, z) = b.mid;
        self.sign(Rect::new(x - 7, z - 7, x + 7, z + 7), 0, Kind::Yard, 1, what);
    }

    /// Круглая чаша с водой и столбом посередине.
    fn fountain(&mut self, x0: i32, z0: i32) {
        for u in -4..=4i32 {
            for v in -4..=4i32 {
                let r2 = u * u + v * v;
                if r2 > 18 {
                    continue;
                }
                self.w.put(x0 + u, G, z0 + v, B::Granite);
                self.w.put(x0 + u, G + 1, z0 + v, if r2 > 9 || r2 == 0 { B::Granite } else { B::Water });
            }
        }
        for y in 2..4 {
            self.w.put(x0, G + y, z0, B::Granite);
        }
        for (u, v) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            self.w.put(x0 + u, G + 3, z0 + v, B::Granite);
        }
    }

    /// Гранитная стела на ступенях.
    pub(crate) fn stele(&mut self, x0: i32, z0: i32, h: i32) {
        for (k, y) in [(4i32, 1), (3, 2)] {
            for u in -k..=k {
                for v in -k..=k {
                    if u.abs() + v.abs() < 2 * k {
                        self.w.put(x0 + u, G + y, z0 + v, B::Granite);
                    }
                }
            }
        }
        for u in -1..=1i32 {
            for v in -1..=1i32 {
                for y in 3..=h {
                    let top = if u == 0 && v == 0 { h } else if u == 0 || v == 0 { h - 2 } else { 4 };
                    if y <= top {
                        self.w.put(x0 + u, G + y, z0 + v, if y == 3 { B::Concrete } else { B::Granite });
                    }
                }
            }
        }
    }

    /// Пруд с неровным берегом, островок с беседкой и мостки через воду.
    fn pond(&mut self, b: &Block, x0: i32, z0: i32) {
        let phase = self.r.range(0, 40) as f32;
        for u in -9..=9i32 {
            for v in -9..=9i32 {
                let r = ((u * u + v * v) as f32).sqrt();
                let wave = math::sin_cos(u as f32 * 0.7 + phase).0 + math::sin_cos(v as f32 * 0.6 - phase).1;
                if r > 7.5 + wave * 0.6 || self.plan.zone(x0 + u, z0 + v) != b.id {
                    continue;
                }
                let isle = r < 2.9;
                let deck = v == 0 || v == 1;
                if isle {
                    self.w.put(x0 + u, G, z0 + v, if r < 2.3 { B::WoodD } else { B::Grass });
                    continue;
                }
                self.w.put(x0 + u, G - 1, z0 + v, B::Sand);
                self.w.put(x0 + u, G, z0 + v, if deck { B::WoodD } else { B::Water });
            }
        }
        for (u, v) in [(-1, -1), (2, -1), (-1, 2), (2, 2)] {
            for y in 1..4 {
                self.w.put(x0 + u, G + y, z0 + v, B::Log);
            }
        }
        for u in -2..=3 {
            for v in -2..=3 {
                self.w.put(x0 + u, G + 4, z0 + v, B::RoofR);
            }
        }
        self.build(Rect::new(x0 - 2, z0 - 2, x0 + 3, z0 + 3));
        for v in [-1, 2] {
            self.w.put(x0, G + 1, z0 + v, B::Bench);
            self.w.put(x0 + 1, G + 1, z0 + v, B::Bench);
        }
        for k in 0..12 {
            let (s, c) = math::sin_cos(k as f32 * std::f32::consts::TAU / 12.0 + 0.2);
            let (x, z) = (x0 + (c * 12.5) as i32, z0 + (s * 12.5) as i32);
            if k % 3 == 0 && self.lawn(b, x, z) {
                self.lantern(x, z, 4);
            } else {
                self.plant(b, x, z, B::Bench);
            }
        }
    }

    /// Летняя эстрада: помост, свод-ракушка, перед ним лавки полукругом.
    fn bandstand(&mut self, x0: i32, z0: i32) {
        let z1 = z0 - 6;
        for u in -4..=4i32 {
            for v in 0..4 {
                let (x, z) = (x0 + u, z1 + v);
                self.w.put(x, G, z, B::WoodD);
                self.w.put(x, G + 1, z, B::Parquet);
                let arch = 4 - (u.abs() - 1).max(0) * 2 / 3 - v / 2;
                for y in 2..8 {
                    let shell = y == arch + 2 || v == 0 && y < arch + 2 || u.abs() == 4 && y < arch + 2;
                    if y <= arch + 2 {
                        self.w.put(x, G + y, z, if shell { if (u + 4) % 2 == 0 { B::StuccoB } else { B::BrickW } } else { B::Air });
                    }
                }
            }
        }
        self.build(Rect::new(x0 - 4, z1, x0 + 4, z1 + 3));
        self.w.put(x0 + 2, G + 1, z1 + 4, B::Stair);
        for v in [0, 2, 4] {
            for u in -5..=5i32 {
                if u.abs() > 1 {
                    self.w.put(x0 + u, G + 1, z0 + v, B::Bench);
                }
            }
        }
    }

    // ---------- Вдоль улиц ----------

    /// Вокруг клетки пусто и ровно: столб здесь никому не перегородит дорогу.
    fn roomy(&self, x: i32, z: i32, r: i32) -> bool {
        (z - r..=z + r).all(|k| (x - r..=x + r).all(|i| self.w.stand([i, G + 1, k]))) && !self.by_door(x, G + 1, z, 2)
    }
    /// Край тротуара напротив точки улицы: первая клетка тротуара от оси.
    fn kerb(&self, road: &Road, k: usize, side: f32) -> Option<(i32, i32)> {
        let (a, b) = (road.line[k], road.line[k + 1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.01);
        (0..24).map(|i| i as f32 * 0.5).map(|o| ((a[0] - d[1] / l * o * side).floor() as i32, (a[1] + d[0] / l * o * side).floor() as i32)).find(|&(x, z)| self.plan.part(x, z) == Part::Walk)
    }

    /// Фонари, урны и лавки вдоль улиц; в частном секторе деревянные столбы с проводами.
    pub(crate) fn street_poles(&mut self) {
        let mut spots = vec![];
        for road in &self.plan.roads {
            let step = match road.way {
                Way::Avenue => 10.0,
                Way::Street | Way::Bank => 13.0,
                Way::Lane => 19.0,
                Way::Foot => 11.0,
                Way::Dirt => 17.0,
            };
            let (mut run, mut n) = (0.0, 0);
            for (k, p) in road.line.windows(2).enumerate() {
                run += gap(p[0], p[1]);
                if run < step {
                    continue;
                }
                (run, n) = (0.0, n + 1);
                let sides: &[f32] = if road.way == Way::Avenue { &[1.0, -1.0] } else if n % 2 == 0 { &[1.0] } else { &[-1.0] };
                for &s in sides {
                    let c = match road.way {
                        // Здесь тротуара нет: столб стоит у края.
                        Way::Foot | Way::Dirt => {
                            let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
                            let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.01);
                            let out = if road.way == Way::Foot { 1.8 } else { 3.6 } * s;
                            Some(((p[0][0] - d[1] / l * out).floor() as i32, (p[0][1] + d[0] / l * out).floor() as i32))
                        }
                        _ => self.kerb(road, k, s),
                    };
                    if let Some((x, z)) = c {
                        spots.push((x, z, road.way, n));
                    }
                }
            }
        }
        for (x, z, way, n) in spots {
            if self.wet(x, z, 3) || !self.roomy(x, z, 1) || (4..8).any(|y| self.w.get([x, G + y, z]) != B::Air) {
                continue;
            }
            if way == Way::Dirt {
                for y in 1..7 {
                    self.w.put(x, G + y, z, B::Log);
                }
                for (a, b) in [(1, 0), (-1, 0)] {
                    self.w.put(x + a, G + 6, z + b, B::Fence);
                }
                continue;
            }
            match n % 5 {
                2 if way != Way::Lane => self.w.put(x, G + 1, z, B::Bin),
                4 if matches!(way, Way::Foot | Way::Bank) => self.w.put(x, G + 1, z, B::Bench),
                _ => self.lantern(x, z, if way == Way::Foot { 4 } else { 6 }),
            }
        }
    }

    /// Брошенные автобусы на больших улицах и блокпосты у мостов.
    pub(crate) fn wrecks(&mut self) {
        let mut stops = vec![];
        let mut posts = vec![];
        for road in &self.plan.roads {
            if !matches!(road.way, Way::Avenue | Way::Street | Way::Bank) {
                continue;
            }
            for (k, p) in road.line.windows(2).enumerate().skip(3) {
                let (x, z) = (p[0][0] as i32, p[0][1] as i32);
                if k % 9 == 0 {
                    let d = [(p[1][0] - p[0][0]).abs(), (p[1][1] - p[0][1]).abs()];
                    if d[0].min(d[1]) < d[0].max(d[1]) * 0.35 {
                        stops.push((x, z, d[1] > d[0]));
                    }
                }
                // Въезд на мост: суша, а через десять шагов вода.
                if road.bridge.is_some() && k % 2 == 0 && !self.wet(x, z, 6) && road.line.get(k + 6).is_some_and(|q| self.wet(q[0] as i32, q[1] as i32, 2)) {
                    posts.push((x, z));
                }
            }
        }
        let mut left = self.r.range(5, 9);
        for _ in 0..400 {
            if left == 0 || stops.is_empty() {
                break;
            }
            let i = self.r.range(0, stops.len() as i32) as usize;
            let (x, z, along) = stops.swap_remove(i);
            let side = self.r.range(-5, 6);
            let r = if along { Rect::new(x + side, z, x + side + 3, z + 10) } else { Rect::new(x, z + side, x + 10, z + side + 3) };
            left -= self.bus(r, along) as i32;
        }
        let mut left = self.r.range(2, 4);
        for _ in 0..60 {
            if left == 0 || posts.is_empty() {
                break;
            }
            let i = self.r.range(0, posts.len() as i32) as usize;
            let (x, z) = posts.swap_remove(i);
            // Два поста у одного въезда ни к чему.
            if self.events.iter().all(|(_, c)| (c[0] - x).abs().max((c[2] - z).abs()) > 30) {
                left -= self.checkpoint(x, z) as i32;
            }
        }
    }

    /// Автобус 4 на 11: внутрь можно войти и отсидеться. Обе двери с правого борта, нос в начале чертежа.
    fn bus(&mut self, r: Rect, along: bool) -> bool {
        for z in r.z0 - 2..=r.z1 + 2 {
            for x in r.x0 - 2..=r.x1 + 2 {
                let inner = r.has(x, z);
                if !self.w.stand([x, G + 1, z]) || self.wet(x, z, 5) || inner && !matches!(self.w.get([x, G, z]), B::Asphalt | B::Mark) || inner && (1..6).any(|y| self.w.get([x, G + y, z]) != B::Air) {
                    return false;
                }
            }
        }
        // Жёлтый, красный, синий или белый.
        let paint = self.r.pick(&[7, 0, 1, 4]);
        let back = self.r.chance(0.5);
        // Едет в любую из двух сторон, двери всегда справа по ходу.
        let p = Pen::new(r, if along { 2 } else { 0 } + u8::from(back));
        for u in 0..11 {
            for v in 0..4 {
                self.put(p, u, G, v, B::Lino);
            }
        }
        let a = Auto { at: [r.x0, G + 1, r.z0], model: Model::Bus, state: State::Whole, paint, along, flip: along == back, yaw: 0 };
        a.cells().for_each(|(c, b)| self.w.put(c[0], c[1], c[2], b));
        self.cars.push(a);
        self.build(r);
        for u in [3, 4, 5, 6, 8] {
            if self.r.chance(0.85) {
                self.put(p, u, G + 1, 2, B::Chair);
            }
        }
        self.loot(p, 9, G + 1, 2, B::Crate, Kind::Car);
        true
    }

    /// Блокпост: бетонные блоки в шахматном порядке, будка и ящик с тем, что бросили солдаты.
    fn checkpoint(&mut self, x0: i32, z0: i32) -> bool {
        let mut blocks = vec![];
        for (u, v) in [(-6, -1), (-5, -1), (-2, 1), (-1, 1), (0, 1), (3, -1), (4, -1), (5, -1)] {
            for (x, z) in [(x0 + u, z0 + v), (x0 + v, z0 + u)] {
                blocks.push((x, z));
            }
        }
        // Ряд поперёк дороги: из двух направлений берём то, где он целиком на асфальте.
        let ways: Vec<Vec<(i32, i32)>> = (0..2).map(|k| blocks.iter().skip(k).step_by(2).copied().collect()).collect();
        // Пол автобуса тоже свободен, но блоки внутрь не ставят.
        let road = |c: &City, (x, z): (i32, i32)| c.w.get([x, G, z]) != B::Lino && c.roomy(x, z, 0) && matches!(c.plan.part(x, z), Part::Walk | Part::Axis | Part::Road) && !c.wet(x, z, 3);
        let Some(row) = ways.into_iter().find(|w| w.iter().filter(|&&c| road(self, c)).count() >= 6) else { return false };
        for &(x, z) in row.iter().filter(|&&c| road(self, c)).collect::<Vec<_>>() {
            self.w.put(x, G + 1, z, B::Concrete);
        }
        for (u, v) in [(2, 3), (-3, 3), (3, -3), (-2, -3), (4, 0), (0, 4)] {
            let (x, z) = (x0 + u, z0 + v);
            if self.roomy(x, z, 1) && !self.wet(x, z, 3) {
                self.w.put(x, G + 1, z, B::Locker);
                self.w.put(x, G + 2, z, B::Locker);
                self.boxes.push(([x, G + 1, z], Kind::Police, self.theme));
                self.events.push((Event::Post, [x, G + 1, z]));
                break;
            }
        }
        true
    }
}
