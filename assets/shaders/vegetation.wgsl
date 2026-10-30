#import bevy_pbr::{mesh_functions, view_transformations::position_world_to_clip, mesh_view_bindings::view}
#import tsushima::wind::{sample_wind, tree_bend, terrain_height, branch_rotation}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex, VertexOutput}
#else
#import bevy_pbr::forward_io::{Vertex, VertexOutput}
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage,read> wind:array<vec4<f32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage,read> instances:array<vec4<f32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> settings:vec4<f32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<uniform> counts:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> fades:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var<uniform> grass_range:vec4<f32>;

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
        let t=v.position.y;
        let distance_to_camera=distance(root.xz,wind[2].xz);
        let id=u32(v.uv_b.x);
        var visibility=1.0-smoothstep(grass_range.x,grass_range.y,distance_to_camera);
        if id>=u32(counts.x) {visibility*=1.0-smoothstep(fades.x,fades.y,distance_to_camera);}
        else if id>=u32(counts.y) {visibility*=1.0-smoothstep(fades.z,fades.w,distance_to_camera);}
#ifdef FOLIAGE_SHADOW_PASS
        // Fade individual casters before the CPU removes the patch. Do not
        // change camera-depth geometry: that would create false contact shadows.
        visibility*=1.-smoothstep(36.,52.,distance_to_camera);
#endif
        // Fully faded blades were degenerate triangles. Skip their deformation
        // in every pass without altering any surviving silhouette or depth.
        if visibility<=0. || blade.w<=0. {out.position=vec4(2.,2.,2.,1.);return out;}
        // Reject only when the complete blade AABB is outside this pass's frustum.
        // Cubic control points lie within height h of the root; maximum compensated
        // half-width is < 0.20 m. The 0.25 m padding covers both grass and seed heads.
        // Using the active view also preserves blades visible only to shadow cameras.
        let clip=view.clip_from_world*vec4(root,1.);
        let extent=(abs(view.clip_from_world[0])+abs(view.clip_from_world[1])+abs(view.clip_from_world[2]))*(blade.w+0.25);
        if clip.x+clip.w < -extent.x-extent.w || clip.w-clip.x < -extent.x-extent.w ||
           clip.y+clip.w < -extent.y-extent.w || clip.w-clip.y < -extent.y-extent.w ||
           clip.z < -extent.z || clip.w-clip.z < -extent.w-extent.z {
            out.position=vec4(2.,2.,2.,1.);return out;
        }
        let w=sample_wind(root-vec3(wind[5].x,0.,wind[5].y),wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
        let phase=shape.w*62.83;
        let sway=sin(wind[0].w*2.6+phase)*0.10*wind[3].y*min(length(w)*0.2,1.0);
        let lean=clamp(length(w)*0.115*wind[3].x+sway,0.0,1.05);
        let along=normalize(w+vec3(shape.x,0.0,shape.y)*0.15);
        // Cubic controls bend the tip downward; the root tangent remains upright.
        let tip=vec3(along.x*sin(lean),cos(lean),along.z*sin(lean))*blade.w;
        let c1=vec3(0.0,blade.w*0.34,0.0);
        let c2=mix(vec3(0.0,blade.w*0.76,0.0),tip,0.5);
        let u=1.0-t;
        let center=3.0*u*u*t*c1+3.0*u*t*t*c2+t*t*t*tip;
        let tangent=normalize(3.0*u*u*c1+6.0*u*t*(c2-c1)+3.0*t*t*(tip-c2)+vec3(0.,0.00001,0.));
        let side=normalize(vec3(shape.x,0.0,shape.y)-tangent*dot(vec3(shape.x,0.0,shape.y),tangent));
        let normal=normalize(cross(side,tangent));
        let view_dir=normalize(wind[2].xyz-root);
        // The depth prepass must match visible blade coverage for contact shadows.
        let coverage=1.0+0.65*smoothstep(fades.x,fades.y,distance_to_camera)
            +0.65*smoothstep(fades.z,fades.w,distance_to_camera);
        let edge=1.0+0.8*pow(1.0-abs(dot(normal,view_dir)),3.0);
        var width=shape.z*(1.0-t*0.98)*coverage*edge;
        if seed_head {width=(0.008+0.075*sin(clamp((t-0.55)/0.45,0.0,1.0)*3.14159))*coverage;}
        world=vec4(root+(center+side*v.position.x*width)*visibility,1.0);
        n=normalize(normal+side*v.position.x*0.25);
        color=vec4(tint.rgb*mix(0.95,1.2,t),mix(0.4,1.,smoothstep(0.,0.65,t)));
        if seed_head {color=vec4(mix(color.rgb,vec3(0.64,0.51,0.26),smoothstep(0.5,0.75,t)),1.0);}
    } else if settings.x<2.5 {
        let root=model[3].xyz;
        var local=world.xyz-root;
        let original=local;
        let w=sample_wind(root-vec3(wind[5].x,0.,wind[5].y),wind[0].w-0.55,wind[0].xy,wind[0].z,wind[1].x,0.0);
        if settings.y<1.5 && v.uv.x>0.0 {
            let pivot=mesh_functions::mesh_position_local_to_world(model,vec4(0.25,v.uv.y,0.1,1.0)).xyz-root;
            local=pivot+branch_rotation(local-pivot,w,wind[0].w,v.uv.x*1.7,wind[3].w);
            n=branch_rotation(n,w,wind[0].w,v.uv.x*1.7,wind[3].w);
        }
        let bend=tree_bend(local,root,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y,wind[3].z,wind[5].xy);
        // Transform surface tangents, then cross them (inverse-transpose normal).
        let tangent_a=normalize(cross(n,select(vec3(0.0,1.0,0.0),vec3(1.0,0.0,0.0),abs(n.y)>0.9)));
        let tangent_b=cross(n,tangent_a);
        let da=tree_bend(local+tangent_a*0.01,root,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y,wind[3].z,wind[5].xy);
        let db=tree_bend(local+tangent_b*0.01,root,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y,wind[3].z,wind[5].xy);
        n=normalize(cross(tangent_a+(da-bend)*100.0,tangent_b+(db-bend)*100.0));
        world=vec4(root+local+bend,1.0);
        if settings.x<1.5 && settings.y<1.5 {
            let flutter=sin(wind[0].w*5.0+v.uv_b.x*1.618+original.x)*0.025*wind[4].x*min(wind[0].z,8.0);
            world=vec4(world.xyz+n*flutter*v.uv_b.y,1.0);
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
#ifdef VERTEX_TANGENTS
    out.world_tangent=vec4(mesh_functions::mesh_normal_local_to_world(v.tangent.xyz,v.instance_index),v.tangent.w);
#endif
#endif
#else
    out.world_normal=n;
#ifdef VERTEX_TANGENTS
    out.world_tangent=vec4(mesh_functions::mesh_normal_local_to_world(v.tangent.xyz,v.instance_index),v.tangent.w);
#endif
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
