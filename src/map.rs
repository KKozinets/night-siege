//! Карта города на клавише M и метки товарищей поверх мира: кто где, даже за домами и за краем экрана.
use crate::{
    Phase, icons,
    keys::{Action, cap},
    player::{Eye, camera},
    plan::{self, Label, SIDE, Street},
    marks::Focus,
    quest::{Escape, Spot},
    session::{Person, Session, View},
    ui::*,
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages},
    ui::{FocusPolicy, RelativeCursorPosition},
};
use citygen::Size;
use sim::MAX_PLAYERS;
use world::{Cell, NX, cell};

/// Сторона окна карты и его место на образце 1920×1080. Под пальцы — сторона и отступ справа, где стоит кнопка «Закрыть».
const FIELD: f32 = 960.0;
const HAND: [f32; 2] = [688.0, 248.0];
const RIGHT: f32 = 1920.0 - LEFT - FIELD;
/// Блоков поперёк окна при самом крупном масштабе. Самый мелкий — весь мир.
const CLOSE: f32 = 256.0;
/// Поле вокруг города и вокруг людей, когда карту открыли, блоков.
const ROOM: f32 = 36.0;
/// Во сколько раз меняет масштаб щелчок колеса.
pub const NOTCH: f32 = 1.25;
/// Названия улиц: размер, ширина буквы, высота строки.
const NAME: f32 = 18.0;
const LETTER: f32 = 8.4;
const TALL: f32 = 19.0;
/// Названия под пальцы крупнее во столько раз.
const LARGE: f32 = 1.4;
/// Стрелка человека и табличка с именем.
const PIN: f32 = 34.0;
const PLATE: f32 = 28.0;
/// Краска названий на светлой улице.
const PRINT: Color = Color::srgb(0.17, 0.14, 0.105);
/// Светлый подбой: название читается и там, где улица уже строки.
const HALO: Color = Color::srgba(0.92, 0.885, 0.795, 0.75);

/// Какой кусок мира в окне карты: середина и ширина, блоков.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Look {
    mid: Vec2,
    wide: f32,
    /// Сторона окна карты, точек.
    side: f32,
}
impl Default for Look {
    fn default() -> Self {
        Look { mid: Vec2::splat(NX as f32 / 2.0), wide: NX as f32, side: FIELD }
    }
}
impl Look {
    /// Весь город и все люди, даже если кто-то ушёл в лес.
    fn around(size: Size, all: impl Iterator<Item = Vec2>, side: f32) -> Self {
        let (a, b) = all.fold((Vec2::splat(size.lo() as f32), Vec2::splat(size.hi() as f32)), |(a, b), p| (a.min(p), b.max(p)));
        Look { mid: (a + b) / 2.0, wide: (b - a).max_element() + 2.0 * ROOM, side }.fit()
    }
    /// Не дальше края мира и не крупнее `CLOSE`.
    fn fit(self) -> Self {
        let wide = self.wide.clamp(CLOSE, NX as f32);
        Look { wide, side: self.side, mid: self.mid.clamp(Vec2::splat(wide / 2.0), Vec2::splat(NX as f32 - wide / 2.0)) }
    }
    /// Точек на блок.
    pub fn scale(&self) -> f32 {
        self.side / self.wide
    }
    /// Сторона окна карты, точек.
    pub fn side(&self) -> f32 {
        self.side
    }
    /// Только эти места, с полем вокруг.
    fn on(all: impl Iterator<Item = Vec2>, side: f32) -> Self {
        let (a, b) = all.fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p), b.max(p)));
        Look { mid: (a + b) / 2.0, wide: (b - a).max_element() + 3.0 * ROOM, side }.fit()
    }
    /// Место на окне карты.
    pub fn place(&self, p: Vec2) -> Vec2 {
        (p - self.mid) * self.scale() + self.side / 2.0
    }
    /// Крупнее в `k` раз; то, что под курсором, остаётся на месте. `at` — от середины окна, в долях его ширины.
    fn zoom(&self, k: f32, at: Vec2) -> Self {
        let wide = (self.wide / k).clamp(CLOSE, NX as f32);
        Look { wide, side: self.side, mid: self.mid + at * (self.wide - wide) }.fit()
    }
}

