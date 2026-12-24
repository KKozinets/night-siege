//! Отсвет фонарика: пятно на стене само светит в комнату. Без него всё, что вне луча, ночью сплошь чёрное.
//! Это один слабый источник без теней там, куда упирается луч. Есть на «Высоком» и «Предельном».
use crate::{
    Phase,
    blocks::full,
    player::{Eye, camera},
    quality::Quality,
    session::Session,
};
use bevy::prelude::*;

#[derive(Component)]
struct Rebound;

/// Дальше этого пятно широкое и тусклое, комнату оно уже не осветит.
const FAR: f32 = 14.0;
/// На сколько источник отступает от стены, м: ближе на ней самой вышло бы яркое пятнышко.
const OFF: f32 = 0.9;

fn setup(mut commands: Commands) {
    commands.spawn((Rebound, PointLight { color: Color::srgb(1.0, 0.90, 0.76), intensity: 0.0, range: 8.0, radius: 0.3, shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
}

fn follow(s: Res<Session>, quality: Res<Quality>, film: Res<crate::finale::Film>, time: Res<Time>, eye: Single<&Transform, (With<Eye>, Without<Rebound>)>, mut spot: Single<(&mut Transform, &mut PointLight, &mut Visibility), With<Rebound>>) {
    let me = &s.now().people[s.me()];
    let on = quality.mirror() && me.light && !film.on && !me.down && me.fallen.is_none();
    spot.2.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let (o, d) = (eye.translation, eye.forward().as_vec3());
    let hit = s.world().ray(o.into(), d.into(), FAR, full).map(|h| h.2);
    let far = hit.unwrap_or(FAR);
    let at = o + d * (far - OFF).max(far * 0.45);
    // Через угол дома пятно перескакивает со стены на стену: свет идёт за ним плавно.
    let k = if time.delta_secs() == 0.0 || spot.0.translation.distance(at) > 20.0 { 1.0 } else { 1.0 - (-16.0 * time.delta_secs()).exp() };
    spot.0.translation = spot.0.translation.lerp(at, k);
    // Стена возвращает треть света, вдали пятно слабеет, а уличной тьме возвращать нечего.
    let glow = if hit.is_some() { 26_000.0 * (1.0 - (far / FAR).powi(2)) } else { 0.0 };
    spot.1.intensity += (glow - spot.1.intensity) * k;
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, follow.after(camera).run_if(in_state(Phase::Play)));
}
