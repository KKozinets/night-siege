//! Экраны поверх партии: сумка, записки, пауза, управление, сон, итог.
use crate::{
    Phase,
    about::cures,
    drag::{Drag, zones},
    icons::{CUT, Glyph, Icons},
    input::{Controls, HELP},
    session::{Cargo, End, Row, Session, Sign, View, capital},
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
    ui::VisualBox,
    ui_widgets::Activate,
};
use sim::{Hurt, Item, Part, Summary, Wound, span};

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
/// Слова сервера на паузе: сохранено ли, отвечает ли модель.
#[derive(Component)]
struct Said;
/// Выход в меню на паузе. Хранит партию создатель, поэтому у гостя пункт про сохранение не говорит.
#[derive(Component)]
struct Exit;
#[derive(Component)]
struct SleepClock;
/// Раненая часть тела: под курсором предлагает лекарство.
#[derive(Component)]
struct Limb(Part);

/// На что показывают в сумке.
#[derive(Resource, Default)]
pub struct Point {
    pub item: Option<Item>,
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

fn setup(mut commands: Commands, f: Res<Fonts>) {
    let veil = |s: Sheet, z: i32| (s, full(), BackgroundColor(VEIL), GlobalZIndex(z), Visibility::Hidden);
    // Сумка и записки занимают место образца 1920 точек и на широком экране стоят посередине.
    let frame = || Node { position_type: PositionType::Absolute, left: percent(50), margin: UiRect::left(px(-960)), width: px(1920), height: percent(100), ..default() };
    commands.spawn(veil(Sheet::Bag, 3)).with_children(|p| {
        p.spawn(frame()).with_children(|p| {
            p.spawn(title(&f, "СУМКА"));
            p.spawn((Body::Load, Node { width: px(486), ..at(360.0, 90.0) }));
            // Запас по краям, чтобы рамка выбранной ячейки не обрезалась, и ещё немного: на экране ниже 1080 точек
            // размеры округляются, и шестая ячейка уходила на новую строку.
            let side = |n: usize| n as f32 * (CELL + GAP) - GAP + 8.0;
            p.spawn((Body::Grid, Scroll, Node { width: px(side(COLS) + 4.0), height: px(side(ROWS)), padding: UiRect::all(px(4)), flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), align_content: AlignContent::FlexStart, overflow: Overflow::scroll_y(), ..at(LEFT - 4.0, BODY - 4.0) }));
            p.spawn((Body::State, Node { width: px(726), flex_direction: FlexDirection::Column, row_gap: px(16), ..at(LEFT, 838.0) }));
            zones(p, &f);
            p.spawn((Body::Tag, Node { flex_direction: FlexDirection::Column, row_gap: px(16), width: px(420), ..at(930.0, BODY) }));
            p.spawn((Body::Man, Node { width: px(420), height: px(690), ..at(1390.0, 176.0) }));
            p.spawn((Body::Levels, Node { width: px(420), justify_content: JustifyContent::SpaceBetween, ..at(1390.0, 880.0) }));
        });
    });
    commands.spawn(veil(Sheet::Journal, 3)).with_children(|p| {
        p.spawn(frame()).with_children(|p| {
            p.spawn(title(&f, "ЗАПИСКИ"));
            p.spawn((Body::Notes, Scroll, Node { width: px(520), height: px(780), flex_direction: FlexDirection::Column, row_gap: px(22), overflow: Overflow::scroll_y(), ..at(LEFT, BODY) }));
            p.spawn((Body::Page, Node { width: px(860), flex_direction: FlexDirection::Column, row_gap: px(24), ..at(760.0, BODY) }));
        });
    });
    commands.spawn(veil(Sheet::Pause, 4)).with_children(|p| {
        p.spawn(title(&f, "ПАУЗА"));
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(26), ..at(LEFT, BODY) }).with_children(|p| {
            for (t, press) in [("Продолжить", Press::Resume), ("Управление", Press::Help), ("Настройки", Press::Settings), ("", Press::Leave), ("Выйти из игры", Press::Quit)] {
                let mut e = p.spawn(item(&f, t, ITEM, press));
                if press == Press::Leave {
                    e.insert(Exit);
                }
            }
            p.spawn((Said, text(&f, "", TEXT, DIM)));
        });
    });
    commands.spawn(veil(Sheet::Help, 4)).with_children(|p| help(p, &f));
    commands.spawn(veil(Sheet::Settings, 4)).with_children(|p| crate::settings::sheet(p, &f));
    commands.spawn((Sheet::Sleep, Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, row_gap: px(24), ..full() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.94)), GlobalZIndex(3), Visibility::Hidden)).with_children(|p| {
        p.spawn((SleepClock, stencil(&f, "", 84.0, 500, BONE)));
        p.spawn(row(12.0)).with_children(|p| {
            if PHONE {
                p.spawn(text(&f, "Коснитесь экрана, чтобы встать", TEXT, BONE));
                return;
            }
            p.spawn(key(&f, "E", BONE));
            p.spawn(text(&f, "Встать", TEXT, BONE));
        });
    });
    commands.spawn(veil(Sheet::End, 5)).with_children(|p| {
        p.spawn((Body::End, Node { flex_direction: FlexDirection::Column, row_gap: px(16), ..at(LEFT, TOP - 4.0) }));
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(26), position_type: PositionType::Absolute, left: px(LEFT), bottom: px(TOP), ..default() }).with_children(|p| {
            p.spawn((Body::After, column(26.0)));
            p.spawn(item(&f, "Выйти из игры", ITEM, Press::Quit));
        });
    });
}

