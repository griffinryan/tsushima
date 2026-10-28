@group(0) @binding(0) var<storage,read> visibility:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> irradiance:array<vec4<f32>>;
@group(0) @binding(2) var sky:texture_cube<f32>;
@group(0) @binding(3) var sky_sampler:sampler;
@group(0) @binding(4) var<storage,read> weather:array<vec4<f32>>;
@group(0) @binding(5) var cloud_shadows:texture_2d<f32>;
fn basis(n:vec3<f32>)->array<f32,9>{return array<f32,9>(0.282095,0.488603*n.y,0.488603*n.z,0.488603*n.x,1.092548*n.x*n.y,1.092548*n.y*n.z,0.315392*(3.*n.z*n.z-1.),1.092548*n.x*n.z,0.546274*(n.x*n.x-n.y*n.y));}
var<workgroup> sample_direction:array<vec3<f32>,64>;
var<workgroup> sample_radiance:array<vec3<f32>,64>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>, @builtin(local_invocation_index) lane:u32){
 let streamed=visibility[0].w == -1234.;
 // Every lane participates before any bounds return. Directions and sky samples
 // are identical for all probes and shared once per workgroup.
 let sy=1.-2.*(f32(lane)+0.5)/64.;let angle=f32(lane)*2.3999631;
 let direction=vec3(cos(angle)*sqrt(1.-sy*sy),sy,sin(angle)*sqrt(1.-sy*sy));
 sample_direction[lane]=direction;
 sample_radiance[lane]=textureSampleLevel(sky,sky_sampler,vec3(direction.xy,-direction.z),1.).rgb;
 if sy<0. && !streamed {sample_radiance[lane]=textureSampleLevel(sky,sky_sampler,vec3(0.,1.,0.),4.).rgb*vec3(0.12,0.10,0.065);}
 workgroupBarrier();
 if id.x>=select(2883u,u32(visibility[0].y)*243u,streamed) {return;}
 var probe_index=id.x;
 if streamed {probe_index=u32(visibility[129u+id.x/243u].y)*243u+id.x%243u;}
 let offset=select(probe_index*3u,1153u+probe_index*44u,streamed);
 let a=visibility[offset];let b=visibility[offset+1u];let c=visibility[offset+2u];
// Named accumulators avoid dynamically indexed per-thread arrays on Metal.
 var r0=vec3(0.);
 var r1=vec3(0.);
 var r2=vec3(0.);
 var r3=vec3(0.);
 var r4=vec3(0.);
 var r5=vec3(0.);
 var r6=vec3(0.);
 var r7=vec3(0.);
 var r8=vec3(0.);

 for(var j=0u;j<64u;j+=1u){
  let n=sample_direction[j];let y=n.y;let sh=basis(n);
  let visible=a.x*sh[0]+a.y*sh[1]+a.z*sh[2]+a.w*sh[3]+b.x*sh[4]+b.y*sh[5]+b.z*sh[6]+b.w*sh[7]+c.x*sh[8];
  // Bounded warm ground bounce; this is not baked multi-bounce transport.
  var radiance=sample_radiance[j]*clamp(visible,0.,1.);
  if y<0. && streamed {radiance=vec3(0.);}
  if y<0. && !streamed {radiance=sample_radiance[j]*clamp(a.x/1.77245,0.05,1.);}
  r0+=radiance*sh[0]*(12.566371/64.);
  r1+=radiance*sh[1]*(12.566371/64.);
  r2+=radiance*sh[2]*(12.566371/64.);
  r3+=radiance*sh[3]*(12.566371/64.);
  r4+=radiance*sh[4]*(12.566371/64.);
  r5+=radiance*sh[5]*(12.566371/64.);
  r6+=radiance*sh[6]*(12.566371/64.);
  r7+=radiance*sh[7]*(12.566371/64.);
  r8+=radiance*sh[8]*(12.566371/64.);
 }
 if streamed {
  let probe=visibility[offset+3u].xyz;
  for(var j=0u;j<8u;j++) {
   let sample=offset+4u+j*5u;let position=visibility[sample];if position.w==0. {continue;}
   let normal=visibility[sample+1u];let albedo=visibility[sample+2u];let v=visibility[sample+3u];let v2=visibility[sample+4u];
   let direction=weather[9].xyz;let weights=direction*direction;
   let sun_vis=dot(weights,vec3(select(v.y,v.x,direction.x>=0.),select(v.w,v.z,direction.y>=0.),select(v2.y,v2.x,direction.z>=0.)));
   let uv=(position.xz-position.y*direction.xz/max(0.04,direction.y)+1200.)/2400.;
   let cloud=textureSampleLevel(cloud_shadows,sky_sampler,clamp(uv,vec2(0.),vec2(1.)),0.).r;
   let sun=weather[10].rgb*weather[5].x*max(0.,dot(normal.xyz,direction))*sun_vis*cloud/3.14159265;
   let ambient=textureSampleLevel(sky,sky_sampler,vec3(normal.xy,-normal.z),4.).rgb*albedo.w;
   let incoming=(ambient+sun)*albedo.rgb*weather[12].w;
   let sh=basis(normalize(position.xyz-probe));
   r0+=incoming*normal.w*sh[0];
   r1+=incoming*normal.w*sh[1];
   r2+=incoming*normal.w*sh[2];
   r3+=incoming*normal.w*sh[3];
   r4+=incoming*normal.w*sh[4];
   r5+=incoming*normal.w*sh[5];
   r6+=incoming*normal.w*sh[6];
   r7+=incoming*normal.w*sh[7];
   r8+=incoming*normal.w*sh[8];
  }
 }
 irradiance[probe_index*9u+0u]=vec4(r0*1.,1.);
 irradiance[probe_index*9u+1u]=vec4(r1*(2./3.),1.);
 irradiance[probe_index*9u+2u]=vec4(r2*(2./3.),1.);
 irradiance[probe_index*9u+3u]=vec4(r3*(2./3.),1.);
 irradiance[probe_index*9u+4u]=vec4(r4*0.25,1.);
 irradiance[probe_index*9u+5u]=vec4(r5*0.25,1.);
 irradiance[probe_index*9u+6u]=vec4(r6*0.25,1.);
 irradiance[probe_index*9u+7u]=vec4(r7*0.25,1.);
 irradiance[probe_index*9u+8u]=vec4(r8*0.25,1.);
}
