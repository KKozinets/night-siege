//! Побег на экране: письмо в руках с первой секунды, список на одной клавише и тихая строка цели.
//!
//! Письмо открывается само в начале партии и потом лежит в списке. Строка цели стоит в углу; куда идти, она говорит,
//! только когда человек осматривается, а у нужного дома называет этаж и дверь. Под пальцами сама строка и есть кнопка списка.
use crate::{
    Phase,
    icons::Icons,
    keys::{Action, cap},
    map::{Mark, mark},
    marks::{Focus, Signs, sign},
    player::{Eye, camera},
    quality::Quality,
    quest::{ALL, Escape, Quest, State, What, follow, plural},
    session::Session,
    shot::Shots,
    ui::*,
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    text::Strikethrough,
    ui::{FocusPolicy, VisualBox},
    ui_widgets::{Activate, Button},
};

/// Партия моложе стольких секунд только началась: письмо открывается само. Вернувшийся найдёт его в списке.
const FRESH: f32 = 20.0;
/// Столько секунд новая цель ярче и названа клавиша списка.
const NEWS: f32 = 8.0;

/// Что выбрано в списке.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Letter,
    Task(What),
}

/// Выбранная строка. None — ещё не выбирали: открыто то, за что браться сейчас.
#[derive(Resource, Default)]
pub struct Picked(pub Option<Pick>);

#[derive(Component, Clone, Copy, PartialEq)]
enum Sheet {
    Letter,
    List,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Body {
    Letter,
    Rows,
    Page,
}
/// Строка цели. Под пальцами её касаются, чтобы открыть список.
#[derive(Component)]
pub struct Goal;
/// Подпись клавиши у строки цели.
#[derive(Component)]
struct Cap;
#[derive(Component)]
struct Aim;
#[derive(Component)]
struct Near;
/// Куда идти, поверх мира: пока человек осматривается.
#[derive(Component)]
struct Way;
#[derive(Component)]
struct Far;

fn setup(mut commands: Commands, f: Res<Fonts>) {
    let veil = |s: Sheet| (s, Inset, full(), BackgroundColor(VEIL), BorderColor::all(VEIL), GlobalZIndex(3), Visibility::Hidden);
    commands.spawn(veil(Sheet::Letter)).with_children(|p| {
        p.spawn(crate::screens::frame(&f)).with_children(|p| {
            page(p, &f, Node { width: px(f.pick(980.0, 960.0)), ..at(f.pick(LEFT, 48.0), f.pick(96.0, 24.0)) }, Body::Letter, |_| {});
            // Справа от письма, на телефоне под кнопкой «Закрыть».
            let node = if f.touch { Node { width: px(360), ..at(1044.0, 132.0) } } else { Node { width: px(620), ..at(1180.0, 96.0) } };
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(f.pick(26.0, 12.0)), ..node }).with_children(|p| {
                p.spawn(item(&f, "Идти", ITEM, Press::Resume));
                p.spawn(item(&f, "Открыть список", ITEM, Press::List));
                if f.touch {
                    p.spawn(text(&f, "Список открывается и потом: коснитесь строки с целью слева вверху", TEXT, DIM));
                    return;
                }
                p.spawn(row(14.0)).with_children(|p| {
                    p.spawn(cap(&f, Action::List, DIM));
                    p.spawn(text(&f, "Список в любую минуту", TEXT, DIM));
                });
                p.spawn(row(14.0)).with_children(|p| {
                    p.spawn(cap(&f, Action::Look, DIM));
                    p.spawn(text(&f, "Держать: в какую сторону идти", TEXT, DIM));
                });
            });
        });
    });
    commands.spawn(veil(Sheet::List)).with_children(|p| {
        p.spawn(crate::screens::frame(&f)).with_children(|p| {
            p.spawn(title(&f, "ПОБЕГ"));
            page(p, &f, Node { width: px(f.pick(600.0, 540.0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(4.0, 0.0)), ..at(f.left(), f.body()) }, Body::Rows, |_| {});
            page(p, &f, Node { width: px(f.pick(1000.0, 760.0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(18.0, 14.0)), ..at(f.pick(800.0, 640.0), f.body()) }, Body::Page, |_| {});
            p.spawn(crate::menu::low(&f)).with_children(|p| escape(p, &f, "Закрыть"));
        });
    });
    // Строка цели и направление.
    commands.spawn((Inset, full(), FocusPolicy::Pass, Pickable::IGNORE, GlobalZIndex(2))).with_children(|p| {
        let node = Node { position_type: PositionType::Absolute, display: Display::None, ..row(12.0) };
        // Под пальцы это кнопка, и выглядит она как остальные кнопки поверх игры. На компьютере — полоса, как под сообщениями.
        let node = if f.touch { Node { left: px(36), top: px(112), max_width: px(400), min_height: px(TAP), padding: UiRect::axes(px(14), px(6)), border: UiRect::all(px(2)), ..node } } else { Node { left: px(50), top: px(36), max_width: px(640), padding: UiRect::axes(px(14), px(7)), align_items: AlignItems::FlexStart, ..node } };
        let (line, back) = if f.touch { (BONE.with_alpha(0.45), INK.with_alpha(0.7)) } else { (Color::NONE, INK.with_alpha(PLATE)) };
        p.spawn((Goal, node, BorderColor::all(line), BackgroundColor(back), FocusPolicy::Pass, Pickable::IGNORE)).with_children(|p| {
            if !f.touch {
                p.spawn((Cap, Node::default())).with_child(cap(&f, Action::List, BONE));
            }
            p.spawn(column(2.0)).with_children(|p| {
                p.spawn((Aim, text(&f, "", TEXT, BONE), shade()));
                p.spawn((Near, text(&f, "", 24.0, BONE), shade()));
            });
        });
    });
    commands.spawn((Way, Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, display: Display::None, ..column(2.0) }, UiTransform::default(), FocusPolicy::Pass, Pickable::IGNORE, GlobalZIndex(1))).with_children(|p| {
        p.spawn((Far, stencil(&f, "", 24.0, 500, BONE), Node { padding: UiRect::axes(px(10), px(2)), ..default() }, BackgroundColor(INK.with_alpha(PLATE)), shade()));
    });
}

