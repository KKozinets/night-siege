//! Сцены для приёмов стаи: ровная площадка, дом или ограда по чертежу, одна стая и один человек.
//! Каждый приём проверяется отдельно, рядом с тем, что стая делает без него.
use crate::*;
use citygen::Rect;

const DT: f32 = 1.0 / 20.0;
/// Угол площадки, её размер и угол дома на ней.
const X: i32 = 400;
const SIZE: i32 = 120;
const HOME: i32 = X + 45;

struct Stage {
    city: City,
    nav: Nav,
    links: Vec<u16>,
    h: Horde,
    boards: Map<Cell, f32>,
    rng: Rng,
    events: Vec<Event>,
    fx: Vec<(Fx, V3)>,
    time: f32,
    tune: Tuning,
    me: Human,
}

fn tuning() -> Tuning {
    let read = |s: &str| std::fs::read_to_string(format!("{}/../sim/data/{s}", env!("CARGO_MANIFEST_DIR"))).expect("данные улья");
    let mut t: Tuning = ron::from_str(&read("horde.ron")).expect("horde.ron");
    t.hearing = ron::from_str(&read("hearing.ron")).expect("hearing.ron");
    t
}

impl Stage {
    /// plan — этажи снизу вверх, строка — по z. «#» стена, «D» дверь, «L» запертая, «O» окно без стекла, «H» лестница, «.» пол. Крыша над всем домом, если roof.
    fn new(plan: &[&[&str]], roof: bool, crafts: Crafts) -> Self {
        let mut city = City::shared(1, citygen::Size::default());
        let mut w = World::empty();
        for x in X..X + SIZE {
            for z in X..X + SIZE {
                w.put(x, G, z, B::Asphalt);
            }
        }
        let (wide, deep) = (plan[0][0].len() as i32, plan[0].len() as i32);
        for (f, rows) in plan.iter().enumerate() {
            let y = G + 1 + f as i32 * FLOOR;
            for (z, row) in rows.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    let (x, z) = (HOME + x as i32, HOME + z as i32);
                    let (low, top) = match c {
                        '#' => (B::Brick, B::Brick),
                        'D' => (B::Door, B::Brick),
                        'L' => (B::Locked, B::Brick),
                        'O' => (B::Air, B::Brick),
                        'H' => (B::Ladder, B::Ladder),
                        _ => (B::Air, B::Air),
                    };
                    for h in 0..2 {
                        w.put(x, y + h, z, low);
                    }
                    w.put(x, y + 2, z, top);
                    if roof {
                        w.put(x, y + 3, z, if c == 'H' && f + 1 < plan.len() { B::Ladder } else { B::Concrete });
                    }
                }
            }
        }
        city.w = w;
        city.places = vec![citygen::Place { r: Rect::new(HOME, HOME, HOME + wide - 1, HOME + deep - 1), kind: if roof { citygen::Kind::Flat } else { citygen::Kind::Army }, floors: plan.len() as i32, name: "дом".into() }];
        let nav = Nav::new(&city.w);
        let start = nav.at([X + 1, G + 1, X + 1]).expect("площадка");
        let links = nav.field(start, FAR - 1);
        let mut h = Horde::default();
        h.join();
        h.crafts = crafts;
        let me = Human { p: [X as f32 + 2.5, G as f32 + 1.0, X as f32 + 2.5], eye: [0.0; 3], vis: 1.0, far: 30.0, aim: [[0.0; 3]; 2], slime: false, loud: false, steps: 0.0, gun: false, alive: true, lying: false };
        let mut s = Stage { city, nav, links, h, boards: Map::default(), rng: Rng::new(3), events: vec![], fx: vec![], time: 10.0, tune: tuning(), me };
        s.go(s.me.p);
        s
    }
    /// Клетка чертежа.
    fn at(&self, x: i32, z: i32, floor: i32) -> u32 {
        self.nav.at([HOME + x, G + 1 + floor * FLOOR, HOME + z]).unwrap_or_else(|| panic!("в клетке {x},{z} не стоят"))
    }
    fn pos(&self, n: u32) -> V3 {
        mid(self.nav.cells[n as usize])
    }
    /// Человек стоит здесь.
    fn go(&mut self, p: V3) {
        self.me.p = p;
        self.me.eye = [p[0], p[1] + 1.6, p[2]];
        self.me.aim = [[p[0], p[1] + 1.6, p[2]], [p[0], p[1] + 0.9, p[2]]];
    }
    /// Стая из n обычных тел у клетки at. Возвращает её номер.
    fn pack(&mut self, at: u32, n: usize) -> usize {
        let g = self.h.groups.len();
        let spots = yard(&self.city.w, &self.nav, at, n, 2);
        for &s in &spots {
            let mut b = Body::new(self.pos(s), g, s, &mut self.rng).of(Breed::Plain, &self.tune);
            b.pace = 1.0;
            self.h.bodies.push(b);
        }
        self.h.groups.push(Group::new(Task::Guard, "ждать".into(), spots, None, true));
        g
    }
    fn order(&mut self, g: usize, task: Task, spots: Vec<u32>, plan: Option<Plan>) {
        self.h.order(&mut self.rng, g, task, "дом".into(), spots, Some(0));
        if let Some(p) = plan {
            self.h.plan(&self.city.w, &self.nav, g, p);
        }
    }
    fn gates(&self) -> Vec<Gate> {
        gates(&self.city, &self.nav, &self.links, 0)
    }
    /// Приказ на штурм дома, как его отдаёт разум: точка на каждые четыре клетки пола.
    fn storm(&mut self, g: usize) {
        let r = self.city.places[0].r;
        let inside = |c: &Cell| r.has(c[0], c[2]) && self.city.w.get(*c) == B::Air && c[1] <= G + 1 + (self.city.places[0].floors - 1) * FLOOR && self.nav.at(*c).is_some_and(|n| self.links[n as usize] != FAR);
        let left: Vec<u32> = self.nav.cells.iter().filter(|c| inside(c)).filter(|c| c[0] % 4 == 2 && c[2] % 4 == 2).filter_map(|c| self.nav.at(*c)).collect();
        assert!(!left.is_empty(), "обыскивать нечего");
        let gates = self.gates();
        assert!(!gates.is_empty(), "входов нет");
        let up = stair(&self.nav, r, gates[0].at);
        self.order(g, Task::Search { total: left.len(), left }, gates.iter().map(|g| g.post).collect(), Some(Plan::storm(gates, up)));
    }
    fn step(&mut self) -> Vec<(usize, f32)> {
        self.time += DT;
        self.h.waves(&self.city.w, &self.nav);
        let me = [self.me];
        let mut env = Env { city: &mut self.city, nav: &self.nav, links: &self.links, boards: &mut self.boards, rng: &mut self.rng, events: &mut self.events, fx: &mut self.fx, time: self.time, tune: &self.tune };
        let hits = self.h.step(&mut env, &me, DT);
        self.h.progress(&mut self.events, &self.nav);
        hits
    }
    /// Стая гонится и знает, где человек.
    fn chase(&mut self) {
        for i in 0..self.h.bodies.len() {
            let b = &mut self.h.bodies[i];
            b.hunt(i, 0, 0.0);
            (b.aware, b.sees, b.saw) = (1.0, true, Some(self.me.p));
        }
    }
    fn sure(&mut self) {
        self.h.bodies.iter_mut().filter(|b| b.mode == Mode::Chase).for_each(|b| (b.sees, b.since) = (true, 0.0));
    }
    fn kill(&mut self, i: usize) {
        let mut env = Env { city: &mut self.city, nav: &self.nav, links: &self.links, boards: &mut self.boards, rng: &mut self.rng, events: &mut self.events, fx: &mut self.fx, time: self.time, tune: &self.tune };
        self.h.strike(i, 1000.0, false, 1.0, &mut env);
    }
    fn inside(&self, i: usize) -> bool {
        let c = cell(self.h.bodies[i].p);
        self.city.places[0].r.has(c[0], c[2])
    }
    fn living(&self) -> usize {
        self.h.bodies.iter().filter(|b| b.alive()).count()
    }
}