/// Город этой партии: названия улиц и какие надписи сейчас стоят.
#[derive(Resource, Default)]
struct Chart {
    streets: Vec<Street>,
    labels: Vec<Label>,
}

#[derive(Component)]
struct Sheet;
#[derive(Component)]
pub struct Field;
/// Картинка города.
#[derive(Component)]
struct Town;
/// Название улицы, номер в `Chart::labels`.
#[derive(Component)]
struct Name(usize);
/// Стрелка человека на карте.
#[derive(Component)]
struct Pin(usize);
#[derive(Component)]
struct Plate(usize);
/// Список людей слева от карты.
#[derive(Component)]
struct People;
/// Метки поверх мира.
#[derive(Component)]
struct Over;
#[derive(Component)]
struct Tag(usize);
/// Стрелка и надпись метки.
#[derive(Component)]
struct Point(usize);
#[derive(Component)]
struct Words(usize);

/// Стрелка: тёмная подложка и заливка, которую красят. Остриём вверх.
#[derive(Resource)]
struct Arrow {
    base: Handle<Image>,
    fill: Handle<Image>,
}
impl FromWorld for Arrow {
    fn from_world(w: &mut World) -> Self {
        const SHAPE: &str = "M24 4 40 42 24 33 8 42z";
        let mut a = w.resource_mut::<Assets<Image>>();
        Arrow { base: a.add(icons::drawn(SHAPE, "", false)), fill: a.add(icons::drawn(SHAPE, "", true)) }
    }
}
/// Высота таблички с именем.
fn plate(f: &Fonts) -> f32 {
    f.pick(PLATE, 36.0)
}
fn arrow(p: &mut ChildSpawnerCommands, a: &Arrow, size: f32, color: Color, what: impl Bundle) {
    let (node, all) = glyph(size);
    p.spawn((what, node, UiTransform::default(), ImageNode::new(a.base.clone()))).with_child((Node { position_type: PositionType::Absolute, ..picture(all) }, ImageNode { color, image: a.fill.clone(), ..default() }));
}

/// Кого отмечать: мёртвого искать незачем, а того, кто не на связи, в городе нет.
fn alive(p: &Person) -> bool {
    !p.down && p.here
}
fn flat(p: &Person) -> Vec2 {
    Vec2::new(p.p[0], p.p[2])
}
/// Взгляд по часовой стрелке от севера; на карте север сверху.
fn heading(p: &Person) -> Rot2 {
    Rot2::radians(-p.yaw)
}
fn color(k: usize, me: usize, p: &Person) -> Color {
    if p.fallen.is_some() {
        RED
    } else if k == me {
        RUST
    } else {
        BONE
    }
}

