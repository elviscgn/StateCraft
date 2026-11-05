// Original directional river shading. UV.y is distance upstream, so phase travels downstream.
import bevy_pbr::render::forward_io::VertexOutput;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>;
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let cross = in.uv.x * 2.0 - 1.0;
    let t = params.x;
    let phase = in.uv.y * 90.0 + t * 1.7;
    let ripple = sin(phase + sin(cross * 7.0 + in.uv.y * 21.0) * 0.6);
    let fine = sin(in.uv.y * 210.0 + t * 2.8 + cross * 12.0);
    let bank = smoothstep(0.5,1.0,abs(cross));
    let water = mix(vec3<f32>(0.065,0.18,0.19),vec3<f32>(0.16,0.28,0.26),bank);
    let glint = pow(max(0.0,ripple * 0.65 + fine * 0.35),6.0) * (1.0-bank) * 0.07;
    return vec4<f32>(water + glint,1.0);
}
