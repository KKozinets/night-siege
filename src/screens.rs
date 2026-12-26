//! Экраны поверх партии: сумка, записки, пауза, управление, сон, итог.
use crate::{
    Phase,
    about::cures,
    belt::QUICK,
    drag::{Drag, Field, zones},
    hud::rise,
    icons::{CUT, Glyph, Icons},
    input::{Controls, HELP, Hold, Order},
    keeper::Saved,
    keys::{self, Action, SLOTS, cap},
    session::{Cargo, End, Row, Session, Sign, View, capital},
    settings::Settings,
    shot::Shots,
    ui::*,
};
use bevy::{
    picking::{
        events::PointerPress,
        hover::Hovered,
        pointer::PointerButton,
    },
    prelude::*,
    ui::{InteractionDisabled, VisualBox},
    ui_widgets::Activate,
};
use net::far::Door;
use sim::{Aim, Hurt, Item, Part, Summary, Wound, span};

/// Какому экрану принадлежит лист.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Sheet {
    Bag,
    Journal,
    Pause,
    Help,
    Settings,
    Sleep,
    End,
}
/// Содержимое, которое собирается заново, когда меняется.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Body {
    Load,
    Grid,
    Tag,
    Man,
    Levels,
    State,
    Notes,
    Page,
    End,
    /// Что делать после итога.
    After,
}
/// Что сейчас едят, пьют или накладывают: видно, что вещь уже используется и сколько ещё ждать.
#[derive(Component, Clone, Copy, PartialEq)]
enum Busy {
    All,
    What,
    Left,
    Bar,
    Note,
}
/// Слова сервера на паузе: сохранено ли, отвечает ли модель.
#[derive(Component)]
struct Said;
/// Код для входа через интернет на паузе и сама его строка.
#[derive(Component)]
struct Invite;
#[derive(Component)]
struct Pass;
/// Выход на паузе: в меню или из игры. Хранит партию создатель, поэтому у гостя пункт про сохранение не говорит.
#[derive(Component)]
struct Exit(&'static str);
/// «Сохранить» на паузе: есть у создателя партии с друзьями. Партия на одного сохраняется, когда встаёт на паузу.
#[derive(Component)]
struct Store;
#[derive(Component)]
struct SleepClock;
/// Раненая часть тела: под курсором предлагает лекарство.
#[derive(Component)]
struct Limb(Part);

/// На что показывают в сумке.
#[derive(Resource, Default)]
pub struct Point {
    /// Занятая ячейка.
    pub cell: Option<usize>,
    /// Рана, для которой ищут лекарство.
    part: Option<Part>,
}
/// Какая записка открыта, счёт со свежей.
#[derive(Resource, Default)]
struct Reading(usize);

/// Ячеек в ряду сумки и рядов на экране.
const COLS: usize = 6;
const ROWS: usize = 5;
const CELL: f32 = 112.0;
const GAP: f32 = 10.0;
/// Ячейка и промежуток под пальцы: в ряду те же шесть.
const FINGER: [f32; 2] = [98.0, 8.0];
fn cell(f: &Fonts) -> (f32, f32) {
    f.pick((CELL, GAP), (FINGER[0], FINGER[1]))
}
/// Сумка, записки и карта занимают место образца 1920 точек и на широком экране стоят посередине. На телефоне — весь экран.
pub fn frame(f: &Fonts) -> Node {
    f.pick(Node { position_type: PositionType::Absolute, left: percent(50), margin: UiRect::left(px(-960)), width: px(1920), height: percent(100), ..default() }, full())
}

fn setup(mut commands: Commands, f: Res<Fonts>, icons: Res<Icons>) {
    let veil = |s: Sheet, z: i32| (s, Inset, full(), BackgroundColor(VEIL), BorderColor::all(VEIL), GlobalZIndex(z), Visibility::Hidden);
    commands.spawn(veil(Sheet::Bag, 3)).with_children(|p| {
        if f.touch {
            pocket(p, &f);
            return;
        }
        p.spawn(frame(&f)).with_children(|p| {
            p.spawn(title(&f, "СУМКА"));
            p.spawn((Body::Load, Node { width: px(486), ..at(360.0, 90.0) }));
            // Запас по краям, чтобы рамка выбранной ячейки не обрезалась, и ещё немного: на экране ниже 1080 точек
            // размеры округляются, и шестая ячейка уходила на новую строку.
            let side = |n: usize| n as f32 * (CELL + GAP) - GAP + 8.0;
            p.spawn((Body::Grid, Field, Scroll, Node { width: px(side(COLS) + 4.0), height: px(side(ROWS)), padding: UiRect::all(px(4)), flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), align_content: AlignContent::FlexStart, overflow: Overflow::scroll_y(), ..at(LEFT - 4.0, BODY - 4.0) }));
            p.spawn((Body::State, Node { width: px(726), flex_direction: FlexDirection::Column, row_gap: px(16), ..at(LEFT, 838.0) }));
            busy_node(p, &f, Node { width: px(420), ..at(930.0, 90.0) });
            zones(p, &f);
            p.spawn((Body::Tag, Node { flex_direction: FlexDirection::Column, row_gap: px(16), width: px(420), ..at(930.0, BODY) }));
            p.spawn((Body::Man, Node { width: px(420), height: px(690), ..at(1390.0, 176.0) }));
            p.spawn((Body::Levels, Node { width: px(420), justify_content: JustifyContent::SpaceBetween, ..at(1390.0, 846.0) }));
            // Над обычным местом стоит состояние, поэтому ниже.
            p.spawn(Node { bottom: px(34), ..crate::menu::low(&f) }).with_children(|p| escape(p, &f, "Закрыть"));
        });
    });
    commands.spawn(veil(Sheet::Journal, 3)).with_children(|p| {
        p.spawn(frame(&f)).with_children(|p| {
            p.spawn(title(&f, "ЗАПИСКИ"));
            p.spawn((Body::Notes, Scroll, Node { width: px(f.pick(520.0, 470.0)), height: f.pick(px(730), auto()), bottom: f.pick(auto(), px(0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(22.0, 0.0)), overflow: Overflow::scroll_y(), ..at(f.left(), f.body()) }));
            page(p, &f, Node { width: px(f.pick(860.0, 830.0)), flex_direction: FlexDirection::Column, row_gap: px(24), ..at(f.pick(760.0, 560.0), f.body()) }, Body::Page, |_| {});
            p.spawn(crate::menu::low(&f)).with_children(|p| escape(p, &f, "Закрыть"));
        });
    });
    commands.spawn(veil(Sheet::Pause, 4)).with_children(|p| {
        p.spawn(title(&f, "ПАУЗА"));
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(26.0, 8.0)), ..at(f.left(), f.body()) }).with_children(|p| {
            for (t, press) in [("Продолжить", Press::Resume), ("Управление", Press::Help), ("Настройки", Press::Settings), ("Сохранить", Press::Save), ("Сообщить об ошибке", Press::Report), ("в меню", Press::Leave), ("из игры", Press::Quit)] {
                if f.touch && press == Press::Report {
                    // Столбцу под пальцы хватает высоты на шесть пунктов, этот стоит справа.
                    continue;
                }
                let exit = matches!(press, Press::Leave | Press::Quit);
                let mut e = p.spawn(item(&f, if exit { "" } else { t }, ITEM, press));
                if exit {
                    e.insert(Exit(t));
                }
                if press == Press::Save {
                    e.insert(Store);
                }
            }
            // На телефоне под пунктами места нет, слова стоят справа от них.
            let node = f.pick(column(26.0), Node { width: px(600), flex_direction: FlexDirection::Column, row_gap: px(16), ..at(720.0, 24.0) });
            p.spawn(node).with_children(|p| {
                if f.touch {
                    p.spawn(item(&f, "Сообщить об ошибке", ITEM, Press::Report));
                }
                p.spawn((Said, text(&f, "", TEXT, DIM)));
                // Код создателя: им возвращаются те, у кого игра закрылась.
                p.spawn((Invite, Node { display: Display::None, ..column(f.pick(8.0, 2.0)) })).with_children(|p| {
                    p.spawn(text(&f, "Код для друга через интернет:", TEXT, DIM));
                    p.spawn((Pass, head(&f, "", 30.0, 400, BONE)));
                    p.spawn(item(&f, "Скопировать ссылку", 32.0, Press::Copy));
                });
            });
        });
    });
    commands.spawn(veil(Sheet::Help, 4)).with_children(|p| help(p, &f, &icons));
    commands.spawn(veil(Sheet::Settings, 4)).with_children(|p| crate::settings::sheet(p, &f, Press::Help));
    commands.spawn((Sheet::Sleep, Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, row_gap: px(24), ..full() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.94)), GlobalZIndex(3), Visibility::Hidden)).with_children(|p| {
        p.spawn((SleepClock, stencil(&f, "", 84.0, 500, BONE)));
        p.spawn(row(12.0)).with_children(|p| {
            if f.touch {
                p.spawn(text(&f, "Коснитесь экрана, чтобы встать", TEXT, BONE));
                return;
            }
            p.spawn(cap(&f, Action::Use, BONE));
            p.spawn(text(&f, "Встать", TEXT, BONE));
        });
    });
    commands.spawn(veil(Sheet::End, 5)).with_children(|p| {
        p.spawn((Body::End, Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(16.0, 8.0)), ..at(f.left(), f.pick(TOP - 4.0, 24.0)) }));
        let low = crate::menu::low(&f);
        // На телефоне итог занимает всю высоту слева.
        p.spawn(if f.touch { Node { left: px(980), ..low } } else { low }).with_children(|p| {
            p.spawn((Body::After, column(f.pick(26.0, 8.0))));
            p.spawn(item(&f, "Выйти из игры", ITEM, Press::Quit));
        });
    });
}

