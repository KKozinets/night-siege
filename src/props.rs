//! Вещи на земле: по модели на каждый предмет, узнаваемой с двух шагов.
use crate::{
    Phase,
    arms::weapon,
    bodies::sky_at,
    look::{ModelMaterial, ModelSkin, tag},
    session::Session,
    shapes::{Block, model},
};
use bevy::prelude::*;
use sim::{ALL_ITEMS, Item};
use std::f32::consts::FRAC_PI_2;

/// Дальше вещь не разглядеть.
const FAR: f32 = 60.0;

#[derive(Resource)]
struct Goods {
    /// По номеру предмета.
    all: Vec<Handle<Mesh>>,
    wire: Handle<Mesh>,
    arrow: Handle<Mesh>,
    look: Handle<ModelMaterial>,
}
#[derive(Component)]
struct Lying;
/// Брошенное и выпущенное, по месту в списке.
#[derive(Component)]
struct Airborne;

type C = [f32; 3];
const STEEL: C = [0.33, 0.34, 0.36];
const DARK: C = [0.03, 0.03, 0.035];
const WOOD: C = [0.26, 0.15, 0.07];
const WHITE: C = [0.62, 0.61, 0.57];
const RED: C = [0.42, 0.04, 0.03];
const BLUE: C = [0.08, 0.16, 0.34];
const GREEN: C = [0.09, 0.15, 0.06];
const CLOTH: C = [0.12, 0.13, 0.08];
const PAPER: C = [0.42, 0.33, 0.20];
const PALE: C = [0.38, 0.26, 0.13];
const GREY: C = [0.09, 0.093, 0.1];

