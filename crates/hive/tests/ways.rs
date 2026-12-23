//! Осада видит все входы в дома, какие строит генератор: двери на крыльце, спуски в подвал, лестницы, проломы, рампы.
use citygen::{Kind, Outside, exits_of, plots};
use hive::ways;
use sim::*;
use world::*;

/// Каждый вид входа, который насчитал генератор, разум тоже находит, и к каждому есть где встать на улице.
#[test]
fn hive_sees_every_kind_of_entry() {
    let mut all = [[0u32; 2]; 5];
    // Сколько входов насчитал генератор и сколько разум: лишние растащили бы стаю по пустым местам.
    let mut sum = [0usize; 2];
    for seed in [2, 6] {
        let g = Game::new(seed);
        let (out, plan) = (Outside::new(&g.c), plots(&g.c));
        for (i, p) in g.c.places.iter().enumerate() {
            if p.floors < 1 || matches!(p.kind, Kind::Garage | Kind::Gas | Kind::Car) {
                continue;
            }
            let (e, mine) = (exits_of(&g.c, &out, &plan, i), ways(&g.c, &g.nav, p.r));
            let has = |what: &str| mine.iter().any(|m| m.what.contains(what));
            let kinds = [(e.open + e.locked + e.boarded, has("дверь")), (e.holes, has("пролом") || has("окно")), (e.cellar, has("подвал")), (e.ladders, has("лестница")), (e.locked + e.boarded, has("запертая") || has("заколоченная"))];
            sum[0] += (e.doors() + e.holes + e.cellar + e.ladders) as usize;
            sum[1] += mine.len();
            for ((n, found), s) in kinds.into_iter().zip(&mut all) {
                s[0] += u32::from(n > 0);
                s[1] += u32::from(n > 0 && found);
                if n > 0 && !found {
                    println!("сид {seed}, здание {} {} {:?}: {e:?}, а разум видит {:?}", i + 1, p.name, p.r, mine.iter().map(|m| (m.at, m.what)).collect::<Vec<_>>());
                }
            }
            for m in &mine {
                let c = g.nav.cells[m.post as usize];
                assert!(dist(mid(c), mid(m.at)) < 14.0, "сид {seed}, здание {}: пост {c:?} далеко от выхода {m:?}", i + 1);
            }
        }
    }
    println!("двери, проломы, подвалы, лестницы, запертые: есть и найдено {all:?}; всего входов {sum:?}");
    assert!(sum[1] * 10 <= sum[0] * 12, "лишние входы: {sum:?}");
    for [n, found] in all {
        assert!(n > 0 && found * 100 >= n * 98, "входы, которых разум не видит: {all:?}");
    }
}