/// Строка с тем, что используют, и полоса под ней.
fn busy_node(p: &mut ChildSpawnerCommands, f: &Fonts, node: Node) {
    p.spawn((Busy::All, Node { display: Display::None, flex_direction: FlexDirection::Column, row_gap: px(7), ..node })).with_children(|p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(12.0) }).with_children(|p| {
            p.spawn((Busy::What, text(f, "", TEXT, BONE), TextLayout::no_wrap()));
            p.spawn((Busy::Left, stencil(f, "", 25.0, 400, BONE)));
        });
        p.spawn((Node { width: percent(100), height: px(10), ..default() }, BackgroundColor(BONE.with_alpha(0.12)))).with_child((Busy::Bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(RUST)));
        if !f.touch {
            p.spawn((Busy::Note, text(f, "Стойте на месте, иначе прервётся", 22.0, DIM)));
        }
    });
}
/// Сумка под пальцы: ячейки, бирка с кнопками, справа шкалы, раны и состояние.
fn pocket(p: &mut ChildSpawnerCommands, f: &Fonts) {
    let (size, gap) = cell(f);
    p.spawn(title(f, "СУМКА"));
    p.spawn((Body::Load, Node { width: px(420), ..at(262.0, 36.0) }));
    busy_node(p, f, Node { width: px(280), ..at(706.0, 24.0) });
    let wide = COLS as f32 * (size + gap) - gap + 12.0;
    p.spawn((Body::Grid, Field, Scroll, Node { width: px(wide), bottom: px(0), padding: UiRect { bottom: px(24), ..UiRect::all(px(4)) }, flex_wrap: FlexWrap::Wrap, column_gap: px(gap), row_gap: px(gap), align_content: AlignContent::FlexStart, overflow: Overflow::scroll_y(), ..at(f.left() - 4.0, f.body() - 4.0) }));
    // Бирка сверху, кнопки прижаты к низу: на них не надо смотреть, чтобы попасть.
    p.spawn((Body::Tag, Node { bottom: px(24), justify_content: JustifyContent::SpaceBetween, width: px(372), ..Node { flex_direction: FlexDirection::Column, row_gap: px(12), ..at(706.0, f.body()) } }));
    p.spawn((Scroll, Node { right: px(24), bottom: px(0), padding: UiRect::bottom(px(24)), flex_direction: FlexDirection::Column, row_gap: px(18), overflow: Overflow::scroll_y(), ..at(1108.0, f.body()) })).with_children(|p| {
        p.spawn((Body::Levels, Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..default() }));
        p.spawn((Body::Man, Node { flex_shrink: 0.0, ..column(8.0) }));
        p.spawn((Body::State, Node { flex_shrink: 0.0, ..column(12.0) }));
    });
    zones(p, f);
}

/// Экран управления. Его показывают и пауза, и главное меню. Клавиши на нём и меняют.
pub fn help(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons) {
    p.spawn(title(f, "УПРАВЛЕНИЕ"));
    if f.touch {
        let all = &crate::touch::HELP;
        page(p, f, Node { width: px(1344), column_gap: px(40), ..at(f.left(), f.body()) }, (), |p| {
            for side in all.chunks(all.len() / 2) {
                p.spawn(Node { width: px(652), flex_shrink: 0.0, ..column(18.0) }).with_children(|p| {
                    for (keys, what) in side {
                        p.spawn(row(24.0)).with_children(|p| {
                            p.spawn(Node { width: px(124), flex_shrink: 0.0, justify_content: JustifyContent::FlexEnd, ..row(6.0) }).with_children(|p| {
                                for k in *keys {
                                    match crate::touch::mark(k) {
                                        Some(g) => badge(p, icons, g, 46.0),
                                        None => _ = p.spawn(key(f, *k, BONE)),
                                    }
                                }
                            });
                            p.spawn(text(f, *what, TEXT, BONE));
                        });
                    }
                });
            }
        });
        return;
    }
    for (k, side) in HELP.chunks(HELP.len().div_ceil(2)).enumerate() {
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(26), ..at(LEFT + 840.0 * k as f32, BODY) }).with_children(|p| {
            for (all, what) in side {
                p.spawn(row(24.0)).with_children(|p| {
                    // Длинные названия клавиш переходят на вторую строку.
                    p.spawn(Node { width: px(198), flex_shrink: 0.0, justify_content: JustifyContent::FlexEnd, flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..row(6.0) }).with_children(|p| {
                        for h in *all {
                            match h {
                                Hold::Own(a) => _ = p.spawn(keys::button(f, *a)),
                                Hold::Fixed(k) => _ = p.spawn(key(f, *k, DIM)),
                            }
                        }
                    });
                    p.spawn((text(f, *what, TEXT, BONE), TextLayout::no_wrap()));
                });
            }
        });
    }
    keys::foot(p, f);
}

