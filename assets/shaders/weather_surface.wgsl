#import bevy_pbr::{forward_io::{VertexOutput,FragmentOutput},pbr_fragment::pbr_input_from_standard_material,pbr_functions::{alpha_discard,main_pass_post_lighting_processing}}
#import tsushima::weather_lighting::apply_pbr_lighting
#import tsushima::weather_material::{weather,cloud_shadow}
#import tsushima::sky_visibility::sky_visibility
#import bevy_pbr::{shadows::cascade_debug_visualization,mesh_view_bindings::view}
#ifdef VISIBILITY_RANGE_DITHER
#import bevy_pbr::pbr_functions::visibility_range_dither
#endif
@fragment fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
#ifdef VISIBILITY_RANGE_DITHER
 visibility_range_dither(in.position,in.visibility_range_dither);
#endif
 var pbr=pbr_input_from_standard_material(in,front);
 pbr.material.base_color=alpha_discard(pbr.material,pbr.material.base_color);
#ifdef VERTEX_COLORS
 pbr.diffuse_occlusion*=vec3(clamp(in.color.a,0.1,1.));
 pbr.material.base_color.a=1.;
#endif
 let wet=weather[4].z;
 pbr.material.base_color=vec4(pbr.material.base_color.rgb*(1.-0.18*wet),pbr.material.base_color.a);
 pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.52,wet);
 pbr.material.reflectance=mix(pbr.material.reflectance,vec3(0.35),wet);
 var out:FragmentOutput;
 if weather[8].y>0.5 {
  var debug_color=vec3(0.);
  switch u32(weather[8].y) {
   case 1u: {debug_color=pbr.N*0.5+0.5;}
   case 2u: {debug_color=vec3(sky_visibility(in.world_position.xyz,pbr.N));}
   case 3u: {debug_color=vec3(cloud_shadow(in.world_position.xyz));}
   default: {debug_color=cascade_debug_visualization(vec3(1.),0u,(view.view_from_world*in.world_position).z);}
  }
  out.color=vec4(debug_color,1.);return out;
 }
 out.color=apply_pbr_lighting(pbr);out.color=main_pass_post_lighting_processing(pbr,out.color);return out;
}