/// Каким проходом вошло каждое тело: номер входа и секунда.
struct Entry {
    by: Vec<Option<(usize, f32)>>,
    from: f32,
}
impl Entry {
    fn new(s: &Stage) -> Self {
        Entry { by: vec![None; s.h.bodies.len()], from: s.time }
    }
    fn watch(&mut self, s: &Stage, gates: &[Gate]) {
        for i in 0..self.by.len() {
            if self.by[i].is_none() && s.inside(i) {
                let near = |g: &Gate| dist(s.pos(g.at), s.h.bodies[i].p);
                let k = (0..gates.len()).min_by(|&a, &b| near(&gates[a]).total_cmp(&near(&gates[b]))).expect("вход");
                self.by[i] = Some((k, s.time - self.from));
            }
        }
    }
    /// Сколько тел прошло каждым входом и когда первое.
    fn sum(&self, gates: usize) -> Vec<(usize, f32)> {
        (0..gates).map(|k| {
            let mine = self.by.iter().flatten().filter(|e| e.0 == k);
            (mine.clone().count(), mine.map(|e| e.1).fold(f32::INFINITY, f32::min))
        }).collect()
    }
}

/// Дом с парадной дверью внизу чертежа (z = 0) и чёрным ходом с другой стороны; человек в большой комнате.
const HOUSE: [&str; 13] = [
    "######D#######",
    "#............#",
    "#............#",
    "###D######D###",
    "#......#.....#",
    "#......#.....#",
    "#......#.....#",
    "#......D.....#",
    "#......#.....#",
    "###D######D###",
    "#............#",
    "#............#",
    "######D#######",
];

