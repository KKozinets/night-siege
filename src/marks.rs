//! Метки побега на карте: где искать вещи, самолёт, полоса и завалы. У каждой вещи свой силуэт, проверенное зачёркнуто:
//! различать их по цвету не нужно. Издалека аэродром — одна табличка, вблизи у каждого завала и ворот своя.
use lang::t;
use crate::{
    icons::drawn,
    map::{Field, Look},
    quest::{ALL, Escape, Quest, Site, Spot, State, What},
    session::Session,
    ui::*,
};
use bevy::{picking::hover::Hovered, prelude::*, text::Strikethrough, ui_widgets::{Activate, Button}};
use citygen::City;
use world::{Cell, G};

/// Силуэт на сетке 48×48: что нарисовано и что вырезано.
fn shape(w: What) -> (&'static str, &'static str) {
    match w {
        // Подкова магнита.
        What::Magneto => ("M6 5h13v20a5 5 0 0 0 10 0V5h13v20a18 18 0 0 1-36 0z", "M6 13h13v4H6zM29 13h13v4H29z"),
        // Клеммы, плюс и минус.
        What::Battery => ("M4 14h6V8h9v6h10V8h9v6h6v28H4z", "M9 27h11v4H9zM32.5 23h4v4h4v4h-4v4h-4v-4h-4v-4h4z"),
        // Канистра с крестом на боку.
        What::Fuel => ("M8 14l8-9h9v5h7V5h8v38H8z", "M14 20l3-3 7 8 7-8 3 3-7 8 7 8-3 3-7-8-7 8-3-3 7-8z"),
        // Бочка. Крест здесь нельзя: им зачёркивают пустые места.
        What::Strip => ("M9 6c9-4 21-4 30 0v36c-9 4-21 4-30 0z", "M9 14h30v3H9zM9 31h30v3H9z"),
        // Самолёт сверху.
        What::Engine => ("M24 3c3 0 4 3 4 7v6l17 8v5l-17-4v10l7 5v4l-11-3-11 3v-4l7-5V25L3 29v-5l17-8v-6c0-4 1-7 4-7z", ""),
        // Доски поперёк ворот.
        What::Gate => ("M4 4h6v40H4zM38 4h6v40h-6zM12 9h24v8H12zM12 21h24v8H12zM12 33h24v8H12z", ""),
        // Дыра в стене.
        What::Breach => ("M3 8h15l-5 11 6 9-6 13H3zM45 8H31l4 9-6 10 5 14h11z", ""),
        // Прожектор и лучи.
        What::Lamps => ("M3 17h9v14H3zM14 15l12-7v32l-12-7zM30 12l15-6v5l-15 5zM30 22h15v5H30zM30 33l15 5v5l-15-6z", ""),
        // Три патрона.
        What::Armory => ("M5 20c0-7 3-12 5-14 2 2 5 7 5 14v22H5zM19 20c0-7 3-12 5-14 2 2 5 7 5 14v22H19zM33 20c0-7 3-12 5-14 2 2 5 7 5 14v22H33z", "M5 34h10v3H5zM19 34h10v3H19zM33 34h10v3H33z"),
        // Щит со звездой, как на полицейском жетоне.
        What::Police => ("M24 3l18 6v13c0 11-7 18-18 23C13 40 6 33 6 22V9z", "M24 12l3 7h8l-6 5 2 8-7-5-7 5 2-8-6-5h8z"),
    }
}
const BOX: (&str, &str) = ("M5 5h38v38H5z", "M9 9h30v30H9z");
const TICK: &str = "M4 25l6-6 9 9L39 7l6 6L19 41z";
const CROSS: &str = "M5 11l6-6 13 13L37 5l6 6-13 13 13 13-6 6-13-13-13 13-6-6 13-13z";
/// Тонкий крест: поверх силуэта, чтобы было видно, что зачеркнули.
const STRIKE: &str = "M1 4l3-3 20 20L44 1l3 3-20 20 20 20-3 3-20-20L4 47l-3-3 20-20z";
/// Ещё не смотрели: точка на карте.
const PIN: (&str, &str) = ("M24 45C14 33 8 26 8 18a16 16 0 0 1 32 0c0 8-6 15-16 27z", "M17 18a7 7 0 0 1 14 0a7 7 0 0 1-14 0z");

