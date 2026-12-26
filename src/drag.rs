//! Вещь мышью или пальцем: в другую ячейку сумки и нижнего ряда, на землю рядом или в мусор насовсем.
//!
//! Нажатие и отпускание смотрим сами, а не событиями ячеек: сетка сумки собирается заново при любой перемене,
//! и ячейка под курсором за это время могла исчезнуть.
//! Мусор ждёт несколько секунд и всё это время вещь лежит в сумке: ошибку можно вернуть щелчком или закрыв сумку.
use lang::t;
use crate::{
    Phase,
    belt::QUICK,
    hud::Cell,
    icons::Icons,
    input::{Controls, Order},
    session::Session,
    ui::*,
};
use bevy::{picking::Pickable, prelude::*, ui::UiGlobalTransform};
use sim::Item;

/// Дальше этого, в точках экрана, нажатие становится перетаскиванием.
const SLACK: f32 = 6.0;
/// Столько секунд выброшенное в мусор можно вернуть.
const REGRET: f32 = 4.0;
const ICON: f32 = 88.0;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    Ground,
    Trash,
}
/// Что под курсором.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Zone(Zone),
    /// Ячейка нижнего ряда или сумки.
    Cell(usize),
}
/// Поле с ячейками сумки: прокрученные за его край под курсор не попадают.
#[derive(Component)]
pub struct Field;
#[derive(Component, Clone, Copy, PartialEq)]
enum Line {
    Title(Zone),
    Note(Zone),
    Count,
}
/// Оба места вместе. Под пальцы их видно, только пока вещь в руке или в мусоре.
#[derive(Component)]
struct Zones;
/// Картинка вещи под курсором.
#[derive(Component)]
struct Ghost;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Grab {
    cell: usize,
    item: Item,
    from: Vec2,
    /// Мышь ушла достаточно далеко: это уже не щелчок.
    on: bool,
}

/// Что держат мышью и что ждёт уничтожения.
#[derive(Resource, Default, Debug)]
pub struct Drag {
    grab: Option<Grab>,
    trash: Vec<(usize, Item, u32, f32)>,
    /// Ячейка под курсором.
    pub over: Option<usize>,
    /// Снимок: вещь висит над рядом, мышь её не двигает.
    still: bool,
}

/// Чем кончилось отпускание кнопки.
#[derive(PartialEq, Debug)]
enum Fate {
    Nothing,
    /// Щелчок без движения.
    Click(usize),
    Do(Order),
}

impl Drag {
    /// Кнопку нажали на вещи в этой ячейке.
    pub fn press(&mut self, cell: usize, item: Item, at: Vec2) {
        self.grab = Some(Grab { cell, item, from: at, on: false });
    }
    /// Для снимка: вещь из этой ячейки держат над другой.
    pub fn pose(&mut self, from: Option<(usize, Item)>, over: usize) {
        self.grab = from.map(|(cell, item)| Grab { cell, item, from: Vec2::ZERO, on: true });
        (self.still, self.over) = (from.is_some(), from.map(|_| over));
    }
    /// Вещь, которая едет за курсором.
    pub fn held(&self) -> Option<Item> {
        self.grab.filter(|g| g.on).map(|g| g.item)
    }
    fn doomed(&self, c: usize) -> u32 {
        self.trash.iter().filter(|t| t.0 == c).map(|t| t.2).sum()
    }
    /// Сколько штук едет за курсором: вся стопка или, с Ctrl, одна. То, что уже в мусоре, второй раз не взять.
    fn load(&self, at: impl Fn(usize) -> Option<(Item, u32)>, one: bool) -> Option<(usize, Item, u32)> {
        let g = self.grab.filter(|g| g.on)?;
        let n = at(g.cell).filter(|x| x.0 == g.item)?.1.saturating_sub(self.doomed(g.cell));
        (n > 0).then_some((g.cell, g.item, if one { 1 } else { n }))
    }
    fn shift(&mut self, at: Vec2, slack: f32) {
        if let Some(g) = &mut self.grab {
            g.on |= g.from.distance(at) > slack;
        }
    }
    fn release(&mut self, to: Option<Spot>, at: impl Fn(usize) -> Option<(Item, u32)>, one: bool) -> Fate {
        let load = self.load(at, one);
        let Some(g) = self.grab.take() else { return Fate::Nothing };
        match (load, to) {
            _ if !g.on => Fate::Click(g.cell),
            (Some((c, _, n)), Some(Spot::Cell(k))) if c != k => Fate::Do(Order::Move(c, k, n)),
            (Some((c, i, n)), Some(Spot::Zone(Zone::Ground))) => Fate::Do(Order::Lay(c, i, n)),
            (Some((c, i, n)), Some(Spot::Zone(Zone::Trash))) => {
                self.trash.push((c, i, n, REGRET));
                Fate::Nothing
            }
            _ => Fate::Nothing,
        }
    }
    /// Время вышло: эти вещи пора уничтожить.
    fn wait(&mut self, dt: f32) -> Vec<(usize, Item, u32)> {
        self.trash.iter_mut().for_each(|t| t.3 -= dt);
        self.trash.extract_if(.., |t| t.3 <= 0.0).map(|t| (t.0, t.1, t.2)).collect()
    }
}

