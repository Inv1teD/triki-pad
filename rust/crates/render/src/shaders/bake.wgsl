const PI: f32 = 3.14159265359;

struct Params {
    face: u32,
    samples: u32,
    res: f32,
    src_res: f32,
    rough: f32,
    lod: f32,
    pad0: f32,
    pad1: f32,
}

struct Panel {
    center: vec4<f32>,
    xaxis: vec4<f32>,
    yaxis: vec4<f32>,
    color: vec4<f32>,
}

struct Panels {
    list: array<Panel, 9>,
    background: vec4<f32>,
}

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<uniform> panels: Panels;
@group(1) @binding(0) var src: texture_cube<f32>;
@group(1) @binding(1) var samp: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var o: Out;
    o.pos = vec4<f32>(q[i], 0.0, 1.0);
    return o;
}

fn face_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let s = uv.x * 2.0 - 1.0;
    let t = uv.y * 2.0 - 1.0;
    var d: vec3<f32>;
    switch face {
        case 0u: { d = vec3<f32>(1.0, -t, -s); }
        case 1u: { d = vec3<f32>(-1.0, -t, s); }
        case 2u: { d = vec3<f32>(s, 1.0, t); }
        case 3u: { d = vec3<f32>(s, -1.0, -t); }
        case 4u: { d = vec3<f32>(s, -t, 1.0); }
        default: { d = vec3<f32>(-s, -t, -1.0); }
    }
    return normalize(d);
}

fn studio(d: vec3<f32>) -> vec3<f32> {
    var best = 1e9;
    var col = panels.background.xyz;
    for (var i = 0; i < 9; i++) {
        let pn = panels.list[i];
        let n = normalize(-pn.center.xyz);
        let denom = dot(d, n);
        if denom < -1e-6 {
            let t = dot(pn.center.xyz, n) / denom;
            if t > 0.0 && t < best {
                let h = d * t - pn.center.xyz;
                if abs(dot(h, pn.xaxis.xyz)) < pn.xaxis.w && abs(dot(h, pn.yaxis.xyz)) < pn.yaxis.w {
                    best = t;
                    col = pn.color.xyz;
                }
            }
        }
    }
    return col;
}

@fragment
fn fs_base(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    var acc = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let uv = (floor(frag.xy) + (vec2<f32>(f32(i), f32(j)) + 0.5) / 4.0) / p.res;
            acc += studio(face_dir(p.face, uv));
        }
    }
    return vec4<f32>(acc / 16.0, 1.0);
}

fn radical(bits_in: u32) -> f32 {
    return f32(reverseBits(bits_in)) * 2.3283064365386963e-10;
}

fn tangent_frame(n: vec3<f32>) -> mat3x3<f32> {
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    return mat3x3<f32>(tx, ty, n);
}

fn d_ggx(alpha: f32, nh: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

@fragment
fn fs_spec(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (floor(frag.xy) + 0.5) / p.res;
    let n = face_dir(p.face, uv);
    let tbn = tangent_frame(n);
    let alpha = p.rough * p.rough;
    let sa_texel = 4.0 * PI / (6.0 * p.src_res * p.src_res);
    var acc = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var k = 0u; k < p.samples; k++) {
        let xi = vec2<f32>((f32(k) + 0.5) / f32(p.samples), radical(k));
        let phi = 2.0 * PI * xi.x;
        let ct = sqrt((1.0 - xi.y) / (1.0 + (alpha * alpha - 1.0) * xi.y));
        let st = sqrt(1.0 - ct * ct);
        let h = tbn * vec3<f32>(st * cos(phi), st * sin(phi), ct);
        let l = 2.0 * dot(n, h) * h - n;
        let nl = dot(n, l);
        if nl > 0.0 {
            let pdf = d_ggx(alpha, ct) / 4.0;
            let sa_sample = 1.0 / (f32(p.samples) * pdf + 1e-4);
            let lod = clamp(0.5 * log2(sa_sample / sa_texel) + 1.0, 0.0, 8.0);
            acc += textureSampleLevel(src, samp, l, lod).rgb * nl;
            wsum += nl;
        }
    }
    return vec4<f32>(acc / max(wsum, 1e-4), 1.0);
}

@fragment
fn fs_down(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (floor(frag.xy) + 0.5) / p.res;
    return vec4<f32>(textureSampleLevel(src, samp, face_dir(p.face, uv), p.lod).rgb, 1.0);
}

@fragment
fn fs_diff(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (floor(frag.xy) + 0.5) / p.res;
    let n = face_dir(p.face, uv);
    let tbn = tangent_frame(n);
    let sa_texel = 4.0 * PI / (6.0 * p.src_res * p.src_res);
    var acc = vec3<f32>(0.0);
    for (var k = 0u; k < p.samples; k++) {
        let xi = vec2<f32>((f32(k) + 0.5) / f32(p.samples), radical(k));
        let phi = 2.0 * PI * xi.x;
        let ct = sqrt(1.0 - xi.y);
        let st = sqrt(xi.y);
        let l = tbn * vec3<f32>(st * cos(phi), st * sin(phi), ct);
        let pdf = ct / PI;
        let sa_sample = 1.0 / (f32(p.samples) * pdf + 1e-4);
        let lod = clamp(0.5 * log2(sa_sample / sa_texel) + 1.0, 0.0, 8.0);
        acc += textureSampleLevel(src, samp, l, lod).rgb;
    }
    return vec4<f32>(acc / f32(p.samples), 1.0);
}

@fragment
fn fs_dfg(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (floor(frag.xy) + 0.5) / p.res;
    let rough = max(uv.x, 0.02);
    let nv = max(uv.y, 0.02);
    let a = rough * rough;
    let v = vec3<f32>(sqrt(1.0 - nv * nv), 0.0, nv);
    var sa = 0.0;
    var sb = 0.0;
    let n = 256u;
    for (var k = 0u; k < n; k++) {
        let xi = vec2<f32>((f32(k) + 0.5) / f32(n), radical(k));
        let phi = 2.0 * PI * xi.x;
        let ct = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
        let st = sqrt(1.0 - ct * ct);
        let h = vec3<f32>(st * cos(phi), st * sin(phi), ct);
        let l = 2.0 * dot(v, h) * h - v;
        let nl = l.z;
        let nh = h.z;
        let vh = dot(v, h);
        if nl > 0.0 {
            let a2 = a * a;
            let gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
            let gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
            let vis = 0.5 / max(gv + gl, 1e-6);
            let g_vis = 4.0 * vis * nl * vh / nh;
            let fc = pow(1.0 - vh, 5.0);
            sa += (1.0 - fc) * g_vis;
            sb += fc * g_vis;
        }
    }
    return vec4<f32>(sa / f32(n), sb / f32(n), 0.0, 1.0);
}