/// Экран управления. Его показывают и пауза, и главное меню.
pub fn help(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn(title(f, "УПРАВЛЕНИЕ"));
    let all: &[(&[&str], &str)] = if PHONE { &crate::touch::HELP } else { &HELP };
    let half = all.len() / 2;
    for (k, side) in [&all[..half], &all[half..]].into_iter().enumerate() {
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(26), ..at(LEFT + 840.0 * k as f32, BODY) }).with_children(|p| {
            for (keys, what) in side {
                p.spawn(row(24.0)).with_children(|p| {
                    p.spawn(Node { width: px(176), justify_content: JustifyContent::FlexEnd, ..row(6.0) }).with_children(|p| {
                        for k in *keys {
                            p.spawn(key(f, *k, BONE));
                        }
                    });
                    p.spawn((text(f, *what, TEXT, BONE), TextLayout::no_wrap()));
                });
            }
        });
    }
    p.spawn(Node { position_type: PositionType::Absolute, left: px(LEFT), bottom: px(TOP), ..default() }).with_children(|p| escape(p, f, "Назад"));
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

fn keys(keys: Res<ButtonInput<KeyCode>>, s: Res<Session>, mut screen: ResMut<Screen>, point: Res<Point>, mut c: ResMut<Controls>, window: Single<Ref<Window>>, auto: Option<Res<Shots>>, mut reading: ResMut<Reading>) {
    if s.now().summary.is_some() {
        return;
    }
    let toggle = |now: Screen, to: Screen| if now == to { Screen::Game } else { to };
    if keys.just_pressed(KeyCode::Escape) {
        *screen = match *screen {
            Screen::Game => Screen::Pause,
            Screen::Help | Screen::Settings => Screen::Pause,
            _ => Screen::Game,
        };
    } else if !matches!(*screen, Screen::Pause | Screen::Help | Screen::Settings) && !s.now().me.down {
        if keys.just_pressed(KeyCode::Tab) {
            *screen = toggle(*screen, Screen::Bag);
        }
        if keys.just_pressed(KeyCode::KeyJ) {
            *screen = toggle(*screen, Screen::Journal);
            // Открывают ради новой записки.
            reading.0 = 0;
        }
        if *screen == Screen::Bag
            && keys.just_pressed(KeyCode::KeyG)
            && let Some(i) = point.item
        {
            discard(&mut c, &s, i, &keys);
        }
    }
    // Ушли в другое окно — пауза.
    if !window.focused && window.is_changed() && auto.is_none() && !matches!(*screen, Screen::Pause | Screen::Help | Screen::Settings) {
        *screen = Screen::Pause;
    }
}

/// Куда показывает курсор: вещь остаётся на бирке, пока не навели на другую.
fn point(s: Res<Session>, screen: Res<Screen>, things: Query<(&Hovered, &Press)>, limbs: Query<(&Hovered, &Limb)>, mut point: ResMut<Point>) {
    if *screen != Screen::Bag {
        return;
    }
    let part = limbs.iter().find(|l| l.0.0).map(|l| l.1.0);
    let thing = things.iter().find_map(|(h, p)| if let Press::Thing(i) = p { h.0.then_some(*i) } else { None });
    let owned = |i: Item| s.now().me.bag.get(i as usize).is_some_and(|n| *n > 0);
    let mut to = thing.or(point.item);
    if let Some(w) = part.and_then(|p| worst(s.wounds(), p)) {
        to = cures(w).iter().copied().find(|i| owned(*i)).or(to);
    }
    let to = to.filter(|i| owned(*i)).or_else(|| s.rows().first().map(|r| r.item));
    if point.item != to || point.part != part {
        (point.item, point.part) = (to, part);
    }
}

