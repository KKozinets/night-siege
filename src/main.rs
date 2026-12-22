//! Клиент Night Siege: графика, звук, интерфейс и ввод поверх партии из `session`.
// Запрет системных sin и atan2 бережёт одинаковый ход партии на разных машинах. Здесь они идут только в картинку
// и звук и на ход партии не влияют.
#![allow(clippy::disallowed_methods)]

mod about;
mod arms;
mod blocks;
mod bodies;
mod chunks;
mod effects;
mod hud;
mod icons;
mod input;
mod look;
mod menu;
mod mesher;
mod player;
mod props;
mod screens;
mod session;
mod shapes;
mod shot;
mod sky;
mod sound;
mod textures;
mod ui;

use bevy::{
    app::AppExit,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::{CursorGrabMode, CursorOptions, PresentMode},
};
use input::{Captured, Controls};
use look::{BlockMaterial, Looks};
use session::Session;
use ui::Screen;

pub use bevy::app::AppExit as Quit;
pub use menu::Menu;

/// Шагов партии в секунду.
const TICK: f64 = 30.0;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Phase {
    /// Настройки новой партии.
    #[default]
    Menu,
    /// Строится город.
    Loading,
    Play,
}

/// Фоновая подготовка: город и, один раз за запуск, текстуры.
#[derive(Resource, Default)]
struct Loading {
    city: Option<Task<Result<Session, String>>>,
    paint: Option<Task<(Image, Image)>>,
}

fn load(mut l: ResMut<Loading>, menu: Res<Menu>, looks: Option<Res<Looks>>) {
    let (pool, setup) = (AsyncComputeTaskPool::get(), menu.setup);
    info!("город {}", setup.seed);
    l.city = Some(pool.spawn(async move { Session::start(setup) }));
    if looks.is_none() {
        l.paint = Some(pool.spawn(async { textures::paint_all() }));
    }
}

fn loaded(mut commands: Commands, mut l: ResMut<Loading>, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<BlockMaterial>>, mut c: ResMut<Controls>, mut menu: ResMut<Menu>, mut next: ResMut<NextState<Phase>>) {
    if let Some((a, b)) = l.paint.as_mut().and_then(check_ready) {
        l.paint = None;
        commands.insert_resource(Looks::new(a, b, &mut images, &mut mats));
    }
    if l.paint.is_none()
        && let Some(s) = l.city.as_mut().and_then(check_ready) {
            l.city = None;
            menu.error = s.as_ref().err().cloned();
            let Ok(s) = s else {
                menu.page = menu::Page::New;
                next.set(Phase::Menu);
                return;
            };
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
    // Для разбора жалоб: RUST_LOG=night_siege=debug пишет, где игрок и что ему предлагают.
    let (v, p) = (s.now(), &s.now().people[s.me()]);
    debug!("место {:.2},{:.2},{:.2} взгляд {:.3},{:.3} здоровье {:.0} оружие {:?} действие {:?} подсказка {:?}", p.p[0], p.p[1], p.p[2], p.yaw, p.pitch, v.me.hp, p.weapon, v.me.act.as_ref().map(|a| a.1), v.me.hint);
}

/// Курсор принадлежит игре, пока поверх неё ничего не открыто.
fn capture(screen: Res<Screen>, s: Option<Res<Session>>, phase: Res<State<Phase>>, mut on: ResMut<Captured>, mut cursor: Single<(&mut CursorOptions, &Window)>, mut time: ResMut<Time<Virtual>>) {
    let playing = *phase.get() == Phase::Play && s.as_ref().is_some_and(|s| s.now().summary.is_none());
    let want = playing && *screen == Screen::Game && cursor.1.focused;
    if on.0 != want {
        on.0 = want;
        cursor.0.visible = !want;
        cursor.0.grab_mode = if want { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
    // Одиночная партия на паузе стоит. Пока строится город, время тоже не копится.
    let still = playing && matches!(*screen, Screen::Pause | Screen::Help) && s.is_some_and(|s| s.pausable());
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
    // С номером города в командной строке партия начинается сразу, без него — с настроек и случайного города.
    let ready = args.seed.is_some() && !auto || args.shots.first().is_some_and(|s| !s.menu());
    let seed = args.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() % 1_000_000));
    let window = Window { title: "Night Siege".into(), resolution: args.size.into(), present_mode: PresentMode::AutoVsync, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .insert_resource(Time::<Fixed>::from_hz(TICK))
        .insert_resource(Menu::new(seed))
        .init_resource::<Loading>()
        .init_resource::<Controls>()
        .init_resource::<Captured>()
        .insert_state(if ready { Phase::Loading } else { Phase::Menu })
        .add_plugins((look::plugin, chunks::plugin, player::plugin, sky::plugin, bodies::plugin, (props::plugin, effects::plugin), ui::plugin, menu::plugin, hud::plugin, screens::plugin, sound::plugin, shot::plugin(args.shots)))
        .add_systems(OnEnter(Phase::Loading), load)
        .add_systems(Update, loaded.run_if(in_state(Phase::Loading)));
    if !auto {
        app.add_systems(PreUpdate, (capture, input::gather).chain().after(bevy::input::InputSystems)).add_systems(FixedUpdate, step.run_if(in_state(Phase::Play)));
    }
    app.run()
}
