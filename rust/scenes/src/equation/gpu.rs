//! Draws 数学公式's frames on the graphics chip with wgpu, offscreen: the paper once, then for every frame
//! the lobby and the paper in one pass over the screen and one instanced draw of every shape on them.

use wgpu::util::DeviceExt;

use super::atlas::Atlas;
use super::prim::{Frame, Prim};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SHADER: &str = concat!(include_str!("equation.wgsl"), include_str!("shapes.wgsl"), include_str!("paper.wgsl"));

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    shapes: wgpu::RenderPipeline,
    base: wgpu::RenderPipeline,
    paper_maker: wgpu::RenderPipeline,
    target: wgpu::Texture,
    pub paper: wgpu::Texture,
    lobby: wgpu::TextureView,
    atlas: wgpu::TextureView,
    blank: wgpu::TextureView,
    /// The adapter's name and kind, e.g. "llvmpipe (LLVM ...), Cpu".
    pub adapter: String,
}

fn texture(device: &wgpu::Device, w: u32, h: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage,
        view_formats: &[],
    })
}

fn picture(chip: &crate::render::Chip, w: u32, h: u32, rgba: &[u8]) -> wgpu::TextureView {
    let tex = texture(&chip.device, w, h, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None };
    chip.queue.write_texture(tex.as_image_copy(), rgba, rows, tex.size());
    tex.create_view(&Default::default())
}

fn bindings(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let list = |visibility| {
        (
            visibility,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        )
    };
    let uniform =
        wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    let sample_type = wgpu::TextureSampleType::Float { filterable: false };
    let image = (
        wgpu::ShaderStages::FRAGMENT,
        wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
    );
    let all = [
        list(wgpu::ShaderStages::VERTEX),
        list(wgpu::ShaderStages::FRAGMENT),
        image,
        image,
        (wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
        image,
    ];
    let entry = |(i, (visibility, ty)): (usize, (wgpu::ShaderStages, wgpu::BindingType))| wgpu::BindGroupLayoutEntry {
        binding: i as u32,
        visibility,
        ty,
        count: None,
    };
    let entries: Vec<_> = all.into_iter().enumerate().map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}

impl Renderer {
    /// A renderer for frames of width x height over `lobby`, RGBA bytes of that size.
    pub fn new(width: u32, height: u32, lobby: &[u8], atlas: &Atlas) -> Result<Self, String> {
        Self::on(&crate::render::open()?, width, height, lobby, atlas)
    }

    /// The same on a given device (the stage's, in the app).
    pub fn on(chip: &crate::render::Chip, width: u32, height: u32, lobby: &[u8], atlas: &Atlas) -> Result<Self, String> {
        let (device, queue, info) = (chip.device.clone(), chip.queue.clone(), chip.info.clone());
        let module = device
            .create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = bindings(&device);
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |vs: &str, fs: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&whole),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let shapes = pipeline("vs", "fs", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        let (base, paper_maker) = (pipeline("vs_all", "fs_base", None), pipeline("vs_all", "fs_paper", None));
        let target = texture(&device, width, height, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let paper =
            texture(&device, width, height, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
        let atlas = if atlas.height > 0 {
            picture(chip, atlas.width as u32, atlas.height as u32, &atlas.rgba)
        } else {
            picture(chip, 1, 1, &[0; 4])
        };
        let (lobby, blank) = (picture(chip, width, height, lobby), picture(chip, 1, 1, &[0; 4]));
        let adapter = format!("{} ({:?}, {:?})", info.name, info.device_type, info.backend);
        Ok(Self { device, queue, layout, shapes, base, paper_maker, target, paper, lobby, atlas, blank, adapter })
    }

    fn draw(&self, frame: &Frame, making_paper: bool) {
        let buffer = |contents: &[u8], usage| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage })
        };
        let one = [Prim::default()];
        let prims =
            buffer(bytemuck::cast_slice(if frame.prims.is_empty() { &one } else { &frame.prims }), wgpu::BufferUsages::STORAGE);
        let none = [[0.0f32; 2]];
        let points = buffer(
            bytemuck::cast_slice(if frame.points.is_empty() { &none } else { &frame.points }),
            wgpu::BufferUsages::STORAGE,
        );
        let globals = buffer(bytemuck::bytes_of(&frame.globals), wgpu::BufferUsages::UNIFORM);
        let paper = self.paper.create_view(&Default::default());
        let shown = if making_paper { &self.blank } else { &paper };
        let resources = [
            prims.as_entire_binding(),
            points.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.lobby),
            wgpu::BindingResource::TextureView(shown),
            globals.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.atlas),
        ];
        let entries: Vec<_> = resources
            .into_iter()
            .enumerate()
            .map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource })
            .collect();
        let group =
            self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &entries });
        let view = if making_paper { paper.clone() } else { self.target.create_view(&Default::default()) };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(if making_paper && std::env::var_os("PROBE_RED").is_some() { wgpu::Color::RED } else { wgpu::Color::TRANSPARENT }), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(if making_paper { &self.paper_maker } else { &self.base });
            pass.draw(0..3, 0..1);
            if !making_paper && !frame.prims.is_empty() {
                pass.set_pipeline(&self.shapes);
                pass.draw(0..6, 0..frame.prims.len() as u32);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Draws the paper once (only the frame's globals matter); every frame lays it on.
    pub fn set_paper(&self, frame: &Frame) {
        self.draw(frame, true);
    }

    /// Draws one frame and waits until the chip is done.
    pub fn render(&self, frame: &Frame) {
        self.draw(frame, false);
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

#[cfg(test)]
mod tests {
    use super::super::atlas::Atlas;
    use super::super::prim::{Frame, Globals};
    use super::Renderer;

    #[test]
    fn draws_a_dot_over_the_lobby() {
        let _turn = crate::render::one_at_a_time();
        let (w, h) = (64u32, 32u32);
        let lobby: Vec<u8> = (0..w * h).flat_map(|_| [0u8, 0, 255, 255]).collect();
        // No Vulkan, Metal or DX12 driver at all: nothing to test here.
        let Ok(gpu) = Renderer::new(w, h, &lobby, &Atlas::new(64)) else { return };
        let mut frame = Frame::new(Globals { size: [64.0, 32.0, 0.01, 0.0], ..Globals::default() });
        frame.disc([4.0, 16.0], 3.0, 0.0, "#ff0000", 0.5);
        gpu.render(&frame);
        let px = gpu.read();
        let at = |x: u32, y: u32| &px[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize];
        assert_eq!(at(50, 16), [0, 0, 255, 255]);
        let mid = at(4, 16);
        assert!((126..=129).contains(&mid[0]) && (126..=129).contains(&mid[2]), "{mid:?}");
    }
}
