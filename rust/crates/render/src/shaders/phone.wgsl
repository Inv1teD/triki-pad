struct PhoneOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) local: vec3<f32>,
    @location(4) facing: vec3<f32>,
    @location(5) @interpolate(flat) mat: u32,
}

@vertex
fn vs_phone(@location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) mat: u32) -> PhoneOut {
    let w = f.model_phone * vec4<f32>(pos, 1.0);
    var o: PhoneOut;
    o.world = w.xyz;
    o.normal = nmat(f.nrm_phone, nrm);
    o.uv = uv;
    o.local = pos;
    o.facing = nrm;
    o.mat = mat;
    o.pos = f.view_proj * w;
    return o;
}

fn box_sdf(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn bump(x: f32, w: f32) -> f32 { return exp(-(x / w) * (x / w)); }

fn band(d: f32, half: f32, aa: f32) -> f32 { return 1.0 - smoothstep(half - aa, half + aa, abs(d)); }

fn swing(a: f32) -> f32 { return a - TAU * floor(a / TAU + 0.5); }

fn screen(p: vec2<f32>) -> vec3<f32> {
    let wake = f.scr.x;
    let press = f.scr.y;
    let search = f.scr.z;
    let aa = max(fwidth(p.x), fwidth(p.y));
    let edge = box_sdf(p, vec2<f32>(0.434, 0.946), 0.132);
    let on = 1.0 - smoothstep(-aa, aa, edge);
    let island = box_sdf(p - vec2<f32>(0.0, 0.872), vec2<f32>(0.088, 0.027), 0.027);
    let hole = smoothstep(-aa, aa, island);

    let d = length(p);
    let a = atan2(p.y, p.x);
    let green = f.tint.xyz;
    let pale = vec3<f32>(0.75, 0.82, 0.86);
    let ease_w = wake * wake * (3.0 - 2.0 * wake);
    let front = ease_w * 1.25;
    let lit = 1.0 - smoothstep(front - 0.16, front, d);
    let burst = bump(d - front, 0.07) * sin(wake * PI);

    let ring_r = 0.255 * (1.0 - 0.2 * press) + f.scr2.z * 0.018;
    let ring = band(d - ring_r, 0.006 + 0.005 * press, aa);
    let near = bump(d - ring_r, 0.05);

    var c = green * (0.010 + 0.030 * exp(-d * d * 4.5)) + vec3<f32>(0.004, 0.005, 0.006);
    let tick_a = abs(fract(a / TAU * 60.0 + 0.5) - 0.5) / 60.0 * TAU * d;
    let major = step(abs(fract(a / TAU * 4.0 + 0.5) - 0.5), 0.02);
    c += pale * band(tick_a, 0.0015, aa) * band(d - 0.332, 0.010 + 0.008 * major, aa) * (0.10 + 0.25 * major);
    c += green * (ring * (0.42 + press * 1.3) + near * (0.05 + press * 0.35));

    let level = swing(a - f.scr2.x);
    let tab = max(abs(level) * d - max(0.0, (0.306 - d) * 0.75), abs(d - 0.288) - 0.018);
    c += mix(green, pale, 0.55) * (1.0 - smoothstep(-aa, aa, tab)) * 1.1;
    c += green * bump(level, 0.35) * near * 0.35;

    let run = f.scr2.y;
    let from_top = swing(a - PI * 0.5) * sign(run);
    let arc = step(0.0, from_top) * step(from_top, abs(run));
    c += green * arc * f.scr3.x * (band(d - ring_r, 0.013, aa) * 1.2 + near * 0.35);

    let ball = length(p - f.scr3.yz) - 0.026 - 0.05 * press;
    c += mix(green, pale, 0.25) * ((1.0 - smoothstep(-aa, aa, ball)) * 0.8 + exp(-max(ball, 0.0) * 26.0) * 0.14);
    c += green * (1.0 - smoothstep(ring_r - 0.02, ring_r, d)) * press * 0.28;

    c += green * f.scr2.z * (bump(d - ring_r - (1.0 - f.scr2.z) * 0.12, 0.022) + near * 0.25);
    for (var i = 0; i < 6; i++) {
        let r = f.waves[i].x * 1.7;
        let k = f.waves[i].y * exp(-r * 1.1) * smoothstep(0.0, 0.12, r);
        c += green * k * (bump(d - r, 0.045) * 1.1 + bump(d - r + 0.13, 0.03) * 0.35);
    }
    c *= lit;
    c += green * burst * 1.2;

    var idle = green * band(d - 0.255, 0.004, aa) * 0.05 + green * near * 0.008;
    let sweep = swing(a - f.scr.w);
    let beam = exp(-(sweep / 0.36) * (sweep / 0.36)) * smoothstep(0.02, 0.12, d) * exp(-d * 1.1);
    let marks = band(fract(d / 0.17) * 0.17 - 0.085, 0.003, aa);
    idle += search * green * (beam * (0.30 + marks * 0.7) + marks * 0.035 + bump(d, 0.03) * 0.8);
    idle += search * green * bump(d - f.scr3.w, 0.03) * 0.5 * (1.0 - f.scr3.w);
    c += idle * (1.0 - ease_w);

    let rim = exp(edge * 24.0);
    c += (mix(green, pale, 0.4) * rim * 1.1 + green * 0.05) * f.scr4.x;
    c += green * (0.35 + rim) * f.scr4.y;
    c += green * bump(d - (1.0 - f.scr4.z) * 0.4, 0.05) * f.scr4.z;
    return c * on * hole;
}

fn port(p: vec3<f32>) -> f32 {
    let x = abs(p.x);
    let z = p.z - 0.004;
    let plug = box_sdf(vec2<f32>(x, z), vec2<f32>(0.054, 0.018), 0.018);
    let cell = clamp(floor((x - 0.12) / 0.036 + 0.5), 0.0, 4.0);
    let hole = length(vec2<f32>(x - 0.12 - cell * 0.036, z)) - 0.010;
    return min(plug, hole);
}

@fragment
fn fs_phone(i: PhoneOut) -> @location(0) vec4<f32> {
    let glow = screen(i.local.xy);
    let hole = port(i.local);
    let hole_w = fwidth(hole);
    let pane = box_sdf(i.local.xy + vec2<f32>(0.0, 0.262), vec2<f32>(0.414, 0.665), 0.115);
    let pane_w = fwidth(pane);
    let n = normalize(i.normal);
    let r = length(i.uv);
    let turn = atan2(i.uv.y, i.uv.x);
    let r_w = fwidth(r);
    var m: Material;
    m.base = vec3<f32>(0.86, 0.185, 0.030);
    m.metal = 0.55;
    m.rough = 0.40;
    m.cc = 0.0;
    m.cc_rough = 0.3;
    var s: Lit;
    s.n = n;
    s.ncc = n;
    s.geo = geo_rough(n);
    s.env_k = f.env.x;
    s.direct = true;
    s.emissive = vec3<f32>(0.0);
    switch i.mat {
        case 0u: {
            let side = smoothstep(0.75, 0.95, abs(i.facing.x));
            let cut = band(abs(i.local.y) - 0.775, 0.006, 0.0015) * side;
            m.base = mix(m.base, vec3<f32>(0.62, 0.20, 0.07), cut);
            m.metal = mix(m.metal, 0.0, cut);
            let bored = (1.0 - smoothstep(-hole_w, hole_w, hole)) * step(i.facing.y, -0.9);
            m.base = mix(m.base, vec3<f32>(0.006), bored);
            m.metal *= 1.0 - bored;
            let flat_back = step(i.facing.z, -0.99) * step(i.local.z, -0.05) * step(-0.06, i.local.z);
            let glass = (1.0 - smoothstep(-pane_w, pane_w, pane)) * flat_back;
            m.base = mix(m.base, vec3<f32>(0.92, 0.215, 0.032), glass);
            m.metal *= 1.0 - glass;
            m.rough = mix(m.rough, 0.48, glass);
            m.base *= 1.0 - 0.55 * band(pane, 0.0025, pane_w) * flat_back;
        }
        case 1u: {
            m.base = vec3<f32>(0.003);
            m.metal = 0.0;
            m.rough = 0.35;
            m.cc = 0.6;
            s.env_k *= 0.30;
            m.cc_rough = 0.10;
            s.emissive = glow;
        }
        case 2u: {
            m.base = vec3<f32>(0.10, 0.10, 0.11);
            m.metal = 1.0;
            m.rough = 0.26;
        }
        case 3u: {
            let inner = 1.0 - smoothstep(0.60 - r_w, 0.60 + r_w, r);
            let iris = 1.0 - smoothstep(0.30 - r_w, 0.30 + r_w, r);
            m.base = mix(vec3<f32>(0.004), vec3<f32>(0.012, 0.012, 0.018), inner);
            m.metal = 0.0;
            m.rough = 0.3;
            m.cc = 1.0;
            m.cc_rough = 0.05;
            let coat = pow(0.5 + 0.5 * cos(turn - 2.3), 3.0);
            let back = pow(0.5 + 0.5 * cos(turn + 0.7), 4.0);
            s.emissive = (vec3<f32>(0.030, 0.014, 0.075) * coat + vec3<f32>(0.008, 0.030, 0.045) * back) * inner * (1.0 - iris) * smoothstep(0.3, 0.6, r);
            s.emissive += vec3<f32>(0.05) * band(r - 0.60, 0.012, r_w) + vec3<f32>(0.03, 0.028, 0.045) * band(r - 0.30, 0.014, r_w);
            s.emissive += vec3<f32>(0.10, 0.09, 0.16) * bump(length(i.uv - vec2<f32>(-0.11, 0.12)), 0.06);
            s.emissive *= f.env.x;
        }
        case 4u: {
            m.base = vec3<f32>(0.80, 0.74, 0.60) * (0.8 + 0.2 * cos(r * 34.0));
            m.metal = 0.0;
            m.rough = 0.35;
            m.cc = 1.0;
            m.cc_rough = 0.08;
        }
        default: {
            m.base = vec3<f32>(0.004);
            m.metal = 0.0;
            m.rough = 0.25;
            m.cc = 1.0;
            m.cc_rough = 0.06;
        }
    }
    return vec4<f32>(show(shade(i.world, m, s)), 1.0);
}


struct FootOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec2<f32>,
}

