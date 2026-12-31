//! Что утонуло в тумане, того не рисуем. Туман «Ультра» кладут сами материалы, поэтому без этого дом, от которого в кадре
//! не осталось и следа, стоил столько же, сколько в ясный день: геометрия, свет, отражения и сверху ещё расчёт тумана.
//! На место дома встаёт небо, а оно за тем же туманом того же цвета, см. `veil` в `shaders/heaven.wesl`.
use crate::{look::{BlockMaterial, ModelMaterial}, player::Eye};
use bevy::{
    camera::{primitives::Aabb, visibility::{VisibilitySystems, VisibleEntities}},
    math::Vec3A,
    prelude::*,
};
use std::any::TypeId;

/// Свет ослабевает в exp от этого числа раз: от цвета остаётся сотая доля, на экране это одна ступень из 255.
const LOST: f32 = 4.6;
/// Туман местами реже среднего, и край слоя местами ниже. Берём хуже, чем бывает на таком пути.
const WORST: (f32, f32) = (0.9, 0.3);

/// Воздух из тумана камеры, см. `Weave::fog`.
#[derive(Clone, Copy)]
struct Air {
    haze: f32,
    layer: f32,
    top: f32,
    start: f32,
}
impl Air {
    /// None — туман обычный, не «Ультра».
    fn of(fog: &DistanceFog) -> Option<Air> {
        match fog.falloff {
            FogFalloff::Atmospheric { extinction: e, .. } => Some(Air { haze: e.x, layer: e.y, top: e.z, start: fog.directional_light_exponent }),
            _ => None,
        }
    }
}
/// Какая доля цвета доходит до глаз от точки p.
pub fn clear(eye: Vec3, p: Vec3, fog: &DistanceFog) -> f32 {
    match (Air::of(fog), &fog.falloff) {
        (Some(a), _) => (-murk(eye.y, eye.xz().distance(p.xz()), p.y, a, (1.0, 0.0))).exp(),
        (_, FogFalloff::Linear { start, end }) => ((end - eye.distance(p)) / (end - start)).clamp(0.0, 1.0),
        _ => 1.0,
    }
}
/// Сколько тумана самое меньшее до точки на высоте `y` в `flat` метрах по земле. То же, что `murk` в `heaven.wesl`, а вместо
/// шума одни числа на весь путь: какая доля густоты осталась и насколько ниже край слоя.
fn murk(eye: f32, flat: f32, y: f32, a: Air, (rare, dip): (f32, f32)) -> f32 {
    let far = flat.hypot(y - eye);
    if far <= a.start + 0.001 {
        return 0.0;
    }
    let (rise, len) = ((y - eye) / far, far - a.start);
    let e = eye + rise * a.start;
    let h0 = (e - 9.0).max(-3.0) / 90.0;
    let dh = (y - 9.0).max(-3.0) / 90.0 - h0;
    let thin = (-h0).exp() * if dh.abs() > 0.001 { (1.0 - (-dh).exp()) / dh } else { 1.0 };
    let sum = a.haze * len * thin;
    if a.layer <= 0.00005 {
        return sum;
    }
    let soft = 0.7 + 0.22 * (a.top - 9.0);
    let lid = a.top + soft * 5.0;
    let (mut t0, mut t1) = (0.0f32, len);
    if rise > 0.0001 {
        t1 = t1.min((lid - e) / rise);
    } else if rise < -0.0001 {
        t0 = t0.max((lid - e) / rise);
    } else if e > lid {
        return sum;
    }
    t1 = t1.min(t0 + 6.0 / a.layer);
    if t1 <= t0 {
        return sum;
    }
    let top = a.top - dip * soft * 1.7;
    let below = |y: f32| y - soft * (((y - top) / soft).min(60.0).exp() + 1.0).ln();
    let (from, to) = (e + rise * t0, e + rise * t1);
    let part = if (to - from).abs() > 0.02 { (below(to) - below(from)) / (to - from) } else { 1.0 / (1.0 + ((from - top) / soft).exp()) };
    sum + a.layer * rare * (t1 - t0) * part
}