fn setup(mut commands: Commands, f: Res<Fonts>, a: Res<Arrow>) {
    commands.spawn((Sheet, Inset, full(), BackgroundColor(VEIL), BorderColor::all(VEIL), GlobalZIndex(3), Visibility::Hidden)).with_children(|p| {
        p.spawn(crate::screens::frame(&f)).with_children(|p| {
            p.spawn(title(&f, "КАРТА"));
            page(p, &f, Node { width: px(f.pick(RIGHT - LEFT - 60.0, 420.0)), flex_direction: FlexDirection::Column, row_gap: px(f.pick(28.0, 14.0)), ..at(f.left(), f.body()) }, People, |_| {});
            // Под пальцы столбец людей листают до низа, а слова стоят справа от карты, под «Закрыть».
            let words = if f.touch { Node { right: px(24), top: px(124), width: px(200), ..column(14.0) } } else { Node { left: px(f.left()), bottom: px(TOP), ..column(14.0) } };
            p.spawn(Node { position_type: PositionType::Absolute, ..words }).with_children(|p| {
                p.spawn((crate::marks::Legend, Node { flex_wrap: FlexWrap::Wrap, row_gap: px(f.pick(12.0, 8.0)), ..row(10.0) }));
                if f.touch {
                    p.spawn(text(&f, "Двумя пальцами: крупнее, мельче. Одним: двигать", 25.0, DIM));
                    return;
                }
                for (k, what) in [(Some("Колесо"), "Крупнее, мельче"), (Some("ЛКМ"), "Держать: двигать карту"), (None, "Закрыть")] {
                    p.spawn(row(14.0)).with_children(|p| {
                        p.spawn(Node { width: px(92), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|p| match k {
                            Some(k) => _ = p.spawn(key(&f, k, DIM)),
                            None => _ = p.spawn(cap(&f, Action::Map, DIM)),
                        });
                        p.spawn(text(&f, what, 25.0, DIM));
                    });
                }
            });
            let place = if f.touch { Node { left: auto(), right: px(HAND[1]), width: px(HAND[0]), height: px(HAND[0]), ..at(0.0, 16.0) } } else { Node { width: px(FIELD), height: px(FIELD), ..at(RIGHT, (1080.0 - FIELD) / 2.0) } };
            p.spawn((Field, RelativeCursorPosition::default(), Node { overflow: Overflow::clip(), ..place })).with_children(|p| {
                p.spawn((Town, Node { position_type: PositionType::Absolute, ..default() }, ImageNode { image_mode: NodeImageMode::Stretch, ..default() }));
                for k in 0..MAX_PLAYERS {
                    p.spawn((Plate(k), ZIndex(2), Node { position_type: PositionType::Absolute, height: px(plate(&f)), padding: UiRect::horizontal(px(8)), align_items: AlignItems::Center, ..default() }, BackgroundColor(INK), children![(text(&f, "", 22.0, BONE), TextLayout::no_wrap())]));
                }
                for k in 0..MAX_PLAYERS {
                    p.spawn((Node { position_type: PositionType::Absolute, ..default() }, UiTransform::from_translation(Val2::percent(-50, -50)), Pin(k), ZIndex(3))).with_children(|p| arrow(p, &a, PIN, BONE, Point(MAX_PLAYERS + k)));
                }
            });
        });
    });
    commands.spawn((Over, full(), FocusPolicy::Pass, GlobalZIndex(1), Visibility::Hidden)).with_children(|p| {
        for k in 0..MAX_PLAYERS {
            p.spawn((Tag(k), Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, ..column(2.0) })).with_children(|p| {
                p.spawn((Words(k), stencil(&f, "", 21.0, 500, BONE), Node { padding: UiRect::axes(px(8), px(1)), ..default() }, BackgroundColor::default(), shade()));
                arrow(p, &a, 20.0, BONE, Point(k));
            });
        }
    });
}

/// Город этой партии готов: чертим план и убираем старые названия.
fn enter(mut commands: Commands, s: Res<Session>, mut images: ResMut<Assets<Image>>, mut chart: ResMut<Chart>, mut town: Single<&mut ImageNode, With<Town>>, old: Query<Entity, With<Name>>) {
    let (data, mips) = plan::smaller(plan::draw(s.city()));
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 };
    let mut i = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor = TextureDescriptor { mip_level_count: mips, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, ..i.texture_descriptor };
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, ..ImageSamplerDescriptor::linear() });
    i.data = Some(data);
    town.image = images.add(i);
    *chart = Chart { streets: plan::streets(s.city()), labels: vec![] };
    old.iter().for_each(|e| commands.entity(e).despawn());
}
/// Партия закончилась: план не нужен, видеопамять свободна.
fn leave(mut town: Single<&mut ImageNode, With<Town>>, mut all: Query<&mut Visibility, Or<(With<Sheet>, With<Over>)>>) {
    town.image = default();
    all.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
}

