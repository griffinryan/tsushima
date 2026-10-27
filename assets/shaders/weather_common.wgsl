#define_import_path tsushima::weather
// Shape is original; scattering adapts Patry 2021. See docs/REAL_TIME_SAMURAI_CINEMA.md.
@group(0) @binding(2) var noise_texture: texture_3d<f32>;
@group(0) @binding(3) var noise_sampler: sampler;
const CLOUD_BASE: f32 = 420.;
const CLOUD_TOP: f32 = 1070.;
const CLOUD_RANGE: f32 = 18000.;
fn cloud_noise(p: vec3<f32>, period: f32, footprint: f32) -> vec4<f32> {
    let lod = clamp(log2(max(1., footprint * 64. / period)), 0., 6.);
    return textureSampleLevel(noise_texture, noise_sampler, p / period, lod);
}
fn density(p: vec3<f32>, weather: vec4<f32>, offset: vec2<f32>, footprint: f32) -> f32 {
    let h = (p.y - CLOUD_BASE) / (CLOUD_TOP - CLOUD_BASE);
    if h <= 0. || h >= 1. { return 0.; }
    let q = p - vec3(offset.x * 3., 0., offset.y * 3.);
    let n = cloud_noise(q, 3200., footprint);
    let coverage = cloud_noise(vec3(q.x, 0., q.z), 16000., footprint).r;
    let body = n.r * 0.55 + n.g * 0.45;
    // Subtractive height shaping gives rounded tops rather than a flat, wispy slab.
    let top = smoothstep(0.35, 1., h) * 0.32;
    // Fair weather retains distinct cumulus; wet presets close into an overcast deck.
    let overcast = smoothstep(0.7, 1., weather.x);
    let threshold = 0.565 - weather.x * 0.13 - overcast * 0.14 + (0.5 - coverage) * 0.35 + top;
    let mass = max(0., (body - threshold) / max(0.1, 1. - threshold));
    if mass <= 0. { return 0.; }
    let detail = cloud_noise(q, 1200., footprint);
    let erosion = (1. - (detail.g * 0.5 + detail.b * 0.3 + detail.a * 0.2)) * 0.075;
    let resolved = 1. - smoothstep(60., 240., footprint);
    let profile = smoothstep(0., 0.12, h);
    return smoothstep(0., 0.15, max(0., mass - erosion * resolved)) * profile * weather.y * 0.014;
}
fn sun_direction() -> vec3<f32> { return normalize(vec3(-0.65, 0.42, -0.55)); }
// Robust slab interval, including horizontal rays and origins inside/above the layer.
fn cloud_interval(origin: vec3<f32>, ray: vec3<f32>) -> vec2<f32> {
    if abs(ray.y) < 0.00001 {
        if origin.y > CLOUD_BASE && origin.y < CLOUD_TOP { return vec2(0., CLOUD_RANGE); }
        return vec2(0.);
    }
    let a = (CLOUD_BASE - origin.y) / ray.y;
    let b = (CLOUD_TOP - origin.y) / ray.y;
    return vec2(max(0., min(a, b)), min(CLOUD_RANGE, max(a, b)));
}
fn sun_transmittance(p: vec3<f32>, w: vec4<f32>, offset: vec2<f32>) -> f32 {
    let ray = sun_direction();
    let interval = cloud_interval(p, ray);
    if interval.y <= interval.x { return 1.; }
    // Quadratic spacing resolves nearby self-shadowing while covering the whole layer.
    var optical = 0.;
    for (var i = 0u; i < 6u; i += 1u) {
        let a = f32(i) / 6.; let b = f32(i + 1u) / 6.;
        let lo = mix(interval.x, interval.y, a * a);
        let hi = mix(interval.x, interval.y, b * b);
        optical += density(p + ray * (lo + hi) * 0.5, w, offset, (hi-lo)*0.5) * (hi-lo);
    }
    return exp(-optical);
}
fn hg(mu: f32, g: f32) -> f32 {
    let denominator = max(0.0001, 1. + g*g - 2.*g*clamp(mu, -1., 1.));
    return (1. - g*g) / (12.5663706 * denominator * sqrt(denominator));
}
// RGB is premultiplied radiance in cd/m²; alpha is transmittance (not opacity).
fn march(origin: vec3<f32>, ray: vec3<f32>, w: vec4<f32>, offset: vec2<f32>, sun: f32, steps: u32, angular_footprint: f32, jitter: f32) -> vec4<f32> {
    let interval = cloud_interval(origin, ray);
    if interval.y <= interval.x { return vec4(0., 0., 0., 1.); }
    let step = (interval.y - interval.x) / f32(steps);
    var trans = 1.; var light = vec3(0.);
    let mu = dot(ray, sun_direction());
    for (var i = 0u; i < steps; i += 1u) {
        let distance = interval.x + (f32(i) + jitter) * step;
        let p = origin + ray * distance;
        let footprint = max(distance * angular_footprint, step * 0.5);
        let d = density(p, w, offset, footprint);
        if d > 0.00001 {
            let segment_t = exp(-d * step);
            let sun_t = sun_transmittance(p, w, offset);
            let depth_weight = clamp(sun_t * segment_t, 0., 1.);
            let phase = hg(mu, mix(-0.15, 0.85, depth_weight)) * mix(2.16, 1., depth_weight);
            let h = clamp((p.y - CLOUD_BASE) / (CLOUD_TOP - CLOUD_BASE), 0., 1.);
            let ambient = vec3(0.46, 0.56, 0.69) * (2600. + 2200.*(1.-w.x)) * (0.65 + 0.35*h + 0.25*sun_t);
            let direct = vec3(1., 0.86, 0.71) * sun * sun_t * phase;
            light += trans * (1.-segment_t) * (ambient + direct + w.w*vec3(10000.,12500.,16000.));
            trans *= segment_t;
            if trans < 0.015 { break; }
        }
    }
    // Distance haze, not a ray.y cutoff: remains valid when flying through clouds.
    let visibility = 1. - smoothstep(12000., CLOUD_RANGE, interval.x);
    return vec4(light * visibility, mix(1., trans, visibility));
}
fn clear_sky(ray: vec3<f32>) -> vec3<f32> {
    return mix(vec3(5000.,6000.,6800.),vec3(1600.,3300.,6500.),sqrt(max(ray.y,0.)));
}
fn sky(origin: vec3<f32>, ray: vec3<f32>, w: vec4<f32>, offset: vec2<f32>, sun: f32) -> vec3<f32> {
    let background = select(clear_sky(ray), vec3(240.,280.,170.)*(1.-w.x*0.7), ray.y < 0.);
    let cloud = march(origin, ray, w, offset, sun, 24u, 0.04, 0.5);
    return cloud.rgb + background*cloud.a;
}
