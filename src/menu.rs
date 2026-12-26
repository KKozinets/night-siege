//! Главное меню, создание партии (город и его размер, сутки, улей, сложность, режим, P-03) и экран загрузки.
use crate::{Phase, icons::Icons, keeper::{ago, label, saves}, lobby::{Lobby, save_name}, ui::*};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};
use lang::t;
use sim::{DIFFICULTIES, Rules, SIZES, Setup, Size};

/// Ступени настроек. Границы даёт `sim`, за них ступень не выйдет.
const DAYS: [f32; 8] = [10.0, 15.0, 20.0, 30.0, 45.0, 60.0, 90.0, 120.0];
const CROWDS: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
/// Столько цифр в номере города можно набрать.
const DIGITS: usize = 9;

/// Настройки следующей партии.
#[derive(Resource)]
pub struct Menu {
    pub setup: Setup,
    /// Почему партия не началась.
    pub error: Option<String>,
    /// Что игра изменила сама и почему.
    pub warning: Option<String>,
    pub page: Page,
    /// Сохранения, новые сверху, и то, которое просят удалить.
    pub saves: Vec<save::Slot>,
    doomed: Option<usize>,
    rules: Rules,
}
impl Menu {
    pub fn new(seed: u64) -> Self {
        let rules = Rules::standard();
        Menu { setup: Setup::new(seed, &rules), error: None, warning: None, page: Page::Home, saves: vec![], doomed: None, rules }
    }
    /// Последнее сохранение, которое открывается: партии по сети или на одного.
    pub fn latest(&self, lan: bool) -> Option<(String, save::Meta)> {
        self.saves.iter().find_map(|s| s.meta.as_ref().ok().filter(|m| lan != m.seats.is_empty()).map(|m| (s.slot.clone(), m.clone())))
    }
    /// Первое нажатие спрашивает, второе удаляет.
    pub fn erase(&mut self, k: usize) {
        if self.doomed != Some(k) {
            self.doomed = Some(k);
            return;
        }
        self.doomed = None;
        if k < self.saves.len() {
            match save::Shelf::default().remove(&self.saves[k].slot) {
                Ok(()) => {
                    self.saves.remove(k);
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
    }
    /// Другой город.
    pub fn shuffle(&mut self) {
        self.setup.seed = world::Rng::new(self.setup.seed ^ 0x51D).range(1, 1_000_000) as u64;
    }
    pub fn day(&mut self, d: i32) {
        self.setup.day = shift(&DAYS, self.setup.day, d).clamp(self.rules.modes.day.min, self.rules.modes.day.max);
    }
    pub fn density(&mut self, d: i32) {
        self.setup.density = shift(&CROWDS, self.setup.density, d).clamp(self.rules.modes.density.min, self.rules.modes.density.max);
    }
    /// Цифра в конец номера города; None стирает последнюю.
    pub fn type_in(&mut self, d: Option<u64>) {
        let s = self.setup.seed;
        self.setup.seed = match d {
            None => s / 10,
            Some(d) if s.to_string().len() < DIGITS => s * 10 + d,
            Some(_) => s,
        };
    }
    /// Чем уровень отличается от обычного.
    fn about(&self) -> String {
        let l = self.rules.modes.level(self.setup.difficulty);
        let v: Vec<String> = [(t!("level.bite"), l.bite), (t!("level.needs"), l.needs), (t!("level.loot"), l.loot), (t!("level.notice"), l.notice), (t!("level.hearing"), l.hearing)].iter().filter(|x| x.1 != 1.0).map(|x| format!("{} {:+.0}%", x.0, (x.1 - 1.0) * 100.0)).collect();
        if v.is_empty() { t!("level.plain").into() } else { crate::session::capital(&v.join(", ")) }
    }
}

/// Чем этот размер города отличается от обычного.
fn span(s: Size) -> String {
    let side = t!("size.span", n = s.side());
    match s {
        Size::Small => t!("size.fewer", side),
        Size::Medium => side,
        Size::Large => t!("size.more", side),
    }
}
/// Номер города, а у необычного и размер.
pub fn city(s: &Setup) -> String {
    match s.size {
        Size::Small => t!("city.small", seed = s.seed),
        Size::Medium => t!("city.no", seed = s.seed),
        Size::Large => t!("city.large", seed = s.seed),
    }
}

/// Соседняя ступень: d < 0 — меньше, d > 0 — больше.
fn shift(steps: &[f32], v: f32, d: i32) -> f32 {
    if d > 0 { steps.iter().copied().find(|s| *s > v + 1e-3) } else { steps.iter().rev().copied().find(|s| *s < v - 1e-3) }.unwrap_or(v)
}

/// Страница меню.
#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Home,
    New,
    /// Все сохранённые партии.
    Saves,
    Help,
    Settings,
    /// Поиск лобби.
    Net,
    /// Сбор игроков.
    Lobby,
}

#[derive(Component)]
struct Root;
#[derive(Component)]
struct Wait;
#[derive(Component)]
struct Saved;
/// Пункты главной страницы: зависят от сохранений.
#[derive(Component)]
struct Doors;
#[derive(Component, Clone, Copy)]
enum Label {
    Seed,
    Day,
    Density,
    About,
    Span,
    Goal,
    Error,
    Warning,
}
/// Размытый снимок города под меню: пока партии нет, показать нечего.
#[derive(Resource)]
pub struct Back(Handle<Image>);
impl FromWorld for Back {
    fn from_world(w: &mut World) -> Self {
        let i = Image::from_buffer(include_bytes!("../assets/menu.png"), ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).expect("картинка меню зашита в программу");
        Back(w.resource_mut::<Assets<Image>>().add(i))
    }
}

pub fn open(mut commands: Commands, f: Res<Fonts>, mut menu: ResMut<Menu>, (back, icons): (Res<Back>, Res<Icons>), l: Res<Lobby>) {
    (menu.saves, menu.doomed) = (saves(), None);
    commands.spawn((Root, full(), ImageNode { image: back.0.clone(), image_mode: NodeImageMode::Stretch, ..default() }, GlobalZIndex(10))).with_children(|p| {
        p.spawn((Page::Home, Inset, full())).with_children(|p| {
            p.spawn(at(f.left(), f.pick(TOP - 4.0, 24.0))).with_child(stencil(&f, "NIGHT SIEGE", f.pick(110.0, 84.0), 600, BONE));
            p.spawn(Node { max_width: px(900), ..at(f.left(), f.pick(TOP + 150.0, 140.0)) }).with_child((Label::Warning, text(&f, "", TEXT, BONE)));
            if f.touch {
                // Там же, где на других страницах «Назад».
                p.spawn(item(&f, t!("menu.quit"), 28.0, Press::Quit)).insert(framed(Node { position_type: PositionType::Absolute, right: px(24), top: px(16), width: px(190), height: px(84), ..default() }));
            }
            // Под пальцы пункты выше, и шестой в один столбец не встаёт. Четыре встают впритык, пара точек — на округление.
            let tall = f.pick(auto(), px(4.0 * TAP + 26.0));
            p.spawn((Doors, Node { height: tall, flex_wrap: f.pick(FlexWrap::NoWrap, FlexWrap::Wrap), align_content: AlignContent::FlexStart, column_gap: px(96), row_gap: px(f.pick(26.0, 8.0)), ..low(&f) }));
        });
        p.spawn((Page::Saves, Inset, full())).with_children(|p| {
            p.spawn(title(&f, t!("menu.saves_title")));
            p.spawn((Saved, Scroll, Node { width: px(f.pick(1340.0, 1344.0)), height: px(f.pick(700.0, 520.0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(24.0, 8.0)), overflow: Overflow::scroll_y(), ..at(f.left(), f.body()) }));
            p.spawn(low(&f)).with_children(|p| {
                p.spawn((Label::Error, text(&f, "", TEXT, ALARM)));
                escape(p, &f, t!("menu.back"));
            });
        });
        p.spawn((Page::Help, Inset, full())).with_children(|p| crate::screens::help(p, &f, &icons));
        p.spawn((Page::Settings, Inset, full())).with_children(|p| crate::settings::sheet(p, &f, Press::Page(Page::Help)));
        p.spawn((Page::Net, Inset, full())).with_children(|p| crate::lobby::search(p, &f, &l));
        p.spawn((Page::Lobby, Inset, full())).with_children(|p| crate::lobby::gathering(p, &f, &menu));
        p.spawn((Page::New, Inset, full())).with_children(|p| {
            p.spawn(title(&f, t!("menu.new_title")));
            p.spawn(Node { height: f.pick(auto(), px(540)), flex_wrap: f.pick(FlexWrap::NoWrap, FlexWrap::Wrap), align_content: AlignContent::FlexStart, flex_direction: FlexDirection::Column, row_gap: px(f.pick(34.0, 8.0)), column_gap: px(40), ..at(f.left(), f.body()) }).with_children(|p| fields(p, &f, &menu));
            // Под пальцы город уходит во второй столбец, поэтому листать нечего и «Начать» видно всегда.
            let node = if f.touch { Node { left: auto(), right: px(24), max_width: px(600), align_items: AlignItems::FlexEnd, ..low(&f) } } else { low(&f) };
            p.spawn(node).with_children(|p| {
                p.spawn((Label::Error, text(&f, "", TEXT, ALARM)));
                primary(p, &f, t!("menu.start"), Press::Start);
                escape(p, &f, t!("menu.back"));
            });
        });
    });
}

/// Столбец пунктов в левом нижнем углу страницы.
pub fn low(f: &Fonts) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(26.0, 8.0)), position_type: PositionType::Absolute, left: px(f.left()), bottom: px(f.pick(TOP, 24.0)), ..default() }
}

