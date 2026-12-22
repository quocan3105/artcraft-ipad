use std::num::NonZeroU64;
#[cfg(target_os = "android")]
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use parking_lot::{Condvar, Mutex};
#[cfg(target_os = "android")]
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::thermal::ThermalGovernor;
use crate::vector_doc::{VecVertex, VectorDocument};

const VECTOR_WGSL: &str = r#"
struct CameraUniform {
    surface_size: vec2<f32>,
    artboard_size: vec2<f32>,
    pan: vec2<f32>,
    zoom_rot: vec2<f32>, // x=zoom, y=rot_rad
};

@group(0) @binding(0) var<uniform> cam: CameraUniform;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let centered = (in.pos - cam.artboard_size * 0.5) * cam.zoom_rot.x;
    let c = cos(cam.zoom_rot.y);
    let s = sin(cam.zoom_rot.y);
    let rot = vec2<f32>(centered.x * c - centered.y * s, centered.x * s + centered.y * c);
    let screen = rot + cam.surface_size * 0.5 + cam.pan;
    let ndc = vec2<f32>(
        (screen.x / max(cam.surface_size.x, 1.0)) * 2.0 - 1.0,
        1.0 - (screen.y / max(cam.surface_size.y, 1.0)) * 2.0
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    surface_size: [f32; 2],
    artboard_size: [f32; 2],
    pan: [f32; 2],
    zoom_rot: [f32; 2],
}

pub struct SharedState {
    pub doc: VectorDocument,
    pub thermal: ThermalGovernor,
    pub surface_w: u32,
    pub surface_h: u32,
    pub dirty: bool,
    pub running: bool,
    pub tri_count: usize,
}

struct VulkanSurfaceState {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    #[cfg(target_os = "android")]
    native_window: *mut ndk_sys::ANativeWindow,
}

unsafe impl Send for VulkanSurfaceState {}

impl Drop for VulkanSurfaceState {
    fn drop(&mut self) {
        #[cfg(target_os = "android")]
        unsafe {
            if !self.native_window.is_null() {
                ndk_sys::ANativeWindow_release(self.native_window);
                self.native_window = std::ptr::null_mut();
            }
        }
    }
}

struct GpuCore {
    _instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    vb_cap: usize,
    ib_cap: usize,
    index_count: u32,
    format: wgpu::TextureFormat,
}

pub struct VectorVulkanRuntime {
    pub state: Arc<Mutex<SharedState>>,
    wake: Arc<Condvar>,
    gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>>,
    shutdown: Arc<AtomicBool>,
    render_thread: Option<thread::JoinHandle<()>>,
}

impl VectorVulkanRuntime {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(SharedState {
            doc: VectorDocument::new(),
            thermal: ThermalGovernor::default(),
            surface_w: 1920,
            surface_h: 1200,
            dirty: true,
            running: true,
            tri_count: 0,
        }));
        let wake = Arc::new(Condvar::new());
        let gpu_slot = Arc::new(Mutex::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));

        let st_c = Arc::clone(&state);
        let wk_c = Arc::clone(&wake);
        let sl_c = Arc::clone(&gpu_slot);
        let sh_c = Arc::clone(&shutdown);

        let handle = thread::Builder::new()
            .name("vectorcraft-vulkan".to_string())
            .spawn(move || render_loop(st_c, wk_c, sl_c, sh_c))
            .ok();

        Self {
            state,
            wake,
            gpu_slot,
            shutdown,
            render_thread: handle,
        }
    }

    pub fn notify_dirty(&self) {
        let mut st = self.state.lock();
        st.dirty = true;
        self.wake.notify_one();
    }

    #[cfg(target_os = "android")]
    pub fn attach_native_window(&self, window: *mut ndk_sys::ANativeWindow, width: u32, height: u32) {
        if window.is_null() {
            return;
        }
        let w = width.max(1);
        let h = height.max(1);
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        let Some(nn) = NonNull::new(window.cast()) else {
            return;
        };
        let raw_window = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(nn));
        let raw_display = RawDisplayHandle::Android(AndroidDisplayHandle::new());

        match unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: raw_display,
                raw_window_handle: raw_window,
            })
        } {
            Ok(surface) => {
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    width: w,
                    height: h,
                    present_mode: wgpu::PresentMode::Fifo,
                    desired_maximum_frame_latency: 2,
                    alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                    view_formats: vec![],
                };
                *self.gpu_slot.lock() = Some(VulkanSurfaceState {
                    surface,
                    config,
                    native_window: window,
                });
                {
                    let mut st = self.state.lock();
                    st.surface_w = w;
                    st.surface_h = h;
                    st.doc.reset_viewport(w as f32, h as f32);
                    st.doc.mesh_dirty = true;
                    st.dirty = true;
                }
                self.wake.notify_one();
            }
            Err(e) => {
                log::error!("VectorCraft Vulkan surface failed: {e}");
                unsafe { ndk_sys::ANativeWindow_release(window) };
            }
        }
    }

    pub fn resize_surface(&self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if let Some(ref mut s) = *self.gpu_slot.lock() {
            s.config.width = w;
            s.config.height = h;
        }
        let mut st = self.state.lock();
        st.surface_w = w;
        st.surface_h = h;
        st.dirty = true;
        self.wake.notify_one();
    }

    pub fn detach_surface(&self) {
        *self.gpu_slot.lock() = None;
    }
}

impl Drop for VectorVulkanRuntime {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.state.lock().running = false;
        self.wake.notify_all();
        if let Some(h) = self.render_thread.take() {
            let _ = h.join();
        }
    }
}