fn visible(s: Res<Session>, screen: Res<Screen>, mut sheets: Query<(&Sheet, &mut Visibility)>) {
    let v = s.now();
    let end = v.summary.is_some();
    for (p, mut vis) in &mut sheets {
        let on = match p {
            Sheet::Bag => *screen == Screen::Bag && !end && !v.me.asleep,
            Sheet::Journal => *screen == Screen::Journal && !end,
            Sheet::Pause => *screen == Screen::Pause && !end,
            Sheet::Help => *screen == Screen::Help && !end,
            Sheet::Settings => *screen == Screen::Settings && !end,
            Sheet::Sleep => v.me.asleep && !end,
            Sheet::End => end,
        };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}
fn hide(mut sheets: Query<&mut Visibility, With<Sheet>>, mut screen: ResMut<Screen>) {
    sheets.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    *screen = Screen::Game;
}

fn keys((keys, acts): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<Action>>), s: Res<Session>, mut screen: ResMut<Screen>, point: Res<Point>, mut c: ResMut<Controls>, window: Single<Ref<Window>>, auto: Option<Res<Shots>>, mut reading: ResMut<Reading>) {
    // Отчёт закрывается сам, см. `report`.
    if s.now().summary.is_some() || matches!(*screen, Screen::Snap | Screen::Report) {
        return;
    }
    let toggle = |now: Screen, to: Screen| if now == to { Screen::Game } else { to };
    if keys.just_pressed(KeyCode::Escape) {
        *screen = match *screen {
            Screen::Game => Screen::Pause,
            Screen::Help | Screen::Settings => Screen::Pause,
            _ => Screen::Game,
        };
    } else if !matches!(*screen, Screen::Pause | Screen::Help | Screen::Settings) && !s.now().me.down && s.now().flight.is_none() {
        if acts.just_pressed(Action::Bag) {
            *screen = toggle(*screen, Screen::Bag);
        }
        if acts.just_pressed(Action::Journal) {
            *screen = toggle(*screen, Screen::Journal);
            // Открывают ради новой записки.
            reading.0 = 0;
        }
        if *screen == Screen::Bag
            && acts.just_pressed(Action::Drop)
            && let Some((k, (i, n))) = point.cell.and_then(|k| Some((k, s.at(k)?)))
        {
            // Одну вещь, с Shift всю стопку.
            c.order(Order::Lay(k, i, if keys.pressed(KeyCode::ShiftLeft) { n } else { 1 }));
        }
        if *screen == Screen::Bag
            && let Some(k) = SLOTS.iter().position(|a| acts.just_pressed(*a))
            && let Some((from, n)) = point.cell.filter(|c| *c != k).and_then(|c| Some((c, s.at(c)?.1)))
        {
            c.order(Order::Move(from, k, n));
        }
    }
    // Ушли в другое окно — пауза.
    if !window.focused && window.is_changed() && auto.is_none() && !matches!(*screen, Screen::Pause | Screen::Help | Screen::Settings) {
        *screen = Screen::Pause;
    }
}

/// Куда показывает курсор: вещь остаётся на бирке, пока не навели на другую.
fn point(s: Res<Session>, f: Res<Fonts>, drag: Res<Drag>, screen: Res<Screen>, things: Query<(&Hovered, &Press)>, limbs: Query<(&Hovered, &Limb)>, mut point: ResMut<Point>) {
    if *screen != Screen::Bag {
        return;
    }
    let full = |c: &usize| s.at(*c).is_some();
    let thing = things.iter().find_map(|(h, p)| if let Press::Thing(c) = p { h.0.then_some(*c) } else { None });
    let thing = thing.or(drag.over.filter(|_| drag.held().is_none())).filter(full);
    // Палец подняли, а рана остаётся выбранной, пока не коснулись другого.
    let part = limbs.iter().find(|l| l.0.0).map(|l| l.1.0).or(point.part.filter(|_| f.touch && thing.is_none()));
    let mut to = thing.or(point.cell);
    if let Some(w) = part.and_then(|p| worst(s.wounds(), p)) {
        to = cures(w).iter().find_map(|i| s.find(*i)).or(to);
    }
    let to = to.filter(full).or_else(|| s.rows().first().map(|r| r.cell));
    if point.cell != to || point.part != part {
        (point.cell, point.part) = (to, part);
    }
}

/// Самая тяжёлая рана на части тела.
fn worst(all: &[Wound], p: Part) -> Option<&Wound> {
    all.iter().filter(|w| w.part == p).max_by(|a, b| a.bleeds().cmp(&b.bleeds()).then(b.dressed.cmp(&a.dressed)).then(a.size.total_cmp(&b.size)))
}

/// Щелчок по вещи или по ране.
fn click(e: On<PointerPress>, f: Res<Fonts>, s: Option<Res<Session>>, things: Query<&Press>, limbs: Query<&Limb>, point: Res<Point>, mut c: ResMut<Controls>, mut drag: ResMut<Drag>, window: Single<&Window>) {
    let Some(s) = s else { return };
    let left = e.button == PointerButton::Primary;
    if let Ok(Press::Thing(k)) = things.get(e.entity) {
        if left && let Some((i, _)) = s.at(*k) {
            // Щелчок это или перетаскивание, станет ясно, когда кнопку отпустят.
            drag.press(*k, i, window.physical_cursor_position().unwrap_or_default());
        }
    } else if let Ok(l) = limbs.get(e.entity)
        && left
        && !f.touch
        && let Some((k, (i, _))) = point.cell.and_then(|k| Some((k, s.at(k)?)))
        && worst(s.wounds(), l.0).is_some_and(|w| cures(w).contains(&i))
    {
        c.order(Order::Use(k, i));
    }
}
fn turn(e: On<Activate>, all: Query<&Press>, mut reading: ResMut<Reading>) {
    if let Ok(Press::Note(k)) = all.get(e.entity) {
        reading.0 = *k;
    }
}

/// То, что сейчас на экранах. Собирается заново, только когда изменилось.
#[derive(Default, PartialEq)]
struct Shown {
    cargo: Option<Cargo>,
    rows: Option<Vec<Row>>,
    tag: Option<(Option<Row>, Option<Part>)>,
    wounds: Option<(Vec<Wound>, Option<Part>, Vec<(usize, Item)>)>,
    levels: Option<[u32; 4]>,
    state: Option<(u32, u32, Vec<Sign>)>,
    notes: Option<(Vec<String>, usize, String)>,
    end: Option<Summary>,
    /// Итог досматривают без создателя.
    alone: bool,
}

