// One invocation owns a column: 64 segments, each evaluated exactly once.
@group(0) @binding(0) var incident: texture_2d<f32>;
@group(0) @binding(1) var prefix: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= 128u || id.y >= 64u { return; }
    var trans = 1.;
    var radiance = vec3(0.);
    var lo = 0.5;
    for (var k = 0u; k < 64u; k++) {
        let hi = 0.5 * pow(2400., f32(k + 1u) / 64.);
        let pixel = vec2<i32>(i32(id.x), i32(id.y + k * 64u));
        let cell = textureLoad(incident, pixel, 0);
        let segment = exp(-cell.a * (hi - lo));
        radiance += trans * (1. - segment) * cell.rgb;
        trans *= segment;
        textureStore(prefix, pixel, vec4(radiance, trans));
        lo = hi;
    }
}
