//! Original periodic cloud noise; see docs/REAL_TIME_SAMURAI_CINEMA.md.
use bevy::prelude::*;

pub const SIZE: u32 = 64;

fn cell_hash(p: IVec3, period: i32) -> u32 {
    let p = p.rem_euclid(IVec3::splat(period)).as_uvec3();
    crate::terrain::hash(
        p.x.wrapping_mul(73856093) ^ p.y.wrapping_mul(19349663) ^ p.z.wrapping_mul(83492791),
    )
}
fn random(h: u32) -> f32 {
    (crate::terrain::hash(h) >> 8) as f32 / 16777216.
}
fn perlin(p: Vec3, period: i32) -> f32 {
    let cell = p.floor().as_ivec3();
    let f = p - p.floor();
    let fade = f * f * f * (f * (f * 6. - Vec3::splat(15.)) + Vec3::splat(10.));
    let mut value = 0.;
    for z in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                let corner = IVec3::new(x, y, z);
                let h = cell_hash(cell + corner, period);
                let gradient =
                    Vec3::new(random(h), random(h ^ 0xabc1), random(h ^ 0xdef2)) * 2. - Vec3::ONE;
                let weight = Vec3::ONE - fade + corner.as_vec3() * (fade * 2. - Vec3::ONE);
                value += gradient.normalize_or_zero().dot(f - corner.as_vec3())
                    * weight.x
                    * weight.y
                    * weight.z;
            }
        }
    }
    (0.5 + value * 0.8).clamp(0., 1.)
}
fn worley(p: Vec3, period: i32) -> f32 {
    let cell = p.floor().as_ivec3();
    let mut distance = 3.0_f32;
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let c = cell + IVec3::new(x, y, z);
                let h = cell_hash(c, period);
                let feature =
                    c.as_vec3() + Vec3::new(random(h), random(h ^ 0xabc1), random(h ^ 0xdef2));
                distance = distance.min(p.distance_squared(feature));
            }
        }
    }
    (1. - distance.sqrt()).clamp(0., 1.)
}
fn sample(uv: Vec3) -> [u8; 4] {
    let broad = perlin(uv * 4., 4) * 0.7 + perlin(uv * 8., 8) * 0.3;
    [
        broad,
        worley(uv * 8., 8),
        worley(uv * 16., 16),
        worley(uv * 24., 24),
    ]
    .map(|v| (v * 255.).round() as u8)
}
fn mip_chain(mut level: Vec<u8>, mut size: u32) -> Vec<u8> {
    let mut data = level.clone();
    while size > 1 {
        let next_size = size / 2;
        let mut next = vec![0; (next_size.pow(3) * 4) as usize];
        for z in 0..next_size {
            for y in 0..next_size {
                for x in 0..next_size {
                    for channel in 0..4 {
                        let mut sum = 0u32;
                        for dz in 0..2 {
                            for dy in 0..2 {
                                for dx in 0..2 {
                                    let i =
                                        (((2 * z + dz) * size + 2 * y + dy) * size + 2 * x + dx)
                                            * 4
                                            + channel;
                                    sum += level[i as usize] as u32;
                                }
                            }
                        }
                        next[(((z * next_size + y) * next_size + x) * 4 + channel) as usize] =
                            ((sum + 4) / 8) as u8;
                    }
                }
            }
        }
        data.extend_from_slice(&next);
        level = next;
        size = next_size;
    }
    data
}
pub fn image() -> Image {
    let mut bytes = Vec::with_capacity((SIZE.pow(3) * 4) as usize);
    for z in 0..SIZE {
        for y in 0..SIZE {
            for x in 0..SIZE {
                bytes.extend(sample(
                    (Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5)) / SIZE as f32,
                ));
            }
        }
    }
    let mut image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: SIZE,
        },
        bevy::render::render_resource::TextureDimension::D3,
        bytes.clone(),
        bevy::render::render_resource::TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::default(),
    );
    image.data = Some(mip_chain(bytes, SIZE));
    image.texture_descriptor.mip_level_count = SIZE.ilog2() + 1;
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        address_mode_w: bevy::image::ImageAddressMode::Repeat,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        mipmap_filter: bevy::image::ImageFilterMode::Linear,
        ..default()
    });
    image
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn periodic_in_all_axes() {
        for i in 0..32 {
            let p = Vec3::new(i as f32 * 0.03125, -0.25, 0.375);
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                assert_eq!(sample(p), sample(p + axis));
            }
        }
    }
    #[test]
    fn mips_average_all_eight_voxels() {
        let base: Vec<u8> = (0..8).flat_map(|i| [i * 8, 80, 160, 240]).collect();
        let data = mip_chain(base, 2);
        assert_eq!(&data[32..], &[28, 80, 160, 240]);
        assert_eq!(
            mip_chain(vec![37; 4 * 8 * 8 * 8], 8),
            vec![37; 4 * (512 + 64 + 8 + 1)]
        );
    }
}
