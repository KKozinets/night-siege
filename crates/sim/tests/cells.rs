//! Ячейки сумки и нижнего ряда: вещь лежит ровно в одной, каждое оружие в своей, в руках то, что в выбранной.
use sim::*;

const DT: f32 = 0.05;

fn quiet() -> Game {
    let mut g = Game::new(5);
    g.horde.bodies.clear();
    g.drops.clear();
    g.players[0].strip();
    g.rules.horde.growth.every = f32::INFINITY;
    g
}
fn step(g: &mut Game, i: Input) {
    g.step(DT, &[i]);
    g.fx.clear();
    g.events.clear();
}
fn gun(i: Item, load: u32) -> Thing {
    Thing { load, round: Some(Item::Ammo), ..Thing::new(i) }
}
/// Что в каких ячейках.
fn list(g: &Game) -> Vec<(usize, Item, u32)> {
    g.players[0].piles().map(|(c, p)| (c, p.item, p.n)).collect()
}
fn slot(c: u8) -> Input {
    Input { slot: Some(c), ..Default::default() }
}
fn shift(a: u8, b: u8, n: u32) -> Input {
    Input { shift: Some((a, b, n)), ..Default::default() }
}

#[test]
fn a_party_starts_with_the_row_laid_out() {
    let g = Game::new(5);
    let me = &g.players[0];
    assert_eq!((me.weapon, me.hand), (Some(Item::Knife), 0));
    let row: Vec<_> = (0..ROW).map(|c| me.pile(c).map(|p| p.item)).collect();
    assert_eq!(row, [Some(Item::Knife), None, None, None, None, Some(Item::Can), Some(Item::Water), Some(Item::Bandage), Some(Item::Medkit)]);
}

/// Два одинаковых пистолета лежат отдельно, у каждого свой магазин, и стреляет тот, что в выбранной ячейке.
#[test]
fn same_guns_keep_their_own_magazines() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 3)));
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 7)));
    me.swing = 0.0;
    assert_eq!(list(&g), [(0, Item::Pistol, 1), (1, Item::Pistol, 1)]);
    let load = |g: &Game| [0, 1].map(|c| g.players[0].pile(c).unwrap().things[0].load);
    step(&mut g, Input { attack: true, ..Default::default() });
    assert_eq!(load(&g), [2, 7]);
    step(&mut g, slot(1));
    assert_eq!((g.players[0].weapon, g.players[0].armed().unwrap().load), (Some(Item::Pistol), 7));
    // Взятое только что ещё поднимают.
    step(&mut g, Input { attack: true, ..Default::default() });
    assert_eq!(load(&g), [2, 7]);
    (0..8).for_each(|_| step(&mut g, Input::default()));
    step(&mut g, Input { attack: true, ..Default::default() });
    assert_eq!(load(&g), [2, 6]);
}

#[test]
fn things_move_merge_split_and_swap() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Axe, 1, None);
    me.put(Item::Ammo, 30, None);
    me.put(Item::Bandage, 2, None);
    assert_eq!(list(&g), [(0, Item::Axe, 1), (9, Item::Ammo, 30), (10, Item::Bandage, 2)]);
    // Часть стопки в пустую ячейку ряда, потом обратно к своим.
    step(&mut g, shift(9, 4, 10));
    assert_eq!(list(&g), [(0, Item::Axe, 1), (4, Item::Ammo, 10), (9, Item::Ammo, 20), (10, Item::Bandage, 2)]);
    step(&mut g, shift(4, 9, 99));
    assert_eq!(list(&g), [(0, Item::Axe, 1), (9, Item::Ammo, 30), (10, Item::Bandage, 2)]);
    // На занятую — меняются местами. В руках теперь бинт, а не топор.
    step(&mut g, shift(10, 0, 2));
    assert_eq!(list(&g), [(0, Item::Bandage, 2), (9, Item::Ammo, 30), (10, Item::Axe, 1)]);
    assert_eq!((g.players[0].weapon, g.players[0].held().map(|p| p.item)), (None, Some(Item::Bandage)));
    // Часть стопки на чужую вещь не ложится; чужие и далёкие номера ничего не портят.
    for i in [shift(0, 9, 1), shift(3, 4, 1), shift(0, 0, 2), shift(0, 255, 2), shift(200, 1, 1), slot(9), slot(255)] {
        let was = list(&g);
        step(&mut g, i);
        assert_eq!((list(&g), g.players[0].hand), (was, 0), "{i:?}");
    }
    // Далеко в сумку можно: лишние пустые ячейки потом пропадают.
    step(&mut g, shift(0, 40, 2));
    assert_eq!(g.players[0].cells.len(), 41);
    step(&mut g, shift(40, 1, 2));
    assert_eq!(g.players[0].cells.len(), 11);
}

