#import bevy_pbr::{mesh_view_bindings::{view,lights},shadows::fetch_directional_shadow,view_transformations::position_ndc_to_world}
#import tsushima::weather_material::{weather,cloud_shadow,cloud_sampler}
#import tsushima::sky_visibility::sky_visibility
#import tsushima::wind::{terrain_height,wind_noise}
@group(1) @binding(110) var sky_light:texture_cube<f32>;
@group(1) @binding(0) var froxels:texture_2d<f32>;
@group(1) @binding(2) var integrated:texture_2d<f32>;
#ifdef MULTISAMPLED
@group(1) @binding(1) var scene_depth:texture_depth_multisampled_2d;
#else
@group(1) @binding(1) var scene_depth:texture_depth_2d;
#endif
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
 let p=vec2(f32((i<<1u)&2u),f32(i&2u));return vec4(p*2.-1.,0.,1.);
}
fn slice_distance(k:f32)->f32 {return 0.5*pow(2400.,k/f32(#{HAZE_DEPTH}));}
fn ray_at(uv:vec2<f32>)->vec3<f32> {return normalize(position_ndc_to_world(vec3(uv.x*2.-1.,1.-uv.y*2.,0.5))-view.world_position);}
fn phase(mu:f32)->f32 {let g=weather[12].y;let d=max(0.01,1.+g*g-2.*g*mu);return (1.-g*g)/(12.566371*d*sqrt(d));}
@fragment fn scatter(@builtin(position) frag:vec4<f32>)->@location(0) vec4<f32> {
 let cell=vec2<u32>(frag.xy);let k=cell.y/#{HAZE_HEIGHT}u;let uv=vec2((f32(cell.x)+0.5)/f32(#{HAZE_WIDTH}),(f32(cell.y%#{HAZE_HEIGHT}u)+0.5)/f32(#{HAZE_HEIGHT}));
 let distance=(slice_distance(f32(k))+slice_distance(f32(k+1u)))*0.5;
 let ray=ray_at(uv);let p=view.world_position+ray*distance;
 let height=max(0.,p.y-terrain_height(p.xz));
 let variation=0.9+0.1*wind_noise((p.xz-weather[6].xy*0.1)*0.018);
 let density=weather[8].x*weather[12].z*exp(-height/weather[12].x)*variation;
 var illumination=vec3(0.);
 for(var i=0u;i<lights.n_directional_lights;i+=1u){
  let light=lights.directional_lights[i];
  let view_z=(view.view_from_world*vec4(p,1.)).z;
  let shadow=fetch_directional_shadow(i,vec4(p,1.),vec3(0.,1.,0.),view_z,frag.xy);
  illumination+=light.color.rgb*shadow*cloud_shadow(p)*phase(dot(ray,light.direction_to_light));
 }
 let ambient=textureSampleLevel(sky_light,cloud_sampler,vec3(0.,1.,0.),0.).rgb*sky_visibility(p,vec3(0.,1.,0.));
 return vec4((illumination+ambient)*0.9,density);
}
fn cell_at(uv:vec2<f32>,k:u32)->vec4<f32>{
 let xy=clamp(uv*vec2(f32(#{HAZE_WIDTH}),f32(#{HAZE_HEIGHT})),vec2(0.5),vec2(f32(#{HAZE_WIDTH})-0.5,f32(#{HAZE_HEIGHT})-0.5));
 return textureSampleLevel(froxels,cloud_sampler,vec2(xy.x,(xy.y+f32(k)*f32(#{HAZE_HEIGHT})))/vec2(f32(#{HAZE_WIDTH}),f32(#{HAZE_HEIGHT}*#{HAZE_DEPTH})),0.);
}
@fragment fn composite(@builtin(position) frag:vec4<f32>)->@location(0) vec4<f32> {
 if weather[8].y>0.5 {return vec4(0.);}
 let pixel=vec2<i32>(frag.xy);
#ifdef MULTISAMPLED
 let depth=max(max(textureLoad(scene_depth,pixel,0),textureLoad(scene_depth,pixel,1)),max(textureLoad(scene_depth,pixel,2),textureLoad(scene_depth,pixel,3)));
#else
 let depth=textureLoad(scene_depth,pixel,0);
#endif
 if depth<=0. {return vec4(0.);}
 let size=vec2<f32>(textureDimensions(scene_depth));let uv=frag.xy/size;
 let p=position_ndc_to_world(vec3(uv.x*2.-1.,1.-uv.y*2.,depth));
 let endpoint=min(1200.,distance(p,view.world_position));
 if endpoint<=0.5 {return vec4(0.);}
 let k=u32(clamp(floor(log(endpoint/0.5)/log(2400.)*f32(#{HAZE_DEPTH})),0.,f32(#{HAZE_DEPTH})-1.));
 var prefix=vec4(0.,0.,0.,1.);
 if k>0u {
  let xy=clamp(uv*vec2(f32(#{HAZE_WIDTH}),f32(#{HAZE_HEIGHT})),vec2(0.5),vec2(f32(#{HAZE_WIDTH})-0.5,f32(#{HAZE_HEIGHT})-0.5));
  prefix=textureSampleLevel(integrated,cloud_sampler,vec2(xy.x,xy.y+f32(k-1u)*f32(#{HAZE_HEIGHT}))/vec2(f32(#{HAZE_WIDTH}),f32(#{HAZE_HEIGHT}*#{HAZE_DEPTH})),0.);
 }
 let cell=cell_at(uv,k);let segment=exp(-cell.a*max(0.,endpoint-slice_distance(f32(k))));
 let color=prefix.rgb+prefix.a*(1.-segment)*cell.rgb;
 return vec4(color*weather[5].w,1.-prefix.a*segment);
}
