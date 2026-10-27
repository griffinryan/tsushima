#define_import_path tsushima::weather
// All cloud passes use the same world-space density and advection.
@group(0) @binding(2) var noise_texture:texture_3d<f32>;
@group(0) @binding(3) var noise_sampler:sampler;
fn noise3(p:vec3<f32>)->f32 {return textureSampleLevel(noise_texture,noise_sampler,(p+0.5)/64.,0.).r;}
fn density(p:vec3<f32>,weather:vec4<f32>,offset:vec2<f32>)->f32 {
 let h=(p.y-420.)/650.;
 let q=(p-vec3(offset.x*3.,0.,offset.y*3.))*0.0017;
 let shape=noise3(q)*0.65+noise3(q*2.03+13.)*0.25+noise3(q*4.11)*0.1;
 let profile=smoothstep(0.,0.12,h)*(1.-smoothstep(0.55,1.,h));
 return max(0.,shape-((1.-weather.x)*0.55+0.28))*profile*weather.y*0.012;
}
fn sun_direction()->vec3<f32> {return normalize(vec3(-0.65,0.42,-0.55));}
fn sun_transmittance(p:vec3<f32>,w:vec4<f32>,offset:vec2<f32>)->f32 {
 var optical=0.;for(var i=0u;i<6u;i+=1u){optical+=density(p+sun_direction()*(f32(i)+0.5)*150.,w,offset)*150.;}return exp(-optical);
}
// RGB is premultiplied radiance in cd/m², alpha is transmittance.
fn march(origin:vec3<f32>,ray:vec3<f32>,w:vec4<f32>,offset:vec2<f32>,sun:f32,steps:u32)->vec4<f32>{
 if ray.y<=0.01 {return vec4(0.,0.,0.,1.);}
 let start=max(0.,(420.-origin.y)/ray.y);let end=min(18000.,(1070.-origin.y)/ray.y);
 if end<=start {return vec4(0.,0.,0.,1.);}
 let step=(end-start)/f32(steps);var trans=1.;var light=vec3(0.);
 let mu=dot(ray,sun_direction());let silver=pow(max(mu,0.),12.)*1.8;
 for(var i=0u;i<steps;i+=1u){
  let p=origin+ray*(start+(f32(i)+0.5)*step);let d=density(p,w,offset);
  if d>0.00001 {
   let opacity=1.-exp(-d*step);let sun_t=sun_transmittance(p,w,offset);
   let ambient=vec3(0.46,0.56,0.69)*(1800.+1800.*(1.-w.x))*(0.65+0.55*noise3(p*0.003));
   let direct=vec3(1.,0.86,0.71)*sun*0.08*(sun_t*(0.6+silver)+0.10);
   light+=trans*opacity*(ambient+direct+w.w*vec3(10000.,12500.,16000.));trans*=1.-opacity;
   if trans<0.015 {break;}
  }
 }
 let horizon=smoothstep(0.01,0.10,ray.y);
 return vec4(light*horizon,mix(1.,trans,horizon));
}
fn clear_sky(ray:vec3<f32>)->vec3<f32>{return mix(vec3(5000.,6000.,6800.),vec3(1600.,3300.,6500.),sqrt(max(ray.y,0.)));}
fn sky(origin:vec3<f32>,ray:vec3<f32>,w:vec4<f32>,offset:vec2<f32>,sun:f32)->vec3<f32>{
 if ray.y<0. {return vec3(240.,280.,170.)*(1.-w.x*0.7);}
 let cloud=march(origin,ray,w,offset,sun,12u);return cloud.rgb+clear_sky(ray)*cloud.a;
}