fn fill(mut commands: Commands, s: Res<Session>, screen: Res<Screen>, f: Res<Fonts>, icons: Res<Icons>, point: Res<Point>, reading: Res<Reading>, set: Res<Settings>, mut shown: Local<Shown>, bodies: Query<(Entity, &Body)>) {
    let v = s.now();
    let me = &v.me;
    let mut rebuild = |b: Body, make: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        for (e, _) in bodies.iter().filter(|x| *x.1 == b) {
            commands.entity(e).despawn_related::<Children>().with_children(|p| make(p));
        }
    };
    if set.is_changed() {
        // На бирке клавиши.
        shown.tag = None;
    }
    if *screen == Screen::Bag {
        let cargo = s.cargo();
        if shown.cargo != Some(cargo) {
            rebuild(Body::Load, &mut |p| load(p, &f, &cargo));
            shown.cargo = Some(cargo);
        }
        let rows = s.rows();
        let tag = (rows.iter().find(|r| Some(r.cell) == point.cell).cloned(), point.part);
        if shown.rows.as_ref() != Some(&rows) {
            rebuild(Body::Grid, &mut |p| grid(p, &f, &icons, &rows));
            shown.rows = Some(rows.clone());
        }
        if shown.tag.as_ref() != Some(&tag) {
            let wound = tag.1.and_then(|p| worst(s.wounds(), p));
            // Рана есть, а лечить нечем: бирка не про неё, говорим, что искать.
            let need = wound.filter(|w| !tag.0.as_ref().is_some_and(|r| cures(w).contains(&r.item))).and_then(|w| cures(w).first()).map(|i| s.item_name(*i).to_lowercase());
            rebuild(Body::Tag, &mut |p| match (&need, &tag.0) {
                (Some(n), _) => _ = p.spawn(text(&f, format!("Чтобы вылечить, нужен предмет: {n}"), TEXT, BONE)),
                (_, Some(r)) => label(p, &f, &icons, &set, r),
                _ => _ = p.spawn(text(&f, "Сумка пуста", TEXT, BONE)),
            });
            shown.tag = Some(tag);
        }
        let wounds = (s.wounds().to_vec(), point.part, rows.iter().filter(|r| r.worn).map(|r| (r.cell, r.item)).collect::<Vec<_>>());
        if shown.wounds.as_ref() != Some(&wounds) {
            rebuild(Body::Man, &mut |p| if f.touch { hurts(p, &f, &wounds.0, wounds.1) } else { man(p, &f, &icons, &wounds.0, &wounds.2) });
            shown.wounds = Some(wounds);
        }
        let levels = [me.hp, me.food, me.water, me.stamina].map(|v| v.max(0.0).ceil() as u32);
        if shown.levels != Some(levels) {
            rebuild(Body::Levels, &mut |p| {
                for (g, v) in [Glyph::Heart, Glyph::Food, Glyph::Water, Glyph::Stamina].into_iter().zip(levels) {
                    let v = v as f32;
                    p.spawn(Node { align_items: AlignItems::Center, width: px(64), ..column(4.0) }).with_children(|p| {
                        sign(p, &icons, g, 56.0, v, tone(v));
                        p.spawn(stencil(&f, format!("{v:.0}"), 25.0, 400, if v < DANGER { ALARM } else { tone(v) }));
                    });
                }
            });
            shown.levels = Some(levels);
        }
        let state = (v.day, (v.clock * 60.0) as u32, me.signs.clone());
        if shown.state.as_ref() != Some(&state) {
            rebuild(Body::State, &mut |p| {
                p.spawn(row(24.0)).with_children(|p| {
                    p.spawn(text(&f, format!("День {}", state.0), 25.0, DIM));
                    p.spawn(stencil(&f, clock(v.clock), 30.0, 400, BONE));
                });
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(12), ..row(34.0) }).with_children(|p| {
                    for s in &state.2 {
                        p.spawn(row(12.0)).with_children(|p| {
                            sign(p, &icons, s.mark, 32.0, 100.0, if s.bad { RED } else { BONE });
                            p.spawn(text(&f, s.text.clone(), 25.0, if s.bad { ALARM } else { BONE }));
                        });
                    }
                });
            });
            shown.state = Some(state);
        }
    }
    if *screen == Screen::Journal {
        // Свежие сверху.
        let notes: Vec<_> = me.journal.iter().rev().collect();
        let open = reading.0.min(notes.len().saturating_sub(1));
        let place = notes.get(open).and_then(|n| n.1).map(|c| s.place(c)).unwrap_or_default();
        let now = (notes.iter().map(|n| n.0.clone()).collect(), open, place);
        if shown.notes.as_ref() != Some(&now) {
            rebuild(Body::Notes, &mut |p| {
                for (k, n) in notes.iter().enumerate() {
                    let mut e = p.spawn((Press::Note(k), bevy::ui_widgets::Button, Hovered::default(), Node { flex_shrink: 0.0, min_height: f.pick(auto(), px(TAP)), align_items: AlignItems::Center, ..default() }, children![(text(&f, opening(&n.0), TEXT, BONE), TextLayout::no_wrap())]));
                    if k == open {
                        e.insert(Chosen);
                    }
                }
            });
            rebuild(Body::Page, &mut |p| {
                let Some(n) = notes.get(open) else {
                    p.spawn(text(&f, "Пока ни одной. Записки лежат в ящиках и шкафах", TEXT, BONE));
                    return;
                };
                p.spawn((Node { width: percent(100), min_height: px(f.pick(520.0, 460.0)), padding: f.pick(UiRect::axes(px(72), px(60)), UiRect::axes(px(56), px(48))), flex_shrink: 0.0, ..default() }, ImageNode { image: icons.paper.clone(), image_mode: NodeImageMode::Stretch, visual_box: VisualBox::BorderBox, ..default() })).with_child(written(&f, bare(&n.0), 42.0));
                if !now.2.is_empty() {
                    p.spawn(text(&f, capital(&now.2), TEXT, BONE));
                }
            });
            shown.notes = Some(now);
        }
    }
    if shown.end != v.summary || shown.alone != s.alone() {
        (shown.end, shown.alone) = (v.summary.clone(), s.alone());
        if let Some(e) = &v.summary {
            rebuild(Body::After, &mut |p| after(p, &f, s.can_gather(), v.people.len() > 1, s.alone()));
            let score = s.real().then(|| crate::keeper::score(e, span)).flatten();
            rebuild(Body::End, &mut |p| summary(p, &f, e, v, score.as_deref()));
        }
    }
}