fn init_gpu(surface: &wgpu::Surface<'static>) -> Option<GpuCore> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(surface),
        force_fallback_adapter: false,
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("vectorcraft-adreno730"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .ok()?;

    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| *f == wgpu::TextureFormat::Rgba8Unorm || *f == wgpu::TextureFormat::Bgra8Unorm)
        .unwrap_or(wgpu::TextureFormat::Rgba8Unorm);

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("vectorcraft-wgsl"),
        source: wgpu::ShaderSource::Wgsl(VECTOR_WGSL.into()),
    });

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("vectorcraft-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(std::mem::size_of::<CameraUniform>() as u64),
            },
            count: None,
        }],
    });

    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("vectorcraft-pl"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("vectorcraft-pipeline"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<VecVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 8,
                        shader_location: 1,
                    },
                ],
            }],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vectorcraft-cam"),
        size: std::mem::size_of::<CameraUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("vectorcraft-bg"),
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buf.as_entire_binding(),
        }],
    });

    let vb_cap = 16_384;
    let ib_cap = 32_768;
    let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vectorcraft-vb"),
        size: (vb_cap * std::mem::size_of::<VecVertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let index_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vectorcraft-ib"),
        size: (ib_cap * std::mem::size_of::<u32>()) as u64,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    Some(GpuCore {
        _instance: instance,
        device,
        queue,
        pipeline,
        uniform_buf,
        bind_group,
        vertex_buf,
        index_buf,
        vb_cap,
        ib_cap,
        index_count: 0,
        format,
    })
}

fn render_loop(
    state: Arc<Mutex<SharedState>>,
    wake: Arc<Condvar>,
    gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>>,
    shutdown: Arc<AtomicBool>,
) {
    let mut core: Option<GpuCore> = None;
    let mut configured = (0u32, 0u32);
    let mut last_present = Instant::now();

    while !shutdown.load(Ordering::Relaxed) {
        let min_iv = {
            let mut st = state.lock();
            while !st.dirty && st.running {
                wake.wait(&mut st);
            }
            if !st.running {
                break;
            }
            st.thermal.min_frame_interval()
        };

        let el = last_present.elapsed();
        if el < min_iv {
            thread::sleep(min_iv - el);
        }

        let t0 = Instant::now();
        let mut slot = gpu_slot.lock();
        let Some(surf) = slot.as_mut() else {
            state.lock().dirty = false;
            continue;
        };

        if core.is_none() {
            core = init_gpu(&surf.surface);
            configured = (0, 0);
        }
        let Some(gpu) = core.as_mut() else {
            state.lock().dirty = false;
            continue;
        };

        if configured != (surf.config.width, surf.config.height) || surf.config.format != gpu.format
        {
            surf.config.format = gpu.format;
            surf.surface.configure(&gpu.device, &surf.config);
            configured = (surf.config.width, surf.config.height);
        }

        let (cam, maybe_mesh) = {
            let mut st = state.lock();
            st.dirty = false;
            let mesh = if st.doc.mesh_dirty {
                let tol = st.thermal.tessellation_tolerance(st.doc.viewport.zoom);
                let m = st.doc.tessellate(tol);
                st.tri_count = m.1.len() / 3;
                st.doc.mesh_dirty = false;
                Some(m)
            } else {
                None
            };
            let c = CameraUniform {
                surface_size: [surf.config.width as f32, surf.config.height as f32],
                artboard_size: [st.doc.artboard_w, st.doc.artboard_h],
                pan: [st.doc.viewport.pan_x, st.doc.viewport.pan_y],
                zoom_rot: [st.doc.viewport.zoom, st.doc.viewport.rotation_rad],
            };
            (c, mesh)
        };

        if let Some((verts, indices)) = maybe_mesh {
            if verts.len() > gpu.vb_cap {
                gpu.vb_cap = verts.len().next_power_of_two();
                gpu.vertex_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("vectorcraft-vb"),
                    size: (gpu.vb_cap * std::mem::size_of::<VecVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            if indices.len() > gpu.ib_cap {
                gpu.ib_cap = indices.len().next_power_of_two();
                gpu.index_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("vectorcraft-ib"),
                    size: (gpu.ib_cap * std::mem::size_of::<u32>()) as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            if !verts.is_empty() && !indices.is_empty() {
                gpu.queue
                    .write_buffer(&gpu.vertex_buf, 0, bytemuck::cast_slice(&verts));
                gpu.queue
                    .write_buffer(&gpu.index_buf, 0, bytemuck::cast_slice(&indices));
            }
            gpu.index_count = indices.len() as u32;
        }

        gpu.queue
            .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&cam));

        match surf.surface.get_current_texture() {
            Ok(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut enc = gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("vectorcraft-enc"),
                    });
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("vectorcraft-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.09,
                                    g: 0.098,
                                    b: 0.115,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        occlusion_query_set: None,
                        timestamp_writes: None,
                    });
                    if gpu.index_count > 0 {
                        pass.set_pipeline(&gpu.pipeline);
                        pass.set_bind_group(0, &gpu.bind_group, &[]);
                        pass.set_vertex_buffer(0, gpu.vertex_buf.slice(..));
                        pass.set_index_buffer(gpu.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..gpu.index_count, 0, 0..1);
                    }
                }
                gpu.queue.submit(Some(enc.finish()));
                frame.present();
                last_present = Instant::now();
                state
                    .lock()
                    .thermal
                    .record_frame_time_ms(t0.elapsed().as_secs_f32() * 1000.0);
            }
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                configured = (0, 0);
                state.lock().dirty = true;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                core = None;
            }
            Err(_) => {}
        }
    }
}
