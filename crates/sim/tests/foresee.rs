//! Предсказание клиента и сервер считают движение одним кодом: числа за шаг совпадают до бита.
use sim::*;
use world::*;

#[test]
fn foresee_matches_the_party() {
    let mut g = Game::new(3);
    g.horde.bodies.clear();
    let mut r = Rng::new(9);
    let mut i = Input::default();
    let (mut vaults, mut swings, mut crawls, mut wet, mut drawn, mut kicks, mut aimed) = (0, 0, 0, 0, 0, 0, 0);
    for n in 0..30_000 {
        if n % 600 == 0 {
            // Новое место: улица, дом, крыша, каждый десятый раз река; иногда с грузом и больной ногой.
            let mut at = g.nav.cells[r.range(0, g.nav.cells.len() as i32) as usize];
            if n % 6000 == 3000 {
                let z = r.range(100, 900);
                at = [g.c.river_x(z), G + 1, z];
            }
            let me = &mut g.players[0];
            *me = Player::new(mid(at), &g.rules);
            me.tired = r.f() * 90.0;
            if r.chance(0.5) {
                me.put(Item::Can, 12, None);
            }
            // Нож, пистолет, дробовик по одному патрону, лук; иногда кулаки или нечем зарядить.
            let arms = [None, Some((Item::Knife, None)), Some((Item::Pistol, Some(Item::Ammo))), Some((Item::Shotgun, Some(Item::Buck))), Some((Item::SportBow, Some(Item::Arrow)))];
            if let Some((it, ammo)) = arms[r.range(0, 5) as usize] {
                me.put(it, 1, Some(Thing::new(it)));
                me.wield(it, None);
                me.swing = 0.0;
                if let Some(a) = ammo {
                    me.put(a, r.range(0, 40) as u32, None);
                }
            }
            if r.chance(0.2) {
                me.health.wounds.push(Wound { part: Part::LegL, kind: Hurt::Cut, size: 0.8, dressed: true, tied: 0.0 });
            }
            if n % 1200 == 0 {
                // Двор за стенкой в два блока.
                let c = cell(me.p);
                for (x, z) in (-3..=3).flat_map(|x: i32| (-3..=3).map(move |z: i32| (x, z))) {
                    let edge = x.abs().max(z.abs()) == 3;
                    (0..6).for_each(|y| g.c.w.set([c[0] + x, c[1] + y, c[2] + z], if edge && y < 2 { B::Brick } else { B::Air }));
                    g.c.w.set([c[0] + x, c[1] - 1, c[2] + z], B::Brick);
                }
            }
        }
        if n % 20 == 0 {
            i = Input { go: [r.range(-1, 2) as f32, r.range(-1, 3).min(1) as f32], yaw: r.f() * std::f32::consts::TAU, pitch: r.f() - 0.5, run: r.chance(0.4), crouch: r.chance(0.2), crawl: r.chance(0.15), hold: r.chance(0.1), ..Default::default() };
        }
        i.jump = r.chance(0.1);
        // Нажатие или удержание.
        i.attack = if i.attack { r.chance(0.95) } else { r.chance(0.03) };
        i.reload = r.chance(0.02);
        // Смена ячейки и перекладывание, в том числе из пустых и в те же.
        i.slot = r.chance(0.001).then(|| r.range(0, 10) as u8);
        i.shift = r.chance(0.003).then(|| (r.range(0, 12) as u8, r.range(0, 12) as u8, r.range(1, 15) as u32));
        i.aim = if i.aim { r.chance(0.97) } else { r.chance(0.03) };
        let mut me = g.players[0].clone();
        foresee(&mut me, &g.c.w, &g.rules, 1.0 / 30.0, &i, &mut vec![]);
        g.step(1.0 / 30.0, &[i]);
        let real = &mut g.players[0];
        // Разбился при падении: что с ним стало, решает партия, предсказывать это не нужно.
        if real.down {
            *real = me.clone();
        }
        // Следующий патрон в дробовик: сколько их вошло, знает только сервер.
        if me.act.is_none() && real.act.is_some_and(|a| a.job == Job::Reload && a.done == 0.0) {
            real.act = None;
        }
        // Раны к концу шага чуть заживают, а от них зависят натяжение лука и длина перезарядки: там допуск в долю шага.
        assert!((me.draw - real.draw).abs() < 0.01, "шаг {n}: лук {} и {}", me.draw, real.draw);
        let all = |p: &Player| (p.p, p.vy, p.stamina, p.swing, (p.ground, p.crouch, p.prone), (p.running, p.moving, p.wet), (p.kick, p.sight, p.hand, p.weapon), p.act.filter(|a| a.job.auto()).map(|a| (a.job, a.at, a.done)));
        assert_eq!(all(&me), all(real), "шаг {n}, ввод {i:?}");
        vaults += me.act.is_some_and(|a| a.job == Job::Vault && a.done < 0.05) as u32;
        swings += (me.swing > 0.3) as u32;
        crawls += me.prone as u32;
        wet += me.wet as u32;
        drawn += (me.draw > 0.0) as u32;
        kicks += (me.kick > 0.0) as u32;
        aimed += (me.sight == 1.0) as u32;
        real.hp = 100.0;
        g.end = None;
    }
    println!("перелезаний {vaults}, с замахом {swings}, ползком {crawls}, в воде {wet}, с луком {drawn}, с отдачей {kicks}");
    assert!(vaults > 5 && swings > 100 && crawls > 1000 && wet > 50 && drawn > 100 && kicks > 100 && aimed > 300);
}
