#define_import_path tsushima::sky_visibility
#import tsushima::wind::terrain_height
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var<storage,read> visibility:array<vec4<f32>>;
fn visibility_at(cell:vec3<u32>,n:vec3<f32>)->f32 {
 let i=((cell.z*31u+cell.y)*31u+cell.x)*3u;
 let a=visibility[i];let b=visibility[i+1u];let c=visibility[i+2u];
 // Cosine convolution divided by pi; SH ringing is bounded below.
 return a.x*0.282095+dot(a.yzw,vec3(n.y,n.z,n.x))*0.488603*(2./3.)+
  (b.x*1.092548*n.x*n.y+b.y*1.092548*n.y*n.z+b.z*0.315392*(3.*n.z*n.z-1.)+b.w*1.092548*n.x*n.z+c.x*0.546274*(n.x*n.x-n.y*n.y))*0.25;
}
fn sky_visibility(p:vec3<f32>,n:vec3<f32>)->f32 {
 let uv=(p.xz-vec2(180.,-370.))/8.;
 let border=min(min(uv.x,30.-uv.x),min(uv.y,30.-uv.y));
 if border<=0. {return 1.;}
 let h=p.y-terrain_height(p.xz);
 let z=select(clamp((h-1.5)/8.5,0.,1.),1.+clamp((h-10.)/20.,0.,1.),h>10.);
 let q=vec3(clamp(uv,vec2(0.),vec2(29.999)),min(z,1.999));
 let lo=vec3<u32>(floor(q));let f=fract(q);var result=0.;
 for(var k=0u;k<8u;k+=1u){let bit=vec3(k&1u,(k>>1u)&1u,(k>>2u)&1u);let w=mix(1.-f,f,vec3<f32>(bit));result+=visibility_at(lo+bit,n)*w.x*w.y*w.z;}
 // Compare to an unoccluded upper hemisphere; keep a small bounded ground bounce.
 let open=max(0.12,0.5+0.5*n.y);
 return mix(1.,clamp(result/open,0.06,1.),smoothstep(0.,2.,border));
}
@group(#{MATERIAL_BIND_GROUP}) @binding(112) var<storage,read> irradiance:array<vec4<f32>>;
fn irradiance_at(cell:vec3<u32>,n:vec3<f32>)->vec3<f32> {
 let i=((cell.z*31u+cell.y)*31u+cell.x)*9u;
 let sh=array<f32,9>(0.282095,0.488603*n.y,0.488603*n.z,0.488603*n.x,1.092548*n.x*n.y,1.092548*n.y*n.z,0.315392*(3.*n.z*n.z-1.),1.092548*n.x*n.z,0.546274*(n.x*n.x-n.y*n.y));
 var result=vec3(0.);for(var k=0u;k<9u;k+=1u){result+=irradiance[i+k].rgb*sh[k];}return max(vec3(0.),result);
}
fn local_irradiance(p:vec3<f32>,n:vec3<f32>)->vec4<f32> {
 let uv=(p.xz-vec2(180.,-370.))/8.;let border=min(min(uv.x,30.-uv.x),min(uv.y,30.-uv.y));
 if border<=0. {return vec4(0.);}
 let h=p.y-terrain_height(p.xz);let z=select(clamp((h-1.5)/8.5,0.,1.),1.+clamp((h-10.)/20.,0.,1.),h>10.);
 let q=vec3(clamp(uv,vec2(0.),vec2(29.999)),min(z,1.999));let lo=vec3<u32>(floor(q));let f=fract(q);var result=vec3(0.);
 for(var k=0u;k<8u;k+=1u){let bit=vec3(k&1u,(k>>1u)&1u,(k>>2u)&1u);let w=mix(1.-f,f,vec3<f32>(bit));result+=irradiance_at(lo+bit,n)*w.x*w.y*w.z;}
 return vec4(result,smoothstep(0.,2.,border));
}
