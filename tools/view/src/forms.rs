//! Простые тела Bevy, из которых собраны детали в `src/fittings.rs`: столько, сколько нужно для снимка.
use std::f32::consts::TAU;
type V3 = [f32; 3];

#[derive(Clone, Copy)]
pub struct Vec2 { pub x: f32, pub y: f32 }
impl Vec2 { pub const fn new(x: f32, y: f32) -> Self { Self { x, y } } }
impl std::ops::Sub<f32> for Vec2 { type Output = Self; fn sub(self, v: f32) -> Self { Self::new(self.x - v, self.y - v) } }

/// Поворот: куда переходят оси.
#[derive(Clone, Copy)]
pub struct Quat([V3; 3]);
impl Quat {
    pub fn from_rotation_x(a: f32) -> Self { let (s, c) = a.sin_cos(); Self([[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]) }
    pub fn from_rotation_y(a: f32) -> Self { let (s, c) = a.sin_cos(); Self([[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]]) }
    pub fn from_rotation_z(a: f32) -> Self { let (s, c) = a.sin_cos(); Self([[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]) }
    pub fn turn(&self, v: V3) -> V3 { std::array::from_fn(|i| (0..3).map(|k| self.0[k][i] * v[k]).sum()) }
}
#[derive(Clone, Copy)]
pub struct Transform(V3, Quat);
impl Transform {
    pub fn from_xyz(x: f32, y: f32, z: f32) -> Self { Self([x, y, z], Quat::from_rotation_x(0.0)) }
    pub fn from_rotation(q: Quat) -> Self { Self([0.0; 3], q) }
    pub fn with_rotation(self, q: Quat) -> Self { Self(self.0, q) }
    pub fn go(&self, v: V3) -> V3 { let v = self.1.turn(v); std::array::from_fn(|i| v[i] + self.0[i]) }
}

/// Четырёхугольники лицом против часовой стрелки.
pub struct Mesh(pub Vec<[V3; 4]>);

pub struct Cuboid(V3);
impl Cuboid { pub fn new(x: f32, y: f32, z: f32) -> Self { Self([x / 2.0, y / 2.0, z / 2.0]) } }
impl From<Cuboid> for Mesh {
    fn from(c: Cuboid) -> Self {
        let mut out = vec![];
        for a in 0..3 { for s in [-1.0, 1.0] {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let mut q = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|k: [f32; 2]| { let mut p = [0.0; 3]; p[a] = s * c.0[a]; p[u] = k[0] * c.0[u]; p[v] = k[1] * c.0[v]; p });
            if s < 0.0 { q.reverse() }
            out.push(q);
        } }
        Self(out)
    }
}
pub struct Rectangle(Vec2);
impl Rectangle { pub fn from_size(v: Vec2) -> Self { Self(v) } }
impl From<Rectangle> for Mesh {
    fn from(r: Rectangle) -> Self { let (x, y) = (r.0.x / 2.0, r.0.y / 2.0); Self(vec![[[-x, -y, 0.0], [x, -y, 0.0], [x, y, 0.0], [-x, y, 0.0]]]) }
}
pub struct ConicalFrustum { pub radius_top: f32, pub radius_bottom: f32, pub height: f32 }
impl From<ConicalFrustum> for Mesh {
    fn from(c: ConicalFrustum) -> Self {
        let n = 24;
        let at = |k: usize, r: f32, y: f32| { let (s, q) = (k as f32 / n as f32 * TAU).sin_cos(); [q * r, y, -s * r] };
        let h = c.height / 2.0;
        Self((0..n).flat_map(|k| [
            [at(k, c.radius_bottom, -h), at(k + 1, c.radius_bottom, -h), at(k + 1, c.radius_top, h), at(k, c.radius_top, h)],
            [[0.0, h, 0.0], at(k, c.radius_top, h), at(k + 1, c.radius_top, h), [0.0, h, 0.0]],
            [[0.0, -h, 0.0], at(k + 1, c.radius_bottom, -h), at(k, c.radius_bottom, -h), [0.0, -h, 0.0]],
        ]).collect())
    }
}
pub struct Cylinder(f32, f32);
impl Cylinder { pub fn new(r: f32, h: f32) -> Self { Self(r, h) } }
impl From<Cylinder> for Mesh { fn from(c: Cylinder) -> Self { ConicalFrustum { radius_top: c.0, radius_bottom: c.0, height: c.1 }.into() } }
pub struct Triangle2d([Vec2; 3]);
impl Triangle2d { pub fn new(a: Vec2, b: Vec2, c: Vec2) -> Self { Self([a, b, c]) } }
pub struct Extrusion<T>(T, f32);
impl<T> Extrusion<T> { pub fn new(t: T, d: f32) -> Self { Self(t, d) } }
impl From<Extrusion<Triangle2d>> for Mesh {
    fn from(e: Extrusion<Triangle2d>) -> Self {
        let mut t = e.0.0;
        if (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y) < 0.0 { t.swap(1, 2) }
        let at = |i: usize, z: f32| [t[i % 3].x, t[i % 3].y, z];
        let h = e.1 / 2.0;
        let mut out: Vec<[V3; 4]> = (0..3).map(|i| [at(i + 1, h), at(i, h), at(i, -h), at(i + 1, -h)].map(|v| v)).map(|q| [q[1], q[2], q[3], q[0]]).collect();
        out.push([at(0, h), at(1, h), at(2, h), at(2, h)]);
        out.push([at(0, -h), at(2, -h), at(1, -h), at(1, -h)]);
        Self(out)
    }
}
