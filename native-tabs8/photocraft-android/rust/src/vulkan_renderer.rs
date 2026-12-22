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

use crate::engine::PhotoDocument;
use crate::thermal::ThermalGovernor;

const CANVAS_WGSL: &str = r#"
struct Uniforms {
    surface_size: vec2<f32>,
    doc_size: vec2<f32>,
    pan: vec2<f32>,
    zoom_rot: vec2<f32>,      // x = zoom, y = rotation_rad
    hover: vec4<f32>,         // xy = screen px, z = brush screen radius, w = active (1 or 0)
    hover_color: vec4<f32>,   // rgba ring color
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var doc_tex: texture_2d<f32>;
@group(0) @binding(2) var doc_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    var out: VsOut;
    let clip = p[vid];
    out.pos = vec4<f32>(clip, 0.0, 1.0);
    out.uv = vec2<f32>((clip.x + 1.0) * 0.5, (1.0 - clip.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let screen_px = in.uv * u.surface_size;
    let centered = screen_px - u.surface_size * 0.5 - u.pan;
    let c = cos(-u.zoom_rot.y);
    let s = sin(-u.zoom_rot.y);
    let rot = vec2<f32>(centered.x * c - centered.y * s, centered.x * s + centered.y * c);
    let doc_px = rot / max(u.zoom_rot.x, 0.05) + u.doc_size * 0.5;
    let doc_uv = doc_px / max(u.doc_size, vec2<f32>(1.0, 1.0));

    // Dark studio workspace background
    var color = vec3<f32>(0.095, 0.102, 0.118);

    // Subtle soft drop shadow under canvas
    let outside = max(max(-doc_px, doc_px - u.doc_size), vec2<f32>(0.0, 0.0));
    let shadow_dist = length(outside) * u.zoom_rot.x;
    if (shadow_dist > 0.0 && shadow_dist < 24.0) {
        let sh = 1.0 - smoothstep(0.0, 24.0, shadow_dist);
        color = mix(color, vec3<f32>(0.02, 0.02, 0.03), sh * 0.55);
    }

    if (doc_uv.x >= 0.0 && doc_uv.x <= 1.0 && doc_uv.y >= 0.0 && doc_uv.y <= 1.0) {
        // Transparency checkerboard
        let tile = floor(doc_px / 16.0);
        let chk = (i32(tile.x) + i32(tile.y)) & 1;
        let bg = select(vec3<f32>(0.22, 0.22, 0.24), vec3<f32>(0.30, 0.30, 0.33), chk == 0);
        let tex = textureSample(doc_tex, doc_sampler, doc_uv);
        color = mix(bg, tex.rgb, tex.a);
    }

    // Real-time GPU S Pen Air View Hover Ring (zero Dart overhead!)
    if (u.hover.w > 0.5) {
        let d = distance(screen_px, u.hover.xy);
        let r = max(u.hover.z, 4.0);
        let ring = abs(d - r);
        if (ring < 2.2) {
            let alpha = 1.0 - smoothstep(0.8, 2.2, ring);
            color = mix(color, u.hover_color.rgb, alpha * 0.92);
        }
        if (d < 2.2) {
            color = mix(color, vec3<f32>(1.0, 1.0, 1.0), 0.85);
        }
    }

    return vec4<f32>(color, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CanvasUniforms {
    surface_size: [f32; 2],
    doc_size: [f32; 2],
    pan: [f32; 2],
    zoom_rot: [f32; 2],
    hover: [f32; 4],
    hover_color: [f32; 4],
}

pub struct SharedState {
    pub doc: PhotoDocument,
    pub thermal: ThermalGovernor,
    pub surface_w: u32,
    pub surface_h: u32,
    pub dirty: bool,
    pub running: bool,
}

struct VulkanSurfaceState {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    #[cfg(target_os = "android")]
    native_window: *mut ndk_sys::ANativeWindow,
}

// Safety: native_window is only accessed on the dedicated Vulkan render thread under mutex protection.
unsafe impl Send for VulkanSurfaceState {}

impl Drop for VulkanSurfaceState {
    fn drop(&mut self) {
        // Explicit order: Rust drops fields in declaration order, so `surface` drops before `native_window`,
        // but we release `native_window` here AFTER `surface` is no longer used.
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
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    doc_texture: wgpu::Texture,
    doc_tex_size: (u32, u32),
    bind_group: wgpu::BindGroup,
    format: wgpu::TextureFormat,
}

pub struct PhotoVulkanRuntime {
    pub state: Arc<Mutex<SharedState>>,
    wake: Arc<Condvar>,
    gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>>,
    shutdown: Arc<AtomicBool>,
    render_thread: Option<thread::JoinHandle<()>>,
}

impl PhotoVulkanRuntime {
    pub fn new() -> Self {
        let doc = PhotoDocument::new(2048, 1536);
        let state = Arc::new(Mutex::new(SharedState {
            doc,
            thermal: ThermalGovernor::default(),
            surface_w: 1920,
            surface_h: 1200,
            dirty: true,
            running: true,
        }));
        let wake = Arc::new(Condvar::new());
        let gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>> = Arc::new(Mutex::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));

        let st_clone = Arc::clone(&state);
        let wake_clone = Arc::clone(&wake);
        let slot_clone = Arc::clone(&gpu_slot);
        let shut_clone = Arc::clone(&shutdown);

        let handle = thread::Builder::new()
            .name("photocraft-vulkan".to_string())
            .spawn(move || {
                render_loop(st_clone, wake_clone, slot_clone, shut_clone);
            })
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
        let raw_window = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(
            match NonNull::new(window.cast()) {
                Some(p) => p,
                None => return,
            },
        ));
        let raw_display = RawDisplayHandle::Android(AndroidDisplayHandle::new());

        let surface_res = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: raw_display,
                raw_window_handle: raw_window,
            })
        };

        match surface_res {
            Ok(surface) => {
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    width: w,
                    height: h,
                    present_mode: wgpu::PresentMode::Fifo, // VSync-locked: zero wasted GPU heat!
                    desired_maximum_frame_latency: 2,
                    alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                    view_formats: vec![],
                };
                {
                    let mut slot = self.gpu_slot.lock();
                    *slot = Some(VulkanSurfaceState {
                        surface,
                        config,
                        native_window: window,
                    });
                }
                {
                    let mut st = self.state.lock();
                    st.surface_w = w;
                    st.surface_h = h;
                    st.doc.reset_viewport(w as f32, h as f32);
                    st.dirty = true;
                }
                self.wake.notify_one();
            }
            Err(e) => {
                log::error!("PhotoCraft Vulkan create_surface failed: {e}");
                unsafe { ndk_sys::ANativeWindow_release(window) };
            }
        }
    }

    pub fn resize_surface(&self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if let Some(ref mut surf) = *self.gpu_slot.lock() {
            surf.config.width = w;
            surf.config.height = h;
        }
        let mut st = self.state.lock();
        st.surface_w = w;
        st.surface_h = h;
        st.dirty = true;
        self.wake.notify_one();
    }

    pub fn detach_surface(&self) {
        let mut slot = self.gpu_slot.lock();
        *slot = None;
    }
}