/// Клавиша карты открывает её и закрывает. Мёртвый тоже может посмотреть, где остальные.
fn open(acts: Res<ButtonInput<Action>>, f: Res<Fonts>, s: Res<Session>, (escape, focus): (Res<Escape>, Res<Focus>), mut screen: ResMut<Screen>, mut look: ResMut<Look>, mut was: Local<Screen>) {
    let v = s.now();
    if acts.just_pressed(Action::Map) && v.summary.is_none() && v.flight.is_none() && !v.me.asleep {
        *screen = match *screen {
            Screen::Map => Screen::Game,
            Screen::Game | Screen::Bag | Screen::Journal | Screen::List => Screen::Map,
            other => other,
        };
    }
    if *screen == Screen::Map && *was != Screen::Map {
        let side = f.pick(FIELD, HAND[0]);
        let on = |c: Cell| Vec2::new(c[0] as f32, c[2] as f32);
        let people = v.people.iter().filter(|p| alive(p)).map(flat);
        let spots = |of: &dyn Fn(&Spot) -> bool| escape.now.iter().flat_map(|q| &q.spots).filter(|s| of(s)).map(|s| on(s.at)).collect::<Vec<_>>();
        *look = match focus.0.map(|w| spots(&|s| s.what == w)).filter(|v| !v.is_empty()) {
            // Просили показать места одной вещи: только они и вы.
            Some(want) => Look::on(want.into_iter().chain([flat(&v.people[v.k])]), side),
            None => Look::around(s.city().size, people.chain(spots(&|_| true)).chain(escape.now.iter().flat_map(|q| q.runway).map(on)), side),
        };
    }
    *was = *screen;
}

fn visible(s: Res<Session>, screen: Res<Screen>, mut sheet: Single<&mut Visibility, (With<Sheet>, Without<Over>)>, mut over: Single<&mut Visibility, With<Over>>) {
    let v = s.now();
    let on = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let free = v.summary.is_none() && !v.me.asleep;
    sheet.set_if_neq(on(free && *screen == Screen::Map));
    over.set_if_neq(on(free && *screen == Screen::Game));
}

/// Колесо меняет масштаб, левая кнопка тянет карту.
fn steer(field: Single<&RelativeCursorPosition, With<Field>>, mouse: Res<ButtonInput<MouseButton>>, mut wheel: MessageReader<MouseWheel>, mut look: ResMut<Look>, mut held: Local<Option<Vec2>>) {
    let turn: f32 = wheel.read().map(|w| if w.unit == MouseScrollUnit::Line { w.y } else { w.y / 60.0 }).sum();
    let Some(at) = field.normalized else { return };
    if turn != 0.0 && field.cursor_over {
        let to = look.zoom(NOTCH.powf(turn), at);
        look.set_if_neq(to);
    }
    if !mouse.pressed(MouseButton::Left) {
        *held = None;
    } else if mouse.just_pressed(MouseButton::Left) && field.cursor_over {
        *held = Some(at);
    }
    if let Some(from) = &mut *held {
        let to = Look { mid: look.mid - (at - *from) * look.wide, ..*look }.fit();
        look.set_if_neq(to);
        *from = at;
    }
}

/// Название улицы. Строка набрана ровно того размера, под который искали место.
fn stamp(f: &Fonts, s: String, size: f32) -> impl Bundle {
    (Text::new(s), TextFont { font: f.text.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(PRINT))
}
/// Картинка и названия улиц там, куда смотрит карта. Набор названий меняется только с масштабом.
fn town(mut commands: Commands, look: Res<Look>, f: Res<Fonts>, mut chart: ResMut<Chart>, field: Single<Entity, With<Field>>, mut town: Single<&mut Node, (With<Town>, Without<Name>)>, mut names: Query<(Entity, &Name, &mut Node)>, mut wide: Local<f32>) {
    let k = look.scale();
    let corner = look.place(Vec2::ZERO);
    let to = Node { width: px(NX as f32 * k), height: px(NX as f32 * k), ..at(corner.x, corner.y) };
    if **town != to {
        **town = to;
    }
    if chart.labels.is_empty() || *wide != look.wide {
        *wide = look.wide;
        names.iter().for_each(|n| commands.entity(n.0).despawn());
        let large = f.pick(1.0, LARGE);
        chart.labels = plan::labels(&chart.streets, k, LETTER * large, TALL * large);
        commands.entity(*field).with_children(|p| {
            for (n, l) in chart.labels.iter().enumerate() {
                let c = look.place(l.at.into());
                let turn = UiTransform { translation: Val2::percent(-50, -50), rotation: Rot2::radians(l.turn), ..default() };
                p.spawn((Name(n), ZIndex(1), at(c.x, c.y), turn, stamp(&f, chart.streets[l.street].name.clone(), NAME * large), TextShadow { offset: Vec2::ONE, color: HALO }, TextLayout::no_wrap()));
            }
        });
    } else if look.is_changed() {
        for (_, n, mut node) in &mut names {
            let c = look.place(chart.labels[n.0].at.into());
            (node.left, node.top) = (px(c.x), px(c.y));
        }
    }
}

/// Раздвинуть таблички по высоте, чтобы ни одна не закрыла другую: левый верхний угол и ширина каждой.
fn spread(all: &mut [(Vec2, f32)], tall: f32) {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].0.y.total_cmp(&all[*b].0.y));
    for i in 0..order.len() {
        for j in 0..i {
            let (a, b) = (all[order[j]], all[order[i]]);
            if a.0.x < b.0.x + b.1 && b.0.x < a.0.x + a.1 && b.0.y < a.0.y + tall {
                all[order[i]].0.y = a.0.y + tall;
            }
        }
    }
}