/// Стопки со своим состоянием ограничены, вещей и состояний всегда поровну.
#[test]
fn long_stacks_go_to_the_next_cell() {
    let mut g = quiet();
    (0..45).for_each(|n| g.players[0].put(Item::Bread, 1, Some(Thing { until: n as f32, ..Thing::new(Item::Bread) })));
    assert_eq!(g.players[0].piles().map(|(_, p)| (p.n, p.things.len())).collect::<Vec<_>>(), [(20, 20), (20, 20), (5, 5)]);
    // Съедят ту, что испортится первой, в какой бы ячейке она ни лежала.
    g.players[0].cells.swap(9, 11);
    assert_eq!(g.players[0].take(Item::Bread, -1.0).unwrap().unwrap().until, 0.0);
}

/// Оружие ложится в свободные ячейки ряда, потом в сумку; остальное сразу в сумку к таким же.
#[test]
fn found_things_find_their_cells() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Can, 1, None);
    let r = Rules::standard();
    assert!(me.shift(&r, 9, 2, 1));
    me.put(Item::Can, 2, None);
    (0..9).for_each(|_| me.put(Item::Knife, 1, None));
    me.put(Item::Bandage, 1, None);
    let rest: Vec<_> = list(&g).into_iter().filter(|x| x.1 != Item::Knife).collect();
    assert_eq!(rest, [(2, Item::Can, 3), (10, Item::Bandage, 1)]);
    assert_eq!(g.players[0].pile(9).unwrap().item, Item::Knife, "девятый нож не поместился в ряд");
}

/// Перекладывание не даёт унести больше, чем влезает: оружие на плече место в сумке не занимает, в сумке занимает.
#[test]
fn a_full_bag_refuses_a_gun_from_the_shoulder() {
    let mut g = quiet();
    let r = Rules::standard();
    let me = &mut g.players[0];
    me.put(Item::Rifle, 1, None);
    let n = me.fits(Item::Can, &r);
    me.put(Item::Can, n, None);
    assert!(me.litres(&r) <= me.room(&r));
    step(&mut g, shift(0, 30, 1));
    assert_eq!(g.players[0].pile(0).map(|p| p.item), Some(Item::Rifle));
    assert!(g.players[0].log.iter().any(|l| lang::read(&l.1).contains("Не влезает")));
    // От смены ячейки из сумки ничего не выпадает.
    (0..9).for_each(|c| step(&mut g, slot(c)));
    assert!(g.drops.is_empty() && g.players[0].has(Item::Can) == n);
}

/// Смена ячейки прерывает перезарядку и еду, но не перелезание.
#[test]
fn another_cell_breaks_what_hands_do() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 0)));
    me.put(Item::Ammo, 8, None);
    me.put(Item::Water, 1, None);
    me.water = 40.0;
    step(&mut g, Input { reload: true, ..Default::default() });
    assert_eq!(g.players[0].act.map(|a| a.job), Some(Job::Reload));
    step(&mut g, slot(3));
    assert_eq!((g.players[0].act.map(|a| a.job), g.players[0].weapon), (None, None));
    step(&mut g, Input { item: Some(Item::Water), ..Default::default() });
    assert!(g.players[0].act.is_some());
    step(&mut g, slot(0));
    assert_eq!((g.players[0].act.map(|a| a.job), g.players[0].has(Item::Water)), (None, 1));
}

