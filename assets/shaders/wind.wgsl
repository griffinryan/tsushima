#define_import_path tsushima::wind

fn sample_wind(p: vec3<f32>, time: f32, direction: vec2<f32>, speed: f32, gust_strength: f32, turbulence: f32) -> vec3<f32> {
    let q = p.xz - direction * time * speed;
    let wave = sin(q.x * 0.047 + q.y * 0.031) * 0.6 + sin(q.x * 0.019 - q.y * 0.061 + 1.7) * 0.4;
    let fine = sin(q.x * 0.71 + q.y * 0.43 + time * 1.8) * turbulence;
    let v = (direction * (1.0 + gust_strength * wave) + vec2(-direction.y, direction.x) * fine) * speed;
    return vec3(v.x, 0.0, v.y);
}
fn terrain_height(p: vec2<f32>) -> f32 {
    return 12.0 * sin(p.x * 0.008 + 0.4) * cos(p.y * 0.006)
        + 5.0 * sin(p.y * 0.018 + p.x * 0.009)
        + 1.8 * sin(p.x * 0.041) * sin(p.y * 0.037)
        + 0.22 * sin(p.x * 0.19 + p.y * 0.13);
}
fn tree_bend(local:vec3<f32>, root:vec3<f32>, time:f32, direction:vec2<f32>, speed:f32, gust:f32, turbulence:f32) -> vec3<f32> {
    let w = sample_wind(root, time - 0.35, direction, speed, gust, turbulence);
    let height = max(local.y, 0.0);
    let branch_wind = sample_wind(root, time - 0.7, direction, speed, gust, turbulence);
    let branch_weight = length(local.xz) * smoothstep(2.0,5.0,height) * 0.025;
    return w * (height * height * 0.0018) + branch_wind * branch_weight;
}
