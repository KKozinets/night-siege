//! Кто отбрасывает видимую тень. Bevy рисует в карту теней всё, что попало в квадрат вокруг взгляда: на дальней ступени это
//! почти весь город, и три четверти его теней ложатся за спину. Здесь остаются те, чья тень может лечь в кадр.
//! Листва режется ещё и по листу: границы видимого уходят в шейдер теней вместо сторон карты, см. `block_depth.wesl`.
use crate::{drown, player::Eye};
use bevy::{
    camera::{primitives::{Aabb, CascadesFrusta}, visibility::{CascadesVisibleEntities, VisibilitySystems}},
    light::{CascadeShadowConfig, SimulationLightSystems},
    math::Vec3A,
    prelude::*,
};

/// Запас, м: листва качается, а край тени размыт.
const SPARE: f32 = 1.5;

/// Грани куска взгляда и рёбра с номерами двух граней при каждом. Углы идут, как в `get_frustum_corners`.
const FACES: [[usize; 3]; 6] = [[0, 1, 2], [4, 5, 6], [0, 1, 5], [3, 2, 6], [1, 2, 6], [0, 3, 7]];
const EDGES: [[usize; 4]; 12] = [[0, 1, 0, 2], [1, 2, 0, 4], [2, 3, 0, 3], [3, 0, 0, 5], [4, 5, 1, 2], [5, 6, 1, 4], [6, 7, 1, 3], [7, 4, 1, 5], [0, 4, 2, 5], [1, 5, 2, 4], [2, 6, 3, 4], [3, 7, 3, 5]];

/// Кусок взгляда, вытянутый навстречу свету: внутри лежит всё, что может его затенить. Плоскости смотрят внутрь.
struct Reach {
    all: Vec<(Vec3A, f32)>,
    /// Из них те, что идут вдоль света, от самой длинной стороны к короткой.
    sides: Vec<(Vec3A, f32)>,
}
impl Reach {
    /// way — куда летит свет.
    fn new(at: [Vec3A; 8], way: Vec3A) -> Self {
        let mid = at.iter().sum::<Vec3A>() / 8.0;
        let inward = |n: Vec3A, p: Vec3A| {
            let n = n.normalize_or_zero();
            let n = if n.dot(mid - p) < 0.0 { -n } else { n };
            (n, -n.dot(p))
        };
        let faces = FACES.map(|[a, b, c]| inward((at[b] - at[a]).cross(at[c] - at[a]), at[a]));
        let keep = faces.map(|(n, _)| n.dot(way) <= 0.0);
        let mut all: Vec<_> = (0..6).filter(|k| keep[*k]).map(|k| faces[k]).collect();
        // Ребро вдоль самого луча плоскости не даёт.
        let mut rims: Vec<_> = EDGES.iter().filter(|e| keep[e[2]] != keep[e[3]]).map(|e| ((at[e[1]] - at[e[0]]).cross(way), at[e[0]])).filter(|r| r.0.length_squared() > 1e-6).collect();
        rims.sort_by(|a, b| b.0.length_squared().total_cmp(&a.0.length_squared()));
        let sides: Vec<_> = rims.into_iter().map(|(n, p)| inward(n, p)).collect();
        all.extend(&sides);
        all.retain(|p| p.0 != Vec3A::ZERO);
        Reach { all, sides }
    }
    fn has(&self, center: Vec3A, half: Vec3A) -> bool {
        self.all.iter().all(|(n, d)| n.dot(center) + n.abs().dot(half) + d + SPARE >= 0.0)
    }
    /// Пять самых длинных сторон для видеокарты: столько в границах вида мест, шестое занято ближней плоскостью, её Bevy убирает сам.
    fn bounds(&self) -> [HalfSpace; 6] {
        let mut out = [HalfSpace::new(Vec4::new(0.0, 1.0, 0.0, 1e9)); 6];
        let free = (0..6).filter(|k| *k != ViewFrustum::NEAR_PLANE_IDX);
        for (k, (n, d)) in free.zip(&self.sides) {
            out[k] = HalfSpace::new(n.extend(d + SPARE));
        }
        out
    }
}

