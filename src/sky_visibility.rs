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

// Streamed format: marker, 128 tile headers, then 243 probes × 44 vec4 per slot.
// Header xy = tile coordinates, z = resident, w = activation time.
pub const SLOTS: usize = 128;
pub const PROBES: usize = 9 * 9 * 3;
pub const STRIDE: usize = 44;
pub const HEADER: usize = 1 + SLOTS + 32 * 32;
pub const TILE_WORDS: usize = PROBES * STRIDE;
pub fn empty_tiles() -> Vec<Vec4> {
    let mut data = vec![Vec4::ZERO; HEADER + SLOTS * TILE_WORDS];
    data[0].w = -1234.;
    data
}
#[derive(Clone)]
struct Proxy {
    center: Vec3,
    radius: Vec3,
    optical: f32,
    albedo: Vec3,
}
impl Proxy {
    // Conservative sphere around the ellipsoid. Retain original proxy order and
    // exact narrow-phase arithmetic; the margin covers floating-point roundoff.
    fn may_intersect(&self, p: Vec3, n: Vec3, end: f32) -> bool {
        let delta = self.center - p;
        let t = (delta.dot(n) / n.length_squared().max(1e-20)).clamp(0., end);
        (delta - n * t).length_squared() <= (self.radius.max_element() + 0.01).powi(2)
    }
}
struct Scene {
    proxies: Vec<Proxy>,
}
impl Scene {
    fn new(key: IVec2) -> Self {
        let center = (key.as_vec2() + Vec2::splat(0.5)) * 64.;
        let mut proxies = Vec::new();
        static TREES: std::sync::OnceLock<Vec<foliage::TreePlacement>> = std::sync::OnceLock::new();
        for t in TREES
            .get_or_init(foliage::tree_placements)
            .iter()
            .filter(|t| t.position.xz().distance(center) < 240.)
        {
            let tall = if t.variant >= 6 { 1.9 } else { 1. };
            proxies.push(Proxy {
                center: t.position + Vec3::Y * 8. * tall * t.scale,
                radius: Vec3::new(5.5, 3., 5.5) * t.scale,
                optical: 0.24,
                albedo: Vec3::new(0.22, 0.28, 0.08),
            });
            proxies.push(Proxy {
                center: t.position + Vec3::Y * 4. * tall * t.scale,
                radius: Vec3::new(0.4, 4. * tall, 0.4) * t.scale,
                optical: 12.,
                albedo: Vec3::new(0.16, 0.10, 0.065),
            });
        }
        for (x, z, radius) in [
            (315., -269., Vec3::new(8., 12., 6.)),
            (311., -272., Vec3::new(5., 6., 7.)),
            (292., -243., Vec3::new(2.5, 1.5, 2.)),
        ] {
            proxies.push(Proxy {
                center: Vec3::new(x, terrain::height(x, z) + radius.y * 0.35, z),
                radius,
                optical: 12.,
                albedo: Vec3::splat(0.24),
            });
        }
        Self { proxies }
    }
    fn visibility(&self, p: Vec3, n: Vec3) -> f32 {
        for distance in [2., 4., 8., 16., 32., 64., 128.] {
            let q = p + n * distance;
            if q.y < terrain::height(q.x, q.z) {
                return 0.;
            }
        }
        let mut optical = 0.;
        for proxy in &self.proxies {
            if !proxy.may_intersect(p, n, 128.) {
                continue;
            }
            let o = (p - proxy.center) / proxy.radius;
            let d = n / proxy.radius;
            let a = d.length_squared();
            let b = o.dot(d);
            let disc = b * b - a * (o.length_squared() - 1.);
            if disc > 0. {
                let lo = ((-b - disc.sqrt()) / a).clamp(0., 128.);
                let hi = ((-b + disc.sqrt()) / a).clamp(0., 128.);
                optical += (hi - lo).max(0.) * proxy.optical;
            }
        }
        (-optical).exp()
    }
    fn hit(&self, p: Vec3, n: Vec3) -> Option<(Vec3, Vec3, Vec3)> {
        let mut nearest = 128.;
        let mut hit = None;
        for proxy in &self.proxies {
            if !proxy.may_intersect(p, n, 128.) {
                continue;
            }
            let o = (p - proxy.center) / proxy.radius;
            let d = n / proxy.radius;
            let a = d.length_squared();
            let b = o.dot(d);
            let disc = b * b - a * (o.length_squared() - 1.);
            if disc <= 0. {
                continue;
            }
            let distance = (-b - disc.sqrt()) / a;
            if distance > 0.2 && distance < nearest {
                let q = p + n * distance;
                let normal = ((q - proxy.center) / (proxy.radius * proxy.radius)).normalize();
                nearest = distance;
                hit = Some((q, normal, proxy.albedo));
            }
        }
        let mut prev = 0.;
        for step in 1..=32 {
            let distance = step as f32 * 4.;
            if distance >= nearest {
                break;
            }
            let q = p + n * distance;
            if q.y < terrain::height(q.x, q.z) {
                let mut lo = prev;
                let mut hi = distance;
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    let q = p + n * mid;
                    if q.y < terrain::height(q.x, q.z) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let q = p + n * ((lo + hi) * 0.5);
                hit = Some((
                    q,
                    terrain::normal(q.x, q.z),
                    terrain::meadow_color(q.x, q.z).truncate(),
                ));
                break;
            }
            prev = distance;
        }
        hit
    }
}
pub fn bake_tile(key: IVec2) -> Vec<Vec4> {
    let scene = Scene::new(key);
    let mut data = vec![Vec4::ZERO; TILE_WORDS];
    for (layer, height) in [1.5, 10., 30.].into_iter().enumerate() {
        for z in 0..9 {
            for x in 0..9 {
                let wx = key.x as f32 * 64. + x as f32 * 8.;
                let wz = key.y as f32 * 64. + z as f32 * 8.;
                let p = Vec3::new(wx, terrain::height(wx, wz) + height, wz);
                let offset = ((layer * 9 + z) * 9 + x) * STRIDE;
                let mut sh = [0.; 9];
                for j in 0..64 {
                    let y = (j as f32 + 0.5) / 64.;
                    let a = j as f32 * 2.3999631;
                    let n = Vec3::new(
                        a.cos() * (1. - y * y).sqrt(),
                        y,
                        a.sin() * (1. - y * y).sqrt(),
                    );
                    let v = scene.visibility(p, n);
                    for (k, b) in basis(n).into_iter().enumerate() {
                        sh[k] += b * v * std::f32::consts::TAU / 64.;
                    }
                }
                data[offset] = Vec4::from_array([sh[0], sh[1], sh[2], sh[3]]);
                data[offset + 1] = Vec4::from_array([sh[4], sh[5], sh[6], sh[7]]);
                data[offset + 2] = Vec4::new(sh[8], 0., 0., 0.);
                data[offset + 3] = p.extend(0.);
                for j in 0..8 {
                    let y = 1. - 2. * (j as f32 + 0.5) / 8.;
                    let a = j as f32 * 2.3999631;
                    let n = Vec3::new(
                        a.cos() * (1. - y * y).sqrt(),
                        y,
                        a.sin() * (1. - y * y).sqrt(),
                    );
                    if let Some((q, normal, albedo)) = scene.hit(p, n) {
                        let sample = offset + 4 + j * 5;
                        let q = q + normal * 0.3;
                        let v = [
                            Vec3::X,
                            Vec3::NEG_X,
                            Vec3::Y,
                            Vec3::NEG_Y,
                            Vec3::Z,
                            Vec3::NEG_Z,
                        ]
                        .map(|axis| scene.visibility(q, axis));
                        data[sample] = q.extend(1.);
                        data[sample + 1] = normal.extend(std::f32::consts::TAU / 4.);
                        data[sample + 2] =
                            albedo.extend((v[0] + v[1] + 2. * v[2] + v[4] + v[5]) / 6.);
                        data[sample + 3] = Vec4::from_array([v[0], v[1], v[2], v[3]]);
                        data[sample + 4] = Vec4::new(v[4], v[5], 0., 0.);
                    }
                }
            }
        }
    }
    data
}

