#[cfg(target_os = "android")]
use jni::JNIEnv;
#[cfg(target_os = "android")]
use jni::objects::{JClass, JObject};
#[cfg(target_os = "android")]
use jni::sys::{jboolean, jfloat, jint, jstring};
#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
use crate::thermal::PowerProfile;
#[cfg(target_os = "android")]
use crate::vector_doc::VectorTool;
#[cfg(target_os = "android")]
use crate::vulkan_renderer::VectorVulkanRuntime;

#[cfg(target_os = "android")]
static RUNTIME: OnceLock<VectorVulkanRuntime> = OnceLock::new();

#[cfg(target_os = "android")]
fn rt() -> &'static VectorVulkanRuntime {
    RUNTIME.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("VectorCraftVulkan"),
        );
        VectorVulkanRuntime::new()
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeAttachSurface(
    env: JNIEnv,
    _class: JClass,
    surface: JObject,
    width: jint,
    height: jint,
) {
    let win = unsafe { ndk_sys::ANativeWindow_fromSurface(env.get_raw(), surface.as_raw()) };
    rt().attach_native_window(win, width.max(1) as u32, height.max(1) as u32);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeResizeSurface(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    rt().resize_surface(width.max(1) as u32, height.max(1) as u32);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeDetachSurface(
    _env: JNIEnv,
    _class: JClass,
) {
    rt().detach_surface();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativePointerEvent(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    x: jfloat,
    y: jfloat,
    buttons: jint,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
        if st.doc.handle_pointer(action, x, y, buttons, sw, sh) {
            st.dirty = true;
        }
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeViewportGesture(
    _env: JNIEnv,
    _class: JClass,
    dx: jfloat,
    dy: jfloat,
    scale: jfloat,
    d_rot: jfloat,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.apply_pan_zoom_rotate(dx, dy, scale, d_rot);
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeSetStyle(
    _env: JNIEnv,
    _class: JClass,
    tool: jint,
    fill_enabled: jboolean,
    fill_argb: jint,
    stroke_enabled: jboolean,
    stroke_argb: jint,
    stroke_width: jfloat,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.tool = VectorTool::from_u8(tool as u8);
        st.doc.fill_enabled = fill_enabled != 0;
        st.doc.fill_color = argb_to_f32(fill_argb as u32);
        st.doc.stroke_enabled = stroke_enabled != 0;
        st.doc.stroke_color = argb_to_f32(stroke_argb as u32);
        st.doc.stroke_width = stroke_width.clamp(0.5, 120.0);
        if let Some(idx) = st.doc.selected {
            let f = if st.doc.fill_enabled { Some(st.doc.fill_color) } else { None };
            let s = if st.doc.stroke_enabled { Some(st.doc.stroke_color) } else { None };
            let sw = st.doc.stroke_width;
            if let Some(sh) = st.doc.shapes.get_mut(idx) {
                sh.fill = f;
                sh.stroke = s;
                sh.stroke_width = sw;
            }
            st.doc.mesh_dirty = true;
        }
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
fn argb_to_f32(u: u32) -> [f32; 4] {
    [
        ((u >> 16) & 0xFF) as f32 / 255.0,
        ((u >> 8) & 0xFF) as f32 / 255.0,
        (u & 0xFF) as f32 / 255.0,
        ((u >> 24) & 0xFF) as f32 / 255.0,
    ]
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeSetViewportLocks(
    _env: JNIEnv,
    _class: JClass,
    lock_rot: jboolean,
    lock_zoom: jboolean,
    lock_frame: jboolean,
) {
    let mut st = rt().state.lock();
    st.doc.viewport.lock_rotation = lock_rot != 0;
    st.doc.viewport.lock_zoom = lock_zoom != 0;
    st.doc.viewport.lock_frame = lock_frame != 0;
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeCommand(
    _env: JNIEnv,
    _class: JClass,
    cmd: jint,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        match cmd {
            0 => { st.doc.undo(); }
            1 => { st.doc.redo(); }
            2 => st.doc.delete_selected(),
            3 => {
                let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
                st.doc.reset_viewport(sw, sh);
            }
            4 => st.doc.commit_pen_path(true),
            _ => {}
        }
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeUpdateThermal(
    _env: JNIEnv,
    _class: JClass,
    status_code: jint,
    headroom: jfloat,
    profile: jint,
) {
    let mut st = rt().state.lock();
    if profile >= 0 {
        st.thermal.profile = PowerProfile::from_u8(profile as u8);
    }
    if status_code >= 0 {
        st.thermal.update_android_thermal(status_code, headroom);
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeExportSvg(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let svg = rt().state.lock().doc.export_svg_string();
    env.new_string(svg).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_vectorcraft_1tabs8_NativeBridge_nativeGetTelemetry(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = {
        let st = rt().state.lock();
        format!(
            r#"{{"thermalTier":"{}","headroom":{:.2},"targetFps":{},"renderScale":{:.2},"emaFrameMs":{:.2},"shapes":{},"tris":{},"zoom":{:.2},"rotDeg":{:.1}}}"#,
            st.thermal.tier.label(),
            st.thermal.headroom,
            st.thermal.target_fps(),
            st.thermal.canvas_render_scale(),
            st.thermal.ema_frame_ms,
            st.doc.shapes.len(),
            st.tri_count,
            st.doc.viewport.zoom,
            st.doc.viewport.rotation_rad.to_degrees(),
        )
    };
    env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