/// Картинки меток и отметок.
#[derive(Resource)]
pub struct Signs {
    base: Vec<Handle<Image>>,
    fill: Vec<Handle<Image>>,
    check: [Handle<Image>; 2],
    tick: Handle<Image>,
    cross: Handle<Image>,
    strike: Handle<Image>,
    pin: Handle<Image>,
}
impl FromWorld for Signs {
    fn from_world(w: &mut World) -> Self {
        let mut a = w.resource_mut::<Assets<Image>>();
        let mut add = |(add, cut): (&str, &str), solid: bool| a.add(drawn(add, cut, solid));
        Signs {
            base: ALL.map(|w| add(shape(w), false)).into(),
            fill: ALL.map(|w| add(shape(w), true)).into(),
            // В отмеченной клетке вырезана галочка.
            check: [add(BOX, true), add(("M5 5h38v38H5z", "M11 25l5-5 6 6L33 14l5 5L22 36z"), true)],
            tick: add((TICK, ""), true),
            cross: add((CROSS, ""), true),
            strike: add((STRIKE, ""), true),
            pin: add(PIN, true),
        }
    }
}
impl Signs {
    pub fn check(&self, done: bool) -> Handle<Image> {
        self.check[usize::from(done)].clone()
    }
    pub fn state(&self, s: State) -> Handle<Image> {
        match s {
            State::Open => &self.pin,
            State::Empty => &self.cross,
            State::Done => &self.tick,
        }
        .clone()
    }
}
/// Силуэт с тёмной подложкой.
pub fn sign(p: &mut ChildSpawnerCommands, signs: &Signs, w: What, size: f32, color: Color) {
    let (node, all) = glyph(size);
    p.spawn((node, ImageNode::new(signs.base[w as usize].clone()))).with_child((Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode { color, image: signs.fill[w as usize].clone(), ..default() }));
}

/// Что ищут на карте: эти метки обведены. Ставит «Показать на карте».
#[derive(Resource, Default)]
pub struct Focus(pub Option<What>);
/// Табличка, которую раскрыли щелчком.
#[derive(Resource, Default)]
struct Opened(Option<Cell>);

/// Точек на блок, с которых аэродром виден по частям.
const CLOSE: f32 = 1.7;
/// Дальше от самолёта это уже не аэродром.
const FIELD: f32 = 170.0;

#[derive(Clone, PartialEq, Debug)]
struct Row {
    what: What,
    state: State,
    /// Искать здесь больше незачем, хотя и не проверяли: нужное уже нашли.
    spare: bool,
    text: String,
}
/// Табличка у места на карте.
#[derive(Clone, PartialEq, Debug)]
struct Plate {
    at: Cell,
    rows: Vec<Row>,
    /// Раскрыта: дом и сколько идти.
    more: Option<[String; 2]>,
    marked: bool,
}

/// Короткое имя метки на аэродроме.
fn label(w: What) -> &'static str {
    match w {
        What::Engine => t!("spot.plane"),
        What::Strip => t!("spot.junk"),
        What::Gate => t!("spot.gate"),
        What::Breach => t!("spot.hole"),
        What::Lamps => t!("spot.lamps"),
        What::Armory => t!("spot.armory"),
        What::Police => t!("spot.police"),
        w => w.name(),
    }
}

/// Подпись места: у вещи этаж и дверь, у остального — что это. Хлам на полосе подписывать незачем.
fn name(s: &Spot, touch: bool) -> String {
    match s.what {
        What::Strip => String::new(),
        w if w.thing() && s.n > 1 => format!("{} ×{}", s.site.label(touch), s.n),
        w if w.thing() => s.site.label(touch),
        w => label(w).into(),
    }
}

