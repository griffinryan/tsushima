#import bevy_pbr::forward_io::Vertex
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var clouds:texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var linear_sampler:sampler;
struct CloudVertex { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32> }
@vertex fn vertex(in:Vertex)->CloudVertex {
 var out:CloudVertex;out.position=vec4(in.position.xy,0.,1.);out.uv=in.position.xy*vec2(0.5,-0.5)+0.5;return out;
}
@fragment fn fragment(in:CloudVertex)->@location(0) vec4<f32>{
 // Small tent reconstruction removes fixed spatial march dithering. Filtering
 // premultiplied radiance and transmittance together preserves transparent edges.
 let texel=1./vec2<f32>(textureDimensions(clouds));
 var cloud=vec4(0.);
 for(var y=-1;y<=1;y+=1){
  for(var x=-1;x<=1;x+=1){
   let weight=f32((2-abs(x))*(2-abs(y)))/16.;
   cloud+=textureSampleLevel(clouds,linear_sampler,in.uv+vec2(f32(x),f32(y))*texel,0.)*weight;
  }
 }
 return vec4(cloud.rgb,1.-cloud.a);
}