/// Погоня за человеком в доме: без приёма все идут ближней дверью, с приёмом треть заходит с чёрного хода.
#[test]
fn chase_splits_between_two_doors() {
    let run = |crafts: Crafts| {
        let mut s = Stage::new(&[&HOUSE], true, crafts);
        s.go(s.pos(s.at(3, 6, 0)));
        let front = s.nav.at([HOME + 6, G + 1, HOME - 12]).expect("двор");
        s.pack(front, 9);
        s.chase();
        let gates = s.gates();
        let mut e = Entry::new(&s);
        let mut reach = 0;
        for _ in 0..(30.0 / DT) as usize {
            s.sure();
            s.step();
            e.watch(&s, &gates);
            reach = reach.max(s.h.bodies.iter().filter(|b| dist(b.p, s.me.p) < 3.5).count());
        }
        let front = (0..gates.len()).min_by_key(|&k| s.nav.cells[gates[k].at as usize][2]).expect("вход");
        let sum = e.sum(gates.len());
        println!("входы {:?}: {sum:?}, рядом с человеком {reach}", gates.iter().map(|g| s.nav.cells[g.at as usize]).collect::<Vec<_>>());
        (sum[front].0, sum.iter().map(|x| x.0).sum::<usize>() - sum[front].0, reach)
    };
    let (old, new) = (run(Crafts::NONE), run(Crafts::level(1)));
    assert!(old.1 <= 1, "и без приёма заходят сзади: {old:?}");
    assert!(new.1 >= 2 && new.0 >= 3, "не разделились: {new:?}");
    assert!(new.2 >= 7 && new.2 >= old.2, "толпа застряла: {old:?}, {new:?}");
}

/// Пока одни лезут сзади, у запертой двери больше шумят, чем ломают: первый входит чёрным ходом.
#[test]
fn noise_at_the_door_covers_the_back_way() {
    let mut plan = HOUSE;
    plan[0] = "######L#######";
    let run = |crafts: Crafts| {
        let mut s = Stage::new(&[&plan], true, crafts);
        s.go(s.pos(s.at(3, 6, 0)));
        let front = s.nav.at([HOME + 6, G + 1, HOME - 8]).expect("двор");
        s.pack(front, 9);
        s.chase();
        let gates = s.gates();
        let door = (0..gates.len()).min_by_key(|&k| s.nav.cells[gates[k].at as usize][2]).expect("вход");
        let mut e = Entry::new(&s);
        let mut bangs = 0;
        for _ in 0..(30.0 / DT) as usize {
            s.sure();
            s.step();
            e.watch(&s, &gates);
            bangs += s.fx.drain(..).filter(|f| f.0 == Fx::Boards).count();
        }
        let sum = e.sum(gates.len());
        println!("парадная {door}: {sum:?}, ударов в дверь {bangs}");
        (sum[door].1, (0..sum.len()).filter(|&k| k != door).map(|k| sum[k].1).fold(f32::INFINITY, f32::min), bangs)
    };
    let (_, new) = (run(Crafts::level(1)), run(Crafts::level(3)));
    assert!(new.1 < new.0, "сзади вошли не раньше: {new:?}");
    assert!(new.2 >= 3, "у двери тихо: {new:?}");
}

