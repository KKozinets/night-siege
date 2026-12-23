//! Вещь из сумки мышью или пальцем: на землю рядом или в мусор насовсем.
//!
//! Нажатие и отпускание смотрим сами, а не событиями ячеек: сетка сумки собирается заново при любой перемене,
//! и ячейка под курсором за это время могла исчезнуть.
//! Мусор ждёт несколько секунд и всё это время вещь лежит в сумке: ошибку можно вернуть щелчком или закрыв сумку.
use lang::t;
use crate::{
    Phase,
    icons::Icons,
    input::Controls,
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
    item: Item,
    from: Vec2,
    /// Мышь ушла достаточно далеко: это уже не щелчок.
    on: bool,
}

/// Что держат мышью и что ждёт уничтожения.
#[derive(Resource, Default, Debug)]
pub struct Drag {
    grab: Option<Grab>,
    trash: Vec<(Item, u32, f32)>,
}

/// Чем кончилось отпускание кнопки.
#[derive(PartialEq, Debug)]
enum Fate {
    Nothing,
    /// Щелчок без движения: главное действие вещи.
    Use(Item),
    Lay(Item, u32),
}

impl Drag {
    /// Кнопку нажали на вещи.
    pub fn press(&mut self, item: Item, at: Vec2) {
        self.grab = Some(Grab { item, from: at, on: false });
    }
    fn doomed(&self, i: Item) -> u32 {
        self.trash.iter().filter(|t| t.0 == i).map(|t| t.1).sum()
    }
    /// Сколько штук едет за курсором: вся стопка или, с Ctrl, одна. То, что уже в мусоре, второй раз не взять.
    fn load(&self, bag: &[u32], one: bool) -> Option<(Item, u32)> {
        let g = self.grab.filter(|g| g.on)?;
        let n = free(self, bag, g.item);
        (n > 0).then_some((g.item, if one { 1 } else { n }))
    }
    fn shift(&mut self, at: Vec2, slack: f32) {
        if let Some(g) = &mut self.grab {
            g.on |= g.from.distance(at) > slack;
        }
    }
    fn release(&mut self, zone: Option<Zone>, bag: &[u32], one: bool) -> Fate {
        let load = self.load(bag, one);
        let Some(g) = self.grab.take() else { return Fate::Nothing };
        match (load, zone) {
            _ if !g.on => Fate::Use(g.item),
            (Some((i, n)), Some(Zone::Ground)) => Fate::Lay(i, n),
            (Some((i, n)), Some(Zone::Trash)) => {
                self.trash.push((i, n, REGRET));
                Fate::Nothing
            }
            _ => Fate::Nothing,
        }
    }
    /// Время вышло: эти вещи пора уничтожить.
    fn wait(&mut self, dt: f32) -> Vec<(Item, u32)> {
        self.trash.iter_mut().for_each(|t| t.2 -= dt);
        self.trash.extract_if(.., |t| t.2 <= 0.0).map(|t| (t.0, t.1)).collect()
    }
}
fn free(d: &Drag, bag: &[u32], i: Item) -> u32 {
    bag.get(i as usize).copied().unwrap_or(0).saturating_sub(d.doomed(i))
}

