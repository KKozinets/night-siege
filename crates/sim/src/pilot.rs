//! Бот, который проходит сюжет «Самолёт» от письма до взлёта (docs/story.md). Нужен для проверок и замеров.
//! Знает только то, что показывают игроку: список и метки из `StoryView`, места на аэродроме из `City::field`. Делает всё через `Input`.
//! Что делать дальше, решает он, а дорогу, еду, сон и погоню берёт на себя `Scout`.
use crate::scout::{Errand, How, Scout, Style};
use crate::*;
use citygen::Need;

/// Что бот готовит перед запуском мотора. Обязательного здесь нет.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Prep {
    /// Заложить ворота и пролом досками, которые лежат у самолёта.
    pub walls: bool,
    /// Включить прожекторы.
    pub lamps: bool,
    /// Сначала обыскивать дома, пока не пройдёт столько секунд партии: еда, бинты, оружие.
    pub stock: f32,
    /// Перед полосой и мотором вскрыть оружейную и набрать патронов.
    pub arm: bool,
    /// В осаде не стоять у винта, а водить толпу вокруг самолёта и стрелять.
    pub circle: bool,
    /// Сначала в главный участок полиции за автоматом и патронами: он отмечен на карте, и письмо советует начать с него.
    pub police: bool,
}

pub struct Pilot {
    pub scout: Scout,
    pub prep: Prep,
    /// Вещь, за которой идёт, чтобы двое не ходили за одной.
    pub want: Option<(Need, Cell)>,
    /// Метки, до которых не нашлось дороги.
    lost: Vec<Cell>,
    /// Шкафы оружейной, к которым не вышло подойти.
    shut: Vec<Cell>,
    /// Ящик, у которого он стоит, и с какого времени.
    held: Option<(Cell, f32)>,
}

/// Дальше стольких клеток рука не достаёт; запас на то, что бот встаёт не точно.
const HAND: f32 = 2.6;
/// Столько патронов хватает на осаду.
const ENOUGH: u32 = 220;
/// До какой секунды партии ищет, чем тихо вскрыть оружейную.
const TOOLS: f32 = 3600.0;

fn floor(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32 + 0.15, c[2] as f32 + 0.5]
}
fn core(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5]
}
fn flat(a: V3, b: V3) -> f32 {
    math::hypot(a[0] - b[0], a[2] - b[2])
}

impl Pilot {
    pub fn new(style: Style, prep: Prep) -> Self {
        let mut scout = Scout::new(style);
        scout.sly = true;
        Pilot { scout, prep, want: None, lost: vec![], shut: vec![], held: None }
    }

    /// Что бот делает сейчас, для дневника.
    pub fn plan(&self) -> String {
        format!("{:?}, {}", self.want, self.scout.plan())
    }

    /// Ближайшая к человеку клетка корпуса, у которой есть где встать.
    fn hull(g: &Game, me: V3) -> V3 {
        // Мотор и салон: к ним подходят с земли, крыло выше.
        let f = &g.c.field;
        f.hull.iter().filter(|c| c[1] == G + 1).map(|c| core(*c)).min_by(|a, b| flat(*a, me).total_cmp(&flat(*b, me))).unwrap_or(core(f.plane.0))
    }