/// Штурм: сперва закрыты выходы, потом входят, и не через одну дверь.
#[test]
fn storm_closes_the_exits_first() {
    let run = |level: usize| {
        let mut s = Stage::new(&[&HOUSE], true, Crafts::level(level));
        // Человека нет: проверяется порядок.
        let from = s.nav.at([HOME + 6, G + 1, HOME - 20]).expect("двор");
        let g = s.pack(from, 10);
        s.storm(g);
        let gates = s.gates();
        let mut e = Entry::new(&s);
        let (mut shut, mut first, mut done) = (None, None, None);
        for _ in 0..(150.0 / DT) as usize {
            s.step();
            e.watch(&s, &gates);
            let t = s.time - e.from;
            let held = gates.iter().all(|g| s.h.bodies.iter().any(|b| dist(b.p, s.pos(g.post)) < 3.0));
            if held && shut.is_none() {
                shut = Some(t);
            }
            if first.is_none() && e.by.iter().any(|b| b.is_some()) {
                first = Some(t);
            }
            if done.is_none() && s.events.iter().any(|e| matches!(e, Event::Done { search: true, .. })) {
                done = Some(t);
                break;
            }
        }
        println!("ступень {level}: выходы закрыты {shut:?}, первый вошёл {first:?}, обыскано {done:?}, входы {:?}", e.sum(gates.len()));
        (shut, first, done, e.sum(gates.len()))
    };
    let old = run(0);
    let new = run(3);
    assert!(new.2.is_some() && old.2.is_some(), "обыск не кончился");
    assert!(new.0.expect("выходы не закрыты") <= new.1.expect("никто не вошёл"), "вошли раньше, чем закрыли выходы");
    assert!(new.3.iter().filter(|x| x.0 >= 2).count() >= 2, "вошли одной дверью: {:?}", new.3);
}

/// Обыск по порядку: пока нижний этаж не осмотрен, выше не идут, у лестницы стоит сторож, ни одна точка не пропущена и не осмотрена дважды.
#[test]
fn rooms_are_searched_floor_by_floor() {
    let mut low = HOUSE;
    low[6] = "#......#....H#";
    let run = |level: usize| {
        let mut s = Stage::new(&[&low, &low, &low], true, Crafts::level(level));
        // Выше первого этажа входных дверей нет.
        for f in 1..3 {
            for z in [0, 12] {
                (0..2).for_each(|h| s.city.w.put(HOME + 6, G + 1 + f * FLOOR + h, HOME + z, B::Brick));
            }
        }
        s.nav = Nav::new(&s.city.w);
        s.links = s.nav.field(s.nav.at([X + 1, G + 1, X + 1]).expect("двор"), FAR - 1);
        let from = s.nav.at([HOME + 6, G + 1, HOME - 10]).expect("двор");
        let g = s.pack(from, 8);
        s.storm(g);
        let total = if let Task::Search { total, .. } = s.h.groups[g].task { total } else { 0 };
        let floors: Vec<i32> = s.nav.cells.iter().map(|c| (c[1] - G - 1).div_euclid(FLOOR)).collect();
        let floor = |n: u32| floors[n as usize];
        let mut mixed = 0;
        let mut seen: Vec<u32> = vec![];
        let mut last: Vec<u32> = if let Task::Search { left, .. } = &s.h.groups[g].task { left.clone() } else { vec![] };
        let mut guard = 0;
        let mut t = 0.0;
        while !s.events.iter().any(|e| matches!(e, Event::Done { .. })) && t < 400.0 {
            s.step();
            t += DT;
            if let Task::Search { left, .. } = &s.h.groups[g].task {
                for n in last.iter().filter(|n| !left.contains(n)) {
                    mixed += usize::from(left.iter().any(|&m| floor(m) < floor(*n)));
                    seen.push(*n);
                }
                last = left.clone();
            }
            guard += usize::from(s.h.bodies.iter().any(|b| matches!(b.part, Role::Post { at, face } if b.node == at && at == face)));
        }
        let twice = seen.len() - seen.iter().collect::<std::collections::BTreeSet<_>>().len();
        println!("ступень {level}: точек {total}, осмотрено {}, дважды {twice}, не по порядку {mixed}, за {t:.0} с, сторож у лестницы {:.0} с", seen.len(), guard as f32 * DT);
        (total, seen.len(), twice, mixed, guard)
    };
    run(0);
    let new = run(1);
    assert_eq!((new.0, new.2, new.3), (new.1, 0, 0), "точек, дважды, не по порядку");
    assert!(new.4 > 100, "у лестницы никого");
}

