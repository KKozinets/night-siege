//! Застройка: улицы ложатся на землю, кварталы получают район и заполняются домами.
//!
//! Дома стоят по осям мира, а улицы идут как угодно, поэтому дома вдоль косой улицы встают уступами: каждый следующий
//! подвинут к красной линии (`Front`), соседние смыкаются боками, а в уступах перед фасадами остаются палисадники.
//! Дом ставится только целиком внутри квартала, и подход от двери до улицы больше никто не займёт.
use crate::city::*;
use crate::clinic::*;
use crate::guard::*;
use crate::learn::*;
use crate::houses::*;
use crate::roads::*;
use crate::section::Build;
use crate::shops::*;
use crate::sights::Sight;
use crate::stay::*;
use world::*;

/// Красная линия квартала с одной стороны света: face — куда смотрят фасады,
/// run — подряд по u клетки (u вдоль фасада, v первая свободная от улицы).
pub(crate) struct Front {
    pub face: u8,
    pub run: Vec<(i32, i32)>,
}
impl Front {
    /// Вглубь квартала v растёт или убывает.
    fn inward(&self) -> i32 {
        if self.face.is_multiple_of(2) { 1 } else { -1 }
    }
    /// Участок шириной w и глубиной d с места i, на back клеток дальше от улицы. None, если линия здесь слишком косая.
    pub(crate) fn lot(&self, i: usize, w: i32, d: i32, back: i32, slack: i32) -> Option<Rect> {
        let span = self.run.get(i..i + w as usize)?;
        let k = self.inward();
        let (lo, hi) = span.iter().fold((i32::MAX, i32::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        if hi - lo > slack {
            return None;
        }
        let (u, v) = (span[0].0, if k > 0 { hi } else { lo } + back * k);
        Some(match self.face {
            0 => Rect::new(u, v, u + w - 1, v + d - 1),
            1 => Rect::new(u, v - d + 1, u + w - 1, v),
            2 => Rect::new(v, u, v + d - 1, u + w - 1),
            _ => Rect::new(v - d + 1, u, v, u + w - 1),
        })
    }
    /// Клетки между улицей и участком: подход к дверям.
    fn yard(&self, i: usize, w: i32, lot: Rect) -> Vec<(i32, i32)> {
        let k = self.inward();
        let end = [lot.z0, lot.z1, lot.x0, lot.x1][self.face as usize];
        let run = &self.run[i..i + w as usize];
        run.iter().flat_map(|&(u, v)| (0..(end - v) * k).map(move |n| (u, v + n * k))).map(|(u, v)| if self.face < 2 { (u, v) } else { (v, u) }).collect()
    }
}

/// Размер следующего дома: ширина, глубины по убыванию желания, отступ от улицы.
struct Size {
    w: i32,
    deep: Vec<i32>,
    back: i32,
}

/// Длинный дом, который сейчас строится: все подъезды одной высоты и отделки.
struct Slab {
    floors: i32,
    look: Look,
    /// Ширина и глубина подъезда.
    w: i32,
    d: i32,
    left: i32,
    last: Option<Rect>,
    /// Лесенка: каждый следующий подъезд выше или ниже на столько этажей.
    rise: i32,
    /// Гребёнка: подъезды через один отступают от улицы на столько клеток.
    comb: i32,
    n: i32,
}

/// Чем застроен микрорайон.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Estate {
    /// Пятиэтажки.
    Low,
    /// Девятиэтажные ленты.
    Long,
    /// Башни.
    Towers,
    Mixed,
    /// Кирпичные дома средней высоты вокруг мощёного двора.
    Club,
}
impl Slab {
    fn new(r: &mut Rng, e: Estate, rich: u8) -> Self {
        let low = match e {
            Estate::Low => true,
            Estate::Mixed => r.chance(0.5),
            _ => false,
        };
        let era = if e == Estate::Club { Era::Tower } else if low { Era::Khrush } else { Era::Panel };
        let floors = if e == Estate::Club { r.range(5, 9) } else if low { r.pick(&[3, 4, 5, 5, 5]) } else { r.pick(&[7, 9, 9, 10]) };
        let form = r.range(0, 10);
        let rise = if !low && form < 3 { r.pick(&[1, 2, -1, 1]) } else { 0 };
        let comb = if (3..6).contains(&form) { r.range(2, 4) } else { 0 };
        Slab { floors, look: Look::of(r, era, rich), w: r.range(23, 32), d: r.range(14, 18), left: r.range(1, 4), last: None, rise, comb, n: 0 }
    }
}

impl Slab {
    /// Как дом называют местные.
    fn what(e: Estate, floors: i32) -> &'static str {
        if e == Estate::Club { "кирпичный дом" } else if floors < 6 { "пятиэтажка" } else { "панельный дом" }
    }
}

/// Особое здание, которому ещё ищут место.
/// По какому чертежу строить, если у вида их несколько.
#[derive(Clone, Copy)]
enum Sort {
    Learn(Learn),
    Shop(Shop),
}
struct Site {
    kind: Kind,
    w: i32,
    d: i32,
    floors: i32,
    wall: B,
    what: &'static str,
    plan: Option<Sort>,
}
impl Site {
    fn new(r: &mut Rng, kind: Kind, main: bool) -> Self {
        let (w, d, floors, wall, what) = match kind {
            Kind::Hospital if main => (wards().0, wards().1, 3, r.pick(&[B::Stucco, B::StuccoG, B::BrickW]), "больница"),
            Kind::Hospital => (outpatient().0, outpatient().1, 2, r.pick(&[B::Stucco, B::BrickW, B::StuccoY]), "поликлиника"),
            Kind::School => {
                // В каждом городе есть большая школа, а садов и школ вокруг зала больше, чем институтов.
                let (l, wall, what) = if main { (Learn::School, r.pick(&[B::BrickY, B::BrickW, B::StuccoY]), "школа") } else {
                    r.pick(&[(Learn::School, B::BrickY, "школа"), (Learn::Yard, B::Brick, "школа"), (Learn::Nursery, B::Stucco, "детский сад"), (Learn::Nursery, B::StuccoB, "детский сад"), (Learn::Trade, B::Brick, "техникум"), (Learn::Trade, B::StuccoG, "техникум"), (Learn::Uni, B::StuccoY, "институт"), (Learn::Uni, B::StuccoG, "институт")])
                };
                let (w, d) = l.size();
                return Site { kind, w, d, floors: l.floors().len() as i32, wall, what, plan: Some(Sort::Learn(l)) };
            }
            Kind::Market => {
                let (s, wall, what) = if main { (Shop::Super, r.pick(&[B::Concrete, B::StuccoB, B::BrickW]), "супермаркет") } else {
                    r.pick(&[(Shop::Super, B::Concrete, "супермаркет"), (Shop::Grocer, B::Brick, "продукты"), (Shop::Bazaar, B::BrickY, "крытый рынок"), (Shop::Hardware, B::Stucco, "хозтовары")])
                };
                let (w, d) = s.size();
                return Site { kind, w, d, floors: s.floors().len() as i32, wall, what, plan: Some(Sort::Shop(s)) };
            }
            Kind::Police if main => (precinct().0, precinct().1, 2, B::StuccoG, "полиция"),
            Kind::Police => (outpost().0, outpost().1, 1, B::StuccoG, "опорный пункт полиции"),
            Kind::Gas => (14, 21, 1, B::Stucco, "заправка"),
            _ => (r.range(3, 7) * 6, 23, 1, r.pick(&[B::Brick, B::Metal, B::Concrete]), "гаражи"),
        };
        Site { kind, w, d, floors, wall, what, plan: None }
    }
}

fn at(x: i32, z: i32) -> usize {
    (z * NX + x) as usize
}

impl City {
    // ---------- Улицы ----------