/// Какие таблички стоят на карте при таком масштабе.
fn plates(q: &Quest, scale: f32, touch: bool, focus: Option<What>, opened: Option<Cell>, way: &dyn Fn(Cell) -> String) -> Vec<Plate> {
    let near = |c: Cell| (c[0] - q.plane[0]).pow(2) as f32 + (c[2] - q.plane[2]).pow(2) as f32 <= FIELD * FIELD;
    let mut out: Vec<Plate> = vec![];
    let mut add = |at: Cell, row: Row, more: Option<[String; 2]>| {
        let marked = focus == Some(row.what);
        // Два места рядом — одна табличка в две строки.
        match out.iter_mut().find(|p| ((p.at[0] - at[0]) as f32).hypot((p.at[2] - at[2]) as f32) * scale < 26.0) {
            Some(p) => {
                p.rows.push(row);
                p.more = p.more.take().or(more);
                p.marked |= marked;
            }
            None => out.push(Plate { at, rows: vec![row], more, marked }),
        }
    };
    if scale < CLOSE {
        let left = q.task(What::Strip).map_or(0, |t| t.need - t.set.min(t.need));
        add(q.plane, Row { what: What::Engine, state: State::Open, spare: false, text: t!("spot.plane").into() }, None);
        if left > 0 {
            add(q.plane, Row { what: What::Strip, state: State::Open, spare: false, text: t!("spot.junk_left", n = left) }, None);
        }
    }
    for s in &q.spots {
        // Убранного хлама на полосе уже нет.
        if !s.what.thing() && scale < CLOSE && near(s.at) || s.what == What::Strip && s.state == State::Done {
            continue;
        }
        let more = (opened == Some(s.at)).then(|| [s.site.full(), way(s.at)]);
        // Самолёт на месте всегда, отмечать его готовым рано.
        let state = if s.what == What::Engine { State::Open } else { s.state };
        add(s.at, Row { what: s.what, state, spare: s.what.thing() && !q.wanted(s) && state == State::Open, text: name(s, touch) }, more);
    }
    out
}

/// Участок полиции: отмечен и в побеге, и в выживании.
fn police(c: &City, opened: Option<Cell>, way: &dyn Fn(Cell) -> String) -> Option<Plate> {
    let r = c.police()?.r;
    let at = [(r.x0 + r.x1) / 2, G + 1, (r.z0 + r.z1) / 2];
    let more = (opened == Some(at)).then(|| [Site::of(c, at, None).full(), way(at)]);
    Some(Plate { at, rows: vec![Row { what: What::Police, state: State::Open, spare: false, text: label(What::Police).into() }], more, marked: false })
}

/// Где поставить таблички: у своего места справа или слева, выше или ниже, но не поверх другой. Ответ — левый верхний угол.
/// `all` — точка места в окне и размер таблички.
fn arrange(all: &[(Vec2, Vec2)], side: f32) -> Vec<Vec2> {
    const OFF: f32 = 12.0;
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].0.y.total_cmp(&all[*b].0.y).then(a.cmp(b)));
    let mut out = vec![Vec2::ZERO; all.len()];
    let mut taken: Vec<Rect> = vec![];
    for k in order {
        let (at, size) = all[k];
        let spots = (0..24).flat_map(|n| {
            let dy = (n + 1) / 2 * if n % 2 == 1 { 1 } else { -1 };
            [at.x + OFF, at.x - OFF - size.x].map(|x| Vec2::new(x, at.y - size.y / 2.0 + dy as f32 * 12.0))
        });
        // У края таблица прижимается к окну. Места за окном нас не касаются: их и так не видно.
        let seen = Rect::new(0.0, 0.0, side, side).contains(at);
        let inside = |c: Vec2| if seen { c.clamp(Vec2::ZERO, (Vec2::splat(side) - size).max(Vec2::ZERO)) } else { c };
        let free = |c: &Vec2| {
            let r = Rect::from_corners(*c, *c + size);
            // Поверх точек, и своей тоже, нельзя: у края окна табличка иначе закрыла бы место, о котором говорит.
            taken.iter().all(|t| t.intersect(r).is_empty()) && all.iter().all(|o| !r.contains(o.0))
        };
        let c = spots.map(inside).find(free).unwrap_or(inside(at + Vec2::new(OFF, -size.y / 2.0)));
        taken.push(Rect::from_corners(c, c + size));
        out[k] = c;
    }
    out
}

/// Размеры строки таблички: знак, буквы, высота.
fn sizes(f: &Fonts) -> (f32, f32, f32) {
    f.pick((26.0, 22.0, 32.0), (32.0, 28.0, 40.0))
}
fn size(f: &Fonts, p: &Plate) -> Vec2 {
    let (icon, _, tall) = sizes(f);
    let letter = f.pick(10.6, 13.6);
    // Пробел и знаки препинания вдвое уже буквы, иначе справа от «3 этаж, квартира 3» остаётся пустое место.
    let wide = |s: &str| s.chars().map(|c| if c == ' ' || c.is_ascii_punctuation() { 0.45 } else { 1.0 }).sum::<f32>() * letter;
    let row = p.rows.iter().map(|r| icon + 14.0 + if r.text.is_empty() { 0.0 } else { wide(&r.text) + f.pick(14.0, 18.0) }).fold(0.0, f32::max);
    let more = p.more.as_ref().map_or(0.0, |m| m.iter().map(|s| wide(s) + 20.0).fold(0.0, f32::max));
    Vec2::new(row.max(more), (p.rows.len() + p.more.as_ref().map_or(0, |_| 2)) as f32 * tall)
}

