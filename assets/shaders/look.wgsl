@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var base_grid:texture_2d<f32>;
@group(0) @binding(2) var wide_base:texture_2d<f32>;
@group(0) @binding(3) var linear_sampler:sampler;
@group(0) @binding(4) var<storage,read> settings:array<vec4<f32>>;
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{let p=vec2(f32((i<<1u)&2u),f32(i&2u));return vec4(p*2.-1.,0.,1.);}
fn lum(c:vec3<f32>)->f32{return dot(c,vec3(0.2126,0.7152,0.0722));}
fn log_lum(c:vec3<f32>)->f32{return log2(max(0.000001,lum(c)));}
@fragment fn grid(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 let layer=floor(p.y/64.);let uv=vec2(p.x,p.y-layer*64.)/vec2(128.,64.);
 var sum=vec2(0.);
 for(var y=0;y<2;y++){for(var x=0;x<2;x++){
  let l=log_lum(textureSampleLevel(source,linear_sampler,uv+(vec2(f32(x),f32(y))-0.5)/vec2(256.,128.),0.).rgb);
  let z=clamp((l+12.)*15./20.,0.,15.);let w=max(0.,1.-abs(z-layer));sum+=vec2(l,1.)*w;
 }}return vec4(sum,0.,1.);
}
fn grid_blur(p:vec2<f32>,axis:vec2<f32>)->vec4<f32>{
 let layer=floor(p.y/64.);var sum=vec4(0.);var weight=0.;
 for(var i=-8;i<=8;i++) {let w=exp(-f32(i*i)/18.);let q=clamp(p+axis*f32(i),vec2(0.5,layer*64.+0.5),vec2(127.5,layer*64.+63.5));sum+=textureSampleLevel(source,linear_sampler,q/vec2(128.,1024.),0.)*w;weight+=w;}
 return sum/weight;
}
@fragment fn grid_x(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return grid_blur(p.xy,vec2(1.,0.));}
@fragment fn grid_y(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return grid_blur(p.xy,vec2(0.,1.));}
@fragment fn wide(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 var l=0.;for(var y=0;y<4;y++){for(var x=0;x<4;x++){l+=log_lum(textureSampleLevel(source,linear_sampler,(p.xy+(vec2(f32(x),f32(y))-1.5)/4.)/vec2(64.,32.),0.).rgb);}}
 return vec4(l/16.,0.,0.,1.);
}
fn wide_blur(p:vec2<f32>,axis:vec2<f32>)->vec4<f32>{var sum=vec4(0.);var weight=0.;for(var i=-13;i<=13;i++){let w=exp(-f32(i*i)/50.);sum+=textureSampleLevel(source,linear_sampler,(p+axis*f32(i))/vec2(64.,32.),0.)*w;weight+=w;}return sum/weight;}
@fragment fn wide_x(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return wide_blur(p.xy,vec2(1.,0.));}
@fragment fn wide_y(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return wide_blur(p.xy,vec2(0.,1.));}
fn bilateral(uv:vec2<f32>,l:f32)->f32{
 let z=clamp((l+12.)*15./20.,0.,15.);let lo=floor(z);let hi=min(15.,lo+1.);let xy=clamp(uv*vec2(128.,64.),vec2(0.5),vec2(127.5,63.5));
 let a=textureSampleLevel(base_grid,linear_sampler,vec2(xy.x,xy.y+lo*64.)/vec2(128.,1024.),0.).rg;
 let b=textureSampleLevel(base_grid,linear_sampler,vec2(xy.x,xy.y+hi*64.)/vec2(128.,1024.),0.).rg;
 let v=mix(a,b,fract(z));return select(l,v.x/max(v.y,0.00001),v.y>0.00001);
}
fn bspline(x:f32)->vec4<f32>{let a=1.-x;return vec4(a*a*a,3.*x*x*x-6.*x*x+4.,-3.*x*x*x+3.*x*x+3.*x+1.,x*x*x)/6.;}
// Four bilinear fetches exactly reconstruct the separable 16-tap cubic B-spline.
fn gaussian_base(uv:vec2<f32>)->f32 {
 let p=uv*vec2(64.,32.)-0.5;let f=fract(p);let wx=bspline(f.x);let wy=bspline(f.y);
 let gx=vec2(wx.x+wx.y,wx.z+wx.w);let gy=vec2(wy.x+wy.y,wy.z+wy.w);
 let hx=vec2(-1.+wx.y/gx.x,1.+wx.w/gx.y)+floor(p.x)+0.5;
 let hy=vec2(-1.+wy.y/gy.x,1.+wy.w/gy.y)+floor(p.y)+0.5;
 let a=textureSampleLevel(wide_base,linear_sampler,vec2(hx.x,hy.x)/vec2(64.,32.),0.).r;
 let b=textureSampleLevel(wide_base,linear_sampler,vec2(hx.y,hy.x)/vec2(64.,32.),0.).r;
 let c=textureSampleLevel(wide_base,linear_sampler,vec2(hx.x,hy.y)/vec2(64.,32.),0.).r;
 let d=textureSampleLevel(wide_base,linear_sampler,vec2(hx.y,hy.y)/vec2(64.,32.),0.).r;
 return dot(vec2(a*gx.x+b*gx.y,c*gx.x+d*gx.y),gy);
}
fn curve(v:vec3<f32>)->vec3<f32>{return (v*(2.51*v+0.03))/(v*(2.43*v+0.59)+0.14);}
@fragment fn finish(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 let uv=p.xy/vec2<f32>(textureDimensions(source));let original=max(textureSampleLevel(source,linear_sampler,uv,0.).rgb,vec3(0.));var c=original;
 let l=log_lum(c);let base=mix(bilateral(uv,l),gaussian_base(uv),0.6);let middle=log2(0.18);
 let out_l=settings[11].y*(base-middle)+settings[11].z*(l-base)+middle;
 c*=exp2(clamp(out_l-l,-4.,4.));
 // Patry's cone gain / opponent-space rod contribution with an approximate RGB receptor fit.
 let scene=original/max(settings[5].w,0.000000000001);
 let lms=mat3x3(settings[23].xyz,settings[24].xyz,settings[25].xyz)*scene;
 let rod=dot(scene,vec3(0.08,0.72,0.20));
 let k=vec3(0.2,0.2,0.29);let m=vec3(0.63721,0.39242,1.6064);
 let gain=inverseSqrt(vec3(1.)+0.33*(lms+k*rod)/m);
 let delta=mat3x3(settings[26].xyz,settings[27].xyz,settings[28].xyz)*(k/m*gain*rod);
 let night=settings[11].w*(1.-smoothstep(0.02,2.,lum(scene)));
 c=max(vec3(0.),c+delta*settings[5].w*night*0.02);
 c=mat3x3(settings[13].xyz,settings[14].xyz,settings[15].xyz)*c;
 let to_work=mat3x3(settings[17].xyz,settings[18].xyz,settings[19].xyz);
 let from_work=mat3x3(settings[20].xyz,settings[21].xyz,settings[22].xyz);
 c=from_work*curve(max(to_work*c,vec3(0.)));
 // Compress out-of-gamut colors toward neutral instead of clipping individual hues.
 let neutral=clamp(lum(c),0.,1.);var saturation=1.;
 for(var i=0;i<3;i++){if c[i]<0. {saturation=min(saturation,neutral/max(0.00001,neutral-c[i]));}if c[i]>1. {saturation=min(saturation,(1.-neutral)/max(0.00001,c[i]-neutral));}}
 c=mix(vec3(neutral),c,saturation);
 return vec4(clamp(c,vec3(0.),vec3(1.)),1.);
}
