//! Сюжет «Самолёт» по сети: список, метки, вещи и этап у всех одни и те же, что бы ни случилось с одним из людей.
//! Людей ставит на место сервер, а всё остальное они делают сами, вводом через настоящий протокол.
use super::*;
use citygen::Need;
use sim::{Job, Stage, StoryView, item_of};

const NAMES: [&str; 4] = ["Аня", "Боря", "Вера", "Глеб"];
/// Задержка и потери, при которых ещё играют.
const BAD: Faults = Faults { loss: 0.05, twice: 0.05, lag: Duration::from_millis(60), jitter: Duration::from_millis(40) };

/// Партия на n человек без зомби: проверяем сеть, а не бой. `cut[k]` обрывает связь.
pub(super) struct Party {
    pub(super) inside: Inside,
    pub(super) cs: Vec<Client>,
    pub(super) cut: Vec<Arc<AtomicBool>>,
    s: Server,
}
pub(super) fn party(name: &str, seed: u64, n: usize, faults: Option<Faults>) -> Party {
    let inside = Inside::default();
    let s = Server::start(inside.hosting(name, seed)).unwrap();
    let cut: Vec<Arc<AtomicBool>> = (0..n).map(|_| Arc::default()).collect();
    let mut cs: Vec<Client> = (0..n)
        .map(|k| {
            let wire = match faults {
                Some(f) => Box::new(Noisy::new(udp(), f, seed + k as u64)),
                None => udp(),
            };
            Client::over(Box::new(Cut(wire, cut[k].clone())), local(&s), NAMES[k], Rules::standard(), None)
        })
        .collect();
    begin(&mut cs);
    // Дальше номер клиента, его обрыва и человека совпадают.
    let mut all: Vec<_> = cs.into_iter().zip(cut).collect();
    all.sort_by_key(|(c, _)| c.view().k);
    let (cs, cut) = all.into_iter().unzip();
    inside.ask(|g| g.horde.bodies.clear());
    Party { inside, cs, cut, s }
}

/// Правда сервера: сводка, вещи на земле и сумки.
type Truth = (Option<StoryView>, Vec<(Item, Cell, u32)>, Vec<[u32; 3]>);
const RELICS: [Item; 3] = [Item::Magneto, Item::Battery, Item::Fuel];
fn truth(g: &Game) -> Truth {
    let mut drops: Vec<_> = g.drops.iter().filter(|d| RELICS.contains(&d.item) || d.item == Item::Boards).map(|d| (d.item, cell(d.p), d.n)).collect();
    drops.sort_by_key(|d| (d.0 as u32, d.1));
    (g.story_view(), drops, g.players.iter().map(|p| RELICS.map(|i| p.has(i))).collect())
}
/// Всё, что показано этому человеку, совпадает с сервером: список, метки, этап, вещи на земле, его сумка и чужие.
fn agrees(c: &Client, t: &Truth) -> Result<(), String> {
    let v = c.view();
    let mut drops: Vec<_> = v.drops.iter().filter(|d| RELICS.contains(&d.item) || d.item == Item::Boards).map(|d| (d.item, cell(d.p), d.n)).collect();
    drops.sort_by_key(|d| (d.0 as u32, d.1));
    if v.story != t.0 {
        return Err(format!("сводка у {}: {:?} вместо {:?}", v.k, v.story, t.0));
    }
    if drops != t.1 {
        return Err(format!("вещи на земле у {}: {drops:?} вместо {:?}", v.k, t.1));
    }
    let mine = RELICS.map(|i| v.me.has(i));
    if mine != t.2[v.k] {
        return Err(format!("сумка у {}: {mine:?} вместо {:?}", v.k, t.2[v.k]));
    }
    Ok(())
}

