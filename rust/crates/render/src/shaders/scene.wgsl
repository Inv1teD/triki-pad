const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const COUNT: i32 = 120;
const FLOOR_Y: f32 = -0.33;
const SPEC_MAX_LOD: f32 = 6.0;
const LED: vec3<f32> = vec3<f32>(0.035601, 1.0, 0.194618);

struct Frame {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    proj: mat4x4<f32>,
    model_shell: mat4x4<f32>,
    model_back: mat4x4<f32>,
    nrm_shell: array<vec4<f32>, 3>,
    nrm_back: array<vec4<f32>, 3>,
    cam: vec4<f32>,
    key: vec4<f32>,
    lamp_pos: vec4<f32>,
    lamp_col: vec4<f32>,
    dial_pos: vec4<f32>,
    dial_col: vec4<f32>,
    env: vec4<f32>,
    floor: vec4<f32>,
    misc: vec4<f32>,
    shadow: vec4<f32>,
    halo: vec4<f32>,
    tint: vec4<f32>,
    bulb: vec4<f32>,
    flare: vec4<f32>,
    waves: array<vec4<f32>, 6>,
    part_a: array<vec4<f32>, 8>,
    part_b: array<vec4<f32>, 8>,
    pins: array<vec4<f32>, 120>,
    ring: array<vec4<f32>, 120>,
    model_phone: mat4x4<f32>,
    nrm_phone: array<vec4<f32>, 3>,
    foot_at: vec4<f32>,
    foot_size: vec4<f32>,
    scr: vec4<f32>,
    scr2: vec4<f32>,
    scr3: vec4<f32>,
    scr4: vec4<f32>,
}

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var env_spec: texture_cube<f32>;
@group(0) @binding(2) var env_diff: texture_cube<f32>;
@group(0) @binding(3) var dfg_lut: texture_2d<f32>;
@group(0) @binding(4) var samp: sampler;

@group(1) @binding(0) var tex_a: texture_2d<f32>;
@group(1) @binding(1) var tex_b: texture_2d<f32>;
@group(1) @binding(2) var samp_aniso: sampler;