/// Модель предмета, оружия тоже.
pub fn blocks(i: Item) -> Vec<Block> {
    weapon(i).unwrap_or_else(|| shape(i))
}
/// Бруски предмета, низ на нуле.
fn shape(i: Item) -> Vec<Block> {
    let b = |at: C, size: C, c: C| Block::new([at[0], at[1] + size[1] / 2.0, at[2]], size, c);
    // Бутылка с тем, что в ней: корпус, горлышко, пробка.
    let bottle = |c: C| vec![b([0.0, 0.0, 0.0], [0.09, 0.21, 0.09], c), b([0.0, 0.08, 0.0], [0.094, 0.07, 0.094], WHITE), b([0.0, 0.21, 0.0], [0.035, 0.05, 0.035], c), b([0.0, 0.26, 0.0], [0.04, 0.02, 0.04], BLUE)];
    // Коробка с полосой на крышке.
    let pack = |size: C, c: C, mark: C| vec![b([0.0; 3], size, c), b([0.0, size[1], 0.0], [size[0] * 0.8, 0.004, size[2] * 0.3], mark)];
    match i {
        Item::Can => vec![b([0.0; 3], [0.1, 0.12, 0.1], STEEL), b([0.0, 0.02, 0.0], [0.106, 0.08, 0.106], RED)],
        Item::Water => bottle([0.12, 0.26, 0.42]),
        Item::RawWater => bottle([0.16, 0.18, 0.08]),
        Item::Bottle => bottle([0.24, 0.30, 0.30]),
        Item::Bandage => vec![b([0.0; 3], [0.1, 0.08, 0.08], WHITE), b([0.09, 0.0, 0.0], [0.1, 0.01, 0.08], WHITE)],
        Item::Medkit => vec![b([0.0; 3], [0.3, 0.12, 0.22], WHITE), b([0.0, 0.12, 0.0], [0.14, 0.005, 0.045], RED), b([0.0, 0.12, 0.0], [0.045, 0.006, 0.14], RED), b([0.0, 0.05, 0.11], [0.1, 0.03, 0.03], DARK)],
        Item::Boards => vec![b([0.0; 3], [0.9, 0.035, 0.15], WOOD), b([0.03, 0.035, 0.03], [0.85, 0.035, 0.15], [0.33, 0.2, 0.1])],
        Item::Ammo => pack([0.12, 0.05, 0.08], PAPER, RED),
        Item::Key => vec![b([0.0; 3], [0.05, 0.012, 0.03], DARK), b([0.05, 0.0, 0.0], [0.06, 0.006, 0.012], STEEL)],
        Item::Battery => vec![b([0.0; 3], [0.32, 0.2, 0.18], DARK), b([-0.1, 0.2, 0.0], [0.03, 0.03, 0.03], RED), b([0.1, 0.2, 0.0], [0.03, 0.03, 0.03], BLUE)],
        Item::Fuel => vec![b([0.0; 3], [0.34, 0.4, 0.16], RED), b([0.0, 0.4, 0.0], [0.2, 0.05, 0.04], RED), b([-0.14, 0.4, 0.0], [0.05, 0.06, 0.05], DARK)],
        Item::Pick => vec![b([0.0; 3], [0.13, 0.006, 0.01], STEEL), b([0.06, 0.0, 0.01], [0.01, 0.006, 0.02], STEEL), b([0.0, 0.0, 0.03], [0.12, 0.006, 0.01], STEEL)],
        Item::Grain => vec![b([0.0; 3], [0.14, 0.2, 0.08], PAPER), b([0.0, 0.06, 0.0], [0.142, 0.07, 0.082], GREEN)],
        Item::Rusk => vec![b([0.0; 3], [0.2, 0.1, 0.12], [0.40, 0.22, 0.09]), b([0.0, 0.02, 0.0], [0.202, 0.04, 0.122], WHITE)],
        Item::Bread => vec![b([0.0; 3], [0.24, 0.1, 0.11], [0.30, 0.15, 0.05]), b([0.0, 0.1, 0.0], [0.2, 0.02, 0.08], [0.40, 0.22, 0.09])],
        Item::Sausage => vec![b([0.0; 3], [0.26, 0.055, 0.055], [0.34, 0.09, 0.07]), b([0.14, 0.015, 0.0], [0.02, 0.025, 0.025], WHITE)],
        Item::Burner => vec![b([0.0; 3], [0.12, 0.14, 0.12], BLUE), b([0.0, 0.14, 0.0], [0.05, 0.05, 0.05], STEEL), b([0.0, 0.19, 0.0], [0.16, 0.012, 0.02], STEEL), b([0.0, 0.19, 0.0], [0.02, 0.012, 0.16], STEEL)],
        Item::Tablets => pack([0.1, 0.025, 0.06], WHITE, BLUE),
        Item::Antibiotic => pack([0.11, 0.03, 0.06], WHITE, RED),
        Item::Painkiller => pack([0.11, 0.03, 0.06], WHITE, GREEN),
        Item::Charcoal => pack([0.11, 0.03, 0.06], WHITE, DARK),
        Item::Tourniquet => vec![b([0.0; 3], [0.18, 0.03, 0.05], [0.45, 0.22, 0.05]), b([0.0, 0.03, 0.0], [0.1, 0.02, 0.05], [0.45, 0.22, 0.05]), b([0.0, 0.05, 0.0], [0.1, 0.012, 0.012], DARK)],
        Item::Splint => vec![b([0.0, 0.0, -0.04], [0.45, 0.02, 0.05], WOOD), b([0.0, 0.0, 0.04], [0.45, 0.02, 0.05], WOOD), b([-0.12, 0.0, 0.0], [0.04, 0.03, 0.15], WHITE), b([0.12, 0.0, 0.0], [0.04, 0.03, 0.15], WHITE)],
        Item::Jacket => vec![b([0.0; 3], [0.5, 0.07, 0.42], BLUE), b([-0.32, 0.0, 0.06], [0.16, 0.05, 0.34], BLUE), b([0.32, 0.0, 0.06], [0.16, 0.05, 0.34], BLUE), b([0.0, 0.07, 0.0], [0.02, 0.006, 0.4], STEEL)],
        Item::SleepBag => vec![b([0.0; 3], [0.46, 0.2, 0.2], GREEN), b([-0.12, -0.003, 0.0], [0.03, 0.206, 0.206], DARK), b([0.12, -0.003, 0.0], [0.03, 0.206, 0.206], DARK)],
        Item::Backpack => vec![b([0.0; 3], [0.34, 0.44, 0.2], CLOTH), b([0.0, 0.05, 0.12], [0.24, 0.18, 0.07], [0.10, 0.11, 0.065]), b([0.0, 0.44, 0.0], [0.3, 0.04, 0.18], DARK)],
        Item::Arrow => (0..3).flat_map(|k| { let z = k as f32 * 0.03 - 0.03; [b([0.0, 0.0, z], [0.62, 0.01, 0.01], PALE), b([-0.27, 0.0, z], [0.08, 0.025, 0.012], RED), b([0.32, 0.0, z], [0.03, 0.014, 0.014], STEEL)] }).collect(),
        Item::Bolt => (0..3).flat_map(|k| { let z = k as f32 * 0.03 - 0.03; [b([0.0, 0.0, z], [0.34, 0.012, 0.012], DARK), b([-0.13, 0.0, z], [0.06, 0.028, 0.012], WHITE), b([0.18, 0.0, z], [0.03, 0.016, 0.016], STEEL)] }).collect(),
        Item::Ammo45 => pack([0.12, 0.05, 0.08], PAPER, DARK),
        Item::Buck => pack([0.13, 0.07, 0.1], RED, STEEL),
        Item::Slug => pack([0.13, 0.07, 0.1], BLUE, STEEL),
        Item::Ammo545 => pack([0.14, 0.04, 0.09], GREEN, PAPER),
        Item::Ammo762 => pack([0.16, 0.05, 0.09], GREEN, WHITE),
        Item::Silencer => vec![b([0.0; 3], [0.18, 0.036, 0.036], DARK), b([0.095, 0.006, 0.0], [0.012, 0.024, 0.024], STEEL)],
        Item::Stone => vec![b([0.0; 3], [0.11, 0.07, 0.09], GREY), b([0.02, 0.01, 0.01], [0.08, 0.08, 0.1], [0.24, 0.23, 0.21])],
        Item::Firecracker => (0..5).map(|k| b([k as f32 * 0.024 - 0.05, 0.0, 0.0], [0.018, 0.018, 0.09], RED)).chain([b([0.0, 0.018, 0.04], [0.12, 0.004, 0.004], WHITE)]).collect(),
        Item::Molotov => {
            let mut v = bottle([0.30, 0.16, 0.04]);
            v.push(b([0.02, 0.25, 0.0], [0.05, 0.09, 0.03], WHITE));
            v
        }
        Item::Grenade => vec![b([0.0; 3], [0.075, 0.1, 0.075], GREEN), b([0.0, 0.1, 0.0], [0.035, 0.03, 0.035], STEEL), b([0.035, 0.05, 0.0], [0.012, 0.08, 0.02], STEEL)],
        // Свёрнутая: граната и моток проволоки.
        Item::Tripwire => vec![b([-0.06, 0.0, 0.0], [0.07, 0.1, 0.07], GREEN), b([-0.06, 0.1, 0.0], [0.03, 0.03, 0.03], STEEL), b([0.07, 0.0, 0.0], [0.12, 0.03, 0.12], STEEL), b([0.07, 0.03, 0.0], [0.05, 0.005, 0.05], DARK)],
        Item::Snare => {
            let mut v = vec![b([0.0; 3], [0.4, 0.012, 0.04], GREY), b([0.0; 3], [0.12, 0.02, 0.12], STEEL)];
            for s in [-1.0, 1.0] {
                v.push(b([0.0, 0.0, s * 0.15], [0.3, 0.025, 0.02], GREY));
                v.extend((0..6).map(|k| b([k as f32 * 0.05 - 0.125, 0.025, s * 0.15], [0.015, 0.035, 0.012], STEEL)));
            }
            v
        }
        Item::Charge => vec![b([-0.05, 0.0, 0.0], [0.22, 0.08, 0.14], PAPER), b([-0.05, 0.08, 0.0], [0.05, 0.02, 0.145], DARK), b([-0.02, 0.08, 0.03], [0.05, 0.025, 0.05], GREY), b([-0.01, 0.105, 0.03], [0.012, 0.01, 0.012], RED), b([0.14, 0.0, 0.0], [0.05, 0.025, 0.1], DARK), b([0.14, 0.025, -0.02], [0.02, 0.01, 0.02], RED)],
        Item::Alarm => vec![b([0.0, 0.015, 0.0], [0.13, 0.13, 0.05], RED), b([0.0, 0.03, 0.026], [0.095, 0.095, 0.004], WHITE), b([0.0, 0.075, 0.029], [0.006, 0.04, 0.004], DARK), b([0.015, 0.075, 0.029], [0.03, 0.006, 0.004], DARK), b([-0.04, 0.145, 0.0], [0.05, 0.03, 0.04], STEEL), b([0.04, 0.145, 0.0], [0.05, 0.03, 0.04], STEEL), b([-0.045, 0.0, 0.0], [0.015, 0.02, 0.03], DARK), b([0.045, 0.0, 0.0], [0.015, 0.02, 0.03], DARK)],
        Item::Boombox => vec![b([0.0; 3], [0.52, 0.24, 0.13], GREY), b([-0.16, 0.04, 0.066], [0.15, 0.15, 0.006], DARK), b([0.16, 0.04, 0.066], [0.15, 0.15, 0.006], DARK), b([0.0, 0.05, 0.066], [0.13, 0.07, 0.006], STEEL), b([0.0, 0.16, 0.066], [0.13, 0.03, 0.006], RED), b([0.0, 0.29, 0.0], [0.4, 0.02, 0.025], DARK), b([-0.19, 0.24, 0.0], [0.02, 0.06, 0.025], DARK), b([0.19, 0.24, 0.0], [0.02, 0.06, 0.025], DARK)],
        Item::GasTank => vec![b([0.0; 3], [0.28, 0.46, 0.28], RED), b([0.0, 0.46, 0.0], [0.2, 0.05, 0.2], RED), b([0.0, 0.51, 0.0], [0.06, 0.05, 0.06], STEEL), b([0.0, 0.2, 0.0], [0.284, 0.05, 0.284], WHITE)],
        Item::Magneto => vec![b([0.0; 3], [0.22, 0.2, 0.3], STEEL), b([0.0, 0.06, 0.17], [0.14, 0.14, 0.06], DARK), b([0.0, 0.2, 0.0], [0.1, 0.08, 0.12], DARK), b([0.12, 0.12, 0.0], [0.04, 0.05, 0.2], RED)],
        Item::Siren => vec![b([0.0; 3], [0.1, 0.14, 0.06], WHITE), b([0.0, 0.05, 0.031], [0.05, 0.05, 0.004], DARK), b([0.0, 0.14, 0.0], [0.05, 0.03, 0.05], RED)],
        Item::Vest => vec![b([0.0; 3], [0.4, 0.06, 0.4], CLOTH), b([-0.1, 0.06, 0.06], [0.12, 0.05, 0.16], DARK), b([0.1, 0.06, 0.06], [0.12, 0.05, 0.16], DARK)],
        // Моток с дыркой: четыре стороны кольца и отклеенный край.
        Item::Tape => vec![b([-0.045, 0.0, 0.0], [0.03, 0.05, 0.12], PALE), b([0.045, 0.0, 0.0], [0.03, 0.05, 0.12], PALE), b([0.0, 0.0, -0.045], [0.06, 0.05, 0.03], PALE), b([0.0, 0.0, 0.045], [0.06, 0.05, 0.03], PALE), b([0.085, 0.0, 0.055], [0.05, 0.048, 0.004], WHITE)],
        // Бухта: витки, перехваченные посередине.
        Item::Rope => {
            let mut v: Vec<Block> = (0..4).flat_map(|k| { let (y, s) = (k as f32 * 0.03, if k % 2 == 0 { 0.0 } else { 0.012 }); [b([0.0, y, -0.10 - s], [0.36, 0.028, 0.035], PAPER), b([0.0, y, 0.10 + s], [0.36, 0.028, 0.035], PAPER), b([-0.17 - s, y, 0.0], [0.035, 0.028, 0.2], PALE), b([0.17 + s, y, 0.0], [0.035, 0.028, 0.2], PALE)] }).collect();
            v.push(b([0.0, 0.0, 0.0], [0.05, 0.13, 0.27], PALE));
            v
        }
        // Оружие рисует `arms`.
        _ => vec![],
    }
}

