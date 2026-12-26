//! Просьба автора от 26.12.2026: планировки как в жизни. В квартиру входят через прихожую, а не через ванную, обеденный
//! стол стоит на кухне, а не в коридоре, и здания разных видов не похожи друг на друга.
use citygen::*;
use std::collections::BTreeMap;
use world::*;

/// Сиды делятся на три потока.
fn each_seed(to: u64, f: impl Fn(u64, City) + Sync) {
    std::thread::scope(|s| {
        for k in 1..=3 {
            let f = &f;
            s.spawn(move || (k..=to).step_by(3).for_each(|seed| f(seed, City::new(seed))));
        }
    });
}

#[test]
fn homes_are_laid_out_like_real_ones() {
    each_seed(12, |seed, c| {
        let mut bad = BTreeMap::new();
        for (what, at) in oddities(&c) {
            bad.entry(what).or_insert_with(Vec::new).push(at);
        }
        let homes = c.rooms.iter().filter(|r| r.role == Role::Bath).count();
        assert!(homes > 700, "сид {seed}: санузлов {homes}");
        for (what, at) in bad {
            // Ни одного дома, куда входят через ванную или сразу в спальню. Остальное бывает там, где после чертежа
            // прошла история: пролом в стене, кухню растащили, в прихожей устроили ночлег.
            let most = match what {
                "вход через ванную" | "за порогом сразу спальня или кухня" | "стол или кровать на лестнице" => 0,
                "проходной санузел" | "стол, кровать или плита в прихожей" => homes / 60,
                _ => homes / 12,
            };
            assert!(at.len() <= most, "сид {seed}: {what}, мест {} при {homes} санузлах: {:?}", at.len(), &at[..at.len().min(8)]);
        }
    });
}

/// Сколько каких вещей внутри здания.
fn things(c: &City, p: &Place) -> BTreeMap<B, usize> {
    let mut m = BTreeMap::new();
    for y in G + 1 - FLOOR..G + 1 + p.floors.max(2) * FLOOR {
        for z in p.r.z0..=p.r.z1 {
            for x in p.r.x0..=p.r.x1 {
                *m.entry(c.w.get([x, y, z])).or_insert(0) += 1;
            }
        }
    }
    m
}

/// В каждом здании есть то, без чего оно не работает, и нет чужого: в школе не спят, в больнице нет станков.
#[test]
fn public_buildings_have_what_they_are_for() {
    type Need = (&'static str, &'static [(B, usize)], &'static [B]);
    const NEED: [Need; 15] = [
        ("больница", &[(B::Bed, 30), (B::MedBox, 14), (B::Gurney, 6), (B::Toilet, 2), (B::Desk, 4)], &[B::Lathe, B::Crib, B::Till, B::Stove]),
        ("поликлиника", &[(B::MedBox, 6), (B::Desk, 6), (B::Bench, 4)], &[B::Lathe, B::Crib, B::Till]),
        ("полиция", &[(B::Iron, 12), (B::Steel, 2), (B::Locker, 4), (B::Desk, 6), (B::Toilet, 1)], &[B::Crib, B::Till, B::Stove, B::Gurney]),
        ("опорный пункт", &[(B::Iron, 6), (B::Locker, 3), (B::Toilet, 1)], &[B::Crib, B::Till, B::Stove, B::Gurney]),
        ("школа", &[(B::Table, 25), (B::Chair, 40), (B::Stove, 1), (B::Shelf, 5)], &[B::Crib, B::Till, B::Gurney]),
        ("детский сад", &[(B::Crib, 14), (B::Toys, 2), (B::Toilet, 2), (B::Stove, 1)], &[B::Gurney, B::Till]),
        ("техникум", &[(B::Lathe, 6), (B::Table, 12)], &[B::Crib, B::Till, B::Stove, B::Gurney]),
        ("институт", &[(B::Chair, 90), (B::Shelf, 12)], &[B::Crib, B::Till]),
        ("ратуша", &[(B::Desk, 6), (B::Table, 5), (B::Shelf, 6)], &[B::Crib, B::Till, B::Stove, B::Gurney, B::Lathe]),
        ("гостиница", &[(B::Toilet, 20), (B::Bath, 40), (B::Bed, 40), (B::Stove, 1)], &[B::Crib, B::Lathe, B::Till]),
        ("общежитие", &[(B::Bed, 24), (B::Stove, 3), (B::Sink, 5)], &[B::Crib, B::Lathe, B::Till]),
        ("супермаркет", &[(B::Till, 4), (B::Gondola, 50), (B::Freezer, 8)], &[B::Crib, B::Lathe]),
        ("продукты", &[(B::Till, 2), (B::Gondola, 15), (B::Freezer, 3)], &[B::Crib, B::Lathe]),
        ("крытый рынок", &[(B::Table, 25), (B::Freezer, 3)], &[B::Crib, B::Lathe]),
        ("котельная", &[(B::Boiler, 18)], &[B::Crib, B::Bed, B::Till]),
    ];
    let met = std::sync::Mutex::new(BTreeMap::new());
    each_seed(18, |seed, c| {
        for p in &c.places {
            let Some((name, need, alien)) = NEED.iter().find(|n| p.name.starts_with(n.0)) else { continue };
            let have = things(&c, p);
            let n = |b: &B| have.get(b).copied().unwrap_or(0);
            *met.lock().unwrap().entry(*name).or_insert(0) += 1;
            // Пожар и гнездо съедают часть обстановки, поэтому считаем с запасом на них.
            let burnt = n(&B::Burnt) + n(&B::Slime) > 60;
            for (b, least) in *need {
                assert!(burnt || n(b) >= *least, "сид {seed}, {}: {b:?} всего {}, а нужно {least}", p.name, n(b));
            }
            for b in *alien {
                assert!(n(b) == 0, "сид {seed}, {}: лишнее {b:?}", p.name);
            }
        }
    });
    let met = met.into_inner().unwrap();
    for (name, ..) in NEED {
        assert!(met.contains_key(name), "за 18 городов ни разу не встретилось: {name}");
    }
}

/// Кухня и комнаты есть в каждом жилье, а отделка у квартир разная.
#[test]
fn homes_differ_by_taste_and_have_their_rooms() {
    each_seed(6, |seed, c| {
        let mut taste = BTreeMap::new();
        for r in &c.rooms {
            *taste.entry(format!("{:?}", r.taste)).or_insert(0) += 1;
        }
        assert!(taste.len() == 5, "сид {seed}: {taste:?}");
        let n = |roles: &[Role]| c.rooms.iter().filter(|r| roles.contains(&r.role)).count();
        let (cook, wash) = (n(&[Role::Kitchen, Role::Studio, Role::Salon]), n(&[Role::Bath]));
        assert!(cook * 5 > wash * 4, "сид {seed}: кухонь {cook}, санузлов {wash}");
    });
}