fn prune(eye: Single<(Entity, &GlobalTransform, &Projection, &DistanceFog), With<Eye>>, sky: Res<GlobalAmbientLight>, mut lights: Query<(&GlobalTransform, &DirectionalLight, &CascadeShadowConfig, &mut CascadesVisibleEntities, &mut CascadesFrusta)>, all: Query<(&Aabb, &GlobalTransform)>) {
    let (e, from, lens, fog) = *eye;
    for (light, sun, steps, mut seen, mut frusta) in &mut lights {
        let mut frusta = frusta.frusta.get_mut(&e);
        let Some(seen) = seen.entities.get_mut(&e) else { continue };
        let way = Vec3A::from(light.forward().as_vec3());
        // Рассеянный свет в тех же единицах: 0,46 — столько его отдаёт шершавая поверхность.
        let beam = sun.illuminance / std::f32::consts::PI;
        let dusk = drown::dusk(from.translation().y, fog, beam / (beam + sky.brightness * 0.46).max(1e-3));
        let mut near = steps.minimum_distance;
        for (k, (list, far)) in seen.iter_mut().zip(&steps.bounds).enumerate() {
            // Эта ступень вся в тумане: тени на ней не видно, рисовать их некому.
            if near >= dusk {
                list.entities.clear();
                near = far * (1.0 - steps.overlap_proportion);
                continue;
            }
            let reach = Reach::new(lens.get_frustum_corners(-near, -far.min(dusk)).map(|c| from.affine().transform_point3a(c)), way);
            near = far * (1.0 - steps.overlap_proportion);
            if let Some(f) = frusta.as_mut().and_then(|f| f.get_mut(k)) {
                f.half_spaces = reach.bounds();
            }
            list.entities.retain(|e| {
                let Ok((b, t)) = all.get(*e) else { return true };
                let m = t.affine();
                let half = m.matrix3.x_axis.abs() * b.half_extents.x + m.matrix3.y_axis.abs() * b.half_extents.y + m.matrix3.z_axis.abs() * b.half_extents.z;
                reach.has(m.transform_point3a(b.center), half)
            });
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, prune.after(SimulationLightSystems::CheckLightVisibility).after(VisibilitySystems::CheckVisibility));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    /// Тот, чья тень видна, остаётся всегда, а тот, кто за спиной и светом от взгляда отвёрнут, уходит.
    #[test]
    fn keeps_every_seen_shadow() {
        let lens = PerspectiveProjection { fov: 1.2, aspect_ratio: 2.4, ..default() };
        let mut dropped = 0;
        for k in 0..4000 {
            let r = |n: u32| crate::film::dice(k, n);
            let eye = Transform::from_xyz(0.0, 10.0, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, r(1) * 6.3, r(2) - 0.5, 0.0));
            let way = Vec3A::new(r(3) - 0.5, -0.1 - r(4), r(5) - 0.5).normalize();
            let reach = Reach::new(lens.get_frustum_corners(-20.0, -70.0).map(|c| eye.compute_affine().transform_point3a(c)), way);
            // Точка в кадре и предмет на пути света к ней.
            let deep = 20.0 + 50.0 * r(6);
            let (y, x) = (deep * 0.6_f32.tan() * (r(7) * 2.0 - 1.0), deep * 0.6_f32.tan() * 2.4 * (r(8) * 2.0 - 1.0));
            let seen = eye.compute_affine().transform_point3a(Vec3A::new(x, y, -deep));
            assert!(reach.has(seen - way * r(9) * 200.0, Vec3A::splat(0.1)), "{k}");
            dropped += usize::from(!reach.has(Vec3A::new(r(10) - 0.5, 0.1, r(11) - 0.5) * 300.0, Vec3A::splat(4.0)));
        }
        assert!(dropped > 2000, "{dropped}");
    }
}
