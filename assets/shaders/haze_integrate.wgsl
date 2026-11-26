// One invocation per column: 64 samples instead of 1+2+...+64.
@group(0) @binding(0) var froxels: texture_2d<f32>;
@group(0) @binding(1) var integrated: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= #{HAZE_WIDTH}u || id.y >= #{HAZE_HEIGHT}u { return; }
    var trans = 1.;
    var color = vec3(0.);
    var lo = 0.5;
    for (var k = 0u; k < #{HAZE_DEPTH}u; k++) {
        let hi = 0.5 * pow(2400., f32(k + 1u) / f32(#{HAZE_DEPTH}));
        let pixel = vec2<i32>(i32(id.x), i32(id.y + k * #{HAZE_HEIGHT}u));
        let value = textureLoad(froxels, pixel, 0);
        let segment = exp(-value.a * (hi - lo));
        color += trans * (1. - segment) * value.rgb;
        trans *= segment;
        lo = hi;
        textureStore(integrated, pixel, vec4(color, trans));
    }
}
