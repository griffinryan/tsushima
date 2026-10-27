#import bevy_pbr::{forward_io::{Vertex,VertexOutput},view_transformations::position_world_to_clip}
#import tsushima::wind::{terrain_height,wind_hash}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<storage,read> w:array<vec4<f32>>;
fn random(i:u32)->f32 {return f32(wind_hash(i)>>8u)/16777216.;}
@vertex fn vertex(v:Vertex)->VertexOutput {
 var out:VertexOutput;let id=u32(v.uv_b.x);let time=w[0].w;let camera=w[0].xyz;
 let seed=vec2(random(id*3u+7u),random(id*3u+8u));
 let advection=w[6].xy*0.6;
 let xz=camera.xz+(fract((seed*120.+advection-camera.xz)/120.+0.5)-0.5)*120.;
 let ground=terrain_height(xz);let phase=fract(random(id*3u+9u)+time*0.7);
 var position=vec3(xz.x,ground+42.*(1.-phase),xz.y);
 let fall=normalize(vec3(w[6].zw*0.3,-29.).xzy);
 let view=normalize(camera-position);let right=normalize(cross(view,fall));
 var alpha=smoothstep(0.,0.08,w[5].y-random(id+811u))*(1.-smoothstep(42.,58.,distance(xz,camera.xz)));
 if v.uv_b.y<0.5 {
   position+=right*v.position.x*0.014+fall*(v.position.y-0.5)*0.85;
   alpha*=smoothstep(0.,1.,position.y-ground)*0.32;
 } else if v.uv_b.y<1.5 {
   let age=phase*1.42857;let radius=0.05+age*0.55;
   position=vec3(xz.x+v.position.x*radius,ground+0.055,xz.y+(v.position.y*2.-1.)*radius);
   alpha*=max(0.,1.-age/0.23)*0.4;
 } else {
   let segment=f32(id)+v.position.y;
   let index=floor(segment);let bend=mix(random(u32(index)+51u),random(u32(index)+52u),fract(segment))*35.;
   position=vec3(150.+bend+v.position.x*0.7,420.-segment*32.,-350.);
   alpha=w[4].w;
 }
 out.world_position=vec4(position,1.);out.position=position_world_to_clip(position);out.world_normal=vec3(0.,1.,0.);
 // Collapse inactive quads together; do not move individual near-ground vertices.
 if (v.uv_b.y<1.5 && w[5].y<=random(id+811u)) || (v.uv_b.y>0.5 && v.uv_b.y<1.5 && phase*1.42857>=0.23) || (v.uv_b.y>1.5 && w[4].w<=0.001) {out.position=vec4(2.,2.,2.,1.);}
 out.uv=v.uv;out.uv_b=v.uv_b;out.color=vec4(vec3(0.55,0.66,0.78)+w[4].w,alpha);
 return out;
}
@fragment fn fragment(in:VertexOutput)->@location(0) vec4<f32>{
 var alpha=in.color.a;
 if in.uv_b.y>0.5 && in.uv_b.y<1.5 {let r=length(in.uv*2.-1.);alpha*=smoothstep(0.5,0.7,r)*(1.-smoothstep(0.8,1.,r));}
 else {alpha*=1.-abs(in.uv.x*2.-1.);}
 if in.uv_b.y>1.5 {return vec4(vec3(5.,6.,8.),alpha);}
 return vec4(in.color.rgb,alpha);
}
