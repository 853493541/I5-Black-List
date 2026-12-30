//! Lays 竖琴清风's frames on with wgpu, offscreen: its pictures uploaded once as textures, then for each
//! frame one quad per thing laid on (lyre.wgsl) or per part of the air (air.wgsl), over the lobby, read back as RGBA bytes.

use wgpu::util::DeviceExt;

use super::art::Art;
use super::img::{rgb, Pic};
use super::paint::{Aff, Air, Frame, Item};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Quad {
    m: [f32; 4],
    n: [f32; 4],
    color: [f32; 4],
    kind: [f32; 4],
    extra: [f32; 4],
    more: [f32; 4],
}

/// The ways a quad is shaded, each with a pipeline of its own.
const SHADES: [&str; 9] =
    ["fs_lobby", "fs_air", "fs_air_light", "fs_current", "fs_pic", "fs_lit", "fs_thread", "fs_bird", "fs_dot"];
const LOBBY: usize = 0;
const AIR: usize = 1;
const AIR_LIGHT: usize = 2;
const CURRENT: usize = 3;
const PIC: usize = 4;
const LIT: usize = 5;
const THREAD: usize = 6;
const BIRD: usize = 7;
const DOT: usize = 8;

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Vec<wgpu::RenderPipeline>,
    shared: wgpu::BindGroupLayout,
    target: wgpu::Texture,
    /// None when it is empty (over the game itself): nothing to lay down first.
    lobby: Option<wgpu::TextureView>,
    noise: wgpu::TextureView,
    samplers: [wgpu::Sampler; 2],
    pics: Vec<wgpu::BindGroup>,
    sizes: Vec<[f32; 2]>,
    size: [f32; 2],
    pub adapter: String,
}

fn floats(v: [f64; 4]) -> [f32; 4] {
    v.map(|x| x as f32)
}

fn texture(device: &wgpu::Device, w: u32, h: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage,
        view_formats: &[],
    })
}

