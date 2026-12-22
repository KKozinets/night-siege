//! Экран во время партии: прицел, подсказка, действие, состояние, быстрые клавиши, часы, сообщения.
//! Что в порядке, того на экране нет.
use crate::{Phase, session::Session, ui::*};
use bevy::{
    prelude::*,
    ui::{
        FocusPolicy,
        gradients::{BackgroundGradient, ColorStop, RadialGradient, RadialGradientShape},
    },
};

/// Секунд, пока сообщение видно.
const KEEP: f32 = 9.0;
/// Строк для ран и болезней, сообщений.
const SIGNS: usize = 8;
const LINES: usize = 6;

/// Подпись, которая меняется по ходу игры.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Label {
    Hint,
    Act,
    Clock,
    Day,
    Log(usize),
    Sign(usize),
    Weapon,
    Quick(usize),
    Fallen,
}
/// Полоса: ширина показывает долю.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Hp,
    Food,
    Water,
    Stamina,
    Act,
    Draw,
}
/// Часть, которая исчезает и не занимает места.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Part {
    All,
    Aim,
    Act,
    Draw,
    Bar(Bar),
    Quick(usize),
}
/// Чёрточка прицела: расходится вместе с разбросом оружия.
#[derive(Component)]
struct Tick(Vec2);
/// Глаз: чем шире открыт, тем заметнее игрок.
#[derive(Component)]
struct Lid;
#[derive(Component)]
struct Pupil;
#[derive(Component)]
struct Blood;

fn setup(mut commands: Commands, f: Res<Fonts>) {
    // Кровь по краям поверх мира, но под надписями: рана видна, даже когда полосу здоровья не читают.
    commands.spawn((Blood, full(), FocusPolicy::Pass, BackgroundGradient::default(), GlobalZIndex(1)));
    commands.spawn((Part::All, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, FocusPolicy::Pass, GlobalZIndex(2))).with_children(|root| {
        root.spawn((Part::Aim, full())).with_children(|p| {
            for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let size = Vec2::splat(2.0) + way.abs() * 4.0;
                p.spawn((Tick(way), Node { position_type: PositionType::Absolute, width: px(size.x), height: px(size.y), ..default() }, UiTransform::default(), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.8))));
            }
        });
        root.spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: percent(56), align_items: AlignItems::Center, ..column(STEP) }).with_children(|p| {
            p.spawn((Label::Hint, over(&f.text, "", 18.0, INK)));
            p.spawn((Part::Act, Node { width: px(STEP * 32.0), align_items: AlignItems::Center, ..column(STEP) })).with_children(|p| {
                p.spawn((Label::Act, over(&f.text, "", 16.0, INK)));
                bar(p, Bar::Act, ACCENT);
            });
            p.spawn((Part::Draw, Node { width: px(STEP * 16.0), ..default() })).with_children(|p| bar(p, Bar::Draw, INK));
        });
        root.spawn(Node { position_type: PositionType::Absolute, left: px(STEP * 3.0), bottom: px(STEP * 3.0), ..column(STEP) }).with_children(|p| {
            p.spawn(Node { margin: UiRect::bottom(px(STEP)), max_width: px(STEP * 60.0), ..column(STEP / 2.0) }).with_children(|p| {
                for k in 0..LINES {
                    p.spawn((Label::Log(k), over(&f.text, "", 16.0, INK)));
                }
            });
            p.spawn(column(STEP / 2.0)).with_children(|p| {
                for k in 0..SIGNS {
                    p.spawn((Label::Sign(k), over(&f.text, "", 16.0, INK)));
                }
            });
            for (name, b, c) in [("Здоровье", Bar::Hp, Color::srgb(0.78, 0.22, 0.17)), ("Еда", Bar::Food, Color::srgb(0.80, 0.56, 0.22)), ("Вода", Bar::Water, Color::srgb(0.27, 0.56, 0.78)), ("Силы", Bar::Stamina, Color::srgb(0.52, 0.70, 0.34))] {
                p.spawn((Part::Bar(b), Node { width: px(STEP * 32.0), ..row(0.0) })).with_children(|p| {
                    p.spawn(Node { width: px(STEP * 12.0), flex_shrink: 0.0, ..default() }).with_child(over(&f.text, name, 16.0, INK));
                    bar(p, b, c);
                });
            }
            eye(p);
        });
        root.spawn(Node { position_type: PositionType::Absolute, right: px(STEP * 3.0), bottom: px(STEP * 3.0), align_items: AlignItems::End, ..column(STEP) }).with_children(|p| {
            p.spawn((Label::Weapon, over(&f.bold, "", 20.0, INK)));
            p.spawn(row(STEP * 2.0)).with_children(|p| {
                for k in 0..crate::session::QUICK {
                    p.spawn((Part::Quick(k), row(STEP))).with_children(|p| {
                        p.spawn(over(&f.bold, format!("{}", k + 1), 16.0, ACCENT));
                        p.spawn((Label::Quick(k), over(&f.text, "", 16.0, INK)));
                    });
                }
            });
        });
        root.spawn((Node { position_type: PositionType::Absolute, right: px(STEP * 3.0), top: px(STEP * 3.0), align_items: AlignItems::End, ..column(0.0) }, children![(Label::Clock, over(&f.bold, "", 24.0, INK)), (Label::Day, over(&f.text, "", 16.0, INK))]));
        root.spawn((Node { position_type: PositionType::Absolute, width: percent(100), top: percent(30), justify_content: JustifyContent::Center, ..default() }, children![(Label::Fallen, over(&f.bold, "", 24.0, INK))]));
    });
}

