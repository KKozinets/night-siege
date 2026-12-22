//! Интерфейс по-русски: прицел, подсказки, состояние, вещи, часы, сообщения, записки, пауза и конец партии.
use crate::{
    Phase, Quit, Seed,
    input::{Captured, HELP, SLOTS},
    session::{End, Session},
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
    ui::{FocusPolicy, gradients::{BackgroundGradient, ColorStop, RadialGradient, RadialGradientShape}},
};
use sim::{ALL_ITEMS, Item};

const INK: Color = Color::srgb(0.93, 0.91, 0.84);
const DIM: Color = Color::srgb(0.62, 0.60, 0.54);
const ACCENT: Color = Color::srgb(0.93, 0.68, 0.30);
const PANEL: Color = Color::srgba(0.05, 0.05, 0.045, 0.62);
const SHEET: Color = Color::srgba(0.06, 0.058, 0.05, 0.94);
/// Секунд, пока сообщение видно.
const KEEP: f32 = 9.0;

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

/// Что открыто поверх игры.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    #[default]
    Game,
    Pause,
}
#[derive(Resource, Default)]
pub struct JournalOpen(pub bool);

/// Подпись, которая меняется по ходу игры.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Label {
    Hint,
    Act,
    Clock,
    Day,
    Log(usize),
    Weapon,
    Ammo,
    Bag,
    Slot(usize),
    Slime,
    Seen,
    Note,
    End,
    Score,
    Fallen,
}
/// Полоса: ширина показывает долю.
#[derive(Component, Clone, Copy)]
enum Bar {
    Hp,
    Food,
    Water,
    Stamina,
    Act,
}
/// Часть интерфейса, которую показывают и прячут целиком.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Part {
    Play,
    Hint,
    Act,
    Journal,
    Pause,
    End,
    Loading,
}
#[derive(Component)]
struct SlotBox(usize);
/// Глаз рядом с состоянием: чем шире открыт, тем заметнее игрок.
#[derive(Component)]
struct Lid;
#[derive(Component)]
struct Pupil;
#[derive(Component)]
struct Blood;
#[derive(Component)]
struct Scroll;
#[derive(Component, Clone, Copy)]
enum Press {
    Resume,
    Again,
    Quit,
}

fn text(f: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: f.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(color), TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) })
}
fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, ..default() }
}
fn sheet(width: f32) -> impl Bundle {
    (Node { width: px(width), max_height: percent(84), flex_direction: FlexDirection::Column, padding: UiRect::all(px(28)), row_gap: px(10), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(6)), ..default() }, BackgroundColor(SHEET), BorderColor::all(Color::srgba(0.93, 0.68, 0.30, 0.35)))
}
fn button(f: &Fonts, label: &str, p: Press) -> impl Bundle {
    (
        p,
        Button,
        Hovered::default(),
        Node { padding: UiRect::axes(px(18), px(9)), justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(4)), flex_grow: 1.0, ..default() },
        BackgroundColor(Color::srgba(0.93, 0.91, 0.84, 0.08)),
        children![text(&f.bold, label, 16.0, INK)],
    )
}

