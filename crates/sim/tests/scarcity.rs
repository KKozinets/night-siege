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
    let play = |seed, style| {
        // Зомби вчетверо меньше: здесь важно, что бот занят делом, а не доживёт ли он.
        let rules = Rules::standard();
        let mut g = Game::start(Setup { density: 0.25, ..Setup::new(seed, &rules) }, rules).expect("настройки подходят");
        let mut bot = Scout::new(style);
        while g.time < 600.0 && g.end.is_none() {
            let i = bot.drive(&g, 0, 0.05);
            g.step(0.05, &[i]);
            g.events.clear();
            g.fx.clear();
        }
        (g.digest(), g.opened.len(), g.end.is_none())
    };
    std::thread::scope(|s| {
        for style in [Style::Careful, Style::Bold] {
            s.spawn(move || {
                let (a, b) = (play(4, style), play(4, style));
                assert_eq!(a, b, "{style:?}");
                // В одном городе бота могут поймать в первые минуты, это не значит, что он застрял: судим по тем, кто дожил.
                let lived: Vec<usize> = [a, play(2, style), play(7, style)].into_iter().filter(|p| p.2).map(|p| p.1).collect();
                println!("{style:?}: обыскано {lived:?}");
                assert!(lived.len() >= 2, "{style:?}: из трёх партий дожил в {}", lived.len());
                assert!(lived.iter().all(|n| *n > 25), "{style:?} обыскал {lived:?}");
            });
        }
    });
}

/// Вынесенных до игрока ящиков от пятой части до двух пятых (L-02): больше — обыск надоедает, меньше — незаметно, что здесь были мародёры.
#[test]
fn a_third_of_boxes_is_empty_from_the_start() {
    // В одном городе доля гуляет на пару процентов, поэтому берётся среднее.
    let parts: Vec<f32> = (1..=6).map(|seed| {
        let g = Game::new(seed);
        g.c.boxes.iter().filter(|b| g.bare(b.0)).count() as f32 / g.c.boxes.len() as f32
    }).collect();
    let mean = parts.iter().sum::<f32>() / parts.len() as f32;
    assert!((0.2..=0.4).contains(&mean) && parts.iter().all(|p| (0.18..=0.43).contains(p)), "пусты {parts:?}");
}
