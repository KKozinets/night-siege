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
}

pub struct Pilot {
    pub scout: Scout,
    pub prep: Prep,
    /// Вещь, за которой идёт, чтобы двое не ходили за одной.
    pub want: Option<(Need, Cell)>,
    /// Метки, до которых не нашлось дороги.
    lost: Vec<Cell>,
}

/// Дальше стольких клеток рука не достаёт; запас на то, что бот встаёт не точно.
const HAND: f32 = 2.6;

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
        Pilot { scout, prep, want: None, lost: vec![] }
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
        // Сколько лежит на месте: на заправке по две канистры, в ангаре одна.
        let count = |m: &(Need, Cell)| g.c.field.relics.iter().find(|r| r.need == m.0 && r.at == m.1).map_or(1, |r| r.n);
        // В часть за солдатами лезет, только если в городе крюк совсем большой.
        let army = |m: &(Need, Cell)| if g.c.field.relics.iter().any(|r| r.at == m.1 && matches!(r.room, citygen::Room::Office | citygen::Room::Hangar)) { 400.0 } else { 0.0 };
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
                if self.want.is_none_or(|w| !v.marks.contains(&w)) || mates.iter().flatten().any(|m| Some(*m) == self.want) {
                    self.want = self.relic(g, k, &v, mates);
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
        let e = self.next(g, k, mates);
        self.scout.send(e);
        let mut i = self.scout.drive(g, k, dt);
        // Вещь для самолёта важнее запасов: у неё освобождает место.
        let me = &g.players[k];
        if self.want.is_some_and(|w| flat(mid(w.1), me.p) < 6.0 && me.room(&g.rules) - me.litres(&g.rules) < g.rules.item(item_of(w.0)).l) {
            let kept = |i: Item| Some(i) == me.weapon || matches!(i, Item::Bandage | Item::Medkit | Item::Backpack | Item::Magneto | Item::Jacket | Item::Vest);
            i.drop = ALL_ITEMS.into_iter().filter(|i| me.has(*i) > 0 && !kept(*i) && g.rules.item(*i).l > 0.0).max_by(|a, b| g.rules.item(*a).l.total_cmp(&g.rules.item(*b).l)).map(|i| (i, 1));
        }
        i
    }
}
