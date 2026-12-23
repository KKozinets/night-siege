use save::{Blocks, Error, Records, Shelf, TOP};
use sim::*;
use std::fs;
use std::path::PathBuf;

/// Своя папка на тест, пустая.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("night-siege-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn shelf_keeps_the_previous_file() {
    let d = dir("shelf");
    let s = Shelf::at(&d);
    assert!(s.list().unwrap().is_empty(), "папки ещё нет, это не ошибка");
    let mut g = Game::new(3);
    let slot = s.free();
    s.write(&slot, &g, "Утро", &[], &Blocks::new()).unwrap();
    assert_ne!(s.free(), slot);
    g.step(0.05, &[]);
    s.write(&slot, &g, "Полдень", &[], &Blocks::new()).unwrap();
    let l = s.read(&slot, Rules::standard()).unwrap();
    assert_eq!((l.meta.name.as_str(), l.older, l.game.digest()), ("Полдень", false, g.digest()));
    // Последний файл испорчен: берётся прошлый.
    let file = d.join(&slot).with_extension("nsave");
    let good = fs::read(&file).unwrap();
    fs::write(&file, &good[..good.len() / 2]).unwrap();
    let l = s.read(&slot, Rules::standard()).unwrap();
    assert_eq!((l.meta.name.as_str(), l.older), ("Утро", true));
    assert_eq!(s.list().unwrap()[0].meta.as_ref().unwrap().name, "Утро", "в списке та запись, которая откроется");
    // Партию продолжили и сохранили: битый файл не вытесняет целую прошлую запись.
    s.write(&slot, &g, "Вечер", &[], &Blocks::new()).unwrap();
    fs::write(&file, b"").unwrap();
    assert_eq!(s.read(&slot, Rules::standard()).unwrap().meta.name, "Утро");
    fs::write(&file, &good[..good.len() / 2]).unwrap();
    // Испорчены обе: открывать нечего, и список это говорит.
    let old = file.with_extension("nsave-old");
    let spare = fs::read(&old).unwrap();
    fs::write(&old, &spare[..spare.len() / 2]).unwrap();
    assert!(matches!(s.list().unwrap()[0].meta, Err(Error::Broken(_))), "в списке видно, что файл повреждён");
    s.remove(&slot).unwrap();
    assert!(s.list().unwrap().is_empty());
    assert!(matches!(s.read(&slot, Rules::standard()), Err(Error::Io(_))));
    for bad in ["", "../x", "a/b", "a\\b", "C:x"] {
        assert!(s.write(bad, &g, "", &[], &Blocks::new()).is_err(), "{bad:?}");
    }
    fs::remove_dir_all(&d).unwrap();
}

fn end(seed: u64, lived: f64, difficulty: Difficulty, end: End) -> Summary {
    let setup = Setup { difficulty, aim: if end == End::Won { sim::Aim::Car } else { sim::Aim::Hold }, ..Setup::new(seed, &Rules::standard()) };
    Summary { setup, end, lived, day: 1, kills: 0, searched: 0, players: vec![Fate { lived, kills: 0, cause: None, flown: false }] }
}

#[test]
fn records_rank_parties() {
    use Difficulty::*;
    let mut r = Records::default();
    let first = r.add(end(1, 100.0, Normal, End::Taken), 1);
    assert!(first.best() && first.before.is_none());
    let worse = r.add(end(2, 50.0, Normal, End::Taken), 2);
    assert_eq!((worse.rank, worse.before), (Some(2), Some(100.0)));
    let better = r.add(end(3, 200.0, Normal, End::Taken), 3);
    assert_eq!((better.best(), better.before), (true, Some(100.0)));
    assert!(r.add(end(4, 10.0, Hard, End::Taken), 4).best(), "у другой сложности своя таблица");
    assert_eq!(r.add(end(3, 150.0, Normal, End::Taken), 5).rank, None, "тот же город, хуже прежнего");
    assert!(r.add(end(3, 250.0, Normal, End::Taken), 6).best());
    let setup = Setup { aim: sim::Aim::Hold, ..Setup::new(0, &Rules::standard()) };
    let top: Vec<f64> = r.top(&setup, 1).iter().map(|e| e.summary.lived).collect();
    assert_eq!(top, [250.0, 100.0, 50.0]);
    assert!(r.top(&setup, 2).is_empty(), "партии вдвоём считаются отдельно");
    for n in 0..20 {
        r.add(end(100 + n, 60.0 + n as f64, Normal, End::Taken), 7);
    }
    assert_eq!(r.top(&setup, 1).len(), TOP);
    assert_eq!(r.add(end(999, 1.0, Normal, End::Taken), 8).rank, None);
    // В «Побеге» лучше тот, кто уехал раньше.
    assert!(r.add(end(1, 900.0, Normal, End::Won), 9).best());
    assert!(r.add(end(2, 600.0, Normal, End::Won), 9).best());
    assert_eq!(r.add(end(3, 700.0, Normal, End::Won), 9).rank, Some(2));
}

#[test]
fn records_file() {
    let d = dir("records");
    let p = d.join("records.ron");
    let mut r = Records::load(&p).unwrap();
    r.add(end(7, 4000.5, Difficulty::Easy, End::Taken), 1_790_000_000);
    r.save(&p).unwrap();
    let setup = Setup { difficulty: Difficulty::Easy, aim: sim::Aim::Hold, ..Setup::new(0, &Rules::standard()) };
    let l = Records::load(&p).unwrap();
    assert_eq!(l.top(&setup, 1), r.top(&setup, 1));
    assert_eq!(l.top(&setup, 1)[0].summary.lived, 4000.5);
    fs::write(&p, "[(at: 1").unwrap();
    assert!(matches!(Records::load(&p), Err(Error::Broken(_))), "испорченная таблица не стирается молча");
    fs::remove_dir_all(&d).unwrap();
}

/// Таблица, записанная первой версией игры, читается и дальше. Этот текст не меняйте: если тест упал, новому полю нужен `#[serde(default)]`.
#[test]
fn old_records_stay_readable() {
    let d = dir("old-records");
    fs::create_dir_all(&d).unwrap();
    let p = d.join("records.ron");
    let text = "[(at: 1790000000, summary: (setup: (seed: 7, day: 20.0, density: 1.0, difficulty: Hard, escape: false), end: Taken, lived: 812.5, day: 1, kills: 3, searched: 12, players: [(lived: 812.5, kills: 3, cause: Some(Thirst))]))]";
    fs::write(&p, text).unwrap();
    let r = Records::load(&p).unwrap();
    let setup = Setup { difficulty: Difficulty::Hard, aim: sim::Aim::Hold, ..Setup::new(1, &Rules::standard()) };
    assert_eq!(r.top(&setup, 1)[0].summary.players[0].cause, Some(Cause::Thirst));
    fs::remove_dir_all(&d).unwrap();
}