    /// Кладёт магистрали, площадь и улицы кварталов на план, потом на землю.
    pub(crate) fn network(&mut self, bones: Bones) {
        let mut plan = std::mem::take(&mut self.plan);
        let mut names = Names::new(&mut self.r);
        let core = bones.core;
        // Числа заданы для обычного города.
        let belt = RING * self.size.scale();
        self.core = (core[0] as i32, core[1] as i32);
        let far = |x: f32, z: f32| ((x - core[0]).powi(2) + (z - core[1]).powi(2)).sqrt();
        // У воды улица кончается набережной, если это не мост.
        let dry = |c: &City, x: f32, z: f32| !c.wet(x as i32, z as i32, 7);
        // Линия объездной начинается у реки, чтобы не рвать её посреди берега.
        let mut ring = bones.ring;
        let cut = ring.iter().position(|p| !dry(self, p[0], p[1])).unwrap_or(0);
        ring.rotate_left(cut);
        ring.push(ring[0]);
        plan.lay(&Road { way: Way::Street, name: "Объездная".into(), line: ring, main: true, bridge: None }, |x, z| dry(self, x, z));
        // Въезды: шоссе вливается в объездную.
        for (k, g) in bones.gates.into_iter().enumerate() {
            let step = |s: i32| [(g, s), (g, NZ - 1 - s), (s, g), (NX - 1 - s, g)][k];
            let Some(s) = (0..C).find(|&s| plan.inner(step(s).0, step(s).1)) else { continue };
            let line = [step(s - 9), step(s + 3)].map(|p| [p.0 as f32 + 0.5, p.1 as f32 + 0.5]).to_vec();
            let name = ["Северное шоссе", "Южное шоссе", "Западное шоссе", "Восточное шоссе"][k];
            plan.lay(&Road { way: Way::Street, name: name.into(), line, main: false, bridge: None }, |_, _| true);
        }
        let inner = plan.inner.clone();
        let mut quays = ["Набережная", "Заречная набережная"].into_iter();
        for d in bones.drafts {
            let name = if d.way == Way::Bank { quays.next().unwrap_or("Набережная").into() } else if d.bridge == Some(Bridge::Foot) { "Пешеходный мост".into() } else { names.next(d.way) };
            let road = Road { way: d.way, name, line: d.line, main: !d.core, bridge: d.bridge };
            plan.lay(&road, |x, z| {
                let r = far(x, z);
                inside([x as i32, 0, z as i32]) && inner[at(x as i32, z as i32)] && (d.bridge.is_some() || d.way == Way::Bank || dry(self, x, z)) && !(d.outer && r < belt - 1.0) && !(d.core && r > belt + 1.0) && (x - self.river[z as usize] as f32) * d.side >= 0.0
            });
        }
        plan.square = (core, 29.0);
        plan.round(core, 29.0, Part::Square, 0);
        // Районы решают, как мельчить кварталы.
        let mood = Mood::new(self);
        let cut = |x: i32, z: i32| match mood.district(self, x, z) {
            // В центре часть проходов пешеходные.
            District::Center => Cut { area: 2400, long: 90.0, wide: Way::Street, small: if (x + z) % 3 == 0 { Way::Foot } else { Way::Lane }, blind: false },
            District::Old => Cut { area: 2500, long: 90.0, wide: Way::Street, small: if (x + z) % 5 == 0 { Way::Foot } else { Way::Lane }, blind: false },
            District::Industry => Cut { area: 5200, long: 120.0, wide: Way::Street, small: Way::Lane, blind: false },
            District::Village => Cut { area: 7600, long: 140.0, wide: Way::Street, small: Way::Dirt, blind: true },
            _ => Cut { area: 4300, long: 110.0, wide: Way::Street, small: Way::Lane, blind: false },
        };
        let mut r = self.r.clone();
        plan.split(&mut r, |x, z| !self.wet(x, z, 4), cut, &mut names);
        self.r = r;
        for b in &plan.blocks {
            self.blocks.push((b.r, mood.district(self, b.mid.0, b.mid.1)));
        }
        self.plan = plan;
        self.rails(bones.rail);
        self.pave();
        for road in &self.plan.roads {
            let Some(kind) = road.bridge else { continue };
            let mid = road.line.iter().map(|p| (p[0] as i32, p[1] as i32)).min_by_key(|p| (p.0 - self.river[p.1 as usize]).abs());
            if let Some((x, z)) = mid.filter(|p| self.wet(p.0, p.1, 0)) {
                self.spans.push(([x, G + 1, z], kind));
            }
        }
        // Порядок с севера на юг: по нему улей зовёт мосты М1, М2.
        self.spans.sort_by_key(|s| s.0[2]);
        self.bridges = self.spans.iter().filter(|s| s.1 != Bridge::Broken).map(|s| s.0).collect();
    }

