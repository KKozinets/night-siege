//! Экран новой партии: город, сутки, улей, сложность, режим (P-03) и экран загрузки.
use crate::{Phase, ui::*};
use bevy::prelude::*;
use sim::{DIFFICULTIES, Rules, Setup};

/// Ступени настроек. Границы даёт `sim`, за них ступень не выйдет.
const DAYS: [f32; 8] = [10.0, 15.0, 20.0, 30.0, 45.0, 60.0, 90.0, 120.0];
const CROWDS: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
/// Столько цифр в номере города можно набрать.
const DIGITS: usize = 9;

/// Настройки следующей партии.
#[derive(Resource)]
pub struct Menu {
    pub setup: Setup,
    /// Почему партия не началась.
    pub error: Option<String>,
    rules: Rules,
}
impl Menu {
    pub fn new(seed: u64) -> Self {
        let rules = Rules::standard();
        Menu { setup: Setup::new(seed, &rules), error: None, rules }
    }
    /// Другой город.
    pub fn shuffle(&mut self) {
        self.setup.seed = world::Rng::new(self.setup.seed ^ 0x51D).range(1, 1_000_000) as u64;
    }
    pub fn day(&mut self, d: i32) {
        self.setup.day = shift(&DAYS, self.setup.day, d).clamp(self.rules.modes.day.min, self.rules.modes.day.max);
    }
    pub fn density(&mut self, d: i32) {
        self.setup.density = shift(&CROWDS, self.setup.density, d).clamp(self.rules.modes.density.min, self.rules.modes.density.max);
    }
    /// Цифра в конец номера города; None стирает последнюю.
    fn type_in(&mut self, d: Option<u64>) {
        let s = self.setup.seed;
        self.setup.seed = match d {
            None => s / 10,
            Some(d) if s.to_string().len() < DIGITS => s * 10 + d,
            Some(_) => s,
        };
    }
    /// Чем уровень отличается от обычного.
    fn about(&self) -> String {
        let l = self.rules.modes.level(self.setup.difficulty);
        let v: Vec<String> = [("урон", l.bite), ("голод и жажда", l.needs), ("находки", l.loot), ("заметность", l.notice), ("слух улья", l.hearing)].iter().filter(|x| x.1 != 1.0).map(|x| format!("{} {:+.0}%", x.0, (x.1 - 1.0) * 100.0)).collect();
        if v.is_empty() { "Без поправок".into() } else { crate::session::capital(&v.join(", ")) }
    }
}

/// Соседняя ступень: d < 0 — меньше, d > 0 — больше.
fn shift(steps: &[f32], v: f32, d: i32) -> f32 {
    if d > 0 { steps.iter().copied().find(|s| *s > v + 1e-3) } else { steps.iter().rev().copied().find(|s| *s < v - 1e-3) }.unwrap_or(v)
}

#[derive(Component)]
struct Root;
#[derive(Component)]
struct Wait;
#[derive(Component, Clone, Copy)]
enum Label {
    Seed,
    Day,
    Density,
    About,
    Escape,
    Goal,
    Error,
}

fn open(mut commands: Commands, f: Res<Fonts>, menu: Res<Menu>) {
    commands.spawn((Root, full(), BackgroundColor(Color::srgb(0.03, 0.03, 0.028)), GlobalZIndex(10))).with_children(|p| {
        p.spawn(sheet(720.0)).with_children(|p| {
            p.spawn(text(&f.bold, "Night Siege", 32.0, INK));
            p.spawn((Label::Goal, text(&f.text, "", 16.0, DIM)));
            let line = |p: &mut ChildSpawnerCommands, name: &str, fill: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
                p.spawn(row(STEP)).with_children(|p| {
                    p.spawn(Node { width: px(STEP * 22.0), flex_shrink: 0.0, ..default() }).with_child(text(&f.text, name, 16.0, DIM));
                    fill(p);
                });
            };
            line(p, "Город", &mut |p| {
                value(p, &f, Label::Seed);
                p.spawn(button(&f, "Другой", 16.0, Press::Seed));
                p.spawn(text(&f.text, "или наберите номер", 14.0, DIM));
            });
            line(p, "Сутки длятся", &mut |p| {
                value(p, &f, Label::Day);
                p.spawn(button(&f, "−", 16.0, Press::Day(-1)));
                p.spawn(button(&f, "+", 16.0, Press::Day(1)));
            });
            line(p, "Тел в городе", &mut |p| {
                value(p, &f, Label::Density);
                p.spawn(button(&f, "−", 16.0, Press::Density(-1)));
                p.spawn(button(&f, "+", 16.0, Press::Density(1)));
            });
            line(p, "Сложность", &mut |p| {
                for d in DIFFICULTIES {
                    p.spawn(button(&f, menu.rules.modes.level(d).name.clone(), 16.0, Press::Level(d)));
                }
            });
            line(p, "", &mut |p| {
                p.spawn((Label::About, text(&f.text, "", 14.0, DIM)));
            });
            line(p, "Режим «Побег»", &mut |p| {
                value(p, &f, Label::Escape);
                p.spawn(button(&f, "Переключить", 16.0, Press::Escape));
            });
            p.spawn((Label::Error, text(&f.text, "", 16.0, BAD)));
            p.spawn(row(STEP)).with_children(|p| {
                p.spawn(button(&f, "Начать", 20.0, Press::Start));
                p.spawn(button(&f, "Выйти", 20.0, Press::Quit));
            });
        });
    });
}
fn value(p: &mut ChildSpawnerCommands, f: &Fonts, l: Label) {
    p.spawn(Node { width: px(STEP * 20.0), flex_shrink: 0.0, ..default() }).with_child((l, text(&f.bold, "", 16.0, INK)));
}