#[derive(Component)]
struct Tablet(usize);
#[derive(Component)]
struct Dot(usize);
/// Черта от места к табличке, если её отодвинули.
#[derive(Component)]
struct Lead(usize);
/// Полоса между двумя концами.
#[derive(Component)]
struct Runway;
/// Что какой знак значит, под списком людей.
#[derive(Component)]
pub struct Legend;

/// Собрать таблички, если что-то изменилось.
#[allow(clippy::too_many_arguments)]
fn build(mut commands: Commands, s: Res<Session>, look: Res<Look>, (f, signs): (Res<Fonts>, Res<Signs>), escape: Res<Escape>, (focus, opened): (Res<Focus>, Res<Opened>), field: Single<Entity, With<Field>>, old: Query<Entity, Or<(With<Tablet>, With<Dot>, With<Lead>, With<Runway>)>>, legend: Query<Entity, With<Legend>>, mut shown: Local<Shown>) {
    let mut now = escape.now.as_ref().map(|q| plates(q, look.scale(), f.touch, focus.0, opened.0, &|c| s.way(c))).unwrap_or_default();
    now.extend(police(s.city(), opened.0, &|c| s.way(c)));
    if shown.0 != now {
        old.iter().for_each(|e| commands.entity(e).despawn());
        let (icon, letters, tall) = sizes(&f);
        commands.entity(*field).with_children(|p| {
            if escape.now.is_some() {
                p.spawn((Runway, ZIndex(1), Node { position_type: PositionType::Absolute, border: UiRect::all(px(2)), ..default() }, UiTransform::default(), BorderColor::all(INK.with_alpha(0.7)), BackgroundColor(INK.with_alpha(0.12)), Pickable::IGNORE));
            }
            for (k, t) in now.iter().enumerate() {
                p.spawn((Lead(k), ZIndex(1), Node { position_type: PositionType::Absolute, height: px(2), ..default() }, UiTransform::default(), BackgroundColor(INK), Pickable::IGNORE));
                p.spawn((Dot(k), ZIndex(2), Node { position_type: PositionType::Absolute, border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..picture(12.0) }, BackgroundColor(BONE), BorderColor::all(INK), Pickable::IGNORE));
                let size = size(&f, t);
                p.spawn((Tablet(k), Press::Spot(t.at), Button, Hovered::default(), ZIndex(2), Node { position_type: PositionType::Absolute, width: px(size.x), height: px(size.y), flex_direction: FlexDirection::Column, ..default() }, BackgroundColor(INK))).with_children(|p| {
                    for r in &t.rows {
                        let dim = r.state != State::Open || r.spare;
                        let color = if dim { DIM } else { BONE };
                        p.spawn(Node { height: px(tall), padding: UiRect::left(px(7)), ..row(8.0) }).with_children(|p| {
                            p.spawn(picture(icon)).with_children(|p| {
                                sign(p, &signs, r.what, icon, if dim { DIM.with_alpha(0.75) } else { BONE });
                                if r.state != State::Open {
                                    // Крест или галочка поверх силуэта, крупнее его.
                                    let out = icon * 0.12;
                                    p.spawn((Node { position_type: PositionType::Absolute, left: px(-out), top: px(-out), ..picture(icon + 2.0 * out) }, ImageNode::new(if r.state == State::Empty { signs.strike.clone() } else { signs.state(r.state) }).with_color(BONE)));
                                }
                            });
                            if !r.text.is_empty() {
                                let mut e = p.spawn((text(&f, r.text.clone(), letters, color), TextLayout::no_wrap()));
                                if r.state != State::Open {
                                    e.insert(Strikethrough);
                                }
                            }
                        });
                    }
                    for (k, m) in t.more.iter().flatten().enumerate() {
                        p.spawn(Node { height: px(tall), padding: UiRect::left(px(10)), ..row(0.0) }).with_child((text(&f, m.clone(), letters, if k == 0 { BONE } else { DIM }), TextLayout::no_wrap()));
                    }
                });
            }
        });
        shown.0 = now;
        shown.1 = None;
    }
    // Аэродром подписан на самих табличках, а у вещей там этаж и дверь: объяснить надо только их и хлам.
    // На телефоне под списком из трёх и четырёх человек места нет, там знаки объясняет список побега.
    let room = !f.touch || s.now().people.len() < 3;
    let kinds: Vec<What> = ALL.into_iter().filter(|w| room && escape.now.is_some() && (w.thing() || *w == What::Strip)).collect();
    if shown.2.as_ref() != Some(&kinds) {
        for e in &legend {
            commands.entity(e).despawn_related::<Children>().with_children(|p| {
                for w in &kinds {
                    p.spawn(Node { width: px(f.pick(230.0, 205.0)), ..row(12.0) }).with_children(|p| {
                        sign(p, &signs, *w, 28.0, BONE);
                        p.spawn(text(&f, label(*w), 25.0, DIM));
                    });
                }
            });
        }
        shown.2 = Some(kinds);
    }
}
/// Что стоит на карте, для какого куска карты расставлено и какие знаки объяснены.
#[derive(Default)]
pub struct Shown(Vec<Plate>, Option<Look>, Option<Vec<What>>);

