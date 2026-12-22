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

/// Сетка из брусков.
pub fn model(blocks: &[Block]) -> Mesh {
    let (mut pos, mut normal, mut color, mut index) = (vec![], vec![], vec![], vec![]);
    for b in blocks {
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let u = if n.y == 0.0 { Vec3::Y } else { Vec3::Z };
            let v = n.cross(u);
            let k = pos.len() as u32;
            for (a, c) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                pos.push(b.at + (n * 0.5 + u * a + v * c) * b.size);
                normal.push(n);
                // Низ темнее верха: форма читается и без тени.
                let shade = 0.82 + 0.18 * n.y + 0.1 * a * u.y;
                color.push([b.color[0] * shade, b.color[1] * shade, b.color[2] * shade, 1.0]);
            }
            index.extend([0, 1, 2, 0, 2, 3].map(|i| i + k));
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}
