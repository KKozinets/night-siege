//! Кварталы побогаче и подешевле есть в каждом городе и лежат не вперемешку.
use citygen::*;
use world::*;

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

/// Разница видна с улицы: в богатом квартале цветы, гранит и кованые заборы, в бедном их нет, зато есть забитые окна.
/// Внутри богатых домов живут зажиточные семьи, и только там.
#[test]
fn rich_and_poor_quarters_look_different() {
    for seed in 1..=4 {
        let c = City::new(seed);
        let grade = |r: Rect| c.wealth((r.x0 + r.x1) / 2, (r.z0 + r.z1) / 2) as usize;
        // Дома, дома с цветами у стен, с гранитным или клинкерным низом, с заколоченным окном.
        let mut n = [[0; 4]; 3];
        for p in c.places.iter().filter(|p| matches!(p.kind, Kind::Flat | Kind::Village)) {
            let near = || (p.r.z0 - 2..=p.r.z1 + 2).flat_map(|z| (p.r.x0 - 2..=p.r.x1 + 2).map(move |x| (x, z)));
            let g = grade(p.r);
            n[g][0] += 1;
            n[g][1] += usize::from(near().filter(|&(x, z)| c.w.get([x, c.w.level(x, z) + 1, z]) == B::Flowers).count() > 5);
            n[g][2] += usize::from(near().filter(|&(x, z)| matches!(c.w.get([x, c.w.level(x, z) + 1, z]), B::Granite | B::Clinker)).count() > 12);
            n[g][3] += usize::from(near().any(|(x, z)| (2..p.floors * FLOOR).any(|y| c.w.get([x, c.w.level(x, z) + y, z]) == B::Planks)));
        }
        println!("сид {seed}: бедные {:?}, обычные {:?}, богатые {:?}", n[0], n[1], n[2]);
        assert!(n[2][1] * 10 > n[2][0] * 6, "сид {seed}: цветы у {} богатых домов из {}", n[2][1], n[2][0]);
        assert!(n[0][1] * 10 < n[0][0], "сид {seed}: цветы у {} бедных домов из {}", n[0][1], n[0][0]);
        assert!(n[2][2] * 10 > n[2][0] * 6 && n[0][2] * 10 < n[0][0], "сид {seed}: гранит у {} богатых и {} бедных", n[2][2], n[0][2]);
        assert!(n[0][3] * 5 > n[0][0] && n[2][3] == 0, "сид {seed}: доски на окнах у {} бедных и {} богатых", n[0][3], n[2][3]);
        let rich: Vec<_> = c.boxes.iter().filter(|b| b.2 == Theme::Rich).collect();
        assert!(rich.len() > 500, "сид {seed}: ящиков зажиточных семей {}", rich.len());
        assert!(rich.iter().all(|b| c.place_at(b.0).is_none_or(|p| grade(c.places[p].r) == 2)), "сид {seed}: зажиточная семья в чужом квартале");
    }
}
