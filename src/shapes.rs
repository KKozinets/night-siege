//! Простые модели из цветных брусков: тела, руки, оружие. Цвет лежит в вершинах, материал один на всех.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// Брусок: середина, размер, цвет в линейном пространстве.
#[derive(Clone, Copy)]
pub struct Block {
    at: Vec3,
    size: Vec3,
    color: [f32; 3],
}
impl Block {
    pub fn new(at: [f32; 3], size: [f32; 3], color: [f32; 3]) -> Self {
        Block { at: at.into(), size: size.into(), color }
    }
}

/// Грань бруска: углы по кругу, нормаль, краска бруска и она же с тенью по углам.
pub struct Face {
    pub at: [Vec3; 4],
    pub normal: Vec3,
    pub paint: [f32; 3],
    pub color: [[f32; 3]; 4],
}
pub fn faces(blocks: &[Block]) -> impl Iterator<Item = Face> {
    blocks.iter().flat_map(|b| {
        [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].map(|n| {
            let u = if n.y == 0.0 { Vec3::Y } else { Vec3::Z };
            let v = n.cross(u);
            let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
            // Низ темнее верха: форма читается и без тени.
            Face { at: corners.map(|(a, c)| b.at + (n * 0.5 + u * a + v * c) * b.size), normal: n, paint: b.color, color: corners.map(|(a, _)| b.color.map(|x| x * (0.82 + 0.18 * n.y + 0.1 * a * u.y))) }
        })
    })
}

/// Сетка из брусков.
pub fn model(blocks: &[Block]) -> Mesh {
    let (mut pos, mut normal, mut color, mut index) = (vec![], vec![], vec![], vec![]);
    for f in faces(blocks) {
        let k = pos.len() as u32;
        pos.extend(f.at);
        normal.extend([f.normal; 4]);
        color.extend(f.color.map(|c| [c[0], c[1], c[2], 1.0]));
        index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}