fn setup(mut commands: Commands, f: Res<Fonts>) {
    // Кровь по краям поверх мира, но под надписями.
    commands.spawn((Blood, full(), FocusPolicy::Pass, BackgroundGradient::default(), GlobalZIndex(1)));
    commands
        .spawn((Part::Play, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, FocusPolicy::Pass, GlobalZIndex(2)))
        .with_children(|root| {
            crosshair(root);
            root.spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: percent(56), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(10), ..default() }).with_children(|p| {
                p.spawn((Part::Hint, Node { padding: UiRect::axes(px(14), px(7)), border_radius: BorderRadius::all(px(5)), ..default() }, BackgroundColor(PANEL), children![(Label::Hint, text(&f.text, "", 18.0, INK))]));
                p.spawn((Part::Act, Node { width: px(300), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() })).with_children(|p| {
                    p.spawn((Label::Act, text(&f.text, "", 15.0, INK)));
                    bar(p, Bar::Act, ACCENT, 8.0);
                });
            });
            status(root, &f);
            slots(root, &f);
            // Сообщения слева над состоянием, свежие снизу.
            root.spawn(Node { position_type: PositionType::Absolute, left: px(26), bottom: px(214), width: px(460), flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|p| {
                for k in 0..6 {
                    p.spawn((Label::Log(k), text(&f.text, "", 16.0, INK)));
                }
            });
            root.spawn((Node { position_type: PositionType::Absolute, right: px(26), top: px(20), flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..default() }, children![(Label::Clock, text(&f.bold, "", 26.0, INK)), (Label::Day, text(&f.text, "", 14.0, DIM))]));
            root.spawn((Node { position_type: PositionType::Absolute, width: percent(100), top: percent(30), justify_content: JustifyContent::Center, ..default() }, children![(Label::Fallen, text(&f.bold, "", 24.0, ACCENT))]));
        });

    commands.spawn((Part::Journal, full(), GlobalZIndex(3))).with_children(|p| {
        p.spawn(sheet(640.0)).with_children(|p| {
            p.spawn(text(&f.bold, "Записки", 24.0, ACCENT));
            p.spawn((Scroll, Node { flex_direction: FlexDirection::Column, overflow: Overflow::scroll_y(), min_height: px(0), ..default() }, children![(Label::Note, text(&f.text, "", 17.0, INK))]));
            p.spawn(text(&f.text, "J: закрыть.  Колесо: листать", 13.0, DIM));
        });
    });
    commands.spawn((Part::Pause, full(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), GlobalZIndex(4))).with_children(|p| {
        p.spawn(sheet(620.0)).with_children(|p| {
            p.spawn(text(&f.bold, "Пауза", 26.0, ACCENT));
            for (key, what) in HELP {
                p.spawn(Node { column_gap: px(14), ..default() }).with_children(|p| {
                    p.spawn(Node { width: px(150), flex_shrink: 0.0, ..default() }).with_child(text(&f.bold, key, 15.0, INK));
                    p.spawn(text(&f.text, what, 15.0, DIM));
                });
            }
            p.spawn((Node { column_gap: px(10), margin: UiRect::top(px(10)), ..default() }, children![button(&f, "Продолжить", Press::Resume), button(&f, "Новая партия", Press::Again), button(&f, "Выйти", Press::Quit)]));
        });
    });
    commands.spawn((Part::End, full(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), GlobalZIndex(5))).with_children(|p| {
        p.spawn(sheet(560.0)).with_children(|p| {
            p.spawn((Label::End, text(&f.bold, "", 28.0, ACCENT)));
            p.spawn((Label::Score, text(&f.text, "", 17.0, INK)));
            p.spawn((Node { column_gap: px(10), margin: UiRect::top(px(10)), ..default() }, children![button(&f, "Новая партия", Press::Again), button(&f, "Выйти", Press::Quit)]));
        });
    });
    commands.spawn((Part::Loading, full(), BackgroundColor(Color::srgb(0.035, 0.037, 0.04)), GlobalZIndex(6), children![text(&f.bold, "NIGHT SIEGE", 44.0, INK), text(&f.text, "Строю город…", 18.0, DIM)]));
}

fn crosshair(root: &mut ChildSpawnerCommands) {
    root.spawn(full()).with_children(|p| {
        let line = |w: f32, h: f32| (Node { position_type: PositionType::Absolute, width: px(w), height: px(h), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.75)));
        p.spawn(line(2.0, 14.0));
        p.spawn(line(14.0, 2.0));
    });
}

fn bar(p: &mut ChildSpawnerCommands, b: Bar, color: Color, height: f32) {
    let r = BorderRadius::all(px(height / 2.0));
    p.spawn((Node { width: percent(100), height: px(height), border_radius: r, overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), children![(b, Node { width: percent(0), height: percent(100), border_radius: r, ..default() }, BackgroundColor(color))]));
}