fn saturate(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn pow2(x: f32) -> f32 { return x * x; }

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let m = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(m, vec3<f32>(1.0 / 2.4)) - 0.055, m * 12.92, m <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn rrt_odt(v: vec3<f32>) -> vec3<f32> {
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return a / b;
}

fn aces(c0: vec3<f32>) -> vec3<f32> {
    let m_in = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let m_out = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    var c = c0 * (1.05 / 0.6);
    c = m_in * c;
    c = rrt_odt(c);
    c = m_out * c;
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn show(lin: vec3<f32>) -> vec3<f32> { return srgb_encode(aces(lin)); }

fn corner(i: u32) -> vec2<f32> {
    var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    return q[i];
}

fn pl(t: f32, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>) -> f32 {
    if t <= b.x { return mix(a.y, b.y, (t - a.x) / (b.x - a.x)); }
    if t <= c.x { return mix(b.y, c.y, (t - b.x) / (c.x - b.x)); }
    if t <= d.x { return mix(c.y, d.y, (t - c.x) / (d.x - c.x)); }
    return d.y;
}


struct Material {
    base: vec3<f32>,
    metal: f32,
    rough: f32,
    cc: f32,
    cc_rough: f32,
}

fn f_schlick(f0: vec3<f32>, f90: f32, dot_vh: f32) -> vec3<f32> {
    let fr = exp2((-5.55473 * dot_vh - 6.98316) * dot_vh);
    return f0 * (1.0 - fr) + f90 * fr;
}

fn v_smith(alpha: f32, nl: f32, nv: f32) -> f32 {
    let a2 = alpha * alpha;
    let gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
    let gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
    return 0.5 / max(gv + gl, 1e-6);
}

fn d_ggx(alpha: f32, nh: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

fn ggx(l: vec3<f32>, v: vec3<f32>, n: vec3<f32>, f0: vec3<f32>, f90: f32, rough: f32) -> vec3<f32> {
    let alpha = pow2(max(rough, 0.045));
    let h = normalize(l + v);
    let nl = saturate(dot(n, l));
    let nv = saturate(dot(n, v));
    let nh = saturate(dot(n, h));
    let vh = saturate(dot(v, h));
    return f_schlick(f0, f90, vh) * (v_smith(alpha, nl, nv) * d_ggx(alpha, nh));
}

fn multiscatter(dfg: vec2<f32>, fr: vec3<f32>, f90: f32) -> array<vec3<f32>, 2> {
    let fss = fr * dfg.x + f90 * dfg.y;
    let ess = dfg.x + dfg.y;
    let ems = 1.0 - ess;
    let favg = fr + (1.0 - fr) * 0.047619;
    let fms = fss * favg / (1.0 - ems * favg);
    return array<vec3<f32>, 2>(fss, fms * ems);
}

fn env_radiance(v: vec3<f32>, n: vec3<f32>, rough: f32) -> vec3<f32> {
    var r = reflect(-v, n);
    r = normalize(mix(r, n, pow(rough, 4.0)));
    return textureSampleLevel(env_spec, samp, r, rough * SPEC_MAX_LOD).rgb;
}

fn punctual(p: vec3<f32>, pos: vec4<f32>, col: vec4<f32>) -> array<vec3<f32>, 2> {
    let lv = pos.xyz - p;
    let dist = length(lv);
    var fall = 1.0 / max(pow(dist, col.w), 0.01);
    if pos.w > 0.0 {
        fall = fall * pow2(saturate(1.0 - pow(dist / pos.w, 4.0)));
    }
    return array<vec3<f32>, 2>(lv / max(dist, 1e-6), col.xyz * fall);
}

struct Lit {
    n: vec3<f32>,
    ncc: vec3<f32>,
    geo: f32,
    env_k: f32,
    direct: bool,
    emissive: vec3<f32>,
}

fn shade(p: vec3<f32>, m: Material, s: Lit) -> vec3<f32> {
    let v = normalize(f.cam.xyz - p);
    let n = s.n;
    let rough = min(max(m.rough, 0.045) + s.geo, 1.0);
    let diffuse = m.base * (1.0 - m.metal);
    let f0_die = vec3<f32>(0.04);
    let f0_blend = mix(f0_die, m.base, m.metal);
    let nv = saturate(dot(n, v));
    let dfg = textureSampleLevel(dfg_lut, samp, vec2<f32>(rough, nv), 0.0).rg;

    var d_diffuse = vec3<f32>(0.0);
    var d_spec = vec3<f32>(0.0);
    var cc_direct = vec3<f32>(0.0);
    var cc_rough = 0.0;
    var ncc = s.ncc;
    if m.cc > 0.0 {
        cc_rough = min(max(m.cc_rough, 0.045) + s.geo, 1.0);
    }
    if s.direct {
        let comp = vec3<f32>(1.0) + f0_blend * (1.0 / (dfg.x + dfg.y) - 1.0);
        var dirs: array<vec3<f32>, 3>;
        var cols: array<vec3<f32>, 3>;
        dirs[0] = normalize(f.key.xyz);
        cols[0] = vec3<f32>(f.key.w);
        let a = punctual(p, f.lamp_pos, f.lamp_col);
        dirs[1] = a[0];
        cols[1] = a[1];
        let b = punctual(p, f.dial_pos, f.dial_col);
        dirs[2] = b[0];
        cols[2] = b[1];
        for (var i = 0; i < 3; i++) {
            let l = dirs[i];
            let nl = saturate(dot(n, l));
            let irr = nl * cols[i];
            if m.cc > 0.0 {
                let ccirr = saturate(dot(ncc, l)) * cols[i];
                cc_direct += ccirr * ggx(l, v, ncc, vec3<f32>(0.04), 1.0, cc_rough);
            }
            d_spec += irr * ggx(l, v, n, f0_blend, 1.0, rough) * comp;
            let h = normalize(l + v);
            let fr = f_schlick(f0_die, 1.0, saturate(dot(v, h)));
            d_diffuse += irr * (diffuse / PI) * (1.0 - fr);
        }
    }

    let k = s.env_k;
    let radiance = env_radiance(v, n, rough) * k;
    let cos_irr = textureSampleLevel(env_diff, samp, n, 0.0).rgb * k;
    let sd = multiscatter(dfg, f0_die, 1.0);
    let sm = multiscatter(dfg, m.base, 1.0);
    let single = mix(sd[0], sm[0], m.metal);
    let multi = mix(sd[1], sm[1], m.metal);
    let total_die = sd[0] + sd[1];
    let ind_diffuse = diffuse * (1.0 - total_die) * cos_irr;
    let ind_spec = radiance * single + multi * cos_irr;

    var out = d_diffuse + ind_diffuse + d_spec + ind_spec + s.emissive;
    if m.cc > 0.0 {
        let nvcc = saturate(dot(ncc, v));
        let dfg_cc = textureSampleLevel(dfg_lut, samp, vec2<f32>(cc_rough, nvcc), 0.0).rg;
        let cc_ind = env_radiance(v, ncc, cc_rough) * k * (vec3<f32>(0.04) * dfg_cc.x + dfg_cc.y);
        let fcc = f_schlick(vec3<f32>(0.04), 1.0, nvcc);
        out = out * (1.0 - m.cc * fcc) + (cc_direct + cc_ind) * m.cc;
    }
    return out;
}

fn geo_rough(n: vec3<f32>) -> f32 {
    let d = max(abs(dpdx(n)), abs(dpdy(n)));
    return max(max(d.x, d.y), d.z);
}

fn nmat(m: array<vec4<f32>, 3>, n: vec3<f32>) -> vec3<f32> {
    return normalize(m[0].xyz * n.x + m[1].xyz * n.y + m[2].xyz * n.z);
}


struct FullOut {
    @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs_floor(@builtin(vertex_index) i: u32) -> FullOut {
    var o: FullOut;
    var q = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    o.pos = vec4<f32>(q[i], 0.5, 1.0);
    return o;
}

fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453); }

@fragment
fn fs_floor(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let p = frag.xy / f.env.zw * f.floor.zw - f.floor.xy;
    let q = vec2<f32>(p.x, p.y / 0.82);
    let d = length(q);
    var slope = 0.0;
    var crest = 0.0;
    for (var i = 0; i < 6; i++) {
        let x = d - f.waves[i].x * 1050.0;
        let xw = x / 125.0;
        let e = f.waves[i].y * exp(-xw * xw - d / 900.0) * min(1.0, d / 90.0);
        let a = x / 118.0 * 6.28318;
        slope += e * (-sin(a) - cos(a) * x / 250.0);
        crest += e * max(0.0, cos(a));
    }
    var dir = vec2<f32>(0.0);
    if d > 0.0 { dir = q / d; }
    let n = normalize(vec3<f32>(-dir * slope * 0.9, 1.0));
    let light = normalize(vec3<f32>(-0.45, -0.75, 0.75));
    var lit = max(0.0, dot(n, light)) - light.z;
    lit = select(lit * 0.45, lit, lit > 0.0);
    let shine = pow(max(0.0, dot(n, normalize(light + vec3<f32>(0.0, 0.0, 1.0)))), 60.0);
    let pool = exp(-d * d / 260000.0);
    var color = mix(vec3<f32>(0.0030, 0.0034, 0.0040), vec3<f32>(0.0150, 0.0165, 0.0185), pool);
    color += vec3<f32>(0.055, 0.060, 0.066) * lit * (0.35 + pool);
    color += vec3<f32>(0.30, 0.32, 0.34) * shine * step(0.002, abs(slope)) * smoothstep(0.0, 0.5, abs(slope)) * 0.35;
    color += vec3<f32>(0.02, 0.60, 0.18) * pow(crest, 5.0) * 0.55;
    color += vec3<f32>(0.01, 0.30, 0.09) * f.misc.x * exp(-d * d / 34000.0) * 0.3;
    color += (hash(frag.xy) - 0.5) * 0.0016;
    return vec4<f32>(srgb_encode(max(color, vec3<f32>(0.0))), 1.0);
}


struct PinOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) light: vec2<f32>,
    @location(3) top: f32,
}

