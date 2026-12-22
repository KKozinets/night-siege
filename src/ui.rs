//! Общее для всех экранов: шрифты, цвета, сетка отступов, кнопки, списки с прокруткой.
use crate::{
    Menu, Phase, Quit,
    input::Controls,
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};
use sim::{Difficulty, Item};

pub const INK: Color = Color::srgb(0.93, 0.91, 0.84);
pub const DIM: Color = Color::srgb(0.66, 0.64, 0.58);
pub const ACCENT: Color = Color::srgb(0.93, 0.68, 0.30);
pub const BAD: Color = Color::srgb(1.0, 0.47, 0.36);
pub const PAPER: Color = Color::srgb(0.075, 0.073, 0.066);
const PLATE: Color = Color::srgb(0.15, 0.147, 0.135);
const PLATE_HOVER: Color = Color::srgb(0.26, 0.25, 0.225);
/// Шаг сетки: все отступы кратны ему.
pub const STEP: f32 = 8.0;

#[derive(Resource)]
pub struct Fonts {
    pub text: Handle<Font>,
    pub bold: Handle<Font>,
}
impl FromWorld for Fonts {
    fn from_world(w: &mut World) -> Self {
        let mut f = w.resource_mut::<Assets<Font>>();
        // Во встроенном шрифте Bevy нет кириллицы. Шрифт зашит в программу и не зависит от папки запуска.
        Fonts { text: f.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans.ttf").to_vec())), bold: f.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf").to_vec())) }
    }
}

/// Что открыто поверх партии.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    #[default]
    Game,
    Pause,
    Bag,
    Journal,
}

/// Что делает кнопка.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Resume,
    /// К настройкам новой партии.
    Menu,
    Quit,
    Use(Item),
    Drop(Item, u32),
    /// Длина суток и число стай: на ступень меньше или больше.
    Day(i32),
    Density(i32),
    Level(Difficulty),
    Escape,
    Seed,
    Start,
}

/// Список, который листают колесом.
#[derive(Component)]
pub struct Scroll;

pub fn text(f: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: f.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(color))
}
/// Надпись поверх мира: с тенью, чтобы читалась и на небе, и на асфальте.
pub fn over(f: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(f, s, size, color), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) })
}
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}
/// Весь экран, содержимое посередине.
pub fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..column(STEP) }
}
/// Лист экрана.
pub fn sheet(width: f32) -> impl Bundle {
    (Node { width: px(width), max_height: percent(90), padding: UiRect::all(px(STEP * 4.0)), ..column(STEP * 2.0) }, BackgroundColor(PAPER))
}
pub fn button(f: &Fonts, label: impl Into<String>, size: f32, p: Press) -> impl Bundle {
    (
        p,
        Button,
        Hovered::default(),
        Node { padding: UiRect::axes(px(STEP * 1.5), px(STEP * 0.5)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(PLATE),
        children![(text(&f.text, label, size, INK), TextLayout::no_wrap())],
    )
}

fn hover(mut all: Query<(&Hovered, &mut BackgroundColor), (With<Press>, Changed<Hovered>)>) {
    for (h, mut c) in &mut all {
        c.0 = if h.0 { PLATE_HOVER } else { PLATE };
    }
}

fn pressed(e: On<Activate>, all: Query<&Press>, mut screen: ResMut<Screen>, mut menu: ResMut<Menu>, mut c: ResMut<Controls>, mut next: ResMut<NextState<Phase>>, mut quit: MessageWriter<Quit>) {
    let Ok(p) = all.get(e.entity) else { return };
    match *p {
        Press::Resume => *screen = Screen::Game,
        Press::Menu => {
            menu.shuffle();
            next.set(Phase::Menu);
        }
        Press::Quit => {
            quit.write(Quit::Success);
        }
        Press::Use(i) => c.apply(i),
        Press::Drop(i, n) => c.put_down(i, n),
        Press::Day(d) => menu.day(d),
        Press::Density(d) => menu.density(d),
        Press::Level(l) => menu.setup.difficulty = l,
        Press::Escape => menu.setup.escape = !menu.setup.escape,
        Press::Seed => menu.shuffle(),
        Press::Start => next.set(Phase::Loading),
    }
}

fn wheel(mut wheel: MessageReader<MouseWheel>, mut lists: Query<(&mut ScrollPosition, &ComputedNode, &InheritedVisibility), With<Scroll>>) {
    let d: f32 = wheel.read().map(|w| if w.unit == MouseScrollUnit::Line { w.y * STEP * 5.0 } else { w.y }).sum();
    for (mut pos, node, seen) in &mut lists {
        let max = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0);
        // Закрытый список при следующем открытии стоит с начала.
        let to = if seen.get() { (pos.y - d).clamp(0.0, max) } else { 0.0 };
        if pos.y != to {
            pos.y = to;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fonts>().init_resource::<Screen>().add_systems(Update, (hover, wheel)).add_observer(pressed);
}
