use crate::dial::COUNT;
use crate::env;
use crate::geometry::{self, Mesh, PartVertex, Vertex};
use crate::phone;
use crate::textures::{self, MipImage};
use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;
use std::borrow::Cow;
use wgpu::util::DeviceExt;

pub const MSAA: u32 = 4;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameUniform {
    pub view_proj: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub proj: [[f32; 4]; 4],
    pub model_shell: [[f32; 4]; 4],
    pub model_back: [[f32; 4]; 4],
    pub nrm_shell: [[f32; 4]; 3],
    pub nrm_back: [[f32; 4]; 3],
    pub cam: [f32; 4],
    pub key: [f32; 4],
    pub lamp_pos: [f32; 4],
    pub lamp_col: [f32; 4],
    pub dial_pos: [f32; 4],
    pub dial_col: [f32; 4],
    pub env: [f32; 4],
    pub floor: [f32; 4],
    pub misc: [f32; 4],
    pub shadow: [f32; 4],
    pub halo: [f32; 4],
    pub tint: [f32; 4],
    pub bulb: [f32; 4],
    pub flare: [f32; 4],
    pub waves: [[f32; 4]; 6],
    pub part_a: [[f32; 4]; 8],
    pub part_b: [[f32; 4]; 8],
    pub pins: [[f32; 4]; COUNT],
    pub ring: [[f32; 4]; COUNT],
    pub model_phone: [[f32; 4]; 4],
    pub nrm_phone: [[f32; 4]; 3],
    pub foot_at: [f32; 4],
    pub foot_size: [f32; 4],
    pub scr: [f32; 4],
    pub scr2: [f32; 4],
    pub scr3: [f32; 4],
    pub scr4: [f32; 4],
}

pub struct FrameData {
    pub uniform: FrameUniform,
    pub flare_first: bool,
    pub phone: bool,
}

impl Default for FrameData {
    fn default() -> Self {
        Self {
            uniform: FrameUniform::zeroed(),
            flare_first: false,
            phone: false,
        }
    }
}

struct Targets {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,
    _textures: [wgpu::Texture; 3],
}

struct Buffers {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    count: u32,
}

pub struct Gpu {
    frame_buf: wgpu::Buffer,
    global_bg: wgpu::BindGroup,
    shell_bg: wgpu::BindGroup,
    board_bg: wgpu::BindGroup,
    blit_bgl: wgpu::BindGroupLayout,
    blit_sampler: wgpu::Sampler,
    p_floor: wgpu::RenderPipeline,
    p_pin: wgpu::RenderPipeline,
    p_plate: wgpu::RenderPipeline,
    p_shadow: wgpu::RenderPipeline,
    p_halo: wgpu::RenderPipeline,
    p_shell: wgpu::RenderPipeline,
    p_part: wgpu::RenderPipeline,
    p_glass_back: wgpu::RenderPipeline,
    p_glass_front: wgpu::RenderPipeline,
    p_flare: wgpu::RenderPipeline,
    p_phone: wgpu::RenderPipeline,
    p_foot: wgpu::RenderPipeline,
    p_spill: wgpu::RenderPipeline,
    p_blit: wgpu::RenderPipeline,
    shell: Buffers,
    pin: Buffers,
    parts: Buffers,
    glass: Buffers,
    phone: Buffers,
    targets: Option<Targets>,
    _env: env::Env,
    _textures: Vec<wgpu::Texture>,
}

fn buffers<V: Pod>(device: &wgpu::Device, mesh: &Mesh<V>, label: &str) -> Buffers {
    Buffers {
        vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        }),
        count: mesh.indices.len() as u32,
    }
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    img: &MipImage,
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: img.size,
            height: img.size,
            depth_or_array_layers: 1,
        },
        mip_level_count: img.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip, data) in img.levels.iter().enumerate() {
        let n = (img.size >> mip).max(1);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n * img.channels as u32),
                rows_per_image: Some(n),
            },
            wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: 1,
            },
        );
    }
    texture
}

