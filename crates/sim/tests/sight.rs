//! Зрение тел на сцене: ровная площадка высоко над городом, одно тело смотрит на одного человека (Z-03).
use sim::*;
use world::*;

const DT: f32 = 1.0 / 30.0;
/// Пол площадки; стоят на Y + 1. Выше крыш, поэтому над головой пусто.
const Y: i32 = 62;
const X: i32 = 400;
const Z: i32 = 400;
const DAY: f32 = 12.0;
const NIGHT: f32 = 0.0;

struct Scene {
    g: Game,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pose {
    Stand,
    Crouch,
    Prone,
    Lamp,
    CrouchLamp,
}
use Pose::*;

impl Scene {
    fn new() -> Self {
        let mut g = Game::new(3);
        for z in Z - 4..=Z + 4 {
            for x in X - 4..=X + 80 {
                g.c.w.set([x, Y, z], B::Concrete);
                for y in Y + 1..Y + 5 {
                    g.c.w.set([x, y, z], B::Air);
                }
            }
        }
        for b in &mut g.horde.bodies[1..] {
            b.p = [8.5, 9.0, 8.5];
        }
        // Обычное тело: слепому и зоркому свои пределы.
        g.horde.bodies[0].breed = Breed::Plain;
        g.horde.groups.iter_mut().for_each(|g| g.arrived = true);
        Scene { g }
    }
    /// За сколько секунд тело в d клетках узнаёт человека; None — за полминуты не узнало.
    fn notices(&mut self, clock: f32, pose: Pose, d: f32) -> Option<f32> {
        self.facing(clock, pose, d, true)
    }
    fn facing(&mut self, clock: f32, pose: Pose, d: f32, ahead: bool) -> Option<f32> {
        let g = &mut self.g;
        let at = [X as f32 + 0.5, (Y + 1) as f32, Z as f32 + 0.5];
        let input = Input { crouch: matches!(pose, Crouch | CrouchLamp), crawl: pose == Prone, light: matches!(pose, Lamp | CrouchLamp), ..Input::idle(&g.players[0]) };
        g.players[0].p = at;
        g.players[0].hp = 100.0;
        let b = &mut g.horde.bodies[0];
        (b.mode, b.target, b.aware, b.sees) = (Mode::Duty, None, 0.0, false);
        for n in 0..900 {
            g.clock = clock;
            g.players[0].p = at;
            let b = &mut g.horde.bodies[0];
            b.p = [at[0] + d, at[1], at[2]];
            // Лицом к человеку, на запад, или спиной.
            b.yaw = if ahead { math::atan2(1.0, 0.0) } else { math::atan2(-1.0, 0.0) };
            g.step(DT, &[input]);
            if g.horde.bodies[0].mode == Mode::Chase {
                return Some(n as f32 * DT);
            }
        }
        None
    }
    fn wall(&mut self, x: i32, b: B) {
        for z in Z - 4..=Z + 4 {
            self.g.c.w.set([x, Y + 1, z], b);
        }
    }
}

#[test]
fn daylight_and_pose_change_how_far_a_human_is_seen() {
    let mut s = Scene::new();
    // Время суток, поза, откуда замечают, откуда уже нет.
    for (clock, pose, seen, hidden) in [
        (DAY, Stand, 38.0, 42.0),
        (DAY, Crouch, 16.0, 20.0),
        (DAY, Prone, 11.0, 13.0),
        (DAY, Lamp, 38.0, 42.0),
        (NIGHT, Stand, 11.0, 13.0),
        (NIGHT, Crouch, 5.0, 7.0),
        (NIGHT, Prone, 3.0, 4.2),
        // Фонарь выдаёт в любой позе.
        (NIGHT, Lamp, 60.0, 64.0),
        (NIGHT, CrouchLamp, 60.0, 64.0),
    ] {
        assert!(s.notices(clock, pose, seen).is_some(), "{clock} ч, {pose:?}: не замечен с {seen}");
        assert_eq!(s.notices(clock, pose, hidden), None, "{clock} ч, {pose:?}: замечен с {hidden}");
    }
}

/// Критерий Z-03.
#[test]
fn crouching_at_night_is_safe_from_fifteen_blocks() {
    let mut s = Scene::new();
    assert_eq!(s.notices(NIGHT, Crouch, 15.0), None);
}

#[test]
fn point_blank_is_always_noticed_but_not_from_behind_at_once() {
    let mut s = Scene::new();
    let t = s.notices(NIGHT, Crouch, 1.3).expect("в упор перед телом");
    assert!(t < 1.0, "в упор узнаёт за {t} с");
    let back = s.facing(NIGHT, Crouch, 1.3, false).expect("за спиной рано или поздно почует");
    assert!(back > 2.0, "подкрасться сзади нельзя: замечен за {back} с");
}

#[test]
fn low_cover_hides_only_the_crouched() {
    let mut s = Scene::new();
    s.wall(X + 1, B::Crate);
    for d in [2.0, 4.0, 10.0, 16.0] {
        assert_eq!(s.notices(DAY, Crouch, d), None, "присевший за ящиком виден с {d}");
        assert!(s.notices(DAY, Stand, d).is_some(), "стоящий за ящиком не виден с {d}");
    }
}

/// Прежде присед ночью не менял дальность вовсе.
#[test]
fn crouching_always_shortens_the_range() {
    let mut s = Scene::new();
    for clock in [0.0, 5.5, 6.0, 6.5, 12.0, 20.0, 21.0] {
        s.g.clock = clock;
        s.g.players[0].p = [X as f32 + 0.5, (Y + 1) as f32, Z as f32 + 0.5];
        s.g.players[0].crouch = false;
        let stand = s.g.seen_from(0);
        s.g.players[0].crouch = true;
        let crouch = s.g.seen_from(0);
        assert!(crouch <= stand * 0.55, "{clock} ч: стоя {stand}, присев {crouch}");
    }
}

/// Дым над огнём закрывает человека, но не того, к кому подошли вплотную, и не того, кто стоит в стороне от огня.
#[test]
fn smoke_hides_whoever_is_behind_it() {
    let mut s = Scene::new();
    let mid = |x: f32| [X as f32 + x, (Y + 1) as f32, Z as f32 + 0.5];
    s.g.fires.push(Fire { p: mid(8.0), t: 1e6, by: 0 });
    assert_eq!(s.notices(DAY, Stand, 16.0), None, "видно сквозь дым");
    assert!(s.notices(DAY, Stand, 5.0).is_some(), "огонь позади тела, а дым мешает");
    s.g.fires[0].p[2] += 4.0;
    assert!(s.notices(DAY, Stand, 16.0).is_some(), "огонь в стороне, а дым мешает");
}