impl Party {
    /// Ждёт, пока у каждого на связи всё станет как на сервере.
    fn same(&mut self, what: &str) -> Truth {
        let t0 = Instant::now();
        loop {
            spin(&mut self.cs, 0.3, still, |_| false);
            let t = self.inside.ask(|g| truth(g));
            spin(&mut self.cs, 0.3, still, |_| false);
            let bad: Vec<String> = self.cs.iter().filter(|c| c.phase() == Phase::Playing).filter_map(|c| agrees(c, &t).err()).collect();
            // Пока ждали, на сервере могло что-то сдвинуться само, например прогрев: сверяем с двумя ближними минутами.
            if bad.is_empty() {
                return t;
            }
            assert!(t0.elapsed().as_secs_f32() < 30.0, "{what}: {bad:#?}");
        }
    }
    /// Ставит людей и поворачивает к делу: возвращает взгляд каждого.
    pub(super) fn stand(&mut self, at: Vec<V3>) -> Vec<Input> {
        let n = at.len();
        let looks = self.inside.ask(move |g| {
            (0..n)
                .map(|k| {
                    let (p, look) = spot(g, at[k], k);
                    g.players[k].p = p;
                    g.players[k].vy = 0.0;
                    look
                })
                .collect::<Vec<Input>>()
        });
        let all = looks.clone();
        spin(&mut self.cs, 1.0, |k| all.get(k).copied().unwrap_or_default(), |_| false);
        looks
    }
    /// Все нажимают в одном кадре, один раз.
    fn press(&mut self, looks: &[Input]) {
        for (k, c) in self.cs.iter_mut().enumerate() {
            c.poll(0.01, &Input { press: k < looks.len(), ..looks.get(k).copied().unwrap_or_default() });
        }
        let all = looks.to_vec();
        spin(&mut self.cs, 1.2, |k| all.get(k).copied().unwrap_or_default(), |_| false);
    }
    /// Держат E, пока не выполнится условие на сервере.
    fn hold(&mut self, looks: &[Input], secs: f32, what: &str, done: fn(&Game) -> bool) {
        let all: Vec<Input> = looks.iter().map(|i| Input { hold: true, ..*i }).collect();
        let t0 = Instant::now();
        while !self.inside.ask(move |g| done(g)) {
            assert!(t0.elapsed().as_secs_f32() < secs, "{what}: не дождались, {:?}", self.inside.ask(|g| g.players.iter().map(|p| (p.p, p.act)).collect::<Vec<_>>()));
            spin(&mut self.cs, 0.2, |k| all.get(k).copied().unwrap_or_default(), |_| false);
        }
    }
}

/// Откуда человек k дотянется до этой точки, и куда ему смотреть. Разные люди встают в разные места.
fn spot(g: &Game, at: V3, k: usize) -> (V3, Input) {
    let c = cell(at);
    let solid = g.c.w.get(c).solid();
    let look = |p: V3| {
        let v = [at[0] - p[0], at[1] - p[1] - 1.62, at[2] - p[2]];
        Input { yaw: math::atan2(-v[0], -v[2]), pitch: math::atan2(v[1], math::hypot(v[0], v[2])), ..Default::default() }
    };
    let mut all = vec![];
    for x in -2..=2i32 {
        for z in -2..=2i32 {
            let q = [c[0] + x, c[1], c[2] + z];
            let p = mid(q);
            let eye = [p[0], p[1] + 1.62, p[2]];
            if (x, z) == (0, 0) || g.nav.at(q).is_none() || dist(eye, at) > 2.8 {
                continue;
            }
            let d = dist(eye, at);
            let v = std::array::from_fn(|i| (at[i] - eye[i]) / d);
            if g.c.w.ray(eye, v, d, |b| !b.clear()).is_none_or(|h| h.2 > d - if solid { 1.2 } else { 0.4 }) {
                all.push((x * x + z * z, p));
            }
        }
    }
    all.sort_by_key(|a| a.0);
    assert!(!all.is_empty(), "к {at:?} не встать: {:?}", (-2..=2).map(|z| (-2..=2).map(|x| (g.c.w.get([c[0] + x, c[1], c[2] + z]), g.nav.at([c[0] + x, c[1], c[2] + z]).is_some())).collect::<Vec<_>>()).collect::<Vec<_>>());
    let p = all[k % all.len()].1;
    (p, look(p))
}
fn low(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32 + 0.15, c[2] as f32 + 0.5]
}
fn block(c: Cell) -> V3 {
    [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5]
}
/// Точки на борту самолёта с разных сторон.
pub(super) fn hull(g: &Game, n: usize) -> Vec<V3> {
    let open: Vec<Cell> = g.c.field.hull.iter().filter(|c| c[1] == G + 1 && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| g.nav.at([c[0] + x, c[1], c[2] + z]).is_some())).copied().collect();
    (0..n).map(|k| block(open[(k * open.len() / n + open.len() / 9) % open.len()])).collect()
}
fn give(p: &mut sim::Player, i: Item, n: u32) {
    p.put(i, n, None);
}

