//! Детали, которых не сложить из блоков: вывески и часы приметных зданий, а в войсковой части табличка на заборе,
//! колёса, башня и фары у брошенной техники.
//!
//! Столкновения считаются по блокам под ними, поэтому детали только прикрывают блоки и нигде далеко за них не выходят.
//! Картинка `assets/army.png` набрана шрифтом Oswald, номер на ней тот же, что в `citygen::UNIT`.
//! Вывески в `assets/signs.png` рисует `tools/signs/signs.py`: по строке на здание в порядке `Civic::ALL`.
use crate::{Phase, session::Session};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    mesh::VertexAttributeValues,
    prelude::*,
    render::render_resource::{TextureDescriptor, TextureUsages},
};
use citygen::{Civic, Fitting};
use std::f32::consts::{FRAC_PI_2, PI};

/// Ширина и высота таблички, блоков.
const SIZE: Vec2 = Vec2::new(4.6, 1.15);

/// Высота вывески здания, блоков. Ширина у каждой своя, по надписи.
const TALL: f32 = 1.5;
/// Половина ширины циферблата.
const DIAL: f32 = 2.1;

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
    Board,
}

fn hang(mut commands: Commands, s: Res<Session>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let list = &s.city().fittings;
    if list.is_empty() {
        return;
    }
    let image = Image::from_buffer(include_bytes!("../assets/army.png"), ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).expect("вывеска зашита в программу");
    let (sheet, wide) = boards();
    let plain = |c: Color, rough: f32| StandardMaterial { base_color: c, perceptual_roughness: rough, ..default() };
    let inks = [
        plain(Color::srgb_u8(0x5b, 0x66, 0x44), 0.85),
        plain(Color::srgb_u8(0x2a, 0x29, 0x26), 0.7),
        plain(Color::srgb_u8(0x1c, 0x1b, 0x1a), 0.95),
        plain(Color::srgb_u8(0xb9, 0xba, 0xb0), 0.3),
        StandardMaterial { base_color_texture: Some(images.add(image)), perceptual_roughness: 0.7, ..default() },
        StandardMaterial { base_color_texture: Some(images.add(sheet)), perceptual_roughness: 0.6, ..default() },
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
            Fitting::Board(c) => board(c, &wide),
            Fitting::Clock => clock(),
            // Таблички, вывески магазинов и надписи рисует signs.rs.
            Fitting::Plate(_) | Fitting::Shop(..) | Fitting::Title(..) | Fitting::Scrawl(..) | Fitting::Village(_) => continue,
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

/// Лист вывесок с уменьшенными копиями, чтобы буквы издали не рябили, и какую долю строки занимает доска каждого здания.
fn boards() -> (Image, Vec<f32>) {
    let mut i = Image::from_buffer(include_bytes!("../assets/signs.png"), ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).expect("вывески зашиты в программу");
    let (w, h) = (i.width() as usize, i.height() as usize);
    let mut all = i.data.take().expect("точки вывесок");
    let row = h / Civic::ALL.len();
    let wide = (0..Civic::ALL.len()).map(|r| (0..w).filter(|x| all[(((r * row + row / 2) * w) + x) * 4 + 3] > 0).count() as f32 / w as f32).collect();
    let (mut from, mut size, mut n) = (0, (w, h), 1);
    while n < 5 {
        let half = (size.0 / 2, size.1 / 2);
        for k in 0..half.0 * half.1 {
            let (x, y) = (k % half.0 * 2, k / half.0 * 2);
            let spots = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| from + ((y + b) * size.0 + x + a) * 4);
            // Прозрачное вокруг доски чёрное, в смесь идут только закрашенные точки.
            let ink = spots.iter().filter(|s| all[**s + 3] > 0).count() as u32;
            for c in 0..4 {
                let sum: u32 = spots.iter().filter(|s| all[**s + 3] > 0).map(|s| u32::from(all[s + c])).sum();
                all.push(sum.checked_div(ink).unwrap_or(0) as u8);
            }
        }
        from += size.0 * size.1 * 4;
        (size, n) = (half, n + 1);
    }
    i.data = Some(all);
    i.texture_descriptor = TextureDescriptor { mip_level_count: n, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, ..i.texture_descriptor };
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    (i, wide)
}

/// Вывеска: доска на раме, вырезанная из своей строки листа. Клетка — над серединой доски.
fn board(c: Civic, wide: &[f32]) -> Kit {
    let row = Civic::ALL.iter().position(|k| *k == c).expect("здание есть в списке");
    let rows = Civic::ALL.len() as f32;
    // Строка листа в восемь раз шире своей высоты.
    let size = Vec2::new(wide[row] * TALL * 8.0, TALL);
    let mut face = Mesh::from(Rectangle::from_size(size));
    if let Some(VertexAttributeValues::Float32x2(uv)) = face.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for p in uv {
            *p = [0.5 + (p[0] - 0.5) * wide[row], (row as f32 + p[1]) / rows];
        }
    }
    vec![
        // Короб толще самого широкого карниза (16/64 блока), иначе пояс стены режет буквы.
        (Cuboid::new(size.x + 0.08, size.y + 0.08, 0.3).into(), Ink::Iron, Transform::from_xyz(0.0, 0.0, -0.36)),
        (face, Ink::Board, Transform::from_xyz(0.0, 0.0, -0.2)),
    ]
}

