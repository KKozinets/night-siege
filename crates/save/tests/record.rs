use horde::{Task, around};
use save::{Error, Recorder, Replay, Verdict};
use sim::bot::{Bot, Drive};
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;

/// Партия вдвоём с разумом-программой: он посылает стаи к людям, делит и сливает их. Второй человек входит позже.
fn play(seed: u64, steps: u32) -> (Game, Vec<u8>) {
    let r = Rules::standard();
    let mut g = Game::start(Setup::new(seed, &r), r).unwrap();
    let mut rec = Recorder::new(vec![], &g).unwrap();
    let mut bots = [Bot::new(), Bot::new()];
    for n in 0..steps {
        if n == 60 {
            rec.join(&mut g);
        }
        let mut inputs = vec![];
        for (k, b) in bots.iter_mut().enumerate().take(g.players.len()) {
            inputs.push(match b.drive(&g, k, DT) {
                Drive::Step(i) => i,
                Drive::Lift(i) => {
                    let mut p = g.players[k].p;
                    p[1] += 1.0;
                    rec.place(&mut g, k, p);
                    i
                }
                Drive::Skip => Input::idle(&g.players[k]),
            });
        }
        // Шаг не всегда ровный: так бывает при просадке кадров.
        let dt = if n % 50 == 0 { DT * 1.3 } else { DT };
        rec.step(&mut g, dt, &inputs, |g| {
            g.events.clear();
            let k = (n / 40) as usize;
            // Пока человек падает с крыши, идти к нему некуда.
            if n % 40 == 5 && k < g.horde.groups.len() && let Some(at) = g.nav.snap(cell(g.players[0].p)) {
                let spots = around(&g.nav, at, 20, 2);
                g.horde.order(&mut g.rng, k, Task::Go, "к человеку".into(), spots, None);
                if k % 5 == 4 {
                    g.horde.split(k);
                    g.horde.merge(k - 1, k);
                }
            }
        });
    }
    let data = rec.finish(&mut g).unwrap();
    (g, data)
}

#[test]
fn replay_is_exact() {
    let (g, data) = play(2, 1800);
    let mut r = Replay::open(data, Rules::standard()).unwrap();
    assert_eq!(r.run(), Verdict::Same);
    assert_eq!((r.steps, r.game.digest(), r.game.lived), (1800, g.digest(), g.lived));
}

/// Игра упала посреди партии: до обрыва запись повторяется.
#[test]
fn cut_recording_still_plays() {
    let (_, data) = play(3, 300);
    let half = data[..data.len() - 700].to_vec();
    let mut r = Replay::open(half, Rules::standard()).unwrap();
    assert_eq!(r.run(), Verdict::Cut);
    assert!((200..300).contains(&r.steps), "{}", r.steps);
}

/// Повтор замечает расхождение и называет место с точностью до секунды.
#[test]
fn difference_is_found() {
    let (_, data) = play(3, 300);
    let mut r = Replay::open(data, Rules::standard()).unwrap();
    for _ in 0..100 {
        assert_eq!(r.step(), None);
    }
    r.game.players[0].food += 0.01;
    assert!(matches!(r.run(), Verdict::Differs { step: 120, .. }));
}

#[test]
fn wrong_files_are_refused() {
    let (_, data) = play(3, 30);
    assert_eq!(Replay::open(b"hello".to_vec(), Rules::standard()).err(), Some(Error::Foreign));
    assert!(matches!(Replay::open(data[..500].to_vec(), Rules::standard()).err(), Some(Error::Broken(_))));
    let mut other = Rules::standard();
    other.print ^= 1;
    assert_eq!(Replay::open(data, other).err(), Some(Error::Rules));
}