/// Засада: пока человек на пороге, тихо и никого не видно; зашёл вглубь — бросаются все. Перед этим слышно, что в доме кто-то есть.
#[test]
fn ambush_waits_until_the_human_is_deep_inside() {
    let mut s = Stage::new(&[&HOUSE], true, Crafts::level(2));
    let gates = s.gates();
    let doors: Vec<u32> = gates.iter().map(|g| g.at).collect();
    let from = s.at(6, 1, 0);
    let g = s.pack(from, 7);
    let spots = lurk(&s.city.w, &s.nav, s.at(6, 4, 0), &doors, 24);
    s.order(g, Task::Ambush, spots, Some(Plan::Lurk { watch: doors[0] }));
    for _ in 0..(30.0 / DT) as usize {
        s.step();
    }
    // Со всех порогов: кого видно.
    let shown: usize = doors.iter().map(|&d| {
        let e = [s.pos(d)[0], s.pos(d)[1] + 1.6, s.pos(d)[2]];
        s.h.bodies.iter().filter(|b| s.city.w.sees(e, [b.p[0], b.p[1] + 1.5, b.p[2]])).count()
    }).sum();
    // Человек стоит за порогом парадной двери, потом заходит.
    s.go(s.pos(s.at(6, 1, 0)));
    s.fx.clear();
    let mut early = 0;
    for _ in 0..(25.0 / DT) as usize {
        s.step();
        early = early.max(s.h.hunted());
    }
    let steps = s.fx.iter().filter(|f| f.0 == Fx::Step).count();
    s.go(s.pos(s.at(4, 5, 0)));
    let mut t = 0.0;
    while s.h.hunted() < 5 && t < 15.0 {
        s.step();
        t += DT;
    }
    println!("с порогов видно {shown}, бросились рано {early}, шагов слышно {steps}, внутри бросились {} за {t:.1} с", s.h.hunted());
    assert_eq!((shown, early), (0, 0), "засаду видно или она бросилась рано");
    assert!((1..=5).contains(&steps), "примет {steps}");
    assert!(s.h.hunted() >= 5 && t < 6.0, "не бросились");
}

/// Свет гасят раньше, чем хватают человека, и тяжёлый делает это первым.
#[test]
fn lamps_go_first() {
    let run = |level: usize| {
        let mut s = Stage::new(&[&["###", "#.#", "###"]], true, Crafts::level(level));
        let at = [X + 60, G + 1, X + 20];
        s.city.w.put(at[0], at[1], at[2], B::Metal);
        s.nav = Nav::new(&s.city.w);
        s.go([X as f32 + 60.5, G as f32 + 1.0, X as f32 + 14.5]);
        s.h.light_up(&s.nav, &s.links, at, 4.0);
        let from = s.nav.at([X + 60, G + 1, X + 38]).expect("двор");
        s.pack(from, 8);
        s.h.bodies[7].breed = Breed::Heavy;
        s.chase();
        let (mut dark, mut bitten) = (None, None);
        for _ in 0..(30.0 / DT) as usize {
            s.sure();
            let hit = !s.step().is_empty();
            if hit && bitten.is_none() {
                bitten = Some(s.time - 10.0);
            }
            if s.h.lamps.is_empty() && dark.is_none() {
                dark = Some(s.time - 10.0);
            }
        }
        println!("ступень {level}: темно через {dark:?}, человека достали через {bitten:?}");
        (dark, bitten)
    };
    assert!(run(3).0.is_none(), "без приёма свет не трогают");
    let new = run(4);
    assert!(new.0.expect("свет горит") < 20.0 && new.1.is_some(), "{new:?}");
}