/// Письмо есть у каждого с первой секунды. Записку, которую в одном ящике ищут сразу четверо, получают все и по одной.
fn one_note_for_all(faults: Option<Faults>) {
    let mut p = party("записка", 1, 4, faults);
    let letter = p.inside.ask(|g| g.c.field.letter.clone());
    wait(&mut p.cs, "письмо у каждого", |cs| cs.iter().all(|c| c.view().me.journal.iter().filter(|j| j.0 == letter).count() == 1));
    // Ящик с запиской, вокруг которого хватит места четверым.
    let (at, note) = p.inside.ask(|g| {
        let room = |c: &Cell| [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)].iter().filter(|(x, z)| g.nav.at([c[0] + x, c[1], c[2] + z]).is_some()).count();
        let c = g.c.notes.keys().copied().filter(|c| !g.opened.contains(c) && room(c) >= 3).min().unwrap();
        (c, g.c.notes[&c].0.clone())
    });
    let looks = p.stand(vec![block(at); 4]);
    p.hold(&looks, 30.0, "обыскивают", |g| g.players[0].journal.len() > 1);
    let want = note.clone();
    wait(&mut p.cs, "записка у всех", |cs| cs.iter().all(|c| c.view().me.journal.iter().any(|j| j.0 == want)));
    p.hold(&looks, 5.0, "ещё подержали", |_| true);
    spin(&mut p.cs, 1.0, still, |_| false);
    for c in &p.cs {
        assert_eq!(c.view().me.journal.iter().filter(|j| j.0 == note).count(), 1, "записка у {} один раз", c.view().k);
    }
    p.same("после записки");
}
#[test]
fn story_note_is_read_by_all() {
    one_note_for_all(None);
}
#[test]
fn story_note_on_bad_network() {
    one_note_for_all(Some(BAD));
}

