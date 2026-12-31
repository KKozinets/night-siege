//! Клиент Night Siege: графика, звук, интерфейс и ввод поверх партии из `session`.
// Запрет системных sin и atan2 бережёт одинаковый ход партии на разных машинах. Здесь они идут только в картинку
// и звук и на ход партии не влияют.
#![allow(clippy::disallowed_methods)]
// Без чёрного окна рядом с игрой: журнал идёт в файл, см. `logbook`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod afar;
mod airfield;
mod acting;
mod arms;
mod beams;
mod belt;
mod blocks;
mod bodies;
mod canvas;
mod cars;
mod chunks;
mod clip;
#[cfg(feature = "dev")]
mod debug;
mod decor;
mod din;
mod drag;
mod drown;
mod dust;
mod dyes;
mod echo;
mod effects;
mod figure;
mod film;
mod finale;
mod fittings;
mod signs;
mod roar;
mod guide;
mod hands;
mod grain;
mod grasp;
mod home;
mod horizon;
mod hull;
mod hud;
mod icons;
mod input;
mod keeper;
mod keys;
mod kit;
mod list;
mod litter;
mod lobby;
mod logbook;
mod look;
mod map;
mod marks;
mod measure;
mod menu;
mod meter;
mod mesher;
mod mist;
mod motion;
mod palms;
mod music;
mod plan;
mod plane;
mod player;
mod props;
mod quality;
mod quest;
mod relief;
mod report;
mod rig;
mod rebound;
mod screens;
mod sculpt;
mod session;
mod settings;
mod shade;
mod shapes;
mod shore;
mod shot;
mod sky;
mod storm;
mod sound;
mod stains;
mod tape;
mod taste;
mod squeeze;
mod sward;
mod textures;
mod touch;
mod trace;
mod trim;
mod ui;
mod usage;
mod voice;
mod water;
mod weather;

use bevy::{
    app::AppExit,
    image::{CompressedImageFormatSupport, CompressedImageFormats},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::{CursorGrabMode, CursorOptions, PresentMode},
};
use input::{Captured, Controls};
use lobby::Lobby;
use look::{BlockMaterial, Looks};
use session::Session;
use ui::Screen;

pub use bevy::app::AppExit as Quit;
pub use menu::Menu;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Phase {
    /// Настройки новой партии, поиск лобби, сбор игроков.
    #[default]
    Menu,
    /// Строится город.
    Loading,
    Play,
}

/// Фоновая подготовка: партия для снимков и, один раз за запуск, текстуры. Город игры строит `net::Client`.
#[derive(Resource, Default)]
struct Loading {
    /// Игра запущена ради снимков.
    auto: bool,
    city: Option<Task<Result<Session, String>>>,
    paint: Option<Task<(Image, Image)>>,
}

fn load(quality: Res<quality::Quality>, mut l: ResMut<Loading>, mut menu: ResMut<Menu>, mut lobby: ResMut<Lobby>, mut next: ResMut<NextState<Phase>>, looks: Option<Res<Looks>>, card: Option<Res<CompressedImageFormatSupport>>) {
    let (pool, setup) = (AsyncComputeTaskPool::get(), menu.setup);
    info!("город {}", setup.seed);
    if l.auto {
        l.city = Some(pool.spawn(async move { Session::here(setup) }));
    } else if lobby.client.is_none()
        && let Err(e) = lobby.solo(setup)
    {
        (menu.error, menu.page) = (Some(e), menu::Page::New);
        next.set(Phase::Menu);
    }
    // Текстуры рисуются один раз и ещё раз, если сменилась их подробность.
    let (side, rich) = (quality.texels(), quality.rich());
    if looks.is_none_or(|l| (l.side, l.rich) != (side, rich)) {
        let pack = card.is_some_and(|c| c.0.contains(CompressedImageFormats::BC));
        l.paint = Some(pool.spawn(async move { textures::paint_all(side, pack) }));
    }
}

