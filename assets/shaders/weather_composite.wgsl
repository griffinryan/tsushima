#import bevy_pbr::forward_io::Vertex
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var clouds:texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var linear_sampler:sampler;
struct CloudVertex { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32> }
@vertex fn vertex(in:Vertex)->CloudVertex {
 var out:CloudVertex;out.position=vec4(in.position.xy,0.,1.);out.uv=in.position.xy*vec2(0.5,-0.5)+0.5;return out;
}
@fragment fn fragment(in:CloudVertex)->@location(0) vec4<f32>{
 let cloud=textureSampleLevel(clouds,linear_sampler,in.uv,0.);
 return vec4(cloud.rgb,1.-cloud.a);
}