/// Дальше этого, м, тени в тумане не видно даже на верхних этажах. `share` — какую долю всего света даёт солнце: в тумане и
/// в дождь его почти нет, и тень пропадает раньше дома.
pub fn dusk(eye: f32, fog: &DistanceFog, share: f32) -> f32 {
    let hidden = |d: f32| match (Air::of(fog), &fog.falloff) {
        (Some(a), _) => share * (-murk(eye, d, eye + HIGH, a, WORST)).exp() < FAINT,
        (_, FogFalloff::Linear { end, .. }) => d > *end,
        _ => false,
    };
    (1..=25).map(|k| k as f32 * 10.0).find(|d| hidden(*d)).unwrap_or(f32::MAX)
}
/// До какой высоты над глазами смотрим на тени и какой разницы света уже не видно.
const HIGH: f32 = 30.0;
const FAINT: f32 = 0.008;

/// Утонул ли ящик целиком: последней в тумане пропадает его верхушка с ближней стороны.
fn lost(eye: Vec3A, mid: Vec3A, half: Vec3A, a: Air) -> bool {
    let gap = ((mid - eye).abs() - half).max(Vec3A::ZERO);
    let (lo, hi) = (mid.y - half.y, mid.y + half.y);
    let flat = gap.x.hypot(gap.z);
    murk(eye.y, flat, hi, a, WORST).min(murk(eye.y, flat, lo.max(eye.y.min(hi)), a, WORST)) > LOST
}

fn prune(eye: Single<(&GlobalTransform, &DistanceFog, &mut VisibleEntities), With<Eye>>, all: Query<(&Aabb, &GlobalTransform), Or<(With<MeshMaterial3d<BlockMaterial>>, With<MeshMaterial3d<ModelMaterial>>)>>) {
    let (from, fog, mut seen) = eye.into_inner();
    let Some(air) = Air::of(fog) else { return };
    // В ясный день дымка до края города не съедает ничего.
    if air.layer < 0.004 && air.haze < 0.004 {
        return;
    }
    let me = from.translation_vec3a();
    seen.get_mut(TypeId::of::<Mesh3d>()).retain(|e| {
        let Ok((b, t)) = all.get(*e) else { return true };
        let m = t.affine();
        let half = m.matrix3.x_axis.abs() * b.half_extents.x + m.matrix3.y_axis.abs() * b.half_extents.y + m.matrix3.z_axis.abs() * b.half_extents.z;
        !lost(me, m.transform_point3a(b.center), half, air)
    });
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, prune.after(VisibilitySystems::CheckVisibility));
}

#[cfg(test)]
mod tests {
    use super::*;

    const THICK: Air = Air { haze: 0.0044, layer: 0.056, top: 21.0, start: 0.0 };
    fn cube(eye: Vec3A, at: Vec3A, a: Air) -> bool {
        lost(eye, at, Vec3A::new(8.0, 6.0, 8.0), a)
    }

    /// В густом тумане дальний дом пропадает, ближний, высотка и всё, что видно с крыши поверх тумана, остаются.
    #[test]
    fn only_the_drowned_go() {
        let eye = Vec3A::new(0.0, 10.7, 0.0);
        assert!(cube(eye, Vec3A::new(200.0, 15.0, 0.0), THICK) && !cube(eye, Vec3A::new(90.0, 15.0, 0.0), THICK));
        assert!(!cube(eye, Vec3A::new(220.0, 60.0, 0.0), THICK), "верх высотки торчит из тумана");
        assert!(!cube(eye.with_y(50.0), Vec3A::new(220.0, 50.0, 0.0), THICK));
        // Ящик вокруг самих глаз и ясный день.
        assert!(!lost(eye, eye, Vec3A::splat(500.0), THICK));
        assert!(!cube(eye, Vec3A::new(900.0, 15.0, 0.0), Air { haze: 0.00035, layer: 0.0, ..THICK }));
    }

    /// Чем дальше, тем гуще: дом, который пропал, дальше не появится.
    #[test]
    fn farther_is_thicker() {
        for y in [9.0, 15.0, 25.0, 40.0] {
            let all: Vec<f32> = (1..100).map(|k| murk(10.7, k as f32 * 10.0, y, THICK, WORST)).collect();
            assert!(all.windows(2).all(|w| w[1] >= w[0] - 0.02), "{y}: {all:?}");
        }
    }
}