/// Два места справа внизу, рядом с нижним рядом.
pub fn zones(p: &mut ChildSpawnerCommands, f: &Fonts) {
    if f.touch {
        // Поверх правого столбца: оба места крупные, палец в них не промахнётся.
        let node = Node { position_type: PositionType::Absolute, right: px(0), top: px(0), bottom: px(0), width: px(360), padding: UiRect::all(px(24)), justify_content: JustifyContent::Center, display: Display::None, ..column(24.0) };
        p.spawn((Zones, node, ZIndex(1), BackgroundColor(INK))).with_children(|p| {
            for z in [Zone::Ground, Zone::Trash] {
                let node = Node { width: percent(100), height: px(220), padding: UiRect::all(px(24)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, ..column(6.0) };
                p.spawn((z, node, BorderColor::all(DIM), BackgroundColor(Color::NONE))).with_children(|p| {
                    p.spawn((Line::Title(z), stencil(f, "", 40.0, 500, BONE)));
                    p.spawn((Line::Note(z), text(f, "", 28.0, DIM)));
                });
            }
        });
        return;
    }
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..at(1430.0, 950.0) }).with_children(|p| {
        p.spawn(row(12.0)).with_children(|p| {
            for z in [Zone::Ground, Zone::Trash] {
                let node = Node { width: px(184), height: px(80), padding: UiRect::axes(px(14), px(4)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, ..column(0.0) };
                p.spawn((z, node, BorderColor::all(DIM), BackgroundColor(Color::NONE))).with_children(|p| {
                    p.spawn((Line::Title(z), stencil(f, "", 27.0, 500, BONE)));
                    p.spawn((Line::Note(z), text(f, "", 22.0, DIM)));
                });
            }
        });
        p.spawn((text(f, t!("drag.how"), 22.0, DIM), TextLayout::no_wrap()));
    });
}

fn setup(mut commands: Commands, f: Res<Fonts>) {
    commands.spawn((Ghost, Pickable::IGNORE, picture(ICON), GlobalZIndex(6), Visibility::Hidden, ImageNode::default())).with_children(|p| {
        p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(0), bottom: px(-4), ..default() })).with_child((Line::Count, Pickable::IGNORE, stencil(&f, "", 28.0, 500, BONE), shade()));
    });
}

