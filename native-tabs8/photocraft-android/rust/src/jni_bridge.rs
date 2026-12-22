#[cfg(target_os = "android")]
use jni::JNIEnv;
#[cfg(target_os = "android")]
use jni::objects::{JByteArray, JClass, JObject, JString};
#[cfg(target_os = "android")]
use jni::sys::{jboolean, jbyteArray, jdouble, jfloat, jint, jstring};
#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
use crate::engine::{BlendMode, ToolKind};
#[cfg(target_os = "android")]
use crate::thermal::PowerProfile;
#[cfg(target_os = "android")]
use crate::vulkan_renderer::PhotoVulkanRuntime;

#[cfg(target_os = "android")]
static RUNTIME: OnceLock<PhotoVulkanRuntime> = OnceLock::new();

#[cfg(target_os = "android")]
fn rt() -> &'static PhotoVulkanRuntime {
    RUNTIME.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("PhotoCraftVulkan"),
        );
        PhotoVulkanRuntime::new()
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeAttachSurface(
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
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeResizeSurface(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    rt().resize_surface(width.max(1) as u32, height.max(1) as u32);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeDetachSurface(
    _env: JNIEnv,
    _class: JClass,
) {
    rt().detach_surface();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativePointerEvent(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    x: jfloat,
    y: jfloat,
    pressure: jfloat,
    tilt: jfloat,
    orientation: jfloat,
    buttons: jint,
    time_ms: jdouble,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let sw = st.surface_w as f32;
        let sh = st.surface_h as f32;
        if st.doc.handle_pointer(
            action,
            x,
            y,
            pressure,
            tilt,
            orientation,
            buttons,
            time_ms,
            sw,
            sh,
        ) {
            st.dirty = true;
        }
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeViewportGesture(
    _env: JNIEnv,
    _class: JClass,
    dx: jfloat,
    dy: jfloat,
    scale: jfloat,
    delta_rot: jfloat,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.apply_pan_zoom_rotate(dx, dy, scale, delta_rot);
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeSetBrush(
    _env: JNIEnv,
    _class: JClass,
    tool: jint,
    size_px: jfloat,
    opacity: jfloat,
    hardness: jfloat,
    argb: jint,
    pressure_size: jboolean,
    pressure_opacity: jboolean,
    tilt_shading: jboolean,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let b = &mut st.doc.brush;
        b.tool = ToolKind::from_u8(tool as u8);
        b.size_px = size_px.clamp(1.0, 400.0);
        b.opacity = opacity.clamp(0.02, 1.0);
        b.hardness = hardness.clamp(0.05, 0.99);
        let u = argb as u32;
        b.color = [((u >> 16) & 0xFF) as u8, ((u >> 8) & 0xFF) as u8, (u & 0xFF) as u8, 255];
        b.pressure_size = pressure_size != 0;
        b.pressure_opacity = pressure_opacity != 0;
        b.tilt_shading = tilt_shading != 0;
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeSetViewportLocks(
    _env: JNIEnv,
    _class: JClass,
    lock_rot: jboolean,
    lock_zoom: jboolean,
    lock_frame: jboolean,
) {
    let r = rt();
    let mut st = r.state.lock();
    st.doc.viewport.lock_rotation = lock_rot != 0;
    st.doc.viewport.lock_zoom = lock_zoom != 0;
    st.doc.viewport.lock_frame = lock_frame != 0;
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeResetViewport(
    _env: JNIEnv,
    _class: JClass,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
        st.doc.reset_viewport(sw, sh);
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeUndo(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let r = rt();
    let ok = {
        let mut st = r.state.lock();
        let ok = st.doc.undo();
        if ok {
            st.dirty = true;
        }
        ok
    };
    if ok {
        r.notify_dirty();
    }
    if ok { 1 } else { 0 }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeRedo(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let r = rt();
    let ok = {
        let mut st = r.state.lock();
        let ok = st.doc.redo();
        if ok {
            st.dirty = true;
        }
        ok
    };
    if ok {
        r.notify_dirty();
    }
    if ok { 1 } else { 0 }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeLayerAction(
    mut env: JNIEnv,
    _class: JClass,
    action: jint,
    index: jint,
    value: jfloat,
    name: JString,
) -> jstring {
    let r = rt();
    let json = {
        let mut st = r.state.lock();
        let idx = index.max(0) as usize;
        match action {
            0 => {
                let n: String = env.get_string(&name).map(|s| s.into()).unwrap_or_else(|_| "Layer".into());
                st.doc.add_layer(n);
            }
            1 => {
                st.doc.delete_active_layer();
            }
            2 => {
                if idx < st.doc.layers.len() {
                    st.doc.active_layer = idx;
                }
            }
            3 => st.doc.set_layer_visibility(idx, value > 0.5),
            4 => st.doc.set_layer_opacity(idx, value),
            5 => st.doc.set_layer_blend(idx, BlendMode::from_u8(value as u8)),
            6 => st.doc.clear_active_layer(),
            _ => {}
        }
        st.dirty = true;
        st.doc.layers_json()
    };
    r.notify_dirty();
    env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeUpdateThermal(
    _env: JNIEnv,
    _class: JClass,
    status_code: jint,
    headroom: jfloat,
    profile: jint,
) {
    let r = rt();
    let mut st = r.state.lock();
    if profile >= 0 {
        st.thermal.profile = PowerProfile::from_u8(profile as u8);
    }
    if status_code >= 0 {
        st.thermal.update_android_thermal(status_code, headroom);
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeImportImage(
    env: JNIEnv,
    _class: JClass,
    bytes: JByteArray,
) -> jboolean {
    let Ok(raw) = env.convert_byte_array(bytes) else {
        return 0;
    };
    let r = rt();
    let ok = {
        let mut st = r.state.lock();
        let res = st.doc.import_image_bytes(&raw);
        if res.is_ok() {
            let (sw, sh) = (st.surface_w as f32, st.surface_h as f32);
            st.doc.reset_viewport(sw, sh);
            st.dirty = true;
            true
        } else {
            false
        }
    };
    if ok {
        r.notify_dirty();
        1
    } else {
        0
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeExportPng(
    env: JNIEnv,
    _class: JClass,
) -> jbyteArray {
    let r = rt();
    let png = {
        let st = r.state.lock();
        st.doc.export_png_bytes()
    };
    match png {
        Ok(bytes) => env
            .byte_array_from_slice(&bytes)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_photocraft_1tabs8_NativeBridge_nativeGetTelemetry(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let r = rt();
    let json = {
        let st = r.state.lock();
        let picked = st
            .doc
            .picked_color
            .map(|c| {
                ((c[3] as u32) << 24)
                    | ((c[0] as u32) << 16)
                    | ((c[1] as u32) << 8)
                    | (c[2] as u32)
            })
            .unwrap_or(0);
        format!(
            r#"{{"thermalTier":"{}","headroom":{:.2},"targetFps":{},"renderScale":{:.2},"threads":{},"emaFrameMs":{:.2},"frames":{},"docW":{},"docH":{},"zoom":{:.2},"rotDeg":{:.1},"canUndo":{},"canRedo":{},"pickedArgb":{},"layers":{}}}"#,
            st.thermal.tier.label(),
            st.thermal.headroom,
            st.thermal.target_fps(),
            st.thermal.canvas_render_scale(),
            st.thermal.worker_thread_budget(),
            st.thermal.ema_frame_ms,
            st.thermal.rendered_frames,
            st.doc.width,
            st.doc.height,
            st.doc.viewport.zoom,
            st.doc.viewport.rotation_rad.to_degrees(),
            st.doc.can_undo(),
            st.doc.can_redo(),
            picked,
            st.doc.layers_json(),
        )
    };
    env.new_string(json)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