/// Главная страница и список сохранений: собираются заново, когда одно удалили или спросили об удалении.
#[allow(clippy::type_complexity)]
fn list(mut commands: Commands, f: Res<Fonts>, menu: Res<Menu>, all: Query<Entity, With<Saved>>, doors: Query<Entity, With<Doors>>, fresh: Query<(), Added<Saved>>, mut was: Local<(Vec<String>, Option<usize>)>) {
    let now = (menu.saves.iter().map(|s| s.slot.clone()).collect(), menu.doomed);
    if *was == now && fresh.is_empty() {
        return;
    }
    *was = now;
    for e in &doors {
        commands.entity(e).despawn_children().with_children(|p| {
            if let Some((_, m)) = menu.latest(false) {
                p.spawn(row(28.0)).with_children(|p| {
                    p.spawn(item(&f, t!("menu.continue"), ITEM, Press::Load(false)));
                    p.spawn(text(&f, label(&m), TEXT, DIM));
                });
            }
            p.spawn(item(&f, t!("menu.new"), ITEM, Press::Page(Page::New)));
            if !menu.saves.is_empty() {
                p.spawn(item(&f, t!("menu.saves"), ITEM, Press::Page(Page::Saves)));
            }
            p.spawn(item(&f, t!("menu.net"), ITEM, Press::Page(Page::Net)));
            p.spawn(item(&f, t!("menu.controls"), ITEM, Press::Page(Page::Help)));
            p.spawn(item(&f, t!("menu.settings"), ITEM, Press::Page(Page::Settings)));
            if !f.touch {
                p.spawn(item(&f, t!("menu.quit"), ITEM, Press::Quit));
            }
        });
    }
    for e in &all {
        commands.entity(e).despawn_children().with_children(|p| {
            if menu.saves.is_empty() {
                p.spawn(text(&f, t!("menu.no_saves"), TEXT, BONE));
            }
            for (k, s) in menu.saves.iter().enumerate() {
                p.spawn(Node { flex_shrink: 0.0, min_height: f.pick(auto(), px(TAP)), ..row(36.0) }).with_children(|p| {
                    let mut e = p.spawn(Node { width: px(f.pick(760.0, 700.0)), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() });
                    match &s.meta {
                        Ok(m) => e.with_child(item(&f, label(m), 32.0, Press::Open(k))),
                        // Такое не открыть: вместо города причина.
                        Err(e2) => e.with_child(text(&f, e2.to_string(), TEXT, DIM)),
                    };
                    p.spawn(Node { width: px(330), flex_shrink: 0.0, ..default() }).with_child(text(&f, ago(s.at), TEXT, DIM));
                    p.spawn(item(&f, if menu.doomed == Some(k) { t!("menu.erase_sure") } else { t!("menu.erase") }, 28.0, Press::Erase(k)));
                });
            }
        });
    }
}