/// Выбрасывают и поднимают именно ту вещь: заряд и износ остаются при ней.
#[test]
fn the_chosen_gun_is_dropped_and_comes_back() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 3)));
    me.put(Item::Pistol, 1, Some(Thing { wear: 0.4, ..gun(Item::Pistol, 7) }));
    step(&mut g, Input { drop: Some((Item::Pistol, 1)), from: Some(1), ..Default::default() });
    assert_eq!(list(&g), [(0, Item::Pistol, 1)]);
    assert_eq!((g.players[0].armed().unwrap().load, g.drops[0].thing.map(|t| (t.load, t.wear))), (3, Some((7, 0.4))));
    // Там уже ничего: по старой просьбе не выпадет другая вещь.
    step(&mut g, Input { drop: Some((Item::Pistol, 1)), from: Some(1), ..Default::default() });
    step(&mut g, Input { scrap: Some((Item::Knife, 1)), from: Some(0), ..Default::default() });
    assert_eq!((list(&g).len(), g.drops.len()), (1, 1));
    let (e, q) = (g.players[0].eye(), g.drops[0].p);
    let v = [q[0] - e[0], q[1] + 0.15 - e[1], q[2] - e[2]];
    let look = Input { yaw: world::math::atan2(-v[0], -v[2]), pitch: world::math::atan2(v[1], world::math::hypot(v[0], v[2])), ..Default::default() };
    step(&mut g, look);
    step(&mut g, Input { press: true, ..look });
    assert_eq!(g.players[0].pile(1).unwrap().things[0], Thing { wear: 0.4, ..gun(Item::Pistol, 7) });
}

/// Сломалось то, что в руках, а такое же в соседней ячейке цело.
#[test]
fn only_the_held_one_breaks() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Pistol, 1, Some(Thing { wear: 1e-6, ..gun(Item::Pistol, 5) }));
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 5)));
    me.swing = 0.0;
    step(&mut g, Input { attack: true, ..Default::default() });
    assert_eq!((list(&g), g.players[0].weapon), (vec![(1, Item::Pistol, 1)], None));
}

/// Летит то метательное, что в руках.
#[test]
fn hands_throw_what_they_hold() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Bottle, 1, None);
    me.put(Item::Stone, 2, None);
    step(&mut g, Input { item: Some(Item::Stone), from: Some(10), ..Default::default() });
    assert_eq!(list(&g), [(0, Item::Stone, 2), (9, Item::Bottle, 1)]);
    step(&mut g, Input { throw: true, ..Default::default() });
    assert_eq!((g.players[0].has(Item::Stone), g.players[0].has(Item::Bottle)), (1, 1));
}

/// Умер: на земле всё, что было в ряду и в сумке, каждое со своим состоянием.
#[test]
fn everything_lies_where_he_died() {
    let mut g = quiet();
    let me = &mut g.players[0];
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 3)));
    me.put(Item::Pistol, 1, Some(gun(Item::Pistol, 7)));
    me.put(Item::Ammo, 30, None);
    me.hp = -1.0;
    (0..40).for_each(|_| step(&mut g, Input::default()));
    assert!(g.players[0].down && g.players[0].piles().next().is_none());
    let mut loads: Vec<_> = g.drops.iter().filter_map(|d| d.thing.map(|t| t.load)).collect();
    loads.sort_unstable();
    assert_eq!((loads, g.drops.iter().find(|d| d.item == Item::Ammo).map(|d| d.n)), (vec![3, 7], Some(30)));
}
