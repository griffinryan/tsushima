//! Startup-only porous canopy visibility. Static proxies intentionally ignore wind.
use crate::{foliage, terrain};
use bevy::prelude::*;
pub const SIDE: usize = 31;
pub fn basis(n: Vec3) -> [f32; 9] {
    [
        0.282095,
        0.488603 * n.y,
        0.488603 * n.z,
        0.488603 * n.x,
        1.092548 * n.x * n.y,
        1.092548 * n.y * n.z,
        0.315392 * (3. * n.z * n.z - 1.),
        1.092548 * n.x * n.z,
        0.546274 * (n.x * n.x - n.y * n.y),
    ]
}
fn chord(origin: Vec3, ray: Vec3, center: Vec3, radius: Vec3) -> f32 {
    let o = (origin - center) / radius;
    let d = ray / radius;
    let a = d.length_squared();
    let b = o.dot(d);
    let c = o.length_squared() - 1.;
    let det = b * b - a * c;
    if det <= 0. {
        return 0.;
    }
    ((-b + det.sqrt()) / a - ((-b - det.sqrt()) / a).max(0.)).max(0.)
}
pub fn bake() -> Vec<Vec4> {
    let trees: Vec<_> = foliage::tree_placements()
        .into_iter()
        .filter(|t| (t.position.x - 300.).abs() < 160. && (t.position.z + 250.).abs() < 160.)
        .collect();
    let mut data = Vec::with_capacity(SIDE * SIDE * 3 * 3);
    for height in [1.5, 10., 30.] {
        for z in 0..SIDE {
            for x in 0..SIDE {
                let wx = 180. + x as f32 * 8.;
                let wz = -370. + z as f32 * 8.;
                let origin = Vec3::new(wx, terrain::height(wx, wz) + height, wz);
                let mut sh = [0.; 9];
                for i in 0..64 {
                    let y = (i as f32 + 0.5) / 64.;
                    let a = i as f32 * 2.3999631;
                    let ray = Vec3::new(
                        a.cos() * (1. - y * y).sqrt(),
                        y,
                        a.sin() * (1. - y * y).sqrt(),
                    );
                    let mut optical = 0.;
                    for t in &trees {
                        let tall = if t.variant >= 6 { 1.9 } else { 1. };
                        optical += chord(
                            origin,
                            ray,
                            t.position + Vec3::Y * 8. * tall * t.scale,
                            Vec3::new(5.5, 3.0, 5.5) * t.scale,
                        ) * 0.24;
                        optical += chord(
                            origin,
                            ray,
                            t.position + Vec3::Y * 4. * tall * t.scale,
                            Vec3::new(0.4, 4. * tall, 0.4) * t.scale,
                        ) * 12.;
                    }
                    optical += chord(
                        origin,
                        ray,
                        Vec3::new(315., terrain::height(315., -269.) + 4.2, -269.),
                        Vec3::new(8., 12., 6.),
                    ) * 12.;
                    for distance in [8., 16., 32., 64., 128.] {
                        let p = origin + ray * distance;
                        if p.y < terrain::height(p.x, p.z) {
                            optical = 20.;
                            break;
                        }
                    }
                    for (j, b) in basis(ray).into_iter().enumerate() {
                        sh[j] += b * (-optical).exp() * std::f32::consts::TAU / 64.;
                    }
                }
                data.extend([
                    Vec4::from_array([sh[0], sh[1], sh[2], sh[3]]),
                    Vec4::from_array([sh[4], sh[5], sh[6], sh[7]]),
                    Vec4::new(sh[8], 0., 0., 0.),
                ]);
            }
        }
    }
    data
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proxy_intersections_are_forward_only() {
        assert_eq!(chord(Vec3::ZERO, Vec3::X, Vec3::NEG_X * 3., Vec3::ONE), 0.);
        assert!((chord(Vec3::ZERO, Vec3::X, Vec3::X * 3., Vec3::ONE) - 2.).abs() < 1e-5);
        assert!((chord(Vec3::ZERO, Vec3::X, Vec3::ZERO, Vec3::ONE) - 1.).abs() < 1e-5);
    }
    #[test]
    fn visibility_volume_is_finite_and_bounded() {
        let d = bake();
        assert_eq!(d.len(), SIDE * SIDE * 9);
        assert!(d.iter().all(|v| v.is_finite()));
        assert!(
            d.as_chunks::<3>()
                .0
                .iter()
                .all(|v| (0. ..=1.773).contains(&v[0].x))
        );
    }
}