@vertex
fn vs_pin(@builtin(instance_index) inst: u32, @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>) -> PinOut {
    let data = f.pins[inst];
    let a = f32(inst) * TAU / 120.0;
    let sn = sin(a);
    let cs = cos(a);
    let sz = max(data.x, 0.0001);
    let sc = data.y;
    let ax = vec3<f32>(-sn, 0.0, -cs);
    let az = vec3<f32>(cs, 0.0, -sn);
    let w = ax * (pos.x * sc) + vec3<f32>(0.0, pos.y * sz, 0.0) + az * (pos.z * sc) + vec3<f32>(cs * 1.2, FLOOR_Y, -sn * 1.2);
    let sci = 1.0 / max(sc, 0.001);
    var o: PinOut;
    o.world = w;
    o.normal = normalize(ax * (nrm.x * sci) + vec3<f32>(0.0, nrm.y / sz, 0.0) + az * (nrm.z * sci));
    o.light = data.zw;
    o.top = pos.y;
    o.pos = f.view_proj * vec4<f32>(w, 1.0);
    return o;
}

@fragment
fn fs_pin(i: PinOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    var m: Material;
    m.base = vec3<f32>(0.3232, 0.3465, 0.3813);
    m.metal = 1.0;
    m.rough = 0.34;
    m.cc = 0.0;
    m.cc_rough = 0.0;
    let up = 0.25 + 0.75 * smoothstep(0.0, 0.8, i.top);
    let em = f.tint.xyz * (i.light.x * up * 1.5 + pow(i.light.x, 3.0) * up * 0.5) + vec3<f32>(0.80, 0.86, 0.90) * i.light.y * up;
    var s: Lit;
    s.n = n;
    s.ncc = n;
    s.geo = geo_rough(n);
    s.env_k = f.env.y;
    s.direct = false;
    s.emissive = em;
    return vec4<f32>(show(shade(i.world, m, s)), 1.0);
}