/// Стаю перебивают, а она человека не достаёт: отходит с глаз, приходит в себя и возвращается.
#[test]
fn losing_pack_pulls_back_and_returns() {
    let run = |level: usize| {
        let mut s = Stage::new(&[&HOUSE], true, Crafts::level(level));
        // Человек на улице, за домом есть где укрыться.
        s.go([HOME as f32 + 6.5, G as f32 + 1.0, HOME as f32 - 10.5]);
        let from = s.nav.at([HOME + 6, G + 1, HOME - 22]).expect("двор");
        s.pack(from, 8);
        s.chase();
        for i in 0..4 {
            for _ in 0..20 {
                s.sure();
                s.step();
            }
            s.kill(i);
        }
        let (mut far, mut hidden, mut back) = (0.0f32, false, None);
        let from = s.time;
        for _ in 0..(110.0 / DT) as usize {
            s.step();
            let near = s.h.bodies.iter().filter(|b| b.alive()).map(|b| dist(b.p, s.me.p)).fold(f32::INFINITY, f32::min);
            far = far.max(near);
            hidden |= near > 12.0 && s.h.bodies.iter().filter(|b| b.alive()).all(|b| !s.city.w.sees(s.me.eye, [b.p[0], b.p[1] + 1.5, b.p[2]]));
            if hidden && near < 5.0 && back.is_none() {
                back = Some(s.time - from);
            }
        }
        let fled = s.events.iter().filter(|e| matches!(e, Event::Fled { .. })).count();
        println!("ступень {level}: отошли на {far:.0}, скрылись {hidden}, вернулись через {back:?}, вестей {fled}, живы {}", s.living());
        (hidden, back, fled)
    };
    assert_eq!(run(3).2, 0);
    let new = run(4);
    assert!(new.0 && new.2 == 1, "не отошли: {new:?}");
    assert!((30.0..90.0).contains(&new.1.expect("не вернулись")), "{new:?}");
}

/// Ложный уход: обыскав дом, стая уходит на виду, двое остаются и молчат. Человек входит, они его находят, и остальные возвращаются.
#[test]
fn feint_leaves_two_and_brings_the_rest_back() {
    let mut s = Stage::new(&[&HOUSE], true, Crafts::level(5));
    let gates = s.gates();
    let front = s.nav.at([HOME + 6, G + 1, HOME - 10]).expect("двор");
    let g = s.pack(front, 9);
    s.storm(g);
    let mut t = 0.0;
    while !s.events.iter().any(|e| matches!(e, Event::Done { .. })) && t < 200.0 {
        s.step();
        t += DT;
    }
    s.step();
    // Разум отсылает стаю дальше.
    let away = s.nav.at([HOME + 6, G + 1, HOME - 40]).expect("двор");
    s.h.order(&mut s.rng, g, Task::Go, "дальше".into(), around(&s.nav, away, 24, 3), None);
    for _ in 0..(45.0 / DT) as usize {
        s.step();
    }
    let left = (0..9).filter(|&i| s.inside(i)).count();
    let gone = (0..9).filter(|&i| dist(s.h.bodies[i].p, s.pos(gates[0].at)) > 25.0).count();
    let quiet = (0..9).filter(|&i| s.h.silent(i)).count();
    s.go(s.pos(s.at(4, 5, 0)));
    let mut t = 0.0;
    let near = |s: &Stage| s.h.bodies.iter().filter(|b| dist(b.p, s.me.p) < 14.0).count();
    while near(&s) < 7 && t < 60.0 {
        s.step();
        t += DT;
    }
    println!("ждут в доме {left} (молча {quiet}), ушли {gone}; вернулись: рядом {} через {t:.0} с", near(&s));
    assert!((2..=3).contains(&left) && gone >= 6 && quiet == left, "ушли не так");
    assert!(near(&s) >= 7, "остальные не вернулись");
}

