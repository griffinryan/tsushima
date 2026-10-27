#import bevy_pbr::{mesh_functions, view_transformations::position_world_to_clip}
#import tsushima::wind::{sample_wind, tree_bend, terrain_height}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex, VertexOutput}
#else
#import bevy_pbr::forward_io::{Vertex, VertexOutput}
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage,read> wind:array<vec4<f32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage,read> instances:array<vec4<f32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> settings:vec4<f32>;

@vertex
fn vertex(v:Vertex)->VertexOutput {
    var out:VertexOutput;
    let model=mesh_functions::get_world_from_local(v.instance_index);
    var world=mesh_functions::mesh_position_local_to_world(model,vec4(v.position,1.0));
    var n=vec3(0.0,1.0,0.0);
#ifdef VERTEX_NORMALS
    n=mesh_functions::mesh_normal_local_to_world(v.normal,v.instance_index);
#endif
    var color=v.color;
    if settings.x<0.5 {
        let i=u32(v.uv_b.x)*3u;
        var blade=instances[i];let shape=instances[i+1u];let tint=instances[i+2u];
        let seed_head=shape.w>0.975;
        if seed_head {blade.w*=1.65;}
        let root=mesh_functions::mesh_position_local_to_world(model,vec4(blade.xyz,1.0)).xyz;
        let w=sample_wind(root,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
        let t=v.position.y;
        let bend=(w*0.12+vec3(shape.x,0.0,shape.y)*0.19)*blade.w;
        // Density changes grow/shrink individual blades over distance rather than popping a whole patch.
        let distance_to_camera=distance(root.xz,wind[2].xz);
        let id=u32(v.uv_b.x);
        var visibility=1.0-smoothstep(135.0,160.0,distance_to_camera);
        if id>=512u {visibility*=1.0-smoothstep(24.0,40.0,distance_to_camera);}
        else if id>=128u {visibility*=1.0-smoothstep(65.0,85.0,distance_to_camera);}
        var width=shape.z * (1.0-t*0.96);
        if seed_head {width=0.008+0.09*sin(clamp((t-0.55)/0.45,0.0,1.0)*3.14159);}
        let side=vec3(shape.x,0.0,shape.y);
        world=vec4(root+(vec3(0.0,t*blade.w,0.0)+bend*t*t+side*v.position.x*width)*visibility,1.0);
        let tangent=normalize(vec3(0.0,blade.w,0.0)+bend*2.0*t);
        n=normalize(cross(side,tangent));
        color=vec4(tint.rgb*mix(0.5,1.2,t),1.0);
        if seed_head {color=vec4(mix(color.rgb,vec3(0.64,0.51,0.26),smoothstep(0.5,0.75,t)),1.0);}
    } else if settings.x<2.5 {
        let root=model[3].xyz;
        let local=world.xyz-root;
        world=vec4(world.xyz+tree_bend(local,root,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y),1.0);
        let trunk_wind=sample_wind(root,wind[0].w-0.35,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
        n=normalize(vec3(n.x,n.y-dot(n.xz,trunk_wind.xz)*max(local.y,0.0)*0.0036,n.z));
        if settings.x<1.5 {
            let w=sample_wind(world.xyz,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
            world=vec4(world.xyz+w*(0.018*sin(wind[0].w*3.0+v.position.x*2.4+v.position.z)*v.uv_b.y),1.0);
        }
    } else {
        let i=u32(v.uv_b.x)*3u;
        let p=instances[i];let velocity=instances[i+1u];let leaf_state=instances[i+2u];
        let leaf_time=select(wind[0].w,leaf_state.w,velocity.w>0.5);
        let a=leaf_state.x+leaf_time*1.7;
        let scale=select(0.0,clamp(p.w,0.0,1.0),p.w>0.0);
        var right=vec3(cos(a),sin(a)*0.3,sin(a));
        var up=normalize(vec3(-sin(a)*0.4,cos(a*0.7),cos(a)*0.4));
        if velocity.w>0.5 {
            let normal=normalize(vec3(terrain_height(p.xz-vec2(0.25,0.0))-terrain_height(p.xz+vec2(0.25,0.0)),0.5,terrain_height(p.xz-vec2(0.0,0.25))-terrain_height(p.xz+vec2(0.0,0.25))));
            right=normalize(cross(normal,vec3(sin(a),0.0,cos(a))));
            up=normalize(cross(normal,right));
        }
        world=vec4(p.xyz+(right*v.position.x+up*v.position.y)*scale,1.0);
        n=normalize(cross(right,up));
    }
    out.world_position=world;
    out.position=position_world_to_clip(world.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth=out.position.z;out.position.z=min(out.position.z,1.0);
#endif
#ifdef PREPASS_PIPELINE
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    out.world_normal=n;
#endif
#else
    out.world_normal=n;
#endif
    out.uv=v.uv;out.uv_b=v.uv_b;out.color=color;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index=v.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither=mesh_functions::get_visibility_range_dither_level(v.instance_index,model[3]);
#endif
    return out;
}
