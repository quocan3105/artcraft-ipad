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

use crate::develop::LightcraftDocument;
use crate::thermal::ThermalGovernor;

const DEVELOP_WGSL: &str = r#"
struct Uniforms {
    surface_size: vec2<f32>,
    doc_size: vec2<f32>,
    pan_zoom: vec4<f32>,     // xy=pan, z=zoom, w=split_pos (negative if disabled)
    tone_a: vec4<f32>,       // x=exposure, y=contrast, z=highlights, w=shadows
    tone_b: vec4<f32>,       // x=whites, y=blacks, z=temp, w=tint
    color_fx: vec4<f32>,     // x=vibrance, y=saturation, z=vignette, w=grain
    meta: vec4<f32>,         // x=film_preset, y=0, z=0, w=0
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var photo_tex: texture_2d<f32>;
@group(0) @binding(2) var photo_sampler: sampler;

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

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn grade_pixel(src: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    var rgb = src * pow(2.0, u.tone_a.x);
    // Temperature & Tint
    rgb.r *= 1.0 + u.tone_b.z * 0.28 + u.tone_b.w * 0.12;
    rgb.g *= 1.0 - u.tone_b.w * 0.18;
    rgb.b *= 1.0 - u.tone_b.z * 0.28 + u.tone_b.w * 0.12;

    // Blacks & Whites
    rgb = (rgb + vec3<f32>(u.tone_b.y * 0.14)) * (1.0 + u.tone_b.x * 0.25);

    // Shadows & Highlights
    let luma = clamp(dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let sw = (1.0 - luma) * (1.0 - luma);
    let hw = luma * luma;
    rgb += vec3<f32>(u.tone_a.w * 0.35 * sw + u.tone_a.z * 0.35 * hw);

    // Contrast
    rgb = (rgb - vec3<f32>(0.5)) * (1.0 + u.tone_a.y * 0.65) + vec3<f32>(0.5);

    // Teal & Orange film preset
    if (u.meta.x > 4.5 && u.meta.x < 5.5) {
        let l = clamp(dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
        rgb.r += l * 0.09 - (1.0 - l) * 0.06;
        rgb.b += (1.0 - l) * 0.10 - l * 0.05;
    }

    // Vibrance + Saturation
    let l2 = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let sat_now = clamp(max(rgb.r, max(rgb.g, rgb.b)) - min(rgb.r, min(rgb.g, rgb.b)), 0.0, 1.0);
    let sat_scale = max(0.0, 1.0 + u.color_fx.y + u.color_fx.x * (1.0 - sat_now));
    rgb = mix(vec3<f32>(l2), rgb, sat_scale);

    // Vignette
    let d = uv - vec2<f32>(0.5, 0.5);
    let vig = clamp(1.0 + u.color_fx.z * dot(d, d) * 2.1, 0.25, 1.4);
    rgb *= vig;

    // Fine organic film grain
    if (u.color_fx.w > 0.005) {
        let n = (hash12(uv * u.doc_size) - 0.5) * u.color_fx.w * 0.18;
        rgb += vec3<f32>(n);
    }

    return clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let screen_px = in.uv * u.surface_size;
    let centered = screen_px - u.surface_size * 0.5 - u.pan_zoom.xy;
    let doc_px = centered / max(u.pan_zoom.z, 0.05) + u.doc_size * 0.5;
    let doc_uv = doc_px / max(u.doc_size, vec2<f32>(1.0, 1.0));

    var out_col = vec3<f32>(0.075, 0.080, 0.092);

    if (doc_uv.x >= 0.0 && doc_uv.x <= 1.0 && doc_uv.y >= 0.0 && doc_uv.y <= 1.0) {
        let raw = textureSample(photo_tex, photo_sampler, doc_uv).rgb;
        if (u.pan_zoom.w >= 0.0 && doc_uv.x < u.pan_zoom.w) {
            out_col = raw;
        } else {
            out_col = grade_pixel(raw, doc_uv);
        }
        // Crisp white before/after divider line
        if (u.pan_zoom.w >= 0.0 && abs(doc_uv.x - u.pan_zoom.w) * u.doc_size.x * u.pan_zoom.z < 1.5) {
            out_col = vec3<f32>(1.0, 1.0, 1.0);
        }
    }
    return vec4<f32>(out_col, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DevelopUniforms {
    surface_size: [f32; 2],
    doc_size: [f32; 2],
    pan_zoom: [f32; 4],
    tone_a: [f32; 4],
    tone_b: [f32; 4],
    color_fx: [f32; 4],
    meta: [f32; 4],
}

pub struct SharedState {
    pub doc: LightcraftDocument,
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
    bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    photo_tex: wgpu::Texture,
    photo_size: (u32, u32),
    bind_group: wgpu::BindGroup,
    format: wgpu::TextureFormat,
}

pub struct LightcraftVulkanRuntime {
    pub state: Arc<Mutex<SharedState>>,
    wake: Arc<Condvar>,
    gpu_slot: Arc<Mutex<Option<VulkanSurfaceState>>>,
    shutdown: Arc<AtomicBool>,
    render_thread: Option<thread::JoinHandle<()>>,
}

impl LightcraftVulkanRuntime {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(SharedState {
            doc: LightcraftDocument::new(),
            thermal: ThermalGovernor::default(),
            surface_w: 1920,
            surface_h: 1200,
            dirty: true,
            running: true,
        }));
        let wake = Arc::new(Condvar::new());
        let gpu_slot = Arc::new(Mutex::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));

        let st_c = Arc::clone(&state);
        let wk_c = Arc::clone(&wake);
        let sl_c = Arc::clone(&gpu_slot);
        let sh_c = Arc::clone(&shutdown);

        let handle = thread::Builder::new()
            .name("lightcraft-vulkan".to_string())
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
                    st.dirty = true;
                }
                self.wake.notify_one();
            }
            Err(e) => {
                log::error!("LightCraft Vulkan create_surface failed: {e}");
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

impl Drop for LightcraftVulkanRuntime {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.state.lock().running = false;
        self.wake.notify_all();
        if let Some(h) = self.render_thread.take() {
            let _ = h.join();
        }
    }
}

fn create_photo_tex(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    ubuf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    w: u32,
    h: u32,
) -> (wgpu::Texture, wgpu::BindGroup) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lightcraft-photo-tex"),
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
        label: Some("lightcraft-bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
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

fn init_gpu(surface: &wgpu::Surface<'static>, w: u32, h: u32) -> Option<GpuCore> {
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
            label: Some("lightcraft-adreno730"),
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
        label: Some("lightcraft-develop-wgsl"),
        source: wgpu::ShaderSource::Wgsl(DEVELOP_WGSL.into()),
    });

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lightcraft-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<DevelopUniforms>() as u64),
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

    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lightcraft-pl"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lightcraft-pipeline"),
        layout: Some(&pl),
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
        label: Some("lightcraft-ubuf"),
        size: std::mem::size_of::<DevelopUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("lightcraft-sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let (photo_tex, bind_group) = create_photo_tex(&device, &bgl, &uniform_buf, &sampler, w, h);

    Some(GpuCore {
        _instance: instance,
        device,
        queue,
        pipeline,
        bgl,
        uniform_buf,
        sampler,
        photo_tex,
        photo_size: (w, h),
        bind_group,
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

        let (dw, dh) = {
            let st = state.lock();
            (st.doc.width, st.doc.height)
        };
        if core.is_none() {
            core = init_gpu(&surf.surface, dw, dh);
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

        let uniforms = {
            let mut st = state.lock();
            st.dirty = false;

            if st.doc.tex_dirty || gpu.photo_size != (st.doc.width, st.doc.height) {
                if gpu.photo_size != (st.doc.width, st.doc.height) {
                    let (t, bg) = create_photo_tex(
                        &gpu.device,
                        &gpu.bgl,
                        &gpu.uniform_buf,
                        &gpu.sampler,
                        st.doc.width,
                        st.doc.height,
                    );
                    gpu.photo_tex = t;
                    gpu.bind_group = bg;
                    gpu.photo_size = (st.doc.width, st.doc.height);
                }
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &gpu.photo_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &st.doc.source_rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(st.doc.width * 4),
                        rows_per_image: Some(st.doc.height),
                    },
                    wgpu::Extent3d {
                        width: st.doc.width,
                        height: st.doc.height,
                        depth_or_array_layers: 1,
                    },
                );
                st.doc.tex_dirty = false;
            }

            let p = st.doc.params;
            DevelopUniforms {
                surface_size: [surf.config.width as f32, surf.config.height as f32],
                doc_size: [st.doc.width as f32, st.doc.height as f32],
                pan_zoom: [
                    st.doc.viewport.pan_x,
                    st.doc.viewport.pan_y,
                    st.doc.viewport.zoom,
                    if p.split_before_after { p.split_pos } else { -1.0 },
                ],
                tone_a: [p.exposure, p.contrast, p.highlights, p.shadows],
                tone_b: [p.whites, p.blacks, p.temperature, p.tint],
                color_fx: [p.vibrance, p.saturation, p.vignette, p.grain],
                meta: [p.film_preset as f32, 0.0, 0.0, 0.0],
            }
        };

        gpu.queue
            .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        match surf.surface.get_current_texture() {
            Ok(frame) => {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut enc = gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("lightcraft-enc"),
                    });
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("lightcraft-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.075,
                                    g: 0.080,
                                    b: 0.092,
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
