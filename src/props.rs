//! Вещи на земле: по модели на каждый предмет, узнаваемой с двух шагов.
use crate::{
    Phase,
    session::Session,
    shapes::{Block, model},
};
use bevy::prelude::*;
use sim::{ALL_ITEMS, Item};

/// Дальше вещь не разглядеть.
const FAR: f32 = 60.0;

#[derive(Resource)]
struct Goods {
    /// По номеру предмета.
    all: Vec<Handle<Mesh>>,
    look: Handle<StandardMaterial>,
}
#[derive(Component)]
struct Lying;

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
        Item::Knife => vec![b([-0.09, 0.0, 0.0], [0.12, 0.025, 0.035], WOOD), b([0.07, 0.005, 0.0], [0.2, 0.01, 0.04], STEEL)],
        Item::Axe => vec![b([0.0; 3], [0.6, 0.035, 0.035], WOOD), b([0.26, 0.0, 0.05], [0.09, 0.03, 0.18], STEEL)],
        Item::Pistol => vec![b([0.0; 3], [0.2, 0.03, 0.04], DARK), b([-0.07, 0.0, 0.06], [0.045, 0.028, 0.1], [0.07, 0.05, 0.04])],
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
        Item::Vest => vec![b([0.0; 3], [0.4, 0.06, 0.4], CLOTH), b([-0.1, 0.06, 0.06], [0.12, 0.05, 0.16], DARK), b([0.1, 0.06, 0.06], [0.12, 0.05, 0.16], DARK)],
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Goods {
        all: ALL_ITEMS.iter().map(|i| meshes.add(model(&shape(*i)))).collect(),
        look: mats.add(StandardMaterial { perceptual_roughness: 0.8, reflectance: 0.3, ..default() }),
    });
}

/// Вещи лежат неподвижно, поэтому заново раскладываем их, только когда список изменился.
fn lay(mut commands: Commands, s: Res<Session>, g: Res<Goods>, mut shown: Local<Vec<(Item, [f32; 3])>>, old: Query<Entity, With<Lying>>) {
    let v = s.now();
    let me = Vec3::from(v.people[s.me()].p);
    let near: Vec<_> = v.drops.iter().filter(|d| Vec3::from(d.1).distance_squared(me) < FAR * FAR).copied().collect();
    if *shown == near {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    for (k, (i, p)) in near.iter().enumerate() {
        // Вещи, выпавшие в одну точку, раскладываем по кругу.
        let same = near[..k].iter().filter(|o| o.1 == *p).count() as f32;
        let turn = same * 2.4 + *i as usize as f32;
        let r = 0.17 * same.sqrt();
        let at = Vec3::from(*p) + Vec3::new((same * 2.4).cos() * r, 0.005, (same * 2.4).sin() * r);
        commands.spawn((Lying, Mesh3d(g.all[*i as usize].clone()), MeshMaterial3d(g.look.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn))));
    }
    *shown = near;
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, lay.run_if(in_state(Phase::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// У каждой вещи своя модель: не пустая, стоит на земле и не больше метра.
    #[test]
    fn every_item_has_model() {
        for i in ALL_ITEMS {
            let m = model(&shape(i));
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let (lo, hi) = p.iter().fold((9.0f32, -9.0f32), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            assert!(lo.abs() < 0.01 && hi > 0.0 && hi < 0.6, "{i:?}: {lo} {hi}");
            assert!(p.iter().all(|p| p[0].abs() < 0.5 && p[2].abs() < 0.5), "{i:?}");
        }
    }
}