struct QuadOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
}

@vertex
fn vs_plate(@builtin(vertex_index) i: u32) -> QuadOut {
    let q = corner(i);
    var o: QuadOut;
    o.q = q;
    o.pos = f.view_proj * vec4<f32>(q.x * 2.0, FLOOR_Y + 0.002, -q.y * 2.0, 1.0);
    return o;
}

fn line(r: f32, at: f32, width: f32) -> f32 {
    let w = fwidth(r);
    return smoothstep(width + w, width, abs(r - at));
}

@fragment
fn fs_plate(i: QuadOut) -> @location(0) vec4<f32> {
    let p = i.q * 2.0;
    let r = length(p);
    let a = atan2(p.y, p.x);
    let u = a / TAU * 120.0;
    let fl = floor(u);
    let fr = u - fl;
    let i0 = ((i32(fl) % COUNT) + COUNT) % COUNT;
    let i1 = (i0 + 1) % COUNT;
    let e = mix(f.ring[i0].xyz, f.ring[i1].xyz, fr);
    let w = fwidth(r);
    let groove = smoothstep(-w, w, r - 1.105) * smoothstep(-w, w, 1.295 - r);
    let sheen = 0.35 + 0.65 * pow(0.5 + 0.5 * cos(a - 2.2), 2.0);
    var color = vec3<f32>(0.62, 0.66, 0.70) * e.z * (line(r, 1.105, 0.002) * 0.16 + line(r, 1.295, 0.003) * 0.30) * sheen;

    let turn = a - f.misc.y;
    let cell = abs(fract(turn / TAU * 180.0 + 0.5) - 0.5) / 180.0 * TAU * r;
    let major = step(abs(fract(turn / TAU * 12.0 + 0.5) - 0.5), 0.5 / 15.0);
    let inner = mix(1.052, 1.03, major);
    let notch = smoothstep(0.0035 + fwidth(cell), 0.0035, cell) * smoothstep(-w, w, r - inner) * smoothstep(-w, w, 1.078 - r);
    let tn = (turn + 3.14159265) - TAU * floor((turn + 3.14159265) / TAU) - 3.14159265;
    let near = exp(-pow(tn / 0.35, 2.0));
    color += vec3<f32>(0.62, 0.66, 0.70) * notch * e.z * (0.10 + 0.14 * major + 0.5 * near);
    color += f.tint.xyz * notch * e.x * 1.2;

    let d = r - 1.2;
    let spill = exp(-d * d / 0.0075) * 0.42 + exp(-abs(d) / 0.12) * 0.20;
    color += f.tint.xyz * e.x * 2.0 * spill + f.tint.xyz * e.x * line(r, 1.295, 0.003) * 1.4;
    color += vec3<f32>(0.75, 0.82, 0.86) * e.y * spill * 0.55;
    return vec4<f32>(srgb_encode(color), groove * e.z * 0.6);
}