fn loaded(mut commands: Commands, quality: Res<quality::Quality>, mut l: ResMut<Loading>, mut images: ResMut<Assets<Image>>, (mut mats, mut waters): (ResMut<Assets<BlockMaterial>>, ResMut<Assets<water::WaterMaterial>>), mut c: ResMut<Controls>, mut menu: ResMut<Menu>, mut lobby: ResMut<Lobby>, keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<Phase>>) {
    if keys.just_pressed(KeyCode::Escape) && !l.auto {
        lobby.leave();
        menu.page = if lobby.alone() { menu::Page::Home } else { menu::Page::Net };
        next.set(Phase::Menu);
        return;
    }
    if let Some((a, b)) = l.paint.as_mut().and_then(check_ready) {
        l.paint = None;
        commands.insert_resource(Looks::new(a, b, &quality, &mut images, &mut mats, &mut waters));
    }
    // Пока красок нет, показывать партию нечем.
    if l.paint.is_some() {
        return;
    }
    let s = match l.city.as_mut().map(check_ready) {
        None => lobby::arrived(&mut lobby),
        Some(None) => None,
        Some(Some(s)) => {
            l.city = None;
            s.inspect_err(|e| {
                (menu.error, menu.page) = (Some(e.clone()), menu::Page::New);
                next.set(Phase::Menu);
            })
            .ok()
        }
    };
    if let Some(s) = s {
        let me = s.now().people[s.me()];
        *c = Controls::default();
        (c.yaw, c.pitch) = (me.yaw, me.pitch);
        commands.insert_resource(s);
        next.set(Phase::Play);
    }
}

/// Курсор принадлежит игре, пока поверх неё ничего не открыто.
fn capture(screen: Res<Screen>, curtain: Query<(), With<canvas::Curtain>>, s: Option<ResMut<Session>>, phase: Res<State<Phase>>, mut on: ResMut<Captured>, mut cursor: Single<(&mut CursorOptions, &Window)>, mut time: ResMut<Time<Virtual>>) {
    let playing = *phase.get() == Phase::Play && s.as_ref().is_some_and(|s| s.now().summary.is_none());
    // Под занавесом города ещё не видно: ни игрок, ни мёртвые не ходят.
    let hidden = !curtain.is_empty();
    let want = playing && *screen == Screen::Game && cursor.1.focused && !hidden;
    if on.0 != want {
        on.0 = want;
        // На телефоне курсора нет.
        if cfg!(not(target_os = "android")) {
            cursor.0.visible = !want;
            cursor.0.grab_mode = if want { CursorGrabMode::Locked } else { CursorGrabMode::None };
        }
    }
    // Одиночная партия на паузе стоит. Пока строится город, время тоже не копится.
    let still = playing && (hidden || matches!(*screen, Screen::Pause | Screen::Help | Screen::Settings | Screen::Letter | Screen::Snap | Screen::Report)) && s.as_ref().is_some_and(|s| s.pausable());
    if still != time.is_paused() {
        if still { time.pause() } else { time.unpause() }
        if let Some(mut s) = s {
            s.pause(still);
        }
    }
}