fn status(root: &mut ChildSpawnerCommands, f: &Fonts) {
    root.spawn((Node { position_type: PositionType::Absolute, left: px(20), bottom: px(20), width: px(280), padding: UiRect::all(px(12)), flex_direction: FlexDirection::Column, row_gap: px(7), border_radius: BorderRadius::all(px(6)), ..default() }, BackgroundColor(PANEL))).with_children(|p| {
        for (name, b, c) in [
            ("Здоровье", Bar::Hp, Color::srgb(0.78, 0.22, 0.17)),
            ("Еда", Bar::Food, Color::srgb(0.80, 0.56, 0.22)),
            ("Вода", Bar::Water, Color::srgb(0.27, 0.56, 0.78)),
            ("Силы", Bar::Stamina, Color::srgb(0.52, 0.70, 0.34)),
        ] {
            p.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|p| {
                p.spawn(Node { width: px(92), flex_shrink: 0.0, ..default() }).with_child(text(&f.text, name, 14.0, INK));
                bar(p, b, c, 10.0);
            });
        }
        p.spawn(Node { align_items: AlignItems::Center, column_gap: px(12), height: px(28), ..default() }).with_children(|p| {
            // Веки — квадрат с двумя круглыми углами, повёрнутый на угол и сжатый по высоте.
            let mid = |size: f32| Node { position_type: PositionType::Absolute, width: px(size), height: px(size), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
            p.spawn(Node { width: px(44), height: px(28), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
                p.spawn((Lid, mid(30.0), UiTransform::from_scale(Vec2::new(1.0, 0.1)))).with_children(|p| {
                    for (size, c) in [(30.0, INK), (25.0, Color::srgb(0.10, 0.10, 0.09))] {
                        let round = BorderRadius { top_right: px(size).into(), bottom_left: px(size).into(), ..default() };
                        p.spawn((Node { border_radius: round, ..mid(size) }, UiTransform::from_rotation(Rot2::degrees(-45.0)), BackgroundColor(c)));
                    }
                });
                p.spawn((Pupil, Node { border_radius: BorderRadius::MAX, ..mid(12.0) }, BackgroundColor(ACCENT)));
            });
            p.spawn((Label::Seen, text(&f.text, "", 14.0, INK)));
        });
        p.spawn((Label::Slime, text(&f.text, "", 14.0, Color::srgb(0.70, 0.78, 0.32))));
    });
}

fn slots(root: &mut ChildSpawnerCommands, f: &Fonts) {
    root.spawn(Node { position_type: PositionType::Absolute, right: px(20), bottom: px(20), flex_direction: FlexDirection::Column, align_items: AlignItems::End, row_gap: px(8), ..default() }).with_children(|p| {
        p.spawn((Node { column_gap: px(12), align_items: AlignItems::End, ..default() }, children![(Label::Weapon, text(&f.bold, "", 20.0, INK)), (Label::Ammo, text(&f.bold, "", 26.0, ACCENT))]));
        p.spawn((Label::Bag, text(&f.text, "", 14.0, DIM)));
        p.spawn(Node { column_gap: px(6), ..default() }).with_children(|p| {
            for (k, s) in SLOTS.iter().enumerate() {
                p.spawn((SlotBox(k), Node { width: px(92), height: px(54), padding: UiRect::all(px(6)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(5)), ..default() }, BackgroundColor(PANEL), BorderColor::all(Color::NONE))).with_children(|p| {
                    p.spawn(text(&f.text, format!("{}", k + 1), 11.0, DIM));
                    p.spawn((Label::Slot(k), text(&f.text, format!("{:?}", s.1), 13.0, INK)));
                });
            }
        });
    });
}

fn loading(mut parts: Query<(&Part, &mut Visibility)>) {
    for (p, mut v) in &mut parts {
        v.set_if_neq(if *p == Part::Loading { Visibility::Visible } else { Visibility::Hidden });
    }
}

