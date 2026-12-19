@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var o: Out;
    o.pos = vec4<f32>(q[i], 0.0, 1.0);
    o.uv = vec2<f32>(q[i].x * 0.5 + 0.5, 0.5 - q[i].y * 0.5);
    return o;
}

@fragment
fn fs_gamma(i: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(src, samp, i.uv).rgb, 1.0);
}

@fragment
fn fs_linear(i: Out) -> @location(0) vec4<f32> {
    let c = clamp(textureSample(src, samp, i.uv).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045)), 1.0);
}
