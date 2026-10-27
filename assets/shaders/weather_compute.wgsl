#import tsushima::weather::{march,sky,sun_transmittance,sun_direction}
@group(0) @binding(0) var<storage,read> w:array<vec4<f32>>;
@group(0) @binding(1) var output:texture_storage_2d_array<rgba16float,write>;
fn direction(uv:vec2<f32>,face:u32)->vec3<f32>{let p=uv*2.-1.;switch face {case 0u:{return normalize(vec3(1.,-p.y,-p.x));}case 1u:{return normalize(vec3(-1.,-p.y,p.x));}case 2u:{return normalize(vec3(p.x,1.,p.y));}case 3u:{return normalize(vec3(p.x,-1.,-p.y));}case 4u:{return normalize(vec3(p.x,-p.y,1.));}default:{return normalize(vec3(-p.x,-p.y,-1.));}}}
@compute @workgroup_size(8,8,1)
fn clouds(@builtin(global_invocation_id) id:vec3<u32>){
 let size=textureDimensions(output);if any(id.xy>=size){return;}
 let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(size);let p=uv*2.-1.;let ray=normalize(w[3].xyz+w[1].xyz*p.x-w[2].xyz*p.y);
 let cloud=march(w[0].xyz,ray,w[4],w[6].xy,w[5].x,32u);
 let haze=1.-smoothstep(-0.03,0.16,ray.y);
 let cool=max(0.,w[4].x-0.25)/0.75;
 let horizon=vec3(0.38-cool*0.18,0.46-cool*0.20,0.52-cool*0.20);
 textureStore(output,vec2<i32>(id.xy),0,vec4(mix(cloud.rgb*w[5].w,horizon,haze),cloud.a*(1.-haze)));
}
@compute @workgroup_size(8,8,1)
fn shadows(@builtin(global_invocation_id) id:vec3<u32>){let p=(vec2<f32>(id.xy)+0.5)/128.*2400.-1200.;let origin=vec3(p.x,0.,p.y);let start=origin+sun_direction()*(420./sun_direction().y);let t=sun_transmittance(start,w[4],w[6].xy);textureStore(output,vec2<i32>(id.xy),0,vec4(t));}
@compute @workgroup_size(8,8,1)
fn specular(@builtin(global_invocation_id) id:vec3<u32>){
 let size=textureDimensions(output);if any(id.xy>=size){return;}
 let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(size);let n=direction(uv,id.z);let rough=1.-f32(size.x)/32.;
 let tangent=normalize(cross(n,select(vec3(0.,1.,0.),vec3(1.,0.,0.),abs(n.y)>0.9)));let bitangent=cross(n,tangent);
 var color=vec3(0.);for(var k=0u;k<4u;k+=1u){let a=f32(k)*2.399;let ray=normalize(n+(tangent*cos(a)+bitangent*sin(a))*rough*0.8);color+=sky(w[0].xyz,ray,w[4],w[6].xy,w[5].x);}
 textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(color*0.25,1.));
}
@compute @workgroup_size(8,8,1)
fn diffuse(@builtin(global_invocation_id) id:vec3<u32>){
 let uv=(vec2<f32>(id.xy)+0.5)/8.;let n=direction(uv,id.z);let tangent=normalize(cross(n,select(vec3(0.,1.,0.),vec3(1.,0.,0.),abs(n.y)>0.9)));let bitangent=cross(n,tangent);
 var color=vec3(0.);for(var k=0u;k<8u;k+=1u){let r=sqrt((f32(k)+0.5)/8.);let a=f32(k)*2.399;let ray=normalize(n*sqrt(1.-r*r)+(tangent*cos(a)+bitangent*sin(a))*r);color+=sky(w[0].xyz,ray,w[4],w[6].xy,w[5].x);}
 textureStore(output,vec2<i32>(id.xy),i32(id.z),vec4(color*0.125,1.));
}
