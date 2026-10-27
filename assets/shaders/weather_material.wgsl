#define_import_path tsushima::weather_material
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var<storage,read> weather:array<vec4<f32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_shadows:texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var cloud_sampler:sampler;
fn cloud_shadow(position:vec3<f32>)->f32 {
 let uv=(position.xz-position.y*weather[9].xz/max(0.04,weather[9].y)+1200.)/2400.;
 let shadow=textureSampleLevel(cloud_shadows,cloud_sampler,clamp(uv,vec2(0.),vec2(1.)),0.).r;
 // Lightning illuminates beneath the cloud deck.
 return mix(max(0.03,shadow),1.,weather[4].w);
}