/// Поставить таблички, точки, черты и полосу туда, куда смотрит карта.
#[allow(clippy::type_complexity)]
fn place(
    escape: Res<Escape>,
    look: Res<Look>,
    focus: Res<Focus>,
    mut tablets: Query<(&Tablet, &Press, &mut Node, Option<&mut Outline>, Entity), (Without<Dot>, Without<Lead>, Without<Runway>)>,
    mut dots: Query<(&Dot, &mut Node), (Without<Lead>, Without<Runway>)>,
    mut leads: Query<(&Lead, &mut Node, &mut UiTransform), Without<Runway>>,
    mut runway: Query<(&mut Node, &mut UiTransform), With<Runway>>,
    mut commands: Commands,
) {
    let q = escape.now.as_ref();
    let on = |c: Cell| look.place(Vec2::new(c[0] as f32 + 0.5, c[2] as f32 + 0.5));
    let mut all: Vec<(usize, Vec2, Vec2)> = tablets
        .iter()
        .filter_map(|(t, p, n, ..)| {
            let Press::Spot(at) = p else { return None };
            let (Val::Px(w), Val::Px(h)) = (n.width, n.height) else { return None };
            Some((t.0, on(*at), Vec2::new(w, h)))
        })
        .collect();
    all.sort_by_key(|a| a.0);
    let spots = arrange(&all.iter().map(|a| (a.1, a.2)).collect::<Vec<_>>(), look.side());
    let of = |k: usize| all.iter().position(|a| a.0 == k).map(|i| (all[i].1, all[i].2, spots[i]));
    let set = |n: &mut Mut<Node>, x: f32, y: f32| {
        let (x, y) = (px(x.round()), px(y.round()));
        if (n.left, n.top) != (x, y) {
            (n.left, n.top) = (x, y);
        }
    };
    for (t, _, mut n, line, e) in &mut tablets {
        if let Some((.., c)) = of(t.0) {
            set(&mut n, c.x, c.y);
        }
        let want = focus.0.is_some() && q.iter().flat_map(|q| &q.spots).any(|s| Some(s.what) == focus.0 && of(t.0).is_some_and(|p| p.0.distance(on(s.at)) < 26.0));
        if want && line.is_none() {
            commands.entity(e).insert(Outline::new(px(3), px(0), RUST));
        } else if !want && line.is_some() {
            commands.entity(e).remove::<Outline>();
        }
    }
    for (d, mut n) in &mut dots {
        if let Some((at, ..)) = of(d.0) {
            set(&mut n, at.x - 6.0, at.y - 6.0);
        }
    }
    for (l, mut n, mut turn) in &mut leads {
        let Some((at, size, c)) = of(l.0) else { continue };
        let to = at.clamp(c, c + size);
        line(&mut n, &mut turn, at, to, 2.0);
    }
    for ((mut n, mut turn), q) in runway.iter_mut().zip(q) {
        line(&mut n, &mut turn, on(q.runway[0]), on(q.runway[1]), (16.0 * look.scale()).max(8.0));
    }
}
/// Прямоугольник от точки до точки: узлы поворачиваются вокруг своей середины.
fn line(n: &mut Mut<Node>, turn: &mut Mut<UiTransform>, a: Vec2, b: Vec2, wide: f32) {
    let (d, mid) = (b - a, (a + b) / 2.0);
    let to = [mid.x - d.length() / 2.0, mid.y - wide / 2.0, d.length(), wide].map(|v| px(v.round()));
    if [n.left, n.top, n.width, n.height] != to {
        [n.left, n.top, n.width, n.height] = to;
    }
    turn.set_if_neq(UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))));
}

