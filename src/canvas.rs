//! Размер картинки, предел кадров и осторожный запуск: то, что бережёт видеокарту.
//!
//! Мир рисуется в картинку меньше экрана и растягивается на него, а надписи и кнопки рисует вторая камера, поэтому они
//! остаются чёткими. При полном размере второй камеры нет, и всё идёт прямо в окно.
use crate::{
    Phase,
    chunks::Chunks,
    menu::Menu,
    player::Eye,
    quality::{Opt, Quality},
    shot::Shots,
    ui::{Fonts, full},
};
use bevy::{
    app::AppExit,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{Render, RenderApp, render_resource::{PipelineCache, TextureFormat}},
    window::AppLifecycle,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant},
};

/// Камера надписей.
#[derive(Component)]
struct Front;
/// Картинка мира во весь экран.
#[derive(Component)]
pub struct Picture;

/// Доля стороны экрана, до которой дошла автоподстройка.
#[derive(Resource)]
struct Auto {
    part: f32,
    /// Сколько секунд и кадров копится среднее.
    time: f32,
    frames: u32,
}
/// Замер на компьютере с настройками и возможностями телефона, ключ `--phone`.
pub static AS_PHONE: AtomicBool = AtomicBool::new(false);
pub fn phone() -> bool {
    cfg!(target_os = "android") || AS_PHONE.load(Relaxed)
}
/// С чего автоподстройка начинает и ниже чего не опускается.
pub fn first(phone: bool) -> f32 {
    if phone { 0.7 } else { 1.0 }
}
const LEAST: f32 = 0.4;
impl Default for Auto {
    fn default() -> Self {
        // Первые секунды партии строится город: по ним о видеокарте судить нельзя.
        Auto { part: first(phone()), time: -8.0, frames: 0 }
    }
}

/// Размер картинки для окна такого размера. На телефоне больше 1080 строк не бывает: на маленьком экране их не видно, а греют они сильно.
pub fn size(window: UVec2, part: f32, phone: bool) -> UVec2 {
    let most = if phone { (1080.0 / window.y.max(1) as f32).min(1.0) } else { 1.0 };
    // Чётные стороны: половинные картинки свечения делятся нацело.
    (window.as_vec2() * most * part / 2.0).round().as_uvec2().max(UVec2::splat(32)) * 2
}

fn setup(mut commands: Commands) {
    commands.spawn((Front, Camera2d, Camera { order: 1, is_active: false, ..default() }, Msaa::Off));
    commands.spawn((Picture, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), display: Display::None, ..default() }, ImageNode::default(), GlobalZIndex(i32::MIN), Pickable::IGNORE));
}

fn fit(
    mut commands: Commands,
    quality: Res<Quality>,
    auto: Res<Auto>,
    window: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut eye: Single<(Entity, &mut RenderTarget), With<Eye>>,
    mut front: Single<(Entity, &mut Camera), With<Front>>,
    mut picture: Single<(&mut Node, &mut ImageNode), With<Picture>>,
    mut was: Local<Option<Option<UVec2>>>,
) {
    let full = window.physical_size();
    // Свёрнутое окно без размера.
    if full.min_element() < 64 {
        return;
    }
    let to = size(full, quality.part().unwrap_or(auto.part), phone());
    let small = to.y + 2 < full.y;
    let want = small.then_some(to);
    if was.replace(want) == Some(want) {
        return;
    }
    front.1.is_active = small;
    picture.0.display = if small { Display::Flex } else { Display::None };
    if small {
        let image = images.add(Image::new_target_texture(to.x, to.y, TextureFormat::Rgba8UnormSrgb, None));
        *eye.1 = RenderTarget::Image(ImageRenderTarget { handle: image.clone(), scale_factor: 1.0 });
        picture.1.image = image;
        commands.entity(eye.0).remove::<IsDefaultUiCamera>();
        commands.entity(front.0).insert(IsDefaultUiCamera);
    } else {
        *eye.1 = RenderTarget::default();
        picture.1.image = default();
        commands.entity(front.0).remove::<IsDefaultUiCamera>();
        commands.entity(eye.0).insert(IsDefaultUiCamera);
    }
}

/// Не хватает кадров — картинка становится меньше. Обратно она не растёт, иначе прыгала бы туда-сюда.
fn adapt(quality: Res<Quality>, time: Res<Time<Real>>, mut a: ResMut<Auto>) {
    if quality.part().is_some() {
        return;
    }
    // Одиночная заминка (сохранение, свёрнутая игра) ничего не говорит о видеокарте.
    let dt = time.delta_secs();
    if dt > 0.25 {
        return;
    }
    a.time += dt;
    if a.time < 0.0 {
        return;
    }
    a.frames += 1;
    if a.time > 3.0 {
        let mean = a.time / a.frames as f32;
        let goal = 1.0 / quality.rate().unwrap_or(60.0).min(60.0);
        if mean > goal * 1.25 && a.part > LEAST {
            a.part = (a.part * 0.85).max(LEAST);
            info!("кадр {:.1} мс: картинка теперь {:.0}% экрана", mean * 1000.0, a.part * 100.0);
        }
        (a.time, a.frames) = (0.0, 0);
    }
}