// Вход для Android живёт в пакете android/: он собирает этот же файл библиотекой.
#[cfg_attr(target_os = "android", bevy_main)]
fn main() -> AppExit {
    let args = match shot::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return AppExit::error();
        }
    };
    // Финальную сцену показывают без сервера: партия стоит, пока она идёт.
    let auto = !args.shots.is_empty() || args.reel.is_some();
    if !auto {
        logbook::watch();
    }
    // С номером города в командной строке партия начинается сразу, без него — с настроек и случайного города.
    let ready = args.reel.is_some() || args.seed.is_some() && !auto || args.shots.first().is_some_and(|s| !s.menu());
    let seed = args.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() % 1_000_000));
    let window = Window { title: "Night Siege".into(), resolution: args.size.into(), present_mode: if args.shots.iter().any(shot::Shot::timed) { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync }, ..default() };
    let mut app = App::new();
    let mut log = bevy::log::LogPlugin::default();
    if !auto {
        log.custom_layer = logbook::layer;
    }
    let plugins = DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }).set(log);
    // Осторожное рисование для Mali и после вылета: его включает android/java/night/siege/Game.java, на компьютере — переменная.
    // Драйвер Mali падает, когда шейдеры собирают два потока сразу, поэтому фоновый поток один. Список мешей готовит
    // процессор, а не вычислительный шейдер: этот путь у Bevy для старых видеокарт.
    let plain = std::env::var_os("NIGHT_SIEGE_PLAIN").is_some();
    let plugins = if !plain {
        plugins
    } else {
        use bevy::app::{TaskPoolOptions, TaskPoolPlugin};
        let mut o = TaskPoolOptions::default();
        o.async_compute.max_threads = 1;
        plugins.set(TaskPoolPlugin { task_pool_options: o })
    };
    // Драйверы телефонов заявляют больше, чем выдерживают: просим только то, без чего картинки не будет.
    canvas::AS_PHONE.store(args.phone, std::sync::atomic::Ordering::Relaxed);
    let plugins = if !canvas::phone() {
        plugins
    } else {
        use bevy::render::{RenderPlugin, settings::{MemoryHints, RenderCreation, WgpuFeatures as F, WgpuSettings}};
        let plain = F::TEXTURE_COMPRESSION_ASTC | F::TEXTURE_COMPRESSION_ETC2 | F::DEPTH_CLIP_CONTROL | F::RG11B10UFLOAT_RENDERABLE | F::FLOAT32_FILTERABLE | F::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        // Счётчики нужны только замеру на компьютере.
        let plain = if args.phone { plain | F::TIMESTAMP_QUERY | F::TIMESTAMP_QUERY_INSIDE_ENCODERS | F::TIMESTAMP_QUERY_INSIDE_PASSES | F::PIPELINE_STATISTICS_QUERY } else { plain };
        let gpu = WgpuSettings { disabled_features: Some(F::all() - plain), memory_hints: MemoryHints::MemoryUsage, ..default() };
        plugins.set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(gpu)), ..default() })
    };
    app.add_plugins(plugins);
    if plain {
        use bevy::render::{RenderApp, RenderStartup, batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport}, init_gpu_resource};
        let none = || GpuPreprocessingSupport { max_supported_mode: GpuPreprocessingMode::None };
        let r = app.sub_app_mut(RenderApp);
        // Bevy смотрит на это дважды: когда заводит системы и когда получает видеокарту, и второй раз решает заново.
        r.insert_resource(none());
        r.add_systems(RenderStartup, (move |mut s: ResMut<GpuPreprocessingSupport>| *s = none()).after(init_gpu_resource::<GpuPreprocessingSupport>));
    }
    app
        .insert_resource({
            let mut menu = Menu::new(seed);
            menu.setup.size = args.town;
            menu
        })
        .insert_resource(Loading { auto, ..default() })
        .init_resource::<Controls>()
        .init_resource::<Captured>()
        .insert_state(if ready { Phase::Loading } else { Phase::Menu })
        .insert_resource(args.quality)
        .add_plugins(((quality::plugin, rig::plugin, canvas::plugin), look::plugin, (chunks::plugin, horizon::plugin), (player::plugin, hands::plugin), (sky::plugin, (mist::plugin, storm::plugin, drown::plugin), water::plugin, trace::plugin), bodies::plugin, (props::plugin, (effects::plugin, stains::plugin), weather::plugin, fittings::plugin), (ui::plugin, settings::plugin), (menu::plugin, lobby::plugin), hud::plugin, (screens::plugin, drag::plugin, map::plugin), (sound::plugin, music::plugin), keys::plugin, shot::plugin(args.shots)))
        .add_plugins((finale::plugin, signs::plugin, marks::plugin, list::plugin, dust::plugin, din::plugin, meter::plugin, plane::plugin, airfield::plugin, shade::plugin, beams::plugin, rebound::plugin, report::plugin))
        .insert_resource(settings::Open(args.tab, args.more))
        .add_plugins(touch::plugin(args.touch, args.notch))
        .add_systems(OnEnter(Phase::Loading), load)
        .add_systems(Update, loaded.run_if(in_state(Phase::Loading)));
    #[cfg(feature = "dev")]
    app.add_plugins(debug::plugin);
    if let Some(from) = args.reel {
        app.insert_resource(finale::Reel { from });
    }
    if auto {
        if args.reel.is_none() {
            app.insert_resource(settings::Settings::silent());
        }
    } else {
        app.add_plugins(logbook::plugin);
        app.add_systems(PreUpdate, (capture, input::gather, lobby::play.run_if(in_state(Phase::Play)), lobby::drive.run_if(not(in_state(Phase::Play)))).chain().after(bevy::input::InputSystems));
    }
    app.run()
}
