use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;
use glam::Vec3;
use std::borrow::Cow;

pub const BASE_SIZE: u32 = 256;
pub const BASE_MIPS: u32 = 9;
pub const SPEC_MIPS: u32 = 7;
pub const DIFF_SIZE: u32 = 32;
pub const DFG_SIZE: u32 = 64;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SLOT: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    face: u32,
    samples: u32,
    res: f32,
    src_res: f32,
    rough: f32,
    lod: f32,
    pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Panel {
    center: [f32; 4],
    xaxis: [f32; 4],
    yaxis: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Panels {
    list: [Panel; 9],
    background: [f32; 4],
}

pub struct Env {
    pub spec: wgpu::TextureView,
    pub diff: wgpu::TextureView,
    pub dfg: wgpu::TextureView,
    _textures: Vec<wgpu::Texture>,
}

fn panels() -> Panels {
    const LIST: [(f32, f32, [f32; 3], f32); 9] = [
        (6.0, 3.2, [-3.0, 8.0, -5.0], 4.6),
        (3.0, 3.0, [3.0, 8.0, 0.0], 0.9),
        (2.4, 8.0, [-9.0, 1.5, 3.0], 4.2),
        (1.6, 8.0, [9.0, 1.5, 1.0], 5.0),
        (7.0, 2.4, [-1.0, 1.2, 9.0], 2.6),
        (5.0, 0.8, [4.0, -2.0, 8.0], 1.6),
        (14.0, 14.0, [0.0, -8.0, 0.0], 0.16),
        (16.0, 7.0, [0.0, 5.0, 14.0], 0.42),
        (9.0, 7.0, [-3.0, 4.0, -14.0], 0.5),
    ];
    let mut out = Panels::zeroed();
    for (i, (w, h, at, power)) in LIST.into_iter().enumerate() {
        let p = Vec3::from(at);
        let mut z = -p;
        let up = Vec3::Y;
        let mut x = up.cross(z);
        if x.length_squared() == 0.0 {
            z.z += 1e-4;
            z = z.normalize();
            x = up.cross(z);
        }
        let z = z.normalize();
        let x = x.normalize();
        let y = z.cross(x);
        out.list[i] = Panel {
            center: [p.x, p.y, p.z, 0.0],
            xaxis: [x.x, x.y, x.z, w / 2.0],
            yaxis: [y.x, y.y, y.z, h / 2.0],
            color: [power, power, power * 1.03, 1.0],
        };
    }
    out.background = [0.075, 0.08, 0.088, 1.0];
    out
}

fn cube(device: &wgpu::Device, size: u32, mips: u32, label: &str) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn cube_view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

fn face_view(t: &wgpu::Texture, mip: u32, face: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

pub fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("triki_linear"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

pub fn bake(device: &wgpu::Device, queue: &wgpu::Queue) -> Env {
    use wgpu::util::DeviceExt;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("triki_bake"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders/bake.wgsl"))),
    });
    let base = cube(device, BASE_SIZE, BASE_MIPS, "triki_env_base");
    let spec = cube(device, BASE_SIZE, SPEC_MIPS, "triki_env_spec");
    let diff = cube(device, DIFF_SIZE, 1, "triki_env_diff");
    let dummy = cube(device, 1, 1, "triki_env_dummy");
    let dfg = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("triki_dfg"),
        size: wgpu::Extent3d {
            width: DFG_SIZE,
            height: DFG_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });

    let mut slots: Vec<Params> = Vec::new();
    let mut add = |p: Params| {
        slots.push(p);
        slots.len() - 1
    };
    let zero = Params::zeroed();
    let mut base_jobs = Vec::new();
    for mip in 0..BASE_MIPS {
        for face in 0..6 {
            let res = (BASE_SIZE >> mip) as f32;
            base_jobs.push((mip, face, add(Params { face, res, ..zero })));
        }
    }
    let mut spec_jobs = Vec::new();
    for mip in 0..SPEC_MIPS {
        for face in 0..6 {
            let res = (BASE_SIZE >> mip) as f32;
            let p = if mip == 0 {
                Params {
                    face,
                    res,
                    lod: 1.0,
                    ..zero
                }
            } else {
                Params {
                    face,
                    res,
                    samples: 128,
                    src_res: BASE_SIZE as f32,
                    rough: mip as f32 / (SPEC_MIPS - 1) as f32,
                    ..zero
                }
            };
            spec_jobs.push((mip, face, add(p)));
        }
    }
    let mut diff_jobs = Vec::new();
    for face in 0..6 {
        diff_jobs.push((
            face,
            add(Params {
                face,
                res: DIFF_SIZE as f32,
                samples: 256,
                src_res: BASE_SIZE as f32,
                ..zero
            }),
        ));
    }
    let dfg_slot = add(Params {
        res: DFG_SIZE as f32,
        ..zero
    });

    let mut data = vec![0u8; slots.len() * SLOT as usize];
    for (i, p) in slots.iter().enumerate() {
        data[i * SLOT as usize..][..std::mem::size_of::<Params>()]
            .copy_from_slice(bytemuck::bytes_of(p));
    }
    let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("triki_bake_params"),
        contents: &data,
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let panel_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("triki_bake_panels"),
        contents: bytemuck::bytes_of(&panels()),
        usage: wgpu::BufferUsages::UNIFORM,
    });

    let bgl0 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("triki_bake_bgl0"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Panels>() as u64),
                },
                count: None,
            },
        ],
    });
    let bgl1 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("triki_bake_bgl1"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::Cube,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("triki_bake_layout"),
        bind_group_layouts: &[Some(&bgl0), Some(&bgl1)],
        immediate_size: 0,
    });
    let pipeline = |entry: &str| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let p_base = pipeline("fs_base");
    let p_down = pipeline("fs_down");
    let p_spec = pipeline("fs_spec");
    let p_diff = pipeline("fs_diff");
    let p_dfg = pipeline("fs_dfg");

    let smp = sampler(device);
    let bg0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("triki_bake_bg0"),
        layout: &bgl0,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &params,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: panel_buf.as_entire_binding(),
            },
        ],
    });
    let dummy_view = cube_view(&dummy);
    let base_view = cube_view(&base);
    let src_bg = |view: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triki_bake_bg1"),
            layout: &bgl1,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&smp),
                },
            ],
        })
    };
    let bg_dummy = src_bg(&dummy_view);
    let bg_base = src_bg(&base_view);

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("triki_bake"),
    });
    let mut run = |target: &wgpu::TextureView,
                   pipe: &wgpu::RenderPipeline,
                   slot: usize,
                   src: &wgpu::BindGroup| {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("triki_bake_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bg0, &[(slot as u64 * SLOT) as u32]);
        pass.set_bind_group(1, src, &[]);
        pass.draw(0..3, 0..1);
    };
    for (mip, face, slot) in &base_jobs {
        run(&face_view(&base, *mip, *face), &p_base, *slot, &bg_dummy);
    }
    for (mip, face, slot) in &spec_jobs {
        let pipe = if *mip == 0 { &p_down } else { &p_spec };
        run(&face_view(&spec, *mip, *face), pipe, *slot, &bg_base);
    }
    for (face, slot) in &diff_jobs {
        run(&face_view(&diff, 0, *face), &p_diff, *slot, &bg_base);
    }
    let dfg_view = dfg.create_view(&Default::default());
    run(&dfg_view, &p_dfg, dfg_slot, &bg_dummy);
    queue.submit([encoder.finish()]);

    Env {
        spec: cube_view(&spec),
        diff: cube_view(&diff),
        dfg: dfg_view,
        _textures: vec![base, spec, diff, dummy, dfg],
    }
}
