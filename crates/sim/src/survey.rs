//! Проверка сюжета без партии: всё, что отмечено в списке, есть в этом городе, до всего можно дойти, полоса после уборки свободна.
use crate::*;
use citygen::Need;

/// Что не так с сюжетом в этом городе. Пусто — сюжет проходим.
pub fn survey(g: &Game) -> Vec<String> {
    let mut bad = vec![];
    let Some(v) = g.story_view() else { return vec!["режим не «Самолёт»".into()] };
    let f = &g.c.field;
    let w = &g.c.w;
    let base = |c: Cell| g.c.places.iter().any(|p| p.kind == citygen::Kind::Army && p.r.has(c[0], c[2]));
    // Клетка, из которой до этого места достаёт рука: рядом есть куда встать и туда ведёт дорога от старта.
    let near = |c: Cell, r: i32| (-r..=r).any(|x| (-r..=r).any(|z| (-1..=0).any(|y| g.nav.at([c[0] + x, c[1] + y, c[2] + z]).is_some_and(|n| g.main(n)))));
    for &(need, _, all) in &v.needs {
        let at: Vec<&citygen::Relic> = f.relics.iter().filter(|r| r.need == need).collect();
        let (sum, out) = (at.iter().map(|r| r.n).sum::<u32>(), at.iter().filter(|r| !base(r.at)).map(|r| r.n).sum::<u32>());
        if at.len() < 2 || sum < all + 1 {
            bad.push(format!("{need:?}: мест {}, всего {sum} при нужных {all}, лишнего нет", at.len()));
        }
        if out < all && need != Need::Fuel || out == 0 {
            bad.push(format!("{need:?}: вне части только {out}"));
        }
        for r in at {
            if !g.nav.at(r.at).is_some_and(|n| g.main(n)) {
                bad.push(format!("{need:?} в {:?}: не дойти", r.at));
            }
            if !v.marks.contains(&(need, r.at)) {
                bad.push(format!("{need:?} в {:?}: нет метки", r.at));
            }
            if g.c.place_at(r.at).is_none() {
                bad.push(format!("{need:?} в {:?}: не в здании", r.at));
            }
        }
    }
    let hull: Vec<Cell> = f.hull.iter().filter(|c| c[1] == G + 1).copied().collect();
    if !hull.iter().any(|c| near(*c, 1)) {
        bad.push("к самолёту не подойти".into());
    }
    for (i, j) in f.junk.iter().enumerate() {
        if !near([j.r.x0, G + 1, j.r.z0], 1) {
            bad.push(format!("хлам {i} {:?}: не подойти", j.kind));
        }
    }
    for (what, c) in [("доски", f.planks), ("генератор", f.gen_set[0]), ("ворота", f.gaps[0][0]), ("пролом", f.gaps[1][0])] {
        if !near(c, 1) {
            bad.push(format!("{what} {c:?}: не подойти"));
        }
    }
    // Разбег: на полосе и под крыльями на стоянке нет ничего, кроме хлама, который убирают.
    let junk = |c: Cell| f.litter(c).is_some();
    for r in &f.strip {
        let block = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).flat_map(move |z| (1..=6).map(move |y| [x, G + y, z]))).find(|c| w.get(*c) != B::Air && !junk(*c));
        if let Some(c) = block {
            bad.push(format!("на полосе {:?} в {c:?}", w.get(c)));
        }
        if let Some(c) = (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| [x, G, z])).find(|c| !w.get(*c).solid()) {
            bad.push(format!("в полосе яма {c:?}"));
        }
    }
    // Обочина: там, куда оттащат каждую вещь, пусто, под ней земля, и она не ложится ни на полосу, ни на другую вещь.
    let there = |j: &citygen::Litter| citygen::Rect::new(j.r.x0 + j.by.0, j.r.z0 + j.by.1, j.r.x1 + j.by.0, j.r.z1 + j.by.1);
    for (i, j) in f.junk.iter().enumerate() {
        let r = there(j);
        for c in (r.x0..=r.x1).flat_map(|x| (r.z0..=r.z1).map(move |z| [x, G + 1, z])) {
            if w.get(c) != B::Air || !w.get([c[0], G, c[2]]).solid() {
                bad.push(format!("хлам {i} {:?}: на обочине в {c:?} {:?}, под ним {:?}", j.kind, w.get(c), w.get([c[0], G, c[2]])));
            } else if f.near(c, 0) {
                bad.push(format!("хлам {i} {:?}: {c:?} всё ещё на полосе", j.kind));
            } else if let Some(n) = f.junk[..i].iter().position(|o| there(o).has(c[0], c[2])) {
                bad.push(format!("хлам {i} {:?}: в {c:?} уже лежит хлам {n}", j.kind));
            }
        }
    }
    // Разбега хватает: 160 клеток, у большого города около сотни.
    let long = (f.run[0][0] - f.run[1][0]).abs() + (f.run[0][2] - f.run[1][2]).abs();
    if long < 90 {
        bad.push(format!("полоса короткая: {long}"));
    }
    if f.letter.is_empty() || !g.players.iter().all(|p| p.journal.iter().any(|n| n.0 == f.letter)) {
        bad.push("письма нет".into());
    }
    bad
}
