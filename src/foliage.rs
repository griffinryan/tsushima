use crate::{
    terrain::{self, Geometry, random},
    wind::WindBuffer,
};
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{render_resource::AsBindGroup, storage::ShaderBuffer},
    shader::ShaderRef,
};

pub type FoliageMaterial = ExtendedMaterial<StandardMaterial, Vegetation>;
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Vegetation {
    #[storage(100, read_only)]
    pub wind: Handle<ShaderBuffer>,
    #[storage(101, read_only)]
    pub instances: Handle<ShaderBuffer>,
    // x: kind (grass, canopy, wood, detached leaf); y: LOD; z: reserved; w: reserved
    #[uniform(102)]
    pub settings: Vec4,
    #[uniform(103)]
    pub counts: Vec4,
    #[uniform(104)]
    pub fades: Vec4,
    #[uniform(105)]
    pub range: Vec4,
    #[storage(106, read_only)]
    pub weather: Handle<ShaderBuffer>,
    #[texture(107)]
    #[sampler(108)]
    pub cloud_shadows: Handle<Image>,
    #[storage(109, read_only)]
    pub sky_visibility: Handle<ShaderBuffer>,
    #[storage(112, read_only)]
    pub sky_irradiance: Handle<ShaderBuffer>,
}
impl MaterialExtension for Vegetation {
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        if key
            .mesh_key
            .contains(bevy::pbr::MeshPipelineKey::UNCLIPPED_DEPTH_ORTHO)
        {
            descriptor
                .vertex
                .shader_defs
                .push("FOLIAGE_SHADOW_PASS".into());
        }
        Ok(())
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/weather_surface.wgsl".into()
    }
    fn vertex_shader() -> ShaderRef {
        "shaders/vegetation.wgsl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/vegetation.wgsl".into()
    }
}
#[derive(Resource)]
pub struct FoliageAssets {
    pub grass_meshes: [Handle<Mesh>; 3],
    pub bark: Handle<FoliageMaterial>,
    pub canopy: Handle<FoliageMaterial>,
    pub tree_meshes: Vec<[Handle<Mesh>; 3]>,
    pub trunk_meshes: Vec<Handle<Mesh>>,
    pub impostor_materials: Vec<Handle<FoliageMaterial>>,
}
pub const GRASS_COUNTS: [usize; 3] = [8192, 2048, 512];
pub const GRASS_FADES: [f32; 4] = [24.0, 40.0, 65.0, 85.0];
pub const GRASS_RANGE: [f32; 2] = [135.0, 160.0];
pub const PATCH: f32 = 16.0;

pub fn material(
    weather: &crate::weather_render::WeatherGpu,
    wind: Handle<ShaderBuffer>,
    instances: Handle<ShaderBuffer>,
    kind: f32,
    lod: f32,
) -> FoliageMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.9,
            reflectance: 0.15,
            diffuse_transmission: if kind == 2.0 { 0.0 } else { 0.35 },
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: Vegetation {
            weather: weather.buffer.clone(),
            cloud_shadows: weather.shadows.clone(),
            sky_visibility: weather.visibility.clone(),
            sky_irradiance: weather.irradiance.clone(),
            wind,
            instances,
            settings: Vec4::new(kind, lod, 0.0, 0.0),
            counts: Vec4::new(GRASS_COUNTS[1] as f32, GRASS_COUNTS[2] as f32, 0.0, 0.0),
            fades: Vec4::from_array(GRASS_FADES),
            range: Vec4::new(GRASS_RANGE[0], GRASS_RANGE[1], 0.0, 0.0),
        },
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FoliageMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    wind: Res<WindBuffer>,
    weather: Res<crate::weather_render::WeatherGpu>,
    mut images: ResMut<Assets<Image>>,
    quality: Res<crate::quality::QualitySettings>,
) {
    let dummy = buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 3]));
    let bark = materials.add(material(&weather, wind.0.clone(), dummy.clone(), 2.0, 0.0));
    let canopy = materials.add(material(&weather, wind.0.clone(), dummy.clone(), 1.0, 0.0));
    let grass_meshes = std::array::from_fn(|lod| {
        meshes.add(grass_template(
            quality.grass_counts[lod],
            quality.grass_segments[lod],
        ))
    });
    let mut tree_meshes = Vec::new();
    let mut trunk_meshes = Vec::new();
    let mut impostor_materials = Vec::new();
    for variant in 0..8 {
        let (trunk, near) = tree(variant, 0);
        let (impostor, image, normals) = crate::impostor::bake(&trunk, &near);
        let mut mat = material(&weather, wind.0.clone(), dummy.clone(), 1.0, 2.0);
        mat.base.base_color_texture = Some(images.add(image));
        mat.base.normal_map_texture = Some(images.add(normals));
        mat.base.alpha_mode = AlphaMode::Mask(0.4);
        impostor_materials.push(materials.add(mat));
        trunk_meshes.push(meshes.add(trunk));
        tree_meshes.push([
            meshes.add(near),
            meshes.add(tree(variant, 1).1),
            meshes.add(impostor),
        ]);
    }
    commands.insert_resource(FoliageAssets {
        grass_meshes,
        bark,
        canopy,
        tree_meshes,
        trunk_meshes,
        impostor_materials,
    });
}