/// Четверо берут четыре разные вещи в одном кадре, несут и вместе ставят их в самолёт; потом каждый убирает свой хлам.
fn different_things_at_once(faults: Option<Faults>) {
    let mut p = party("разные вещи", 3, 4, faults);
    let before = p.same("начало");
    assert_eq!(before.0.as_ref().unwrap().stage, Stage::Gather);
    // Магнето, аккумулятор и две канистры из разных мест.
    let at: Vec<Cell> = p.inside.ask(|g| {
        let r = &g.c.field.relics;
        let one = |n: Need| r.iter().find(|r| r.need == n).unwrap().at;
        let fuel: Vec<Cell> = r.iter().filter(|r| r.need == Need::Fuel).map(|r| r.at).collect();
        vec![one(Need::Magneto), one(Need::Battery), fuel[0], fuel[1]]
    });
    let looks = p.stand(at.iter().map(|c| low(*c)).collect());
    p.press(&looks);
    let t = p.same("взяли");
    assert_eq!(t.2, [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, 1]], "каждый взял своё");
    let v = t.0.unwrap();
    assert!(at.iter().all(|c| v.marks.iter().all(|m| m.1 != *c)), "взятое пропало с карты у всех: {:?}", v.marks);

    // Ещё по канистре у двоих: вместе на одну больше, чем нужно.
    p.inside.ask(|g| g.players.iter_mut().filter(|m| m.has(Item::Fuel) > 0).for_each(|m| give(m, Item::Fuel, 1)));
    let sides = p.inside.ask(|g| hull(g, 4));
    let looks = p.stand(sides);
    p.press(&looks);
    let t = p.same("поставили");
    let v = t.0.unwrap();
    assert_eq!(v.needs.iter().map(|n| (n.1, n.2)).collect::<Vec<_>>(), [(1, 1), (1, 1), (3, 3)]);
    assert_eq!(v.stage, Stage::Clear);
    assert!(v.marks.is_empty(), "лишние метки пропали");
    assert_eq!(t.2.iter().map(|b| b[2]).sum::<u32>(), 1, "лишняя канистра осталась у того, кто её принёс");

    // Каждый у своей вещи на полосе.
    let junk: Vec<V3> = p.inside.ask(|g| g.c.field.junk.iter().take(4).map(|j| block([j.r.x0, G + 1, j.r.z0])).collect());
    let looks = p.stand(junk);
    p.hold(&looks, 40.0, "убирают", |g| g.story.cleared[..4].iter().all(|c| *c));
    let v = p.same("убрали").0.unwrap();
    assert_eq!(v.cleared.iter().filter(|c| **c).count(), 4, "убрано ровно то, что убирали");
    wait(&mut p.cs, "миры одинаковы", |cs| same_worlds(cs));
}
#[test]
fn story_things_taken_at_once() {
    different_things_at_once(None);
}
#[test]
fn story_things_on_bad_network() {
    different_things_at_once(Some(BAD));
}

/// Двое тянутся к одной вещи в одном кадре: она достаётся одному, а не двум и не никому. Хлам вдвоём убирается один раз,
/// ящик досок и мотор тоже.
#[test]
fn story_same_thing_same_tick() {
    let mut p = party("одна на двоих", 3, 2, None);
    p.inside.ask(|g| {
        g.players[1].strip();
        g.players[1].put(Item::Can, 3, None);
    });
    let at = p.inside.ask(|g| g.c.field.relics.iter().find(|r| r.need == Need::Magneto).unwrap().at);
    let looks = p.stand(vec![low(at); 2]);
    p.press(&looks);
    let t = p.same("взяли одну");
    assert_eq!(t.2[0][0] + t.2[1][0], 1, "магнето у одного: {:?}", t.2);

    // Оба принесли по магнето и по две канистры и ставят в одном кадре: лишнее остаётся у людей.
    p.inside.ask(|g| {
        for m in &mut g.players {
            m.put(Item::Magneto, 1 - m.has(Item::Magneto), None);
            give(m, Item::Fuel, 2);
            give(m, Item::Battery, 1);
        }
    });
    let sides = p.inside.ask(|g| hull(g, 2));
    let looks = p.stand(sides);
    for _ in 0..4 {
        p.press(&looks);
    }
    let t = p.same("поставили");
    assert_eq!(t.0.as_ref().unwrap().needs.iter().map(|n| n.1).collect::<Vec<_>>(), [1, 1, 3], "лишнего в самолёте нет");
    assert_eq!([0, 1, 2].map(|i| t.2[0][i] + t.2[1][i]), [1, 1, 1], "и ничего не пропало");

    // Одна и та же вещь на полосе, потом один и тот же мотор.
    let junk = p.inside.ask(|g| block([g.c.field.junk[0].r.x0, G + 1, g.c.field.junk[0].r.z0]));
    let looks = p.stand(vec![junk; 2]);
    p.hold(&looks, 30.0, "вдвоём одно", |g| g.story.cleared[0]);
    assert_eq!(p.same("убрали").0.unwrap().litter(), p.inside.ask(|g| g.c.field.junk.len()) - 1);
    p.inside.ask(clear_strip);
    let sides = p.inside.ask(|g| hull(g, 2));
    let looks = p.stand(sides);
    p.hold(&looks, 20.0, "запуск вдвоём", |g| g.story.motor);
    wait(&mut p.cs, "мотор слышат оба", |cs| cs.iter().all(|c| c.view().story.as_ref().is_some_and(|s| s.motor && s.stage == Stage::Siege)));
}
/// Полоса убрана так же, как руками.
pub(super) fn clear_strip(g: &mut Game) {
    for i in 0..g.c.field.junk.len() {
        let r = g.c.field.junk[i].r;
        g.story.cleared[i] = true;
        (r.x0..=r.x1).for_each(|x| (r.z0..=r.z1).for_each(|z| g.c.w.set([x, G + 1, z], B::Air)));
    }
}

