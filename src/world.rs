use crate::{
    camera::Explorer,
    foliage::{self, FoliageAssets, FoliageMaterial, PATCH, TreePlacement},
    terrain::{self, TILE, WORLD_HALF},
    wind::WindBuffer,
};
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, VisibilityRange},
    },
    light::NotShadowCaster,
    prelude::*,
    render::storage::ShaderBuffer,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::collections::{HashMap, HashSet};

#[derive(Resource)]
pub struct TerrainMaterial(pub Handle<crate::weather::SurfaceMaterial>);
#[derive(Resource)]
pub struct Trees(pub Vec<TreePlacement>);
#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
enum Key {
    Terrain(i32, i32),
    Grass(i32, i32),
}
enum Built {
    Terrain(Box<Mesh>, Option<Vec<Vec4>>),
    Grass(Vec<Vec4>),
}
struct Resident {
    entity: Entity,
    lod: usize,
    casts_shadow: bool,
}
#[derive(Resource, Default)]
pub struct Streaming {
    loaded: HashMap<Key, Resident>,
    pending: HashMap<Key, Task<Built>>,
    ready: HashMap<Key, Built>,
    desired: HashSet<Key>,
    residency_anchor: Option<(Vec2, usize)>,
    pub upload_bytes_this_frame: usize,
    pub completed: u64,
    pub peak_resident: usize,
    pub quality: usize,
    pub probe_data: Vec<Vec4>,
    probe_slots: HashMap<Key, usize>,
    pub probe_clock: f32,
    pub probe_generation: u32,
    pub uploads_this_frame: usize,
    pub stream_ms: f32,
}
impl Streaming {
    pub fn probes_ready(&self) -> bool {
        self.pending.is_empty()
            && self.ready.is_empty()
            && self
                .probe_slots
                .values()
                .all(|slot| self.probe_clock - self.probe_data[1 + slot].w >= 0.5)
    }
    pub fn counts(&self) -> (usize, usize) {
        (self.loaded.len(), self.pending.len() + self.ready.len())
    }
}
fn key_center(k: Key) -> Vec2 {
    match k {
        Key::Terrain(x, z) => Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * TILE,
        Key::Grass(x, z) => Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * PATCH,
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<crate::weather::SurfaceMaterial>>,
    weather: Res<crate::weather_render::WeatherGpu>,
    assets: Res<FoliageAssets>,
) {
    let terrain = materials.add(crate::weather::SurfaceMaterial {
        base: StandardMaterial {
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: crate::weather::Surface {
            weather: weather.buffer.clone(),
            cloud_shadows: weather.shadows.clone(),
            sky_visibility: weather.visibility.clone(),
            sky_irradiance: weather.irradiance.clone(),
        },
    });
    commands.spawn((
        Name::new("Always-resident landscape"),
        Mesh3d(meshes.add(terrain::terrain_mesh(
            Vec2::splat(-WORLD_HALF),
            Vec2::splat(WORLD_HALF * 2.0),
            250,
            -0.38,
        ))),
        MeshMaterial3d(terrain.clone()),
    ));
    commands.insert_resource(TerrainMaterial(terrain.clone()));
    let placements = foliage::tree_placements();
    for t in &placements {
        let transform = Transform::from_translation(t.position)
            .with_scale(Vec3::splat(t.scale))
            .with_rotation(Quat::from_rotation_y(t.rotation));
        let bounds = Aabb::from_min_max(Vec3::new(-14.0, -1.0, -14.0), Vec3::new(14.0, 28.0, 14.0));
        for lod in 0..3 {
            let start_margin = [0.0..0.0, 115.0..145.0, 330.0..390.0][lod].clone();
            let end_margin = [115.0..145.0, 330.0..390.0, 2900.0..3100.0][lod].clone();
            commands.spawn((
                Name::new("Autumn canopy"),
                NotShadowCaster,
                Mesh3d(assets.tree_meshes[t.variant][lod].clone()),
                MeshMaterial3d(if lod == 2 {
                    assets.impostor_materials[t.variant].clone()
                } else {
                    assets.canopy.clone()
                }),
                transform,
                bounds,
                NoAutoAabb,
                VisibilityRange {
                    start_margin,
                    end_margin,
                    use_aabb: false,
                },
            ));
        }
        commands.spawn((
            Name::new("Stable canopy shadow proxy"),
            Mesh3d(assets.tree_meshes[t.variant][1].clone()),
            MeshMaterial3d(assets.canopy.clone()),
            transform,
            bounds,
            NoAutoAabb,
            bevy::camera::visibility::RenderLayers::layer(1),
        ));
        commands.spawn((
            Name::new("Tree branches"),
            Mesh3d(assets.trunk_meshes[t.variant].clone()),
            MeshMaterial3d(assets.bark.clone()),
            transform,
            bounds,
            NoAutoAabb,
            VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: 330.0..390.0,
                use_aabb: false,
            },
        ));
    }
    for (x, z, scale) in [
        (315., -269., Vec3::new(8., 12., 6.)),
        (311., -272., Vec3::new(5., 6., 7.)),
        (292., -243., Vec3::new(2.5, 1.5, 2.)),
    ] {
        let mut rock = Sphere::new(1.).mesh().ico(3).unwrap();
        let mut colors = Vec::new();
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
            rock.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for point in points {
                let p = Vec3::from(*point);
                let strata = (p.y * 17. + p.x * 3.).sin() * 0.5 + 0.5;
                let shape = 1. + 0.12 * (p.x * 5. + p.z * 7.).sin() + 0.08 * (p.y * 8.).cos();
                *point = (p * shape).to_array();
                colors.push(
                    Vec4::new(
                        0.20 + strata * 0.09,
                        0.19 + strata * 0.07,
                        0.15 + strata * 0.05,
                        1.,
                    )
                    .to_array(),
                );
            }
        }
        rock.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        rock.compute_smooth_normals();
        commands.spawn((
            Name::new("Woodland rock receiver"),
            Mesh3d(meshes.add(rock)),
            MeshMaterial3d(terrain.clone()),
            Transform::from_xyz(x, terrain::height(x, z) + scale.y * 0.35, z).with_scale(scale),
        ));
    }
    commands.insert_resource(Trees(placements));
}