pub fn grass_template(count: usize, segments: u32) -> Mesh {
    let mut g = Geometry::default();
    for blade in 0..count {
        let start = g.positions.len() as u32;
        for j in 0..=segments {
            for side in [-1.0, 1.0] {
                let t = j as f32 / segments as f32;
                g.vertex(
                    Vec3::new(side, t, 0.0),
                    Vec3::Y,
                    Vec4::ONE,
                    Vec2::new((side + 1.0) * 0.5, t),
                    Vec2::new(blade as f32, 0.0),
                );
            }
        }
        for j in 0..segments {
            let i = start + j * 2;
            g.triangle(i, i + 2, i + 1);
            g.triangle(i + 1, i + 2, i + 3);
        }
    }
    g.mesh()
}

pub fn grass_data(x: i32, z: i32) -> Vec<Vec4> {
    let seed = terrain::tile_seed(x, z);
    let mut data = Vec::with_capacity(GRASS_COUNTS[0] * 3);
    for i in 0..GRASS_COUNTS[0] as u32 {
        // Each prefix of 512 blades covers all cells; higher LODs add independent layers.
        let cell = (i.wrapping_mul(149) + (seed & 511)) & 511;
        let rx = ((cell % 32) as f32 + random(seed, i * 5)) * (PATCH / 32.0);
        let rz = ((cell / 32) as f32 + random(seed, i * 5 + 1)) * (PATCH / 16.0);
        let wx = x as f32 * PATCH + rx;
        let wz = z as f32 * PATCH + rz;
        let clump = crate::wind::noise(Vec2::new(wx, wz) * 0.18);
        let path_clear = (wx - 300.).abs() < 120.
            && (wz + 250.).abs() < 120.
            && (wx - woodland_path(wz)).abs() < 2.;
        let h = if path_clear {
            0.
        } else {
            0.65 + random(seed, i * 5 + 2) * 0.55 + clump * 0.25
        };
        let angle = clump * 4.0 + random(seed, i * 5 + 3) * 1.8;
        let tint = terrain::meadow_color(wx, wz) * 1.65;
        data.extend([
            Vec4::new(rx, terrain::height(wx, wz), rz, h),
            Vec4::new(
                angle.cos(),
                angle.sin(),
                0.025 + random(seed, i * 5 + 4) * 0.02,
                random(seed, i + 811),
            ),
            Vec4::new(tint.x, tint.y, tint.z, 1.0),
        ]);
    }
    data
}