/// Отдали ли письмо этой партии.
#[derive(Resource, Default, PartialEq)]
enum Given {
    #[default]
    New,
    /// Партия только началась: письмо ждёт, пока уйдёт занавес и закроют паузу.
    Due,
    Done,
}

fn enter(mut escape: ResMut<Escape>, mut picked: ResMut<Picked>, mut given: ResMut<Given>) {
    (*escape, *picked, *given) = default();
}
fn leave(mut sheets: Query<&mut Visibility, With<Sheet>>, mut lines: Query<&mut Node, Or<(With<Goal>, With<Way>)>>) {
    sheets.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    lines.iter_mut().for_each(|mut n| show(&mut n, false));
}

fn open(acts: Res<ButtonInput<Action>>, s: Res<Session>, mut screen: ResMut<Screen>, mut picked: ResMut<Picked>, escape: Res<Escape>, auto: Option<Res<Shots>>, mut given: ResMut<Given>, curtain: Query<(), With<crate::canvas::Curtain>>, mut sheets: Query<(&Sheet, &mut Visibility)>) {
    let v = s.now();
    let free = v.summary.is_none() && !v.me.asleep;
    if escape.now.is_some() {
        // Письмо дают один раз за партию, и только в самом её начале.
        if *given == Given::New {
            *given = if v.time < FRESH && auto.is_none() { Given::Due } else { Given::Done };
        }
        // Под занавесом письмо закрыли бы вслепую: клавишей или уйдя в другое окно.
        if *given == Given::Due && curtain.is_empty() && *screen == Screen::Game {
            (*given, *screen) = (Given::Done, Screen::Letter);
        }
        if acts.just_pressed(Action::List) && free {
            *screen = match *screen {
                Screen::List => Screen::Game,
                Screen::Game | Screen::Bag | Screen::Journal | Screen::Map | Screen::Letter => {
                    picked.0 = None;
                    Screen::List
                }
                other => other,
            };
        }
    }
    for (p, mut vis) in &mut sheets {
        let on = free && escape.now.is_some() && *screen == if *p == Sheet::Letter { Screen::Letter } else { Screen::List };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Щелчок по строке списка и «Показать на карте».
fn press(e: On<Activate>, all: Query<&Press>, mut picked: ResMut<Picked>, mut focus: ResMut<Focus>, mut screen: ResMut<Screen>) {
    match all.get(e.entity) {
        Ok(Press::Pick(p)) => picked.0 = Some(*p),
        Ok(Press::Find(w)) => (focus.0, *screen) = (Some(*w), Screen::Map),
        _ => {}
    }
}

/// Кто: «вы» или имя.
fn who(s: &Session, k: usize) -> String {
    if k == s.me() { "вы".into() } else { s.now().name(k) }
}

/// Строка левого столбца.
#[derive(Clone, PartialEq)]
struct Entry {
    pick: Pick,
    name: String,
    count: Option<String>,
    done: bool,
    /// Письмо, а не дело: отмечать в нём нечего.
    paper: bool,
}
#[derive(Clone, PartialEq)]
enum Left {
    Head(&'static str),
    Entry(Entry),
}
fn left(q: &Quest) -> Vec<Left> {
    let mut out = vec![];
    let groups: [(&str, fn(What) -> bool); 3] = [("Найти", |w| w.thing()), ("На аэродроме", |w| w.must() && !w.thing()), ("По желанию, поможет в осаду", |w| !w.must())];
    for (head, of) in groups {
        out.push(Left::Head(head));
        out.extend(ALL.into_iter().filter(|w| of(*w)).filter_map(|w| q.task(w)).map(|t| Left::Entry(Entry { pick: Pick::Task(t.what), name: t.what.name().into(), count: t.count(), done: t.done(), paper: false })));
    }
    out.push(Left::Entry(Entry { pick: Pick::Letter, name: "Письмо Лунина".into(), count: None, done: false, paper: true }));
    out
}

/// Место на странице справа.
#[derive(Clone, PartialEq)]
struct Line {
    state: State,
    what: What,
    place: String,
    /// Сколько идти, а у проверенного — кто проверил.
    note: String,
}
#[derive(Clone, PartialEq)]
enum Page {
    Paper(String),
    Task { what: What, facts: Vec<String>, lines: Vec<Line>, map: bool },
}
fn right(s: &Session, q: &Quest, pick: Pick) -> Page {
    let me = s.now().people[s.me()].p;
    let what = match pick {
        Pick::Letter => return Page::Paper(letter(s)),
        Pick::Task(w) => w,
    };
    let mut facts = vec![];
    if let Some(t) = q.task(what) {
        if !t.hold.is_empty() {
            let all: Vec<String> = t.hold.iter().map(|(k, n)| if t.need > 1 { format!("{} ×{n}", who(s, *k)) } else { who(s, *k) }).collect();
            facts.push(format!("Сейчас несут: {}", all.join(", ")));
        }
        if what.thing() && t.set > 0 {
            facts.push(if t.need > 1 { format!("Уже в самолёте: {} из {}", t.set.min(t.need), t.need) } else { "Уже в самолёте".into() });
        }
        if !t.by.is_empty() {
            let all: Vec<String> = t.by.iter().map(|k| who(s, *k)).collect();
            facts.push(format!("Поставили: {}", all.join(", ")));
        }
        if what == What::Strip {
            facts.push(format!("Убрано {} из {}", t.set, t.need));
        }
    }
    let mut spots: Vec<_> = q.spots.iter().filter(|p| p.what == what).collect();
    let map = !spots.is_empty();
    // Хлама на полосе много, и каждый кусок виден на карте: списком он ни к чему.
    spots.retain(|p| p.what != What::Strip);
    spots.sort_by(|a, b| (a.state != State::Open).cmp(&(b.state != State::Open)).then(crate::quest::flat(me, a.at).total_cmp(&crate::quest::flat(me, b.at))));
    let lines = spots
        .iter()
        .map(|p| {
            let note = match (p.state, p.by) {
                (State::Open, _) if p.n > 1 => format!("{} {}, {}", p.n, plural(p.n, ["штука", "штуки", "штук"]), s.way(p.at)),
                (State::Open, _) => s.way(p.at),
                (State::Empty, Some(b)) => format!("Уже забрали: {}", who(s, b)),
                (State::Empty, None) => "Уже забрали".into(),
                (State::Done, _) => "Готово".into(),
            };
            Line { state: p.state, what, place: p.site.full(), note }
        })
        .collect();
    Page::Task { what, facts, lines, map }
}

/// Письмо без кавычек, в которых оно стоит среди записок.
fn letter(s: &Session) -> String {
    crate::screens::bare(&s.city().field.letter).into()
}

/// Лист бумаги с написанным от руки.
fn paper(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, s: &str, size: f32) {
    p.spawn((Node { width: percent(100), padding: f.pick(UiRect::axes(px(76), px(56)), UiRect::axes(px(52), px(36))), flex_shrink: 0.0, ..default() }, ImageNode { image: icons.paper.clone(), image_mode: NodeImageMode::Stretch, visual_box: VisualBox::BorderBox, ..default() })).with_child(written(f, s, size));
}

fn fill(mut commands: Commands, s: Res<Session>, screen: Res<Screen>, (f, icons, signs): (Res<Fonts>, Res<Icons>, Res<Signs>), (escape, picked): (Res<Escape>, Res<Picked>), bodies: Query<(Entity, &Body)>, mut shown: Local<(Option<String>, Option<(Vec<Left>, Pick)>, Option<Page>)>) {
    let v = s.now();
    let Some(q) = &escape.now else { return };
    let mut rebuild = |b: Body, make: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        for (e, _) in bodies.iter().filter(|x| *x.1 == b) {
            commands.entity(e).despawn_related::<Children>().with_children(|p| make(p));
        }
    };
    if *screen == Screen::Letter {
        let t = letter(&s);
        if shown.0.as_ref() != Some(&t) {
            rebuild(Body::Letter, &mut |p| paper(p, &f, &icons, &t, f.pick(38.0, 34.0)));
            shown.0 = Some(t);
        }
        return;
    }
    if *screen != Screen::List {
        return;
    }
    let pick = picked.0.unwrap_or(Pick::Task(q.next(v.k, q.near(v.people[v.k].p))));
    let rows = (left(q), pick);
    if shown.1.as_ref() != Some(&rows) {
        rebuild(Body::Rows, &mut |p| {
            for (k, l) in rows.0.iter().enumerate() {
                let e = match l {
                    Left::Head(t) => {
                        p.spawn((Node { margin: UiRect { top: px(if k == 0 { 0.0 } else { f.pick(16.0, 12.0) }), ..default() }, flex_shrink: 0.0, ..default() }, children![text(&f, *t, 24.0, DIM)]));
                        continue;
                    }
                    Left::Entry(e) => e,
                };
                let node = Node { width: percent(100), min_height: px(f.pick(42.0, TAP)), padding: UiRect::left(px(f.pick(46.0, 58.0))), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..row(16.0) };
                let mut b = p.spawn((Press::Pick(e.pick), Button, Hovered::default(), node));
                if e.pick == pick {
                    b.insert(Chosen);
                }
                b.with_children(|p| {
                    let mut t = p.spawn(text(&f, e.name.clone(), f.pick(29.0, 30.0), BONE));
                    if e.done {
                        t.insert(Strikethrough);
                    }
                    if let Some(n) = &e.count {
                        p.spawn(stencil(&f, n.clone(), 27.0, 400, if e.done { DIM } else { BONE }));
                    }
                    let side = f.pick(30.0, 38.0);
                    let edge = Node { position_type: PositionType::Absolute, left: px(0), top: percent(50), margin: UiRect::top(px(-side / 2.0)), ..picture(side) };
                    if e.paper {
                        p.spawn((edge, ImageNode::new(icons.fill(crate::icons::Glyph::Note)).with_color(DIM)));
                    } else {
                        p.spawn((edge, ImageNode::new(signs.check(e.done)).with_color(if e.done { DIM } else { BONE })));
                    }
                });
            }
        });
        shown.1 = Some(rows);
    }
    let now = right(&s, q, pick);
    if shown.2.as_ref() != Some(&now) {
        rebuild(Body::Page, &mut |p| match &now {
            Page::Paper(t) => paper(p, &f, &icons, t, 34.0),
            Page::Task { what, facts, lines, map } => {
                p.spawn(row(18.0)).with_children(|p| {
                    sign(p, &signs, *what, f.pick(54.0, 54.0), BONE);
                    p.spawn(head(&f, what.name(), f.pick(42.0, 38.0), 500, BONE));
                });
                p.spawn(text(&f, what.about(), TEXT, BONE));
                facts.iter().for_each(|t| _ = p.spawn(text(&f, t.clone(), TEXT, BONE)));
                if !lines.is_empty() {
                    let t = if what.thing() { "Где искать" } else { "Где это" };
                    p.spawn((Node { margin: UiRect::top(px(10)), ..default() }, children![text(&f, t, 24.0, DIM)]));
                }
                for l in lines {
                    p.spawn(Node { align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..row(16.0) }).with_children(|p| {
                        p.spawn((picture(34.0), ImageNode::new(signs.state(l.state)).with_color(if l.state == State::Open { BONE } else { DIM })));
                        p.spawn(column(0.0)).with_children(|p| {
                            let mut t = p.spawn(text(&f, l.place.clone(), 28.0, if l.state == State::Open { BONE } else { DIM }));
                            if l.state == State::Empty {
                                t.insert(Strikethrough);
                            }
                            p.spawn(text(&f, l.note.clone(), 25.0, DIM));
                        });
                    });
                }
                if *map {
                    p.spawn((Node { margin: UiRect::top(px(8)), ..default() }, children![item(&f, "Показать на карте", 34.0, Press::Find(*what))]));
                }
            }
        });
        shown.2 = Some(now);
    }
}

/// Строка цели: что делать, а у нужного дома — этаж и дверь.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn goal(
    s: Res<Session>,
    screen: Res<Screen>,
    f: Res<Fonts>,
    acts: Res<ButtonInput<Action>>,
    escape: Res<Escape>,
    time: Res<Time>,
    mut line: Single<&mut Node, With<Goal>>,
    mut key: Query<&mut Node, (With<Cap>, Without<Goal>)>,
    mut aim: Single<(&mut Text, &mut TextColor), (With<Aim>, Without<Near>)>,
    mut near: Single<(&mut Text, &mut TextColor, &mut Node), (With<Near>, Without<Aim>, Without<Goal>, Without<Cap>)>,
    mut news: Local<f32>,
) {
    let v = s.now();
    let own = &v.people[s.me()];
    let q = escape.now.as_ref().filter(|_| *screen == Screen::Game && v.summary.is_none() && !v.me.asleep && !v.me.down && own.fallen.is_none());
    show(&mut line, q.is_some());
    let Some(q) = q else { return };
    let look = acts.pressed(Action::Look) && !f.touch;
    let now = q.goal(v.k, own.p);
    *news -= time.delta_secs();
    if aim.0.0 != now {
        // Счёт секунд и канистр новостью не считается: меняется дело.
        let start = |s: &str| s.split([':', ',']).next().map(String::from);
        if start(&aim.0.0) != start(&now) {
            *news = NEWS;
        }
        aim.0.0 = now;
    }
    let bright = *news > 0.0 || look || f.touch;
    aim.1.set_if_neq(TextColor(if bright { BONE } else { DIM }));
    key.iter_mut().for_each(|mut n| show(&mut n, *news > 0.0 || look));
    let say = if look {
        let to = q.target(v.k, own.p);
        let what = if to == q.plane { "До самолёта" } else { "Ближайшее место" };
        format!("{what}: {}", s.way(to))
    } else {
        q.beside(s.city(), own.p).map(|p| p.hint(s.city(), own.p)).unwrap_or_default()
    };
    show(&mut near.2, !say.is_empty());
    if near.0.0 != say {
        near.0.0 = say;
    }
}

/// Пока держат клавишу осмотра, над нужным местом видно, сколько до него; за краем экрана — у края с его стороны.
fn way(s: Res<Session>, escape: Res<Escape>, screen: Res<Screen>, f: Res<Fonts>, acts: Res<ButtonInput<Action>>, eye: Single<&Transform, With<Eye>>, quality: Res<Quality>, window: Single<&Window>, scale: Res<UiScale>, mut tag: Single<(&mut Node, &mut UiTransform), With<Way>>, mut far: Single<&mut Text, With<Far>>) {
    let v = s.now();
    let on = !f.touch && *screen == Screen::Game && v.summary.is_none() && !v.me.down && !v.me.asleep && acts.pressed(Action::Look);
    let q = escape.now.as_ref().filter(|_| on);
    show(&mut tag.0, q.is_some());
    let Some(q) = q else { return };
    let to = Vec3::from(world::mid(q.target(v.k, v.people[v.k].p))) + Vec3::Y;
    let Mark { at, out, .. } = mark(eye.rotation.inverse() * (to - eye.translation), window.size() / scale.0, (quality.fov() / 2.0).tan());
    (tag.0.left, tag.0.top) = (px(at.x.round()), px(at.y.round()));
    tag.1.set_if_neq(UiTransform::from_translation(Val2::percent(-50, if out { -50 } else { -100 })));
    // За краем экрана стрелка говорит, в какую сторону повернуться.
    let left = (to - eye.translation).length();
    far.set_if_neq(Text(match (out, at.x < window.width() / scale.0 / 2.0) {
        (false, _) => format!("{left:.0} м"),
        (_, true) => format!("‹ {left:.0} м"),
        (_, false) => format!("{left:.0} м ›"),
    }));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Picked>()
        .init_resource::<Escape>()
        .init_resource::<Given>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Play), enter)
        .add_systems(OnExit(Phase::Play), leave)
        .add_systems(Update, (follow, open, fill, goal).chain().run_if(in_state(Phase::Play)))
        .add_systems(Update, way.after(camera).run_if(in_state(Phase::Play)))
        .add_observer(press);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Закрытое под занавесом или на паузе письмо не пропадает: его дают, когда город уже видно.
    #[test]
    fn letter_waits_for_the_curtain() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<Action>>().init_resource::<Picked>().init_resource::<Escape>().init_resource::<Given>().init_resource::<Time>().init_resource::<Screen>();
        app.insert_resource(Session::here(sim::Setup::new(3, &sim::Rules::standard())).expect("город"));
        app.add_systems(Update, (follow, open).chain());
        let curtain = app.world_mut().spawn(crate::canvas::Curtain::default()).id();
        let screen = |app: &mut App| {
            app.update();
            *app.world().resource::<Screen>()
        };
        assert!(screen(&mut app) == Screen::Game);
        // Ушли в другое окно, пока строился город.
        *app.world_mut().resource_mut::<Screen>() = Screen::Pause;
        app.world_mut().despawn(curtain);
        assert!(screen(&mut app) == Screen::Pause);
        *app.world_mut().resource_mut::<Screen>() = Screen::Game;
        assert!(screen(&mut app) == Screen::Letter);
        // Второй раз не дают.
        *app.world_mut().resource_mut::<Screen>() = Screen::Game;
        assert!(screen(&mut app) == Screen::Game);
    }
}