fn press(e: On<Activate>, all: Query<&Press>, mut opened: ResMut<Opened>) {
    if let Ok(Press::Spot(c)) = all.get(e.entity) {
        opened.0 = if opened.0 == Some(*c) { None } else { Some(*c) };
    }
}
/// Карту закрыли: обводка больше не нужна.
fn close(screen: Res<Screen>, mut focus: ResMut<Focus>, mut opened: ResMut<Opened>) {
    if *screen != Screen::Map && (focus.0.is_some() || opened.0.is_some()) {
        (focus.0, opened.0) = (None, None);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Signs>()
        .init_resource::<Focus>()
        .init_resource::<Opened>()
        .add_systems(Update, (close, (build, ApplyDeferred, place).chain().run_if(|s: Res<Screen>| *s == Screen::Map)).chain().after(crate::map::Drawn).run_if(in_state(crate::Phase::Play)))
        .add_observer(press);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::sample;
    use std::sync::LazyLock;

    static CITY: LazyLock<City> = LazyLock::new(|| City::new(1));

    fn way(_: Cell) -> String {
        "340 м на север".into()
    }
    fn at(far: u8) -> Quest {
        Quest::new(&CITY, &sample(&CITY, far), 300.0)
    }

    /// Силуэты различаются без цвета: у любых двух не совпадает заметная часть сетки.
    #[test]
    fn signs_differ_in_shape() {
        let all = ALL.map(|w| {
            let (a, c) = shape(w);
            drawn(a, c, true).data.unwrap().chunks(4).map(|p| p[3] > 128).collect::<Vec<_>>()
        });
        for i in 0..all.len() {
            for j in 0..i {
                let (both, any) = all[i].iter().zip(&all[j]).fold((0, 0), |(b, a), (x, y)| (b + usize::from(*x && *y), a + usize::from(*x || *y)));
                assert!(both * 100 < any * 88, "{:?} и {:?}: {both} из {any}", ALL[i], ALL[j]);
            }
        }
    }

    /// На карте есть каждое место из списка; издалека аэродром — одна табличка.
    #[test]
    fn every_place_is_marked() {
        let q = at(1);
        let rows = |scale: f32| plates(&q, scale, false, None, None, &way).into_iter().flat_map(|p| p.rows).collect::<Vec<_>>();
        let near = rows(4.0);
        assert_eq!(near.len(), q.spots.len());
        let far = rows(0.9);
        let things = q.spots.iter().filter(|s| s.what.thing()).count();
        assert_eq!(far.len(), things + 2);
        assert!(far.iter().any(|r| r.text == "Хлама: 16") && far.iter().filter(|r| r.state == State::Empty).count() == 2);
        assert!(far.iter().filter(|r| r.what == What::Magneto && r.state == State::Open).all(|r| !r.text.is_empty() && !r.spare));
        // Аккумулятор уже нашли: остальные места бледные, но не зачёркнутые.
        assert!(far.iter().any(|r| r.what == What::Battery && r.spare));
        let at = q.spots[0].at;
        let open = plates(&q, 0.9, true, Some(What::Magneto), Some(at), &way);
        assert!(open.iter().any(|p| p.at == at && p.more.is_some() && p.marked));
        // Участок полиции подписан, по щелчку виден адрес.
        let p = police(&CITY, None, &way).expect("участок есть в каждом городе");
        assert!(p.rows[0].text.contains("оружие") && CITY.place_at(p.at).is_some());
        assert!(police(&CITY, Some(p.at), &way).unwrap().more.is_some_and(|m| m[0].starts_with("Полиция, ")));
    }

    /// Таблички не закрывают ни друг друга, ни чужие точки и не выходят за край окна.
    #[test]
    fn plates_find_room() {
        let mut r = world::Rng::new(5);
        for side in [688.0, 960.0] {
            for _ in 0..40 {
                let all: Vec<(Vec2, Vec2)> = (0..12).map(|_| (Vec2::new(r.f() * side, r.f() * side), Vec2::new(90.0 + r.f() * 130.0, 40.0))).collect();
                let got = arrange(&all, side);
                let rect = |k: usize| Rect::from_corners(got[k], got[k] + all[k].1);
                let hits = (0..12).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|(i, j)| !rect(*i).intersect(rect(*j)).is_empty()).count();
                assert!(hits <= 1, "закрыто {hits}");
                assert!((0..12).all(|k| rect(k).min.min_element() >= 0.0 && rect(k).max.max_element() <= side + 0.01));
            }
        }
    }
}
