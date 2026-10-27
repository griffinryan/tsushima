#define_import_path tsushima::sky_visibility
#import tsushima::wind::terrain_height
#import tsushima::weather_material::weather
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var<storage,read> visibility:array<vec4<f32>>;
fn visibility_at(cell:vec3<u32>,n:vec3<f32>)->f32 {
 let i=((cell.z*31u+cell.y)*31u+cell.x)*3u;
 let a=visibility[i];let b=visibility[i+1u];let c=visibility[i+2u];
 // Cosine convolution divided by pi; SH ringing is bounded below.
 return a.x*0.282095+dot(a.yzw,vec3(n.y,n.z,n.x))*0.488603*(2./3.)+
  (b.x*1.092548*n.x*n.y+b.y*1.092548*n.y*n.z+b.z*0.315392*(3.*n.z*n.z-1.)+b.w*1.092548*n.x*n.z+c.x*0.546274*(n.x*n.x-n.y*n.y))*0.25;
}
fn legacy_visibility(p:vec3<f32>,n:vec3<f32>)->f32 {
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
fn legacy_irradiance(p:vec3<f32>,n:vec3<f32>)->vec4<f32> {
 let uv=(p.xz-vec2(180.,-370.))/8.;let border=min(min(uv.x,30.-uv.x),min(uv.y,30.-uv.y));
 if border<=0. {return vec4(0.);}
 let h=p.y-terrain_height(p.xz);let z=select(clamp((h-1.5)/8.5,0.,1.),1.+clamp((h-10.)/20.,0.,1.),h>10.);
 let q=vec3(clamp(uv,vec2(0.),vec2(29.999)),min(z,1.999));let lo=vec3<u32>(floor(q));let f=fract(q);var result=vec3(0.);
 for(var k=0u;k<8u;k+=1u){let bit=vec3(k&1u,(k>>1u)&1u,(k>>2u)&1u);let w=mix(1.-f,f,vec3<f32>(bit));result+=irradiance_at(lo+bit,n)*w.x*w.y*w.z;}
 return vec4(result,smoothstep(0.,2.,border));
}

fn tile_slot(key:vec2<f32>)->i32 {
 if any(key<vec2(-16.)) || any(key>vec2(15.)) {return -1;}
 let cell=vec2<u32>(key+16.);return i32(visibility[129u+cell.y*32u+cell.x].x)-1;
}
fn tile_fade(slot:i32)->f32 {if slot<0 {return 0.;}return smoothstep(0.,0.5,weather[16].x-visibility[1u+u32(slot)].w);}
fn tile_blend(p:vec3<f32>,slot:i32)->f32 {
 let key=floor(p.xz/64.);let local=p.xz-key*64.;var fade=tile_fade(slot);
 // Only taper where a neighbor has not reached the same readiness; shared border probes match.
 let dirs=array<vec2<f32>,4>(vec2(-1.,0.),vec2(1.,0.),vec2(0.,-1.),vec2(0.,1.));
 let distance=array<f32,4>(local.x,64.-local.x,local.y,64.-local.y);
 for(var i=0u;i<4u;i++){let adjacent=tile_fade(tile_slot(key+dirs[i]));fade=min(fade,mix(adjacent,1.,smoothstep(0.,16.,distance[i])));}
 return fade;
}
fn probe_position(p:vec3<f32>)->vec3<f32>{
 let h=p.y-terrain_height(p.xz);let z=select(clamp((h-1.5)/8.5,0.,1.),1.+clamp((h-10.)/20.,0.,1.),h>10.);
 return vec3(clamp((p.xz-floor(p.xz/64.)*64.)/8.,vec2(0.),vec2(7.99999)),min(z,1.99999));
}
fn streamed_sample(p:vec3<f32>,n:vec3<f32>,radiance:bool)->vec4<f32>{
 let slot=tile_slot(floor(p.xz/64.));if slot<0 {return vec4(0.);}
 let q=probe_position(p);let lo=vec3<u32>(floor(q));let f=fract(q);var result=vec3(0.);
 let sh=array<f32,9>(0.282095,0.488603*n.y,0.488603*n.z,0.488603*n.x,1.092548*n.x*n.y,1.092548*n.y*n.z,0.315392*(3.*n.z*n.z-1.),1.092548*n.x*n.z,0.546274*(n.x*n.x-n.y*n.y));
 for(var k=0u;k<8u;k++){
  let bit=vec3(k&1u,(k>>1u)&1u,(k>>2u)&1u);let cell=lo+bit;let w=mix(1.-f,f,vec3<f32>(bit));let probe=u32(slot)*243u+(cell.z*9u+cell.y)*9u+cell.x;var value=vec3(0.);
  if radiance {for(var j=0u;j<9u;j++){value+=irradiance[probe*9u+j].rgb*sh[j];}}
  else {let off=1153u+probe*44u;let a=visibility[off];let b=visibility[off+1u];let c=visibility[off+2u];let coeff=array<f32,9>(a.x,a.y,a.z,a.w,b.x,b.y,b.z,b.w,c.x);for(var j=0u;j<9u;j++){let cosine=select(select(0.25,2./3.,j<4u),1.,j==0u);value+=vec3(coeff[j]*sh[j]*cosine);}}
  result+=max(value,vec3(0.))*w.x*w.y*w.z;
 }
 return vec4(result,tile_blend(p,slot));
}
fn sky_visibility(p:vec3<f32>,n:vec3<f32>)->f32 {
 if visibility[0].w != -1234. {return legacy_visibility(p,n);}
 let v=streamed_sample(p,n,false);return mix(1.,clamp(v.x/max(0.12,0.5+0.5*n.y),0.,1.),v.w);
}
fn local_irradiance(p:vec3<f32>,n:vec3<f32>)->vec4<f32> {
 if visibility[0].w != -1234. {return legacy_irradiance(p,n);}
 return streamed_sample(p,n,true);
}