/// Носитель погиб, вышел или потерял связь: нужная вещь лежит там, где он стоял, метка на карте у остальных это показывает,
/// и другой её подбирает. Вернувшийся видит весь ход сюжета и второй вещи не получает.
#[test]
fn story_carrier_dies_leaves_or_drops() {
    let mut p = party("носители", 4, 4, None);
    let start = p.inside.ask(|g| {
        for (k, i, n) in [(1, Item::Magneto, 1), (2, Item::Battery, 1), (3, Item::Fuel, 2)] {
            g.drops.retain(|d| d.item != i);
            give(&mut g.players[k], i, n);
        }
        mid(g.c.start)
    });
    p.same("раздали");
    // Погиб: лежит, время вышло.
    p.inside.ask(|g| g.harm(1, 1000.0, sim::Cause::Thirst));
    wait(&mut p.cs, "Боря упал", |cs| cs[1].view().me.fallen.is_some());
    p.inside.ask(|g| g.players[1].fallen = Some(0.05));
    wait(&mut p.cs, "Боря выбыл", |cs| cs[1].view().me.down);
    let t = p.same("погиб");
    let marked = |t: &Truth, n: Need| t.0.as_ref().unwrap().marks.iter().filter(|m| m.0 == n).copied().collect::<Vec<_>>();
    assert_eq!(marked(&t, Need::Magneto).len(), 1, "магнето погибшего на карте");
    assert_eq!(t.2[1], [0, 0, 0], "у погибшего ничего нет");
    // Связь пропала.
    p.cut[2].store(true, Ordering::Relaxed);
    wait(&mut p.cs, "обрыв замечен", |cs| cs[2].phase() == Phase::Returning && cs[0].view().others.iter().any(|o| o.k == 2 && !o.here));
    let t = p.same("обрыв");
    assert_eq!(marked(&t, Need::Battery).len(), 1, "аккумулятор пропавшего на карте");
    // Вышел сам.
    drop(p.cs.pop());
    wait(&mut p.cs, "Глеб ушёл", |cs| cs[0].view().others.iter().any(|o| o.k == 3 && !o.here));
    let t = p.same("вышел");
    assert_eq!(marked(&t, Need::Fuel).len(), 1, "канистры ушедшего на карте одной меткой");
    // Аня собирает всё, что они оставили.
    for n in [Need::Magneto, Need::Battery, Need::Fuel] {
        let at = marked(&t, n)[0].1;
        assert!(dist(mid(at), start) < 40.0, "{n:?} лежит там, где стоял носитель: {at:?}");
        // Рядом лежит и остальное из сумки погибшего: под рукой может оказаться сначала оно.
        for _ in 0..12 {
            if p.inside.ask(move |g| g.players[0].has(item_of(n))) > 0 {
                break;
            }
            let p0 = p.inside.ask(move |g| g.drops.iter().find(|d| d.item == item_of(n)).map(|d| [d.p[0], d.p[1] + 0.15, d.p[2]]).unwrap());
            let looks = p.stand(vec![p0]);
            p.press(&looks);
        }
    }
    let t = p.same("собрала");
    assert_eq!(t.2[0], [1, 1, 2]);
    // Боря-2 вернулся: видит то же самое, и аккумулятор у него не появился снова.
    p.cut[2].store(false, Ordering::Relaxed);
    wait(&mut p.cs, "Вера вернулась", |cs| cs[2].phase() == Phase::Playing && cs[2].view().time > 0.0);
    let t = p.same("вернулась");
    assert_eq!(t.2[2], [0, 0, 0]);
    assert_eq!(t.2.iter().map(|b| b[1]).sum::<u32>(), 1, "аккумулятор один");
    let _ = &p.s;
}

