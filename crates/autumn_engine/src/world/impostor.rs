//! Startup-only orthographic baking of our own procedural meshes into crossed impostors.
use crate::terrain::Geometry;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
const SIDE: usize = 256;

pub fn bake(wood: &Mesh, canopy: &Mesh) -> (Mesh, Image, Image) {
    let height = [wood, canopy]
        .into_iter()
        .filter_map(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
        .filter_map(|a| {
            if let VertexAttributeValues::Float32x3(p) = a {
                Some(p)
            } else {
                None
            }
        })
        .flatten()
        .map(|p| p[1])
        .fold(13.5_f32, f32::max)
        + 0.5;
    let mut pixels = vec![0u8; SIDE * SIDE * 2 * 4];
    let mut normal_pixels = vec![128u8; SIDE * SIDE * 2 * 4];
    let mut depth = vec![f32::NEG_INFINITY; SIDE * SIDE * 2];
    for view in 0..2 {
        for mesh in [wood, canopy] {
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                continue;
            };
            let Some(VertexAttributeValues::Float32x3(normals)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                continue;
            };
            let Some(Indices::U32(indices)) = mesh.indices() else {
                continue;
            };
            for triangle in indices.as_chunks::<3>().0 {
                let p: Vec<Vec3> = triangle
                    .iter()
                    .map(|i| {
                        let p = Vec3::from(positions[*i as usize]);
                        let (horizontal, depth) = if view == 0 { (p.x, p.z) } else { (p.z, -p.x) };
                        Vec3::new(
                            (horizontal / 14.0 + 0.5) * SIDE as f32,
                            (1.0 - (p.y + 0.5) / height) * SIDE as f32,
                            depth,
                        )
                    })
                    .collect();
                let a = p[0].truncate();
                let b = p[1].truncate();
                let c = p[2].truncate();
                let area = (b - a).perp_dot(c - a);
                if area.abs() < 0.0001 {
                    continue;
                }
                let min = a.min(b).min(c).floor().max(Vec2::ZERO).as_uvec2();
                let max = a
                    .max(b)
                    .max(c)
                    .ceil()
                    .min(Vec2::splat((SIDE - 1) as f32))
                    .as_uvec2();
                let color = Vec4::from(colors[triangle[0] as usize]);
                let rgb = [color.x, color.y, color.z]
                    .map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
                for y in min.y..=max.y {
                    for x in min.x..=max.x {
                        let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let u = (b - at).perp_dot(c - at) / area;
                        let v = (c - at).perp_dot(a - at) / area;
                        let w = 1.0 - u - v;
                        if u < 0.0 || v < 0.0 || w < 0.0 {
                            continue;
                        }
                        let d = u * p[0].z + v * p[1].z + w * p[2].z;
                        let pixel = y as usize * SIDE * 2 + view * SIDE + x as usize;
                        if d > depth[pixel] {
                            depth[pixel] = d;
                            let normal = (Vec3::from(normals[triangle[0] as usize]) * u
                                + Vec3::from(normals[triangle[1] as usize]) * v
                                + Vec3::from(normals[triangle[2] as usize]) * w)
                                .normalize_or_zero();
                            let axis = if view == 0 { Vec3::X } else { Vec3::Z };
                            let mapped = Vec3::new(
                                normal.dot(axis),
                                -normal.y,
                                normal.dot(axis.cross(Vec3::Y)),
                            );
                            let mapped = if mapped.z < 0. { -mapped } else { mapped };
                            normal_pixels[pixel * 4..pixel * 4 + 4].copy_from_slice(&[
                                (mapped.x * 127. + 128.) as u8,
                                (mapped.y * 127. + 128.) as u8,
                                (mapped.z * 127. + 128.) as u8,
                                255,
                            ]);
                            pixels[pixel * 4..pixel * 4 + 4]
                                .copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                        }
                    }
                }
            }
        }
    }
    let image = Image::new(
        Extent3d {
            width: (SIDE * 2) as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let mut g = Geometry::default();
    for view in 0..2 {
        let axis = if view == 0 { Vec3::X } else { Vec3::Z };
        let n = axis.cross(Vec3::Y);
        let base = g.positions.len() as u32;
        for (x, y, u, v) in [
            (-7.0, -0.5, 0.0, 1.0),
            (7.0, -0.5, 1.0, 1.0),
            (-7.0, height - 0.5, 0.0, 0.0),
            (7.0, height - 0.5, 1.0, 0.0),
        ] {
            g.vertex(
                axis * x + Vec3::Y * y,
                n,
                Vec4::ONE,
                Vec2::new((u + view as f32) * 0.5, v),
                Vec2::ZERO,
            );
        }
        g.triangle(base, base + 1, base + 2);
        g.triangle(base + 1, base + 3, base + 2);
    }
    let normal_image = Image::new(
        Extent3d {
            width: (SIDE * 2) as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        normal_pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    let mut mesh = g.mesh();
    mesh.generate_tangents().expect("impostor tangent frame");
    (mesh, image, normal_image)
}