    /// За какой вещью идти: самый короткий обход, который кончается у самолёта. `mates` — что уже взяли на себя другие.
    fn relic(&self, g: &Game, k: usize, v: &StoryView, mates: &[Option<(Need, Cell)>]) -> Option<(Need, Cell)> {
        let me = &g.players[k];
        // Чего ещё не хватает с учётом того, что несут.
        let short = |need: Need, need_all: u32, fitted: u32| {
            let held: u32 = g.players.iter().filter(|p| !p.down && p.away.is_none()).map(|p| p.has(item_of(need))).sum();
            (need_all - fitted).saturating_sub(held)
        };
        let lack: Vec<(Need, u32)> = v.needs.iter().map(|&(n, have, all)| (n, short(n, all, have))).filter(|x| x.1 > 0).collect();
        let marks: Vec<(Need, Cell)> = v.marks.iter().filter(|m| lack.iter().any(|l| l.0 == m.0) && !self.lost.contains(&m.1) && !mates.iter().flatten().any(|o| o.1 == m.1)).copied().collect();
        // Сколько лежит на месте: канистр бывает и по две.
        let count = |m: &(Need, Cell)| g.c.field.relics.iter().find(|r| r.need == m.0 && r.at == m.1).map_or(1, |r| r.n);
        // В часть за солдатами лезет, только если в городе крюк совсем большой.
        let army = |m: &(Need, Cell)| if g.c.field.relics.iter().any(|r| r.at == m.1 && r.room == citygen::Room::Hangar) { 400.0 } else { 0.0 };
        let plane = mid(g.c.field.plane.0);
        fn best(at: V3, lack: &[(Need, u32)], marks: &[(Need, Cell)], count: &dyn Fn(&(Need, Cell)) -> u32, army: &dyn Fn(&(Need, Cell)) -> f32, plane: V3) -> (f32, Option<usize>) {
            if lack.iter().all(|l| l.1 == 0) {
                return (flat(at, plane), None);
            }
            let mut out = (f32::INFINITY, None);
            for (i, m) in marks.iter().enumerate() {
                let Some(l) = lack.iter().position(|l| l.0 == m.0 && l.1 > 0) else { continue };
                let mut lack = lack.to_vec();
                lack[l].1 = lack[l].1.saturating_sub(count(m));
                let mut rest = marks.to_vec();
                rest.remove(i);
                let step = flat(at, mid(m.1)) + (mid(m.1)[1] - at[1]).abs() + army(m);
                let (tail, _) = best(mid(m.1), &lack, &rest, count, army, plane);
                if step + tail < out.0 {
                    out = (step + tail, Some(i));
                }
            }
            out
        }
        // Вещей столько, что полного обхода может не быть: другие уже несут свою часть.
        best(me.p, &lack, &marks, &count, &army, plane).1.map(|i| marks[i]).or_else(|| marks.iter().min_by(|a, b| dist(mid(a.1), me.p).total_cmp(&dist(mid(b.1), me.p))).copied())
    }

    /// Следующий ящик оружейной. None — патронов хватит или брать там больше нечего.
    pub fn armory(&self, g: &Game, k: usize) -> Option<Cell> {
        let me = &g.players[k];
        if !self.prep.arm || me.has(Item::Rifle) > 0 && me.has(Item::Ammo545) >= ENOUGH {
            return None;
        }
        let door = *g.c.field.armory.last()?;
        let boxes = g.c.boxes.iter().filter(|b| b.1 == citygen::Kind::Army && matches!(g.c.w.get(b.0), B::Locker | B::Crate) && flat(core(b.0), core(door)) < 7.5);
        // Что осталось в открытом шкафу, он видел: за автоматом и патронами возвращается, когда выложит лишнее.
        let left = |c: &Cell| g.loot.get(c).is_some_and(|v| v.iter().any(|i| *i == Item::Rifle && me.has(Item::Rifle) == 0 || *i == Item::Ammo545));
        boxes.map(|b| b.0).filter(|c| !g.bare(*c) && (!g.opened.contains(c) || left(c)) && !self.shut.contains(c)).min_by(|a, b| dist(mid(*a), me.p).total_cmp(&dist(mid(*b), me.p)))
    }

    /// Следующий шкаф главного участка. None — автомат и патроны есть или брать там больше нечего.
    fn arsenal(&self, g: &Game, k: usize) -> Option<Cell> {
        let me = &g.players[k];
        // Без патронов мотор не заводят: не нашлось в части — идёт за ними в полицию.
        let bare = self.prep.arm && matches!(g.stage(), Stage::Ready) && g.players.iter().filter(|p| p.up()).map(|p| p.has(Item::Ammo545)).sum::<u32>() < ENOUGH / 2;
        if !(self.prep.police || bare) || me.has(Item::Rifle) > 0 && me.has(Item::Ammo545) >= ENOUGH / g.players.iter().filter(|p| p.up()).count().max(1) as u32 {
            return None;
        }
        let r = g.c.police()?.r;
        let left = |c: &Cell| g.loot.get(c).is_some_and(|v| v.iter().any(|i| *i == Item::Rifle && me.has(Item::Rifle) == 0 || matches!(i, Item::Ammo545 | Item::Vest)));
        let boxes = g.c.boxes.iter().map(|b| b.0).filter(|c| r.has(c[0], c[2]) && g.c.w.get(*c) == B::Locker);
        boxes.filter(|c| !g.bare(*c) && (!g.opened.contains(c) || left(c)) && !self.shut.contains(c)).min_by(|a, b| dist(mid(*a), me.p).total_cmp(&dist(mid(*b), me.p)))
    }