/// What a quad's shader is given: a buffer, a texture or a sampler at each place.
fn layout(device: &wgpu::Device, places: &[wgpu::BindingType]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = places
        .iter()
        .enumerate()
        .map(|(i, ty)| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: *ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}

fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, places: Vec<wgpu::BindingResource>) -> wgpu::BindGroup {
    let entries: Vec<_> =
        places.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

impl Renderer {
    /// A renderer for frames of width x height over `lobby` (RGBA bytes), with the scene's pictures.
    pub fn new(width: u32, height: u32, lobby: &[u8], art: &Art) -> Result<Self, String> {
        Self::on(&crate::render::open()?, width, height, lobby, art)
    }

    /// The same on a given device (the stage's, in the app).
    pub fn on(chip: &crate::render::Chip, width: u32, height: u32, lobby: &[u8], art: &Art) -> Result<Self, String> {
        let (device, queue, info) = (chip.device.clone(), chip.queue.clone(), chip.info.clone());
        let source = concat!(include_str!("lyre.wgsl"), include_str!("air.wgsl"));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let smooth = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let quads = buffer(wgpu::BufferBindingType::Storage { read_only: true });
        let shared = layout(&device, &[buffer(wgpu::BufferBindingType::Uniform), quads, picture, picture, smooth, smooth]);
        let own = layout(&device, &[picture, picture]);
        let places = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&shared, &own],
            push_constant_ranges: &[],
        });
        let pipelines = SHADES
            .iter()
            .map(|shade| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(shade),
                    layout: Some(&places),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(shade),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FORMAT,
                            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview: None,
                    cache: None,
                })
            })
            .collect();
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let upload = |w: u32, h: u32, bytes: &[u8]| {
            let tex = texture(&device, w, h, usage);
            queue.write_texture(
                tex.as_image_copy(),
                bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w.max(1) * 4), rows_per_image: None },
                tex.size(),
            );
            tex.create_view(&Default::default())
        };
        let upload_pic = |p: &Pic| {
            let bytes: &[u8] = if p.px.is_empty() { &[0; 4] } else { p.px.as_flattened() };
            upload(p.w.max(1) as u32, p.h.max(1) as u32, bytes)
        };
        let flat = upload(1, 1, &[128, 128, 0, 255]);
        let pics = art
            .store
            .iter()
            .zip(&art.beside)
            .map(|(p, beside)| {
                let (p, beside) = (upload_pic(p), beside.as_ref().map(upload_pic));
                let views = [&p, beside.as_ref().unwrap_or(&flat)];
                group(&device, &own, views.map(wgpu::BindingResource::TextureView).into())
            })
            .collect();
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        Ok(Self {
            pipelines,
            shared,
            target: texture(&device, width, height, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC),
            lobby: lobby.iter().any(|b| *b != 0).then(|| upload(width, height, lobby)),
            noise: upload_pic(&art.noise),
            samplers: [sampler(wgpu::AddressMode::Repeat), sampler(wgpu::AddressMode::ClampToEdge)],
            pics,
            sizes: art.store.iter().map(|p| [p.w as f32, p.h as f32]).collect(),
            size: [width as f32, height as f32],
            adapter: format!("{} ({:?}, {:?})", info.name, info.device_type, info.backend),
            device,
            queue,
        })
    }

    /// The quad for a thing, how it is shaded and its picture.
    fn quad(&self, item: &Item, air: &Air) -> (Quad, usize, usize) {
        let laid = |id: usize, m: &Aff, alpha: f64, room: f32, gloss: f64| {
            let [w, h] = self.sizes[id];
            let a = alpha.clamp(0.0, 1.0) as f32;
            Quad {
                m: floats([m[0], m[1], m[2], m[3]]),
                n: [m[4] as f32, m[5] as f32, w, h],
                color: [0.0, 0.0, 0.0, a],
                kind: [0.0, room, gloss as f32, 0.0],
                ..Default::default()
            }
        };
        let part = |r: &[f64; 4]| Quad { n: floats(r.map(f64::round)), kind: [2.0, 0.0, 0.0, 0.0], ..Default::default() };
        match item {
            Item::Air(r) => (part(r), if air.light { AIR_LIGHT } else { AIR }, 0),
            Item::Current(r) => (part(r), CURRENT, 0),
            Item::Pic { id, m, alpha } => (laid(*id, m, *alpha, 1.0, 0.0), PIC, *id),
            Item::Lit { id, m, alpha, shine, firm } => {
                let mut quad = laid(*id, m, *alpha, 1.0, *shine);
                quad.kind[3] = *firm as f32;
                (quad, LIT, *id)
            }
            Item::Thread { id, m, alpha, shown, pulse, power } => {
                (Quad { extra: floats([*shown, *pulse, *power, 0.0]), ..laid(*id, m, *alpha, 0.0, 0.0) }, THREAD, *id)
            }
            Item::Bird { id, m, alpha, bent } => {
                let room = 2.0 + self.sizes[*id][0] * bent.bend.abs() as f32 * 1.5;
                let [x, y, r] = bent.face;
                let bends = Quad {
                    extra: floats([x, y, r, bent.turn]),
                    more: floats([bent.tilt, bent.bend, 0.0, 0.0]),
                    ..laid(*id, m, *alpha, room, 0.0)
                };
                (bends, BIRD, *id)
            }
            Item::Dot { x, y, rx, ry, color, alpha } => {
                let c = rgb(color);
                let dot = Quad {
                    n: floats([*x, *y, *rx, *ry]),
                    color: [c[0], c[1], c[2], *alpha as f32],
                    kind: [1.0, 0.0, 0.0, 0.0],
                    ..Default::default()
                };
                (dot, DOT, 0)
            }
        }
    }

    /// Draws one frame and waits until the chip is done.
    pub fn render(&self, frame: &Frame) {
        let air = &frame.air;
        let mut quads =
            vec![Quad { n: [0.0, 0.0, self.size[0], self.size[1]], kind: [2.0, 0.0, 0.0, 0.0], ..Default::default() }];
        let mut draws = Vec::new();
        if self.lobby.is_some() {
            draws.push((0, LOBBY, 0));
        }
        for item in &frame.items {
            let (quad, shade, id) = self.quad(item, air);
            draws.push((quads.len() as u32, shade, id));
            quads.push(quad);
        }
        let [gl, gt, gw, gh] = air.gap;
        let state: [[f32; 4]; 6] = [
            [self.size[0], self.size[1], air.u as f32, air.t as f32],
            floats([gl, gt, gl + gw, gt + gh]),
            floats([air.blown * air.u, air.gust.0, air.gust.1, air.swell]),
            floats([air.band, air.drawn, air.current, air.flare]),
            floats([air.lyre[0], air.lyre[1], 0.0, 0.0]),
            floats(air.seed),
        ];
        let buffer = |contents: &[u8], usage| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage })
        };
        let state = buffer(bytemuck::cast_slice(&state), wgpu::BufferUsages::UNIFORM);
        let quads = buffer(bytemuck::cast_slice(&quads), wgpu::BufferUsages::STORAGE);
        let view = wgpu::BindingResource::TextureView;
        let sampler = |i: usize| wgpu::BindingResource::Sampler(&self.samplers[i]);
        let lobby = self.lobby.as_ref().unwrap_or(&self.noise);
        let places = vec![
            state.as_entire_binding(),
            quads.as_entire_binding(),
            view(lobby),
            view(&self.noise),
            sampler(0),
            sampler(1),
        ];
        let shared = group(&self.device, &self.shared, places);
        let view = self.target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &shared, &[]);
            let mut last = usize::MAX;
            for (i, shade, id) in draws {
                if shade != last {
                    pass.set_pipeline(&self.pipelines[shade]);
                    last = shade;
                }
                pass.set_bind_group(1, &self.pics[id], &[]);
                pass.draw(0..6, i..i + 1);
            }
        }
        self.queue.submit([encoder.finish()]);
        let _ = self.device.poll(wgpu::PollType::Wait);
    }

    /// The device, its queue and the texture the last frame was drawn into (for `render::deliver`).
    pub fn drawn(&self) -> (&wgpu::Device, &wgpu::Queue, &wgpu::Texture) {
        (&self.device, &self.queue, &self.target)
    }

    /// The last frame as RGBA bytes.
    pub fn read(&self) -> Vec<u8> {
        crate::render::read(&self.device, &self.queue, &self.target)
    }
}