/// Самая тяжёлая рана на части тела.
fn worst(all: &[Wound], p: Part) -> Option<&Wound> {
    all.iter().filter(|w| w.part == p).max_by(|a, b| a.bleeds().cmp(&b.bleeds()).then(b.dressed.cmp(&a.dressed)).then(a.size.total_cmp(&b.size)))
}

/// Выбросить одну вещь, с Shift все такие же. Их уже может не быть: бирка обновляется в следующем кадре.
fn discard(c: &mut Controls, s: &Session, i: Item, keys: &ButtonInput<KeyCode>) {
    let n = s.now().me.bag.get(i as usize).copied().unwrap_or(0);
    if n > 0 {
        c.put_down(i, if keys.pressed(KeyCode::ShiftLeft) { n } else { 1 });
    }
}

/// Щелчок по вещи или по ране.
fn click(e: On<PointerPress>, s: Option<Res<Session>>, things: Query<&Press>, limbs: Query<&Limb>, point: Res<Point>, keys: Res<ButtonInput<KeyCode>>, mut c: ResMut<Controls>, mut drag: ResMut<Drag>, window: Single<&Window>) {
    let Some(s) = s else { return };
    let (left, right) = (e.button == PointerButton::Primary, e.button == PointerButton::Secondary);
    if let Ok(Press::Thing(i)) = things.get(e.entity) {
        if left {
            // Щелчок это или перетаскивание, станет ясно, когда кнопку отпустят.
            drag.press(*i, window.physical_cursor_position().unwrap_or_default());
        } else if right {
            discard(&mut c, &s, *i, &keys);
        }
    } else if let Ok(l) = limbs.get(e.entity)
        && left
        && let Some(i) = point.item
        && worst(s.wounds(), l.0).is_some_and(|w| cures(w).contains(&i))
    {
        c.apply(i);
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
    wounds: Option<(Vec<Wound>, Option<Part>)>,
    levels: Option<[u32; 4]>,
    state: Option<(u32, u32, Vec<Sign>)>,
    notes: Option<(Vec<String>, usize, String)>,
    end: Option<Summary>,
}

fn fill(mut commands: Commands, s: Res<Session>, screen: Res<Screen>, f: Res<Fonts>, icons: Res<Icons>, point: Res<Point>, reading: Res<Reading>, mut shown: Local<Shown>, bodies: Query<(Entity, &Body)>) {
    let v = s.now();
    let me = &v.me;
    let mut rebuild = |b: Body, make: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        for (e, _) in bodies.iter().filter(|x| *x.1 == b) {
            commands.entity(e).despawn_related::<Children>().with_children(|p| make(p));
        }
    };
    if *screen == Screen::Bag {
        let cargo = s.cargo();
        if shown.cargo != Some(cargo) {
            rebuild(Body::Load, &mut |p| load(p, &f, &cargo));
            shown.cargo = Some(cargo);
        }
        let rows = s.rows();
        let tag = (rows.iter().find(|r| Some(r.item) == point.item).cloned(), point.part);
        if shown.rows.as_ref() != Some(&rows) {
            rebuild(Body::Grid, &mut |p| grid(p, &f, &icons, &rows));
            shown.rows = Some(rows);
        }
        if shown.tag.as_ref() != Some(&tag) {
            let wound = tag.1.and_then(|p| worst(s.wounds(), p));
            // Рана есть, а лечить нечем: бирка не про неё, говорим, что искать.
            let need = wound.filter(|w| !tag.0.as_ref().is_some_and(|r| cures(w).contains(&r.item))).and_then(|w| cures(w).first()).map(|i| s.item_name(*i).to_lowercase());
            rebuild(Body::Tag, &mut |p| match (&need, &tag.0) {
                (Some(n), _) => _ = p.spawn(text(&f, format!("Чтобы вылечить, нужен предмет: {n}"), TEXT, BONE)),
                (_, Some(r)) => label(p, &f, &icons, r),
                _ => _ = p.spawn(text(&f, "Сумка пуста. Вещи лежат в шкафах, ящиках и холодильниках", TEXT, BONE)),
            });
            shown.tag = Some(tag);
        }
        let wounds = (s.wounds().to_vec(), point.part);
        if shown.wounds.as_ref() != Some(&wounds) {
            rebuild(Body::Man, &mut |p| man(p, &f, &wounds.0));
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
                    let mut e = p.spawn((Press::Note(k), bevy::ui_widgets::Button, Hovered::default(), Node { flex_shrink: 0.0, ..default() }, children![(text(&f, opening(&n.0), TEXT, BONE), TextLayout::no_wrap())]));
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
                p.spawn((Node { width: percent(100), min_height: px(520), padding: UiRect::axes(px(72), px(60)), ..default() }, ImageNode { image: icons.paper.clone(), image_mode: NodeImageMode::Stretch, visual_box: VisualBox::BorderBox, ..default() })).with_child(written(&f, n.0.clone(), 42.0));
                if !now.2.is_empty() {
                    p.spawn(text(&f, capital(&now.2), TEXT, BONE));
                }
            });
            shown.notes = Some(now);
        }
    }
    if shown.end != v.summary {
        shown.end = v.summary.clone();
        if let Some(e) = &v.summary {
            rebuild(Body::After, &mut |p| after(p, &f, s.can_gather(), v.people.len() > 1));
            let score = s.real().then(|| crate::keeper::score(e, span)).flatten();
            rebuild(Body::End, &mut |p| summary(p, &f, e, v, score.as_deref()));
        }
    }
}