fn hand(
    s: Res<Session>,
    (screen, f, scale): (Res<Screen>, Res<Fonts>, Res<UiScale>),
    window: Single<&Window>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut d: ResMut<Drag>,
    mut c: ResMut<Controls>,
    mut zones: Query<(&Zone, &ComputedNode, &UiGlobalTransform, &mut BorderColor, &mut BackgroundColor)>,
    cells: Query<(&Cell, &ComputedNode, &UiGlobalTransform)>,
    nooks: Query<(&Press, &ComputedNode, &UiGlobalTransform)>,
    field: Query<(&ComputedNode, &UiGlobalTransform), With<Field>>,
    mut place: Query<&mut Node, With<Zones>>,
) {
    if d.still {
        place.iter_mut().for_each(|mut n| show(&mut n, true));
        return;
    }
    let me = &s.now().me;
    if *screen != Screen::Bag || me.asleep || me.down {
        // Закрытая сумка возвращает и то, что в руке, и то, что в мусоре.
        (d.grab, d.trash, d.over) = (None, vec![], None);
        return;
    }
    let at = window.physical_cursor_position();
    // Места под пальцы закрывают край ряда, поэтому они первые.
    let over = at.and_then(|at| {
        let zone = zones.iter().find(|z| !z.1.is_empty() && z.1.contains_point(*z.2, at)).map(|z| Spot::Zone(*z.0));
        let on = |n: &ComputedNode, g: &UiGlobalTransform| !n.is_empty() && n.contains_point(*g, at);
        let row = || cells.iter().find(|c| on(c.1, c.2)).map(|c| c.0.0);
        let nook = || {
            field.iter().find(|x| on(x.0, x.1))?;
            nooks.iter().find_map(|(p, n, g)| if let Press::Thing(k) = p { on(n, g).then_some(*k) } else { None })
        };
        zone.or_else(|| row().or_else(nook).map(Spot::Cell))
    });
    d.over = if let Some(Spot::Cell(k)) = over { Some(k) } else { None };
    let one = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let all = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    match at {
        // Палец дрожит сильнее мыши.
        Some(at) => d.shift(at, window.scale_factor() * f.pick(SLACK, crate::touch::SLACK * scale.0)),
        // Курсор ушёл из окна: где отпустят кнопку, уже не узнать.
        None => d.grab = None,
    }
    if buttons.just_pressed(MouseButton::Left) && d.grab.is_none() {
        match over {
            Some(Spot::Zone(Zone::Trash)) => _ = d.trash.pop(),
            Some(Spot::Cell(k)) if k < QUICK => d.grab = s.at(k).zip(at).map(|((item, _), from)| Grab { cell: k, item, from, on: false }),
            _ => {}
        }
    }
    // Правой кнопкой выбрасывают, с Shift всю стопку: и из ряда, и из сумки.
    if buttons.just_pressed(MouseButton::Right) && d.grab.is_none() && let Some(k) = d.over && let Some((i, n)) = s.at(k) {
        c.order(Order::Lay(k, i, if all { n } else { 1 }));
    }
    if !buttons.pressed(MouseButton::Left) && d.grab.is_some() {
        match d.release(over, |c| s.at(c), one) {
            // Касание только выбирает вещь: съесть последнюю банку случайно нельзя. Действия — кнопками под биркой.
            Fate::Click(_) if f.touch => {}
            Fate::Click(k) if all => c.orders(s.across(k)),
            // Вещь ряда щелчком берут в руки, вещь сумки используют.
            Fate::Click(k) if k < QUICK => c.pick(k as u8),
            Fate::Click(k) => c.orders(s.at(k).map(|(i, _)| Order::Use(k, i))),
            Fate::Do(o) => c.order(o),
            Fate::Nothing => {}
        }
    }
    c.orders(d.wait(time.delta_secs()).into_iter().map(|(k, i, n)| Order::Scrap(k, i, n)));
    let held = d.load(|c| s.at(c), one).is_some();
    for mut n in &mut place {
        show(&mut n, held || !d.trash.is_empty());
    }
    for (z, _, _, mut line, mut back) in &mut zones {
        let on = held && over == Some(Spot::Zone(*z));
        let accent = if *z == Zone::Trash { RED } else { RUST };
        let busy = *z == Zone::Trash && !d.trash.is_empty();
        line.set_if_neq(BorderColor::all(if on || busy { accent } else if held { BONE } else { DIM }));
        back.set_if_neq(BackgroundColor(if on { accent.with_alpha(0.25) } else { Color::NONE }));
    }
}

