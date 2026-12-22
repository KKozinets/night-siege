//! Экраны поверх партии: сумка, записки, пауза, сон, итог.
use crate::{
    Phase,
    input::HELP,
    session::{Cargo, End, Row, Session, Sign},
    ui::*,
};
use bevy::prelude::*;
use sim::{Summary, span};

/// Какому экрану принадлежит лист.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Page {
    Bag,
    Journal,
    Pause,
    Sleep,
    End,
}
/// Содержимое, которое собирается заново, когда меняется.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Body {
    Bag,
    State,
    Journal,
    End,
}
#[derive(Component)]
struct BagTitle;
#[derive(Component)]
struct SleepClock;

const VEIL: Color = Color::srgba(0.0, 0.0, 0.0, 0.5);

fn setup(mut commands: Commands, f: Res<Fonts>) {
    let list = |b: Body| (b, Scroll, Node { overflow: Overflow::scroll_y(), min_height: px(0), ..column(STEP / 2.0) });
    commands.spawn((Page::Bag, full(), BackgroundColor(VEIL), GlobalZIndex(3), Visibility::Hidden)).with_children(|p| {
        p.spawn(sheet(1152.0)).with_children(|p| {
            p.spawn((BagTitle, text(&f.bold, "", 20.0, INK)));
            p.spawn(Node { column_gap: px(STEP * 4.0), min_height: px(0), ..default() }).with_children(|p| {
                p.spawn((list(Body::Bag), children![])).insert(Node { width: px(STEP * 106.0), flex_shrink: 0.0, overflow: Overflow::scroll_y(), min_height: px(0), ..column(STEP / 2.0) });
                p.spawn((Body::State, column(STEP / 2.0)));
            });
            p.spawn(text(&f.text, "Tab: закрыть. Время идёт, пока сумка открыта", 14.0, DIM));
        });
    });
    commands.spawn((Page::Journal, full(), BackgroundColor(VEIL), GlobalZIndex(3), Visibility::Hidden)).with_children(|p| {
        p.spawn(sheet(720.0)).with_children(|p| {
            p.spawn(text(&f.bold, "Записки", 20.0, INK));
            p.spawn(list(Body::Journal));
            p.spawn(text(&f.text, "J: закрыть", 14.0, DIM));
        });
    });
    commands.spawn((Page::Pause, full(), BackgroundColor(VEIL), GlobalZIndex(4), Visibility::Hidden)).with_children(|p| {
        p.spawn(sheet(640.0)).with_children(|p| {
            p.spawn(text(&f.bold, "Пауза", 20.0, INK));
            p.spawn(column(STEP / 2.0)).with_children(|p| {
                for (key, what) in HELP {
                    p.spawn(row(STEP)).with_children(|p| {
                        p.spawn(Node { width: px(STEP * 18.0), flex_shrink: 0.0, ..default() }).with_child(text(&f.text, key, 16.0, ACCENT));
                        p.spawn(text(&f.text, what, 16.0, INK));
                    });
                }
            });
            p.spawn((row(STEP), children![button(&f, "Продолжить", 16.0, Press::Resume), button(&f, "Закончить партию", 16.0, Press::Menu), button(&f, "Выйти из игры", 16.0, Press::Quit)]));
        });
    });
    commands.spawn((Page::Sleep, full(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.94)), GlobalZIndex(3), Visibility::Hidden, children![(SleepClock, text(&f.bold, "", 24.0, INK)), text(&f.text, "Вы спите. Чтобы встать, нажмите W или E", 16.0, DIM)]));
    commands.spawn((Page::End, full(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)), GlobalZIndex(5), Visibility::Hidden)).with_children(|p| {
        p.spawn(sheet(560.0)).with_children(|p| {
            p.spawn((Body::End, column(STEP)));
            p.spawn((row(STEP), children![button(&f, "Новая партия", 16.0, Press::Menu), button(&f, "Выйти из игры", 16.0, Press::Quit)]));
        });
    });
}