fn show(s: Res<Session>, screen: Res<Screen>, journal: Res<JournalOpen>, mut parts: Query<(&Part, &mut Visibility)>) {
    let v = s.now();
    let end = v.end.is_some();
    for (p, mut vis) in &mut parts {
        let on = match p {
            Part::Play => !end,
            Part::Hint => v.me.hint.is_some() && v.me.act.is_none() && !end && !journal.0,
            Part::Act => v.me.act.is_some() && !end,
            Part::Journal => journal.0 && !end && *screen == Screen::Game,
            Part::Pause => *screen == Screen::Pause && !end,
            Part::End => end,
            Part::Loading => false,
        };
        // Вложенные части наследуют видимость, чтобы прятаться вместе с родителем.
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Имя вещи для ячейки: длинные названия без уточнений.
fn count(s: &Session, i: Item) -> String {
    let n = s.now().me.bag[i as usize];
    let name = s.item_name(i);
    if n > 1 { format!("{name} ×{n}") } else { name.to_string() }
}

fn duration(t: f32) -> String {
    let s = t as u32;
    format!("{} мин {:02} с", s / 60, s % 60)
}

fn label(s: &Session, l: Label) -> (String, f32) {
    let v = s.now();
    let me = &v.me;
    let mut alpha = 1.0;
    let t = match l {
        Label::Hint => me.hint.clone().unwrap_or_default(),
        Label::Act => me.act.as_ref().map(|a| capital(&a.0)).unwrap_or_default(),
        Label::Clock => format!("{:02}:{:02}", v.clock as u32, (v.clock.fract() * 60.0) as u32),
        Label::Day => format!("день {}", v.day),
        Label::Log(k) => match me.log.len().checked_sub(6 - k).and_then(|i| me.log.get(i)) {
            Some((at, t)) => {
                alpha = ((at + KEEP - v.time) / 2.0).clamp(0.0, 1.0);
                if alpha > 0.0 { t.clone() } else { String::new() }
            }
            None => String::new(),
        },
        Label::Weapon => me.weapon.map_or("Кулаки".into(), |w| s.item_name(w).to_string()),
        Label::Ammo => me.weapon.and_then(|w| s.ammo(w)).map(|n| n.to_string()).unwrap_or_default(),
        Label::Bag => ALL_ITEMS.into_iter().filter(|i| me.bag[*i as usize] > 0 && SLOTS.iter().all(|s| s.1 != *i)).map(|i| count(s, i)).collect::<Vec<_>>().join(",  "),
        Label::Slot(k) => {
            alpha = if me.bag[SLOTS[k].1 as usize] > 0 { 1.0 } else { 0.32 };
            count(s, SLOTS[k].1)
        }
        Label::Slime => if me.slime > 0.0 { format!("Пахнете ульем: {:.0} с", me.slime.ceil()) } else { String::new() },
        Label::Seen => seen(me.visible).into(),
        Label::Note => {
            if me.journal.is_empty() {
                "Записок пока нет. Их находят в ящиках и шкафах.".into()
            } else {
                let place = |c: &Option<world::Cell>| c.map(|c| format!("\nМесто: {}.", s.place(c))).unwrap_or_default();
                me.journal.iter().rev().map(|(t, c)| format!("{t}{}", place(c))).collect::<Vec<_>>().join("\n\n")
            }
        }
        Label::End => match v.end {
            Some(End::Won) => "Вы вырвались из города".into(),
            Some(End::Taken) => "Улей забрал всех".into(),
            None => String::new(),
        },
        Label::Score => format!("Продержались: {}\nНа часах: {:02}:{:02}, день {}\nУбито тел: {}\nПрочитано записок: {}", duration(v.time), v.clock as u32, (v.clock.fract() * 60.0) as u32, v.day, v.kills, me.journal.len()),
        Label::Fallen => if me.down && v.end.is_none() { "Вы погибли. Остальные ещё держатся".into() } else { String::new() },
    };
    (t, alpha)
}
/// Заметность словами.
fn seen(v: f32) -> &'static str {
    match v {
        v if v < 0.2 => "Почти не видно",
        v if v < 0.5 => "Малозаметны",
        v if v < 0.95 => "Заметны",
        _ => "На виду",
    }
}
/// Насколько открыт глаз: от щёлки до полного.
fn lid(v: f32) -> f32 {
    0.12 + 0.88 * (v / 1.35).clamp(0.0, 1.0).powf(0.8)
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn write(s: Res<Session>, mut labels: Query<(&Label, &mut Text, &mut TextColor, &mut TextShadow)>) {
    for (l, mut t, mut c, mut shadow) in &mut labels {
        let (new, alpha) = label(&s, *l);
        // Строка меняется редко, а раскладка текста дорогая.
        if t.0 != new {
            t.0 = new;
        }
        if (c.0.alpha() - alpha).abs() > 0.01 {
            c.0.set_alpha(alpha);
            shadow.color.set_alpha(alpha * 0.7);
        }
    }
}

fn bars(s: Res<Session>, mut bars: Query<(&Bar, &mut Node)>, mut slots: Query<(&SlotBox, &mut BorderColor)>, mut blood: Single<&mut BackgroundGradient, With<Blood>>) {
    let me = &s.now().me;
    for (b, mut n) in &mut bars {
        let v = match b {
            Bar::Hp => me.hp,
            Bar::Food => me.food,
            Bar::Water => me.water,
            Bar::Stamina => me.stamina,
            Bar::Act => me.act.as_ref().map_or(0.0, |a| a.1 * 100.0),
        };
        let w = percent((v.clamp(0.0, 100.0) * 4.0).round() / 4.0);
        if n.width != w {
            n.width = w;
        }
    }
    for (k, mut b) in &mut slots {
        b.set_if_neq(BorderColor::all(if me.weapon == Some(SLOTS[k.0].1) { ACCENT } else { Color::NONE }));
    }
    // Свежая рана и низкое здоровье краснят края.
    let low = (1.0 - me.hp / 35.0).clamp(0.0, 1.0) * 0.45;
    let k = (me.hurt * 0.7).max(low);
    let g: BackgroundGradient = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::new(Color::srgba(0.4, 0.0, 0.0, 0.0), percent(45)), ColorStop::new(Color::srgba(0.45, 0.01, 0.0, (k * 50.0).round() / 50.0), percent(100))]).into();
    if **blood != g {
        **blood = g;
    }
}

