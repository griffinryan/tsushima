@group(0) @binding(0) var<storage,read> visibility:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> irradiance:array<vec4<f32>>;
@group(0) @binding(2) var sky:texture_cube<f32>;
@group(0) @binding(3) var sky_sampler:sampler;
fn basis(n:vec3<f32>)->array<f32,9>{return array<f32,9>(0.282095,0.488603*n.y,0.488603*n.z,0.488603*n.x,1.092548*n.x*n.y,1.092548*n.y*n.z,0.315392*(3.*n.z*n.z-1.),1.092548*n.x*n.z,0.546274*(n.x*n.x-n.y*n.y));}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>){
 if id.x>=2883u {return;}
 let a=visibility[id.x*3u];let b=visibility[id.x*3u+1u];let c=visibility[id.x*3u+2u];
 let coeff=array<f32,9>(a.x,a.y,a.z,a.w,b.x,b.y,b.z,b.w,c.x);
 var result:array<vec3<f32>,9>;
 for(var j=0u;j<64u;j+=1u){
  let y=1.-2.*(f32(j)+0.5)/64.;let angle=f32(j)*2.3999631;let n=vec3(cos(angle)*sqrt(1.-y*y),y,sin(angle)*sqrt(1.-y*y));let sh=basis(n);
  var visible=0.;for(var k=0u;k<9u;k+=1u){visible+=coeff[k]*sh[k];}
  // Bounded warm ground bounce; this is not baked multi-bounce transport.
  var radiance=textureSampleLevel(sky,sky_sampler,vec3(n.xy,-n.z),1.).rgb*clamp(visible,0.,1.);
  if y<0. {radiance=textureSampleLevel(sky,sky_sampler,vec3(0.,1.,0.),4.).rgb*vec3(0.12,0.10,0.065)*clamp(a.x/1.77245,0.05,1.);}
  for(var k=0u;k<9u;k+=1u){result[k]+=radiance*sh[k]*(12.566371/64.);}
 }
 for(var k=0u;k<9u;k+=1u){let cosine=select(select(0.25,2./3.,k<4u),1.,k==0u);irradiance[id.x*9u+k]=vec4(result[k]*cosine,1.);}
}