fn said(time: Res<Time>, l: Res<crate::lobby::Lobby>, s: Res<Session>, mut t: Single<&mut Text, With<Said>>, mut store: Single<&mut Node, With<Store>>, mut busy: Local<f32>) {
    let own = s.can_gather() || l.posed.is_some();
    show(&mut store, own);
    let r = crate::keeper::lock(&l.report);
    // Запись короче мгновения: держим слово, чтобы нажатие было заметно и во второй раз.
    *busy = if r.ask || r.save == Saved::Now { 0.6 } else { *busy - time.delta_secs() };
    let save = if *busy > 0.0 { Saved::Now.words() } else { r.save.words() };
    let guest = if s.pausable() || s.can_gather() { "" } else { "Партию сохраняет создатель. Если выйдете, ваши вещи и место в ней останутся" };
    let all: Vec<&str> = [guest, save.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    t.set_if_neq(Text(all.join("\n")));
}

fn invite(l: Res<crate::lobby::Lobby>, s: Res<Session>, desk: Res<crate::report::Desk>, mut block: Single<&mut Node, With<Invite>>, mut t: Single<&mut Text, With<Pass>>) {
    let code = if let Door::Open(c) | Door::Lost(c) = l.posed.clone().unwrap_or_else(|| s.door()) { c.to_string() } else { String::new() };
    // На снимок для отчёта код не попадает: по нему войдёт кто угодно.
    show(&mut block, !code.is_empty() && !desk.shooting());
    t.set_if_neq(Text(code));
}

fn exit(s: Res<Session>, all: Query<(&Exit, &Children)>, mut texts: Query<&mut Text>) {
    let what = if s.pausable() || s.can_gather() { "Сохранить и выйти" } else { "Выйти" };
    for (to, kids) in &all {
        if let Some(mut t) = kids.first().and_then(|k| texts.get_mut(*k).ok()) {
            t.set_if_neq(Text(format!("{what} {}", to.0)));
        }
    }
}

fn clock(h: f32) -> String {
    format!("{:02}:{:02}", h as u32, (h.fract() * 60.0) as u32)
}
/// Дробь с запятой, без лишнего нуля.
fn num(v: f32) -> String {
    let s = format!("{v:.1}").replace('.', ",");
    s.strip_suffix(",0").map(String::from).unwrap_or(s)
}

/// Записка без кавычек, в которых её приводят. Чужие слова с кавычками внутри и «Журнал КПП: «…»» остаются как есть.
pub fn bare(s: &str) -> &str {
    let Some(inner) = s.trim_end_matches('.').strip_prefix('«').and_then(|t| t.strip_suffix('»')) else { return s };
    let mut depth = 0;
    let whole = inner.chars().all(|c| {
        depth += match c {
            '«' => 1,
            '»' => -1,
            _ => 0,
        };
        depth >= 0
    });
    if whole { inner } else { s }
}

/// Первые слова записки для списка.
fn opening(s: &str) -> String {
    const MOST: usize = 34;
    let line = s.lines().next().unwrap_or_default().trim_start_matches('«');
    if line.chars().count() <= MOST {
        return line.into();
    }
    let cut: String = line.chars().take(MOST).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0);
    format!("{}…", words.trim_end_matches([',', '.', ':', ';', ' ']))
}

/// Неподвижный знак, закрашенный снизу на `v` процентов.
fn sign(p: &mut ChildSpawnerCommands, icons: &Icons, g: Glyph, size: f32, v: f32, color: Color) {
    let (node, all) = glyph(size);
    p.spawn((node, ImageNode::new(icons.base(g)))).with_children(|p| {
        p.spawn(window(all, if v >= 100.0 { 110.0 } else { v })).with_child((Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), ..picture(all) }, ImageNode { color, image: icons.fill(g), ..default() }));
    });
}

/// Вес и объём над одной полосой: она про то, чего осталось меньше.
fn load(p: &mut ChildSpawnerCommands, f: &Fonts, c: &Cargo) {
    let (kg, l) = (c.kg / c.easy, c.litres / c.room.max(0.1));
    let part = kg.max(l);
    p.spawn(Node { width: percent(100), ..column(9.0) }).with_children(|p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(0.0) }).with_children(|p| {
            for (v, of, unit, full) in [(c.kg, c.easy, "кг", kg), (c.litres, c.room, "л", l)] {
                p.spawn(row(6.0)).with_children(|p| {
                    p.spawn(stencil(f, num(v), 25.0, 400, if full > 1.0 { RUST } else { BONE }));
                    p.spawn(stencil(f, format!("из {} {unit}", num(of)), 25.0, 400, DIM));
                });
            }
        });
        p.spawn((Node { width: percent(100), height: px(6), ..default() }, BackgroundColor(BONE.with_alpha(0.05)), children![(Node { width: percent(part.min(1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(if kg > 1.0 { RUST } else { BONE }))]));
    });
}

/// Сколько ячеек сумки показать: полные ряды, и в последнем всегда есть свободная.
fn nooks(last: usize) -> usize {
    ((last + 1).saturating_sub(QUICK)).div_ceil(COLS).max(ROWS) * COLS
}

fn grid(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, rows: &[Row]) {
    let side = cell(f).0;
    // На компьютере нижний ряд под сумкой. На телефоне для него там нет места, поэтому его девять ячеек идут первыми.
    let from = if f.touch { 0 } else { QUICK };
    let digit = |p: &mut ChildSpawnerCommands, k: usize, held: bool| {
        if k < QUICK {
            p.spawn(Node { position_type: PositionType::Absolute, left: px(8), bottom: px(3), ..default() }).with_child((stencil(f, (k + 1).to_string(), 22.0, 400, if held { RUST } else { DIM }), shade()));
        }
    };
    for k in from..QUICK + nooks(rows.last().map_or(0, |r| r.cell + 1)) {
        if f.touch && k == QUICK {
            p.spawn(Node { width: percent(100), height: px(10), ..default() });
        }
        let Some(r) = rows.iter().find(|r| r.cell == k) else {
            p.spawn((Press::Thing(k), Back(0.012), Hovered::default(), picture(side), BackgroundColor(BONE.with_alpha(0.012)))).with_children(|p| digit(p, k, false));
            continue;
        };
        p.spawn((Press::Thing(k), Back(0.035), Hovered::default(), picture(side), BackgroundColor(BONE.with_alpha(0.035)))).with_children(|p| {
            // Испорченное тускнеет: его видно и без чтения.
            p.spawn((Node { position_type: PositionType::Absolute, left: px(8), top: px(8), ..picture(side - 16.0) }, ImageNode { color: if r.rotten { Color::srgb(0.62, 0.5, 0.42) } else { Color::srgb(0.93, 0.93, 0.93) }, image: icons.item(r.item), ..default() }));
            if r.n > 1 {
                p.spawn(Node { position_type: PositionType::Absolute, right: px(8), bottom: px(3), ..default() }).with_child((stencil(f, r.n.to_string(), 24.0, 500, BONE), shade()));
            }
            // Одежду и сумки надевают сами, как только взяли: иначе ищут, чем бы их надеть.
            if r.worn {
                p.spawn(Node { position_type: PositionType::Absolute, left: px(8), top: px(3), ..default() }).with_child((stencil(f, "надето", 22.0, 500, BONE), shade()));
            }
            if let Some(v) = r.left {
                p.spawn((Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: percent(v * 100.0), height: px(4), ..default() }, BackgroundColor(if r.rotten || v < 0.15 { RED } else { DIM })));
            }
            digit(p, k, r.held);
            p.spawn(rise(k));
        });
    }
}
/// Насколько светла ячейка сама по себе.
#[derive(Component)]
struct Back(f32);
/// Выбранная ячейка обведена, а пока вещь в руке, та, куда она ляжет.
fn mark(mut commands: Commands, point: Res<Point>, drag: Res<Drag>, mut cells: Query<(Entity, &Press, &Back, &mut BackgroundColor, Has<Outline>)>) {
    for (e, p, b, mut back, lined) in &mut cells {
        let on = matches!(p, Press::Thing(c) if Some(*c) == if drag.held().is_some() { drag.over } else { point.cell });
        back.set_if_neq(BackgroundColor(if on { RUST.with_alpha(0.08) } else { BONE.with_alpha(b.0) }));
        if on && !lined {
            commands.entity(e).insert(Outline::new(px(3), px(0), RUST));
        } else if !on && lined {
            commands.entity(e).remove::<Outline>();
        }
    }
}

