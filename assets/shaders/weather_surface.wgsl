#import bevy_pbr::{forward_io::{VertexOutput,FragmentOutput},pbr_fragment::pbr_input_from_standard_material,pbr_functions::{alpha_discard,main_pass_post_lighting_processing}}
#import tsushima::weather_lighting::apply_pbr_lighting
#import tsushima::weather_material::weather
#ifdef VISIBILITY_RANGE_DITHER
#import bevy_pbr::pbr_functions::visibility_range_dither
#endif
@fragment fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
#ifdef VISIBILITY_RANGE_DITHER
 visibility_range_dither(in.position,in.visibility_range_dither);
#endif
 var pbr=pbr_input_from_standard_material(in,front);
 pbr.material.base_color=alpha_discard(pbr.material,pbr.material.base_color);
 let wet=weather[4].z;
 pbr.material.base_color=vec4(pbr.material.base_color.rgb*(1.-0.18*wet),pbr.material.base_color.a);
 pbr.material.perceptual_roughness=mix(pbr.material.perceptual_roughness,0.52,wet);
 pbr.material.reflectance=mix(pbr.material.reflectance,vec3(0.35),wet);
 var out:FragmentOutput;out.color=apply_pbr_lighting(pbr);out.color=main_pass_post_lighting_processing(pbr,out.color);return out;
}
