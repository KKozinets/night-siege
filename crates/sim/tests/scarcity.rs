//! Дефицит: редкость находок в городе и короткая жизнь ботов. Длинные прогоны — `balance live 20 9`.
use sim::scout::{Scout, Style};
use sim::*;

/// Сколько ящиков в среднем приходится на одну дневную норму.
#[test]
fn a_day_of_food_and_water_takes_dozens_of_boxes() {
    let (mut boxes, mut food, mut water) = (0, 0.0, 0.0);
    let day = 24.0 * HOUR;
    for seed in 1..=3 {
        let g = Game::new(seed);
        boxes += g.loot.len();
        for i in g.loot.values().flatten() {
            let s = g.rules.item(*i);
            // Скоропортящееся доживает только до вторых суток.
            food += if s.fresh > 0.0 { 0.0 } else { s.food };
            water += s.water;
        }
    }
    let n = Rules::standard().needs;
    let (f, w) = (boxes as f32 / (food / (n.hunger * day)), boxes as f32 / (water / (n.thirst * day)));
    assert!((15.0..60.0).contains(&f), "на дневную норму еды {f} ящиков");
    assert!((20.0..70.0).contains(&w), "на дневную норму воды {w} ящиков");
}

/// Полсуток двух ботов: партия повторяется до бита, боты находят дела и не застревают.
#[test]
fn scouts_play_the_same_party_twice() {
    let play = |style| {
        let mut g = Game::new(4);
        let mut bot = Scout::new(style);
        while g.time < 600.0 && g.end.is_none() {
            let i = bot.drive(&g, 0, 0.05);
            g.step(0.05, &[i]);
            g.events.clear();
            g.fx.clear();
        }
        (g.digest(), g.opened.len())
    };
    std::thread::scope(|s| {
        for style in [Style::Careful, Style::Bold] {
            s.spawn(move || {
                let (a, b) = (play(style), play(style));
                assert_eq!(a, b, "{style:?}");
                // Кого встретит на этом сиде, зависит от случая: от зоркого или быстрого осторожный дольше прячется.
                assert!(a.1 > 10, "{style:?} обыскал {}", a.1);
            });
        }
    });
}
