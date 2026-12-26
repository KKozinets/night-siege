//! Выживший-программа для проверки баланса: обыскивает дома, прячется, лечится, спит и бежит от улья.
//! Знает только то, что видел бы человек: не заглядывает в закрытые ящики и не чувствует тел за стеной.
//! Осторожный (`Style::Careful`) не выходит ночью и обходит опасные места, рисковый (`Style::Bold`) делает и то и другое.
use crate::*;
use citygen::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Careful,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Goal {
    /// Обыскать ящик.
    Box(Cell),
    /// Набрать воды: ванна или берег.
    Water(Cell),
    /// Уйти от погони.
    Flee,
    /// Переждать ночь или погоню под крышей.
    Hide,
    /// Дойти до дела, которое поручил `errand`.
    Errand,
}

/// Дело, ради которого бот идёт через город. Что делать, решает `pilot`, а дорогу, сон, еду и погоню берёт на себя `Scout`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Errand {
    /// Куда смотреть и тянуться.
    pub at: V3,
    /// С какого расстояния от глаз до него достать.
    pub reach: f32,
    pub how: How,
    /// Самое важное: ни ночь, ни усталость, ни тела у цели не повод уйти. Так держат самолёт.
    pub hot: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Держать «использовать».
    Hold,
    Press,
    /// Прибить доску.
    Board,
    /// Просто быть рядом.
    Stay,
}

pub struct Scout {
    pub style: Style,
    goal: Option<Goal>,
    path: Vec<u32>,
    /// Ящики и места, к которым не подойти, и время, до которого о них не вспоминать.
    bad: Map<Cell, f32>,
    /// Время следующего решения.
    wait: f32,
    since: f32,
    stuck: f32,
    press: f32,
    calm: f32,
    /// На сколько клеток обходит тела. Если долго не выйти, решается пройти ближе.
    margin: f32,
    /// Поручение: важнее обыска ящиков, но не важнее жизни.
    errand: Option<Errand>,
    /// Мажется слизью убитых и потом идёт в рост, как это делает человек.
    pub sly: bool,
    /// Куда за припасами не ходить: в казарму безоружный не суётся.
    pub shun: Option<citygen::Rect>,
    /// Поручение только что дали или сменили.
    fresh: bool,
    /// Откуда до поручения уже не дотянулся: встанет в другом месте.
    tried: Vec<u32>,
    /// Когда за ним гнались в последний раз.
    chased: f32,
    /// Сколько раз подряд до поручения не нашлось дороги.
    pub lost: u32,
    retry: f32,
    /// Руки и глаза обычного игрока. None — бот видит всё вокруг и не промахивается.
    pub person: Option<crate::person::Person>,
    /// Сколько секунд мажется слизью. Не вышло за десять — идёт дальше.
    smear: f32,
}

/// Насколько далеко по шагам ищет цель.
const LOOK: u16 = 220;

impl Scout {
    pub fn new(style: Style) -> Self {
        Scout { style, goal: None, path: vec![], bad: Map::default(), wait: 0.0, since: 0.0, stuck: 0.0, press: 0.0, calm: 0.0, margin: if style == Style::Careful { 20.0 } else { 12.0 }, errand: None, sly: false, shun: None, fresh: false, tried: vec![], chased: -99.0, lost: 0, retry: 0.0, person: None, smear: 0.0 }
    }

    /// Поручить дело. То же самое можно поручать каждый кадр.
    pub fn send(&mut self, e: Option<Errand>) {
        if self.errand != e {
            (self.errand, self.fresh, self.lost) = (e, true, 0);
            self.tried.clear();
        }
    }
    /// Дошёл до дела и стоит у него.
    pub fn there(&self) -> bool {
        self.goal == Some(Goal::Errand) && self.path.is_empty()
    }

