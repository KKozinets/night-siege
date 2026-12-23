//! Детали войсковой части, которых не сложить из блоков: табличка с названием на заборе, колёса, башня и фары у брошенной техники.
//!
//! Столкновения считаются по блокам под ними, поэтому детали только прикрывают блоки и нигде далеко за них не выходят.
//! Картинка `assets/army.png` набрана шрифтом Oswald, номер на ней тот же, что в `citygen::UNIT`.
use crate::{Phase, session::Session};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};
use citygen::Fitting;
use std::f32::consts::{FRAC_PI_2, PI};

/// Ширина и высота таблички, блоков.
const SIZE: Vec2 = Vec2::new(4.6, 1.15);

#[derive(Component)]
struct Part;

/// Краски деталей.
#[derive(Clone, Copy)]
enum Ink {
    Olive,
    Iron,
    Tire,
    Light,
    Sign,
}

fn hang(mut commands: Commands, s: Res<Session>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let list = &s.city().fittings;
    if list.is_empty() {
        return;
    }
    let image = Image::from_buffer(include_bytes!("../assets/army.png"), ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).expect("вывеска зашита в программу");
    let plain = |c: Color, rough: f32| StandardMaterial { base_color: c, perceptual_roughness: rough, ..default() };
    let inks = [
        plain(Color::srgb_u8(0x5b, 0x66, 0x44), 0.85),
        plain(Color::srgb_u8(0x2a, 0x29, 0x26), 0.7),
        plain(Color::srgb_u8(0x1c, 0x1b, 0x1a), 0.95),
        plain(Color::srgb_u8(0xb9, 0xba, 0xb0), 0.3),
        StandardMaterial { base_color_texture: Some(images.add(image)), perceptual_roughness: 0.7, ..default() },
    ]
    .map(|m| mats.add(m));
    for &(what, at, face) in list {
        // Своё начало у каждой вещи: середина клетки у земли, +Z смотрит туда же, куда лицо. Стороны как у зданий: 0 север, 1 юг, 2 запад, 3 восток.
        let turn = Quat::from_rotation_y([PI, 0.0, -FRAC_PI_2, FRAC_PI_2][face as usize]);
        let base = Transform::from_xyz(at[0] as f32 + 0.5, at[1] as f32, at[2] as f32 + 0.5).with_rotation(turn);
        for (mesh, ink, t) in match what {
            Fitting::Sign => sign(),
            Fitting::Btr => btr(),
            Fitting::Truck => truck(),
            // Незавершённое: вывески и часы новых зданий ещё не нарисованы.
            Fitting::Board(_) | Fitting::Clock => vec![],
        } {
            commands.spawn((Part, Mesh3d(meshes.add(mesh)), MeshMaterial3d(inks[ink as usize].clone()), base * t));
        }
    }
}

type Kit = Vec<(Mesh, Ink, Transform)>;

fn sign() -> Kit {
    vec![
        (Cuboid::new(SIZE.x, SIZE.y, 0.05).into(), Ink::Iron, Transform::from_xyz(0.0, 1.05, -0.42)),
        (Rectangle::from_size(SIZE - 0.04).into(), Ink::Sign, Transform::from_xyz(0.0, 1.05, -0.39)),
    ]
}

/// Колесо сбоку: шина и диск.
fn wheel(k: &mut Kit, side: f32, z: f32) {
    let across = Quat::from_rotation_z(FRAC_PI_2);
    k.push((Cylinder::new(0.47, 0.2).into(), Ink::Tire, Transform::from_xyz(side * 1.5, 0.47, z).with_rotation(across)));
    k.push((Cylinder::new(0.24, 0.23).into(), Ink::Olive, Transform::from_xyz(side * 1.5, 0.47, z).with_rotation(across)));
    k.push((Cylinder::new(0.08, 0.27).into(), Ink::Iron, Transform::from_xyz(side * 1.5, 0.47, z).with_rotation(across)));
}
/// Фары: на высоте y, на z вперёд от начала.
fn lights(k: &mut Kit, y: f32, z: f32) {
    for x in [-1.1, 1.1] {
        let ahead = Quat::from_rotation_x(FRAC_PI_2);
        k.push((Cylinder::new(0.17, 0.08).into(), Ink::Iron, Transform::from_xyz(x, y, z).with_rotation(ahead)));
        k.push((Cylinder::new(0.13, 0.1).into(), Ink::Light, Transform::from_xyz(x, y, z).with_rotation(ahead)));
    }
}

/// Корпус из блоков 3 на 7: нос скошен, башня круглая, со стволом.
fn btr() -> Kit {
    let mut k = vec![];
    for side in [-1.0, 1.0] {
        [-1.0, -2.0, -4.0, -5.0].iter().for_each(|z| wheel(&mut k, side, *z));
    }
    lights(&mut k, 0.75, 0.52);
    // Лобовой лист над первой ступенью корпуса. Треугольник лежит в плоскости Z-Y, вытянут поперёк.
    let wedge = Extrusion::new(Triangle2d::new(Vec2::new(-0.5, 1.0), Vec2::new(0.5, 1.0), Vec2::new(0.5, 2.0)), 3.0);
    k.push((wedge.into(), Ink::Olive, Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2))));
    k.push((ConicalFrustum { radius_top: 0.74, radius_bottom: 1.0, height: 1.04 }.into(), Ink::Olive, Transform::from_xyz(0.0, 2.52, -3.0)));
    k.push((Cylinder::new(0.07, 1.9).into(), Ink::Iron, Transform::from_xyz(0.0, 2.6, -1.5).with_rotation(Quat::from_rotation_x(FRAC_PI_2))));
    for x in [-0.65, 0.65] {
        k.push((Cylinder::new(0.33, 0.06).into(), Ink::Olive, Transform::from_xyz(x, 2.03, -1.3)));
        k.push((Cylinder::new(0.33, 0.06).into(), Ink::Olive, Transform::from_xyz(x, 2.03, -5.0)));
    }
    k
}

/// Грузовик из блоков 3 на 8: колёса, решётка, бампер.
fn truck() -> Kit {
    let mut k = vec![];
    for side in [-1.0, 1.0] {
        [-1.0, -5.0, -6.0].iter().for_each(|z| wheel(&mut k, side, *z));
    }
    lights(&mut k, 0.68, 0.52);
    k.push((Cuboid::new(1.5, 0.45, 0.05).into(), Ink::Iron, Transform::from_xyz(0.0, 0.68, 0.51)));
    k.push((Cuboid::new(3.06, 0.2, 0.18).into(), Ink::Iron, Transform::from_xyz(0.0, 0.3, 0.55)));
    k
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Phase::Play), hang).add_systems(OnExit(Phase::Play), |mut commands: Commands, all: Query<Entity, With<Part>>| all.iter().for_each(|e| commands.entity(e).despawn()));
}