@vertex
fn vs_shadow(@builtin(vertex_index) i: u32) -> QuadOut {
    let q = corner(i);
    var o: QuadOut;
    o.q = q;
    let half = 1.7 * f.shadow.w;
    o.pos = f.view_proj * vec4<f32>(f.shadow.x + q.x * half, f.shadow.y, f.shadow.z - q.y * half, 1.0);
    return o;
}

@fragment
fn fs_shadow(i: QuadOut) -> @location(0) vec4<f32> {
    let t = min(length(i.q), 1.0);
    let a = pl(t, vec2<f32>(0.0, 0.95), vec2<f32>(0.5, 0.75), vec2<f32>(0.72, 0.3), vec2<f32>(1.0, 0.0));
    return vec4<f32>(0.0, 0.0, 0.0, a * f.misc.z);
}

@vertex
fn vs_halo(@builtin(vertex_index) i: u32) -> QuadOut {
    let q = corner(i);
    var o: QuadOut;
    o.q = q;
    o.pos = f.view_proj * vec4<f32>(f.halo.x + q.x * 2.0, f.halo.y, f.halo.z - q.y * 2.0, 1.0);
    return o;
}

@fragment
fn fs_halo(i: QuadOut) -> @location(0) vec4<f32> {
    let t = min(length(i.q), 1.0);
    let a = pl(t, vec2<f32>(0.0, 0.9), vec2<f32>(0.35, 0.6), vec2<f32>(0.6, 0.18), vec2<f32>(1.0, 0.0));
    return vec4<f32>(srgb_encode(LED), a * f.halo.w);
}


@vertex
fn vs_flare(@builtin(vertex_index) i: u32) -> QuadOut {
    let q = corner(i);
    var o: QuadOut;
    o.q = q;
    var c = f.view * vec4<f32>(f.flare.xyz, 1.0);
    c = vec4<f32>(c.xy + q * 0.5 * f.flare.w, c.z, 1.0);
    o.pos = f.proj * c;
    return o;
}

@fragment
fn fs_flare(i: QuadOut) -> @location(0) vec4<f32> {
    let t = min(length(i.q), 1.0);
    let a = pl(t, vec2<f32>(0.0, 1.0), vec2<f32>(0.12, 0.8), vec2<f32>(0.35, 0.22), vec2<f32>(1.0, 0.0));
    return vec4<f32>(srgb_encode(LED), a * f.misc.w);
}


struct MeshOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) mat: u32,
}

@vertex
fn vs_shell(@location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>) -> MeshOut {
    let w = f.model_shell * vec4<f32>(pos, 1.0);
    var o: MeshOut;
    o.world = w.xyz;
    o.normal = nmat(f.nrm_shell, nrm);
    o.uv = uv;
    o.mat = 0u;
    o.pos = f.view_proj * w;
    return o;
}