fn tex_entry(
    binding: u32,
    dim: wgpu::TextureViewDimension,
    vis: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn smp_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

const VF: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;
const F: wgpu::ShaderStages = wgpu::ShaderStages::FRAGMENT;

struct Pipe<'a> {
    vs: &'a str,
    fs: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: Option<wgpu::BlendState>,
    depth_write: bool,
    cull: Option<wgpu::Face>,
}

impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let env = env::bake(device, queue);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("triki_scene"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(concat!(
                include_str!("shaders/scene.wgsl"),
                include_str!("shaders/phone.wgsl")
            ))),
        });
        let blit_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("triki_blit"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders/blit.wgsl"))),
        });

        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("triki_frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let global_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("triki_global"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: VF,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<FrameUniform>() as u64,
                        ),
                    },
                    count: None,
                },
                tex_entry(1, wgpu::TextureViewDimension::Cube, F),
                tex_entry(2, wgpu::TextureViewDimension::Cube, F),
                tex_entry(3, wgpu::TextureViewDimension::D2, F),
                smp_entry(4, F),
            ],
        });
        let linear = env::sampler(device);
        let global_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triki_global"),
            layout: &global_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&env.spec),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&env.diff),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&env.dfg),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&linear),
                },
            ],
        });

        let aniso = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("triki_aniso"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let mask = upload(
            device,
            queue,
            &textures::letter_mask(),
            wgpu::TextureFormat::R8Unorm,
            "triki_mask",
        );
        let bump = upload(
            device,
            queue,
            &textures::bump_map(),
            wgpu::TextureFormat::R8Unorm,
            "triki_bump",
        );
        let board = upload(
            device,
            queue,
            &textures::board_map(),
            wgpu::TextureFormat::Rgba8UnormSrgb,
            "triki_board",
        );

        let shell_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("triki_shell"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2, F),
                tex_entry(1, wgpu::TextureViewDimension::D2, F),
                smp_entry(2, F),
            ],
        });
        let board_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("triki_board"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2, F),
                smp_entry(2, F),
            ],
        });
        let mask_view = mask.create_view(&Default::default());
        let bump_view = bump.create_view(&Default::default());
        let board_view = board.create_view(&Default::default());
        let shell_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triki_shell"),
            layout: &shell_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&bump_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&aniso),
                },
            ],
        });
        let board_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triki_board"),
            layout: &board_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&board_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&aniso),
                },
            ],
        });

        let layout_plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triki_layout_plain"),
            bind_group_layouts: &[Some(&global_bgl)],
            immediate_size: 0,
        });
        let layout_shell = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triki_layout_shell"),
            bind_group_layouts: &[Some(&global_bgl), Some(&shell_bgl)],
            immediate_size: 0,
        });
        let layout_board = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triki_layout_board"),
            bind_group_layouts: &[Some(&global_bgl), Some(&board_bgl)],
            immediate_size: 0,
        });

        let attrs_vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let attrs_part =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32];
        let attrs_pin = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let vb_vertex = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs_vertex,
        })];
        let vb_part = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PartVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs_part,
        })];
        let vb_pin = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs_pin,
        })];

        let make = |layout: &wgpu::PipelineLayout,
                    p: Pipe,
                    module: &wgpu::ShaderModule,
                    format: wgpu::TextureFormat,
                    msaa: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(p.fs),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(p.vs),
                    compilation_options: Default::default(),
                    buffers: p.buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: p.cull,
                    ..Default::default()
                },
                depth_stencil: msaa.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(p.depth_write),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if msaa { MSAA } else { 1 },
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(p.fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: p.blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let alpha = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        });
        let additive = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        });
        let premul = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        });
        let pipe = |vs, fs, buffers, blend, depth_write, cull| Pipe {
            vs,
            fs,
            buffers,
            blend,
            depth_write,
            cull,
        };
        let none: &[Option<wgpu::VertexBufferLayout>] = &[];

        let p_floor = make(
            &layout_plain,
            pipe("vs_floor", "fs_floor", none, None, false, None),
            &module,
            COLOR,
            true,
        );
        let p_pin = make(
            &layout_plain,
            pipe("vs_pin", "fs_pin", &vb_pin, None, true, None),
            &module,
            COLOR,
            true,
        );
        let p_plate = make(
            &layout_plain,
            pipe("vs_plate", "fs_plate", none, premul, false, None),
            &module,
            COLOR,
            true,
        );
        let p_shadow = make(
            &layout_plain,
            pipe("vs_shadow", "fs_shadow", none, alpha, false, None),
            &module,
            COLOR,
            true,
        );
        let p_halo = make(
            &layout_plain,
            pipe("vs_halo", "fs_halo", none, additive, false, None),
            &module,
            COLOR,
            true,
        );
        let p_shell = make(
            &layout_shell,
            pipe("vs_shell", "fs_shell", &vb_vertex, None, true, None),
            &module,
            COLOR,
            true,
        );
        let p_part = make(
            &layout_board,
            pipe("vs_part", "fs_part", &vb_part, None, true, None),
            &module,
            COLOR,
            true,
        );
        let p_glass_back = make(
            &layout_plain,
            pipe(
                "vs_glass",
                "fs_glass",
                &vb_vertex,
                alpha,
                false,
                Some(wgpu::Face::Front),
            ),
            &module,
            COLOR,
            true,
        );
        let p_glass_front = make(
            &layout_plain,
            pipe(
                "vs_glass",
                "fs_glass",
                &vb_vertex,
                alpha,
                false,
                Some(wgpu::Face::Back),
            ),
            &module,
            COLOR,
            true,
        );
        let p_flare = make(
            &layout_plain,
            pipe("vs_flare", "fs_flare", none, additive, false, None),
            &module,
            COLOR,
            true,
        );

        let p_phone = make(
            &layout_plain,
            pipe("vs_phone", "fs_phone", &vb_part, None, true, None),
            &module,
            COLOR,
            true,
        );
        let p_foot = make(
            &layout_plain,
            pipe("vs_foot", "fs_foot", none, alpha, false, None),
            &module,
            COLOR,
            true,
        );
        let p_spill = make(
            &layout_plain,
            pipe("vs_spill", "fs_spill", none, additive, false, None),
            &module,
            COLOR,
            true,
        );

        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("triki_blit"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2, F),
                smp_entry(1, F),
            ],
        });
        let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("triki_blit"),
            bind_group_layouts: &[Some(&blit_bgl)],
            immediate_size: 0,
        });
        let p_blit = make(
            &blit_layout,
            Pipe {
                vs: "vs_main",
                fs: if target_format.is_srgb() {
                    "fs_linear"
                } else {
                    "fs_gamma"
                },
                buffers: none,
                blend: None,
                depth_write: false,
                cull: None,
            },
            &blit_module,
            target_format,
            false,
        );
        let blit_sampler = env::sampler(device);

        Gpu {
            frame_buf,
            global_bg,
            shell_bg,
            board_bg,
            blit_bgl,
            blit_sampler,
            p_floor,
            p_pin,
            p_plate,
            p_shadow,
            p_halo,
            p_shell,
            p_part,
            p_glass_back,
            p_glass_front,
            p_flare,
            p_phone,
            p_foot,
            p_spill,
            p_blit,
            shell: buffers(device, &geometry::shell(), "triki_shell"),
            pin: buffers(device, &geometry::pin(), "triki_pin"),
            parts: buffers(device, &geometry::parts(), "triki_parts"),
            glass: buffers(device, &glass_mesh(), "triki_glass"),
            phone: buffers(device, &phone::mesh(), "triki_phone"),
            targets: None,
            _env: env,
            _textures: vec![mask, bump, board],
        }
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let tex = |format, samples, usage, label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let transient =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        let msaa = tex(COLOR, MSAA, transient, "triki_msaa");
        let depth = tex(DEPTH, MSAA, transient, "triki_depth");
        let resolved = tex(
            COLOR,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            "triki_resolved",
        );
        let resolved_view = resolved.create_view(&Default::default());
        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("triki_blit"),
            layout: &self.blit_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resolved_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.blit_sampler),
                },
            ],
        });
        self.targets = Some(Targets {
            size,
            msaa: msaa.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            resolved: resolved_view,
            blit_bg,
            _textures: [msaa, depth, resolved],
        });
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        data: &mut FrameData,
        size: (u32, u32),
    ) {
        let size = (size.0.max(1), size.1.max(1));
        self.ensure_targets(device, size);
        data.uniform.env[2] = size.0 as f32;
        data.uniform.env[3] = size.1 as f32;
        queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&data.uniform));
        let Some(t) = self.targets.as_ref() else {
            return;
        };

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("triki_scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.msaa,
                depth_slice: None,
                resolve_target: Some(&t.resolved),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let (w, h) = (size.0 as f32, size.1 as f32);
        pass.set_bind_group(0, &self.global_bg, &[]);

        pass.set_viewport(0.0, 0.0, w, h, 0.5, 1.0);
        pass.set_pipeline(&self.p_floor);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.p_pin);
        pass.set_vertex_buffer(0, self.pin.vb.slice(..));
        pass.set_index_buffer(self.pin.ib.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.pin.count, 0, 0..COUNT as u32);
        pass.set_pipeline(&self.p_plate);
        pass.draw(0..6, 0..1);
        if data.phone {
            pass.set_pipeline(&self.p_foot);
            pass.draw(0..6, 0..1);
            pass.set_pipeline(&self.p_spill);
            pass.draw(0..6, 0..1);
            pass.set_viewport(0.0, 0.0, w, h, 0.0, 0.5);
            pass.set_pipeline(&self.p_phone);
            pass.set_vertex_buffer(0, self.phone.vb.slice(..));
            pass.set_index_buffer(self.phone.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.phone.count, 0, 0..1);
            return;
        }
        pass.set_pipeline(&self.p_shadow);
        pass.draw(0..6, 0..1);
        pass.set_pipeline(&self.p_halo);
        pass.draw(0..6, 0..1);

        pass.set_viewport(0.0, 0.0, w, h, 0.0, 0.5);
        pass.set_pipeline(&self.p_shell);
        pass.set_bind_group(1, &self.shell_bg, &[]);
        pass.set_vertex_buffer(0, self.shell.vb.slice(..));
        pass.set_index_buffer(self.shell.ib.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.shell.count, 0, 0..1);
        pass.set_pipeline(&self.p_part);
        pass.set_bind_group(1, &self.board_bg, &[]);
        pass.set_vertex_buffer(0, self.parts.vb.slice(..));
        pass.set_index_buffer(self.parts.ib.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.parts.count, 0, 0..1);

        let flare = |pass: &mut wgpu::RenderPass| {
            pass.set_pipeline(&self.p_flare);
            pass.draw(0..6, 0..1);
        };
        let glass = |pass: &mut wgpu::RenderPass| {
            pass.set_vertex_buffer(0, self.glass.vb.slice(..));
            pass.set_index_buffer(self.glass.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_pipeline(&self.p_glass_back);
            pass.draw_indexed(0..self.glass.count, 0, 0..1);
            pass.set_pipeline(&self.p_glass_front);
            pass.draw_indexed(0..self.glass.count, 0, 0..1);
        };
        if data.flare_first {
            flare(&mut pass);
            glass(&mut pass);
        } else {
            glass(&mut pass);
            flare(&mut pass);
        }
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(t) = self.targets.as_ref() {
            pass.set_pipeline(&self.p_blit);
            pass.set_bind_group(0, &t.blit_bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn glass_mesh() -> Mesh<Vertex> {
    let mut m = geometry::glass();
    let rot = glam::Mat3::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for v in m.vertices.iter_mut() {
        v.pos = (rot * glam::Vec3::from(v.pos)).into();
        v.nrm = (rot * glam::Vec3::from(v.nrm)).into();
    }
    m
}