/// Башенные часы. Встали в 02:40, как и сказано в записке дежурной по вокзалу.
fn clock() -> Kit {
    // Отметка или стрелка: от середины на расстоянии a..b под углом turn по часовой стрелке от двенадцати.
    let bar = |(a, b): (f32, f32), thick: f32, turn: f32, z: f32| {
        let t = Transform::from_rotation(Quat::from_rotation_z(-turn));
        Mesh::from(Cuboid::new(thick, b - a, 0.03)).transformed_by(t * Transform::from_xyz(0.0, (a + b) / 2.0, z))
    };
    let mut iron = Mesh::from(Cylinder::new(DIAL, 0.12)).transformed_by(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    let hour = PI / 6.0;
    let marks = (0..12).map(|h| bar((DIAL * if h % 3 == 0 { 0.68 } else { 0.78 }, DIAL * 0.88), if h % 3 == 0 { 0.16 } else { 0.09 }, h as f32 * hour, 0.09));
    let hands = [bar((-0.25, DIAL * 0.5), 0.17, (2.0 + 40.0 / 60.0) * hour, 0.12), bar((-0.35, DIAL * 0.8), 0.11, 8.0 * hour, 0.15)];
    for m in marks.chain(hands) {
        iron.merge(&m).expect("у деталей часов одинаковые вершины");
    }
    let face = Mesh::from(Circle::new(DIAL * 0.94));
    vec![(iron, Ink::Iron, Transform::from_xyz(0.0, 0.5, -0.44)), (face, Ink::Light, Transform::from_xyz(0.0, 0.5, -0.37))]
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

#[cfg(test)]
mod tests {
    use super::*;

    /// У каждого здания есть своя доска, и она помещается на его фасад.
    #[test]
    fn every_civic_building_has_a_board() {
        let (sheet, wide) = boards();
        assert_eq!((sheet.width(), sheet.height() as usize), (1024, 128 * Civic::ALL.len()));
        for (c, w) in Civic::ALL.into_iter().zip(&wide) {
            // Свободная ширина над входом в блоках, как в чертежах зданий.
            let front = match c {
                Civic::Service => 8.0,
                Civic::Grain => 7.5,
                Civic::Office => 13.0,
                _ => 12.0,
            };
            assert!(w * TALL * 8.0 > 2.0 && w * TALL * 8.0 < front, "{}: {}", c.name(), w * TALL * 8.0);
        }
        // Все уменьшенные копии на месте.
        let points: usize = (0..5).map(|m| (1024 >> m) * (sheet.height() as usize >> m) * 4).sum();
        assert_eq!(sheet.data.expect("точки").len(), points);
        assert_eq!(clock().len(), 2);
    }
}