    /// Ближний ящик, где ещё лежит ключ от оружейной.
    fn key(&self, g: &Game, k: usize) -> Option<Cell> {
        let me = g.players[k].p;
        g.c.field.keys.iter().copied().filter(|c| !g.opened.contains(c) && !self.shut.contains(c)).min_by(|a, b| dist(mid(*a), me).total_cmp(&dist(mid(*b), me)))
    }

    /// Дело на сейчас. None — жить дальше: искать еду, спать.
    pub fn next(&mut self, g: &Game, k: usize, mates: &[Option<(Need, Cell)>]) -> Option<Errand> {
        let v = g.story_view()?;
        let me = &g.players[k];
        let f = &g.c.field;
        let hull = Self::hull(g, me.p);
        let brings = v.needs.iter().any(|&(n, have, all)| have < all && me.has(item_of(n)) > 0);
        let do_it = |at: V3, how: How| Some(Errand { at, reach: HAND, how, hot: false });
        match v.stage {
            Stage::Flown => None,
            Stage::Siege => Some(Errand { at: hull, reach: HAND, how: How::Stay, hot: true }),
            Stage::Board => Some(Errand { at: hull, reach: HAND, how: How::Stay, hot: true }),
            _ if g.time < self.prep.stock => None,
            _ => {
                if let Some(c) = self.arsenal(g, k).filter(|_| !brings) {
                    self.want = None;
                    if self.scout.there() && self.held.is_none_or(|h| h.0 != c) {
                        self.held = Some((c, g.time));
                    }
                    if self.scout.lost > 5 || self.held.is_some_and(|h| h.0 == c && g.time - h.1 > 25.0) {
                        self.shut.push(c);
                    }
                    return do_it(core(c), How::Hold);
                }
                if self.want.is_none_or(|w| !v.marks.contains(&w)) || mates.iter().flatten().any(|m| Some(*m) == self.want) {
                    self.want = self.relic(g, k, &v, mates);
                }
                // Ключ от оружейной лежит в двух шагах от магнето: берёт заодно.
                if self.prep.arm && !me.keys.contains(&f.armory[0]) && let Some(b) = self.key(g, k).filter(|b| dist(mid(*b), me.p) < 12.0) {
                    if self.scout.lost > 5 {
                        self.shut.push(b);
                    }
                    return do_it(core(b), How::Hold);
                }
                if let Some((_, at)) = self.want {
                    if self.scout.lost > 5 {
                        self.lost.push(at);
                        self.want = None;
                    }
                    return do_it(floor(at), How::Press);
                }
                if brings {
                    return do_it(hull, How::Press);
                }
                if let Some(c) = self.armory(g, k) {
                    // Заслонил соседний шкаф, и он обыскивает его снова и снова: хватит с этого.
                    if self.scout.there() && self.held.is_none_or(|h| h.0 != c) {
                        self.held = Some((c, g.time));
                    }
                    if self.held.is_some_and(|h| h.0 == c && g.time - h.1 > 25.0) {
                        self.shut.push(c);
                    }
                    // Плечом такую дверь слышит вся казарма: сперва отмычка или монтировка, ищет их два дня.
                    let outside = flat(core(c), me.p) > 9.0;
                    let opens = me.keys.contains(&f.armory[0]) || me.has(Item::Pick) > 0;
                    if outside && !opens {
                        if let Some(b) = self.key(g, k) {
                            if self.scout.lost > 5 {
                                self.shut.push(b);
                            }
                            return do_it(core(b), How::Hold);
                        }
                        if me.has(Item::Crowbar) == 0 && g.time < TOOLS {
                            return None;
                        }
                    }
                    if self.scout.lost > 5 {
                        self.shut.push(c);
                    }
                    // Вошёл — закрыл за собой: пока он роется в шкафах, дверь держит тех, кто услышал.
                    let (d, inner) = (f.armory[0], f.armory[1]);
                    let deep = if (inner[0] - d[0]).abs() == 3 { (me.p[0] - d[0] as f32 - 0.5) * (inner[0] - d[0]).signum() as f32 } else { (me.p[2] - d[2] as f32 - 0.5) * (inner[2] - d[2]).signum() as f32 };
                    if (0.9..8.0).contains(&deep) && flat(core(d), me.p) < 9.0 && g.c.w.get(d).ajar() {
                        return Some(Errand { at: core([d[0], d[1] + 1, d[2]]), reach: HAND, how: How::Press, hot: false });
                    }
                    return do_it(core(c), How::Hold);
                }
                // Начатую вещь тянет до конца, глядя туда, где она сейчас.
                let mine = match me.act.map(|a| a.job) {
                    Some(Job::Haul(i)) if !v.cleared[i] => Some(i),
                    _ => (0..f.junk.len()).find(|&i| g.story.hauled[i] > 0.0 && g.junk_at(i).is_some_and(|p| flat(p, me.p) < 6.0)),
                };
                if let Some(p) = mine.and_then(|i| g.junk_at(i)) {
                    return Some(Errand { at: [p[0], p[1] + 0.5, p[2]], reach: 4.0, how: How::Hold, hot: false });
                }
                // Полоса: ближняя вещь, а вдвоём каждый берёт свою через одну.
                let turn = (0..k).filter(|m| g.players[*m].up()).count();
                let mut junk: Vec<(i32, usize)> = (0..f.junk.len()).filter(|i| !v.cleared[*i]).map(|i| (flat(core([f.junk[i].r.x0, G + 1, f.junk[i].r.z0]), me.p) as i32, i)).collect();
                junk.sort_unstable();
                if let Some(&(_, i)) = junk.get(turn).or(junk.first()) {
                    let r = f.junk[i].r;
                    let near = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| core([x, G + 1, z]))).min_by(|a, b| flat(*a, me.p).total_cmp(&flat(*b, me.p)))?;
                    return do_it(near, How::Hold);
                }
                if v.stage == Stage::Gather {
                    // Остальное несут другие: ждать у самолёта.
                    return do_it(hull, How::Stay);
                }
                self.prepare(g, k, &v).or_else(|| do_it(hull, How::Hold))
            }
        }
    }

    fn prepare(&self, g: &Game, k: usize, v: &StoryView) -> Option<Errand> {
        let (f, me) = (&g.c.field, &g.players[k]);
        if self.prep.walls
            && let Some(i) = v.walled.iter().position(|w| !w)
        {
            if me.has(Item::Boards) == 0 {
                let near = |p: V3| dist(p, floor(f.planks)) < 3.0;
                return g.drops.iter().find(|d| d.item == Item::Boards && near(d.p)).map(|d| Errand { at: [d.p[0], d.p[1] + 0.15, d.p[2]], reach: HAND, how: How::Press, hot: false });
            }
            let c = f.gaps[i][f.gaps[i].len() / 2];
            return Some(Errand { at: core([c[0], c[1] + 1, c[2]]), reach: HAND, how: How::Board, hot: false });
        }
        (self.prep.lamps && !v.lamps).then(|| Errand { at: core(f.gen_set[0]), reach: HAND, how: How::Hold, hot: false })
    }

    pub fn drive(&mut self, g: &Game, k: usize, dt: f32, mates: &[Option<(Need, Cell)>]) -> Input {
        let ready = matches!(g.stage(), Stage::Siege | Stage::Board) || g.stage() == Stage::Ready && g.story.warm > 0.0 && g.horde.bodies.iter().any(|b| b.alive() && dist(b.p, g.players[k].p) < 12.0);
        // Перед взлётом надо быть у двери. До последней секунды отбивается рядом с ней (`circle` сам держится корпуса), потом идёт напролом.
        let soon = g.stage() == Stage::Board || g.stage() == Stage::Siege && (1.0 - g.story.warm) * g.rules.story.motor.warm < 1.5;
        if self.prep.circle && ready && !soon {
            let Some(p) = &mut self.scout.person else { return circle(g, k, &|_| true) };
            p.watch(g, k);
            let mut i = circle(g, k, &|n| p.knows(n, g.time));
            p.hands(g, k, &mut i);
            return i;
        }
        let e = self.next(g, k, mates);
        let base = g.c.place_at(g.c.field.armory[0]).map(|i| g.c.places[i].r);
        self.scout.shun = base.filter(|_| self.prep.arm && g.players[k].has(Item::Rifle) == 0);
        self.scout.send(e);
        let mut i = self.scout.drive(g, k, dt);
        // Вещь для самолёта и автомат важнее запасов: у них освобождает место.
        let me = &g.players[k];
        let take = match self.want {
            Some(w) => flat(mid(w.1), me.p) < 6.0 && me.room(&g.rules) - me.litres(&g.rules) < g.rules.item(item_of(w.0)).l,
            None => (g.stage() == Stage::Clear).then(|| self.armory(g, k)).flatten().or_else(|| self.arsenal(g, k)).is_some_and(|c| flat(core(c), me.p) < 6.0) && me.room(&g.rules) - me.litres(&g.rules) < if me.has(Item::Rifle) > 0 { 2.0 } else { g.rules.item(Item::Rifle).l + 1.0 },
        };
        if take {
            let kept = |i: Item| Some(i) == me.weapon || matches!(i, Item::Bandage | Item::Medkit | Item::Backpack | Item::Magneto | Item::Jacket | Item::Vest | Item::Rifle | Item::Ammo545);
            let spare = |i: Item| if matches!(i, Item::Rifle | Item::Bandage | Item::Medkit) { me.has(i) > 2 - u32::from(i == Item::Rifle) } else { me.has(i) > 0 };
            i.drop = ALL_ITEMS.into_iter().filter(|i| spare(*i) && (!kept(*i) || matches!(i, Item::Rifle | Item::Bandage | Item::Medkit) || Some(*i) == me.weapon && me.has(Item::Rifle) > 0 && *i != Item::Rifle && g.rules.weapon(*i).is_some_and(|w| w.gun())) && g.rules.item(*i).l > 0.0).max_by(|a, b| g.rules.item(*a).l.total_cmp(&g.rules.item(*b).l)).map(|i| (i, 1));
        }
        i
    }
}