/// Глаз открывается и закрывается плавно.
fn eyelid(s: Res<Session>, time: Res<Time>, mut lids: Single<&mut UiTransform, (With<Lid>, Without<Pupil>)>, mut pupil: Single<&mut UiTransform, With<Pupil>>, mut now: Local<Option<f32>>) {
    let to = lid(s.now().me.visible);
    let h = now.map_or(to, |h| h + (to - h) * (1.0 - (-9.0 * time.delta_secs()).exp()));
    *now = Some(h);
    lids.set_if_neq(UiTransform::from_scale(Vec2::new(1.0, h)));
    // Зрачок не вылезает за веки.
    pupil.set_if_neq(UiTransform::from_scale(Vec2::new(1.0, (h * 1.7 - 0.05).clamp(0.1, 1.0))));
}

/// Клавиши экранов: пауза, записки.
fn keys(keys: Res<ButtonInput<KeyCode>>, s: Res<Session>, mut screen: ResMut<Screen>, mut journal: ResMut<JournalOpen>, window: Single<Ref<Window>>, auto: Option<Res<crate::shot::Shots>>) {
    if s.now().end.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if journal.0 && *screen == Screen::Game {
            journal.0 = false;
        } else {
            *screen = if *screen == Screen::Game { Screen::Pause } else { Screen::Game };
        }
    }
    if keys.just_pressed(KeyCode::KeyJ) && *screen == Screen::Game {
        journal.0 = !journal.0;
    }
    // Ушли в другое окно — пауза.
    if !window.focused && window.is_changed() && auto.is_none() {
        *screen = Screen::Pause;
    }
}

fn wheel(mut wheel: MessageReader<MouseWheel>, open: Res<JournalOpen>, mut list: Single<(&mut ScrollPosition, &ComputedNode), With<Scroll>>) {
    let d: f32 = wheel.read().map(|w| if w.unit == MouseScrollUnit::Line { w.y * 40.0 } else { w.y }).sum();
    let (pos, node) = &mut *list;
    let max = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0);
    let to = if open.0 { (pos.y - d).clamp(0.0, max) } else { 0.0 };
    if pos.y != to {
        pos.y = to;
    }
}

fn hover(mut all: Query<(&Hovered, &mut BackgroundColor), (With<Press>, Changed<Hovered>)>) {
    for (h, mut c) in &mut all {
        c.0 = Color::srgba(0.93, 0.91, 0.84, if h.0 { 0.2 } else { 0.08 });
    }
}

fn pressed(e: On<Activate>, all: Query<&Press>, mut screen: ResMut<Screen>, mut seed: ResMut<Seed>, mut next: ResMut<NextState<Phase>>, mut quit: MessageWriter<Quit>) {
    match all.get(e.entity) {
        Ok(Press::Resume) => *screen = Screen::Game,
        Ok(Press::Again) => {
            seed.0 = seed.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1) >> 16;
            next.set(Phase::Loading);
        }
        Ok(Press::Quit) => {
            quit.write(Quit::Success);
        }
        Err(_) => {}
    }
}

/// Новая партия начинается без паузы и открытых записок.
fn reset(mut screen: ResMut<Screen>, mut journal: ResMut<JournalOpen>, mut on: ResMut<Captured>) {
    *screen = Screen::Game;
    journal.0 = false;
    on.0 = false;
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fonts>()
        .init_resource::<Screen>()
        .init_resource::<JournalOpen>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Loading), reset)
        .add_systems(Update, loading.run_if(in_state(Phase::Loading)))
        .add_systems(Update, (keys, show, write, bars, eyelid, wheel, hover).run_if(in_state(Phase::Play)))
        .add_observer(pressed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_hold_each_item_once() {
        let mut v: Vec<_> = SLOTS.iter().map(|s| s.1 as usize).collect();
        v.sort_unstable();
        v.dedup();
        assert!(v.len() == SLOTS.len() && v.iter().all(|i| *i < sim::ITEMS));
    }

    /// Присел, стемнело — глаз уже, и слово другое.
    #[test]
    fn eye_follows_visibility() {
        assert!(lid(0.1) < lid(0.45) && lid(0.45) < lid(1.0) && lid(1.0) < lid(1.35));
        assert_eq!(seen(1.0), "На виду");
        assert_eq!(seen(0.45), "Малозаметны");
        assert_eq!(seen(0.1), "Почти не видно");
    }

    #[test]
    fn capital_letter() {
        assert_eq!(capital("вскрыть отмычкой"), "Вскрыть отмычкой");
        assert_eq!(duration(125.0), "2 мин 05 с");
    }
}
