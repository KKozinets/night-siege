//! Кварталы побогаче и подешевле есть в каждом городе и лежат не вперемешку.
use citygen::*;

#[test]
fn every_city_has_rich_and_poor_quarters() {
    for seed in 1..=8 {
        let c = City::new(seed);
        assert_eq!(c.grade.len(), c.blocks.len());
        let homes: Vec<usize> = (0..c.blocks.len()).filter(|&i| !matches!(c.blocks[i].1, District::Industry | District::Park | District::Hamlet)).collect();
        let n = |g: u8| homes.iter().filter(|&&i| c.grade[i] == g).count();
        assert!(n(0) * 6 > homes.len() && n(1) * 6 > homes.len() && n(2) * 7 > homes.len(), "сид {seed}: бедных {}, обычных {}, богатых {}", n(0), n(1), n(2));
        // Богатый и бедный квартал стенка в стенку — редкость.
        let mid = |i: usize| ((c.blocks[i].0.x0 + c.blocks[i].0.x1) / 2, (c.blocks[i].0.z0 + c.blocks[i].0.z1) / 2);
        let (mut near, mut clash) = (0, 0);
        for &a in &homes {
            let Some(&b) = homes.iter().filter(|&&b| b != a).min_by_key(|&&b| (mid(a).0 - mid(b).0).pow(2) + (mid(a).1 - mid(b).1).pow(2)) else { continue };
            near += 1;
            clash += usize::from(c.grade[a].abs_diff(c.grade[b]) == 2);
        }
        println!("сид {seed}: бедных {}, обычных {}, богатых {}; рядом с чужим достатком {clash} из {near}", n(0), n(1), n(2));
        assert!(clash * 8 < near, "сид {seed}: {clash} из {near}");
        // Достаток в точке — достаток её квартала, у обочины тоже.
        for i in homes {
            let r = c.blocks[i].0;
            let inside = (r.z0..=r.z1).flat_map(|z| (r.x0..=r.x1).map(move |x| (x, z))).find(|&(x, z)| c.quarter(x, z) == Some(i)).expect("у квартала есть клетки");
            assert_eq!(c.wealth(inside.0, inside.1), c.grade[i]);
        }
        assert_eq!(c.wealth(3, 3), 1);
    }
}
