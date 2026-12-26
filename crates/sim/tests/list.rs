//! Список побега: кто забрал вещь с места, у кого она на руках и кто поставил её в самолёт, видно всем.
use citygen::Need;
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

fn pair() -> Game {
    let mut g = Game::new(1);
    g.join().unwrap();
    g.horde.bodies.clear();
    g
}
/// Встать на вещь, посмотреть под ноги и нажать E.
fn take(g: &mut Game, k: usize, at: Cell) {
    g.players[k].p = [at[0] as f32 + 0.5, at[1] as f32, at[2] as f32 + 0.5];
    let mut all = vec![Input::default(), Input::default()];
    all[k] = Input { pitch: -1.5, press: true, ..Default::default() };
    g.step(DT, &all);
}

#[test]
fn list_knows_who_took_and_who_carries() {
    let mut g = pair();
    let relics = g.c.field.relics.clone();
    let k = relics.iter().position(|r| r.need == Need::Magneto).unwrap();
    let v = g.story_view().unwrap();
    assert!(v.held.is_empty() && v.found.iter().all(|f| f.is_none()) && v.marks.contains(&(Need::Magneto, relics[k].at)));

    take(&mut g, 1, relics[k].at);
    let v = g.story_view().unwrap();
    assert_eq!((v.found[k], v.held.clone()), (Some(1), vec![(Need::Magneto, 1, 1)]));
    assert!(!v.marks.contains(&(Need::Magneto, relics[k].at)), "забранного на карте нет");

    // Выложил и поднял другой: место помнит первого, а несёт уже второй.
    g.step(DT, &[Input::default(), Input { drop: Some((Item::Magneto, 1)), ..Default::default() }]);
    let v = g.story_view().unwrap();
    assert!(v.held.is_empty() && v.marks.iter().filter(|m| m.0 == Need::Magneto).count() == relics.iter().filter(|r| r.need == Need::Magneto).count());
    let p = g.drops.iter().rfind(|d| d.item == Item::Magneto).unwrap().p;
    take(&mut g, 0, cell(p));
    let v = g.story_view().unwrap();
    assert_eq!((v.found[k], v.held), (Some(1), vec![(Need::Magneto, 0, 1)]));
}

/// Канистры: место пустеет, когда забрали последнюю.
#[test]
fn half_taken_place_stays_on_the_list() {
    let mut g = pair();
    let k = g.c.field.relics.iter().position(|r| r.need == Need::Fuel).unwrap();
    let r = g.c.field.relics[k];
    let d = g.drops.iter().position(|d| d.item == Item::Fuel && cell(d.p) == r.at).unwrap();
    g.drops[d].n = 2;
    assert_eq!(g.story_view().unwrap().found[k], None);
    g.drops[d].n = 1;
    assert_eq!(g.story_view().unwrap().found[k], None);
    take(&mut g, 0, r.at);
    assert_eq!(g.story_view().unwrap().found[k], Some(0));
}

/// Поставил один, видят оба, и имя того, кто поставил, остаётся.
#[test]
fn fitted_by_name() {
    let mut g = pair();
    g.players[1].put(Item::Battery, 1, None);
    // Снаружи у корпуса, лицом к нему.
    let hull = g.c.field.hull.clone();
    let done = hull.iter().filter(|c| c[1] == G + 1).any(|c| {
        [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(x, z)| {
            let at = [c[0] + x * 2, c[1], c[2] + z * 2];
            if !g.c.w.stand(at) {
                return false;
            }
            g.players[1].p = mid(at);
            g.players[1].p[1] = at[1] as f32;
            let i = Input { yaw: world::math::atan2(x as f32, z as f32), pitch: -0.45, press: true, ..Default::default() };
            g.step(DT, &[Input::default(), i]);
            g.story.fitted.contains(&1)
        })
    });
    let v = g.story_view().unwrap();
    assert!(done, "к самолёту не подойти");
    assert_eq!(v.fitters, [vec![], vec![1], vec![]]);
    assert!(v.held.is_empty());
}