/// Партия сохранена посреди осады и загружена: прогрев, список, полоса, доски и вещи на месте. Один из своих входит позже
/// остальных, и ещё один новый человек; оба видят весь ход сюжета и письмо.
#[test]
fn story_goes_on_from_a_save_and_for_latecomers() {
    let (inside, file) = (Inside::default(), File::default());
    let host = Client::host("Аня", Hosting { keep: keep(&file), ..inside.hosting("осада", 5) }).unwrap().known_as(1);
    let port = host.server_port().unwrap();
    let mut cs = vec![host, guest(port, "Боря", 2)];
    begin(&mut cs);
    inside.ask(|g| {
        g.horde.bodies.clear();
        clear_strip(g);
        g.story.fitted = g.rules.story.needs.iter().map(|n| n.1).collect();
        (g.story.motor, g.story.warm, g.story.lamps) = (true, 0.4, 500.0);
        for c in g.c.field.gaps[1].clone() {
            g.c.w.set_door(c, B::Boards);
            g.boards.insert(c, 77.0);
        }
        give(&mut g.players[1], Item::Magneto, 1);
    });
    let mut p = Party { inside: inside.clone(), cs, cut: vec![], s: Server::start(inside.hosting("пустой", 1)).unwrap() };
    let t = loop_same(&mut p);
    let was = t.0.unwrap();
    assert_eq!((was.stage, was.walled.as_slice(), was.lamps), (Stage::Siege, &[false, true][..], true));
    p.cs.remove(0);
    wait(&mut p.cs, "гость узнал", |cs| all_in(cs, Phase::Lost(Why::Closed)));
    p.cs.clear();
    let warm = save::unpack(file.lock().unwrap().as_ref().unwrap(), Rules::standard()).unwrap().0.story.warm;

    let host = Client::host("Аня", resume(&inside, &file, 0)).unwrap().known_as(1);
    let port = host.server_port().unwrap();
    p.cs = vec![host];
    wait(&mut p.cs, "создатель вошёл", |cs| cs[0].phase() == Phase::Lobby);
    // Новый человек входит в лобби, Боря опаздывает.
    p.cs.push(guest(port, "Вера", 3));
    wait(&mut p.cs, "Вера в лобби", |cs| cs[1].phase() == Phase::Lobby && cs[0].members().iter().filter(|m| m.here).count() == 2);
    p.cs.iter_mut().for_each(|c| c.ready(true));
    wait(&mut p.cs, "можно начать", |cs| cs[0].can_start());
    p.cs[0].start();
    wait(&mut p.cs, "партия продолжилась", |cs| all_in(cs, Phase::Playing) && cs.iter().all(|c| c.view().time > 0.2 && c.view().story.is_some()));
    let now = inside.ask(|g| g.story.warm);
    assert!(now >= warm && now < warm + 0.1, "прогрев идёт с той же секунды: {warm} и {now}");
    p.cs.push(guest(port, "Боря", 2));
    wait(&mut p.cs, "Боря вошёл посреди осады", |cs| cs[2].phase() == Phase::Playing && cs[2].view().time > 0.0 && cs[2].view().story.is_some());
    let t = loop_same(&mut p);
    let v = t.0.unwrap();
    assert_eq!((v.stage, &v.walled, v.lamps, &v.cleared, &v.needs), (Stage::Siege, &was.walled, true, &was.cleared, &was.needs));
    let letter = inside.ask(|g| g.c.field.letter.clone());
    assert!(p.cs.iter().all(|c| c.view().me.journal.iter().filter(|j| j.0 == letter).count() == 1), "письмо у каждого одно");

    // Прогрелся: улетают те, кто у самолёта; Вера осталась в городе и видит это.
    let far = inside.ask(|g| mid(g.c.start));
    let sides = inside.ask(|g| hull(g, 3));
    let late = p.cs[1].view().k;
    let mut at = vec![[0.0; 3]; 3];
    for (n, k) in p.cs.iter().map(|c| c.view().k).enumerate() {
        at[k] = sides[n];
    }
    let by = p.cs.iter().map(|c| c.view().k).collect::<Vec<_>>();
    let looks = p.stand(at);
    // Прогрев кончается только теперь: раньше самолёт увёз бы и Веру.
    inside.ask(move |g| (g.players[late].p, g.story.warm) = (far, 0.9999));
    let first = by[0];
    let t0 = Instant::now();
    let mut free = false;
    while p.cs.iter().any(|c| c.view().summary.is_none()) {
        assert!(t0.elapsed().as_secs() < 40, "взлёт: {:?}", inside.ask(|g| (g.stage(), g.players.iter().map(|p| p.act).collect::<Vec<_>>())));
        // Взлетели: дальше сцена на минуту с лишним, пропускают её все вместе, удерживая ту же клавишу.
        let film = inside.ask(|g| g.stage() == Stage::Flown);
        // Кнопку, зажатую ещё до взлёта, сначала отпускают.
        if film && !free {
            spin(&mut p.cs, 0.5, still, |_| false);
            free = true;
        }
        spin(&mut p.cs, 0.2, |n| if by[n] == first { Input { hold: true, ..looks[first] } } else if film { Input { hold: true, ..still(n) } } else { still(n) }, |_| false);
    }
    for c in &p.cs {
        let s = c.view().summary.as_ref().unwrap();
        let flown: Vec<bool> = s.players.iter().map(|f| f.flown).collect();
        assert_eq!(flown, (0..3).map(|k| k != late).collect::<Vec<_>>(), "кто улетел, видят все одинаково");
        assert_eq!(c.view().story.as_ref().unwrap().stage, Stage::Flown);
    }
}
/// Как `Party::same`, но прогрев идёт: сводки сравниваются без его процентов.
fn loop_same(p: &mut Party) -> Truth {
    let t0 = Instant::now();
    loop {
        spin(&mut p.cs, 0.3, still, |_| false);
        let t = p.inside.ask(|g| truth(g));
        let plain = |v: &Option<StoryView>| v.clone().map(|v| StoryView { warm: 0, choke: 0, ..v });
        if p.cs.iter().all(|c| plain(&c.view().story) == plain(&t.0)) {
            return t;
        }
        assert!(t0.elapsed().as_secs() < 30, "сводки разошлись: {:?} и {:?}", t.0, p.cs.iter().map(|c| c.view().story.clone()).collect::<Vec<_>>());
    }
}

/// Дела сюжета, которые держат кнопкой, видны товарищам: кто что делает.
#[test]
fn story_jobs_are_seen_by_mates() {
    let mut p = party("дела", 6, 2, None);
    let lamp = p.inside.ask(|g| block(g.c.field.gen_set[0]));
    let looks = p.stand(vec![lamp]);
    let all: Vec<Input> = looks.iter().map(|i| Input { hold: true, ..*i }).collect();
    let mut seen = false;
    spin(&mut p.cs, 10.0, |k| all.get(k).copied().unwrap_or_default(), |cs| {
        seen |= cs[0].view().me.act.is_some_and(|a| a.job == Job::Lamps);
        cs.iter().all(|c| c.view().story.as_ref().is_some_and(|s| s.lamps))
    });
    assert!(seen, "полоса дела у того, кто включает");
    assert!(p.same("прожекторы").0.unwrap().lamps);
}