/// Складская бирка с описанием и под ней то, что сделают кнопки мыши.
fn label(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, set: &Settings, r: &Row) {
    let slices = TextureSlicer { border: BorderRect::all(CUT), ..default() };
    if f.touch {
        return tag(p, f, icons, r, slices);
    }
    p.spawn((Node { width: px(372), padding: UiRect { left: px(30), right: px(30), top: px(25), bottom: px(24) }, margin: UiRect::bottom(px(20)), ..column(0.0) }, ImageNode { image: icons.tag.clone(), image_mode: NodeImageMode::Sliced(slices), visual_box: VisualBox::BorderBox, ..default() })).with_children(|p| {
        p.spawn((Node { width: px(32), height: px(32), border: UiRect::all(px(5)), border_radius: BorderRadius::MAX, align_self: AlignSelf::Center, margin: UiRect::bottom(px(10)), ..default() }, BackgroundColor(Color::srgb(0.082, 0.075, 0.059)), BorderColor::all(Color::srgb(0.627, 0.557, 0.408))));
        p.spawn((Node { align_self: AlignSelf::Center, margin: UiRect::bottom(px(6)), ..picture(112.0) }, ImageNode { color: Color::srgb(0.95, 0.95, 0.95), image: icons.item(r.item), ..default() }));
        let long = r.name.split(' ').map(|w| w.chars().count()).max().unwrap_or(0) > 11 || r.name.chars().count() > 22;
        p.spawn(head(f, r.name.to_uppercase(), if long { 32.0 } else { 42.0 }, 600, INK));
        p.spawn((text(f, set.keys.say(&r.about), 25.0, INK), Node { margin: UiRect::top(px(8)), ..default() }));
        if !r.note.is_empty() {
            p.spawn((text(f, r.note.clone(), 25.0, if r.rotten { Color::srgb(0.6, 0.12, 0.07) } else { Color::srgb(0.34, 0.29, 0.21) }), Node { margin: UiRect::top(px(6)), ..default() }));
        }
        p.spawn((Node { width: percent(100), height: px(2), margin: UiRect::vertical(px(14)), ..default() }, BackgroundColor(INK.with_alpha(0.45))));
        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..row(0.0) }, children![stencil(f, format!("{} шт.", r.n), 25.0, 400, INK), stencil(f, format!("{} кг", weight(r.kg)), 25.0, 400, INK)]));
    });
    if let Some(d) = &r.deed {
        let color = if d.ready { BONE } else { DIM.with_alpha(0.55) };
        p.spawn(row(12.0)).with_children(|p| {
            p.spawn(key(f, "ЛКМ", color));
            p.spawn(text(f, d.text.clone(), 25.0, color));
        });
    }
    p.spawn(row(8.0)).with_children(|p| {
        p.spawn(key(f, "Shift", BONE));
        p.spawn(key(f, "ЛКМ", BONE));
        p.spawn((text(f, if r.cell < QUICK { "В сумку" } else { "В нижний ряд" }, 25.0, BONE), Node { margin: UiRect::left(px(4)), ..default() }));
    });
    p.spawn(row(8.0)).with_children(|p| {
        p.spawn(cap(f, SLOTS[0], BONE));
        p.spawn(text(f, "…", 25.0, BONE));
        p.spawn(cap(f, SLOTS[SLOTS.len() - 1], BONE));
        p.spawn((text(f, "В эту ячейку ряда", 25.0, BONE), Node { margin: UiRect::left(px(4)), ..default() }));
    });
    // Одной строкой: под самым длинным описанием должно хватить места до «На землю» и «В мусор».
    p.spawn(row(12.0)).with_children(|p| {
        // Кнопки, которыми щёлкают по сумке, здесь только щёлкают.
        if !set.keys.of(Action::Drop).clicks() {
            p.spawn(cap(f, Action::Drop, BONE));
        }
        p.spawn(key(f, "ПКМ", BONE));
        p.spawn(text(f, "Выбросить", 25.0, BONE));
        if r.n > 1 {
            p.spawn(key(f, "Shift", BONE));
            p.spawn(text(f, "все", 25.0, BONE));
        }
    });
}
/// Бирка под пальцы: значок рядом с названием, под ней кнопки того, что можно сделать.
fn tag(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, r: &Row, slices: TextureSlicer) {
    let paper = Node { width: percent(100), flex_shrink: 1.0, min_height: px(0), overflow: Overflow::clip(), padding: UiRect { left: px(24), right: px(24), top: px(18), bottom: px(16) }, ..column(0.0) };
    p.spawn((paper, ImageNode { image: icons.tag.clone(), image_mode: NodeImageMode::Sliced(slices), visual_box: VisualBox::BorderBox, ..default() })).with_children(|p| {
        p.spawn(Node { flex_shrink: 0.0, ..row(16.0) }).with_children(|p| {
            p.spawn((picture(84.0), ImageNode { color: Color::srgb(0.95, 0.95, 0.95), image: icons.item(r.item), ..default() }));
            p.spawn(head(f, r.name.to_uppercase(), 30.0, 600, INK));
        });
        p.spawn((text(f, crate::touch::say(&r.about), 28.0, INK), Node { margin: UiRect::top(px(8)), flex_shrink: 0.0, ..default() }));
        if !r.note.is_empty() {
            p.spawn((text(f, r.note.clone(), 28.0, if r.rotten { Color::srgb(0.6, 0.12, 0.07) } else { Color::srgb(0.34, 0.29, 0.21) }), Node { margin: UiRect::top(px(6)), flex_shrink: 0.0, ..default() }));
        }
        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, margin: UiRect::top(px(10)), flex_shrink: 0.0, ..row(0.0) }, children![stencil(f, format!("{} шт.", r.n), 28.0, 400, INK), stencil(f, format!("{} кг", weight(r.kg)), 28.0, 400, INK)]));
    });
    let wide = || framed(Node { height: px(TAP), padding: UiRect::horizontal(px(16)), ..default() });
    p.spawn(Node { flex_shrink: 0.0, ..column(12.0) }).with_children(|p| {
        if let Some(d) = &r.deed {
            let mut e = p.spawn(item(f, d.text.clone(), 32.0, Press::Apply(r.cell, r.item)));
            e.insert(wide());
            if !d.ready {
                e.insert(InteractionDisabled);
            }
        }
        p.spawn(Node { width: percent(100), ..row(12.0) }).with_children(|p| {
            // Все в одну строку: ещё одна отняла бы место у описания.
            let small = || framed(Node { height: px(TAP), flex_grow: 1.0, padding: UiRect::horizontal(px(8)), ..default() });
            p.spawn(item(f, "Выбросить", 28.0, Press::Lay(r.cell, r.item, 1))).insert(small());
            if r.n > 1 {
                p.spawn(item(f, "Все", 28.0, Press::Lay(r.cell, r.item, r.n))).insert(small());
            }
            p.spawn(item(f, if r.cell < QUICK { "В сумку" } else { "В ряд" }, 28.0, Press::Shelve(r.cell))).insert(small());
        });
    });
}
/// Вес мелочи: патрон не весит «0 кг».
fn weight(kg: f32) -> String {
    if kg < 0.095 { format!("{kg:.2}").replace('.', ",") } else { num(kg) }
}