    /// Покрытие улиц, мосты, парапеты.
    fn pave(&mut self) {
        let (lo, hi) = (self.size.lo() - 12, self.size.hi() + 12);
        for z in lo..hi {
            for x in lo..hi {
                let i = at(x, z);
                let part = self.plan.part[i];
                if part == Part::None {
                    continue;
                }
                let deck = self.wet(x, z, 2);
                let b = if part == Part::Square {
                    if (x - self.core.0).rem_euclid(8) == 0 || (z - self.core.1).rem_euclid(8) == 0 { B::Granite } else { B::Paver }
                } else {
                    let road = &self.plan.roads[self.plan.owner[i] as usize];
                    if deck && road.bridge.is_none() {
                        continue;
                    }
                    if deck && road.bridge == Some(Bridge::Broken) && !wreck(&mut self.w, (x - self.river[z as usize]).abs(), x, z, part) {
                        continue;
                    }
                    let (d, s) = self.plan.side[i];
                    match (road.way, part) {
                        (Way::Foot, _) => if d as i32 % 3 == 2 { B::Walk } else { B::Paver },
                        (_, Part::Walk) => B::Walk,
                        (Way::Dirt, _) => B::Gravel,
                        // Разделительная полоса зелёная, на мосту бетонная.
                        (Way::Avenue, Part::Axis) => if deck { B::Concrete } else { B::Grass },
                        (Way::Avenue, _) => if (3.3..4.3).contains(&d) && s as i32 % 6 < 3 && s > 1.0 && s < road.len() - 1.0 { B::Mark } else { B::Asphalt },
                        (_, Part::Axis) => if s as i32 % 6 < 3 { B::Mark } else { B::Asphalt },
                        _ => B::Asphalt,
                    }
                };
                self.w.put(x, G, z, b);
                // Перила моста: крайние клетки настила.
                let edge = |p: &Plan| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, c)| p.part(x + a, z + c) == Part::None);
                let foot = part != Part::Square && self.plan.roads[self.plan.owner[i] as usize].way == Way::Foot;
                if deck && (part == Part::Walk || foot) && edge(&self.plan) {
                    self.w.put(x, G + 1, z, B::Fence);
                }
            }
        }
        // Щели между настилом и берегом: из колодца в одну клетку не выбраться.
        for _ in 0..3 {
            for z in lo..hi {
                for x in lo..hi {
                    if self.w.get([x, G, z]).pass() && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(a, c)| !self.w.get([x + a, G, z + c]).pass()).count() > 2 {
                        self.w.put(x, G, z, B::Concrete);
                    }
                }
            }
        }
        // Парапет набережной вдоль воды; каждые 26 блоков спуск, иначе из реки не выбраться.
        for z in lo..hi {
            for x in lo..hi {
                let i = at(x, z);
                if self.plan.part[i] == Part::Walk && self.plan.roads[self.plan.owner[i] as usize].way == Way::Bank && !self.wet(x, z, 2) {
                    let water = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, c)| self.plan.part(x + a, z + c) == Part::None && self.wet(x + a, z + c, 5));
                    if water && z % 26 > 2 && self.w.get([x, G + 1, z]) == B::Air {
                        self.w.put(x, G + 1, z, B::Fence);
                    }
                }
            }
        }
    }

    /// Железная дорога по краю города с мостом через реку: по бокам фермы, под ними перила.
    fn rails(&mut self, z0: i32) {
        let (lo, hi) = (self.size.lo(), self.size.hi());
        for x in lo..hi {
            for k in -2..9 {
                let z = z0 + k;
                let deck = self.wet(x, z, 2);
                // Шоссе лежит поверх путей и там, где под ними ручей.
                if matches!(self.w.get([x, G, z]), B::Asphalt | B::Mark) {
                    continue;
                }
                if deck || matches!(self.w.get([x, G, z]), B::Grass | B::Dirt | B::Sand) {
                    if deck && matches!(k, -2 | 8) {
                        self.w.put(x, G + 1, z, B::Fence);
                        for y in 1..=5 {
                            if y == 5 || x % 5 == 0 {
                                self.w.put(x, G + y, z, B::Metal);
                            }
                        }
                    }
                    let b = if matches!(k, 1 | 3 | 5 | 7) { B::Rail } else if (0..=8).contains(&k) && x % 2 == 0 { B::WoodD } else { B::Gravel };
                    self.w.put(x, G, z, b);
                }
            }
        }
        self.spans.push(([self.river[(z0 + 4) as usize], G + 1, z0 + 4], Bridge::Rail));
        let mut x = lo + self.r.range(12, 40);
        while x < hi - 24 {
            let row = z0 + self.r.pick(&[0, 4]);
            let lot = Rect::new(x, row, x + 9, row + 3);
            if self.free(lot) && !self.wet(lot.x0, row, 6) && !self.wet(lot.x1, row, 6) && (lot.x0 - 2..=lot.x1 + 2).all(|x| matches!(self.w.get([x, G, row + 1]), B::Rail | B::WoodD | B::Gravel)) && self.r.chance(0.6) {
                self.shed(lot, self.r.0 as u8 % 2, B::Metal, Kind::Factory);
            }
            x += self.r.range(11, 20);
        }
    }

    // ---------- Кварталы ----------

    /// Заполняет все кварталы: особые здания, дома, дворы, зелень, машины на улицах.
    pub(crate) fn quarters(&mut self) {
        let blocks = self.plan.blocks.clone();
        // У каждого квартала свои случайные числа: правка в одном доме не меняет остальной город.
        let own = self.r.0;
        // Парки: по нескольку на город, не в центре и не в самых мелких кварталах.
        for (i, b) in blocks.iter().enumerate() {
            let d = self.blocks[i].1;
            let odds = match d {
                District::Center | District::Industry => 0.0,
                District::Village => 0.05,
                _ => 0.07,
            };
            if b.area > 1800 && self.r.chance(odds) {
                self.blocks[i].1 = District::Park;
            }
        }
        // Меньше трёх парков не бывает: недостающие берём из самых больших жилых кварталов через один.
        let green = self.blocks.iter().filter(|b| b.1 == District::Park).count();
        let mut can: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].area > 1500 && matches!(self.blocks[i].1, District::Old | District::Panel | District::Village)).collect();
        for _ in green..3 {
            if can.is_empty() {
                break;
            }
            let i = self.r.range(0, can.len() as i32) as usize;
            self.blocks[can.swap_remove(i)].1 = District::Park;
        }
        self.grades(&blocks);
        self.plaza();
        let mut used = self.specials(&blocks);
        self.sights(&blocks, &mut used);
        self.civic(&blocks, &mut used);
        // Таунхаусы есть в каждом городе: если раньше они не выпали, их получает последний подходящий квартал.
        let last = blocks.iter().rev().find(|b| b.area > 1200 && matches!(self.blocks[b.id as usize].1, District::Old | District::Village)).map(|b| b.id);
        for b in &blocks {
            let d = self.blocks[b.id as usize].1;
            self.rich = self.grade[b.id as usize];
            let rows = last == Some(b.id) && !self.places.iter().any(|p| p.name.starts_with("таунхаус"));
            let keep = std::mem::replace(&mut self.r, Rng::new(own ^ (b.id as u64 + 1) << 32));
            // Крошечный треугольник у перекрёстка — сквер.
            if b.area >= 420 {
                match d {
                    District::Center => self.center(b),
                    District::Old => self.old(b, rows),
                    District::Panel => self.panel(b),
                    District::Village => self.village(b, rows),
                    District::Industry => self.industry(b),
                    District::Park | District::Hamlet => {}
                }
            }
            let trees = if d == District::Park { self.lay_park(b) } else { 0 };
            self.yards(b, d);
            self.green(b, d, trees);
            self.r = keep;
        }
        self.rich = 1;
        self.open_sides();
        self.wear();
        self.avenues();
        self.wrecks();
        self.cars();
        self.street_poles();
    }

    /// Достаток кварталов. Плавное поле от места: выше у площади, парков и воды, ниже у заводов, рельсов и объездной,
    /// поэтому богатые кварталы лежат рядом друг с другом, бедные тоже. Границы между ними выбраны по площади:
    /// в каждом городе и в каждом его районе есть и те и другие.
    fn grades(&mut self, blocks: &[Block]) {
        let p: [f32; 4] = std::array::from_fn(|_| self.r.f() * 6.3);
        let out: Vec<bool> = self.plan.inner.iter().map(|i| !i).collect();
        let rim = spread_from(&out, 120);
        let far = |a: (i32, i32), b: (i32, i32)| (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f32).sqrt();
        let near = |c: &City, b: &Block, d: District| blocks.iter().filter(|o| o.id != b.id && o.area > 900 && c.blocks[o.id as usize].1 == d).map(|o| far(o.mid, b.mid)).fold(1e6, f32::min);
        let pull = |d: f32, max: f32| (1.0 - d / max).max(0.0);
        let mut list: Vec<(f32, District, i32, usize)> = vec![];
        for b in blocks {
            let (x, z) = (b.mid.0 as f32, b.mid.1 as f32);
            let wave = math::sin(x * 0.011 + p[0]) * math::cos(z * 0.012 + p[1]) + 0.6 * math::sin((x + z) * 0.009 + p[2]) + 0.4 * math::cos((x - z) * 0.013 + p[3]);
            let good = 0.8 * pull(far(b.mid, self.core), 260.0) + 0.8 * pull(near(self, b, District::Park), 130.0) + 0.4 * pull((b.mid.0 - self.river[b.mid.1 as usize]).abs() as f32, 110.0);
            let bad = 1.1 * pull(near(self, b, District::Industry), 200.0) + 0.7 * pull(rim[at(b.mid.0, b.mid.1)] as f32, 70.0);
            list.push((0.6 * wave + good - bad, self.blocks[b.id as usize].1, b.area, b.id as usize));
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.3.cmp(&b.3)));
        self.grade = vec![1; blocks.len()];
        // Место в городе и место среди своего района: доля площади кварталов беднее этого.
        let rank = |k: usize, own: bool| {
            let (mut under, mut all) = (0, 0);
            for (i, q) in list.iter().enumerate().filter(|(_, q)| q.1 != District::Industry && (!own || q.1 == list[k].1)) {
                under += if i < k { q.2 * 2 } else if i == k { q.2 } else { 0 };
                all += q.2 * 2;
            }
            under as f32 / all.max(1) as f32
        };
        for (k, q) in list.iter().enumerate() {
            let r = 0.45 * rank(k, false) + 0.55 * rank(k, true);
            self.grade[q.3] = if q.1 == District::Industry || r < 0.32 { 0 } else if r > 0.7 { 2 } else { 1 };
        }
    }

    /// Стороны квартала, выходящие на улицу, длинные первыми.
    pub(crate) fn fronts(&self, b: &Block) -> Vec<Front> {
        let mut out = vec![];
        for face in 0..4u8 {
            let (dx, dz) = [(0, -1), (0, 1), (-1, 0), (1, 0)][face as usize];
            let mut cells: Vec<(i32, i32)> = vec![];
            for z in b.r.z0..=b.r.z1 {
                for x in b.r.x0..=b.r.x1 {
                    if self.plan.zone(x, z) == b.id && self.plan.zone(x + dx, z + dz) != b.id && self.plan.part(x + dx, z + dz) != Part::None {
                        cells.push(if face < 2 { (x, z) } else { (z, x) });
                    }
                }
            }
            cells.sort_unstable();
            let mut runs: Vec<Vec<(i32, i32)>> = vec![];
            for (u, v) in cells {
                match runs.iter_mut().find(|r| r.last().is_some_and(|l| l.0 == u - 1 && (l.1 - v).abs() <= 1)) {
                    Some(r) => r.push((u, v)),
                    None => runs.push(vec![(u, v)]),
                }
            }
            out.extend(runs.into_iter().filter(|r| r.len() >= 8).map(|run| Front { face, run }));
        }
        out.sort_by_key(|f| std::cmp::Reverse(f.run.len()));
        out
    }

    /// Прямоугольник целиком в квартале и ничем не занят.
    pub(crate) fn vacant(&self, id: u16, r: Rect) -> bool {
        r.x0 > 0 && r.z0 > 0 && r.x1 < NX && r.z1 < NZ && [(r.x0, r.z0), (r.x1, r.z1), (r.x0, r.z1), (r.x1, r.z0)].iter().all(|&(x, z)| self.plan.zone(x, z) == id)
            && (r.z0..=r.z1).all(|z| (r.x0..=r.x1).all(|x| self.plan.zone(x, z) == id && !self.busy[at(x, z)] && self.w.get([x, G + 1, z]) == B::Air))
    }
    /// Участок с проходом по бокам: у длинных зданий вход и в торце.
    fn wide(r: Rect, face: u8, by: i32) -> Rect {
        if face < 2 { Rect::new(r.x0 - by, r.z0, r.x1 + by, r.z1) } else { Rect::new(r.x0, r.z0 - by, r.x1, r.z1 + by) }
    }
    /// Занимает участок и полосы перед фасадом и за домом.
    pub(crate) fn take(&mut self, r: Rect, face: u8, front: i32, back: i32) {
        let (a, b) = if face.is_multiple_of(2) { (front, back) } else { (back, front) };
        let r = if face < 2 { Rect::new(r.x0, r.z0 - a, r.x1, r.z1 + b) } else { Rect::new(r.x0 - a, r.z0, r.x1 + b, r.z1) };
        for z in r.z0.max(0)..=r.z1.min(NZ - 1) {
            for x in r.x0.max(0)..=r.x1.min(NX - 1) {
                self.busy[at(x, z)] = true;
            }
        }
    }

    /// Ставит дома вдоль всех улиц квартала. size решает размер по оставшейся длине, make строит и возвращает разрыв до следующего.
    fn along(&mut self, b: &Block, slack: i32, back: i32, mut size: impl FnMut(&mut Rng, i32) -> Option<Size>, mut make: impl FnMut(&mut City, Rect, u8) -> i32) {
        for f in self.fronts(b) {
            let mut i = self.r.range(0, 3) as usize;
            while let Some(s) = size(&mut self.r, f.run.len() as i32 - i as i32) {
                let lot = s.deep.iter().filter_map(|&d| f.lot(i, s.w, d, s.back, slack)).find(|r| self.vacant(b.id, *r)).filter(|r| f.yard(i, s.w, *r).iter().all(|&(x, z)| !self.busy[at(x, z)]));
                let Some(lot) = lot else {
                    i += 1;
                    continue;
                };
                for (x, z) in f.yard(i, s.w, lot) {
                    self.busy[at(x, z)] = true;
                }
                self.take(lot, f.face, 0, back);
                i += (s.w + make(self, lot, f.face)) as usize;
            }
        }
    }

    /// Дома в глубине квартала, где вокруг остаётся двор шириной не меньше ring.
    fn within(&mut self, b: &Block, ring: i32, faces: [u8; 2], size: impl Fn(&mut Rng) -> (i32, i32), mut make: impl FnMut(&mut City, Rect, u8)) {
        for face in faces {
            for z in (b.r.z0..=b.r.z1).step_by(2) {
                let mut x = b.r.x0;
                while x <= b.r.x1 {
                    x += 2;
                    let y = Rect::new(x, z, x + 2 * ring + 7, z + 2 * ring + 7);
                    if self.plan.zone(x, z) != b.id || !self.vacant(b.id, y) {
                        continue;
                    }
                    let (w, d) = size(&mut self.r);
                    let (w, d) = if face < 2 { (w, d) } else { (d, w) };
                    let lot = Rect::new(x + ring, z + ring, x + ring + w - 1, z + ring + d - 1);
                    if self.vacant(b.id, Rect::new(lot.x0 - ring, lot.z0 - ring, lot.x1 + ring, lot.z1 + ring)) {
                        let far = ring - 3;
                        self.take(Rect::new(lot.x0 - far, lot.z0 - far, lot.x1 + far, lot.z1 + far), face, 0, 0);
                        make(self, lot, face);
                    }
                }
            }
        }
    }

    /// Улица, на которую смотрит дом.
    fn street(&self, r: Rect, face: u8) -> String {
        let (x, z) = [((r.x0 + r.x1) / 2, r.z0 - 1), ((r.x0 + r.x1) / 2, r.z1 + 1), (r.x0 - 1, (r.z0 + r.z1) / 2), (r.x1 + 1, (r.z0 + r.z1) / 2)][face as usize];
        self.plan.nearest(x, z).map_or("Садовая".into(), |i| self.plan.roads[i].name.clone())
    }
    pub(crate) fn sign(&mut self, r: Rect, face: u8, kind: Kind, floors: i32, what: &str) {
        let street = self.street(r, face);
        self.name(r, kind, floors, what, &street);
    }

    /// Крыло во двор: с ним дом становится буквой Г. Строится, если за домом пусто.
    fn wing(&mut self, b: &Block, r: Rect, face: u8, floors: i32, look: &Look, what: &str) {
        let p = Pen::new(r, face);
        let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
        let (deep, len) = (self.r.range(13, 17).min(w), self.r.range(18, 27));
        let first = self.r.chance(0.5);
        for low in [first, !first] {
            let u = if low { 0 } else { w - deep };
            let lot = p.rect((u, d), (u + deep - 1, d + len - 1));
            // Полосу сразу за домом занял он сам, дальше должно быть свободно и от чужих подходов.
            let far = p.rect(((u - 2).max(0), d + 4), (u + deep + 1, d + len + 2));
            let own = |c: &City| (lot.z0..=lot.z1).all(|z| (lot.x0..=lot.x1).all(|x| c.plan.zone(x, z) == b.id && (1..floors * FLOOR + 4).all(|h| c.w.get([x, G + h, z]) == B::Air) && c.w.get([x, G, z]) != B::Air));
            if !self.vacant(b.id, far) || !own(self) {
                continue;
            }
            // Окна, которые упёрлись бы в стену крыла, закладывают.
            for a in u..u + deep {
                for y in G + 1..G + 1 + floors * FLOOR {
                    if self.look(p, a, y, d - 1) == B::Glass {
                        self.put(p, a, y, d - 1, look.wall);
                    }
                }
            }
            // Фасад крыла смотрит в середину двора.
            let ((x0, z0), (x1, z1)) = (p.at(0, 0), p.at(if low { 1 } else { -1 }, 0));
            let front = match (x1 - x0, z1 - z0) {
                (0, -1) => 0,
                (0, _) => 1,
                (-1, _) => 2,
                _ => 3,
            };
            self.take(lot, front, 3, 1);
            self.section(lot, front, floors, look, Build::default());
            self.sign(lot, front, Kind::Flat, floors, what);
            return;
        }
    }

    /// Дом вокруг двора-колодца, если квартал его вместит.
    fn well_house(&mut self, b: &Block, era: Era, floors: (i32, i32)) {
        let (w, d) = (self.r.range(29, 35), self.r.range(27, 33));
        let Some((lot, face)) = self.best(b, w, d, 1, 10).or_else(|| self.best(b, 27, 27, 1, 18)) else { return };
        let (f, look) = (self.r.range(floors.0, floors.1), Look { top: Top::Flat, ..Look::of(&mut self.r, era, self.rich) });
        self.atrium(lot, face, f, &look, true);
        self.sign(lot, face, Kind::Flat, f, "дом-колодец");
    }

    /// Таунхаусы вплотную друг к другу вдоль всех улиц квартала: высота и цвет у каждого свои.
    fn rows(&mut self, b: &Block) {
        let size = |r: &mut Rng, left: i32| (left >= 11).then(|| Size { w: r.range(11, 15).min(left), deep: vec![r.range(12, 15), 11], back: r.range(1, 4) });
        self.along(b, 8, 3, size, |c, r, face| {
            let look = Look::of(&mut c.r, Era::Manor, c.rich);
            let look = Look { top: c.r.pick(&[Top::Gable, Top::Gable, Top::Mansard]), oriel: c.r.chance(0.35), ..look };
            let f = c.r.range(2, 4);
            c.townhouse(r, face, f, &look);
            c.sign(r, face, Kind::Village, f, "таунхаус");
            if c.r.chance(0.12) { 4 } else { 0 }
        });
    }

    fn center(&mut self, b: &Block) {
        // В богатом квартале двор вымощен, в бедном за фасадами голая земля.
        match self.rich {
            2 => self.ground_cover(b, B::Paver, 99),
            _ => self.ground_cover(b, B::Walk, 5),
        }
        if self.rich == 0 {
            self.trample(b.r, Some(b.id), 0.5);
        }
        if b.area > 1300 && self.r.chance(0.85) {
            self.well_house(b, Era::Rent, (4, 8));
        }
        self.odd_tower(b, 0.3);
        // Сталинский квартал строили целиком, доходные дома — каждый по-своему.
        let whole = self.r.chance(0.35).then(|| (Look::of(&mut self.r, Era::Stalin, self.rich), self.r.range(5, 8)));
        let size = |r: &mut Rng, left: i32| {
            if left < 17 {
                return None;
            }
            let mut w = r.range(21, 32).min(left);
            if left - w < 17 {
                w = left.min(34);
            }
            Some(Size { w, deep: vec![r.range(14, 18), 14, 12], back: 0 })
        };
        self.along(b, 13, 2, size, |c, r, face| {
            let far = (r.x0 - c.core.0).abs().max((r.z0 - c.core.1).abs()) / 2;
            let (f, look) = if c.r.chance(0.14) {
                (c.r.range(10, 14), Look::of(&mut c.r, Era::Tower, c.rich))
            } else if let Some((look, f)) = whole {
                (f, look)
            } else {
                (c.r.range(3, (10 - far / 25).max(5)), Look::of(&mut c.r, Era::Rent, c.rich))
            };
            c.section(r, face, f, &look, Build { shops: true, lone: false, yard: 0 });
            c.sign(r, face, Kind::Flat, f, "дом");
            if f < 9 && c.r.chance(0.3) {
                c.wing(b, r, face, f, &look, "дом");
            }
            // Между домами иногда проход во двор.
            if c.r.chance(0.45) { 4 } else { 0 }
        });
        self.within(b, 3, [0, 2], |r| (r.range(18, 25), r.range(13, 17)), |c, r, face| {
            let (f, look) = (c.r.range(3, 7), Look::of(&mut c.r, Era::Rent, c.rich));
            c.section(r, face, f, &look, Build { shops: false, lone: true, yard: 2 });
            c.sign(r, face, Kind::Flat, f, "флигель");
        });
        self.junk(b, 6);
    }

    /// Старый город: невысокие дома впритык, двор засыпан щебнем.
    fn old(&mut self, b: &Block, rows: bool) {
        self.ground_cover(b, if self.rich == 2 { B::Paver } else { B::Gravel }, if self.rich == 0 { 4 } else { 99 });
        if self.rich == 0 {
            self.trample(b.r, Some(b.id), 0.75);
        }
        // Таунхаусы строят там, где есть кому платить.
        if self.r.chance([0.04, 0.16, 0.2][self.rich.min(2) as usize]) || rows {
            self.rows(b);
            return self.junk(b, 5);
        }
        if b.area > 1500 && self.r.chance(0.45) {
            self.well_house(b, Era::Old, (3, 6));
        }
        let barracks = self.r.chance([0.55, 0.2, 0.0][self.rich.min(2) as usize]);
        let house = |c: &mut City, r: Rect, face: u8, lone: bool| {
            let wood = c.r.chance(if barracks { 0.8 } else { [0.25, 0.1, 0.0][c.rich.min(2) as usize] });
            let (f, look) = if wood { (c.r.range(2, 4), Look::of(&mut c.r, Era::Barrack, c.rich)) } else { (c.r.range(2, 6), Look::of(&mut c.r, Era::Old, c.rich)) };
            c.section(r, face, f, &look, Build { shops: f > 2 && !wood, lone, yard: 0 });
            c.sign(r, face, Kind::Flat, f, if wood { "барак" } else { "старый дом" });
            if !lone && f > 2 && c.r.chance(0.2) {
                c.wing(b, r, face, f, &look, "старый дом");
            }
        };
        let size = |r: &mut Rng, left: i32| {
            (left >= 16).then(|| {
                let w = r.range(18, 28).min(left);
                Size { w: if left - w < 16 { left.min(32) } else { w }, deep: vec![r.range(13, 17), 13, 11], back: 0 }
            })
        };
        self.along(b, 12, 2, size, |c, r, face| {
            house(c, r, face, false);
            if c.r.chance(0.5) { 4 } else { 0 }
        });
        self.within(b, 3, [0, 2], |r| (r.range(18, 24), r.range(12, 16)), |c, r, face| house(c, r, face, true));
        self.junk(b, 5);
    }

    fn panel(&mut self, b: &Block) {
        let estate = self.r.pick(match self.rich {
            0 => &[Estate::Low, Estate::Low, Estate::Long, Estate::Mixed][..],
            2 => &[Estate::Towers, Estate::Club, Estate::Mixed, Estate::Club],
            _ => &[Estate::Low, Estate::Long, Estate::Towers, Estate::Mixed],
        });
        match self.rich {
            0 => self.trample(b.r, Some(b.id), 0.42),
            2 => self.ground_cover(b, B::Paver, 2),
            _ => {}
        }
        // Дом вокруг закрытого двора.
        if estate == Estate::Club && b.area > 1800 && self.r.chance(0.6) {
            self.well_house(b, Era::Tower, (5, 9));
        }
        // Дом-муравейник — в части больших кварталов.
        if b.area > 2000 && estate != Estate::Club && self.r.chance(if estate == Estate::Low { 0.15 } else { [0.35, 0.25, 0.1][self.rich.min(2) as usize] }) {
            let (w, d) = if estate == Estate::Low { dorm_size() } else { (self.r.range(34, 47), 15) };
            if let Some((lot, face)) = self.best(b, w, d, 2, 9).or_else(|| self.best(b, dorm_size().0, dorm_size().1, 2, 12)) {
                let (f, era) = if estate == Estate::Low { (self.r.range(4, 6), Era::Khrush) } else { (self.r.range(6, 10), Era::Panel) };
                let look = Look::of(&mut self.r, era, self.rich);
                if self.r.chance(0.5) {
                    self.gallery(lot, face, f, &look);
                    self.sign(lot, face, Kind::Flat, f, "галерейный дом");
                } else {
                    if f < 6 {
                        self.dorm(Pen::new(lot, face), f, Look { balcony: Balcony::None, oriel: false, top: Top::Flat, ..look });
                    } else {
                        self.corridor(lot, face, f, &look);
                    }
                    self.sign(lot, face, Kind::Flat, f, if f < 6 { "общежитие" } else { "дом-муравейник" });
                }
            }
        }
        let tower = |c: &mut City, r: Rect, face: u8| {
            let (f, look) = (c.r.range(9, 14), Look::of(&mut c.r, Era::Tower, c.rich));
            let shops = c.r.chance(0.3);
            c.section(r, face, f, &look, Build { shops, lone: true, yard: 2 });
            c.sign(r, face, Kind::Flat, f, "башня");
        };
        let star = |c: &mut City, r: Rect, face: u8| {
            let (f, look) = (c.r.range(8, 15), Look::of(&mut c.r, Era::Tower, c.rich));
            let tee = c.r.chance(0.4);
            c.cross(r, face, f, &look, tee);
            c.sign(r, face, Kind::Flat, f, if tee { "трёхлучевая башня" } else { "крестовая башня" });
        };
        if matches!(estate, Estate::Towers | Estate::Mixed) {
            for _ in 0..self.r.range(1, 3) {
                let (w, d) = (self.r.range(26, 32), self.r.range(26, 32));
                if let Some((lot, face)) = self.best(b, w, d, 3, 12) {
                    star(self, lot, face);
                }
            }
        }
        self.odd_tower(b, if estate == Estate::Towers { 0.9 } else { 0.4 });
        if estate == Estate::Towers {
            let size = |r: &mut Rng, left: i32| (left >= 22).then(|| Size { w: r.range(25, 32).min(left), deep: vec![r.range(17, 22), 15], back: 3 });
            self.along(b, 10, 4, size, |c, r, face| {
                tower(c, r, face);
                c.r.range(10, 18)
            });
        } else {
            // Вдоль улицы дом собирается из подъездов: на косой улице каждый следующий сдвинут уступом.
            let home = std::cell::RefCell::new(Slab::new(&mut self.r, estate, self.rich));
            let size = |_: &mut Rng, left: i32| {
                let h = home.borrow();
                (left >= 17).then(|| Size { w: if left < h.w + 17 { left.min(34) } else { h.w }, deep: vec![h.d, 14, 12], back: 1 + h.comb * (h.n % 2) })
            };
            self.along(b, 12, 3, size, |c, r, face| {
                c.stair(r, face, &mut home.borrow_mut(), estate);
                if c.r.chance(0.2) {
                    let (f, look) = (home.borrow().floors, home.borrow().look);
                    c.wing(b, r, face, f, &look, Slab::what(estate, f));
                }
                if home.borrow().left > 0 {
                    return 0;
                }
                let next = Slab::new(&mut c.r, estate, c.rich);
                *home.borrow_mut() = next;
                c.r.range(6, 13)
            });
        }
        // В глубине квартала отдельные дома: ленты в один-два подъезда или башни.
        let dots = estate == Estate::Towers || self.r.chance(0.35);
        self.within(b, 4, [0, 2], |r| if dots { (r.range(24, 30), r.range(16, 21)) } else { (r.range(1, 3) * 26, r.range(14, 17)) }, |c, r, face| {
            if dots {
                return tower(c, r, face);
            }
            let mut home = Slab::new(&mut c.r, estate, c.rich);
            let p = Pen::new(r, face);
            let (w, d) = if face < 2 { (r.w(), r.d()) } else { (r.d(), r.w()) };
            for i in 0..w / 26 {
                c.stair(p.rect((i * 26, 0), (i * 26 + 25, d - 1)), face, &mut home, estate);
            }
        });
        self.junk(b, 8);
    }

    /// Подъезд панельного дома. Если он вровень с прошлым, их подвалы соединены.
    fn stair(&mut self, r: Rect, face: u8, home: &mut Slab, estate: Estate) {
        let shops = self.r.chance(0.12);
        self.section(r, face, home.floors, &home.look, Build { shops, lone: false, yard: 1 });
        self.sign(r, face, Kind::Flat, home.floors, Slab::what(estate, home.floors));
        home.floors = (home.floors + home.rise).clamp(5.min(home.floors), 14);
        home.n += 1;
        if let Some(q) = home.last {
            let (a, b) = if q.x0 < r.x0 || q.z0 < r.z0 { (q, r) } else { (r, q) };
            let (x, z) = (a.x1 + 1 == b.x0 && a.z0 == b.z0, a.z1 + 1 == b.z0 && a.x0 == b.x0);
            // Сквозь обе стены там, где с двух сторон можно встать в полный рост: не в кладовой и не под лестницей.
            let cell = |along: i32, v: i32, y: i32| match face {
                0 => [along, y, r.z0 + v],
                1 => [along, y, r.z1 - v],
                2 => [r.x0 + v, y, along],
                _ => [r.x1 - v, y, along],
            };
            let ends = if face < 2 { (a.x1, b.x0) } else { (a.z1, b.z0) };
            let depth = if face < 2 { a.d().min(b.d()) } else { a.w().min(b.w()) };
            let free = |c: &City, v: i32| [ends.0 - 1, ends.0 - 2, ends.1 + 1, ends.1 + 2].iter().all(|&k| (G - 3..G).all(|y| c.w.get(cell(k, v, y)) == B::Air));
            if (if face < 2 { x } else { z })
                && let Some(v) = (4..depth - 1).find(|&v| free(self, v)) {
                    for k in [ends.0, ends.1] {
                        (G - 3..G - 1).for_each(|y| self.w.set(cell(k, v, y), B::Air));
                    }
                }
        }
        home.last = Some(r);
        home.left -= 1;
    }

    fn village(&mut self, b: &Block, rows: bool) {
        if self.r.chance([0.04, 0.14, 0.14][self.rich.min(2) as usize]) || rows {
            return self.rows(b);
        }
        if self.rich == 0 {
            self.trample(b.r, Some(b.id), 0.3);
        }
        // Чем богаче квартал, тем шире и глубже участки.
        let (lo, hi, deep) = [(19, 24, (20, 25)), (21, 27, (22, 29)), (25, 32, (28, 36))][self.rich.min(2) as usize];
        let size = |r: &mut Rng, left: i32| {
            (left >= 18).then(|| {
                let w = r.range(lo, hi).min(left);
                Size { w: if left - w < 18 { left.min(hi + 2) } else { w }, deep: vec![r.range(deep.0, deep.1), 24.min(deep.0), 20, 18], back: 0 }
            })
        };
        // Широкий участок у косой улицы терпит больший уступ.
        let slack = if self.rich == 2 { 11 } else { 7 };
        self.along(b, slack, 0, size, |c, r, face| {
            let street = c.street(r, face);
            c.homestead(r, face, &street);
            0
        });
    }

    fn industry(&mut self, b: &Block) {
        self.ground_cover(b, B::Gravel, 3);
        let had = self.places.len();
        let shop = |c: &mut City, r: Rect, face: u8| {
            if c.r.chance(0.6) {
                let wall = c.r.pick(&[B::Metal, B::Brick, B::Concrete]);
                c.warehouse(r, face, wall);
                c.sign(r, face, Kind::Factory, 1, "склад");
            } else {
                // Ряд контейнеров.
                let p = Pen::new(r, face);
                let w = if face < 2 { r.w() } else { r.d() };
                for i in 0..w / 5 {
                    let side = (face & 2) | (c.r.0 as u8 % 2);
                    c.shed(p.rect((i * 5, 2), (i * 5 + 3, 9)), side, B::Metal, Kind::Factory);
                }
            }
        };
        self.along(b, 9, 4, |r, left| (left >= 17).then(|| Size { w: r.range(17, 29).min(left), deep: vec![15], back: 1 }), |c, r, face| {
            shop(c, r, face);
            4
        });
        self.within(b, 4, [0, 2], |r| (r.range(17, 29), 15), shop);
        for i in had..self.places.len() {
            self.wall_up(self.places[i].r);
        }
        self.junk(b, 14);
    }

    /// Соседний склад встал вплотную к двери: проём закладывают той же стеной.
    fn wall_up(&mut self, r: Rect) {
        let y = G + 1;
        for x in r.x0..=r.x1 {
            for (z, out) in [(r.z0, -1), (r.z1, 1)] {
                self.wall_up_at([x, y, z], [x, y, z + out], [x - 1, y, z]);
            }
        }
        for z in r.z0..=r.z1 {
            for (x, out) in [(r.x0, -1), (r.x1, 1)] {
                self.wall_up_at([x, y, z], [x + out, y, z], [x, y, z - 1]);
            }
        }
    }
    fn wall_up_at(&mut self, door: Cell, out: Cell, wall: Cell) {
        if self.w.get(door).door() && !self.w.get(out).pass() {
            (0..2).for_each(|h| self.w.put(door[0], door[1] + h, door[2], self.w.get([wall[0], wall[1] + h, wall[2]])));
        }
    }

    /// Лучшее место у улицы под здание w на d: где фасад ближе всего к красной линии. Место сразу занимается.
    pub(crate) fn best(&mut self, b: &Block, w: i32, d: i32, back: i32, slack: i32) -> Option<(Rect, u8)> {
        let mut can: Option<(i32, usize, usize, Rect)> = None;
        let fronts = self.fronts(b);
        for (k, f) in fronts.iter().enumerate() {
            for i in (0..f.run.len()).step_by(2) {
                let Some(lot) = f.lot(i, w, d, back, slack) else { continue };
                // Уклон линии и насколько здание сдвинуто от середины стороны.
                let cost = f.yard(i, w, lot).len() as i32 * 2 + (i as i32 * 2 + w - f.run.len() as i32).abs();
                if can.is_none_or(|c| cost < c.0) && self.vacant(b.id, Self::wide(lot, f.face, 2)) && f.yard(i, w, lot).iter().all(|&(x, z)| !self.busy[at(x, z)]) {
                    can = Some((cost, k, i, lot));
                }
            }
        }
        let (_, k, i, lot) = can?;
        for (x, z) in fronts[k].yard(i, w, lot) {
            self.busy[at(x, z)] = true;
        }
        self.take(Self::wide(lot, fronts[k].face, 2), fronts[k].face, 0, 4);
        Some((lot, fronts[k].face))
    }

    /// Важные здания: сколько их, какие и в каком районе, решает сид. Не больше одного на квартал.
    fn specials(&mut self, blocks: &[Block]) -> Vec<bool> {
        use District::*;
        let mut used: Vec<bool> = vec![false; blocks.len()];
        // Первым идёт главное здание своего рода, оно есть в каждом городе; крупные раньше мелких, иначе им не хватит места.
        let list: [(Kind, i32, i32, &[District]); 6] = [
            (Kind::Hospital, 1, 3, &[Center, Panel, Old]),
            (Kind::School, 3, 6, &[Panel, Panel, Village, Old, Center]),
            (Kind::Market, 3, 6, &[Panel, Panel, Center, Old, Village]),
            (Kind::Police, 1, 4, &[Center, Old, Panel, Village]),
            (Kind::Gas, 2, 5, &[Industry, Village, Village, Panel]),
            (Kind::Garage, 3, 8, &[Industry, Panel, Village]),
        ];
        for (k, lo, hi, homes) in list {
            for n in 0..self.r.range(lo, hi + 1) {
                let site = Site::new(&mut self.r, k, n == 0);
                let want = self.r.pick(homes);
                // Сначала свой район, потом любой, кроме парка.
                'find: for own in [true, false] {
                    let mut can: Vec<usize> = (0..blocks.len()).filter(|&i| !used[i] && blocks[i].area > 900 && self.blocks[i].1 != Park && (self.blocks[i].1 == want) == own).collect();
                    while !can.is_empty() {
                        let i = self.r.range(0, can.len() as i32) as usize;
                        let i = can.swap_remove(i);
                        if self.special(&blocks[i], &site) {
                            used[i] = true;
                            break 'find;
                        }
                    }
                }
            }
        }
        used
    }

    /// Места, по которым узнают район. В одном квартале не больше одного, как и важных зданий.
    fn sights(&mut self, blocks: &[Block], used: &mut [bool]) {
        use District::*;
        // Большим места нужно больше, поэтому они первыми.
        let list: [(Sight, i32, i32, &[District]); 17] = [
            (Sight::Stadium, 1, 1, &[Panel, Panel, Village]),
            (Sight::Theatre, 1, 1, &[Center, Old]),
            (Sight::Fair, 1, 1, &[Panel, Old, Village]),
            (Sight::BusStation, 1, 1, &[Panel, Industry, Old]),
            (Sight::Parking, 1, 3, &[Panel, Center]),
            (Sight::Pool, 1, 1, &[Panel, Old]),
            (Sight::Hotel, 1, 2, &[Center, Panel, Old]),
            (Sight::Library, 1, 1, &[Old, Center, Panel]),
            (Sight::Church, 1, 3, &[Old, Village, Center]),
            (Sight::Cinema, 1, 2, &[Center, Panel]),
            (Sight::Site, 1, 4, &[Panel, Panel, Center]),
            (Sight::Bazaar, 1, 2, &[Old, Panel, Village]),
            (Sight::Graves, 1, 2, &[Village]),
            (Sight::Boiler, 1, 3, &[Industry, Panel, Old]),
            (Sight::WaterTower, 1, 3, &[Village, Industry]),
            (Sight::FireHouse, 1, 2, &[Old, Panel, Industry]),
            (Sight::TvTower, 1, 1, &[Panel, Village, Industry]),
        ];
        for (s, lo, hi, homes) in list {
            for _ in 0..self.r.range(lo, hi + 1) {
                let want = self.r.pick(homes);
                let (w, d) = s.size(&mut self.r);
                // Сначала в свой район, потом в похожие, потом куда влезет.
                let mut can: Vec<(u8, u64, usize)> = (0..blocks.len()).filter(|&i| !used[i] && blocks[i].area > 900 && self.blocks[i].1 != Park).map(|i| (if self.blocks[i].1 == want { 0 } else if homes.contains(&self.blocks[i].1) { 1 } else { 2 }, self.r.next(), i)).collect();
                can.sort();
                for (_, _, i) in can {
                    if let Some((lot, face)) = self.best(&blocks[i], w, d, 1, 12) {
                        self.sight(s, lot, face);
                        used[i] = true;
                        break;
                    }
                }
            }
        }
    }

    /// Ставит особое здание в квартал. false, если не влезло.
    fn special(&mut self, b: &Block, site: &Site) -> bool {
        let &Site { kind: k, w, d, floors: f, wall, what, plan } = site;
        let Some((lot, face)) = self.best(b, w, d, 1, 10) else { return false };
        let p = Pen::new(lot, face);
        match k {
            Kind::Gas => {
                // Асфальт от дороги до магазина, перед ним колонки под навесом.
                for x in lot.x0 - 9..=lot.x1 + 9 {
                    for z in lot.z0 - 9..=lot.z1 + 9 {
                        if self.plan.zone(x, z) == b.id && self.w.get([x, G + 1, z]) == B::Air {
                            self.w.put(x, G, z, B::Asphalt);
                        }
                    }
                }
                let shop = p.rect((1, 13), (12, 20));
                let look = Look { wall, base: wall, trim: self.r.pick(&[B::StuccoR, B::StuccoB, B::BrickW]), ..Look::new(&mut self.r, Era::Tower) };
                self.shop(Pen::new(shop, face), Shop::Pump, look);
                for (u, v) in [(1, 1), (12, 1), (1, 7), (12, 7)] {
                    for y in 1..5 {
                        self.put(p, u, G + y, v, B::Metal);
                    }
                }
                for u in 0..=13 {
                    for v in 0..=8 {
                        self.put(p, u, G + 5, v, B::RoofR);
                    }
                }
                for u in [4, 9] {
                    self.loot(p, u, G + 1, 4, B::Locker, k);
                    self.put(p, u, G + 2, 4, B::RoofR);
                }
                self.sign(shop, face, k, 1, what);
                return true;
            }
            Kind::Garage => {
                // Два ряда боксов воротами друг к другу.
                for (v, side) in [(0, face ^ 1), (15, face)] {
                    for i in 0..w / 6 {
                        self.shed(p.rect((i * 6, v), (i * 6 + 5, v + 7)), side, wall, Kind::Garage);
                    }
                }
            }
            _ => {
                let era = self.r.pick(&[Era::Stalin, Era::Khrush, Era::Tower]);
                let look = Look { wall, base: wall, balcony: Balcony::None, ..Look::new(&mut self.r, era) };
                let q = if self.r.chance(0.5) { p.mirror(w) } else { p };
                match (plan, what) {
                    (Some(Sort::Learn(l)), _) => _ = self.learn(q, l, look),
                    (Some(Sort::Shop(s)), _) => _ = self.shop(q, s, look),
                    (_, "больница") => _ = self.hospital(q, look),
                    (_, "поликлиника") => _ = self.polyclinic(q, look),
                    (_, "полиция") => _ = self.station_house(q, look),
                    _ => _ = self.outpost(q, look),
                }
            }
        }
        self.sign(lot, face, k, f, what);
        true
    }

    /// Памятник посреди площади и ратуша фасадом на неё.
    fn plaza(&mut self) {
        let (cx, cz) = self.core;
        self.stele(cx, cz, 15);
        for k in 0..8 {
            let (s, c) = math::sin_cos((k as f32 + 0.5) * std::f32::consts::FRAC_PI_4);
            let (x, z) = (cx + (c * 17.0) as i32, cz + (s * 17.0) as i32);
            if self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) {
                self.tree(x, z);
            }
        }
        // Ратуша — ближайшее к площади место, куда она влезает между лучами; клин перед ней мостится.
        let w = 22;
        let mut can: Option<(i32, u8, Rect)> = None;
        for face in 0..4u8 {
            for near in 30..80 {
                for u in -near..=near {
                    let k = if face.is_multiple_of(2) { near } else { -near - 13 };
                    let lot = if face < 2 { Rect::new(cx + u - w / 2, cz + k, cx + u - w / 2 + w - 1, cz + k + 13) } else { Rect::new(cx + k, cz + u - w / 2, cx + k + 13, cz + u - w / 2 + w - 1) };
                    let cost = near * near + u * u;
                    let id = self.plan.zone(lot.x0, lot.z0);
                    if id != NOWHERE && can.is_none_or(|c| cost < c.0) && self.vacant(id, Self::wide(lot, face, 2)) {
                        can = Some((cost, face, lot));
                    }
                }
            }
        }
        if let Some((_, face, hall)) = can {
            let id = self.plan.zone(hall.x0, hall.z0);
            for z in cz - 80..=cz + 80 {
                for x in cx - 80..=cx + 80 {
                    let ahead = [z < hall.z0, z > hall.z1, x < hall.x0, x > hall.x1][face as usize];
                    if ahead && self.plan.zone(x, z) == id {
                        self.busy[at(x, z)] = true;
                        self.w.put(x, G, z, B::Paver);
                    }
                }
            }
            self.take(Self::wide(hall, face, 2), face, 0, 4);
            let look = Look { wall: B::BrickY, base: B::Concrete, trim: B::BrickW, panes: Panes::Pair, skin: Skin::Corners, top: Top::Flat, tiles: B::RoofR, balcony: Balcony::None, back: false, oriel: false, soft: false };
            let q = if self.r.chance(0.5) { Pen::new(hall, face).mirror(w) } else { Pen::new(hall, face) };
            self.town_hall(q, look);
            self.name(hall, Kind::School, 4, "ратуша", "Соборная площадь");
            let p = Pen::new(hall, face);
            for y in 0..14 {
                let k: i32 = if y < 10 { 2 } else { (12 - y).max(0) };
                for u in -k..=k {
                    for v in -k..=k {
                        let edge = u.abs() == k || v.abs() == k;
                        self.put(p, w / 2 + u, G + 18 + y, 6 + v, if y >= 10 { B::RoofR } else if edge && y == 7 && (u == 0 || v == 0) { B::Glass } else if edge { B::BrickY } else { B::Air });
                    }
                }
            }
        }
    }

    // ---------- Дворы и улицы ----------

    /// Меняет траву квартала на покрытие не дальше deep от улицы.
    fn ground_cover(&mut self, b: &Block, with: B, deep: i32) {
        for z in b.r.z0..=b.r.z1 {
            for x in b.r.x0..=b.r.x1 {
                let near = |c: &City| deep > 40 || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, d)| (1..=deep).any(|k| c.plan.part(x + a * k, z + d * k) != Part::None));
                if self.plan.zone(x, z) == b.id && self.w.get([x, G, z]) == B::Grass && !self.wet(x, z, 4) && near(self) {
                    self.w.put(x, G, z, with);
                }
            }
        }
    }

    /// trees — сколько деревьев просит парк на тысячу клеток.
    fn green(&mut self, b: &Block, d: District, trees: i32) {
        let r = b.r;
        // Деревьев на тысячу клеток квартала.
        let n = match d {
            _ if b.area < 420 => 24,
            District::Park => trees,
            District::Village | District::Hamlet => 8,
            District::Panel => 16,
            District::Center | District::Old => 5,
            District::Industry => 2,
        };
        // В бедном квартале деревья вырубили на дрова, в богатом сажали.
        let n = if d == District::Park { n } else { n * [2, 3, 4][self.rich.min(2) as usize] / 3 };
        for _ in 0..n * b.area / 1000 * r.w() * r.d() / b.area.max(1) {
            let (x, z) = (self.r.range(r.x0 + 1, r.x1), self.r.range(r.z0 + 1, r.z1));
            if self.plan.zone(x, z) != b.id || self.roofed(x, z) || self.w.get([x, G, z]) != B::Grass || !self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) || (1..9).any(|y| self.w.get([x, G + y, z]) != B::Air) {
                continue;
            }
            if !self.by_door(x, G + 1, z, 2) {
                self.tree(x, z);
            }
        }
    }

    /// Деревья на разделительной полосе, набережных и пешеходной улице.
    fn avenues(&mut self) {
        let mut spots = vec![];
        for road in &self.plan.roads {
            let out = match road.way {
                Way::Avenue => 0.0,
                Way::Bank => 6.6,
                Way::Foot => 2.6,
                _ => continue,
            };
            for (k, p) in road.line.windows(2).enumerate().filter(|(k, _)| k % 7 == 3) {
                let (d, sign) = ([p[1][0] - p[0][0], p[1][1] - p[0][1]], if k % 2 == 0 { 1.0 } else { -1.0 });
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.01);
                spots.push(((p[0][0] - d[1] / l * out * sign) as i32, (p[0][1] + d[0] / l * out * sign) as i32));
            }
        }
        for (x, z) in spots {
            let clear = (-1..=1).all(|a| (-1..=1).all(|c| self.w.get([x + a, G + 1, z + c]) == B::Air));
            if clear && !self.wet(x, z, 3) && matches!(self.w.get([x, G, z]), B::Grass | B::Walk | B::Paver) && (1..8).all(|y| self.w.get([x, G + y, z]) == B::Air) && self.r.chance(0.8) {
                self.w.put(x, G, z, B::Grass);
                self.tree(x, z);
            }
        }
    }

    /// Ящики во дворах, до которых можно дойти с улицы.
    fn junk(&mut self, b: &Block, n: i32) {
        let r = b.r;
        let slot = |x: i32, z: i32| ((z - r.z0) * r.w() + x - r.x0) as usize;
        let mut open = vec![false; (r.w() * r.d()) as usize];
        let mut q: Vec<(i32, i32)> = vec![];
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for z in r.z0..=r.z1 {
            for x in r.x0..=r.x1 {
                if self.plan.zone(x, z) == b.id && self.w.stand([x, G + 1, z]) && sides.iter().any(|(a, c)| self.plan.part(x + a, z + c) != Part::None) {
                    open[slot(x, z)] = true;
                    q.push((x, z));
                }
            }
        }
        while let Some((x, z)) = q.pop() {
            for (a, c) in sides {
                let (x, z) = (x + a, z + c);
                if self.plan.zone(x, z) == b.id && r.has(x, z) && !open[slot(x, z)] && self.w.stand([x, G + 1, z]) {
                    open[slot(x, z)] = true;
                    q.push((x, z));
                }
            }
        }
        for _ in 0..n * 2 {
            let (x, z) = (self.r.range(r.x0, r.x1), self.r.range(r.z0, r.z1));
            if open[slot(x, z)] && self.free(Rect::new(x - 1, z - 1, x + 1, z + 1)) && !self.by_door(x, G + 1, z, 2) {
                self.w.put(x, G + 1, z, B::Crate);
                self.boxes.push(([x, G + 1, z], Kind::Yard, self.theme));
            }
        }
    }

    /// Брошенные машины у обочин.
    fn cars(&mut self) {
        let mut spots = vec![];
        for road in &self.plan.roads {
            let out = match road.way {
                Way::Avenue => 5.0,
                Way::Street => 2.4,
                Way::Bank => 1.8,
                Way::Lane => 0.8,
                Way::Foot | Way::Dirt => continue,
            };
            for _ in 0..(road.len() / 24.0) as i32 {
                let k = self.r.range(0, road.line.len() as i32 - 1) as usize;
                let (a, b) = (road.line[k], road.line[k + 1]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.01);
                let side = if self.r.chance(0.5) { 1.0 } else { -1.0 };
                let along = d[1].abs() > d[0].abs();
                // Справа от оси едут вперёд, слева навстречу.
                let ahead = if along { d[1] } else { d[0] } * side;
                spots.push(((a[0] - d[1] / l * out * side, a[1] + d[0] / l * out * side), along, ahead < 0.0));
            }
        }
        for (at, along, flip) in spots {
            self.park_street(at, along, flip);
        }
    }
}