    /// Что бот делает сейчас, для дневника.
    pub fn plan(&self) -> String {
        format!("{:?}, осталось {} клеток, застрял {:.1}", self.goal, self.path.len(), self.stuck)
    }
    pub fn next(&self, g: &Game) -> Option<Cell> {
        self.path.last().map(|n| g.nav.cells[*n as usize])
    }
    /// Опасные места: там больше добычи и чаще стоят стаи.
    fn risky(k: Kind) -> bool {
        matches!(k, Kind::Hospital | Kind::Police | Kind::Army | Kind::Market | Kind::Factory | Kind::School | Kind::Gas | Kind::Station | Kind::Mall | Kind::Circus | Kind::Jail)
    }
    /// Тела, которых человек видит или слышит рядом.
    fn seen(&self, g: &Game, k: usize) -> Vec<(f32, V3, bool)> {
        let me = &g.players[k];
        let e = me.eye();
        g.horde
            .bodies
            .iter()
            .enumerate()
            .filter(|(i, b)| b.alive() && self.person.as_ref().is_none_or(|p| p.knows(*i, g.time)))
            .filter_map(|(_, b)| {
                let d = dist(b.p, me.p);
                let hunts = b.mode == Mode::Chase && b.target == Some(k);
                (d < 45.0 && (d < 5.0 || hunts || d < 9.0 && b.speed > 0.5 && (b.p[1] - me.p[1]).abs() < 4.0 || g.c.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]]))).then_some((d, b.p, hunts))
            })
            .collect()
    }

    /// Дорога от человека до клетки, шаги с конца: по тем же клеткам, какими `around` дошёл.
    fn trail(from: &[u32], to: u32) -> Vec<u32> {
        let mut v = vec![to];
        while let Some(&m) = v.last().map(|n| &from[*n as usize])
            && m != NONE
        {
            v.push(m);
        }
        v.pop();
        v
    }
    /// Железная дверь, к которой нет ни ключа, ни отмычки, или отодвинутый шкаф: дороги через них нет.
    fn steel(g: &Game, k: usize, n: u32) -> bool {
        let c = g.nav.cells[n as usize];
        g.parked(c) || g.c.w.get(c) == B::SteelLocked && g.ways(k, c, Gate::Steel).is_empty()
    }
    /// Шаги от человека в обход тел: через них не пробежать. Второе — из какой клетки в эту пришёл.
    fn around(g: &Game, k: usize, here: u32, far: u16, foes: &[V3], gap: f32) -> (Vec<u16>, Vec<u32>) {
        let (mut f, mut from) = (vec![FAR; g.nav.cells.len()], vec![NONE; g.nav.cells.len()]);
        f[here as usize] = 0;
        let mut q = std::collections::VecDeque::from([here]);
        while let Some(n) = q.pop_front() {
            let d = f[n as usize];
            if d >= far {
                break;
            }
            for m in g.nav.near[n as usize].into_iter().filter(|m| *m != NONE) {
                // От погони не ломятся в запертое и заколоченное: пока возится, его догонят.
                let shut = |m: u32| { let b = g.c.w.get(g.nav.cells[m as usize]); b.locked() || matches!(b, B::Boards | B::Prop) };
                if f[m as usize] == FAR && !Self::steel(g, k, m) && (foes.is_empty() || !shut(m)) && (foes.is_empty() || foes.iter().all(|t| dist(*t, mid(g.nav.cells[m as usize])) > gap)) {
                    f[m as usize] = d + 1;
                    from[m as usize] = n;
                    q.push_back(m);
                }
            }
        }
        (f, from)
    }
    /// Самая короткая дорога до дела в обход видимых тел: `gap` — на сколько клеток. Шаги с конца, как в `trail`.
    /// Ищет в сторону дела, а не по всему городу: обход целиком занимал две трети времени замера.
    fn across(&self, g: &Game, k: usize, here: u32, foes: &[V3], gap: f32, e: &Errand) -> Option<Vec<u32>> {
        let goals = self.stands(g, e);
        if goals.is_empty() {
            return None;
        }
        let (mut f, mut from) = (vec![FAR; g.nav.cells.len()], vec![NONE; g.nav.cells.len()]);
        let shut = |c: Cell| foes.iter().any(|t| dist(*t, mid(c)) < gap);
        // Тела видно не дальше полусотни клеток: за этим кругом проверять нечего.
        let me = mid(g.nav.cells[here as usize]);
        // Не больше настоящего остатка: до самого дела минус рука.
        let (at, hand) = (cell(e.at), 2 * e.reach.ceil() as i32);
        let left = |c: Cell| ((c[0] - at[0]).abs() + (c[2] - at[2]).abs() - hand).max(0) as u32;
        f[here as usize] = 0;
        let mut q = std::collections::BinaryHeap::from([std::cmp::Reverse((left(g.nav.cells[here as usize]), here))]);
        while let Some(std::cmp::Reverse((sum, n))) = q.pop() {
            let d = f[n as usize];
            if sum > d as u32 + left(g.nav.cells[n as usize]) || d >= FAR - 1 {
                continue;
            }
            if goals.contains(&n) {
                return Some(Self::trail(&from, n));
            }
            for m in g.nav.near[n as usize].into_iter().filter(|m| *m != NONE) {
                if f[m as usize] <= d + 1 {
                    continue;
                }
                let c = g.nav.cells[m as usize];
                // Свои же доски в воротах и проломе не ломает.
                if !Self::steel(g, k, m) && (g.c.w.get(c) != B::Boards || g.c.field.gap(c).is_none()) && (foes.is_empty() || dist(me, mid(c)) > 48.0 + gap || !shut(c)) {
                    f[m as usize] = d + 1;
                    from[m as usize] = n;
                    q.push(std::cmp::Reverse((d as u32 + 1 + left(c), m)));
                }
            }
        }
        None
    }
    /// Откуда дотянуться до дела: клетки, с которых его видно и достаёт рука.
    fn stands(&self, g: &Game, e: &Errand) -> Vec<u32> {
        let (c, r) = (cell(e.at), e.reach.ceil() as i32);
        let mut out = vec![];
        for x in -r..=r {
            for z in -r..=r {
                for y in -4..=2 {
                    let q = [c[0] + x, c[1] + y, c[2] + z];
                    // Стоя в самом проёме, его не заложить.
                    if e.how == How::Board && g.c.field.gap(q).is_some() {
                        continue;
                    }
                    let Some(n) = g.nav.at(q).filter(|n| !self.tried.contains(n)) else { continue };
                    let eye = [mid(q)[0], mid(q)[1] + 1.62, mid(q)[2]];
                    // Чуть ближе предела: бот встаёт не ровно посередине клетки.
                    if dist(eye, e.at) < e.reach - 0.25 && Self::open(g, eye, e.at) {
                        out.push(n);
                    }
                }
            }
        }
        out
    }
    /// Между глазами и делом нет стены. Само дело может быть блоком.
    fn open(g: &Game, a: V3, b: V3) -> bool {
        let d = dist(a, b);
        let v = [(b[0] - a[0]) / d, (b[1] - a[1]) / d, (b[2] - a[2]) / d];
        // До вещи на полу взгляд должен дойти целиком, у блока хватит его края.
        let slack = if g.c.w.get(cell(b)).solid() { 1.2 } else { 0.4 };
        g.c.w.ray(a, v, d, |b| !b.clear()).is_none_or(|h| h.2 > d - slack)
    }

    /// Клетка рядом с целью, откуда до неё достать рукой, ближайшая по шагам.
    fn beside(g: &Game, field: &[u16], c: Cell) -> Option<(u16, u32)> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .flat_map(|(x, z)| [0, -1, 1].map(|y| [c[0] + x, c[1] + y, c[2] + z]))
            .filter_map(|q| g.nav.at(q))
            .map(|n| (field[n as usize], n))
            .filter(|x| x.0 != FAR)
            .min()
    }

    fn night(&self, g: &Game) -> bool {
        self.style == Style::Careful && !(6.0..20.0).contains(&g.clock)
    }

    /// Хватает ли сил идти за делом, а не искать воду, еду и ночлег.
    fn fit(&self, g: &Game, k: usize, e: &Errand) -> bool {
        let me = &g.players[k];
        let quiet = g.time - self.chased > if self.style == Style::Careful { 12.0 } else { 4.0 };
        e.hot || !self.night(g) && quiet && me.tired < 80.0 && me.water > 20.0 && me.food > 12.0 && !me.health.bleeding()
    }

    /// Погоня пешком медленнее человека: если дорога к делу ведёт прочь от тел, по ней и уходит, а не мечется.
    fn onward(&mut self, g: &Game, k: usize, here: u32, foes: &[V3], seen: &[(f32, V3, bool)]) -> bool {
        let me = &g.players[k];
        let Some(e) = self.errand.filter(|e| e.hot || !self.night(g) && me.water > 10.0 && me.tired < 90.0 && dist(me.p, e.at) > 25.0) else { return false };
        let spots: Vec<V3> = seen.iter().map(|s| s.1).collect();
        for gap in [7.0, 3.5] {
            let Some(v) = self.across(g, k, here, &spots, gap, &e) else { continue };
            // На каждом шаге погоня должна быть дальше от этого места, чем он сам.
            let ahead = v.iter().rev().take(45).enumerate().all(|(n, c)| {
                let p = mid(g.nav.cells[*c as usize]);
                foes.iter().all(|f| dist(*f, p) > (n as f32 * 0.72).max(1.5))
            });
            if ahead {
                (self.goal, self.path) = (Some(Goal::Errand), v);
                return true;
            }
        }
        false
    }

    fn decide(&mut self, g: &Game, k: usize, seen: &[(f32, V3, bool)]) {
        let me = &g.players[k];
        let Some(here) = g.nav.snap(cell(me.p)) else { return };
        self.path.clear();
        self.since = g.time;
        self.stuck = 0.0;
        self.fresh = false;
        let hunted = seen.iter().any(|s| s.2);
        // Услышал тела рядом, пока прятался: уходит тихо, не дожидаясь, пока найдут.
        let foes: Vec<V3> = seen.iter().filter(|s| s.2 || !hunted && s.0 < 12.0).map(|s| s.1).collect();
        if hunted || self.goal == Some(Goal::Hide) && seen.iter().any(|s| s.0 < 9.0) {
            if hunted && self.onward(g, k, here, &foes, seen) {
                return;
            }
            self.goal = Some(Goal::Flee);
            let (mut field, mut from) = Self::around(g, k, here, 120, &foes, 1.9);
            // Обступили: проскакивает между ними, а не стоит в углу до смерти.
            for gap in [1.2, 0.7] {
                if self.sly && !field.iter().any(|d| (12..100).contains(d)) {
                    (field, from) = Self::around(g, k, here, 120, &foes, gap);
                }
            }
            // Туда, где погоня потеряет из виду: за угол, в дом. Тела бросают погоню, когда не видят человека пару секунд.
            let foe = |p: V3| foes.iter().map(|s| dist(*s, p)).fold(f32::MAX, f32::min);
            let step = (g.nav.cells.len() / 6000).max(1);
            let mut list: Vec<(i32, u32)> = (0..g.nav.cells.len())
                .filter(|n| (field[*n] as usize + n / 7).is_multiple_of(step.min(23)) && (12..100).contains(&field[*n]))
                .map(|n| {
                    let p = mid(g.nav.cells[n]);
                    // Насколько погоня отстаёт к этому месту.
                    let lead = foe(p) * 1.3 - field[n] as f32;
                    ((lead.min(30.0) * 2.0 - field[n] as f32 * 0.4 + if g.roofed(g.nav.cells[n]) { 10.0 } else { 0.0 }) as i32, n as u32)
                })
                .collect();
            list.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            let hidden = |n: u32| {
                let c = mid(g.nav.cells[n as usize]);
                foes.iter().all(|s| !g.c.w.sees([s[0], s[1] + 1.6, s[2]], [c[0], c[1] + 1.4, c[2]]))
            };
            if let Some((_, n)) = list.iter().take(400).find(|x| hidden(x.1)).or(list.first()) {
                self.path = Self::trail(&from, *n);
            }
            return;
        }
        // Дороги не нашлось: обход города дорог, ищет снова не каждую секунду.
        if let Some(e) = self.errand.filter(|e| self.fit(g, k, e) && (self.lost == 0 || g.time > self.retry)) {
            let spots: Vec<V3> = seen.iter().map(|s| s.1).collect();
            // В обход, а если так не выйти, то ближе к телам. К самолёту — напролом.
            let gaps: &[f32] = if e.hot { &[1.9, 0.0] } else if self.style == Style::Careful { &[14.0, 8.0, 4.0] } else { &[8.0, 4.0, 1.9] };
            for gap in gaps {
                if let Some(v) = self.across(g, k, here, &spots, *gap, &e) {
                    (self.goal, self.path, self.lost) = (Some(Goal::Errand), v, 0);
                    return;
                }
            }
            self.lost += 1;
            self.retry = g.time + 4.0;
        }
        let near = Self::around(g, k, here, LOOK, &[], 0.0);
        let (field, from) = (&near.0, &near.1);
        // Не идти туда, где стоят тела.
        let clear = |v: &[u32]| v.iter().rev().take(40).all(|n| seen.iter().all(|s| dist(s.1, mid(g.nav.cells[*n as usize])) > self.margin));
        // Перевязать нечем: отсидеться не выйдет, бинт надо найти.
        let hurry = self.sly && me.health.bleeding();
        if !hurry && (self.night(g) || self.calm > g.time || me.tired > 80.0) {
            self.goal = Some(Goal::Hide);
            // На лестнице не уснуть: усталый провисел бы на ней до смерти.
            let den = |c: Cell| g.roofed(c) && !g.c.w.rung(c);
            if den(cell(me.p)) {
                return;
            }
            let roof = (0..g.nav.cells.len()).filter(|n| field[*n] < 150 && den(g.nav.cells[*n]) && g.c.place_at(g.nav.cells[*n]).is_some()).min_by_key(|n| (field[*n], *n));
            if let Some(n) = roof {
                self.path = Self::trail(from, n as u32);
            }
            return;
        }
        // Вода: кран в первые сутки, речную пьёт рисковый или тот, кому есть чем очистить.
        let clean = me.has(Item::Burner) + me.has(Item::Tablets) > 0;
        let tap = g.time < g.rules.needs.tap;
        let dry = me.water < 45.0 && me.has(Item::Water) == 0;
        let river = !tap && dry && me.has(Item::RawWater) == 0 && (clean || self.style == Style::Bold);
        if (tap && (me.has(Item::Bottle) > 0 || me.water < 60.0)) || river {
            let c = cell(me.p);
            let mut best: Option<(u16, Cell, u32)> = None;
            let r = if tap { 14 } else { 90 };
            for x in -r..=r {
                for z in -r..=r {
                    for y in if tap { -5..=5 } else { -8..=2 } {
                        let q = [c[0] + x, c[1] + y, c[2] + z];
                        if g.c.w.get(q) != if tap { B::Bath } else { B::Water } || self.bad.get(&q).is_some_and(|t| *t > g.time) {
                            continue;
                        }
                        if let Some((d, n)) = Self::beside(g, field, q)
                            && best.is_none_or(|b| d < b.0)
                        {
                            best = Some((d, q, n));
                        }
                    }
                }
            }
            if let Some((_, q, n)) = best {
                let v = Self::trail(from, n);
                if clear(&v) {
                    self.goal = Some(Goal::Water(q));
                    self.path = v;
                    return;
                }
            }
        }
        // Ближайший необысканный ящик; еда и вода вероятнее на кухне, лекарства в аптечке.
        let hurt = me.health.bleeding() || me.health.germ > 0.0 || me.hp < 50.0;
        let hungry = me.food < 50.0 || me.water < 60.0;
        // Рядом ничего нет, как в лесу у стены или в обысканном квартале: ищет дальше.
        let mut far = None;
        for wide in [false, true] {
            let (reach, (field, from)) = if wide { (400.0, &*far.insert(Self::around(g, k, here, 700, &[], 0.0))) } else { (130.0, &near) };
            let mut list: Vec<(i32, Cell, u32)> = vec![];
            for (c, kind, _) in &g.c.boxes {
                if g.opened.contains(c) || g.bare(*c) || self.bad.get(c).is_some_and(|t| *t > g.time) || dist(mid(*c), me.p) > reach {
                    continue;
                }
                if self.shun.is_some_and(|r| r.has(c[0], c[2])) || self.style == Style::Careful && Self::risky(*kind) {
                    continue;
                }
                let Some((d, n)) = Self::beside(g, field, *c) else { continue };
                let b = g.c.w.get(*c);
                let bonus = match b {
                    B::Fridge | B::Cabinet if hungry => 25,
                    B::Shelf if hungry && matches!(kind, Kind::Market | Kind::Shop) => 60,
                    B::Crate if hungry && *kind == Kind::Grain => 60,
                    B::Locker if hungry && *kind == Kind::Bank => 25,
                    B::MedBox if hurt => if matches!(kind, Kind::Hospital | Kind::Mall) { 80 } else { 30 },
                    B::Shelf if *kind == Kind::Flat => -12,
                    _ => 0,
                };
                list.push((d as i32 - bonus, *c, n));
            }
            list.sort();
            let none = list.is_empty();
            for (_, c, n) in list.into_iter().take(12) {
                let v = Self::trail(from, n);
                if clear(&v) {
                    self.goal = Some(Goal::Box(c));
                    self.path = v;
                    return;
                }
            }
            if !none {
                break;
            }
        }
        // Всё рядом обыскано или занято: переждать.
        self.goal = Some(Goal::Hide);
        self.calm = g.time + 20.0;
        self.margin = (self.margin - 3.0).max(5.0);
    }

    /// Чем помочь себе сейчас.
    fn care(&self, g: &Game, k: usize, safe: bool) -> Option<Item> {
        let me = &g.players[k];
        let have = |i: Item| me.has(i) > 0;
        if safe {
            for i in [Item::Bandage, Item::Medkit, Item::Tourniquet] {
                if me.health.bleeding() && have(i) && g.helps(k, i) {
                    return Some(i);
                }
            }
            for i in [Item::Splint, Item::Antibiotic] {
                if have(i) && g.helps(k, i) {
                    return Some(i);
                }
            }
            if me.health.poison > 15.0 && have(Item::Charcoal) {
                return Some(Item::Charcoal);
            }
            if me.hp < 45.0 && have(Item::Medkit) {
                return Some(Item::Medkit);
            }
            if have(Item::RawWater) && have(Item::Tablets) {
                return Some(Item::Tablets);
            }
            if have(Item::RawWater) && have(Item::Burner) {
                return Some(Item::Burner);
            }
            if me.food < 60.0 && have(Item::Grain) && have(Item::Burner) && me.has(Item::Water) > 1 {
                return Some(Item::Grain);
            }
        }
        // Пока рядом тела, руки заняты.
        if !safe {
            return None;
        }
        if me.water < 65.0 && have(Item::Water) {
            return Some(Item::Water);
        }
        if me.water < 25.0 && have(Item::RawWater) {
            return Some(Item::RawWater);
        }
        // Скоропортящееся раньше консервов.
        let fresh = |i: Item| me.next(i, g.time).is_some_and(|t| !t.rotten(g.time));
        for i in [Item::Sausage, Item::Bread] {
            if me.food < 92.0 && have(i) && fresh(i) {
                return Some(i);
            }
        }
        [Item::Rusk, Item::Can].into_iter().find(|i| me.food < 70.0 && have(*i))
    }

    /// Что выбросить, когда нет места: без чего бот обойдётся.
    fn junk(&self, g: &Game, k: usize) -> Option<(Item, u32)> {
        let me = &g.players[k];
        // С поручением идёт налегке: с перегрузом погоня догоняет шагом.
        let spare = |i: Item| match i {
            Item::Can | Item::Water => 2,
            Item::Grain if me.has(Item::Burner) > 0 => 1,
            Item::Rusk | Item::Sausage | Item::Bread | Item::Medkit => 2,
            Item::Bandage => 8,
            Item::Pick => 3,
            Item::Crowbar => 1,
            Item::Ammo545 if me.has(Item::Rifle) > 0 => 999,
            Item::Rifle => 1,
            Item::Ammo | Item::Ammo45 | Item::Ammo762 | Item::Buck | Item::Slug if me.weapon.and_then(|w| g.rules.weapon(w)).is_some_and(|w| w.ammo.contains(&i)) => 60,
            Item::Tourniquet | Item::Splint | Item::Antibiotic | Item::Charcoal | Item::Tablets | Item::Burner | Item::Jacket | Item::Backpack | Item::Vest | Item::Bottle => 1,
            Item::Magneto | Item::Battery | Item::Fuel => 99,
            _ if me.weapon == Some(i) => 1,
            _ if g.rules.weapon(i).is_some_and(|w| w.melee()) && !ALL_ITEMS.into_iter().any(|o| o != i && me.has(o) > 0 && g.rules.weapon(o).is_some_and(|w| w.melee() && !w.gun())) => 1,
            _ => 0,
        };
        if self.sly {
            return ALL_ITEMS.into_iter().filter(|i| me.has(*i) > spare(*i) && g.rules.item(*i).kg > 0.0).max_by(|a, b| g.rules.item(*a).kg.total_cmp(&g.rules.item(*b).kg)).map(|i| (i, me.has(i) - spare(i)));
        }
        ALL_ITEMS.into_iter().find_map(|i| {
            let s = g.rules.item(i);
            let keep = match i {
                Item::Boards => 1,
                Item::Bottle => if g.time < g.rules.needs.tap { 2 } else { 1 },
                Item::Jacket | Item::Backpack | Item::Vest | Item::Burner | Item::Tablets | Item::Pick => 1,
                Item::Bandage => 4,
                Item::Painkiller => 0,
                Item::Magneto | Item::Battery | Item::Fuel => 99,
                _ if s.eaten() || s.medicine() || g.rules.rounds[i as usize].is_some() => 99,
                _ if me.weapon == Some(i) => 1,
                _ => 0,
            };
            (me.has(i) > keep && s.l > 0.0).then(|| (i, me.has(i) - keep))
        })
    }

    /// Самое сильное из того, чем можно бить сейчас.
    /// `near` — далеко ли ближнее тело: вплотную незаряженное не выручит.
    fn weapon(&self, g: &Game, k: usize, near: f32) -> Option<Item> {
        let me = &g.players[k];
        let power = |i: Item| {
            let w = g.rules.weapon(i)?;
            let ready = w.melee() || (w.gun() && (me.things().any(|t| t.item == i && t.load > 0) || (!self.sly || near > 6.0) && w.ammo.iter().any(|a| me.has(*a) > 0)));
            (me.has(i) > 0 && ready).then_some((w.damage / w.cooldown) as i32 + if w.gun() { 100 } else { 0 })
        };
        ALL_ITEMS.into_iter().filter_map(|i| power(i).map(|p| (p, i))).max().map(|x| x.1)
    }

    /// Решение на один кадр.
    pub fn drive(&mut self, g: &Game, k: usize, dt: f32) -> Input {
        if let Some(p) = &mut self.person {
            p.watch(g, k);
        }
        let was = self.goal;
        let mut i = self.think(g, k, dt);
        if let Some(p) = &mut self.person {
            if self.goal != was && !matches!(self.goal, Some(Goal::Flee)) {
                p.ponder(g.time);
            }
            p.hands(g, k, &mut i);
        }
        i
    }
    fn think(&mut self, g: &Game, k: usize, dt: f32) -> Input {
        let me = &g.players[k];
        let mut i = Input { yaw: me.yaw, pitch: 0.0, ..Default::default() };
        if me.asleep.is_some() || me.down {
            return i;
        }
        self.press -= dt;
        let e = me.eye();
        let look = |i: &mut Input, p: V3| {
            let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
            i.yaw = math::atan2(-v[0], -v[2]);
            i.pitch = math::atan2(v[1], math::hypot(v[0], v[2]));
        };
        let seen = self.seen(g, k);
        let near = seen.iter().map(|s| s.0).fold(99.0, f32::min);
        let hunted = seen.iter().any(|s| s.2);
        if hunted {
            (self.calm, self.chased) = (g.time + 40.0, g.time);
        }
        let safe = !hunted && near > 9.0;
        // Лечится и ест стоя.
        if me.act.is_some_and(|a| a.job.auto()) && (safe || me.health.bleeding() && near > 3.5) {
            return i;
        }
        // Погоня отстала настолько, что бинт успеет лечь: останавливается, а не бежит, пока не истечёт кровью.
        let gap = |i: &Item| near > g.rules.item(*i).secs * g.rules.horde.pace.chase + 2.0;
        let patch = if self.sly && !safe { self.care(g, k, true).filter(|i| me.health.bleeding() && matches!(i, Item::Bandage | Item::Medkit | Item::Tourniquet) && gap(i)) } else { None };
        if let Some(it) = patch.or_else(|| self.care(g, k, safe)) {
            i.item = Some(it);
            if safe || patch.is_some() {
                return i;
            }
        } else if let Some(w) = self.weapon(g, k, near).filter(|w| me.weapon != Some(*w)) {
            i.item = Some(w);
        }
        // Пока тихо, дозаряжает: с пустым магазином за угол не ходят.
        if self.sly && safe && i.item.is_none() && me.act.is_none()
            && let Some((t, w)) = me.armed().and_then(|t| Some((t, g.rules.weapon(t.item)?)))
            && w.mag > 1 && (t.jammed || t.load * 3 < w.mag * 2 && w.ammo.iter().any(|a| me.has(*a) > 0)) {
                i.reload = true;
                return i;
            }
        // Сумка полна: лишнее на землю.
        if safe && i.item.is_none() && (me.room(&g.rules) - me.litres(&g.rules) < 2.0 || self.sly && me.kg(&g.rules) > g.rules.needs.load.easy) {
            i.drop = self.junk(g, k);
        }
        // Убил — измазался: пока слизь пахнет, мимо остальных идёт шагом.
        let body = g.corpse(k);
        if body.is_none() {
            self.smear = 0.0;
        }
        if self.sly && !hunted && near > 2.0 && me.slime < 5.0 && self.smear < 10.0 && let Some(b) = body {
            self.smear += dt;
            let p = g.horde.bodies[b].p;
            look(&mut i, [p[0], p[1] + 0.2, p[2]]);
            i.hold = true;
            i.crouch = true;
            return i;
        }
        let masked = self.sly && !hunted && me.slime > 3.0;
        // Через стену не дерётся: иначе бил бы её, пока за ней кто-то стоит.
        // Дерётся с одним-двумя, а от стаи бежит, пока есть куда.
        let pack = seen.iter().filter(|s| s.2 && s.0 < 7.0).count();
        let hot = self.errand.is_some_and(|e| e.hot);
        // Погоня позади, а дорога по делу свободна: быстрым шагом и бегом от неё отрываются, а не прячутся на чердак.
        let clear = self.sly
            && self.goal == Some(Goal::Errand)
            && self.path.len() > 6
            && me.stamina > 8.0
            && near > 1.8
            && self.path.iter().rev().take(16).all(|n| seen.iter().all(|s| dist(s.1, mid(g.nav.cells[*n as usize])) > 3.0 + near.min(3.0)));
        // Один отстал от своих и идёт следом: раненый бьёт и его, иначе тот не отвяжется.
        let brave = me.weapon.is_some() && (pack <= 2 && me.hp > 45.0 || self.sly && pack == 1 && near > 1.0) || hot || clear;
        if hunted && !brave && self.wait <= g.time && (self.goal != Some(Goal::Flee) || self.path.is_empty() || near < 3.0) {
            self.wait = g.time + 0.7;
            self.decide(g, k, &seen);
        }
        let cornered = self.goal != Some(Goal::Flee) || self.path.is_empty();
        if (brave || cornered) && !clear
            && let Some(foe) = seen.iter().filter(|s| s.0 < if s.2 { g.arm(k) + 0.2 } else { g.arm(k).min(1.8) } && g.c.w.sees(e, [s.1[0], s.1[1] + 1.3, s.1[2]])).min_by(|a, b| a.0.total_cmp(&b.0)) {
            look(&mut i, [foe.1[0], foe.1[1] + 1.3, foe.1[2]]);
            i.attack = me.swing <= 0.0;
            i.go = [0.0, if foe.0 < 1.4 { -1.0 } else { 0.0 }];
            return i;
        }
        let gun = me.weapon.and_then(|w| g.rules.weapon(w)).is_some_and(|w| w.gun());
        if hunted
            && gun
            && near < 14.0
            && me.armed().is_some_and(|t| t.load > 0 && !t.jammed)
            && let Some(foe) = seen.iter().filter(|s| s.2).min_by(|a, b| a.0.total_cmp(&b.0))
        {
            look(&mut i, [foe.1[0], foe.1[1] + 1.2, foe.1[2]]);
            i.attack = me.swing <= 0.0;
            return i;
        }
        // Новое решение: погоня началась, цель достигнута, застрял или пора передумать.
        let fleeing = self.goal == Some(Goal::Flee);
        let stale = match self.goal {
            None => true,
            Some(Goal::Box(_) | Goal::Water(_) | Goal::Hide) if self.fresh && self.errand.is_some_and(|e| self.fit(g, k, &e)) => true,
            Some(Goal::Flee) => self.path.is_empty() || g.time - self.since > if hunted { 6.0 } else { 12.0 },
            Some(Goal::Box(c)) => g.opened.contains(&c) || g.time - self.since > 180.0,
            Some(Goal::Water(_)) => g.time - self.since > 60.0 || (me.has(Item::Bottle) == 0 && me.water > 90.0),
            // Поручение сменилось или силы кончились.
            Some(Goal::Errand) => self.errand.is_none_or(|e| !self.fit(g, k, &e) || self.path.is_empty() && dist(me.eye(), e.at) > e.reach) || g.time - self.since > 180.0,
            Some(Goal::Hide) if near < 9.0 || self.sly && me.health.bleeding() && self.path.is_empty() => true,
            Some(Goal::Hide) => self.path.is_empty() && !self.night(g) && self.calm <= g.time && me.tired < 80.0,
        } || (hunted && !fleeing && !clear);
        // Впереди показались тела: выбрать другую дорогу.
        let blocked = !masked && !hunted && !self.path.is_empty() && self.style == Style::Careful && self.path.iter().rev().take(14).any(|n| seen.iter().any(|s| dist(s.1, mid(g.nav.cells[*n as usize])) < self.margin * 0.6));
        if (stale || blocked || self.stuck > 4.0) && self.wait <= g.time {
            if (self.stuck > 4.0 || g.time - self.since > 55.0 || blocked)
                && let Some(Goal::Box(c) | Goal::Water(c)) = self.goal
            {
                self.bad.insert(c, g.time + if blocked { 120.0 } else { 1e9 });
            }
            if self.stuck > 3.0 && self.there()
                && let Some(n) = g.nav.snap(cell(me.p)) {
                self.tried.push(n);
            }
            // Дело сделано: снова осторожничает.
            if matches!(self.goal, Some(Goal::Box(c)) if g.opened.contains(&c)) {
                self.margin = if self.style == Style::Careful { 20.0 } else { 12.0 };
            }
            self.wait = g.time + 1.0;
            self.decide(g, k, &seen);
        }
        if let Some(&n) = self.path.last() {
            let t = mid(g.nav.cells[n as usize]);
            if let Some(to) = crate::bot::rungs(g, me, g.nav.cells[n as usize]) {
                look(&mut i, to);
                // Взгляд решает, вверх или вниз; полный шаг вперёд снял бы с лестницы там, где за ней нет стены.
                i.go = [0.0, 0.12];
                // Нижняя перекладина выше пола: до неё подпрыгивает.
                i.jump = me.ground && t[1] > me.p[1];
                self.stuck += dt;
                return i;
            }
            // Сойти с лестницы боком: шаг вперёд на ней поднимает, и бот проехал бы мимо выхода.
            let (dx, dz) = (t[0] - me.p[0], t[2] - me.p[2]);
            if g.c.w.rung(cell([me.p[0], me.p[1] + 0.5, me.p[2]])) && me.p[1] >= t[1] - 0.02 && math::hypot(dx, dz) >= 0.3 && self.stuck < 2.5 {
                look(&mut i, [t[0], e[1], t[2]]);
                let next = g.nav.cells[n as usize];
                if [0, 1].iter().any(|y| g.c.w.get([next[0], next[1] + y, next[2]]) == B::Door) {
                    // Лаз закрыт дверцей: повернуться к ней и открыть.
                    i.press = self.press <= 0.0 && g.target(k).is_some_and(|t| t.1 == B::Door);
                    self.press = if i.press { 0.4 } else { self.press };
                } else if me.p[1] > t[1] + 0.15 {
                    // Ещё чуть вниз, иначе голова заденет притолоку.
                    i.go = [0.0, -0.12];
                } else {
                    i.yaw = math::atan2(-dz, dx);
                    i.go = [1.0, 0.0];
                }
                self.stuck += dt;
                return i;
            }
            look(&mut i, [t[0], e[1], t[2]]);
            if math::hypot(t[0] - me.p[0], t[2] - me.p[2]) < 0.3 {
                self.path.pop();
                self.stuck = 0.0;
            } else {
                self.stuck += dt;
            }
            i.go = [0.0, 1.0];
            // Смелый с поручением спешит, пока вокруг никого.
            let hurry = self.goal == Some(Goal::Errand) && (hot || self.style == Style::Bold && near > 30.0) && me.stamina > if me.running { 25.0 } else { 80.0 };
            // По делу от погони бежит, только пока она близко: силы ещё понадобятся.
            i.run = if self.goal == Some(Goal::Errand) && hunted { near < 10.0 } else { hunted || hurry };
            i.run &= !masked;
            // Налегке шаг быстрее погони: силы бережёт на рывок.
            if self.sly && !(hot && hunted) {
                // Оторваться можно только рывком на все силы: пока погоня видит спину, шагом от неё не уйти.
                let burst = self.goal == Some(Goal::Flee) && hunted && me.stamina > if me.running { 6.0 } else { 85.0 };
                i.run |= burst;
                i.run &= burst || near < if me.running { 7.0 } else { 4.5 } || !hunted;
                i.run &= me.stamina > if me.running { 5.0 } else { 30.0 };
            }
            i.crouch = !masked && !hunted && !hot && near < if self.style == Style::Careful { 42.0 } else { 30.0 };
            // Клетка пути не даётся: подпрыгнуть, а потом бросить эту цель.
            i.jump = self.stuck > 1.6 && self.stuck < 1.8;
            // Через низкое препятствие на пути перепрыгивает, а сидя не прыгнуть.
            if crate::player::hop(me, &g.c.w, i.yaw) {
                (i.jump, i.crouch) = (true, false);
            }
            // Дверь соседа, мимо которой поворачивает дорога, не помеха: ломать и отпирать только то, что стоит на ней самой.
            let ahead = g.target(k).filter(|t| !(t.1.locked() || matches!(t.1, B::Boards | B::Prop)) || self.path.iter().rev().take(4).any(|n| { let c = g.nav.cells[*n as usize]; (c[0], c[2]) == (t.0[0], t.0[2]) })).map(|t| t.1);
            if ahead.is_some_and(B::latched) && self.press <= 0.0 {
                i.press = true;
                self.press = 0.4;
            }
            // Дорога через окно: разбить и перелезть.
            if ahead == Some(B::Glass) && self.stuck > 0.2 {
                i.attack = me.swing <= 0.0;
            }
            i.jump |= t[1] > me.p[1] + 0.6 && self.stuck > 0.2 && ahead != Some(B::Glass);
            if ahead.is_some_and(|b| b.locked() || matches!(b, B::Boards | B::Prop)) {
                i.hold = true;
                i.go = [0.0; 2];
                // Держит, а дело не идёт: этой дорогой не пройти.
                self.stuck = if me.act.is_some() { 0.0 } else { self.stuck + dt };
            }
            return i;
        }
        match self.goal {
            Some(Goal::Box(c) | Goal::Water(c)) => {
                let water = matches!(self.goal, Some(Goal::Water(_)));
                look(&mut i, [c[0] as f32 + 0.5, c[1] as f32 + if water { 0.9 } else { 0.5 }, c[2] as f32 + 0.5]);
                i.hold = true;
                self.stuck = if me.act.is_some() { 0.0 } else { self.stuck + dt };
            }
            Some(Goal::Errand) if self.errand.is_some() => {
                let e = self.errand.expect("проверено");
                look(&mut i, e.at);
                match e.how {
                    How::Hold => i.hold = true,
                    How::Press | How::Board if self.press <= 0.0 => {
                        (i.press, i.board) = (e.how == How::Press, e.how == How::Board);
                        self.press = 0.6;
                    }
                    _ => {}
                }
                i.crouch = !hot && near < 30.0;
                self.stuck = if me.act.is_some() || e.how == How::Stay { 0.0 } else { self.stuck + dt };
            }
            Some(Goal::Hide) if !hunted => {
                // Закрыться досками, если есть, и спать.
                if me.has(Item::Boards) > 0
                    && self.press <= 0.0
                    && let Some((c, _)) = Self::door_near(g, k)
                {
                    look(&mut i, [c[0] as f32 + 0.5, c[1] as f32 + 1.0, c[2] as f32 + 0.5]);
                    i.board = g.target(k).is_some_and(|t| t.1.latched());
                    self.press = if i.board { 0.5 } else { 0.0 };
                    if i.board {
                        return i;
                    }
                }
                i.crouch = true;
                // Днём пережидает не засыпая, иначе проспит до утра.
                i.sleep = near > 8.0 && (me.tired > 60.0 || self.night(g)) && g.cannot_sleep(k).is_none();
            }
            _ => {}
        }
        i
    }
    /// Незаколоченная дверь на расстоянии руки.
    fn door_near(g: &Game, k: usize) -> Option<(Cell, B)> {
        let c = cell(g.players[k].p);
        for x in -2..=2 {
            for z in -2..=2 {
                let q = [c[0] + x, c[1], c[2] + z];
                if g.c.w.get(q) == B::Door {
                    return Some((q, B::Door));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый шаг дороги — сосед предыдущего, а первый — сосед клетки, где стоит бот: дорога не начинается через край крыши.
    #[test]
    fn trail_never_skips() {
        let g = Game::new(4);
        let near = |n: u32| g.nav.near[n as usize].into_iter().filter(|m| *m != NONE);
        for here in (0..g.nav.cells.len() as u32).step_by(g.nav.cells.len() / 40) {
            let (field, from) = Scout::around(&g, 0, here, 60, &[], 0.0);
            for to in (0..field.len() as u32).filter(|n| (1..FAR).contains(&field[*n as usize])).step_by(97) {
                let v = Scout::trail(&from, to);
                assert_eq!(v.len(), field[to as usize] as usize, "дорога до {:?} оборвалась", g.nav.cells[to as usize]);
                assert!(v.last().is_some_and(|n| near(here).any(|m| m == *n)));
                assert!(v.windows(2).all(|w| near(w[1]).any(|m| m == w[0])));
            }
        }
    }
}
