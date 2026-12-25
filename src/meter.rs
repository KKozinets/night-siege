//! Счётчик кадров в углу экрана. Включается в настройках графики, обычно выключен. Подробный говорит ещё, кто держит кадр, процессор
//! или видеокарта, и раз в несколько секунд пишет замер в журнал: по нему видно, что тормозило в бою.
use crate::{
    measure,
    quality::{self, Opt, Quality},
    session::Session,
    ui::*,
};
use bevy::{diagnostic::DiagnosticsStore, prelude::*, time::Real};

/// Как часто меняется число, секунд. Чаще его не успеть прочесть.
const EVERY: f32 = 0.5;

/// Как часто подробный замер уходит в журнал, секунд, и сколько проходов видеокарты в нём назвать.
const NOTE: f32 = 5.0;
const HEAVY: usize = 6;

#[derive(Component)]
struct Meter;

/// Что накопилось для строки в журнале.
#[derive(Default)]
struct Note {
    secs: f32,
    frames: u32,
    /// Самый долгий кадр, с.
    worst: f32,
    /// Самая долгая работа процессора за кадр, мс.
    work: [f32; 2],
}
impl Note {
    fn text(&self, card: &[(String, f32)], s: Option<&Session>, light: bool) -> String {
        let mut out = format!("замер: {:.0} FPS, худший кадр {:.1} мс, процессор не дольше: сцена {:.1} мс, рисование {:.1} мс", self.frames as f32 / self.secs, self.worst * 1000.0, self.work[0], self.work[1]);
        if !card.is_empty() {
            let heavy: Vec<_> = card.iter().take(HEAVY).map(|c| format!("{} {:.2}", c.0, c.1)).collect();
            out += &format!("; видеокарта {:.1} мс: {}", card.iter().map(|c| c.1).sum::<f32>(), heavy.join(", "));
        }
        if let Some(s) = s {
            let me = Vec3::from(s.now().people[s.me()].p);
            let near = |dead: bool| s.now().bodies.iter().filter(|b| b.dead == dead && Vec3::from(b.p).distance_squared(me) < 900.0).count();
            out += &format!("; в 30 м живых {}, трупов {}, фонарик {}", near(false), near(true), if light { "горит" } else { "погашен" });
        }
        out
    }
}

/// Кадры, которые прошли с прошлого числа.
#[derive(Default)]
struct Count {
    frames: u32,
    secs: f32,
}
impl Count {
    /// Прошёл кадр длиной dt. Число — среднее за полсекунды, а не один кадр: иначе оно дрожит.
    fn step(&mut self, dt: f32) -> Option<u32> {
        (self.frames, self.secs) = (self.frames + 1, self.secs + dt);
        if self.secs < EVERY {
            return None;
        }
        let rate = self.frames as f32 / self.secs;
        *self = Count::default();
        Some(rate.round() as u32)
    }
}

fn setup(mut commands: Commands, f: Res<Fonts>) {
    // На телефоне слева вверху здоровье, справа кнопки: свободна середина верхнего края.
    let node = if f.touch { Node { width: percent(100), justify_content: JustifyContent::Center, ..default() } } else { Node { left: px(50), ..default() } };
    commands.spawn((Inset, full(), Pickable::IGNORE, GlobalZIndex(50))).with_children(|p| {
        p.spawn((Node { position_type: PositionType::Absolute, top: px(4), ..node }, Pickable::IGNORE)).with_child((Meter, Node { display: Display::None, ..default() }, text(&f, "", 20.0, BONE), shade(), Pickable::IGNORE));
    });
}

fn count(time: Res<Time<Real>>, q: Res<Quality>, (mut n, mut note): (Local<Count>, Local<Note>), meter: Single<(&mut Node, &mut Text), With<Meter>>, all: Option<Res<DiagnosticsStore>>, s: Option<Res<Session>>) {
    let (mut node, mut text) = meter.into_inner();
    let (on, full) = (q.get(Opt::Meter) > 0, q.get(Opt::Meter) == 2);
    if (node.display != Display::None) != on {
        node.display = if on { Display::Flex } else { Display::None };
    }
    if !on {
        (*n, *note) = default();
        return;
    }
    let dt = time.delta_secs();
    let card = || all.as_ref().filter(|_| full).map(|a| measure::passes(a)).unwrap_or_default();
    if let Some(v) = n.step(dt) {
        let ms = |v: f32| format!("{v:.1} мс").replace('.', ",");
        let mut to = format!("{v} FPS");
        let [scene, draw] = measure::work();
        // Без перезапуска мерить ещё нечем, и нули только сбили бы с толку.
        if full && scene > 0.0 {
            to += &format!("   процессор {}", ms(scene.max(draw)));
            let card: f32 = card().iter().map(|c| c.1).sum();
            if card > 0.0 {
                to += &format!("   видеокарта {}", ms(card));
            }
        }
        text.set_if_neq(Text(to));
    }
    if full {
        let work = measure::work();
        *note = Note { secs: note.secs + dt, frames: note.frames + 1, worst: note.worst.max(dt), work: [0, 1].map(|k| note.work[k].max(work[k])) };
        if note.secs >= NOTE {
            let light = s.as_ref().is_some_and(|s| s.now().people[s.me()].light);
            info!("{}", note.text(&card(), s.as_deref(), light));
            *note = default();
        }
    }
}

pub fn plugin(app: &mut App) {
    // Часы видеокарты заводятся только вместе с игрой и сами немного стоят, поэтому без подробного счётчика их нет.
    if quality::saved().is_some_and(|q| q.get(Opt::Meter) == 2) {
        app.add_plugins(measure::plugin);
    }
    app.add_systems(Startup, setup).add_systems(Update, count);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// В журнал попадает, кто держал кадр.
    #[test]
    fn note_names_the_slowest() {
        let n = Note { secs: 5.0, frames: 300, worst: 0.031, work: [4.2, 6.0] };
        let card = [("shadow".to_string(), 5.0), ("bloom".to_string(), 0.5)];
        assert_eq!(n.text(&card, None, false), "замер: 60 FPS, худший кадр 31.0 мс, процессор не дольше: сцена 4.2 мс, рисование 6.0 мс; видеокарта 5.5 мс: shadow 5.00, bloom 0.50");
    }

    /// Ровные кадры дают свою частоту, один долгий её только сдвигает.
    #[test]
    fn counts_frames() {
        let run = |c: &mut Count, dt: f32| (0..1000).find_map(|_| c.step(dt));
        let mut c = Count::default();
        assert_eq!(run(&mut c, 1.0 / 60.0), Some(60));
        assert_eq!(run(&mut c, 1.0 / 30.0), Some(30));
        assert_eq!(c.step(0.1), None);
        assert!(run(&mut c, 1.0 / 60.0).is_some_and(|v| (45..60).contains(&v)));
        // Кадр дольше полусекунды тоже даёт число.
        assert_eq!(c.step(1.0), Some(1));
    }
}