/// Настройки партии: слева название, справа значение и то, чем его меняют.
pub fn fields(p: &mut ChildSpawnerCommands, f: &Fonts, menu: &Menu) {
    const SIZE: f32 = 32.0;
    let line = |p: &mut ChildSpawnerCommands, name: &str, fill: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        p.spawn(Node { align_items: AlignItems::FlexStart, ..row(0.0) }).with_children(|p| {
            p.spawn(Node { width: px(f.pick(260.0, 196.0)), flex_shrink: 0.0, padding: UiRect::top(px(f.pick(4.0, 26.0))), ..default() }).with_child(text(f, name, TEXT, DIM));
            fill(p);
        });
    };
    let choice = |p: &mut ChildSpawnerCommands, all: &[(&str, Press)]| {
        p.spawn(row(40.0)).with_children(|p| {
            for (t, press) in all {
                p.spawn(item(f, *t, SIZE, *press));
            }
        });
    };
    line(p, t!("menu.mode"), &mut |p| {
        p.spawn(column(8.0)).with_children(|p| {
            choice(p, &sim::AIMS.map(|a| (a.name().text(), Press::Aim(a))));
            p.spawn(Node { max_width: px(f.pick(620.0, 460.0)), ..default() }).with_child((Label::Goal, text(f, "", TEXT, DIM)));
        });
    });
    line(p, t!("menu.difficulty"), &mut |p| {
        p.spawn(column(8.0)).with_children(|p| {
            let names = DIFFICULTIES.map(|d| (menu.rules.modes.level(d).name.text(), Press::Level(d)));
            choice(p, &names);
            p.spawn(Node { max_width: f.pick(auto(), px(460)), ..default() }).with_child((Label::About, text(f, "", TEXT, DIM)));
        });
    });
    line(p, t!("menu.day"), &mut |p| steps(p, f, Label::Day, 150.0, Press::Day(-1), Press::Day(1)));
    line(p, t!("menu.density"), &mut |p| steps(p, f, Label::Density, 150.0, Press::Density(-1), Press::Density(1)));
    line(p, t!("menu.size"), &mut |p| {
        p.spawn(column(8.0)).with_children(|p| {
            choice(p, &SIZES.map(|s| (s.name(), Press::Size(s))));
            p.spawn((Label::Span, text(f, "", TEXT, DIM)));
        });
    });
    if f.touch {
        // Цифры шире остального, поэтому стоят под строкой, а не справа от её названия.
        p.spawn(column(8.0)).with_children(|p| {
            line(p, t!("menu.city"), &mut |p| {
                p.spawn(row(40.0)).with_children(|p| {
                    p.spawn((Label::Seed, stencil(f, "", SIZE, 400, BONE)));
                    p.spawn(item(f, t!("menu.other_city"), SIZE, Press::Seed));
                });
            });
            digits(p, f, false);
            p.spawn(text(f, t!("menu.seed_note"), TEXT, DIM));
        });
        return;
    }
    line(p, t!("menu.city"), &mut |p| {
        p.spawn(column(8.0)).with_children(|p| {
            p.spawn(row(40.0)).with_children(|p| {
                p.spawn((Label::Seed, stencil(f, "", SIZE, 400, BONE)));
                p.spawn(item(f, t!("menu.other_city"), SIZE, Press::Seed));
            });
            p.spawn(text(f, t!("menu.seed_note_keys"), TEXT, DIM));
        });
    });
}

