// Original StateCraft water shading. Techniques: multiscale animated normals,
// Schlick Fresnel, GGX sun glints, depth attenuation and procedural sky reflection.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var ripple: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var ripple_sampler: sampler;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p,vec2<f32>(127.1,311.7)))*43758.5453);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2<f32>(1.0,0.0)),u.x),
               mix(hash(i+vec2<f32>(0.0,1.0)),hash(i+vec2<f32>(1.0,1.0)),u.x),u.y);
}
fn sky(ray: vec3<f32>) -> vec3<f32> {
    let horizon = vec3<f32>(0.55,0.67,0.74);
    let zenith = vec3<f32>(0.16,0.32,0.50);
    let cloud = smoothstep(0.49,0.79,noise(ray.xz*5.0+vec2<f32>(params.x*0.002,0.0)));
    return mix(mix(horizon,zenith,pow(clamp(ray.y,0.0,1.0),0.45)),
               vec3<f32>(0.76,0.80,0.81),cloud*0.25);
}
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let p = mesh.world_position.xz;
    let time = params.x;
    // Independent speeds, scales and directions prevent a sliding fabric pattern.
    let uv1 = p*0.34+vec2<f32>(time*0.006,time*0.003);
    let uv2 = vec2<f32>(p.y,-p.x)*0.63+vec2<f32>(-time*0.004,time*0.005);
    let n1 = textureSample(ripple,ripple_sampler,uv1).xy*2.0-1.0;
    let n2 = textureSample(ripple,ripple_sampler,uv2).xy*2.0-1.0;
    let swell = vec2<f32>(sin(dot(p,vec2<f32>(1.8,0.7))-time*0.8),
                         sin(dot(p,vec2<f32>(-0.8,2.3))-time*0.63))*0.012;
    let slope = n1*0.9+n2*0.55+swell;
    let n = normalize(vec3<f32>(-slope.x,1.0,-slope.y));
    // StateCraft uses an orthographic camera: all viewing rays are parallel.
    let v = normalize(view.world_from_view[2].xyz);
    let nv = clamp(dot(n,v),0.001,1.0);
    let fresnel = 0.0204+0.9796*pow(1.0-nv,5.0);
    let reflected = sky(reflect(-v,n));
    let coast = mesh.color.x;
    let depth = 0.65+coast*11.0;
    let attenuation = exp(-vec3<f32>(0.38,0.13,0.065)*depth);
    let bottom = vec3<f32>(0.12,0.25,0.25)*attenuation;
    let body = vec3<f32>(0.025,0.052,0.095)*(1.0-attenuation);
    let water = bottom+body;
    let sun = normalize(vec3<f32>(-0.52,0.75,-0.40));
    let half_vector = normalize(sun+v);
    let nh = max(dot(n,half_vector),0.0);
    let nl = max(dot(n,sun),0.001);
    let roughness = 0.16+min(length(fwidth(n))*0.7,0.16);
    let a2 = roughness*roughness*roughness*roughness;
    let d = a2/(3.14159265*pow(nh*nh*(a2-1.0)+1.0,2.0));
    let k = (roughness+1.0)*(roughness+1.0)/8.0;
    let geometry = (nv/(nv*(1.0-k)+k))*(nl/(nl*(1.0-k)+k));
    let specular = d*geometry*0.0204/(4.0*nv*nl+0.001);
    var color = mix(water,reflected,fresnel)+vec3<f32>(1.0,0.91,0.74)*min(specular*nl*0.16,0.18);
    // Fine broken wash, restricted to the coast; no solid concentric blue shelves.
    let wash = 0.5+0.5*sin(coast*38.0-time*1.2+noise(p*6.0)*3.0);
    let foam = (1.0-smoothstep(0.015,0.12,coast))*smoothstep(0.6,0.95,wash)*0.28;
    color = mix(color,vec3<f32>(0.58,0.69,0.67),foam);
    return vec4<f32>(color,1.0);
}