pub fn leaf(
    g: &mut Geometry,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    color: Vec4,
    flex: f32,
    id: f32,
) {
    // A geometric lobed silhouette, avoiding transparent rectangular leaf cards.
    let shape = [
        Vec2::new(0.0, -0.8),
        Vec2::new(-0.35, -0.2),
        Vec2::new(-1.0, 0.05),
        Vec2::new(-0.48, 0.40),
        Vec2::new(-0.55, 0.82),
        Vec2::new(-0.16, 0.65),
        Vec2::new(0.0, 1.15),
        Vec2::new(0.16, 0.65),
        Vec2::new(0.55, 0.82),
        Vec2::new(0.48, 0.4),
        Vec2::new(1.0, 0.05),
        Vec2::new(0.35, -0.2),
    ];
    let n = right.cross(up).normalize_or_zero();
    let base = g.vertex(
        center + n * 0.025,
        n,
        color,
        Vec2::splat(0.5),
        Vec2::new(id, flex),
    );
    for p in shape {
        g.vertex(
            center + right * p.x + up * p.y,
            n,
            color,
            Vec2::new(p.x, p.y),
            Vec2::new(id, flex),
        );
    }
    for i in 0..12 {
        g.triangle(base, base + 1 + i, base + 1 + (i + 1) % 12);
    }
}
fn branch(g: &mut Geometry, a: Vec3, b: Vec3, r0: f32, r1: f32, id: f32) {
    let axis = (b - a).normalize();
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let start = g.positions.len() as u32;
    for (p, r) in [(a, r0), (b, r1)] {
        for j in 0..7 {
            let angle = j as f32 / 7.0 * std::f32::consts::TAU;
            let n = u * angle.cos() + v * angle.sin();
            let tint = 0.7 + 0.25 * angle.cos();
            g.vertex(
                p + n * r,
                n,
                Vec4::new(0.12, 0.075, 0.042, 1.0) * Vec4::new(tint, tint, tint, 1.0),
                Vec2::new(id, a.y),
                Vec2::ZERO,
            );
        }
    }
    for j in 0..7 {
        let a = start + j;
        let b = start + (j + 1) % 7;
        g.triangle(a, b, a + 7);
        g.triangle(b, b + 7, a + 7);
    }
}
fn tree(variant: u32, lod: usize) -> (Mesh, Mesh) {
    let seed = terrain::hash(variant + 872);
    let mut wood = Geometry::default();
    let mut leaves = Geometry::default();
    let tall = if variant >= 6 { 1.9 } else { 1.0 };
    let trunk_top = Vec3::new(0.6, 7.0 * tall, 0.3);
    branch(&mut wood, Vec3::ZERO, trunk_top, 0.42, 0.10, 0.0);
    let palette = if variant >= 6 {
        Vec4::new(0.11, 0.28, 0.055, 1.0)
    } else if variant == 0 {
        Vec4::new(0.56, 0.065, 0.025, 1.0)
    } else if variant == 1 {
        Vec4::new(0.28, 0.34, 0.045, 1.0)
    } else {
        Vec4::new(0.63, 0.29 + variant as f32 * 0.025, 0.035, 1.0)
    };
    for b in 0..12u32 {
        let angle = b as f32 * 2.399 + variant as f32;
        let start = Vec3::new(0.25, (3.0 + b as f32 * 0.30) * tall, 0.1);
        let end = Vec3::new(
            angle.cos() * 3.6 * tall.sqrt(),
            (6.0 + random(seed, b) * 3.8) * tall,
            angle.sin() * 3.6 * tall.sqrt(),
        );
        branch(&mut wood, start, end, 0.15, 0.025, b as f32 + 1.0);
        let count = [150, 44, 9][lod];
        for j in 0..count {
            let i = b * 1000 + j;
            let az = random(seed, i + 97) * std::f32::consts::TAU;
            let y = random(seed, i + 321) * 2.0 - 1.0;
            let radius = (1.0 - y * y).sqrt();
            let p = end
                + Vec3::new(az.cos() * radius * 2.1, y * 1.6, az.sin() * radius * 2.1)
                    * (0.4 + random(seed, i + 4) * 0.6);
            let tilt = Quat::from_euler(
                EulerRot::YXZ,
                az,
                random(seed, i + 57) * 2.3,
                random(seed, i + 88),
            );
            let scale = [0.24, 0.46, 0.95][lod] * (0.65 + random(seed, i + 3) * 0.65);
            let c = palette
                * Vec4::new(
                    0.7 + random(seed, i + 19) * 0.45,
                    0.7 + random(seed, i + 19) * 0.45,
                    0.8,
                    1.0,
                );
            let first = leaves.positions.len();
            leaf(
                &mut leaves,
                p,
                tilt * Vec3::X * scale,
                tilt * Vec3::Y * scale,
                c,
                1.0,
                i as f32,
            );
            for uv in &mut leaves.uv[first..] {
                *uv = [b as f32 + 1.0, start.y];
            }
        }
    }
    (wood.mesh(), leaves.mesh())
}

