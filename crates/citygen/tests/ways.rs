//! У дома не один вход: загнанный в подъезд человек уходит другим путём, а соседние дома отличаются.
use citygen::*;

fn gap(p: &Place, q: &Place) -> i32 {
    (p.r.x0.max(q.r.x0) - p.r.x1.min(q.r.x1)).max(p.r.z0.max(q.r.z0) - p.r.z1.min(q.r.z1))
}

#[test]
fn houses_have_two_ways_out_and_neighbours_differ() {
    for seed in [1, 2, 3] {
        let c = City::new(seed);
        let e = exits(&c);
        let home = |p: &Place| matches!(p.kind, Kind::Flat | Kind::Village);
        let (mut all, mut few) = (0, vec![]);
        for (p, e) in c.places.iter().zip(&e) {
            if home(p) || matches!(p.kind, Kind::Hospital | Kind::School | Kind::Police | Kind::Market) {
                all += 1;
                if e.ways() < 2 {
                    few.push(&p.name);
                }
            }
        }
        // Место под второй вход находится не всегда: дом зажат соседями и рекой.
        assert!(few.len() * 50 <= all, "сид {seed}: один вход у {} из {all}: {few:?}", few.len());
        let (mut pairs, mut same) = (0, 0);
        for i in 0..e.len() {
            for j in i + 1..e.len() {
                let (p, q) = (&c.places[i], &c.places[j]);
                if p.kind == q.kind && home(p) && gap(p, q) <= 6 {
                    let set = |e: &Exits| (e.open, e.locked, e.boarded, e.holes, e.cellar, e.ladders > 0, e.decks > 0, e.links > 0);
                    pairs += 1;
                    same += usize::from(set(&e[i]) == set(&e[j]));
                }
            }
        }
        assert!(pairs > 25 && same * 6 < pairs, "сид {seed}: одинаковы {same} соседних пар из {pairs}");
    }
}