#[cfg(test)]
mod streamed_tests {
    use super::*;
    #[test]
    fn adjacent_tiles_have_identical_border_transport() {
        let left = bake_tile(IVec2::new(4, -4));
        let right = bake_tile(IVec2::new(5, -4));
        assert!(left.iter().chain(&right).all(|v| v.is_finite()));
        for layer in 0..3 {
            for z in 0..9 {
                let a = ((layer * 9 + z) * 9 + 8) * STRIDE;
                let b = ((layer * 9 + z) * 9) * STRIDE;
                for j in 0..STRIDE {
                    assert!(
                        left[a + j].distance(right[b + j]) < 1e-5,
                        "border mismatch {layer}/{z}/{j}"
                    );
                }
            }
        }
    }
    #[test]
    fn transfer_samples_are_passive_and_geometric() {
        let tile = bake_tile(IVec2::ZERO);
        let mut hits = 0;
        for p in tile.as_chunks::<STRIDE>().0 {
            for sample in p[4..].as_chunks::<5>().0 {
                if sample[0].w == 0. {
                    continue;
                }
                hits += 1;
                assert!((sample[1].truncate().length() - 1.).abs() < 1e-5);
                assert!(sample[2].min_element() >= 0. && sample[2].max_element() <= 1.);
                assert!(sample[3].min_element() >= 0. && sample[3].max_element() <= 1.);
            }
        }
        assert!(hits > 0);
    }
}

#[cfg(test)]
mod broad_phase_tests {
    use super::*;
    #[test]
    fn conservative_rejection_preserves_visibility_in_dense_woodland() {
        let scene = Scene::new(IVec2::new(4, -4));
        for height in [1.5, 10., 30.] {
            for x in [280., 300., 320.] {
                let p = Vec3::new(x, terrain::height(x, -250.) + height, -250.);
                for j in 0..64 {
                    let y = 1. - 2. * (j as f32 + 0.5) / 64.;
                    let angle = j as f32 * 2.3999631;
                    let n = Vec3::new(
                        angle.cos() * (1. - y * y).sqrt(),
                        y,
                        angle.sin() * (1. - y * y).sqrt(),
                    );
                    let mut optical = 0.;
                    for proxy in &scene.proxies {
                        let o = (p - proxy.center) / proxy.radius;
                        let d = n / proxy.radius;
                        let a = d.length_squared();
                        let b = o.dot(d);
                        let disc = b * b - a * (o.length_squared() - 1.);
                        if disc > 0. {
                            let lo = ((-b - disc.sqrt()) / a).clamp(0., 128.);
                            let hi = ((-b + disc.sqrt()) / a).clamp(0., 128.);
                            optical += (hi - lo).max(0.) * proxy.optical;
                            if hi > lo {
                                assert!(proxy.may_intersect(p, n, 128.));
                            }
                        }
                    }
                    let blocked = [2., 4., 8., 16., 32., 64., 128.]
                        .into_iter()
                        .any(|distance| {
                            let q = p + n * distance;
                            q.y < terrain::height(q.x, q.z)
                        });
                    let reference = if blocked { 0. } else { (-optical).exp() };
                    assert_eq!(scene.visibility(p, n), reference);
                }
            }
        }
    }
}
