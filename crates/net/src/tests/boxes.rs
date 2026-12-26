//! Ящик один на всех: что сделал с ним один человек, сразу видно остальным, и пустой ящик никого не зовёт его обыскать.
use super::*;

/// Поставить всех у одного ещё не обысканного ящика этого вида лицом к нему. Внутри лежит `inside`.
fn gather(g: &mut Game, b: B, inside: &[Item]) -> (Cell, Vec<Input>) {
    g.horde.bodies.clear();
    let boxes: Vec<Cell> = g.c.boxes.iter().map(|x| x.0).filter(|c| g.c.w.get(*c) == b && !g.opened.contains(c) && !g.c.notes.contains_key(c)).collect();
    for &at in &boxes {
        for d in TURNS {
            let c = [at[0] + d[0], at[1], at[2] + d[2]];
            if !g.c.w.stand(c) {
                continue;
            }
            let look: Vec<Input> = (0..g.players.len())
                .map(|k| {
                    let p = &mut g.players[k];
                    p.p = mid(c);
                    let (e, m) = (p.eye(), mid(at));
                    let v = [m[0] - e[0], m[1] + 0.4 - e[1], m[2] - e[2]];
                    (p.yaw, p.pitch) = (math::atan2(-v[0], -v[2]), math::atan2(v[1], math::hypot(v[0], v[2])));
                    Input { yaw: p.yaw, pitch: p.pitch, ..Default::default() }
                })
                .collect();
            if (0..g.players.len()).all(|k| g.target(k).is_some_and(|t| t.0 == at || t.0 == [at[0], at[1] + 1, at[2]])) {
                g.loot.insert(at, inside.to_vec());
                return (at, look);
            }
        }
    }
    panic!("ни к одному ящику {b:?} не подойти вдвоём, их {}", boxes.len());
}
fn hint(c: &Client) -> &str {
    c.view().hint.as_deref().unwrap_or("")
}

/// Один обыскал, второй стоит рядом: подсказка и вид ящика у него меняются сразу. То же, когда взято не всё,
/// когда оба ищут одновременно и в следующей партии с теми же людьми.
#[test]
fn a_searched_box_is_searched_for_everyone() {
    let inside = Inside::default();
    let s = Server::start(inside.hosting("ящики", 5)).unwrap();
    let mut cs = vec![join(&s, "Аня"), join(&s, "Боря")];
    begin(&mut cs);
    for round in 0..2 {
        for b in if round == 0 { &[B::Wardrobe, B::Cabinet, B::Fridge][..] } else { &[B::Wardrobe] } {
            let b = *b;
            let (at, look) = inside.ask(move |g| gather(g, b, &[Item::Can, Item::Bandage]));
            let ok = spin(&mut cs, WAIT, |k| look[k], |cs| cs.iter().all(|c| hint(c).contains("обыскать")));
            assert!(ok, "{b:?}: {:?}", cs.iter().map(hint).collect::<Vec<_>>());
            let ok = spin(&mut cs, WAIT, |k| Input { hold: k == 0, ..look[k] }, |cs| cs[0].view().opened.contains(&at));
            assert!(ok, "{b:?} не обыскан");
            spin(&mut cs, 0.4, |k| look[k], |_| false);
            for c in &cs {
                assert!(hint(c).starts_with("Уже обыскано") && c.view().opened.contains(&at) && !c.view().kept.contains(&at), "партия {round}, {b:?}: {:?}", hint(c));
            }
        }
        // Не влезло: второй видит остаток, забирает его, и у первого ящик тоже пуст.
        let (at, look) = inside.ask(|g| {
            let n = g.players[0].fits(Item::Sledge, &g.rules);
            g.players[0].put(Item::Sledge, n.min(20) + 1, None);
            gather(g, B::Wardrobe, &[Item::Can, Item::Sledge])
        });
        assert!(spin(&mut cs, WAIT, |k| Input { hold: k == 0, ..look[k] }, |cs| cs.iter().all(|c| c.view().kept.contains(&at) && hint(c).contains("оставшееся"))), "{:?}", cs.iter().map(hint).collect::<Vec<_>>());
        assert!(spin(&mut cs, WAIT, |k| Input { hold: k == 1, ..look[k] }, |cs| cs.iter().all(|c| !c.view().kept.contains(&at) && hint(c).starts_with("Уже обыскано"))), "{:?}", cs.iter().map(hint).collect::<Vec<_>>());
        // Ищут вдвоём: вещи достаются одному, второй не ищет в пустом.
        let (at, look) = inside.ask(|g| gather(g, B::Wardrobe, &[Item::Can]));
        assert!(spin(&mut cs, WAIT, |k| Input { hold: true, ..look[k] }, |cs| cs.iter().all(|c| c.view().opened.contains(&at) && hint(c).starts_with("Уже обыскано"))));
        spin(&mut cs, 0.3, |k| Input { hold: true, ..look[k] }, |_| false);
        assert!(inside.ask(|g| g.players.iter().all(|p| p.act.is_none())), "второй всё ещё ищет в пустом");
        // Сумка и записки у каждого те же, что на сервере, и в новой партии тоже.
        let real = inside.ask(|g| g.players.iter().map(|p| (p.cells.clone(), p.journal.len())).collect::<Vec<_>>());
        for c in &cs {
            let (v, r) = (c.view(), &real[c.view().k]);
            assert_eq!((format!("{:?}", v.me.cells), v.me.journal.len()), (format!("{:?}", r.0), r.1), "партия {round}, игрок {}", v.k);
        }
        if round == 0 {
            inside.ask(|g| g.players.iter_mut().for_each(|p| p.hp = -5.0));
            wait(&mut cs, "конец партии", |cs| cs.iter().all(|c| c.view().summary.is_some()));
            let host = cs[0].host_index();
            cs.iter_mut().find(|c| c.my_index() == host).unwrap().again();
            begin(&mut cs);
        }
    }
}