/// Люди на карте. Кто за краем окна, тот стоит у края.
fn pins(s: Res<Session>, f: Res<Fonts>, look: Res<Look>, mut pins: Query<(&Pin, &mut Node, &mut ZIndex), Without<Plate>>, mut plates: Query<(&Plate, &mut Node, &Children)>, mut points: Query<(&Point, &mut UiTransform, &Children)>, mut fills: Query<&mut ImageNode>, mut texts: Query<&mut Text>) {
    let v = s.now();
    let edge = PIN * 0.6;
    let place = |p: &Person| look.place(flat(p)).clamp(Vec2::splat(edge), Vec2::splat(look.side - edge));
    for (pin, mut node, mut layer) in &mut pins {
        // Своя стрелка поверх остальных.
        layer.set_if_neq(ZIndex(if pin.0 == v.k { 4 } else { 3 }));
        let p = v.people.get(pin.0).filter(|p| alive(p));
        show(&mut node, p.is_some());
        if let Some(c) = p.map(place)
            && (node.left, node.top) != (px(c.x), px(c.y))
        {
            (node.left, node.top) = (px(c.x), px(c.y));
        }
    }
    for (point, mut turn, kids) in &mut points {
        let Some((k, p)) = point.0.checked_sub(MAX_PLAYERS).and_then(|k| Some((k, v.people.get(k)?))) else { continue };
        turn.set_if_neq(UiTransform::from_rotation(heading(p)));
        paint(&mut fills, kids, color(k, v.k, p));
    }
    // Своё имя на карте не нужно: своя стрелка другого цвета.
    let mates: Vec<usize> = (0..v.people.len()).filter(|k| *k != v.k && alive(&v.people[*k])).collect();
    let mut spots: Vec<(Vec2, f32)> = mates
        .iter()
        .map(|k| {
            let (c, wide) = (place(&v.people[*k]), v.name(*k).chars().count() as f32 * f.pick(11.0, 14.0) + 16.0);
            let x = if c.x + PIN * 0.6 + wide > look.side { c.x - PIN * 0.6 - wide } else { c.x + PIN * 0.6 };
            (Vec2::new(x, c.y - plate(&f) / 2.0), wide)
        })
        .collect();
    spread(&mut spots, plate(&f) + 2.0);
    for (plate, mut node, kids) in &mut plates {
        let n = mates.iter().position(|k| *k == plate.0);
        show(&mut node, n.is_some());
        let Some(n) = n else { continue };
        let (c, wide) = spots[n];
        // У правого края табличка слева от стрелки и прижата к ней.
        let left = c.x < place(&v.people[plate.0]).x;
        let to = if left { (Val::Auto, px(look.side - c.x - wide)) } else { (px(c.x), Val::Auto) };
        if (node.left, node.right, node.top) != (to.0, to.1, px(c.y)) {
            (node.left, node.right, node.top) = (to.0, to.1, px(c.y));
        }
        if let Some(mut t) = kids.first().and_then(|k| texts.get_mut(*k).ok()) {
            t.set_if_neq(Text(v.name(plate.0)));
        }
    }
}
fn paint(fills: &mut Query<&mut ImageNode>, kids: &Children, to: Color) {
    if let Some(mut i) = kids.first().and_then(|k| fills.get_mut(*k).ok())
        && i.color != to
    {
        i.color = to;
    }
}