/// Загон: пока человек идёт куда надо, стая держится поодаль; остановился или дошёл — нападает.
#[test]
fn drive_pushes_towards_the_trap() {
    let run = |level: usize, walks: bool| {
        let mut s = Stage::new(&[&["###", "#.#", "###"]], true, Crafts::level(level));
        let to = s.nav.at([X + 110, G + 1, X + 20]).expect("двор");
        s.go([X as f32 + 30.5, G as f32 + 1.0, X as f32 + 20.5]);
        let from = s.nav.at([X + 14, G + 1, X + 20]).expect("двор");
        // Впереди ждёт другая стая: гнать к ней погоня решает сама.
        let trap = s.pack(to, 3);
        let spots = around(&s.nav, to, 12, 2);
        s.h.order(&mut s.rng, trap, Task::Ambush, "ждать".into(), spots, None);
        s.h.groups[trap].arrived = true;
        s.pack(from, 8);
        s.chase();
        for b in s.h.bodies.iter_mut().filter(|b| b.group == trap) {
            (b.mode, b.target, b.sees, b.aware) = (Mode::Duty, None, false, 0.0);
        }
        let (mut least, mut bitten) = (f32::INFINITY, None);
        for _ in 0..(45.0 / DT) as usize {
            s.sure();
            if !s.step().is_empty() && bitten.is_none() {
                bitten = Some(s.me.p[0] - X as f32);
            }
            // Идёт медленнее тел: догнать его легко.
            if walks && s.me.p[0] < X as f32 + 108.0 {
                s.go([s.me.p[0] + 2.0 * DT, s.me.p[1], s.me.p[2]]);
            }
            if s.me.p[0] < X as f32 + 95.0 {
                least = least.min(s.h.bodies.iter().filter(|b| b.group != trap).map(|b| dist(b.p, s.me.p)).fold(f32::INFINITY, f32::min));
            }
        }
        println!("ступень {level}, идёт {walks}: ближе всего по дороге {least:.1}, достали на клетке {bitten:?} из 110");
        (least, bitten)
    };
    let old = run(4, true);
    assert!(old.0 < 2.5, "без приёма догоняют сразу: {old:?}");
    let new = run(5, true);
    assert!(new.0 > 3.5, "подошли раньше времени: {new:?}");
    assert!(new.1.expect("у места не напали") > 90.0, "{new:?}");
    assert!(run(5, false).1.is_some(), "стоящего не тронули");
}

/// Часть за оградой: ворота, калитка и пролом. Две стаи закрывают проходы, заходят с разных сторон и обходят двор и дом внутри.
#[test]
fn fenced_base_is_stormed_from_several_sides() {
    let mut rows: Vec<String> = (0..40).map(|z| if z == 0 || z == 39 { "#".repeat(50) } else { format!("#{}#", ".".repeat(48)) }).collect();
    let cut = |rows: &mut Vec<String>, z: usize, x: usize, s: &str| rows[z].replace_range(x..x + s.len(), s);
    cut(&mut rows, 0, 23, "....");
    cut(&mut rows, 39, 38, "...");
    cut(&mut rows, 28, 0, "D");
    // Штаб внутри: две двери.
    for z in 10..19 {
        cut(&mut rows, z, 8, if z == 10 || z == 18 { "#######D######" } else { "#............#" });
    }
    let plan: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let run = |level: usize, seen: bool| {
        let mut s = Stage::new(&[&plan], false, Crafts::level(level));
        for x in 8..22 {
            for z in 10..19 {
                s.city.w.put(HOME + x, G + 4, HOME + z, B::Concrete);
            }
        }
        s.go(if seen { s.pos(s.at(30, 20, 0)) } else { s.me.p });
        let gates = s.gates();
        assert_eq!(gates.len(), 3, "проходы: {:?}", gates.iter().map(|g| s.nav.cells[g.at as usize]).collect::<Vec<_>>());
        // Ближе, чем видно в погоне (36 клеток): иначе она с первых шагов теряет человека и просто идёт искать.
        for x in [18, 30] {
            let from = s.nav.at([HOME + x, G + 1, HOME - 10]).expect("дорога");
            let g = s.pack(from, 10);
            s.storm(g);
        }
        if seen {
            s.chase();
        }
        let mut e = Entry::new(&s);
        let mut done = 0;
        let mut t = 0.0;
        while t < 200.0 && done < 2 && !(seen && e.by.iter().all(|b| b.is_some())) {
            if seen {
                s.sure();
            }
            s.step();
            t += DT;
            e.watch(&s, &gates);
            done = s.events.iter().filter(|e| matches!(e, Event::Done { .. })).count();
        }
        println!("ступень {level}, человек виден {seen}: проходы {:?}, обыскали {done} стаи за {t:.0} с", e.sum(3));
        (e.sum(3), done)
    };
    run(0, false);
    let calm = run(3, false);
    assert_eq!(calm.1, 2, "обыск части не кончился");
    assert!(calm.0.iter().filter(|x| x.0 >= 2).count() >= 2, "вошли одним проходом: {:?}", calm.0);
    run(0, true);
    let hot = run(3, true);
    assert!(hot.0.iter().filter(|x| x.0 >= 2).count() >= 2, "погоня идёт одним проходом: {:?}", hot.0);
}