fn write(mut commands: Commands, menu: Res<Menu>, mut labels: Query<(&Label, &mut Text)>, mut pages: Query<(&Page, &mut Node)>, choices: Query<(Entity, &Press, Has<Chosen>)>) {
    let s = &menu.setup;
    for (p, mut n) in &mut pages {
        show(&mut n, *p == menu.page);
    }
    for (l, mut t) in &mut labels {
        t.set_if_neq(Text(match l {
            Label::Seed => t!("city.no", seed = s.seed),
            Label::Day => t!("menu.minutes", n = format_args!("{:.0}", s.day)),
            Label::Density => format!("{:.0}%", s.density * 100.0),
            Label::About => menu.about(),
            Label::Span => span(s.size),
            Label::Goal => s.aim.goal().text().into(),
            Label::Error => menu.error.clone().unwrap_or_default(),
            Label::Warning => menu.warning.clone().unwrap_or_default(),
        }));
    }
    for (e, p, was) in &choices {
        let on = match *p {
            Press::Level(d) => d == s.difficulty,
            Press::Size(v) => v == s.size,
            Press::Aim(a) => a == s.aim,
            // Разум отмечает экран настроек: он бывает и на паузе.
            Press::Tab(_) => continue,
            _ => false,
        };
        if on && !was {
            commands.entity(e).insert(Chosen);
        } else if !on && was {
            commands.entity(e).remove::<Chosen>();
        }
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut l: ResMut<Lobby>, mut next: ResMut<NextState<Phase>>) {
    use KeyCode::*;
    if keys.just_pressed(Escape) {
        if menu.page == Page::Net {
            save_name(&l);
        }
        // Из лобби — назад к поиску, оттуда — в начало.
        menu.page = if menu.page == Page::Lobby { Page::Net } else { Page::Home };
        (menu.error, menu.doomed) = (None, None);
        if l.client.is_some() {
            l.leave();
        }
    }
    let host = menu.page == Page::Lobby && l.client.as_ref().is_some_and(net::Client::can_choose);
    if menu.page != Page::New && !host {
        return;
    }
    let digits = [(Digit0, Numpad0), (Digit1, Numpad1), (Digit2, Numpad2), (Digit3, Numpad3), (Digit4, Numpad4), (Digit5, Numpad5), (Digit6, Numpad6), (Digit7, Numpad7), (Digit8, Numpad8), (Digit9, Numpad9)];
    for (n, (a, b)) in digits.into_iter().enumerate() {
        if keys.any_just_pressed([a, b]) {
            menu.type_in(Some(n as u64));
        }
    }
    if keys.just_pressed(Backspace) {
        menu.type_in(None);
    }
    if menu.page == Page::New && keys.any_just_pressed([Enter, NumpadEnter]) {
        next.set(Phase::Loading);
    }
}

fn waiting(mut commands: Commands, f: Res<Fonts>, menu: Res<Menu>, back: Res<Back>) {
    commands.spawn((Wait, full(), waiting_sheet(&back), GlobalZIndex(10))).with_children(|p| {
        p.spawn((Inset, full())).with_children(|p| {
            waiting_text(p, &f, menu.setup.seed);
            p.spawn(low(&f)).with_children(|p| escape(p, &f, t!("menu.cancel")));
        });
    });
}
pub fn waiting_sheet(back: &Back) -> impl Bundle + use<> {
    ImageNode { image: back.0.clone(), image_mode: NodeImageMode::Stretch, ..default() }
}
pub fn waiting_text(p: &mut ChildSpawnerCommands, f: &Fonts, seed: u64) {
    p.spawn(title(f, t!("menu.building", seed)));
    p.spawn(at(f.left(), f.body())).with_child(text(f, t!("menu.building_note"), TEXT, BONE));
}
fn close<T: Component>(mut commands: Commands, all: Query<Entity, With<T>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Back>()
        .add_systems(OnEnter(Phase::Menu), open)
        .add_systems(OnExit(Phase::Menu), close::<Root>)
        .add_systems(OnEnter(Phase::Loading), waiting)
        .add_systems(OnExit(Phase::Loading), close::<Wait>)
        .add_systems(Update, (keys, write, list).run_if(in_state(Phase::Menu)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Difficulty;

    /// Как ни крути ступени, партию с такими настройками можно начать.
    #[test]
    fn steps_stay_legal() {
        let mut m = Menu::new(1);
        for d in [-1, 1] {
            for _ in 0..12 {
                m.day(d);
                m.density(d);
                assert_eq!(m.setup.check(&m.rules), Ok(()));
            }
        }
        assert_eq!((m.setup.day, m.setup.density), (120.0, 2.0));
    }

    #[test]
    fn seed_is_typed() {
        let mut m = Menu::new(0);
        [4, 2].into_iter().for_each(|d| m.type_in(Some(d)));
        assert_eq!(m.setup.seed, 42);
        m.type_in(None);
        assert_eq!(m.setup.seed, 4);
        (0..20).for_each(|_| m.type_in(Some(9)));
        assert_eq!(m.setup.seed.to_string().len(), DIGITS);
    }

    #[test]
    fn levels_explain_themselves() {
        let mut m = Menu::new(1);
        assert_eq!(m.about(), "Урон, голод и находки обычные");
        m.setup.difficulty = Difficulty::Hard;
        assert!(m.about().starts_with("Урон +50%"), "{}", m.about());
    }
}
