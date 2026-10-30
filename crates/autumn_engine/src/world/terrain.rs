use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

pub const WORLD_HALF: f32 = 1000.0;
pub const TILE: f32 = 64.0;
pub const SEED: u32 = 0x51a7_2026;

pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
pub fn random(seed: u32, index: u32) -> f32 {
    (hash(seed ^ index.wrapping_mul(0x9e3779b9)) >> 8) as f32 / 16777216.0
}
pub fn tile_seed(x: i32, z: i32) -> u32 {
    hash((x as u32).wrapping_mul(73856093) ^ (z as u32).wrapping_mul(19349663) ^ SEED)
}
// Keep this analytic heightfield identical to terrain_height in wind.wgsl.
pub fn height(x: f32, z: f32) -> f32 {
    12.0 * (x * 0.008 + 0.4).sin() * (z * 0.006).cos()
        + 5.0 * (z * 0.018 + x * 0.009).sin()
        + 1.8 * (x * 0.041).sin() * (z * 0.037).sin()
        + 0.22 * (x * 0.19 + z * 0.13).sin()
}
pub fn normal(x: f32, z: f32) -> Vec3 {
    Vec3::new(
        height(x - 0.25, z) - height(x + 0.25, z),
        0.5,
        height(x, z - 0.25) - height(x, z + 0.25),
    )
    .normalize()
}
pub fn meadow_color(x: f32, z: f32) -> Vec4 {
    if (x - 300.).abs() < 120.
        && (z + 250.).abs() < 120.
        && (x - crate::foliage::woodland_path(z)).abs() < 2.
    {
        return Vec4::new(0.22, 0.19, 0.13, 1.);
    }
    let patch = ((x * 0.026).sin() * (z * 0.033 + 0.7).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
    Vec4::new(0.105, 0.155, 0.035, 1.0).lerp(Vec4::new(0.30, 0.25, 0.075, 1.0), patch)
}

#[derive(Default)]
pub struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uv: Vec<[f32; 2]>,
    pub data: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}
impl Geometry {
    pub fn vertex(&mut self, p: Vec3, n: Vec3, color: Vec4, uv: Vec2, data: Vec2) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.colors.push(color.to_array());
        self.uv.push(uv.to_array());
        self.data.push(data.to_array());
        i
    }
    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }
    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.data)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub fn terrain_mesh(origin: Vec2, size: Vec2, resolution: u32, offset: f32) -> Mesh {
    let mut g = Geometry::default();
    for z in 0..=resolution {
        for x in 0..=resolution {
            let p = origin + size * Vec2::new(x as f32, z as f32) / resolution as f32;
            g.vertex(
                Vec3::new(p.x, height(p.x, p.y) + offset, p.y),
                normal(p.x, p.y),
                meadow_color(p.x, p.y),
                p * 0.1,
                Vec2::ZERO,
            );
        }
    }
    let stride = resolution + 1;
    for z in 0..resolution {
        for x in 0..resolution {
            let a = z * stride + x;
            g.triangle(a, a + stride, a + 1);
            g.triangle(a + 1, a + stride, a + stride + 1);
        }
    }
    // Overlapping vertical skirts hide the junction with the always-resident coarse terrain.
    for edge in 0..4 {
        for j in 0..resolution {
            let (a, b) = match edge {
                0 => (j, j + 1),
                1 => (resolution * stride + j, resolution * stride + j + 1),
                2 => (j * stride, (j + 1) * stride),
                _ => (j * stride + resolution, (j + 1) * stride + resolution),
            };
            let pa = Vec3::from(g.positions[a as usize]);
            let pb = Vec3::from(g.positions[b as usize]);
            let c = g.vertex(
                pa - Vec3::Y * 1.5,
                Vec3::Y,
                meadow_color(pa.x, pa.z),
                Vec2::ZERO,
                Vec2::ZERO,
            );
            let d = g.vertex(
                pb - Vec3::Y * 1.5,
                Vec3::Y,
                meadow_color(pb.x, pb.z),
                Vec2::ZERO,
                Vec2::ZERO,
            );
            g.triangle(a, c, b);
            g.triangle(b, c, d);
        }
    }
    g.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_finite() {
        for i in -100..100 {
            let x = i as f32 * 10.0;
            assert!(height(x, x).is_finite());
            assert_eq!(random(SEED, i as u32), random(SEED, i as u32));
            assert!((0.0..1.0).contains(&random(SEED, i as u32)));
        }
    }
    #[test]
    fn shared_edges_are_identical() {
        let a = terrain_mesh(Vec2::ZERO, Vec2::splat(64.0), 32, 0.0);
        let b = terrain_mesh(Vec2::new(64.0, 0.0), Vec2::splat(64.0), 32, 0.0);
        let bevy::mesh::VertexAttributeValues::Float32x3(ap) =
            a.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
        else {
            panic!()
        };
        let bevy::mesh::VertexAttributeValues::Float32x3(bp) =
            b.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
        else {
            panic!()
        };
        for z in 0..33 {
            assert_eq!(ap[z * 33 + 32], bp[z * 33]);
        }
    }
}