#[derive(Clone, Copy)]
pub struct TreePlacement {
    pub position: Vec3,
    pub scale: f32,
    pub rotation: f32,
    pub variant: usize,
}
pub fn tree_placements() -> Vec<TreePlacement> {
    let mut trees = vec![
        TreePlacement {
            position: Vec3::new(18.0, terrain::height(18.0, -22.0), -22.0),
            scale: 1.3,
            rotation: 0.0,
            variant: 0,
        },
        TreePlacement {
            position: Vec3::new(-24.0, terrain::height(-24.0, -45.0), -45.0),
            scale: 1.1,
            rotation: 1.0,
            variant: 3,
        },
    ];
    for z in -22..22 {
        for x in -22..22 {
            let seed = terrain::tile_seed(x, z);
            let wx = x as f32 * 46.0 + random(seed, 0) * 38.0;
            let wz = z as f32 * 46.0 + random(seed, 1) * 38.0;
            if wx.abs() > 980.0 || wz.abs() > 980.0 || Vec2::new(wx, wz).length() < 55.0 {
                continue;
            }
            let grove = (wx * 0.012).sin() * (wz * 0.017 + 0.4).cos();
            if grove > 0.28 || random(seed, 2) > 0.975 {
                trees.push(TreePlacement {
                    position: Vec3::new(wx, terrain::height(wx, wz), wz),
                    scale: 0.85 + random(seed, 3) * 0.75,
                    rotation: random(seed, 4) * std::f32::consts::TAU,
                    variant: (terrain::hash(seed) % 6) as usize,
                });
            }
        }
    }
    trees.retain(|t| (t.position.x - 300.).abs() > 120. || (t.position.z + 250.).abs() > 120.);
    for z in 0..14 {
        for x in 0..14 {
            let seed = terrain::tile_seed(x + 100, z + 100);
            let wx = 188. + x as f32 * 17. + random(seed, 1) * 9.;
            let wz = -362. + z as f32 * 17. + random(seed, 2) * 9.;
            let delta = Vec2::new(wx - 300., wz + 250.);
            if delta.length() < 14. || (wx - woodland_path(wz)).abs() < 4. {
                continue;
            }
            trees.push(TreePlacement {
                position: Vec3::new(wx, terrain::height(wx, wz), wz),
                scale: 0.90 + random(seed, 3) * 0.30,
                rotation: random(seed, 4) * std::f32::consts::TAU,
                variant: if random(seed, 5) < 0.85 {
                    6 + (seed % 2) as usize
                } else {
                    1
                },
            });
        }
    }
    trees
}
pub fn woodland_path(z: f32) -> f32 {
    300. + ((z + 250.) * 0.035).sin() * 12.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impostors_have_a_nonempty_cutout_silhouette() {
        let (wood, canopy) = tree(0, 0);
        let (_, image, _) = crate::impostor::bake(&wood, &canopy);
        let data = image.data.unwrap();
        let visible = data.as_chunks::<4>().0.iter().filter(|p| p[3] != 0).count();
        let ratio = visible as f32 / (data.len() / 4) as f32;
        assert!(
            (0.03..0.80).contains(&ratio),
            "invalid cutout coverage: {ratio}"
        );
    }
    #[test]
    fn grass_roots_stay_on_terrain() {
        let d = grass_data(-3, 5);
        for b in d.as_chunks::<3>().0 {
            assert!((b[0].y - terrain::height(-48.0 + b[0].x, 80.0 + b[0].z)).abs() < 0.0001);
        }
    }
    #[test]
    fn trees_inside_world() {
        assert!(
            tree_placements()
                .iter()
                .all(|t| t.position.x.abs() < 1000.0 && t.position.z.abs() < 1000.0)
        );
    }
    #[test]
    fn grass_lod_prefixes_cover_every_cell() {
        let data = grass_data(-2, 3);
        assert_eq!(data, grass_data(-2, 3));
        for count in GRASS_COUNTS {
            let mut cells = [0; 512];
            for blade in data.as_chunks::<3>().0.iter().take(count) {
                let x = (blade[0].x / (PATCH / 32.0)).floor() as usize;
                let z = (blade[0].z / (PATCH / 16.0)).floor() as usize;
                cells[z * 32 + x] += 1;
            }
            assert!(cells.iter().all(|n| *n == count / 512));
        }
    }
    #[test]
    fn branch_metadata_matches_wood_and_canopy() {
        use bevy::mesh::VertexAttributeValues;
        let (wood, canopy) = tree(0, 0);
        for mesh in [&wood, &canopy] {
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("missing branch data")
            };
            for value in uv {
                if value[0] > 0.0 {
                    assert!((value[1] - (3.0 + (value[0] - 1.0) * 0.30)).abs() < 0.0001);
                }
            }
        }
    }
}
