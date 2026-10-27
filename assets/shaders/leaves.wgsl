#import tsushima::wind::{sample_wind, terrain_height, tree_bend}
@group(0) @binding(0) var<storage,read> wind:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> particles:array<vec4<f32>>;
@group(0) @binding(2) var<storage,read> emitters:array<vec4<f32>>;
fn hash(x:u32)->u32 {var n=x;n^=n>>16u;n*=0x7feb352du;n^=n>>15u;n*=0x846ca68bu;return n^(n>>16u);}
fn rand(x:u32)->f32{return f32(hash(x)>>8u)/16777216.0;}
@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x*3u;
    if id.x==0u {
        particles[1536u]=vec4(sample_wind(vec3(64.0,8.0,-32.0),3.0,vec2(cos(0.65),sin(0.65)),3.2,0.7,0.3),1.0);
        particles[1537u]=vec4(terrain_height(vec2(64.0,-32.0)),0.0,0.0,1.0);
    }
    var p=particles[i];var velocity=particles[i+1u];var leaf_state=particles[i+2u];
    leaf_state.z+=wind[1].z;
    let dt=1.0/60.0;
    for(var step=0u;step<6u && leaf_state.z>=dt;step+=1u) {
        leaf_state.z-=dt;leaf_state.y+=1.0;
        let seed=hash(id.x*733u+u32(leaf_state.y)*977u);
        if p.w<=0.0 || distance(p.xz,wind[2].xz)>140.0 {
            p.w=0.0;
            if rand(seed)<dt*wind[1].w*0.035 {
                let e=(hash(seed+7u)%16u)*2u;
                let root=emitters[e];
                if root.w>0.0 {
                    let a=rand(seed+3u)*6.283185;
                    let local=vec3(cos(a)*3.5,7.0+rand(seed+5u)*2.0,sin(a)*3.5)*root.w;
                    p=vec4(root.xyz+local+tree_bend(local,root.xyz,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y),14.0);
                    velocity=vec4(sample_wind(p.xyz,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y)*0.2,0.0);
                    leaf_state.x=rand(seed+2u)*6.283185;
                }
            }
        } else {
            p.w-=dt;
            let floor=terrain_height(p.xz)+0.07;
            if p.y<=floor && velocity.y<=0.0 {
                if velocity.w<0.5 {leaf_state.w=wind[0].w;}
                p.y=floor;velocity=vec4(0.0,0.0,0.0,1.0);p.w=min(p.w,2.0);
            } else {
                let w=sample_wind(p.xyz,wind[0].w-leaf_state.z,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
                let flutter=vec3(sin(leaf_state.x+wind[0].w*4.1),0.0,cos(leaf_state.x+wind[0].w*3.3))*0.8;
                velocity=vec4(velocity.xyz+((w-velocity.xyz)*1.4+vec3(0.0,-2.2,0.0)+flutter)*dt,0.0);
                p=vec4(p.xyz+velocity.xyz*dt,p.w);
            }
        }
    }
    particles[i]=p;particles[i+1u]=velocity;particles[i+2u]=leaf_state;
}