/// Два места справа от сетки, под биркой.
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
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(12), ..at(930.0, 884.0) }).with_children(|p| {
        p.spawn(row(20.0)).with_children(|p| {
            for z in [Zone::Ground, Zone::Trash] {
                let node = Node { width: px(200), height: px(104), padding: UiRect::axes(px(16), px(8)), border: UiRect::all(px(2)), justify_content: JustifyContent::Center, ..column(2.0) };
                p.spawn((z, node, BorderColor::all(DIM), BackgroundColor(Color::NONE))).with_children(|p| {
                    p.spawn((Line::Title(z), stencil(f, "", 30.0, 500, BONE)));
                    p.spawn((Line::Note(z), text(f, "", 22.0, DIM)));
                });
            }
        });
        p.spawn((text(f, t!("drag.here"), 22.0, DIM), TextLayout::no_wrap()));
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
    mut place: Query<&mut Node, With<Zones>>,
) {
    let me = &s.now().me;
    if *screen != Screen::Bag || me.asleep || me.down {
        // Закрытая сумка возвращает и то, что в руке, и то, что в мусоре.
        (d.grab, d.trash) = (None, vec![]);
        return;
    }
    let at = window.physical_cursor_position();
    let over = at.and_then(|at| zones.iter().find(|z| z.1.contains_point(*z.2, at)).map(|z| *z.0));
    let one = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    match at {
        // Палец дрожит сильнее мыши.
        Some(at) => d.shift(at, window.scale_factor() * f.pick(SLACK, crate::touch::SLACK * scale.0)),
        // Курсор ушёл из окна: где отпустят кнопку, уже не узнать.
        None => d.grab = None,
    }
    if buttons.just_pressed(MouseButton::Left) && d.grab.is_none() && over == Some(Zone::Trash) {
        d.trash.pop();
    }
    if !buttons.pressed(MouseButton::Left) && d.grab.is_some() {
        match d.release(over, &me.bag, one) {
            // Касание только выбирает вещь: съесть последнюю банку случайно нельзя. Действия — кнопками под биркой.
            Fate::Use(_) if f.touch => {}
            Fate::Use(i) => c.apply(i),
            Fate::Lay(i, n) => c.put_down(i, n),
            Fate::Nothing => {}
        }
    }
    for (i, n) in d.wait(time.delta_secs()) {
        c.scrap(i, n);
    }
    let held = d.load(&me.bag, one).is_some();
    for mut n in &mut place {
        show(&mut n, held || !d.trash.is_empty());
    }
    for (z, _, _, mut line, mut back) in &mut zones {
        let on = held && over == Some(*z);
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
    let bag = &s.now().me.bag;
    let one = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let load = d.load(bag, one);
    let (node, seen, image) = &mut *ghost;
    seen.set_if_neq(if load.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let (Some((i, _)), Some(at)) = (load, window.cursor_position()) {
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
            (Line::Count, _) => load.filter(|l| l.1 > 1).map(|l| l.1.to_string()).unwrap_or_default(),
            (Line::Title(Zone::Ground), _) => t!("drag.ground").into(),
            (Line::Note(Zone::Ground), _) => t!("drag.ground_note").into(),
            (Line::Title(Zone::Trash), None) => t!("drag.trash").into(),
            (Line::Note(Zone::Trash), None) => t!("drag.trash_note").into(),
            (Line::Title(Zone::Trash), Some(_)) => t!("drag.undo").into(),
            (Line::Note(Zone::Trash), Some(t)) => t!("drag.undo_left", n = format_args!("{:.0}", t.2.ceil())),
        }));
    }
    // Ячейка, из которой забрали всё, тускнеет.
    for (p, kids) in &cells {
        let Press::Thing(i) = *p else { continue };
        let taken = load.filter(|l| l.0 == i).map_or(0, |l| l.1);
        if let Some(mut n) = kids.first().and_then(|k| pics.get_mut(*k).ok()) {
            let to = n.color.with_alpha(if free(&d, bag, i) <= taken { 0.2 } else { 1.0 });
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

    fn bag(all: &[(Item, u32)]) -> Vec<u32> {
        let mut v = vec![0; sim::ITEMS];
        all.iter().for_each(|(i, n)| v[*i as usize] = *n);
        v
    }
    fn held(i: Item) -> Drag {
        let mut d = Drag::default();
        d.press(i, Vec2::ZERO);
        d.shift(Vec2::new(40.0, 0.0), SLACK);
        d
    }

    /// Щелчок с дрожанием руки остаётся щелчком, даже над мусором.
    #[test]
    fn a_click_is_not_a_drag() {
        let mut d = Drag::default();
        d.press(Item::Can, Vec2::ZERO);
        d.shift(Vec2::new(3.0, 3.0), SLACK);
        assert_eq!(d.release(Some(Zone::Trash), &bag(&[(Item::Can, 2)]), false), Fate::Use(Item::Can));
        assert!(d.trash.is_empty());
    }

    #[test]
    fn a_stack_or_one_goes_to_the_ground() {
        let b = bag(&[(Item::Can, 7)]);
        assert_eq!(held(Item::Can).release(Some(Zone::Ground), &b, false), Fate::Lay(Item::Can, 7));
        assert_eq!(held(Item::Can).release(Some(Zone::Ground), &b, true), Fate::Lay(Item::Can, 1));
        // Мимо обоих мест и без вещи в сумке ничего не происходит.
        assert_eq!(held(Item::Can).release(None, &b, false), Fate::Nothing);
        assert_eq!(held(Item::Axe).release(Some(Zone::Ground), &b, false), Fate::Nothing);
    }

    /// Мусор уничтожает не сразу и не дважды одно и то же.
    #[test]
    fn trash_waits() {
        let b = bag(&[(Item::Can, 3)]);
        let mut d = held(Item::Can);
        assert_eq!(d.release(Some(Zone::Trash), &b, true), Fate::Nothing);
        assert_eq!(d.wait(REGRET - 0.5), []);
        d.press(Item::Can, Vec2::ZERO);
        d.shift(Vec2::new(40.0, 0.0), SLACK);
        assert_eq!(d.load(&b, false), Some((Item::Can, 2)));
        d.release(Some(Zone::Trash), &b, false);
        assert_eq!(d.wait(1.0), [(Item::Can, 1)]);
        assert_eq!(d.trash.len(), 1);
    }
}