/// Рухнувший мост, far клеток от середины реки: осталась ли здесь плита.
/// Края рваные, обломки на дне, проезд перед провалом закрыт блоками.
fn wreck(w: &mut World, far: i32, x: i32, z: i32, part: Part) -> bool {
    let jag = (x * 5 + z * 7 + x * z).rem_euclid(3);
    if far < 4 + jag {
        if jag != 1 {
            let bed = (0..G).rev().find(|&y| w.get([x, y, z]) == B::Sand).unwrap_or(1);
            w.put(x, bed + 1, z, B::Concrete);
        }
        return false;
    }
    if far == 9 && part != Part::Walk && z % 3 != 0 {
        w.put(x, G + 1, z, B::Concrete);
    }
    true
}

/// Где какой район: центр внутри кольца, вокруг старый город, на другом берегу завод, частный сектор и новые дома.
struct Mood {
    mill: i32,
    p: [f32; 2],
    old: i32,
}
impl Mood {
    fn new(c: &mut City) -> Self {
        let (lo, s) = (c.size.lo(), c.size);
        let mill = lo + s.fit(if c.core.1 < C { c.r.range(430, 520) } else { c.r.range(120, 210) });
        Mood { mill, p: [c.r.f() * 6.3, c.r.f() * 6.3], old: s.fit(c.r.range(150, 180)) }
    }
    fn district(&self, c: &City, x: i32, z: i32) -> District {
        let k = c.size.scale();
        let rx = c.river[z.clamp(0, NZ - 1) as usize];
        let far = (((x - c.core.0).pow(2) + (z - c.core.1).pow(2)) as f32).sqrt();
        // Граница районов неровная.
        let wave = math::sin(x as f32 * 0.021 + self.p[0]) + math::sin(z as f32 * 0.024 + self.p[1]);
        if (x < rx) == (c.core.0 < rx) {
            return if far < RING * k { District::Center } else if far + wave * 26.0 < self.old as f32 { District::Old } else { District::Panel };
        }
        if (z - self.mill).abs() as f32 + wave * 14.0 < 105.0 * k && (x - rx).abs() < c.size.fit(200) {
            District::Industry
        } else if (z - self.mill).abs() as f32 + wave * 30.0 > 250.0 * k && (x - rx).abs() < c.size.fit(160) {
            District::Panel
        } else {
            District::Village
        }
    }
}