fn foot(i: u32, margin: f32, y: f32) -> FootOut {
    let p = corner(i) * (f.foot_size.xy + margin);
    let u = f.foot_at.zw;
    let at = f.foot_at.xy + u * p.x + vec2<f32>(-u.y, u.x) * p.y;
    var o: FootOut;
    o.p = p;
    o.pos = f.view_proj * vec4<f32>(at.x, y, -at.y, 1.0);
    return o;
}

@vertex
fn vs_foot(@builtin(vertex_index) i: u32) -> FootOut { return foot(i, 0.7, FLOOR_Y + 0.010); }

@fragment
fn fs_foot(i: FootOut) -> @location(0) vec4<f32> {
    let half = f.foot_size.xy;
    let soft = f.foot_size.z;
    let d = box_sdf(i.p, half, min(0.16, min(half.x, half.y)));
    let a = 1.0 - smoothstep(-soft, soft, d);
    let wide = exp(-max(d, 0.0) * 6.5) * 0.35 * smoothstep(0.7, 0.3, d);
    return vec4<f32>(0.0, 0.0, 0.0, max(a, wide) * f.foot_size.w);
}

@vertex
fn vs_spill(@builtin(vertex_index) i: u32) -> FootOut { return foot(i, 1.4, FLOOR_Y + 0.020); }

@fragment
fn fs_spill(i: FootOut) -> @location(0) vec4<f32> {
    let half = f.foot_size.xy;
    let d = max(box_sdf(i.p, half, min(0.16, min(half.x, half.y))), 0.0);
    let a = exp(-d * 5.0) * smoothstep(1.4, 0.5, d);
    return vec4<f32>(srgb_encode(f.tint.xyz), a * f.scr4.w);
}
