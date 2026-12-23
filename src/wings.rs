//! Самолёт финальной сцены: корпус и винт отдельными сетками. Нос смотрит на −Z, начало — на земле между колёсами.
use crate::shapes::{Block, Ink, Solid, Stuff, solid};
use bevy::prelude::*;

/// Где ступица винта.
pub const HUB: Vec3 = Vec3::new(0.0, 2.05, -4.42);

const GREEN: Ink = Ink::new([0.105, 0.125, 0.070], Stuff::Paint);
const BELLY: Ink = Ink::new([0.20, 0.27, 0.31], Stuff::Paint);
const DARK: Ink = Ink::new([0.030, 0.032, 0.030], Stuff::Paint);
const STEEL: Ink = Ink::new([0.30, 0.30, 0.29], Stuff::Steel);
const TIRE: Ink = Ink::new([0.018, 0.018, 0.018], Stuff::Rubber);
const PANE: Ink = Ink::new([0.05, 0.065, 0.075], Stuff::Paint).rough(0.12);

pub fn hull() -> Solid {
    let mut b = vec![];
    let mut add = |at: [f32; 3], size: [f32; 3], ink: Ink| b.push(Block::new(at, size, ink));
    // Салон: пол, потолок, правый борт, левый борт с проёмом двери.
    add([0.0, 1.10, 0.6], [1.70, 0.16, 6.6], BELLY);
    add([0.0, 3.06, 0.6], [1.62, 0.12, 6.6], GREEN);
    add([0.83, 2.1, 0.6], [0.08, 1.9, 6.6], GREEN);
    add([-0.83, 2.1, -0.95], [0.08, 1.9, 3.5], GREEN);
    add([-0.83, 2.1, 3.2], [0.08, 1.9, 1.4], GREEN);
    add([-0.83, 2.95, 1.65], [0.08, 0.2, 1.75], GREEN);
    // Изнутри борта тёмные, со шпангоутами.
    add([0.77, 2.1, 0.6], [0.03, 1.8, 6.4], DARK);
    for k in 0..7 {
        add([0.74, 2.1, -2.2 + k as f32 * 0.95], [0.05, 1.8, 0.06], STEEL.dim(0.4));
    }
    add([0.0, 2.1, 3.92], [1.6, 1.9, 0.08], GREEN);
    add([0.0, 2.1, -2.62], [1.6, 1.9, 0.08], DARK);
    // Иллюминаторы.
    for k in 0..4 {
        add([0.875, 2.35, -1.6 + k as f32 * 1.05], [0.02, 0.42, 0.42], PANE);
        if k != 3 {
            add([-0.875, 2.35, -1.6 + k as f32 * 0.95], [0.02, 0.42, 0.42], PANE);
        }
    }
    // Кабина с выпуклыми стёклами.
    add([0.0, 2.62, -2.75], [1.72, 0.95, 0.7], PANE);
    add([0.0, 3.12, -2.6], [1.62, 0.12, 0.95], GREEN);
    for x in [-0.86, -0.3, 0.3, 0.86] {
        add([x, 2.62, -3.1], [0.05, 0.95, 0.05], GREEN);
    }
    add([0.0, 1.62, -2.85], [1.6, 1.1, 0.9], GREEN);
    let mut b: Vec<Block> = b;
    // Мотор: капот бочкой, воздухозаборник, выхлоп.
    b.push(Block::new([0.0, 2.05, -3.68], [1.62, 1.62, 1.1], GREEN).tube(2));
    b.push(Block::new([0.0, 2.05, -4.24], [1.36, 1.36, 0.06], DARK).tube(2));
    b.push(Block::new([0.0, 2.05, -4.34], [0.42, 0.42, 0.24], STEEL).tube(2));
    b.push(Block::new([0.0, 1.22, -3.5], [0.5, 0.34, 1.1], GREEN));
    b.push(Block::new([0.72, 1.35, -3.0], [0.2, 0.2, 0.9], STEEL.dim(0.4)).tube(2));
    // Хвост сужается.
    b.push(Block::new([0.0, 2.30, 5.6], [1.05, 1.45, 3.5], GREEN).tip(0, -0.09).bevel(0.2));
    b.push(Block::new([0.0, 2.55, 7.4], [0.5, 0.85, 1.4], GREEN).tip(0, -0.10).bevel(0.1));
    b.push(Block::new([0.0, 3.75, 7.3], [0.12, 2.5, 1.5], GREEN).tip(0, -0.16));
    b.push(Block::new([0.0, 2.95, 7.35], [6.4, 0.12, 1.45], GREEN));
    for s in [-1.0f32, 1.0] {
        b.push(Block::new([s * 1.5, 2.2, 7.3], [2.4, 0.05, 0.05], STEEL).tip(2, s * 0.62));
        // Крылья: верхнее больше нижнего, между ними стойка и расчалки.
        b.push(Block::new([s * 4.75, 3.42, -1.05], [8.9, 0.22, 2.4], GREEN).tip(2, s * 0.03).bevel(0.09));
        b.push(Block::new([s * 4.0, 1.32, -0.55], [6.4, 0.18, 1.9], GREEN).tip(2, s * 0.045).bevel(0.08));
        b.push(Block::new([s * 6.1, 2.42, -0.85], [0.09, 2.2, 0.42], GREEN));
        for z in [-1.5f32, -0.1] {
            b.push(Block::new([s * 3.5, 2.38, z], [5.7, 0.02, 0.03], STEEL).tip(2, s * 0.33));
            b.push(Block::new([s * 3.5, 2.38, z], [5.7, 0.02, 0.03], STEEL).tip(2, -s * 0.33));
        }
        // Колёса на подкосах.
        b.push(Block::new([s * 1.65, 0.42, -0.95], [0.26, 0.84, 0.84], TIRE).tube(0));
        b.push(Block::new([s * 1.65, 0.42, -0.95], [0.30, 0.36, 0.36], STEEL).tube(0));
        b.push(Block::new([s * 1.15, 0.82, -0.95], [1.25, 0.12, 0.14], GREEN).tip(2, -s * 0.72));
        b.push(Block::new([s * 1.15, 0.80, -0.45], [1.25, 0.08, 0.08], GREEN).tip(2, -s * 0.72));
    }
    b.push(Block::new([0.0, 1.55, 7.55], [0.16, 0.42, 0.42], TIRE).tube(0));
    b.push(Block::new([0.0, 1.85, 7.4], [0.08, 0.6, 0.08], STEEL).tip(0, 0.3));
    solid(&b)
}

/// Лопасти. Начало — ступица, ось — Z.
pub fn prop() -> Solid {
    let mut b = vec![Block::new([0.0, 0.0, -0.05], [0.3, 0.3, 0.34], STEEL).tube(2)];
    for k in 0..4 {
        let q = Quat::from_rotation_z(k as f32 * std::f32::consts::FRAC_PI_2);
        let mut blade = Block::new((q * Vec3::new(0.0, 0.92, 0.0)).to_array(), [0.24, 1.75, 0.05], DARK);
        blade = blade.tip(1, 0.45).turn(q);
        b.push(blade);
        let mut end = Block::new((q * Vec3::new(0.0, 1.74, 0.0)).to_array(), [0.23, 0.16, 0.052], Ink::new([0.50, 0.33, 0.03], Stuff::Paint));
        end = end.tip(1, 0.45).turn(q);
        b.push(end);
    }
    solid(&b)
}