@fragment
fn fs_shell(i: MeshOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    let fd = select(-1.0, 1.0, ff);
    let uv = i.uv;
    let cov = textureSample(tex_a, samp_aniso, uv).r;
    let base = srgb_decode(mix(vec3<f32>(185.0, 188.0, 193.0), vec3<f32>(20.0, 21.0, 23.0), cov) / 255.0);
    let rough = mix(88.0, 120.0, cov) / 255.0;
    let metal = mix(255.0, 70.0, cov) / 255.0;

    let n0 = normalize(i.normal) * fd;
    let geo = geo_rough(n0);

    let st_x = dpdx(uv);
    let st_y = dpdy(uv);
    let h0 = 2.2 * textureSample(tex_b, samp_aniso, uv).r;
    let dbx = 2.2 * textureSample(tex_b, samp_aniso, uv + st_x).r - h0;
    let dby = 2.2 * textureSample(tex_b, samp_aniso, uv + st_y).r - h0;
    let sx = normalize(dpdx(i.world));
    let sy = normalize(dpdy(i.world));
    let r1 = cross(sy, n0);
    let r2 = cross(n0, sx);
    let det = dot(sx, r1) * fd;
    let grad = sign(det) * (dbx * r1 + dby * r2);
    let n = normalize(abs(det) * n0 - grad);

    var m: Material;
    m.base = base;
    m.metal = metal;
    m.rough = rough;
    m.cc = 0.25;
    m.cc_rough = 0.35;
    var s: Lit;
    s.n = n;
    s.ncc = n0;
    s.geo = geo;
    s.env_k = f.env.x;
    s.direct = true;
    s.emissive = vec3<f32>(0.0);
    return vec4<f32>(show(shade(i.world, m, s)), 1.0);
}


@vertex
fn vs_part(@location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) mat: u32) -> MeshOut {
    let w = f.model_back * vec4<f32>(pos, 1.0);
    var o: MeshOut;
    o.world = w.xyz;
    o.normal = nmat(f.nrm_back, nrm);
    o.uv = uv;
    o.mat = mat;
    o.pos = f.view_proj * w;
    return o;
}

@fragment
fn fs_part(i: MeshOut) -> @location(0) vec4<f32> {
    let a = f.part_a[i.mat];
    let b = f.part_b[i.mat];
    let board = textureSample(tex_a, samp_aniso, i.uv).rgb;
    let n = normalize(i.normal);
    var m: Material;
    m.base = select(a.xyz, board, b.y > 0.5);
    m.metal = a.w;
    m.rough = b.x;
    m.cc = 0.0;
    m.cc_rough = 0.0;
    var s: Lit;
    s.n = n;
    s.ncc = n;
    s.geo = geo_rough(n);
    s.env_k = f.env.x;
    s.direct = true;
    s.emissive = vec3<f32>(0.0);
    let lit = show(shade(i.world, m, s));
    return vec4<f32>(select(lit, srgb_encode(f.bulb.xyz), b.z > 0.5), 1.0);
}


@vertex
fn vs_glass(@location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>) -> MeshOut {
    let w = f.model_back * vec4<f32>(pos, 1.0);
    var o: MeshOut;
    o.world = w.xyz;
    o.normal = nmat(f.nrm_back, nrm);
    o.uv = uv;
    o.mat = 0u;
    o.pos = f.view_proj * w;
    return o;
}

@fragment
fn fs_glass(i: MeshOut, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    let n = normalize(i.normal) * select(-1.0, 1.0, ff);
    var m: Material;
    m.base = vec3<f32>(0.0123, 0.1022, 0.0452);
    m.metal = 0.0;
    m.rough = 0.05;
    m.cc = 1.0;
    m.cc_rough = 0.04;
    var s: Lit;
    s.n = n;
    s.ncc = n;
    s.geo = geo_rough(n);
    s.env_k = f.env.x;
    s.direct = true;
    s.emissive = vec3<f32>(0.0);
    return vec4<f32>(show(shade(i.world, m, s)), 0.2);
}