/// Растяжка на месте: граната у колышка и проволока поперёк прохода.
fn stretched() -> Vec<Block> {
    let b = Block::new;
    vec![b([-0.55, 0.12, 0.0], [0.03, 0.24, 0.03], WOOD), b([0.55, 0.12, 0.0], [0.03, 0.24, 0.03], WOOD), b([0.0, 0.18, 0.0], [1.1, 0.005, 0.005], STEEL), b([-0.5, 0.15, 0.0], [0.07, 0.1, 0.07], GREEN), b([-0.5, 0.215, 0.0], [0.03, 0.03, 0.03], STEEL)]
}
/// Стрела в полёте и на тетиве, наконечник на −Z.
pub fn flying() -> Vec<Block> {
    let b = Block::new;
    vec![b([0.0; 3], [0.012, 0.012, 0.62], PALE), b([0.0, 0.0, 0.27], [0.004, 0.05, 0.08], RED), b([0.0, 0.0, 0.27], [0.05, 0.004, 0.08], RED), b([0.0, 0.0, -0.32], [0.018, 0.018, 0.04], STEEL)]
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skin: Res<ModelSkin>) {
    commands.insert_resource(Goods {
        all: ALL_ITEMS.iter().map(|i| meshes.add(model(&blocks(*i)))).collect(),
        wire: meshes.add(model(&stretched())),
        arrow: meshes.add(model(&flying())),
        look: skin.0.clone(),
    });
}

