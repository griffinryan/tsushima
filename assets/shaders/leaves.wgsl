#import tsushima::wind::{sample_wind, terrain_height, tree_bend, branch_rotation}
@group(0) @binding(0) var<storage,read> wind:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> particles:array<vec4<f32>>;
@group(0) @binding(2) var<storage,read> emitters:array<vec4<f32>>;
fn hash(x:u32)->u32 {var n=x;n^=n>>16u;n*=0x7feb352du;n^=n>>15u;n*=0x846ca68bu;return n^(n>>16u);}
fn rand(x:u32)->f32{return f32(hash(x)>>8u)/16777216.0;}
@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x*3u;
    if id.x==0u {
        for(var k=0u;k<6u;k+=1u) {
            let p=vec3(64.0-f32(k)*31.7,8.0,-32.0+f32(k)*19.1);
            let mode=k%3u;
            let speed=select(select(0.0,5.5,mode==1u),8.0,mode==2u);
            let gust=select(1.1,1.3,mode==2u);
            let turbulence=select(0.35,0.45,mode==2u);
            let a=0.65+f32(k)*0.7;
            particles[1536u+k*2u]=vec4(sample_wind(p-vec3(f32(k)*13.7,0.,-f32(k)*7.1),3.0+f32(k)*2.1,vec2(cos(a),sin(a)),speed,gust,turbulence),1.0);
            particles[1537u+k*2u]=vec4(terrain_height(p.xz),0.0,0.0,1.0);
        }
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
                    let branch=hash(seed+3u)%12u;
                    let variant=u32(emitters[e+1u].y);
                    let a=f32(branch)*2.399+f32(variant);
                    let tree_seed=hash(variant+872u);
                    let height=6.0+rand(tree_seed ^ (branch*0x9e3779b9u))*3.8;
                    let rotation=emitters[e+1u].x;
                    let end=vec3(cos(a)*3.6,height,sin(a)*3.6);
                    let offset=vec3(rand(seed+8u)-0.5,rand(seed+9u)-0.5,rand(seed+10u)-0.5);
                    let raw=(end+offset)*root.w;
                    let local=vec3(cos(rotation)*raw.x+sin(rotation)*raw.z,raw.y,-sin(rotation)*raw.x+cos(rotation)*raw.z);
                    let pivot_raw=vec3(0.25,3.0+f32(branch)*0.30,0.1)*root.w;
                    let pivot=vec3(cos(rotation)*pivot_raw.x+sin(rotation)*pivot_raw.z,pivot_raw.y,-sin(rotation)*pivot_raw.x+cos(rotation)*pivot_raw.z);
                    let w=sample_wind(root.xyz-vec3(wind[5].x,0.,wind[5].y),wind[0].w-0.55,wind[0].xy,wind[0].z,wind[1].x,0.0);
                    let posed=pivot+branch_rotation(local-pivot,w,wind[0].w,(f32(branch)+1.0)*1.7,wind[3].w);
                    p=vec4(root.xyz+posed+tree_bend(posed,root.xyz,wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y,wind[3].z,wind[5].xy),14.0);
                    velocity=vec4(sample_wind(p.xyz-vec3(wind[5].x,0.,wind[5].y),wind[0].w,wind[0].xy,wind[0].z,wind[1].x,wind[1].y)*0.2,0.0);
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
                let w=sample_wind(p.xyz-vec3(wind[5].x,0.,wind[5].y),wind[0].w-leaf_state.z,wind[0].xy,wind[0].z,wind[1].x,wind[1].y);
                let flutter=vec3(sin(leaf_state.x+wind[0].w*4.1),0.0,cos(leaf_state.x+wind[0].w*3.3))*0.8;
                velocity=vec4(velocity.xyz+((w-velocity.xyz)*1.4+vec3(0.0,-2.2,0.0)+flutter)*dt,0.0);
                p=vec4(p.xyz+velocity.xyz*dt,p.w);
            }
        }
    }
    particles[i]=p;particles[i+1u]=velocity;particles[i+2u]=leaf_state;
}