impl Drop for PhotoVulkanRuntime {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        {
            let mut st = self.state.lock();
            st.running = false;
        }
        self.wake.notify_all();
        if let Some(handle) = self.render_thread.take() {
            let _ = handle.join();
        }
    }
}

fn init_gpu_core(surface: &wgpu::Surface<'static>, doc_w: u32, doc_h: u32) -> Option<GpuCore> {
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
            label: Some("photocraft-adreno730"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults()
                .using_resolution(adapter.limits()),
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
        .unwrap_or_else(|| caps.formats.first().copied().unwrap_or(wgpu::TextureFormat::Rgba8Unorm));

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("photocraft-canvas-wgsl"),
        source: wgpu::ShaderSource::Wgsl(CANVAS_WGSL.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("photocraft-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<CanvasUniforms>() as u64),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("photocraft-pl"),
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("photocraft-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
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
        label: Some("photocraft-uniforms"),
        size: std::mem::size_of::<CanvasUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("photocraft-sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let (doc_texture, bind_group) =
        create_doc_texture(&device, &bind_group_layout, &uniform_buf, &sampler, doc_w, doc_h);

    Some(GpuCore {
        instance,
        device,
        queue,
        pipeline,
        bind_group_layout,
        uniform_buf,
        sampler,
        doc_texture,
        doc_tex_size: (doc_w, doc_h),
        bind_group,
        format,
    })
}

fn create_doc_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    w: u32,
    h: u32,
) -> (wgpu::Texture, wgpu::BindGroup) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("photocraft-doc-tex"),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("photocraft-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    (tex, bg)
}

fn render_loop(
    state: Arc<Mutex<SharedState>>,
    wake: Arc<Condvar>,
    gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>>,
    shutdown: Arc<AtomicBool>,
) {
    let mut core: Option<GpuCore> = None;
    let mut configured_size: (u32, u32) = (0, 0);
    let mut last_present = Instant::now();

    while !shutdown.load(Ordering::Relaxed) {
        // Pure event-driven sleep: 0% CPU & 0% GPU when idle!
        let min_interval = {
            let mut st = state.lock();
            while !st.dirty && st.running {
                wake.wait(&mut st);
            }
            if !st.running {
                break;
            }
            st.thermal.min_frame_interval()
        };

        // Thermal frame pacing (120Hz cool -> 90Hz warm -> 60Hz hot -> 30Hz critical)
        let elapsed = last_present.elapsed();
        if elapsed < min_interval {
            thread::sleep(min_interval - elapsed);
        }

        let frame_start = Instant::now();

        let mut slot_guard = gpu_slot.lock();
        let Some(surf_state) = slot_guard.as_mut() else {
            let mut st = state.lock();
            st.dirty = false;
            continue;
        };

        let (doc_w, doc_h) = {
            let st = state.lock();
            (st.doc.width, st.doc.height)
        };

        if core.is_none() {
            core = init_gpu_core(&surf_state.surface, doc_w, doc_h);
            configured_size = (0, 0);
        }
        let Some(gpu) = core.as_mut() else {
            let mut st = state.lock();
            st.dirty = false;
            continue;
        };

        if configured_size != (surf_state.config.width, surf_state.config.height)
            || surf_state.config.format != gpu.format
        {
            surf_state.config.format = gpu.format;
            surf_state.surface.configure(&gpu.device, &surf_state.config);
            configured_size = (surf_state.config.width, surf_state.config.height);
        }

        // Snapshot minimal data & upload ONLY dirty rect to Adreno 730 VRAM
        let uniforms = {
            let mut st = state.lock();
            st.dirty = false;

            if st.doc.doc_resized || gpu.doc_tex_size != (st.doc.width, st.doc.height) {
                let (tex, bg) = create_doc_texture(
                    &gpu.device,
                    &gpu.bind_group_layout,
                    &gpu.uniform_buf,
                    &gpu.sampler,
                    st.doc.width,
                    st.doc.height,
                );
                gpu.doc_texture = tex;
                gpu.bind_group = bg;
                gpu.doc_tex_size = (st.doc.width, st.doc.height);
                st.doc.doc_resized = false;
                let (dw, dh) = (st.doc.width, st.doc.height);
                st.doc.dirty_rect.union_box(0, 0, dw, dh);
            }

            if let Some(dirty) = st.doc.dirty_rect.take() {
                let rw = dirty.x1 - dirty.x0;
                let rh = dirty.y1 - dirty.y0;
                let stride = st.doc.width * 4;
                let offset = (dirty.y0 * stride + dirty.x0 * 4) as usize;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &gpu.doc_texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: dirty.x0,
                            y: dirty.y0,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &st.doc.composite[offset..],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(st.doc.height),
                    },
                    wgpu::Extent3d {
                        width: rw,
                        height: rh,
                        depth_or_array_layers: 1,
                    },
                );
            }

            let hover_radius = st.doc.brush.size_px * 0.5 * st.doc.viewport.zoom;
            let ring_col = if st.doc.hover.barrel_pressed
                || st.doc.brush.tool == crate::engine::ToolKind::Eraser
            {
                [1.0, 0.42, 0.42, 1.0]
            } else {
                [0.45, 0.82, 1.0, 1.0]
            };

            CanvasUniforms {
                surface_size: [surf_state.config.width as f32, surf_state.config.height as f32],
                doc_size: [st.doc.width as f32, st.doc.height as f32],
                pan: [st.doc.viewport.pan_x, st.doc.viewport.pan_y],
                zoom_rot: [st.doc.viewport.zoom, st.doc.viewport.rotation_rad],
                hover: [
                    st.doc.hover.screen_x,
                    st.doc.hover.screen_y,
                    hover_radius,
                    if st.doc.hover.active { 1.0 } else { 0.0 },
                ],
                hover_color: ring_col,
            }
        };

        gpu.queue
            .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        match surf_state.surface.get_current_texture() {
            Ok(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut encoder =
                    gpu.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("photocraft-enc"),
                        });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("photocraft-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.095,
                                    g: 0.102,
                                    b: 0.118,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        occlusion_query_set: None,
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&gpu.pipeline);
                    pass.set_bind_group(0, &gpu.bind_group, &[]);
                    pass.draw(0..3, 0..1);
                }
                gpu.queue.submit(Some(encoder.finish()));
                frame.present();
                last_present = Instant::now();
                let ms = frame_start.elapsed().as_secs_f32() * 1000.0;
                state.lock().thermal.record_frame_time_ms(ms);
            }
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                configured_size = (0, 0);
                state.lock().dirty = true;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                log::error!("PhotoCraft Vulkan OutOfMemory");
                core = None;
            }
            Err(_) => {}
        }
    }
    let _ = core.take().map(|c| c.instance);
}
