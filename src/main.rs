//! Клиент Night Siege: графика, звук, интерфейс и ввод поверх партии из `session`.
// Запрет системных sin и atan2 бережёт одинаковый ход партии на разных машинах. Здесь они идут только в картинку
// и звук и на ход партии не влияют.
#![allow(clippy::disallowed_methods)]

mod blocks;
mod bodies;
mod chunks;
mod hud;
mod input;
mod look;
mod mesher;
mod player;
mod session;
mod shapes;
mod shot;
mod sky;
mod sound;
mod textures;

use bevy::{
    app::AppExit,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::{CursorGrabMode, CursorOptions, PresentMode},
};
use hud::Screen;
use input::{Captured, Controls};
use look::{BlockMaterial, Looks};
use session::Session;

pub use bevy::app::AppExit as Quit;

/// Шагов партии в секунду.
const TICK: f64 = 30.0;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Phase {
    /// Строится город.
    #[default]
    Loading,
    Play,
}

/// Номер города следующей партии.
#[derive(Resource)]
pub struct Seed(pub u64);

/// Фоновая подготовка: город и, один раз за запуск, текстуры.
#[derive(Resource, Default)]
struct Loading {
    city: Option<Task<Session>>,
    paint: Option<Task<(Image, Image)>>,
}

fn load(mut l: ResMut<Loading>, seed: Res<Seed>, looks: Option<Res<Looks>>) {
    let (pool, seed) = (AsyncComputeTaskPool::get(), seed.0);
    info!("город {seed}");
    l.city = Some(pool.spawn(async move { Session::new(seed) }));
    if looks.is_none() {
        l.paint = Some(pool.spawn(async { textures::paint_all() }));
    }
}

fn loaded(mut commands: Commands, mut l: ResMut<Loading>, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<BlockMaterial>>, mut c: ResMut<Controls>, mut next: ResMut<NextState<Phase>>) {
    if let Some((a, b)) = l.paint.as_mut().and_then(check_ready) {
        l.paint = None;
        commands.insert_resource(Looks::new(a, b, &mut images, &mut mats));
    }
    if l.paint.is_none()
        && let Some(s) = l.city.as_mut().and_then(check_ready) {
            l.city = None;
            let me = s.now().people[s.me()];
            *c = Controls::default();
            (c.yaw, c.pitch) = (me.yaw, me.pitch);
            commands.insert_resource(s);
            next.set(Phase::Play);
        }
}

/// Шаг партии с тем, что нажато с прошлого шага.
pub fn step(mut s: ResMut<Session>, mut c: ResMut<Controls>) {
    s.step((1.0 / TICK) as f32, c.take());
}

/// Курсор принадлежит игре, пока поверх неё ничего не открыто.
fn capture(screen: Res<Screen>, s: Option<Res<Session>>, phase: Res<State<Phase>>, mut on: ResMut<Captured>, mut cursor: Single<(&mut CursorOptions, &Window)>, mut time: ResMut<Time<Virtual>>) {
    let playing = *phase.get() == Phase::Play && s.as_ref().is_some_and(|s| s.now().end.is_none());
    let want = playing && *screen == Screen::Game && cursor.1.focused;
    if on.0 != want {
        on.0 = want;
        cursor.0.visible = !want;
        cursor.0.grab_mode = if want { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
    // Одиночная партия на паузе стоит. Пока строится город, время тоже не копится.
    let still = playing && *screen == Screen::Pause && s.is_some_and(|s| s.pausable());
    if still != time.is_paused() {
        if still { time.pause() } else { time.unpause() }
    }
}

fn main() -> AppExit {
    let args = match shot::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return AppExit::error();
        }
    };
    let auto = !args.shots.is_empty();
    // Без номера каждый запуск — новый город.
    let seed = args.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()));
    let window = Window { title: "Night Siege".into(), resolution: (1280, 720).into(), present_mode: PresentMode::AutoVsync, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .insert_resource(Time::<Fixed>::from_hz(TICK))
        .insert_resource(Seed(seed))
        .init_resource::<Loading>()
        .init_resource::<Controls>()
        .init_resource::<Captured>()
        .init_state::<Phase>()
        .add_plugins((look::plugin, chunks::plugin, player::plugin, sky::plugin, bodies::plugin, hud::plugin, sound::plugin, shot::plugin(args.shots)))
        .add_systems(OnEnter(Phase::Loading), load)
        .add_systems(Update, loaded.run_if(in_state(Phase::Loading)));
    if !auto {
        app.add_systems(PreUpdate, (capture, input::gather).chain().after(bevy::input::InputSystems)).add_systems(FixedUpdate, step.run_if(in_state(Phase::Play)));
    }
    app.run()
}
