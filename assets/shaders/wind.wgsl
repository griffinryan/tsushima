#define_import_path tsushima::wind

fn wind_hash(x:u32)->u32 {
    var h=x; h^=h>>16u; h*=0x7feb352du; h^=h>>15u; h*=0x846ca68bu; return h^(h>>16u);
}
fn gradient(cell:vec2<i32>)->vec2<f32> {
    let h=wind_hash(bitcast<u32>(cell.x)*73856093u ^ bitcast<u32>(cell.y)*19349663u)&3u;
    return vec2(select(1.0,-1.0,(h&1u)!=0u),select(1.0,-1.0,(h&2u)!=0u));
}
fn wind_noise(p:vec2<f32>)->f32 {
    let cell=vec2<i32>(floor(p)); let f=fract(p);
    let u=f*f*f*(f*(f*6.0-15.0)+10.0);
    let a=dot(gradient(cell),f);
    let b=dot(gradient(cell+vec2(1,0)),f-vec2(1.0,0.0));
    let c=dot(gradient(cell+vec2(0,1)),f-vec2(0.0,1.0));
    let d=dot(gradient(cell+vec2(1,1)),f-vec2(1.0,1.0));
    return mix(mix(a,b,u.x),mix(c,d,u.x),u.y);
}
fn sample_wind(p: vec3<f32>, time: f32, direction: vec2<f32>, speed: f32, gust_strength: f32, turbulence: f32) -> vec3<f32> {
    let q=p.xz-direction*time*speed;
    let broad=wind_noise(q*0.045)*1.5;
    let fine=wind_noise(q*0.23+vec2(19.7))*turbulence;
    let strength=max(0.15,1.0+gust_strength*broad);
    let v=(direction*strength+vec2(-direction.y,direction.x)*fine)*speed;
    return vec3(v.x,0.0,v.y);
}
fn rotate_axis(p:vec3<f32>, axis:vec3<f32>, a:f32)->vec3<f32> {
    return p*cos(a)+cross(axis,p)*sin(a)+axis*dot(axis,p)*(1.0-cos(a));
}
fn branch_rotation(p:vec3<f32>, w:vec3<f32>, time:f32, phase:f32, response:f32)->vec3<f32> {
    let axis=normalize(vec3(w.z,0.0,-w.x)+vec3(0.00001,0.0,0.0));
    let angle=clamp(length(w)*0.033*response*(0.7+0.3*sin(time*1.6+phase)),0.0,0.35);
    return rotate_axis(p,axis,angle);
}
fn terrain_height(p: vec2<f32>) -> f32 {
    return 12.0 * sin(p.x * 0.008 + 0.4) * cos(p.y * 0.006)
        + 5.0 * sin(p.y * 0.018 + p.x * 0.009)
        + 1.8 * sin(p.x * 0.041) * sin(p.y * 0.037)
        + 0.22 * sin(p.x * 0.19 + p.y * 0.13);
}
fn tree_bend(local:vec3<f32>, root:vec3<f32>, time:f32, direction:vec2<f32>, speed:f32, gust:f32, turbulence:f32, response:f32, correction:vec2<f32>) -> vec3<f32> {
    let w=sample_wind(root-vec3(correction.x,0.,correction.y),time-0.35,direction,speed,gust,0.0);
    let axis=normalize(vec3(w.z,0.0,-w.x)+vec3(0.00001,0.0,0.0));
    let phase=root.x*0.13+root.z*0.17;
    let a=clamp(length(w)*0.016*response*(0.85+0.15*sin(time*1.1+phase)),0.0,0.20);
    let angle=a*smoothstep(0.0,7.0,max(local.y,0.0));
    return rotate_axis(local,axis,angle)-local;
}