fn write(menu: Res<Menu>, mut labels: Query<(&Label, &mut Text)>, levels: Query<(&Press, &Children)>, mut colors: Query<&mut TextColor>) {
    let s = &menu.setup;
    for (l, mut t) in &mut labels {
        t.set_if_neq(Text(match l {
            Label::Seed => format!("№ {}", s.seed),
            Label::Day => format!("{:.0} мин", s.day),
            Label::Density => format!("{:.0}% от обычного", s.density * 100.0),
            Label::About => menu.about(),
            Label::Escape => if s.escape { "включён" } else { "выключен" }.into(),
            Label::Goal => format!("{}.", menu.rules.modes.goal(s.escape)),
            Label::Error => menu.error.clone().unwrap_or_default(),
        }));
    }
    for (p, kids) in &levels {
        if let Press::Level(d) = *p
            && let Some(mut c) = kids.first().and_then(|k| colors.get_mut(*k).ok())
        {
            c.set_if_neq(TextColor(if d == s.difficulty { ACCENT } else { INK }));
        }
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut next: ResMut<NextState<Phase>>) {
    use KeyCode::*;
    let digits = [(Digit0, Numpad0), (Digit1, Numpad1), (Digit2, Numpad2), (Digit3, Numpad3), (Digit4, Numpad4), (Digit5, Numpad5), (Digit6, Numpad6), (Digit7, Numpad7), (Digit8, Numpad8), (Digit9, Numpad9)];
    for (n, (a, b)) in digits.into_iter().enumerate() {
        if keys.any_just_pressed([a, b]) {
            menu.type_in(Some(n as u64));
        }
    }
    if keys.just_pressed(Backspace) {
        menu.type_in(None);
    }
    if keys.any_just_pressed([Enter, NumpadEnter]) {
        next.set(Phase::Loading);
    }
}

fn waiting(mut commands: Commands, f: Res<Fonts>, menu: Res<Menu>) {
    commands.spawn((Wait, full(), BackgroundColor(Color::srgb(0.03, 0.03, 0.028)), GlobalZIndex(10), children![text(&f.text, format!("Строится город № {}", menu.setup.seed), 20.0, INK)]));
}
fn close<T: Component>(mut commands: Commands, all: Query<Entity, With<T>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Phase::Menu), open)
        .add_systems(OnExit(Phase::Menu), close::<Root>)
        .add_systems(OnEnter(Phase::Loading), waiting)
        .add_systems(OnExit(Phase::Loading), close::<Wait>)
        .add_systems(Update, (keys, write).run_if(in_state(Phase::Menu)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Difficulty;

    /// Как ни крути ступени, партию с такими настройками можно начать.
    #[test]
    fn steps_stay_legal() {
        let mut m = Menu::new(1);
        for d in [-1, 1] {
            for _ in 0..12 {
                m.day(d);
                m.density(d);
                assert_eq!(m.setup.check(&m.rules), Ok(()));
            }
        }
        assert_eq!((m.setup.day, m.setup.density), (120.0, 2.0));
    }

    #[test]
    fn seed_is_typed() {
        let mut m = Menu::new(0);
        [4, 2].map(|d| m.type_in(Some(d)));
        assert_eq!(m.setup.seed, 42);
        m.type_in(None);
        assert_eq!(m.setup.seed, 4);
        (0..20).for_each(|_| m.type_in(Some(9)));
        assert_eq!(m.setup.seed.to_string().len(), DIGITS);
    }

    #[test]
    fn levels_explain_themselves() {
        let mut m = Menu::new(1);
        assert_eq!(m.about(), "Без поправок");
        m.setup.difficulty = Difficulty::Hard;
        assert!(m.about().starts_with("Урон +50%"), "{}", m.about());
    }
}
