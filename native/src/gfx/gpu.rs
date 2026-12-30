//! gfx/gpu.rs
//! Graphics device and window surface.

use femtovg::renderer::WGPURenderer;
use std::sync::Arc;
use winit::window::Window;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    modes: Vec<wgpu::PresentMode>,
    frame: Option<wgpu::SurfaceTexture>,
    pub adapter: String,
}

/// Runs a future of wgpu, which completes without an executor on native backends.
fn wait<F: Future>(future: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Unpark(std::thread::current())).into();
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(output) => return output,
            std::task::Poll::Pending => std::thread::park(),
        }
    }
}

impl Gpu {
    pub fn new(window: Arc<Window>, vsync: bool) -> Result<Gpu, String> {
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        options.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        let instance = wgpu::Instance::new(options);
        let size = window.inner_size();
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let request = |force_fallback_adapter| {
            wait(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter,
                compatible_surface: Some(&surface),
                ..Default::default()
            }))
        };
        let adapter = request(false).or_else(|_| request(true)).map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("urlate"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;

        let caps = surface.get_capabilities(&adapter);
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|f| caps.formats.contains(f))
            .or(caps.formats.first().copied())
            .ok_or("The window has no usable surface format")?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("The window surface is not supported")?;
        config.format = format;
        config.desired_maximum_frame_latency = 1;
        config.alpha_mode = wgpu::CompositeAlphaMode::Auto;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT | (caps.usages & wgpu::TextureUsages::COPY_SRC);
        let mut gpu = Gpu {
            device,
            queue,
            surface,
            config,
            modes: caps.present_modes,
            frame: None,
            adapter: format!("{} ({:?})", info.name, info.backend),
        };
        gpu.set_vsync(vsync);
        Ok(gpu)
    }

    pub fn renderer(&self) -> WGPURenderer {
        WGPURenderer::new(self.device.clone(), self.queue.clone())
    }

    pub fn max_size(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        use wgpu::PresentMode::*;
        self.frame = None;
        let wanted: &[wgpu::PresentMode] = if vsync { &[Fifo] } else { &[Immediate, Mailbox, Fifo] };
        self.config.present_mode = wanted.iter().copied().find(|m| self.modes.contains(m)).unwrap_or(Fifo);
        self.surface.configure(&self.device, &self.config);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.frame = None;
        self.config.width = width.clamp(1, self.max_size());
        self.config.height = height.clamp(1, self.max_size());
        self.surface.configure(&self.device, &self.config);
    }
}

/* ---- Frames ------------------------------------------------------------- */

impl Gpu {
    /// Waits for the next frame of the window. Returns false when there is none to draw on now.
    pub fn begin(&mut self) -> bool {
        use wgpu::CurrentSurfaceTexture::*;
        if self.frame.is_some() {
            return true;
        }
        self.frame = match self.surface.get_current_texture() {
            Success(frame) => Some(frame),
            Suboptimal(frame) => {
                drop(frame);
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    Success(frame) | Suboptimal(frame) => Some(frame),
                    _ => None,
                }
            }
            Outdated | Lost => {
                self.surface.configure(&self.device, &self.config);
                None
            }
            Timeout | Occluded | Validation => None,
        };
        self.frame.is_some()
    }

    /// Shows what was drawn on the canvas since `begin`.
    pub fn present(&mut self, canvas: &mut super::Cv, capture: Option<&std::path::Path>) {
        let Some(frame) = self.frame.take() else { return };
        let commands = canvas.flush_to_output(&frame.texture);
        self.queue.submit(commands);
        if let Some(path) = capture
            && let Err(error) = self.capture(&frame.texture, path)
        {
            eprintln!("Failed to save the picture: {error}");
        }
        self.queue.present(frame);
    }

    fn capture(&self, texture: &wgpu::Texture, path: &std::path::Path) -> Result<(), String> {
        if !self.config.usage.contains(wgpu::TextureUsages::COPY_SRC) {
            return Err("the surface can not be copied".to_string());
        }
        let size = texture.size();
        let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: row as u64 * size.height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size.height),
                },
            },
            size,
        );
        self.queue.submit(Some(encoder.finish()));
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        let data = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        let bgra = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut pixels = Vec::with_capacity((size.width * size.height * 3) as usize);
        for line in data.chunks(row as usize) {
            for p in line[..size.width as usize * 4].chunks(4) {
                pixels.extend(if bgra { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] });
            }
        }
        image::RgbImage::from_raw(size.width, size.height, pixels)
            .ok_or("bad size")?
            .save(path)
            .map_err(|e| e.to_string())
    }
}