/// Спящий рядом с засадой ни в чём не участвует: не просыпается, когда стая бросается, и роли ему не дают.
#[test]
fn sleepers_stay_out_of_it() {
    let mut s = Stage::new(&[&HOUSE], true, Crafts::ALL);
    let gates = s.gates();
    let doors: Vec<u32> = gates.iter().map(|g| g.at).collect();
    let from = s.at(6, 1, 0);
    let g = s.pack(from, 7);
    // Один из стаи спит: так бывает, пока тело не разошлось с соседями по дому.
    let n = s.at(10, 6, 0);
    let mut b = Body::new(s.pos(n), g, n, &mut s.rng).of(Breed::Plain, &s.tune);
    b.asleep = true;
    s.h.bodies.push(b);
    assert_eq!((s.h.count(g), s.h.felt(g)), (8, 7), "спящего числят в стае");
    s.storm(g);
    assert!(s.h.bodies[7].part == Role::Free, "спящий получил дело");
    let spots = lurk(&s.city.w, &s.nav, s.at(6, 4, 0), &doors, 24);
    s.order(g, Task::Ambush, spots, Some(Plan::Lurk { watch: doors[0] }));
    for _ in 0..(20.0 / DT) as usize {
        s.step();
    }
    s.go(s.pos(s.at(4, 5, 0)));
    let mut t = 0.0;
    while s.h.hunted() < 5 && t < 15.0 {
        s.step();
        t += DT;
    }
    assert!(s.h.hunted() >= 5 && s.h.bodies[7].asleep && s.h.bodies[7].mode == Mode::Duty, "бросились {}, спящий {:?}", s.h.hunted(), s.h.bodies[7].mode);
}

/// Приступом к самолёту командует разум: проигрывая, стая не отходит, а свет рвёт и тот, кто этому не учился.
#[test]
fn rush_has_no_way_back() {
    let run = |rush: bool| {
        let mut s = Stage::new(&[&["###", "#.#", "###"]], true, if rush { Crafts::NONE } else { Crafts::level(4) });
        s.h.rush = rush;
        let at = [X + 60, G + 1, X + 20];
        s.city.w.put(at[0], at[1], at[2], B::Metal);
        s.nav = Nav::new(&s.city.w);
        s.go([X as f32 + 60.5, G as f32 + 1.0, X as f32 + 17.5]);
        s.h.light_up(&s.nav, &s.links, at, 4.0);
        s.pack(s.nav.at([X + 60, G + 1, X + 24]).expect("двор"), 6);
        s.chase();
        for _ in 0..(12.0 / DT) as usize {
            s.sure();
            s.step();
        }
        s.h.lamps.is_empty()
    };
    assert!(run(true) && run(false));
    let mut s = Stage::new(&[&HOUSE], true, Crafts::ALL);
    s.h.rush = true;
    s.go([HOME as f32 + 6.5, G as f32 + 1.0, HOME as f32 - 10.5]);
    s.pack(s.nav.at([HOME + 6, G + 1, HOME - 22]).expect("двор"), 8);
    s.chase();
    for i in 0..4 {
        for _ in 0..20 {
            s.sure();
            s.step();
        }
        s.kill(i);
    }
    for _ in 0..(20.0 / DT) as usize {
        s.sure();
        s.step();
    }
    assert!(!s.events.iter().any(|e| matches!(e, Event::Fled { .. })), "отошли, пока мотор греется");
}

/// Дороги в глухую коробку нет. Её ищет одно тело, а не каждый из толпы заново, и после пролома ищут сразу.
#[test]
fn hopeless_way_is_sought_once() {
    let mut s = Stage::new(&[&["#####", "#...#", "#...#", "#...#", "#####"]], true, Crafts::NONE);
    let (at, from) = (s.at(2, 2, 0), s.at(2, -6, 0));
    // Граф не знает, что внутрь не войти: так бывает у места, отрезанного уже в партии.
    s.links.fill(1);
    s.pack(from, 10);
    let (mut sought, mut was) = (0, 0);
    for _ in 0..(10.0 / DT) as usize {
        for b in &mut s.h.bodies {
            (b.want, b.path) = (Some(at), vec![]);
        }
        s.step();
        sought += s.h.vain.len().saturating_sub(was);
        was = s.h.vain.len();
    }
    assert!((1..=3).contains(&sought), "дорогу искали {sought} раз");
    s.h.new_paths();
    assert!(s.h.vain.is_empty(), "после пролома помнят старое");
}