fn show(s: Res<Session>, screen: Res<Screen>, mut pages: Query<(&Page, &mut Visibility)>) {
    let v = s.now();
    let end = v.summary.is_some();
    for (p, mut vis) in &mut pages {
        let on = match p {
            Page::Bag => *screen == Screen::Bag && !end && !v.me.asleep,
            Page::Journal => *screen == Screen::Journal && !end,
            Page::Pause => *screen == Screen::Pause && !end,
            Page::Sleep => v.me.asleep && !end,
            Page::End => end,
        };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}
fn hide(mut pages: Query<&mut Visibility, With<Page>>, mut screen: ResMut<Screen>) {
    pages.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    *screen = Screen::Game;
}

fn keys(keys: Res<ButtonInput<KeyCode>>, s: Res<Session>, mut screen: ResMut<Screen>, window: Single<Ref<Window>>, auto: Option<Res<crate::shot::Shots>>) {
    if s.now().summary.is_some() {
        return;
    }
    let toggle = |now: Screen, to: Screen| if now == to { Screen::Game } else { to };
    if keys.just_pressed(KeyCode::Escape) {
        *screen = if *screen == Screen::Game { Screen::Pause } else { Screen::Game };
    } else if *screen != Screen::Pause && !s.now().me.down {
        if keys.just_pressed(KeyCode::Tab) {
            *screen = toggle(*screen, Screen::Bag);
        }
        if keys.just_pressed(KeyCode::KeyJ) {
            *screen = toggle(*screen, Screen::Journal);
        }
    }
    // Ушли в другое окно — пауза.
    if !window.focused && window.is_changed() && auto.is_none() {
        *screen = Screen::Pause;
    }
}

/// То, что сейчас на экранах. Собирается заново, только когда изменилось.
#[derive(Default, PartialEq)]
struct Shown {
    bag: Option<(Vec<Row>, Cargo)>,
    /// Числа, состояние, занятие и последние сообщения: обычные надписи под сумкой не видны.
    state: Option<([u32; 4], Vec<Sign>, Vec<String>)>,
    journal: Option<Vec<String>>,
    end: Option<Summary>,
}

fn fill(mut commands: Commands, s: Res<Session>, screen: Res<Screen>, f: Res<Fonts>, mut shown: Local<Shown>, bodies: Query<(Entity, &Body)>, mut title: Single<&mut Text, With<BagTitle>>) {
    let v = s.now();
    let me = &v.me;
    let mut rebuild = |b: Body, make: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        for (e, _) in bodies.iter().filter(|x| *x.1 == b) {
            commands.entity(e).despawn_related::<Children>().with_children(|p| make(p));
        }
    };
    if *screen == Screen::Bag {
        let bag = (s.rows(), s.cargo());
        if shown.bag.as_ref() != Some(&bag) {
            title.0 = format!("Сумка: {:.1} из {:.1} л, {:.1} кг", bag.1.litres, bag.1.room, bag.1.kg).replace('.', ",");
            rebuild(Body::Bag, &mut |p| rows(p, &f, &bag.0));
            shown.bag = Some(bag);
        }
        let state = ([me.hp, me.food, me.water, me.stamina].map(|v| v.max(0.0).ceil() as u32), me.signs.clone(), me.act.iter().map(|a| a.0.clone()).chain(me.log.iter().rev().take(3).map(|l| l.1.clone())).collect::<Vec<_>>());
        if shown.state.as_ref() != Some(&state) {
            rebuild(Body::State, &mut |p| {
                for (name, n) in ["Здоровье", "Еда", "Вода", "Силы"].into_iter().zip(state.0) {
                    p.spawn((row(STEP), children![(Node { width: px(STEP * 12.0), ..default() }, children![text(&f.text, name, 16.0, DIM)]), text(&f.text, n.to_string(), 16.0, INK)]));
                }
                for s in &state.1 {
                    p.spawn(text(&f.text, s.text.clone(), 16.0, if s.bad { BAD } else { INK }));
                }
                for l in &state.2 {
                    p.spawn(text(&f.text, l.clone(), 14.0, DIM));
                }
            });
            shown.state = Some(state);
        }
    }
    if *screen == Screen::Journal {
        // Свежие сверху, с местом, если записка о нём.
        let notes: Vec<String> = me.journal.iter().rev().map(|(t, c)| c.map_or(t.clone(), |c| format!("{t}\n{}", s.place(c)))).collect();
        if shown.journal.as_ref() != Some(&notes) {
            rebuild(Body::Journal, &mut |p| {
                if notes.is_empty() {
                    p.spawn(text(&f.text, "Пока ни одной. Записки лежат в ящиках и шкафах", 16.0, INK));
                }
                for n in &notes {
                    p.spawn(Node { margin: UiRect::bottom(px(STEP)), ..default() }).with_child(text(&f.text, n.clone(), 16.0, INK));
                }
            });
            shown.journal = Some(notes);
        }
    }
    if shown.end != v.summary {
        shown.end = v.summary.clone();
        if let Some(e) = &v.summary {
            rebuild(Body::End, &mut |p| summary(p, &f, e, s.me()));
        }
    }
}

