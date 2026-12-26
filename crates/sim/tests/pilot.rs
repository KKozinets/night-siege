//! Сюжет проходим в каждом городе: места есть, до них дойти, а бот без зомби долетает от первой секунды, пользуясь только вводом игрока.
//! Все сиды 1–60: `story 1 60 --check` и `story 1 60 --calm` из crates/hive.
use sim::pilot::{Pilot, Prep};
use sim::scout::Style;
use sim::*;

#[test]
fn story_places_exist_and_can_be_reached() {
    std::thread::scope(|s| {
        for seed in 1..=6 {
            s.spawn(move || assert_eq!(survey::survey(&Game::new(seed)), Vec::<String>::new(), "сид {seed}"));
        }
    });
}

/// В небольшом и большом городе аэродром и вещи тоже на месте, и обочина у полосы свободна.
#[test]
fn every_size_has_its_story() {
    for size in [Size::Small, Size::Large] {
        std::thread::scope(|s| {
            for seed in 1..=3 {
                s.spawn(move || {
                    let g = Game::start(Setup { size, ..Setup::new(seed, &Rules::standard()) }, Rules::standard()).expect("обычные настройки подходят");
                    assert_eq!(survey::survey(&g), Vec::<String>::new(), "{size:?}, сид {seed}");
                });
            }
        });
    }
}

#[test]
fn quiet_city_is_left_by_plane() {
    std::thread::scope(|s| {
        for (seed, prep) in [(1, Prep::default()), (2, Prep { walls: true, lamps: true, stock: 0.0, ..Prep::default() })] {
            s.spawn(move || {
                let mut g = Game::new(seed);
                let mut bot = Pilot::new(Style::Bold, prep);
                while g.end.is_none() && g.time < 1200.0 {
                    g.horde.bodies.iter_mut().for_each(|b| b.mode = Mode::Dead);
                    let i = bot.drive(&g, 0, 0.05, &[]);
                    g.step(0.05, &[i]);
                    g.events.clear();
                    g.fx.clear();
                }
                assert_eq!(g.end, Some(End::Won), "сид {seed}, {:.0} с, {:?}: {}", g.time, g.stage(), bot.plan());
                assert_eq!(g.story.flown, [true]);
                if prep.walls {
                    assert!(g.story_view().is_some_and(|v| v.walled.iter().all(|w| *w)), "ворота и пролом заложены");
                }
            });
        }
    });
}
