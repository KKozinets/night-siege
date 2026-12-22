//! Предсказание клиента и сервер считают движение одним кодом: за каждый шаг числа совпадают до бита.
use sim::*;
use world::*;

#[test]
fn foresee_matches_the_party() {
    let mut g = Game::new(3);
    g.horde.bodies.clear();
    let mut r = Rng::new(9);
    let mut i = Input::default();
    let (mut vaults, mut swings, mut crawls, mut wet) = (0, 0, 0, 0);
    for n in 0..30_000 {
        if n % 600 == 0 {
            // Новое место: улица, дом, крыша, вода; иногда с грузом и больной ногой.
            let at = g.nav.cells[r.range(0, g.nav.cells.len() as i32) as usize];
            let me = &mut g.players[0];
            *me = Player::new(mid(at), &g.rules);
            me.tired = r.f() * 90.0;
            if r.chance(0.5) {
                me.put(Item::Can, 12, None);
                me.put(Item::Knife, 1, None);
                me.weapon = Some(Item::Knife);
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
            i = Input { go: [r.range(-1, 2) as f32, r.range(-1, 3).min(1) as f32], yaw: r.f() * 6.28, pitch: r.f() - 0.5, run: r.chance(0.4), crouch: r.chance(0.2), crawl: r.chance(0.15), hold: r.chance(0.1), ..Default::default() };
        }
        i.jump = r.chance(0.1);
        i.attack = r.chance(0.05);
        let mut me = g.players[0].clone();
        foresee(&mut me, &g.c.w, &g.rules, 1.0 / 30.0, &i, &mut vec![]);
        g.step(1.0 / 30.0, &[i]);
        let real = &mut g.players[0];
        let all = |p: &Player| (p.p, p.vy, p.stamina, p.swing, (p.ground, p.crouch, p.prone), p.running, p.moving, p.wet, p.act.filter(|a| a.job.auto()));
        assert_eq!(all(&me), all(real), "шаг {n}, ввод {i:?}");
        vaults += me.act.is_some_and(|a| a.job == Job::Vault && a.done < 0.05) as u32;
        swings += (me.swing > 0.3) as u32;
        crawls += me.prone as u32;
        wet += me.wet as u32;
        real.hp = 100.0;
        real.down = false;
        g.end = None;
    }
    println!("перелезаний {vaults}, с замахом {swings}, ползком {crawls}, в воде {wet}");
    assert!(vaults > 5 && swings > 100 && crawls > 1000 && wet > 100);
}