fn bar(p: &mut ChildSpawnerCommands, b: Bar, color: Color) {
    p.spawn((Node { width: percent(100), height: px(STEP), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), children![(b, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(color))]));
}

fn eye(p: &mut ChildSpawnerCommands) {
    // Веки — квадрат с двумя круглыми углами, повёрнутый на угол и сжатый по высоте.
    let mid = |size: f32| Node { position_type: PositionType::Absolute, width: px(size), height: px(size), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    p.spawn(Node { width: px(STEP * 5.0), height: px(STEP * 3.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
        p.spawn((Lid, mid(28.0), UiTransform::from_scale(Vec2::new(1.0, 0.1)))).with_children(|p| {
            for (size, c) in [(28.0, INK), (23.0, Color::srgb(0.10, 0.10, 0.09))] {
                let round = BorderRadius { top_right: px(size).into(), bottom_left: px(size).into(), ..default() };
                p.spawn((Node { border_radius: round, ..mid(size) }, UiTransform::from_rotation(Rot2::degrees(-45.0)), BackgroundColor(c)));
            }
        });
        p.spawn((Pupil, Node { border_radius: BorderRadius::MAX, ..mid(11.0) }, BackgroundColor(INK)));
    });
}

fn count(name: &str, n: u32) -> String {
    if n > 1 { format!("{name} ×{n}") } else { name.into() }
}

fn label(s: &Session, open: bool, l: Label) -> (String, Color, f32) {
    let v = s.now();
    let me = &v.me;
    let (mut color, mut alpha) = (INK, 1.0);
    let t = match l {
        Label::Hint => if me.act.is_none() && !open { me.hint.clone() } else { None }.unwrap_or_default(),
        Label::Act => me.act.as_ref().map(|a| crate::session::capital(&a.0)).unwrap_or_default(),
        Label::Clock => format!("{:02}:{:02}", v.clock as u32, (v.clock.fract() * 60.0) as u32),
        Label::Day => format!("день {}", v.day),
        // Свежие внизу.
        Label::Log(k) => match me.log.len().checked_sub(LINES - k).and_then(|i| me.log.get(i)) {
            Some((at, t)) => {
                alpha = ((at + KEEP - v.time) / 2.0).clamp(0.0, 1.0);
                if alpha > 0.0 { t.clone() } else { String::new() }
            }
            None => String::new(),
        },
        Label::Sign(k) => match me.signs.get(k) {
            Some(s) => {
                color = if s.bad { BAD } else { INK };
                s.text.clone()
            }
            None => String::new(),
        },
        Label::Weapon => me.arms.clone(),
        Label::Quick(k) => me.quick[k].map(|q| {
            color = if me.weapon == Some(q.show) { ACCENT } else { INK };
            count(s.item_name(q.show), q.n)
        }).unwrap_or_default(),
        Label::Fallen => {
            let own = &v.people[s.me()];
            if v.summary.is_some() {
                String::new()
            } else if me.down {
                "Вы погибли, остальные ещё держатся".into()
            } else if let Some(t) = own.fallen {
                format!("Вы упали. Поднять могут ещё {:.0} с", t.ceil())
            } else {
                // Кому времени осталось меньше, к тому и бежать.
                let mates = v.people.iter().enumerate().filter_map(|(k, p)| Some((p.fallen?, k, p.p)));
                mates.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(String::new(), |(t, k, p)| format!("Игрок {} упал, осталось {:.0} с: {}", k + 1, t.ceil(), s.place(world::cell(p))))
            }
        }
    };
    (t, color, alpha)
}

fn write(s: Res<Session>, screen: Res<Screen>, mut labels: Query<(&Label, &mut Text, &mut TextColor, &mut TextShadow, &mut Node)>) {
    for (l, mut t, mut c, mut shadow, mut node) in &mut labels {
        let (new, color, alpha) = label(&s, *screen != Screen::Game, *l);
        // Пустая строка не должна раздвигать соседей.
        let d = if new.is_empty() { Display::None } else { Display::Flex };
        if node.display != d {
            node.display = d;
        }
        // Строка меняется редко, а раскладка текста дорогая.
        if t.0 != new {
            t.0 = new;
        }
        let color = color.with_alpha((alpha * 32.0f32).round() / 32.0);
        if c.0 != color {
            c.0 = color;
            shadow.color.set_alpha(color.alpha() * 0.8);
        }
    }
}

fn parts(s: Res<Session>, screen: Res<Screen>, mut parts: Query<(&Part, &mut Node)>) {
    let v = s.now();
    let me = &v.me;
    for (p, mut n) in &mut parts {
        let on = match *p {
            // Во сне темно, а на экранах сумки, записок и паузы своё содержимое.
            Part::All => v.summary.is_none() && !me.asleep && *screen == Screen::Game,
            Part::Aim => !me.down,
            Part::Act => me.act.is_some(),
            Part::Draw => me.draw > 0.0,
            // Голод и жажда важны, когда до беды осталось меньше половины.
            Part::Bar(Bar::Hp) => me.hp < 99.0,
            Part::Bar(Bar::Food) => me.food < 50.0,
            Part::Bar(Bar::Water) => me.water < 50.0,
            Part::Bar(_) => me.stamina < 95.0,
            Part::Quick(k) => me.quick[k].is_some(),
        };
        let d = if on { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
}

fn bars(s: Res<Session>, mut bars: Query<(&Bar, &mut Node)>, mut blood: Single<&mut BackgroundGradient, With<Blood>>) {
    let me = &s.now().me;
    for (b, mut n) in &mut bars {
        let v = match b {
            Bar::Hp => me.hp,
            Bar::Food => me.food,
            Bar::Water => me.water,
            Bar::Stamina => me.stamina,
            Bar::Act => me.act.as_ref().map_or(0.0, |a| a.1 * 100.0),
            Bar::Draw => me.draw * 100.0,
        };
        let w = percent((v.clamp(0.0, 100.0) * 4.0).round() / 4.0);
        if n.width != w {
            n.width = w;
        }
    }
    // Свежая рана и низкое здоровье краснят края.
    let low = (1.0 - me.hp / 35.0).clamp(0.0, 1.0) * 0.45;
    let k = (me.hurt * 0.7).max(low);
    let g: BackgroundGradient = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::new(Color::srgba(0.4, 0.0, 0.0, 0.0), percent(45)), ColorStop::new(Color::srgba(0.45, 0.01, 0.0, (k * 50.0).round() / 50.0), percent(100))]).into();
    if **blood != g {
        **blood = g;
    }
}

/// Прицел показывает настоящий разброс: пуля ляжет между чёрточками.
fn aim(s: Res<Session>, window: Single<&Window>, mut ticks: Query<(&Tick, &mut UiTransform)>) {
    let gap = 5.0 + s.now().me.spread.tan() / (crate::player::FOV / 2.0).tan() * window.height() / 2.0;
    for (t, mut at) in &mut ticks {
        let to = (t.0 * gap).round();
        at.set_if_neq(UiTransform::from_translation(Val2::px(to.x, to.y)));
    }
}

/// Насколько открыт глаз: от щёлки до полного.
fn lid(v: f32) -> f32 {
    0.12 + 0.88 * (v / 1.35).clamp(0.0, 1.0).powf(0.8)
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

fn hide(mut parts: Query<(&Part, &mut Node)>, mut blood: Single<&mut BackgroundGradient, With<Blood>>) {
    for (p, mut n) in &mut parts {
        if *p == Part::All {
            n.display = Display::None;
        }
    }
    **blood = BackgroundGradient::default();
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(OnExit(Phase::Play), hide).add_systems(PostStartup, hide).add_systems(Update, (parts, write, bars, aim, eyelid).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Присел, стемнело — глаз уже.
    #[test]
    fn eye_follows_visibility() {
        let v = [0.05, 0.1, 0.22, 0.45, 1.0, 1.35].map(lid);
        assert!(v.windows(2).all(|w| w[1] - w[0] > 0.03), "{v:?}");
        assert!(v[0] > 0.1 && v[5] <= 1.0);
    }

    #[test]
    fn single_item_has_no_count() {
        assert_eq!((count("Вода", 1), count("Вода", 3)), ("Вода".into(), "Вода ×3".into()));
    }
}