fn said(l: Res<crate::lobby::Lobby>, s: Res<Session>, mut t: Single<&mut Text, With<Said>>) {
    let r = crate::keeper::lock(&l.report);
    let guest = if s.pausable() || s.can_gather() { "" } else { "Партию сохраняет создатель. Если выйдете, ваши вещи и место в ней останутся" };
    let all: Vec<&str> = [guest, r.save.as_str(), r.mind.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    t.set_if_neq(Text(all.join("\n")));
}

fn exit(s: Res<Session>, all: Query<&Children, With<Exit>>, mut texts: Query<&mut Text>) {
    let label = if s.pausable() || s.can_gather() { "Сохранить и выйти в меню" } else { "Выйти в меню" };
    for k in all.iter().flatten() {
        if let Ok(mut t) = texts.get_mut(*k) {
            t.set_if_neq(Text(label.into()));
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

fn grid(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, rows: &[Row]) {
    let cells = rows.len().div_ceil(COLS).max(ROWS) * COLS;
    for k in 0..cells {
        let Some(r) = rows.get(k) else {
            p.spawn((picture(CELL), BackgroundColor(BONE.with_alpha(0.004))));
            continue;
        };
        p.spawn((Press::Thing(r.item), Back(if r.held { 0.035 } else { 0.012 }), Hovered::default(), picture(CELL), BackgroundColor(BONE.with_alpha(0.012)))).with_children(|p| {
            // Испорченное тускнеет: его видно и без чтения.
            p.spawn((Node { position_type: PositionType::Absolute, left: px(8), top: px(8), ..picture(96.0) }, ImageNode { color: if r.rotten { Color::srgb(0.62, 0.5, 0.42) } else { Color::srgb(0.93, 0.93, 0.93) }, image: icons.item(r.item), ..default() }));
            if r.n > 1 {
                p.spawn(Node { position_type: PositionType::Absolute, right: px(8), bottom: px(3), ..default() }).with_child((stencil(f, r.n.to_string(), 24.0, 500, BONE), shade()));
            }
            if let Some(v) = r.left {
                p.spawn((Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: percent(v * 100.0), height: px(4), ..default() }, BackgroundColor(if r.rotten || v < 0.15 { RED } else { DIM })));
            }
        });
    }
}
/// Насколько светла ячейка сама по себе.
#[derive(Component)]
struct Back(f32);
/// Выбранная ячейка обведена.
fn mark(mut commands: Commands, point: Res<Point>, mut cells: Query<(Entity, &Press, &Back, &mut BackgroundColor, Has<Outline>)>) {
    for (e, p, b, mut back, lined) in &mut cells {
        let on = matches!(p, Press::Thing(i) if Some(*i) == point.item);
        back.set_if_neq(BackgroundColor(if on { RUST.with_alpha(0.08) } else { BONE.with_alpha(b.0) }));
        if on && !lined {
            commands.entity(e).insert(Outline::new(px(3), px(0), RUST));
        } else if !on && lined {
            commands.entity(e).remove::<Outline>();
        }
    }
}

/// Складская бирка с описанием и под ней то, что сделают кнопки мыши.
fn label(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, r: &Row) {
    let slices = TextureSlicer { border: BorderRect::all(CUT), ..default() };
    p.spawn((Node { width: px(372), padding: UiRect { left: px(30), right: px(30), top: px(25), bottom: px(24) }, margin: UiRect::bottom(px(20)), ..column(0.0) }, ImageNode { image: icons.tag.clone(), image_mode: NodeImageMode::Sliced(slices), visual_box: VisualBox::BorderBox, ..default() })).with_children(|p| {
        p.spawn((Node { width: px(32), height: px(32), border: UiRect::all(px(5)), border_radius: BorderRadius::MAX, align_self: AlignSelf::Center, margin: UiRect::bottom(px(10)), ..default() }, BackgroundColor(Color::srgb(0.082, 0.075, 0.059)), BorderColor::all(Color::srgb(0.627, 0.557, 0.408))));
        p.spawn((Node { align_self: AlignSelf::Center, margin: UiRect::bottom(px(6)), ..picture(112.0) }, ImageNode { color: Color::srgb(0.95, 0.95, 0.95), image: icons.item(r.item), ..default() }));
        let long = r.name.split(' ').map(|w| w.chars().count()).max().unwrap_or(0) > 11 || r.name.chars().count() > 22;
        p.spawn(head(f, r.name.to_uppercase(), if long { 32.0 } else { 42.0 }, 600, INK));
        p.spawn((text(f, r.about.clone(), 25.0, INK), Node { margin: UiRect::top(px(8)), ..default() }));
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
    // Одной строкой: под самым длинным описанием должно хватить места до «На землю» и «В мусор».
    p.spawn(row(12.0)).with_children(|p| {
        for k in ["G", "ПКМ"] {
            p.spawn(key(f, k, BONE));
        }
        p.spawn(text(f, "Выбросить", 25.0, BONE));
        if r.n > 1 {
            p.spawn(key(f, "Shift", BONE));
            p.spawn(text(f, "все", 25.0, BONE));
        }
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
fn man(p: &mut ChildSpawnerCommands, f: &Fonts, wounds: &[Wound]) {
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
}

/// Что делать после итога. По сети новую партию собирает создатель, остальных переносит в лобби вместе с ним.
fn after(p: &mut ChildSpawnerCommands, f: &Fonts, gather: bool, many: bool) {
    if gather {
        p.spawn(item(f, "Собрать всех снова", ITEM, Press::Gather));
    } else if many {
        p.spawn(text(f, "Новую партию собирает создатель", TEXT, DIM));
    }
    p.spawn(if many { item(f, "Выйти из партии", ITEM, Press::Leave) } else { item(f, "Новая партия", ITEM, Press::Again) });
}

fn summary(p: &mut ChildSpawnerCommands, f: &Fonts, e: &Summary, v: &View, score: Option<&str>) {
    let me = v.k;
    let (title, why) = match e.end {
        End::Won => ("ВЫ УЕХАЛИ ИЗ ГОРОДА", None),
        End::Taken => ("ВЫ ПОГИБЛИ", e.players.get(me).and_then(|p| p.cause)),
    };
    p.spawn(stencil(f, title, 58.0, 600, BONE));
    if let Some(c) = why {
        p.spawn(text(f, format!("Причина: {}", c.name()), TEXT, ALARM));
    }
    p.spawn(Node { height: px(24), ..default() });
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
    line("Убито зомби".into(), e.kills.to_string());
    line("Обыскано ящиков".into(), e.searched.to_string());
    line("Город".into(), format!("№ {}", e.setup.seed));
    if e.players.len() > 1 {
        for (k, x) in e.players.iter().enumerate() {
            let how = x.cause.map_or("на ногах".into(), |c| c.name().to_string());
            line(if k == me { "Вы".into() } else { v.name(k) }, format!("{}, {how}, убито {}", span(x.lived), x.kills));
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
        .add_systems(Update, (keys, visible, point, fill, mark, sleep_clock, said, exit).chain().run_if(in_state(Phase::Play)))
        .add_observer(click)
        .add_observer(turn);
}

#[cfg(test)]
mod tests {
    use super::*;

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