/// Водит толпу вокруг самолёта: бежит туда, где дальше до зубов, но не уходит от мотора. Облепили винт — стреляет.
/// `knows` — какие тела человек заметил.
pub fn circle(g: &Game, k: usize, knows: &dyn Fn(usize) -> bool) -> Input {
    let me = &g.players[k];
    let mut i = Input { yaw: me.yaw, ..Default::default() };
    if me.down {
        return i;
    }
    let foes: Vec<V3> = g.horde.bodies.iter().enumerate().filter(|(n, b)| b.alive() && dist(b.p, me.p) < 30.0 && knows(*n)).map(|b| b.1.p).collect();
    let near = foes.iter().map(|f| dist(*f, me.p)).fold(99.0, f32::min);
    let hurt = me.health.bleeding() || me.hp < 45.0;
    if me.act.is_some() && near > 3.0 {
        i.hold = true;
        return i;
    }
    if hurt && near > 6.0 && let Some(it) = [Item::Bandage, Item::Medkit].into_iter().find(|it| me.has(*it) > 0) {
        i.item = Some(it);
        return i;
    }
    // Патроны кончились — мачете: от двоих отобьётся, от толпы уходит.
    let dry = me.has(Item::Ammo545) == 0 && me.things().all(|t| t.item != Item::Rifle || t.load == 0);
    let arm = if dry { Item::Machete } else { Item::Rifle };
    if me.weapon != Some(arm) {
        i.item = Some(arm);
    }
    let e = me.eye();
    if g.stage() == Stage::Ready && near > 5.0 {
        let hull = g.c.field.hull.iter().filter(|c| c[1] == G + 1).map(|c| [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5]).min_by(|a, b| dist(*a, e).total_cmp(&dist(*b, e))).expect("самолёт есть");
        let v = [hull[0] - e[0], hull[1] - e[1], hull[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.hold = true;
        i.go = if dist(hull, e) > 2.2 { [0.0, 1.0] } else { [0.0; 2] };
        return i;
    }
    let left = (1.0 - g.story.warm) * g.rules.story.motor.warm;
    // Пора лететь: к двери напролом.
    let (ring, pull) = if left < 12.0 { (3.0, 4.0) } else { (16.0, 0.35) };
    let free = |p: V3| (0..2).all(|y| !g.c.w.get(cell([p[0], p[1] + y as f32 + 0.1, p[2]])).solid()) && (1..=2).any(|y| g.c.w.get(cell([p[0], p[1] - y as f32 + 0.1, p[2]])).solid());
    let worth = |a: f32| {
        let (dx, dz) = (-math::sin(a), -math::cos(a));
        let mut sum = 0.0;
        for s in 1..=6 {
            let q = [me.p[0] + dx * s as f32, me.p[1], me.p[2] + dz * s as f32];
            if !free(q) {
                return sum - 60.0 / s as f32;
            }
            let d = foes.iter().map(|f| dist(*f, q)).fold(20.0, f32::min);
            sum += d.min(9.0) - (g.to_plane(q) - ring).max(0.0) * pull;
        }
        sum
    };
    let best = (0..24).map(|n| n as f32 * std::f32::consts::TAU / 24.0).max_by(|a, b| worth(*a).total_cmp(&worth(*b))).expect("направления есть");
    // Стреляет в ближнего, а облепили винт — в того, кто у винта, пока до него самого не добежали.
    // Толпу, которая стоит поодаль и ждёт, не трогает: патроны нужны на тех, кто уже идёт.
    let waits = |b: &horde::Body| g.stage() == Stage::Siege && b.speed < 0.4 && b.mode != Mode::Chase && g.to_plane(b.p) > 9.0 && dist(b.p, me.p) > 9.0;
    let sees = |(n, b): &(usize, &horde::Body)| b.alive() && !waits(b) && dist(b.p, me.p) < 25.0 && knows(*n) && g.c.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]]);
    let at_hull = g.horde.bodies.iter().enumerate().filter(sees).map(|b| b.1).min_by(|a, b| {
        let far = |b: &horde::Body| dist(b.p, me.p) + if g.to_plane(b.p) < 2.5 { -12.0 } else { 0.0 };
        far(a).total_cmp(&far(b))
    });
    if me.armed().is_some_and(|t| t.load == 0 || t.jammed) && me.act.is_none() {
        i.reload = true;
    }
    if let Some(b) = at_hull.filter(|_| near > 3.0 && me.armed().is_some_and(|t| t.load > 0 && !t.jammed)) {
        let v = [b.p[0] - e[0], b.p[1] + 1.6 - e[1], b.p[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.attack = me.swing <= 0.0;
        return i;
    }
    let close = foes.iter().filter(|f| dist(**f, me.p) < 4.0).count();
    if (1..=2).contains(&close) && near < g.arm(k) + 0.2 && dry && let Some(f) = foes.iter().min_by(|a, b| dist(**a, me.p).total_cmp(&dist(**b, me.p))) {
        let v = [f[0] - e[0], f[1] + 1.5 - e[1], f[2] - e[2]];
        (i.yaw, i.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
        i.attack = me.swing <= 0.0;
        i.go = [0.0, if near < 1.5 { -1.0 } else { 0.0 }];
        return i;
    }
    // Строка цели говорит, что мотор глохнет: поворачивается к винту и идёт туда, где его видно.
    if g.story.choke > 0.05 && near > 5.0 && !dry {
        let c = mid(g.c.field.plane.0);
        i.yaw = math::atan2(e[0] - c[0], e[2] - c[2]);
        i.go = [0.0, if g.to_plane(me.p) > 7.0 { 1.0 } else { 0.0 }];
        return i;
    }
    i.yaw = best;
    i.go = [0.0, 1.0];
    i.run = (near < 6.0 || left < 12.0) && me.stamina > 5.0;
    i
}
