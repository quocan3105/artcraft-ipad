#[cfg(target_os = "android")]
use jni::JNIEnv;
#[cfg(target_os = "android")]
use jni::objects::{JClass, JObject, JString};
#[cfg(target_os = "android")]
use jni::sys::{jboolean, jfloat, jint, jstring};
#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
use crate::cad_doc::CadTool;
#[cfg(target_os = "android")]
use crate::thermal::PowerProfile;
#[cfg(target_os = "android")]
use crate::vulkan_renderer::CadVulkanRuntime;

#[cfg(target_os = "android")]
static RUNTIME: OnceLock<CadVulkanRuntime> = OnceLock::new();

#[cfg(target_os = "android")]
fn rt() -> &'static CadVulkanRuntime {
    RUNTIME.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("CADCraftVulkan"),
        );
        CadVulkanRuntime::new()
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeAttachSurface(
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
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeResizeSurface(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    rt().resize_surface(width.max(1) as u32, height.max(1) as u32);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeDetachSurface(
    _env: JNIEnv,
    _class: JClass,
) {
    rt().detach_surface();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativePointerEvent(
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
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeViewportGesture(
    _env: JNIEnv,
    _class: JClass,
    dx: jfloat,
    dy: jfloat,
    scale: jfloat,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.apply_pan_zoom(dx, dy, scale);
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeSetDraftingOptions(
    _env: JNIEnv,
    _class: JClass,
    tool: jint,
    osnap: jboolean,
    ortho: jboolean,
    grid_snap: jboolean,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.tool = CadTool::from_u8(tool as u8);
        st.doc.osnap = osnap != 0;
        st.doc.ortho = ortho != 0;
        st.doc.grid_snap = grid_snap != 0;
        st.doc.geom_dirty = true;
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeSetViewportLocks(
    _env: JNIEnv,
    _class: JClass,
    lock_zoom: jboolean,
    lock_frame: jboolean,
) {
    let mut st = rt().state.lock();
    st.doc.viewport.lock_zoom = lock_zoom != 0;
    st.doc.viewport.lock_frame = lock_frame != 0;
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeLayerAction(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    index: jint,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let idx = index.max(0) as usize;
        if idx < st.doc.layers.len() {
            match action {
                0 => st.doc.active_layer = idx,
                1 => st.doc.layers[idx].visible = !st.doc.layers[idx].visible,
                _ => {}
            }
            st.doc.geom_dirty = true;
            st.dirty = true;
        }
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeExecCommand(
    mut env: JNIEnv,
    _class: JClass,
    cmd: JString,
) -> jstring {
    let text: String = env.get_string(&cmd).map(|s| s.into()).unwrap_or_default();
    let r = rt();
    let reply = {
        let mut st = r.state.lock();
        let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
        let msg = st.doc.execute_command(&text, sw, sh);
        st.dirty = true;
        msg
    };
    r.notify_dirty();
    env.new_string(reply).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeUpdateThermal(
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
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeExportDxf(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let dxf = rt().state.lock().doc.export_dxf_string();
    env.new_string(dxf).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeImportDxf(
    mut env: JNIEnv,
    _class: JClass,
    dxf: JString,
) -> jint {
    let text: String = env.get_string(&dxf).map(|s| s.into()).unwrap_or_default();
    let r = rt();
    let count = {
        let mut st = r.state.lock();
        let n = st.doc.import_dxf_string(&text);
        if n > 0 {
            let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
            st.doc.zoom_extents(sw, sh);
            st.dirty = true;
        }
        n
    };
    if count > 0 {
        r.notify_dirty();
    }
    count as jint
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_cadcraft_1tabs8_NativeBridge_nativeGetTelemetry(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = {
        let st = rt().state.lock();
        let esc = st.doc.status_msg.replace('"', "\\\"");
        format!(
            r#"{{"thermalTier":"{}","headroom":{:.2},"targetFps":{},"renderScale":{:.2},"emaFrameMs":{:.2},"entities":{},"segs":{},"scale":{:.2},"cx":{:.1},"cy":{:.1},"osnap":{},"ortho":{},"grid":{},"status":"{}","layers":{}}}"#,
            st.thermal.tier.label(),
            st.thermal.headroom,
            st.thermal.target_fps(),
            st.thermal.canvas_render_scale(),
            st.thermal.ema_frame_ms,
            st.doc.entities.len(),
            st.seg_count,
            st.doc.viewport.scale,
            st.doc.cursor_world[0],
            st.doc.cursor_world[1],
            st.doc.osnap,
            st.doc.ortho,
            st.doc.grid_snap,
            esc,
            st.doc.layers_json(),
        )
    };
    env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