pub fn stream(
    mut commands: Commands,
    camera: Single<&Transform, With<Explorer>>,
    look: Res<crate::look::LookSettings>,
    time: Res<Time>,
    quality: Res<crate::quality::QualitySettings>,
    visual: Option<Res<crate::capture::VisualTest>>,
    mut state: ResMut<Streaming>,
    assets: Res<FoliageAssets>,
    terrain_mat: Res<TerrainMaterial>,
    wind: Res<WindBuffer>,
    weather: Res<crate::weather_render::WeatherGpu>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FoliageMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let cpu_start = std::time::Instant::now();
    let pos = Vec2::new(camera.translation.x, camera.translation.z);
    let grass_range = quality
        .grass_range
        .map(|r| r * if state.quality == 0 { 1. } else { 0.7 });
    if state
        .residency_anchor
        .is_none_or(|(_, mode)| mode != state.quality)
    {
        for (_, material) in materials.iter_mut() {
            if material.extension.settings.x == 0. {
                material.extension.range = Vec4::new(grass_range[0], grass_range[1], 0., 0.);
            }
        }
    }
    state.uploads_this_frame = 0;
    state.upload_bytes_this_frame = 0;
    let dt = visual.as_ref().map_or(time.delta_secs().min(0.1), |v| {
        if v.started { v.dt } else { 1. / 60. }
    });
    state.probe_clock += dt;
    if look.ethereal && state.probe_data.is_empty() {
        state.probe_data = crate::sky_visibility::empty_tiles();
    }
    let mut probe_ranges = Vec::new();
    if state
        .residency_anchor
        .is_none_or(|(anchor, mode)| anchor.distance(pos) >= 4. || mode != state.quality)
    {
        let mut desired = HashSet::new();
        for (size, radius, is_grass) in [(TILE, 240.0, false), (PATCH, grass_range[1], true)] {
            let c = (pos / size).floor().as_ivec2();
            let r = (radius / size).ceil() as i32;
            for z in c.y - r..=c.y + r {
                for x in c.x - r..=c.x + r {
                    let k = if is_grass {
                        Key::Grass(x, z)
                    } else {
                        Key::Terrain(x, z)
                    };
                    let center = key_center(k);
                    if center.distance(pos) <= radius + size
                        && center.x.abs() < WORLD_HALF
                        && center.y.abs() < WORLD_HALF
                    {
                        desired.insert(k);
                    }
                }
            }
        }
        // Retain a small outer ring so reversing direction does not churn assets.
        for key in state.loaded.keys() {
            let (radius, size) = match key {
                Key::Terrain(..) => (240., TILE),
                Key::Grass(..) => (grass_range[1], PATCH),
            };
            if key_center(*key).distance(pos) <= radius + size + 8. {
                desired.insert(*key);
            }
        }
        state.desired = desired;
        state.residency_anchor = Some((pos, state.quality));
    }
    let desired = std::mem::take(&mut state.desired);
    // Dropping a Task cancels obsolete generation. Residents retain assets until their entities leave.
    state.pending.retain(|k, _| desired.contains(k));
    state.ready.retain(|k, _| desired.contains(k));
    state.loaded.retain(|k, v| {
        if desired.contains(k) {
            true
        } else {
            commands.entity(v.entity).despawn();
            false
        }
    });
    let obsolete: Vec<_> = state
        .probe_slots
        .keys()
        .filter(|k| !desired.contains(k))
        .copied()
        .collect();
    for key in obsolete {
        let slot = state.probe_slots.remove(&key).unwrap();
        state.probe_data[1 + slot] = Vec4::ZERO;
        let Key::Terrain(x, z) = key else {
            unreachable!()
        };
        state.probe_data[129 + ((z + 16) * 32 + x + 16) as usize] = Vec4::ZERO;
        probe_ranges.push(0..crate::sky_visibility::HEADER);
    }
    let mut missing: Vec<_> = desired
        .iter()
        .filter(|k| {
            !state.loaded.contains_key(k)
                && !state.pending.contains_key(k)
                && !state.ready.contains_key(k)
        })
        .copied()
        .collect();
    missing.sort_by(|a, b| {
        key_center(*a)
            .distance_squared(pos)
            .total_cmp(&key_center(*b).distance_squared(pos))
    });
    for k in missing
        .into_iter()
        .take(8usize.saturating_sub(state.pending.len() + state.ready.len()))
    {
        let bake_probes = look.ethereal;
        state.pending.insert(
            k,
            AsyncComputeTaskPool::get().spawn(async move {
                match k {
                    Key::Terrain(x, z) => {
                        let origin = Vec2::new(x as f32 * TILE, z as f32 * TILE)
                            .max(Vec2::splat(-WORLD_HALF));
                        let end = Vec2::new((x + 1) as f32 * TILE, (z + 1) as f32 * TILE)
                            .min(Vec2::splat(WORLD_HALF));
                        Built::Terrain(
                            Box::new(terrain::terrain_mesh(origin, end - origin, 32, 0.0)),
                            bake_probes.then(|| crate::sky_visibility::bake_tile(IVec2::new(x, z))),
                        )
                    }
                    Key::Grass(x, z) => Built::Grass(foliage::grass_data(x, z)),
                }
            }),
        );
    }
    let mut finished = Vec::new();
    for (key, task) in &mut state.pending {
        if let Some(built) = check_ready(task) {
            finished.push((*key, built));
        }
    }
    for (key, built) in finished {
        state.pending.remove(&key);
        state.ready.insert(key, built);
    }
    let mut ready: Vec<_> = state.ready.keys().copied().collect();
    ready.sort_by(|a, b| {
        key_center(*a)
            .distance_squared(pos)
            .total_cmp(&key_center(*b).distance_squared(pos))
    });
    for k in ready {
        let bytes = match &state.ready[&k] {
            Built::Grass(data) => data.len() * 16,
            Built::Terrain(mesh, probes) => {
                mesh.attributes()
                    .map(|(_, values)| values.get_bytes().len())
                    .sum::<usize>()
                    + mesh.indices().map_or(0, |indices| indices.len() * 4)
                    + probes.as_ref().map_or(0, |data| {
                        data.len() * 16 + crate::sky_visibility::HEADER * 16
                    })
            }
        };
        // Admit one indivisible item even if oversized, ensuring eventual progress.
        if !can_admit(
            state.uploads_this_frame,
            state.upload_bytes_this_frame,
            bytes,
            cpu_start.elapsed().as_secs_f32() * 1000.,
            &quality,
        ) {
            break;
        }
        let built = state.ready.remove(&k).unwrap();
        state.upload_bytes_this_frame += bytes;
        state.completed += 1;
        state.uploads_this_frame += 1;
        let built = match built {
            Built::Terrain(mesh, Some(data)) => {
                let slot = (0..crate::sky_visibility::SLOTS)
                    .find(|slot| !state.probe_slots.values().any(|s| s == slot))
                    .expect("probe slot budget exceeded");
                let Key::Terrain(x, z) = k else {
                    unreachable!()
                };
                let start =
                    crate::sky_visibility::HEADER + slot * crate::sky_visibility::TILE_WORDS;
                state.probe_data[start..start + data.len()].copy_from_slice(&data);
                state.probe_data[1 + slot] = Vec4::new(x as f32, z as f32, 1., state.probe_clock);
                state.probe_data[129 + ((z + 16) * 32 + x + 16) as usize] =
                    Vec4::new((slot + 1) as f32, 0., 0., 0.);
                state.probe_slots.insert(k, slot);
                probe_ranges.push(0..crate::sky_visibility::HEADER);
                probe_ranges.push(start..start + data.len());
                Built::Terrain(mesh, None)
            }
            other => other,
        };
        let entity = match built {
            Built::Terrain(mesh, _) => commands
                .spawn((
                    Name::new("Terrain detail"),
                    Mesh3d(meshes.add(*mesh)),
                    MeshMaterial3d(terrain_mat.0.clone()),
                ))
                .id(),
            Built::Grass(data) => {
                let Key::Grass(x, z) = k else { unreachable!() };
                let mut material = foliage::material(
                    &weather,
                    wind.0.clone(),
                    buffers.add(ShaderBuffer::from(data)),
                    0.0,
                    0.0,
                );
                material.extension.counts = Vec4::new(
                    quality.grass_counts[1] as f32,
                    quality.grass_counts[2] as f32,
                    0.,
                    0.,
                );
                material.extension.range = Vec4::new(grass_range[0], grass_range[1], 0., 0.);
                let mat = materials.add(material);
                let center = key_center(k);
                let y = terrain::height(center.x, center.y);
                commands
                    .spawn((
                        Name::new("Grass patch"),
                        Mesh3d(assets.grass_meshes[0].clone()),
                        MeshMaterial3d(mat),
                        Transform::from_xyz(x as f32 * PATCH, 0.0, z as f32 * PATCH),
                        NoAutoAabb,
                        Aabb::from_min_max(
                            Vec3::new(-4.0, y - 10.0, -4.0),
                            Vec3::new(PATCH + 4.0, y + 12.0, PATCH + 4.0),
                        ),
                    ))
                    .id()
            }
        };
        state.loaded.insert(
            k,
            Resident {
                entity,
                lod: 0,
                casts_shadow: true,
            },
        );
    }
    state.peak_resident = state.peak_resident.max(state.loaded.len());
    if !probe_ranges.is_empty() {
        state.probe_generation += 1;
        state.probe_data[0].x = state.probe_generation as f32;
        let mut active: Vec<_> = state.probe_slots.values().copied().collect();
        active.sort_unstable();
        state.probe_data[0].y = active.len() as f32;
        // Directory X remains the spatial mapping; Y holds a compact dispatch list.
        for (i, slot) in active.into_iter().enumerate() {
            state.probe_data[129 + i].y = slot as f32;
        }
        weather
            .uploads
            .publish(state.probe_generation, &state.probe_data, probe_ranges);
    }
    // Conservative patch radius prevents dropping blades that have not finished their shader fade.
    for (k, resident) in &mut state.loaded {
        if matches!(k, Key::Grass(..)) {
            let distance = key_center(*k).distance(pos) - PATCH * 0.71;
            let lod = grass_lod(distance, resident.lod);
            if resident.lod != lod {
                commands
                    .entity(resident.entity)
                    .insert(Mesh3d(assets.grass_meshes[lod].clone()));
                resident.lod = lod;
            }
            let casts_shadow = distance <= 52.0;
            if casts_shadow != resident.casts_shadow {
                if casts_shadow {
                    commands.entity(resident.entity).remove::<NotShadowCaster>();
                } else {
                    commands.entity(resident.entity).insert(NotShadowCaster);
                }
                resident.casts_shadow = casts_shadow;
            }
        }
    }
    state.desired = desired;
    state.stream_ms = cpu_start.elapsed().as_secs_f32() * 1000.;
}
fn can_admit(
    count: usize,
    used: usize,
    next: usize,
    elapsed_ms: f32,
    quality: &crate::quality::QualitySettings,
) -> bool {
    count == 0
        || (count < 2
            && used.saturating_add(next) <= quality.upload_bytes
            && elapsed_ms < quality.stream_ms)
}
fn grass_lod(distance: f32, previous: usize) -> usize {
    if distance < foliage::GRASS_FADES[1] + if previous == 0 { 4. } else { 0. } {
        0
    } else if distance < foliage::GRASS_FADES[3] + if previous <= 1 { 4. } else { 0. } {
        1
    } else {
        2
    }
}