/// Вещи лежат неподвижно, поэтому заново раскладываем их, только когда список изменился.
fn lay(mut commands: Commands, s: Res<Session>, g: Res<Goods>, mut shown: Local<Vec<(bool, Item, [f32; 3])>>, old: Query<Entity, With<Lying>>) {
    let v = s.now();
    let me = Vec3::from(v.people[s.me()].p);
    let near: Vec<_> = v.drops.iter().map(|d| (false, d.0, d.1)).chain(v.traps.iter().map(|t| (true, t.0, t.1))).filter(|d| Vec3::from(d.2).distance_squared(me) < FAR * FAR).collect();
    if *shown == near {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    for (k, (set, i, p)) in near.iter().enumerate() {
        // Вещи, выпавшие в одну точку, раскладываем по кругу.
        let same = near[..k].iter().filter(|o| o.2 == *p).count() as f32;
        let turn = same * 2.4 + *i as usize as f32;
        let r = 0.17 * same.sqrt();
        let at = Vec3::from(*p) + Vec3::new((same * 2.4).cos() * r, 0.005 + s.rise(*p), (same * 2.4).sin() * r);
        let mesh = if *set && *i == Item::Tripwire { &g.wire } else { &g.all[*i as usize] };
        // Оружие ложится на бок.
        let (lie, up) = if weapon(*i).is_some() { (Quat::from_rotation_z(FRAC_PI_2), 0.03) } else { (Quat::IDENTITY, 0.0) };
        commands.spawn((Lying, Mesh3d(mesh.clone()), MeshMaterial3d(g.look.clone()), tag(sky_at(&s, at), 0.0, 0), Transform::from_translation(at + Vec3::Y * up).with_rotation(Quat::from_rotation_y(turn) * lie)));
    }
    *shown = near;
}

/// Стрелы, бутылки, камни, гранаты.
fn fly(mut commands: Commands, s: Res<Session>, g: Res<Goods>, mut all: Query<(Entity, &mut Transform, &mut Mesh3d), With<Airborne>>) {
    let v = s.now();
    let place = |f: &crate::session::Flyer| {
        let (p, u) = (Vec3::from(f.p), Vec3::from(f.v));
        let arrow = matches!(f.item, Item::Arrow | Item::Bolt);
        let turn = match u.try_normalize() {
            Some(d) if arrow => Quat::from_rotation_arc(Vec3::NEG_Z, d),
            Some(_) => Quat::from_rotation_y(p.x) * Quat::from_rotation_x(v.time * 13.0),
            None => Quat::IDENTITY,
        };
        let mesh = if arrow { &g.arrow } else { &g.all[f.item as usize] };
        (Transform::from_translation(p).with_rotation(turn), mesh)
    };
    let mut old = all.iter_mut();
    for f in &v.flying {
        let (at, mesh) = place(f);
        match old.next() {
            Some((_, mut t, mut m)) => {
                *t = at;
                if m.0 != *mesh {
                    m.0 = mesh.clone();
                }
            }
            None => {
                commands.spawn((Airborne, Mesh3d(mesh.clone()), MeshMaterial3d(g.look.clone()), tag(sky_at(&s, f.p.into()), 0.0, 0), at));
            }
        }
    }
    old.for_each(|o| commands.entity(o.0).despawn());
}

fn clear(mut commands: Commands, all: Query<Entity, Or<(With<Lying>, With<Airborne>)>>) {
    all.iter().for_each(|e| commands.entity(e).despawn());
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(OnExit(Phase::Play), clear).add_systems(Update, (lay, fly).run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// У каждой вещи своя модель: не пустая, стоит на земле и не больше метра.
    #[test]
    fn every_item_has_model() {
        for i in ALL_ITEMS {
            if weapon(i).is_some() {
                continue;
            }
            let m = model(&shape(i));
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let (lo, hi) = p.iter().fold((9.0f32, -9.0f32), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            assert!(lo.abs() < 0.01 && hi > 0.0 && hi < 0.6, "{i:?}: {lo} {hi}");
            assert!(p.iter().all(|p| p[0].abs() < 0.5 && p[2].abs() < 0.5), "{i:?}");
        }
    }
}