/// Строка списка: чья, краска стрелки и имени, что с человеком, где он.
#[derive(Clone, PartialEq)]
struct Line {
    name: String,
    color: Option<Color>,
    what: Vec<(String, Color)>,
}
/// Дом с этажом, а на улице — её название.
fn whereabouts(s: &Session, streets: &[Street], p: &Person) -> String {
    /// Дальше от оси это уже двор.
    const BY: f32 = 11.0;
    let c = cell(p.p);
    let street = || streets.iter().map(|r| (r.off(p.p[0], p.p[2]), &r.name)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|r| r.0 < BY).map(|r| r.1.clone());
    let at = s.building(c).or_else(street).unwrap_or_else(|| s.city().district(c[0], c[2]).into());
    crate::session::capital(&at)
}
fn people(mut commands: Commands, s: Res<Session>, chart: Res<Chart>, f: Res<Fonts>, a: Res<Arrow>, list: Single<Entity, With<People>>, mut shown: Local<Vec<Line>>) {
    let v: &View = s.now();
    let mut order: Vec<usize> = (0..v.people.len()).collect();
    order.sort_by_key(|k| (*k != v.k, *k));
    let lines: Vec<Line> = order
        .into_iter()
        .map(|k| {
            let p = &v.people[k];
            let name = if k == v.k { "Вы".into() } else { v.name(k) };
            if !alive(p) {
                return Line { name, color: None, what: vec![(if p.here { "Вне игры" } else { "Не на связи" }.into(), DIM)] };
            }
            let mut what = vec![(whereabouts(&s, &chart.streets, p), DIM)];
            if k != v.k {
                what.push((s.way(cell(p.p)), DIM));
            }
            if let Some(t) = p.fallen {
                what.push((format!("Без сил, осталось {:.0} с", t.ceil()), ALARM));
            }
            Line { name, color: Some(color(k, v.k, p)), what }
        })
        .collect();
    if *shown == lines {
        return;
    }
    commands.entity(*list).despawn_related::<Children>().with_children(|p| {
        for l in &lines {
            p.spawn(Node { align_items: AlignItems::FlexStart, ..row(16.0) }).with_children(|p| {
                p.spawn(Node { width: px(30), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
                    if let Some(c) = l.color {
                        arrow(p, &a, 30.0, c, ());
                    }
                });
                p.spawn(column(2.0)).with_children(|p| {
                    p.spawn(text(&f, l.name.clone(), 30.0, if l.color.is_some() { BONE } else { DIM }));
                    for (t, c) in &l.what {
                        p.spawn(text(&f, t.clone(), 25.0, *c));
                    }
                });
            });
        }
    });
    *shown = lines;
}

/// Угол справа внизу, где на телефоне кнопки: метка у края экрана встаёт над ним.
const BUTTONS: Vec2 = Vec2::new(420.0, 470.0);
/// Место сообщений на телефоне: правый край, верх и низ.
const WORDS: Vec3 = Vec3::new(440.0, 90.0, 450.0);