fn rows(p: &mut ChildSpawnerCommands, f: &Fonts, rows: &[Row]) {
    if rows.is_empty() {
        p.spawn(text(&f.text, "Пусто. Вещи лежат в шкафах, ящиках и холодильниках", 16.0, INK));
    }
    let mut group = "";
    for r in rows {
        if r.group != group {
            group = r.group;
            p.spawn(Node { margin: UiRect::top(px(STEP)), flex_shrink: 0.0, ..default() }).with_child(text(&f.text, group, 14.0, DIM));
        }
        p.spawn(Node { min_height: px(STEP * 3.0), flex_shrink: 0.0, ..row(STEP) }).with_children(|p| {
            let cell = |w: f32| Node { width: px(STEP * w), flex_shrink: 0.0, ..default() };
            let name = if r.n > 1 { format!("{} ×{}", r.name, r.n) } else { r.name.clone() };
            p.spawn(cell(26.0)).with_child(text(&f.text, name, 16.0, INK));
            p.spawn(cell(29.0)).with_child(text(&f.text, r.note.clone(), 14.0, if r.note == "испорчено" { BAD } else { DIM }));
            p.spawn(cell(7.0)).with_child(text(&f.text, format!("{:.1} кг", r.kg).replace('.', ","), 14.0, DIM));
            if let Some(v) = r.verb {
                p.spawn(button(f, v, 14.0, Press::Use(r.item)));
            }
            p.spawn(button(f, "Положить", 14.0, Press::Drop(r.item, 1)));
            if r.n > 1 {
                p.spawn(button(f, "Все", 14.0, Press::Drop(r.item, r.n)));
            }
        });
    }
}

fn summary(p: &mut ChildSpawnerCommands, f: &Fonts, e: &Summary, me: usize) {
    let title = match e.end {
        End::Won => "Вы уехали из города".into(),
        End::Taken => e.players.get(me).and_then(|p| p.cause).map_or("Партия окончена".into(), |c| format!("Вы погибли: {}", c.name())),
    };
    p.spawn(text(&f.bold, title, 24.0, INK));
    let mut line = |name: String, v: String| {
        p.spawn((row(STEP), children![(Node { width: px(STEP * 26.0), flex_shrink: 0.0, ..default() }, children![text(&f.text, name, 16.0, DIM)]), text(&f.text, v, 16.0, INK)]));
    };
    line("Продержались".into(), format!("{}, день {}", span(e.lived), e.day));
    line("Убито тел".into(), e.kills.to_string());
    line("Обыскано ящиков".into(), e.searched.to_string());
    line("Город".into(), format!("№ {}", e.setup.seed));
    if e.players.len() > 1 {
        for (k, x) in e.players.iter().enumerate() {
            let how = x.cause.map_or("на ногах".into(), |c| c.name().to_string());
            line(if k == me { "Вы".into() } else { format!("Игрок {}", k + 1) }, format!("{}, {how}, убито {}", span(x.lived), x.kills));
        }
    }
}

fn sleep_clock(s: Res<Session>, mut t: Single<&mut Text, With<SleepClock>>) {
    let v = s.now();
    t.set_if_neq(Text(format!("{:02}:{:02}", v.clock as u32, (v.clock.fract() * 60.0) as u32)));
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(OnExit(Phase::Play), hide).add_systems(Update, (keys, show, fill, sleep_clock).chain().run_if(in_state(Phase::Play)));
}
