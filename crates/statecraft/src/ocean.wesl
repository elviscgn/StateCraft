// Original StateCraft ocean. Shared travelling-wave field for mesh displacement
// and analytic normals. No offshore whitecaps or point-like glitter highlights.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::view;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>;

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
// Height and its two spatial derivatives. Longer waves travel faster.
fn wave(p: vec2<f32>, direction: vec2<f32>, wavelength: f32, amplitude: f32, t: f32, phase: f32) -> vec3<f32> {
    let d = normalize(direction);
    let k = 6.2831853/wavelength;
    let angle = dot(p,d)*k-sqrt(0.11*k)*t+phase;
    let s = sin(angle);
    let c = cos(angle);
    return vec3<f32>(amplitude*(c+0.22*(2.0*c*c-1.0)),
                     -amplitude*k*d*s*(1.0+0.88*c));
}
fn swells(p: vec2<f32>, t: f32) -> vec3<f32> {
    return wave(p,vec2<f32>(0.92,0.38),2.1,0.023,t,0.0)
         + wave(p,vec2<f32>(0.73,0.68),1.43,0.012,t,2.2)
         + wave(p,vec2<f32>(0.99,-0.13),0.93,0.006,t,4.7);
}
@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let v = decompress_vertex(input,input.instance_index);
    let matrix = mesh_functions::get_world_from_local(input.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(matrix,vec4<f32>(v.position,1.0));
    let shore_fade = smoothstep(0.02,0.45,v.color.x);
    let swell = swells(world.xz,params.x)*shore_fade;
    world.y += swell.x;
    var out: VertexOutput;
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
    out.world_normal = normalize(vec3<f32>(-swell.y,1.0,-swell.z));
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_TANGENTS)
    out.world_tangent = vec4<f32>(1.0,0.0,0.0,-1.0);
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
    return out;
}
fn sky(ray: vec3<f32>) -> vec3<f32> {
    let horizon = vec3<f32>(0.40,0.52,0.64);
    let zenith = vec3<f32>(0.10,0.23,0.40);
    let cloud = smoothstep(0.45,0.8,noise(ray.xz*3.0+vec2<f32>(params.x*0.001,0.0)));
    return mix(mix(horizon,zenith,pow(clamp(ray.y,0.0,1.0),0.5)),
               vec3<f32>(0.52,0.60,0.66),cloud*0.22);
}
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let p = mesh.world_position.xz;
    let t = params.x;
    let coast = mesh.color.x;
    let shore_fade = smoothstep(0.02,0.45,coast);
    let swell = swells(p,t);
    // Small wave trains follow the wind with a weaker crossing swell. Their
    // continuously changing phases form connected crests rather than dots.
    let footprint = max(length(dpdx(p)),length(dpdy(p)));
    var detail_slope = vec2<f32>(0.0);
    for (var i = 0u; i < 24u; i += 1u) {
        let f = f32(i);
        let wavelength = 0.62*pow(0.81,f);
        if wavelength <= footprint*2.0 { break; }
        // A wide spread of directions and gentle steepness: narrow spreads lined
        // the crests up into long parallel white streaks at national zoom.
        let angle = 0.32+(hash(vec2<f32>(f,19.0))-0.5)*2.3;
        let dir = vec2<f32>(cos(angle),sin(angle));
        let steepness = 0.034*pow(0.97,f);
        let amplitude = steepness*wavelength/6.2831853;
        let phase = hash(vec2<f32>(f,37.0))*6.2831853;
        let resolved = 1.0-smoothstep(wavelength*0.16,wavelength*0.5,footprint);
        detail_slope += wave(p,dir,wavelength,amplitude,t,phase).yz*resolved;
    }
    let slope = (swell.yz+detail_slope)*shore_fade;
    let n = normalize(vec3<f32>(-slope.x,1.0,-slope.y));
    let v = normalize(view.world_from_view[2].xyz);
    let nv = clamp(dot(n,v),0.001,1.0);
    let fresnel = 0.0204+0.9796*pow(1.0-nv,5.0);
    let reflected = sky(reflect(-v,n))*2.5;
    let depth = 0.65+coast*11.0;
    let attenuation = exp(-vec3<f32>(0.38,0.13,0.065)*depth);
    let water = vec3<f32>(0.10,0.23,0.24)*attenuation
              + vec3<f32>(0.021,0.048,0.084)*(1.0-attenuation);
    let sun = normalize(vec3<f32>(-0.78,0.46,0.42));
    let light = 0.86+0.14*max(dot(n,sun),0.0);
    let reflected_ray = reflect(-v,n);
    let soft_gloss = pow(max(dot(reflected_ray,sun),0.0),32.0)*0.018;
    let color = mix(water*light,reflected,fresnel)+vec3<f32>(0.65,0.78,0.90)*soft_gloss;
    return vec4<f32>(color,1.0);
}