fn show_all(
    s: Res<Session>,
    d: Res<Drag>,
    (icons, f): (Res<Icons>, Res<Fonts>),
    window: Single<&Window>,
    scale: Res<UiScale>,
    keys: Res<ButtonInput<KeyCode>>,
    mut ghost: Single<(&mut Node, &mut Visibility, &mut ImageNode), With<Ghost>>,
    mut lines: Query<(&Line, &mut Text)>,
    cells: Query<(&Press, &Children)>,
    mut pics: Query<&mut ImageNode, Without<Ghost>>,
) {
    let one = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let load = d.load(|c| s.at(c), one);
    let (node, seen, image) = &mut *ghost;
    seen.set_if_neq(if load.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let (Some((_, i, _)), Some(at)) = (load, window.cursor_position()) {
        // Из-под пальца картинку не видно, поэтому она выше него.
        let to = at / scale.0 - ICON / 2.0 - Vec2::Y * f.pick(0.0, 72.0);
        (node.position_type, node.left, node.top) = (PositionType::Absolute, px(to.x), px(to.y));
        let new = icons.item(i);
        if image.image != new {
            image.image = new;
        }
    }
    for (l, mut t) in &mut lines {
        let last = d.trash.last();
        t.set_if_neq(Text(match (*l, last) {
            (Line::Count, _) => load.filter(|l| l.2 > 1).map(|l| l.2.to_string()).unwrap_or_default(),
            (Line::Title(Zone::Ground), _) => t!("drag.ground").into(),
            (Line::Note(Zone::Ground), _) => t!("drag.ground_note").into(),
            (Line::Title(Zone::Trash), None) => t!("drag.trash").into(),
            (Line::Note(Zone::Trash), None) => t!("drag.trash_note").into(),
            (Line::Title(Zone::Trash), Some(_)) => t!("drag.undo").into(),
            (Line::Note(Zone::Trash), Some(t)) => t!("drag.undo_left", n = format_args!("{:.0}", t.3.ceil())),
        }));
    }
    // Ячейка, из которой забрали всё, тускнеет.
    for (p, kids) in &cells {
        let Press::Thing(c) = *p else { continue };
        let taken = load.filter(|l| l.0 == c).map_or(0, |l| l.2);
        if let Some(mut n) = kids.first().and_then(|k| pics.get_mut(*k).ok()) {
            let to = n.color.with_alpha(if s.at(c).map_or(0, |x| x.1.saturating_sub(d.doomed(c))) <= taken { 0.2 } else { 1.0 });
            if n.color != to {
                n.color = to;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Drag>()
        .add_systems(Startup, setup)
        .add_systems(OnExit(Phase::Play), |mut d: ResMut<Drag>, mut g: Single<&mut Visibility, With<Ghost>>| {
            *d = Drag::default();
            **g = Visibility::Hidden;
        })
        .add_systems(Update, (hand, show_all).chain().run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: Spot = Spot::Zone(Zone::Ground);
    const TRASH: Spot = Spot::Zone(Zone::Trash);

    /// Две ячейки: в третьей автомат, в двенадцатой банки.
    fn at(c: usize) -> Option<(Item, u32)> {
        match c {
            3 => Some((Item::Rifle, 1)),
            12 => Some((Item::Can, 7)),
            _ => None,
        }
    }
    fn held(c: usize) -> Drag {
        let mut d = Drag::default();
        d.press(c, at(c).unwrap().0, Vec2::ZERO);
        d.shift(Vec2::new(40.0, 0.0), SLACK);
        d
    }

    /// Щелчок с дрожанием руки остаётся щелчком, даже над мусором.
    #[test]
    fn a_click_is_not_a_drag() {
        let mut d = Drag::default();
        d.press(12, Item::Can, Vec2::ZERO);
        d.shift(Vec2::new(3.0, 3.0), SLACK);
        assert_eq!(d.release(Some(TRASH), at, false), Fate::Click(12));
        assert!(d.trash.is_empty());
    }

    #[test]
    fn a_stack_or_one_goes_to_the_ground() {
        assert_eq!(held(12).release(Some(GROUND), at, false), Fate::Do(Order::Lay(12, Item::Can, 7)));
        assert_eq!(held(12).release(Some(GROUND), at, true), Fate::Do(Order::Lay(12, Item::Can, 1)));
        // Мимо всего ничего не происходит. Вещь из ячейки уже пропала или там другая — тоже.
        assert_eq!(held(12).release(None, at, false), Fate::Nothing);
        assert_eq!(held(12).release(Some(GROUND), |_| None, false), Fate::Nothing);
        assert_eq!(held(12).release(Some(GROUND), |_| Some((Item::Axe, 1)), false), Fate::Nothing);
    }

    /// Из сумки в ряд, из ряда в сумку и внутри них. В свою же ячейку — ничего.
    #[test]
    fn things_move_between_cells() {
        assert_eq!(held(12).release(Some(Spot::Cell(2)), at, false), Fate::Do(Order::Move(12, 2, 7)));
        assert_eq!(held(12).release(Some(Spot::Cell(20)), at, true), Fate::Do(Order::Move(12, 20, 1)));
        assert_eq!(held(3).release(Some(Spot::Cell(12)), at, false), Fate::Do(Order::Move(3, 12, 1)));
        assert_eq!(held(3).release(Some(Spot::Cell(3)), at, false), Fate::Nothing);
    }

    /// Мусор уничтожает не сразу и не дважды одно и то же.
    #[test]
    fn trash_waits() {
        let mut d = held(12);
        assert_eq!(d.release(Some(TRASH), at, true), Fate::Nothing);
        assert_eq!(d.wait(REGRET - 0.5), []);
        d.press(12, Item::Can, Vec2::ZERO);
        d.shift(Vec2::new(40.0, 0.0), SLACK);
        assert_eq!(d.load(at, false), Some((12, Item::Can, 6)));
        d.release(Some(TRASH), at, false);
        assert_eq!(d.wait(1.0), [(12, Item::Can, 1)]);
        assert_eq!(d.trash.len(), 1);
    }
}
