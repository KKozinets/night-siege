//! Счётчик кадров в углу экрана. Включается в настройках графики, обычно выключен.
use crate::{
    quality::{Opt, Quality},
    ui::*,
};
use bevy::{prelude::*, time::Real};

/// Как часто меняется число, секунд. Чаще его не успеть прочесть.
const EVERY: f32 = 0.5;

#[derive(Component)]
struct Meter;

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

fn count(time: Res<Time<Real>>, q: Res<Quality>, mut n: Local<Count>, meter: Single<(&mut Node, &mut Text), With<Meter>>) {
    let (mut node, mut text) = meter.into_inner();
    let on = q.get(Opt::Meter) == 1;
    if (node.display != Display::None) != on {
        node.display = if on { Display::Flex } else { Display::None };
    }
    if !on {
        *n = default();
        return;
    }
    if let Some(v) = n.step(time.delta_secs()) {
        text.set_if_neq(Text(format!("{v} FPS")));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, count);
}

#[cfg(test)]
mod tests {
    use super::*;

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