/// Части тела на рисунке 400×660. Своя левая рука слева, как будто смотришь на себя со спины.
fn limb(p: Part) -> [f32; 4] {
    match p {
        Part::Head => [152.0, 14.0, 96.0, 96.0],
        Part::Chest => [134.0, 122.0, 132.0, 118.0],
        Part::Belly => [134.0, 246.0, 132.0, 84.0],
        Part::ArmL => [72.0, 122.0, 54.0, 212.0],
        Part::ArmR => [274.0, 122.0, 54.0, 212.0],
        Part::LegL => [134.0, 340.0, 62.0, 292.0],
        Part::LegR => [204.0, 340.0, 62.0, 292.0],
    }
}
const PARTS: [Part; 7] = [Part::Head, Part::Chest, Part::Belly, Part::ArmL, Part::ArmR, Part::LegL, Part::LegR];

/// Что с раной, двумя короткими строками. true — ею надо заняться сейчас.
fn state(w: &Wound) -> (&'static str, bool) {
    match w.kind {
        Hurt::Cut if w.bleeds() => ("кровит", true),
        Hurt::Cut if !w.dressed => ("под жгутом", true),
        Hurt::Fracture if !w.dressed => ("без шины", true),
        Hurt::Burn if !w.dressed => ("не перевязан", false),
        Hurt::Cut => ("перевязана", false),
        Hurt::Burn => ("перевязан", false),
        Hurt::Fracture => ("в шине", false),
        Hurt::Bruise => ("", false),
    }
}

/// Силуэт из брусков, как тела в игре. Рана закрашивает часть тела.
fn man(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, wounds: &[Wound], worn: &[(usize, Item)]) {
    const K: f32 = 1.05;
    for part in PARTS {
        let [x, y, w, h] = limb(part).map(|v| v * K);
        let wound = worst(wounds, part);
        let (fill, line) = match wound.map(state) {
            Some((_, true)) => (RED.with_alpha(0.8), ALARM),
            Some(_) => (RUST.with_alpha(0.3), RUST),
            None => (BONE.with_alpha(0.03), BONE.with_alpha(0.2)),
        };
        let mut e = p.spawn((Node { width: px(w), height: px(h), border: UiRect::all(px(2)), ..at(x, y) }, BackgroundColor(fill), BorderColor::all(line)));
        if wound.is_some() {
            e.insert((Limb(part), Hovered::default()));
        }
        let Some(wound) = wound else { continue };
        // Выноска: у левых частей влево, у остальных вправо. Высоты разведены, чтобы строки не сошлись.
        let left = matches!(part, Part::ArmL | Part::LegL);
        let y = K * match part {
            Part::Head => 62.0,
            Part::Chest => 146.0,
            Part::Belly => 300.0,
            Part::ArmL | Part::ArmR => 222.0,
            Part::LegL | Part::LegR => 486.0,
        };
        let (from, to) = if left { (46.0, x + 14.0) } else { (x + w - 14.0, 380.0) };
        p.spawn((Node { width: px(to - from), height: px(2), ..at(from, y) }, BackgroundColor(line)));
        let node = Node { position_type: PositionType::Absolute, top: px(y - 17.0), align_items: if left { AlignItems::FlexEnd } else { AlignItems::FlexStart }, ..column(0.0) };
        let (what, bad) = state(wound);
        p.spawn(if left { Node { right: px(420.0 - 38.0), ..node } } else { Node { left: px(388), ..node } }).with_children(|p| {
            p.spawn((text(f, capital(wound.kind.name()), TEXT, BONE), TextLayout::no_wrap()));
            if !what.is_empty() {
                p.spawn((text(f, what, 23.0, if bad { ALARM } else { DIM }), TextLayout::no_wrap()));
            }
        });
    }
    // Поверх частей тела, но меньше них: по краю видно рану и можно щёлкнуть по ней.
    for &(k, i) in worn {
        let [x, y, side] = place(i).map(|v| v * K);
        p.spawn((Press::Thing(k), Back(0.0), Hovered::default(), Node { width: px(side), height: px(side), ..at(x, y) }, BackgroundColor(Color::NONE))).with_child((picture(side), ImageNode { color: Color::srgb(0.93, 0.93, 0.93), image: icons.item(i), ..default() }));
    }
}
/// Где на фигуре надетая вещь: лево, верх, сторона. Рюкзак рядом с плечом, иначе он закрыл бы куртку.
fn place(i: Item) -> [f32; 3] {
    match i {
        Item::Backpack => [40.0, 18.0, 92.0],
        Item::Vest => [164.0, 252.0, 72.0],
        _ => [152.0, 133.0, 96.0],
    }
}

