#import tsushima::weather::{march,sky,sun_transmittance,sun_direction,clear_sky,lighting_weather as w,noise_sampler}

@group(0) @binding(6) var environment_radiance:texture_cube<f32>;
@group(0) @binding(1) var output:texture_storage_2d_array<rgba16float,write>;
fn direction(uv:vec2<f32>,face:u32)->vec3<f32>{let p=uv*2.-1.;switch face {case 0u:{return normalize(vec3(1.,-p.y,-p.x));}case 1u:{return normalize(vec3(-1.,-p.y,p.x));}case 2u:{return normalize(vec3(p.x,1.,p.y));}case 3u:{return normalize(vec3(p.x,-1.,-p.y));}case 4u:{return normalize(vec3(p.x,-p.y,1.));}default:{return normalize(vec3(-p.x,-p.y,-1.));}}}
@compute @workgroup_size(8,8,1)
fn clouds(@builtin(global_invocation_id) id:vec3<u32>){
 let size=textureDimensions(output);if any(id.xy>=size){return;}
 let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(size);let p=uv*2.-1.;let ray=normalize(w[3].xyz+w[1].xyz*p.x-w[2].xyz*p.y);
 // Fixed interleaved gradient noise: breaks slab banding without frame-random flicker.
 let jitter=fract(52.9829189*fract(dot(vec2<f32>(id.xy),vec2(0.06711056,0.00583715))));
 let cloud=march(w[0].xyz,ray,w[4],w[6].xy,w[5].x,64u,2.*length(w[2].xyz)/f32(size.y),jitter);
 let background=clear_sky(ray);
 let disk=smoothstep(0.999986,0.999993,dot(ray,sun_direction()))*w[5].x*1000.*w[10].xyz;
 // Own the far-depth sky composite so sky lighting and the visible background
 // use precisely the same completed atmosphere frame, including twilight.
 textureStore(output,vec2<i32>(id.xy),0,vec4((cloud.rgb+(background+disk)*cloud.a)*w[5].w,0.));
}
@compute @workgroup_size(8,8,1)
fn shadows(@builtin(global_invocation_id) id:vec3<u32>){let p=(vec2<f32>(id.xy)+0.5)/128.*2400.-1200.;let origin=vec3(p.x,0.,p.y);let start=origin+sun_direction()*(420./max(0.04,sun_direction().y));let t=sun_transmittance(start,w[4],w[6].xy);textureStore(output,vec2<i32>(id.xy),0,vec4(t));}
// Raymarch each environment direction once, then reuse it for all filtering.
@compute @workgroup_size(8,8,1)
fn environment(@builtin(global_invocation_id) id:vec3<u32>){
 let size=textureDimensions(output);if any(id.xy>=size){return;}
 let ray=direction((vec2<f32>(id.xy)+0.5)/vec2<f32>(size),id.z);
 textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(sky(w[0].xyz,ray,w[4],w[6].xy,w[5].x),1.));
}
@compute @workgroup_size(8,8,1)
fn specular(@builtin(global_invocation_id) id:vec3<u32>){
 let size=textureDimensions(output);if any(id.xy>=size){return;}
 let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(size);let n=direction(uv,id.z);let rough=1.-f32(size.x)/32.;
 // The sharp mip's four rays coincide; evaluate its cloud march once.
 if size.x==32u {textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(textureSampleLevel(environment_radiance,noise_sampler,normalize(n),0.).rgb,1.));return;}
 let tangent=normalize(cross(n,select(vec3(0.,1.,0.),vec3(1.,0.,0.),abs(n.y)>0.9)));let bitangent=cross(n,tangent);
 var color=vec3(0.);for(var k=0u;k<4u;k+=1u){let a=f32(k)*2.399;let ray=normalize(n+(tangent*cos(a)+bitangent*sin(a))*rough*0.8);color+=textureSampleLevel(environment_radiance,noise_sampler,ray,0.).rgb;}
 textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(color*0.25,1.));
}
@compute @workgroup_size(8,8,1)
fn diffuse(@builtin(global_invocation_id) id:vec3<u32>){
 let uv=(vec2<f32>(id.xy)+0.5)/8.;let n=direction(uv,id.z);let tangent=normalize(cross(n,select(vec3(0.,1.,0.),vec3(1.,0.,0.),abs(n.y)>0.9)));let bitangent=cross(n,tangent);
 var color=vec3(0.);for(var k=0u;k<8u;k+=1u){let r=sqrt((f32(k)+0.5)/8.);let a=f32(k)*2.399;let ray=normalize(n*sqrt(1.-r*r)+(tangent*cos(a)+bitangent*sin(a))*r);color+=textureSampleLevel(environment_radiance,noise_sampler,ray,0.).rgb;}
 textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(color*0.125,1.));
}

#import tsushima::weather::{density,hg,cloud_interval}
@group(0) @binding(4) var<storage,read_write> checks: array<vec4<f32>>;
// One-time GPU regression probes: exercise the actual production shader functions.
@compute @workgroup_size(8,1,1)
fn validate_clouds(@builtin(global_invocation_id) id: vec3<u32>) {
 let i=id.x;
 if i<8u {
  var origin=vec3(0.,0.,0.);var ray=vec3(0.,1.,0.);
  switch i {
   case 1u:{origin.y=700.;}
   case 2u:{origin.y=1200.;ray.y=-1.;}
   case 3u:{origin.y=1200.;}
   case 4u:{ray=vec3(1.,0.,0.);}
   case 5u:{origin.y=700.;ray=vec3(1.,0.,0.);}
   case 6u:{origin.y=700.;ray.y=-1.;}
   case 7u:{ray=normalize(vec3(1.,0.000001,0.));}
   default:{}
  }
  let interval=cloud_interval(origin,ray);
  checks[i]=vec4(interval,0.,1.);return;
 }
 if i>=40u {return;}
 let k=i-8u;let cover=f32(k%5u)*0.25;
 let weather=vec4(cover,0.55+cover,0.,0.);
 let p=vec3(f32(k)*137.-2000.,350.+f32(k%9u)*100.,-f32(k)*93.);
 let d=density(p,weather,vec2(31.,-17.),f32(k)*8.);
 let t=sun_transmittance(p,weather,vec2(31.,-17.));
 let phase=hg(f32(k)/15.5-1.,mix(-0.15,0.85,cover));
 checks[i]=vec4(d,t,phase,1.);
}