/// Где на экране метка: место, куда указывает стрелка (0 — вниз, на голову) и за краем ли она.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub at: Vec2,
    pub turn: f32,
    pub out: bool,
}
/// `p` — точка относительно глаз: вправо, вверх, назад. `size` — экран, `half` — тангенс половины угла обзора по высоте.
pub fn mark(p: Vec3, size: Vec2, half: f32) -> Mark {
    // Поля: снизу знаки, сообщения и быстрые клавиши.
    let (low, high) = (Vec2::new(120.0, 90.0), size - Vec2::new(120.0, 260.0));
    let mid = size / 2.0;
    if p.z < -0.1 {
        let at = mid + Vec2::new(p.x, -p.y) / -p.z / half * mid.y;
        if at.cmpge(low).all() && at.cmple(high).all() {
            return Mark { at, turn: 0.0, out: false };
        }
    }
    // Сбоку или сзади: на край в ту сторону, куда ближе повернуться.
    let flat = Vec2::new(p.x, -p.y);
    let way = if p.z < -0.1 { flat } else { Vec2::new(p.x.abs().max(p.z).copysign(p.x), flat.y) }.normalize_or(Vec2::X);
    let k = |way: f32, low: f32, high: f32| if way > 1e-4 { high / way } else if way < -1e-4 { low / way } else { f32::MAX };
    let t = k(way.x, low.x - mid.x, high.x - mid.x).min(k(way.y, low.y - mid.y, high.y - mid.y));
    // Стрелка в покое смотрит вниз.
    Mark { at: mid + way * t, turn: way.y.atan2(way.x) - std::f32::consts::FRAC_PI_2, out: true }
}
/// Насколько метка мешает целиться: у самого прицела она бледнеет.
fn clear(at: Vec2, size: Vec2) -> f32 {
    0.3 + 0.7 * ((at - size / 2.0).length() / 130.0 - 0.4).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn tags(s: Res<Session>, f: Res<Fonts>, eye: Single<&Transform, With<Eye>>, rig: Res<crate::player::Rig>, window: Single<&Window>, scale: Res<UiScale>, mut tags: Query<(&Tag, &mut Node, &mut UiTransform), Without<Point>>, mut words: Query<(&Words, &mut Text, &mut TextColor, &mut TextShadow, &mut BackgroundColor)>, mut points: Query<(&Point, &mut UiTransform, &mut ImageNode, &Children), Without<Tag>>, mut fills: Query<&mut ImageNode, Without<Point>>) {
    let v = s.now();
    let size = window.size() / scale.0;
    let half = rig.half();
    let marks: [Option<(Mark, Color, f32)>; MAX_PLAYERS] = std::array::from_fn(|k| {
        let p = v.people.get(k).filter(|p| k != v.k && alive(p))?;
        let top = if p.fallen.is_some() || p.prone { 0.9 } else if p.crouch { 1.6 } else { 2.15 };
        let to = eye.rotation.inverse() * (Vec3::from(p.p) + Vec3::Y * top - eye.translation);
        let mut m = mark(to, size, half);
        if f.touch && m.out && m.at.x > size.x - BUTTONS.x {
            m.at.y = m.at.y.min(size.y - BUTTONS.y);
        } else if f.touch && m.out && m.at.x < WORDS.x && m.at.y > WORDS.y {
            // Слева под шкалами цель и сообщения: метка встаёт ниже них.
            m.at.y = m.at.y.max(WORDS.z);
        }
        let color = if p.fallen.is_some() { ALARM } else { BONE };
        Some((m, color.with_alpha(if m.out { 0.85 } else { clear(m.at, size) }), to.length()))
    });
    let at = |k: usize| marks.get(k).copied().flatten();
    for (t, mut node, mut shift) in &mut tags {
        show(&mut node, at(t.0).is_some());
        let Some((m, ..)) = at(t.0) else { continue };
        (node.left, node.top) = (px(m.at.x.round()), px(m.at.y.round()));
        // Остриё на голове, у края — серединой.
        shift.set_if_neq(UiTransform::from_translation(Val2::percent(-50, if m.out { -50 } else { -100 })));
    }
    for (w, mut t, mut c, mut dark, mut back) in &mut words {
        let Some((_, color, far)) = at(w.0) else { continue };
        let name = v.name(w.0);
        // Вплотную число только мешает.
        t.set_if_neq(Text(if far < 5.0 { name } else { format!("{name}  {far:.0} м") }));
        if c.0 != color {
            c.0 = color;
            dark.color.set_alpha(color.alpha() * 0.75);
            back.0 = INK.with_alpha(color.alpha() * crate::ui::PLATE);
        }
    }
    for (p, mut turn, mut base, kids) in &mut points {
        let Some((m, color, _)) = at(p.0) else { continue };
        turn.set_if_neq(UiTransform::from_rotation(Rot2::radians(m.turn + std::f32::consts::PI)));
        let dark = Color::WHITE.with_alpha(color.alpha());
        if base.color != dark {
            base.color = dark;
        }
        if let Some(mut i) = kids.first().and_then(|k| fills.get_mut(*k).ok())
            && i.color != color
        {
            i.color = color;
        }
    }
}

/// Карта этого кадра уже стоит на месте: метки ставят после неё.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Drawn;

pub fn plugin(app: &mut App) {
    let on_map = |s: Res<Screen>| *s == Screen::Map;
    app.init_resource::<Arrow>()
        .init_resource::<Look>()
        .init_resource::<Chart>()
        .add_systems(Startup, setup)
        .add_systems(OnEnter(Phase::Play), enter)
        .add_systems(OnExit(Phase::Play), leave)
        .add_systems(Update, (open, visible, (steer, town, pins, people).chain().run_if(on_map)).chain().in_set(Drawn).run_if(in_state(Phase::Play)))
        .add_systems(Update, tags.after(camera).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Открытая карта показывает город целиком, а ушедшего в лес — вместе с городом.
    #[test]
    fn everyone_is_on_the_map() {
        let l = Look::around(Size::Medium, [Vec2::splat(500.0)].into_iter(), FIELD);
        assert_eq!((l.mid, l.wide), (Vec2::splat(NX as f32 / 2.0), Size::Medium.side() as f32 + 2.0 * ROOM));
        let far = Vec2::new(20.0, 1000.0);
        let c = Look::around(Size::Medium, [Vec2::splat(500.0), far].into_iter(), FIELD).place(far);
        assert!(c.cmpge(Vec2::ZERO).all() && c.cmple(Vec2::splat(FIELD)).all(), "{c}");
    }

    /// Место под курсором при увеличении не уезжает, край мира не отходит от края окна.
    #[test]
    fn zoom_keeps_the_spot() {
        let l = Look { mid: Vec2::splat(512.0), wide: 700.0, side: FIELD };
        let at = Vec2::new(0.25, -0.1);
        let spot = |l: Look| l.mid + at * l.wide;
        let n = l.zoom(1.5, at);
        assert!(n.wide < l.wide && spot(n).distance(spot(l)) < 0.01);
        let all = l.zoom(0.01, at);
        assert_eq!((all.wide, all.place(Vec2::ZERO)), (NX as f32, Vec2::ZERO));
        assert_eq!(l.zoom(100.0, at).wide, CLOSE);
    }

    #[test]
    fn plates_do_not_overlap() {
        let mut v = [(Vec2::new(10.0, 50.0), 60.0), (Vec2::new(14.0, 48.0), 60.0), (Vec2::new(12.0, 52.0), 60.0), (Vec2::new(400.0, 50.0), 60.0)];
        spread(&mut v, 30.0);
        assert_eq!(v.map(|v| v.0.y), [78.0, 48.0, 108.0, 50.0]);
    }

    /// Кто впереди — метка на нём, кто сбоку или сзади — на краю с его стороны.
    #[test]
    fn marks_point_the_right_way() {
        let size = Vec2::new(1920.0, 1080.0);
        let of = |x: f32, y: f32, z: f32| mark(Vec3::new(x, y, z), size, 0.7);
        assert_eq!(of(0.0, 0.0, -10.0), Mark { at: size / 2.0, turn: 0.0, out: false });
        let (right, left, back) = (of(10.0, 0.0, -1.0), of(-10.0, 0.0, 1.0), of(-0.5, 0.3, 40.0));
        assert!(right.out && right.at.x > 1700.0 && (right.at.y - 540.0).abs() < 60.0, "{right:?}");
        assert!(left.out && left.at.x < 200.0, "{left:?}");
        // Прямо за спиной метка не прыгает вверх или вниз экрана.
        assert!(back.out && back.at.x < 200.0 && (back.at.y - 540.0).abs() < 100.0, "{back:?}");
    }
}
