//! Draws a scene's frames with the scenes crate's shader onto any texture: an offscreen one (tests,
//! the layered-window fallback) or a swap chain's (the DirectComposition window). Unlike
//! scenes::gpu::Renderer it shares the device with a surface, takes the surface's format, and over
//! the game leaves the lobby picture out (the game shows through), drawing on transparent.

use scenes::prim::{Frame, Prim, PICTURE};
use std::sync::{Arc, OnceLock};

/// Which adapter to ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapter {
    /// The system's choice (high performance first).
    Default,
    /// The chip the desktop is shown on (Windows: the DXGI adapter with a monitor). On a hybrid laptop the
    /// high-performance chip has no monitor, and a swap chain made on it may present nothing over the game.
    Display,
    /// The software one: WARP on Windows (DX12), llvmpipe / lavapipe elsewhere.
    Software,
}

/// An instance, adapter, device and queue. On Windows only DX12 (DirectComposition needs it).
#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The first error the device gave. wgpu's own answer to one is a panic, which closed the app when a driver
    /// was updated or reset.
    fault: Arc<OnceLock<String>>,
}

impl Gpu {
    pub fn new(which: Adapter) -> Result<Self, String> {
        let backends = if cfg!(windows) {
            wgpu::Backends::DX12
        } else {
            wgpu::Backends::all()
        };
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: which == Adapter::Software,
            compatible_surface: None,
        };
        let adapter = if which == Adapter::Display {
            display_adapter(&instance, backends)?
        } else {
            pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_limits: adapter.limits(),
                ..Default::default()
            }))
                .map_err(|e| e.to_string())?;
        let fault = Arc::new(OnceLock::new());
        let (failed, lost) = (fault.clone(), fault.clone());
        device.on_uncaptured_error(Box::new(move |error: wgpu::Error| {
            let _ = failed.set(error.to_string().split_whitespace().collect::<Vec<_>>().join(" "));
        }));
        device.set_device_lost_callback(move |_, why| {
            let _ = lost.set(format!("the device was lost: {why}"));
        });
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            fault,
        })
    }

    /// Err once the device was lost or refused something: nothing drawn on it since can be trusted, and a new
    /// `Gpu` has to be opened.
    pub fn check(&self) -> Result<(), String> {
        self.fault.get().map_or(Ok(()), |why| Err(why.clone()))
    }

    /// Asks the device for a little memory: one lost while nothing was drawn only says so when it is used. Never
    /// waits for what another thread draws.
    pub fn answers(&self) -> bool {
        let _ = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.check().is_ok()
    }

    /// The same, its queue asked too: before a scene is made.
    pub fn works(&self) -> bool {
        self.queue.submit([]);
        self.answers()
    }

    /// A buffer holding these bytes (a multiple of 4). Not wgpu's create_buffer_init: that one maps the buffer, and
    /// panics when the device was lost.
    fn buffer(&self, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    /// The adapter's name, kind and backend, e.g. "Microsoft Basic Render Driver (Cpu, Dx12)".
    pub fn name(&self) -> String {
        describe(&self.adapter.get_info())
    }

    /// Whether this is the software adapter (WARP, llvmpipe).
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }
}

/// An adapter for the log: name, kind (DiscreteGpu / IntegratedGpu / Cpu), backend and PCI ids.
pub fn describe(info: &wgpu::AdapterInfo) -> String {
    format!("{} ({:?}, {:?}, {:04x}:{:04x})", info.name, info.device_type, info.backend, info.vendor, info.device)
}

/// Every adapter this build can use, for the log.
pub fn adapters() -> Vec<String> {
    let backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::all() };
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    instance.enumerate_adapters(backends).iter().map(|a| describe(&a.get_info())).collect()
}

/// The adapter the desktop is shown on: on Windows the one whose PCI ids match a DXGI adapter with a monitor.
fn display_adapter(instance: &wgpu::Instance, backends: wgpu::Backends) -> Result<wgpu::Adapter, String> {
    #[cfg(windows)]
    let shown = crate::window::display_ids();
    #[cfg(not(windows))]
    let shown: Vec<(u32, u32)> = Vec::new();
    let all = instance.enumerate_adapters(backends);
    let real = |a: &&wgpu::Adapter| a.get_info().device_type != wgpu::DeviceType::Cpu;
    all.iter()
        .filter(real)
        .find(|a| {
            let info = a.get_info();
            shown.is_empty() || shown.contains(&(info.vendor, info.device))
        })
        .cloned()
        .ok_or_else(|| format!("no hardware adapter drives a monitor (monitors on {shown:04x?})"))
}

fn texture(
    device: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// The scene shader set up for one size and target format.
pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    still_pipeline: wgpu::RenderPipeline,
    lobby: wgpu::TextureView,
    still: wgpu::Texture,
    blank: wgpu::TextureView,
    size: wgpu::Buffer,
    /// A lobby under the scene (previews): layer-0 pictures are kept.
    with_lobby: bool,
}