/// Раны списком: в часть тела на рисунке пальцем не попасть. Касание находит в сумке то, чем лечат.
fn hurts(p: &mut ChildSpawnerCommands, f: &Fonts, wounds: &[Wound], chosen: Option<Part>) {
    for (part, wound) in PARTS.into_iter().filter_map(|p| Some((p, worst(wounds, p)?))) {
        let (what, bad) = state(wound);
        let line = if chosen == Some(part) { RUST } else if bad { ALARM } else { DIM };
        let node = Node { min_height: px(TAP), padding: UiRect::axes(px(16), px(6)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, ..column(0.0) };
        p.spawn((Limb(part), Hovered::default(), node, BorderColor::all(line))).with_children(|p| {
            p.spawn((text(f, capital(part.name()), TEXT, BONE), TextLayout::no_wrap()));
            let kind = wound.kind.name().to_lowercase();
            p.spawn((text(f, if what.is_empty() { kind } else { format!("{kind}, {what}") }, TEXT, if bad { ALARM } else { DIM }), TextLayout::no_wrap()));
        });
    }
}

/// Что делать после итога. По сети новую партию собирает создатель, остальных переносит в лобби вместе с ним.
fn after(p: &mut ChildSpawnerCommands, f: &Fonts, gather: bool, many: bool, alone: bool) {
    if gather {
        p.spawn(item(f, "Собрать всех снова", ITEM, Press::Gather));
    } else if many {
        p.spawn(text(f, if alone { "Создатель вышел из партии" } else { "Новую партию собирает создатель" }, TEXT, DIM));
    }
    p.spawn(if many { item(f, "Выйти из партии", ITEM, Press::Leave) } else { item(f, "Новая партия", ITEM, Press::Again) });
}

fn summary(p: &mut ChildSpawnerCommands, f: &Fonts, e: &Summary, v: &View, score: Option<&str>) {
    let me = v.k;
    let (title, why) = match e.end {
        End::Won if e.setup.aim != Aim::Plane => ("ВЫ УЕХАЛИ ИЗ ГОРОДА", None),
        End::Won if e.players.get(me).is_some_and(|p| p.flown) => ("ВЫ УЛЕТЕЛИ", None),
        End::Won => ("САМОЛЁТ УЛЕТЕЛ БЕЗ ВАС", None),
        End::Taken => ("ВЫ ПОГИБЛИ", e.players.get(me).and_then(|p| p.cause)),
    };
    p.spawn(stencil(f, title, f.pick(58.0, 48.0), 600, BONE));
    if let Some(c) = why {
        p.spawn(text(f, format!("Причина: {}", c.name()), TEXT, ALARM));
    }
    p.spawn(Node { height: px(f.pick(24.0, 8.0)), ..default() });
    let mut line = |name: String, v: String| {
        p.spawn(row(24.0)).with_children(|p| {
            p.spawn(Node { width: px(260), flex_shrink: 0.0, ..default() }).with_child(text(f, name, TEXT, DIM));
            p.spawn(stencil(f, v, TEXT, 400, BONE));
        });
    };
    line("Продержались".into(), format!("{}, день {}", span(e.lived), e.day));
    if let Some(s) = score {
        line(String::new(), s.into());
    }
    if let Some(s) = v.story.as_ref().filter(|_| e.setup.aim == Aim::Plane && e.end == End::Taken) {
        line("Побег".into(), crate::quest::reached(s));
    }
    line("Убито зомби".into(), e.kills.to_string());
    line("Обыскано ящиков".into(), e.searched.to_string());
    line("Город".into(), crate::menu::city(&e.setup));
    let won = e.end == End::Won;
    if e.players.len() > 1 {
        for (k, x) in e.players.iter().enumerate() {
            let how = match x.cause {
                Some(c) => c.name().to_string(),
                None if x.flown => "на борту".into(),
                None if won => "остался в городе".into(),
                None => "на ногах".into(),
            };
            line(if k == me { "Вы".into() } else { v.name(k) }, format!("{}, {how}, убито {}", span(x.lived), x.kills));
        }
    }
}

fn busy(s: Res<Session>, mut nodes: Query<(&Busy, &mut Node)>, mut texts: Query<(&Busy, &mut Text)>) {
    let d = s.now().me.doing.as_ref();
    for (b, mut n) in &mut nodes {
        match b {
            Busy::All => show(&mut n, d.is_some()),
            Busy::Note => show(&mut n, d.is_some_and(|d| d.still)),
            Busy::Bar => {
                let to = percent(d.map_or(0.0, |d| (d.part * 200.0).round() / 2.0));
                if n.width != to {
                    n.width = to;
                }
            }
            _ => {}
        }
    }
    let Some(d) = d else { return };
    for (b, mut t) in &mut texts {
        match b {
            Busy::What => _ = t.set_if_neq(Text(d.text.clone())),
            Busy::Left => _ = t.set_if_neq(Text(format!("{:.0} с", d.left.ceil()))),
            _ => {}
        }
    }
}

fn sleep_clock(s: Res<Session>, mut t: Single<&mut Text, With<SleepClock>>) {
    t.set_if_neq(Text(clock(s.now().clock)));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Point>()
        .init_resource::<Reading>()
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), hide)
        .add_systems(Update, (keys, visible, point, fill, mark, busy, sleep_clock, said, invite, exit).chain().run_if(in_state(Phase::Play)))
        .add_observer(click)
        .add_observer(turn);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Кавычки снимаются, только когда в них вся записка.
    #[test]
    fn note_loses_outer_quotes() {
        assert_eq!(bare("«Лида, я в 2-й. Женя»."), "Лида, я в 2-й. Женя");
        assert_eq!(bare("«Андрюха, «Ниву» не трогай»."), "Андрюха, «Ниву» не трогай");
        for s in ["Журнал КПП: «05:40. Тихо».", "«Нива» ушла, осталась «Лада».", "Ключ у Гали."] {
            assert_eq!(bare(s), s);
        }
    }

    #[test]
    fn note_opens_with_whole_words() {
        assert_eq!(opening("Ключ у Гали."), "Ключ у Гали.");
        let s = opening("Мама, мы ушли к тёте Вере на Садовую, еда в холодильнике.\nСаша");
        assert!(s.ends_with('…') && s.chars().count() <= 35 && !s.contains("Саша"), "{s}");
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!((num(18.0), num(14.25), weight(0.012)), ("18".into(), "14,2".into(), "0,01".into()));
    }

    /// Всё, что надевают, видно на фигуре и не накладывается друг на друга.
    #[test]
    fn worn_things_have_their_places() {
        let r = sim::Rules::standard();
        let worn: Vec<Item> = sim::ALL_ITEMS.into_iter().filter(|i| r.item(*i).room > 0.0 || r.item(*i).warm > 0.0).collect();
        assert!(worn.len() > 1);
        for (k, a) in worn.iter().enumerate() {
            for b in &worn[k + 1..] {
                let ([ax, ay, a1], [bx, by, b1]) = (place(*a), place(*b));
                assert!(ax + a1 <= bx || bx + b1 <= ax || ay + a1 <= by || by + b1 <= ay, "{a:?} {b:?}");
            }
        }
    }
    /// Рисунок симметричен, части не налезают друг на друга.
    #[test]
    fn limbs_do_not_overlap() {
        for (k, a) in PARTS.iter().enumerate() {
            for b in &PARTS[k + 1..] {
                let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (limb(*a), limb(*b));
                assert!(ax + aw <= bx || bx + bw <= ax || ay + ah <= by || by + bh <= ay, "{a:?} {b:?}");
            }
        }
    }
}