/// Предел кадров: остаток времени игра спит, и телефон не греется впустую.
fn hold(quality: Res<Quality>, mut next: Local<Option<Instant>>) {
    let Some(rate) = quality.rate() else { return };
    let step = Duration::from_secs_f32(1.0 / rate);
    let now = Instant::now();
    let due = next.filter(|t| *t + step > now).unwrap_or(now);
    if due > now {
        std::thread::sleep(due - now);
    }
    *next = Some(due + step);
}

/// Сколько кадров подряд видеокарте нечего готовить. Пока она собирает шейдеры, вместо домов видно пустое место.
static QUIET: AtomicU32 = AtomicU32::new(0);
pub fn drawn() -> bool {
    QUIET.load(Relaxed) > 3
}
fn count(cache: Res<PipelineCache>) {
    if cache.waiting_pipelines().next().is_some() {
        QUIET.store(0, Relaxed);
    } else {
        QUIET.fetch_add(1, Relaxed);
    }
}
/// Занавес: новую партию показываем, когда вокруг всё построено и нарисовано.
#[derive(Component, Default)]
pub struct Curtain(f32);
/// Дольше стольких секунд занавес не держим, что бы ни случилось.
const LONGEST: f32 = 12.0;
fn draw_curtain(mut commands: Commands, f: Res<Fonts>, menu: Res<Menu>, back: Res<crate::menu::Back>) {
    commands.spawn((Curtain(0.0), full(), GlobalZIndex(10), crate::menu::waiting_sheet(&back))).with_children(|p| crate::menu::waiting_text(p, &f, menu.setup.seed));
}
fn open_curtain(mut commands: Commands, time: Res<Time<Real>>, chunks: Res<Chunks>, mut all: Query<(Entity, &mut Curtain)>) {
    for (e, mut c) in &mut all {
        c.0 += time.delta_secs();
        if c.0 > LONGEST || c.0 > 0.3 && chunks.settled() && drawn() {
            commands.entity(e).despawn();
        }
    }
}

/// Отметка «партия идёт». Если она осталась с прошлого запуска, игра закрылась не сама.
fn mark() -> PathBuf {
    save::home().join("running.txt")
}
fn note(on: bool) {
    // Без отметки игра работает так же, только не узнает о вылете.
    _ = if on { std::fs::create_dir_all(save::home()).and_then(|()| std::fs::write(mark(), "")) } else { std::fs::remove_file(mark()) };
}
pub fn recover(mut quality: ResMut<Quality>, mut menu: ResMut<Menu>) {
    if !mark().exists() {
        return;
    }
    note(false);
    if quality.lightest() {
        return;
    }
    *quality = Quality::careful();
    menu.warning = Some("В прошлый раз игра закрылась сама. Графика убавлена, вернуть её можно в настройках".into());
}
fn watch(phase: Res<State<Phase>>, mut life: MessageReader<AppLifecycle>, mut exit: MessageReader<AppExit>) {
    // Свёрнутую игру система может закрыть в любой момент, и это не вылет.
    for l in life.read() {
        match l {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => note(false),
            AppLifecycle::Running | AppLifecycle::WillResume if *phase.get() == Phase::Play => note(true),
            _ => {}
        }
    }
    if exit.read().next().is_some() {
        note(false);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Auto>().add_systems(Startup, setup).add_systems(PostUpdate, fit.before(bevy::ui::UiSystems::Prepare).before(bevy::camera::CameraUpdateSystems));
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.add_systems(Render, count);
    }
    if app.world().get_resource::<Shots>().is_some() {
        return;
    }
    app.add_systems(OnEnter(Phase::Play), |mut a: ResMut<Auto>| (a.time, a.frames) = (Auto::default().time, 0)).add_systems(Update, adapt.run_if(in_state(Phase::Play))).add_systems(Last, hold);
    app.add_systems(OnEnter(Phase::Play), draw_curtain).add_systems(OnExit(Phase::Play), |mut commands: Commands, all: Query<Entity, With<Curtain>>| all.iter().for_each(|e| commands.entity(e).despawn())).add_systems(Update, open_curtain);
    if cfg!(target_os = "android") {
        app.add_systems(PostStartup, recover)
            .add_systems(OnEnter(Phase::Play), || note(true))
            .add_systems(OnExit(Phase::Play), || note(false))
            .add_systems(Last, watch);
    }
    // Настройка сменилась: подстройка начинается заново.
    app.add_systems(Update, |q: Res<Quality>, mut a: ResMut<Auto>, mut was: Local<Option<usize>>| {
        let now = q.get(Opt::Scale);
        if was.replace(now).is_some_and(|w| w != now) {
            *a = Auto { time: -1.0, ..default() };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_is_even_and_smaller() {
        assert_eq!(size(UVec2::new(1920, 1080), 1.0, false), UVec2::new(1920, 1080));
        assert_eq!(size(UVec2::new(1920, 1080), 0.7, false), UVec2::new(1344, 756));
        let s = size(UVec2::new(1367, 769), 0.85, false);
        assert!(s.x.is_multiple_of(2) && s.y.is_multiple_of(2) && s.y < 769, "{s}");
    }
}