const STILL: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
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
}

impl Painter {
    /// A painter for width x height frames in `format`; lobby: RGBA bytes of that size under the scene
    /// (a preview), or None over the game.
    pub fn new(
        gpu: &Gpu,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        lobby: Option<&[u8]>,
    ) -> Self {
        let device = &gpu.device;
        let source = wgpu::ShaderSource::Wgsl(include_str!("../../scenes/src/scene.wgsl").into());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source,
        });
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let lobby_tex = texture(device, width, height, STILL, usage);
        if let Some(bytes) = lobby {
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            };
            gpu.queue
                .write_texture(lobby_tex.as_image_copy(), bytes, layout, lobby_tex.size());
        }
        let still = texture(
            device,
            width,
            height,
            STILL,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
        );
        let blank = texture(device, 1, 1, STILL, usage).create_view(&Default::default());
        let dims = [width as f32, height as f32, 0.0, 0.0];
        let size = gpu.buffer(bytemuck::cast_slice(&dims), wgpu::BufferUsages::UNIFORM);
        Self {
            pipeline: pipeline(device, &shader, format),
            still_pipeline: pipeline(device, &shader, STILL),
            lobby: lobby_tex.create_view(&Default::default()),
            still,
            blank,
            size,
            with_lobby: lobby.is_some(),
        }
    }

    fn draw(
        &self,
        gpu: &Gpu,
        frame: &Frame,
        pipeline: &wgpu::RenderPipeline,
        onto: &wgpu::TextureView,
        still: &wgpu::TextureView,
    ) {
        let device = &gpu.device;
        let lobby_picture = |p: &Prim| p.kind[0] == PICTURE && p.s0[0] == 0.0;
        let prims: Vec<Prim> = frame
            .prims
            .iter()
            .copied()
            .filter(|p| self.with_lobby || !lobby_picture(p))
            .collect();
        let storage = |bytes: &[u8]| gpu.buffer(bytes, wgpu::BufferUsages::STORAGE);
        let one = [Prim::default()];
        let prim_buf = storage(bytemuck::cast_slice(if prims.is_empty() {
            &one
        } else {
            &prims
        }));
        let none = [[0.0f32; 2]];
        let points = storage(bytemuck::cast_slice(if frame.points.is_empty() {
            &none
        } else {
            &frame.points
        }));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: prim_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: points.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.lobby),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(still),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.size.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: onto,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..6, 0..prims.len() as u32);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    /// Draws the scene's still picture (layer 1) once.
    pub fn set_still(&self, gpu: &Gpu, frame: &Frame) {
        let view = self.still.create_view(&Default::default());
        self.draw(gpu, frame, &self.still_pipeline, &view, &self.blank);
    }

    /// The still picture's texture (Rgba8Unorm, this painter's size), for `Scene::draw_into`.
    pub fn still_texture(&self) -> &wgpu::Texture {
        &self.still
    }

    /// A frame a scene drew itself (`Scene::pixels`): premultiplied RGBA bytes of this painter's size
    /// become the still picture, which the scene's `frame` shows.
    pub fn set_still_pixels(&self, gpu: &Gpu, rgba: &[u8]) {
        let size = self.still.size();
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 4),
            rows_per_image: None,
        };
        gpu.queue.write_texture(self.still.as_image_copy(), rgba, layout, size);
    }

    /// Draws one frame onto `onto` (a view of a texture in this painter's format and size).
    pub fn render(&self, gpu: &Gpu, frame: &Frame, onto: &wgpu::TextureView) {
        let view = self.still.create_view(&Default::default());
        self.draw(gpu, frame, &self.pipeline, onto, &view);
    }
}

/// An offscreen target: frames drawn into it and read back as premultiplied bytes in its format.
pub struct Offscreen {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl Offscreen {
    pub fn new(gpu: &Gpu, width: u32, height: u32, format: wgpu::TextureFormat) -> Self {
        let texture = texture(
            &gpu.device,
            width,
            height,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            width,
            height,
        }
    }

    /// The last frame's bytes, 4 per pixel, rows packed, waiting for the chip; Err when the device gave none.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>, String> {
        gpu.check()?;
        let row = self.width * 4;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(padded * self.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded),
            rows_per_image: None,
        };
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout,
            },
            self.texture.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let (sender, answer) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |ready| {
            let _ = sender.send(ready.is_ok());
        });
        let _ = gpu.device.poll(wgpu::PollType::Wait);
        if answer.try_recv() != Ok(true) {
            gpu.check()?;
            return Err("the frame could not be read back".into());
        }
        let mapped = buffer.slice(..).get_mapped_range();
        Ok(mapped
            .chunks(padded as usize)
            .flat_map(|line| &line[..row as usize])
            .copied()
            .collect())
    }
}

/// Waits until the chip has drawn everything submitted.
pub fn finish(gpu: &Gpu) {
    let _ = gpu.device.poll(wgpu::PollType::Wait);
}