/// Isolation only: retain streaming work while removing selected draw families.
pub fn benchmark_hide(
    mut commands: Commands,
    options: Res<crate::camera::RunOptions>,
    meshes: Query<(Entity, &Name), Added<Mesh3d>>,
) {
    if !options.benchmark || options.benchmark_skip.is_empty() {
        return;
    }
    for (entity, name) in &meshes {
        let family = match name.as_str() {
            "Grass patch" => "grass",
            "Autumn canopy" | "Stable canopy shadow proxy" | "Tree branches" => "trees",
            "Always-resident landscape" | "Terrain detail" | "Woodland rock receiver" => "terrain",
            _ => continue,
        };
        if options.benchmark_skip.contains(family) {
            commands.entity(entity).insert(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn streaming_budget_bounds_work_without_starvation() {
        let q = crate::quality::QualitySettings::default();
        assert!(super::can_admit(0, 0, q.upload_bytes * 2, 10., &q));
        assert!(!super::can_admit(1, q.upload_bytes, 1, 0., &q));
        assert!(!super::can_admit(1, 0, 1, q.stream_ms, &q));
        assert!(!super::can_admit(2, 0, 1, 0., &q));
        assert!(super::can_admit(1, 0, 1, 0., &q));
    }
    #[test]
    fn lod_hysteresis_preserves_visible_prefixes() {
        assert_eq!(super::grass_lod(41., 0), 0);
        assert_eq!(super::grass_lod(41., 1), 1);
        assert_eq!(super::grass_lod(39., 1), 0);
        assert_eq!(super::grass_lod(86., 1), 1);
        assert_eq!(super::grass_lod(86., 2), 2);
        assert_eq!(super::grass_lod(84., 2), 1);
    }
    use super::*;
    #[test]
    fn tile_centers_are_world_anchored() {
        assert_eq!(key_center(Key::Grass(-1, 0)), Vec2::new(-8.0, 8.0));
        assert_eq!(key_center(Key::Terrain(0, 0)), Vec2::splat(32.0));
    }
}
