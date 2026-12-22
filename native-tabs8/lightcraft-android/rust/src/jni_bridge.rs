#[cfg(target_os = "android")]
use jni::JNIEnv;
#[cfg(target_os = "android")]
use jni::objects::{JByteArray, JClass, JObject};
#[cfg(target_os = "android")]
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jstring};
#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
use crate::thermal::PowerProfile;
#[cfg(target_os = "android")]
use crate::vulkan_renderer::LightcraftVulkanRuntime;

#[cfg(target_os = "android")]
static RUNTIME: OnceLock<LightcraftVulkanRuntime> = OnceLock::new();

#[cfg(target_os = "android")]
fn rt() -> &'static LightcraftVulkanRuntime {
    RUNTIME.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("LightCraftVulkan"),
        );
        LightcraftVulkanRuntime::new()
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeAttachSurface(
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeResizeSurface(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    rt().resize_surface(width.max(1) as u32, height.max(1) as u32);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeDetachSurface(
    _env: JNIEnv,
    _class: JClass,
) {
    rt().detach_surface();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeSetDevelop(
    _env: JNIEnv,
    _class: JClass,
    exposure: jfloat,
    contrast: jfloat,
    highlights: jfloat,
    shadows: jfloat,
    whites: jfloat,
    blacks: jfloat,
    temp: jfloat,
    tint: jfloat,
    vibrance: jfloat,
    saturation: jfloat,
    vignette: jfloat,
    grain: jfloat,
    split_enabled: jboolean,
    split_pos: jfloat,
    update_hist: jboolean,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        let p = &mut st.doc.params;
        p.exposure = exposure.clamp(-4.0, 4.0);
        p.contrast = contrast.clamp(-1.0, 1.0);
        p.highlights = highlights.clamp(-1.0, 1.0);
        p.shadows = shadows.clamp(-1.0, 1.0);
        p.whites = whites.clamp(-1.0, 1.0);
        p.blacks = blacks.clamp(-1.0, 1.0);
        p.temperature = temp.clamp(-1.0, 1.0);
        p.tint = tint.clamp(-1.0, 1.0);
        p.vibrance = vibrance.clamp(-1.0, 1.0);
        p.saturation = saturation.clamp(-1.0, 1.0);
        p.vignette = vignette.clamp(-1.0, 1.0);
        p.grain = grain.clamp(0.0, 1.0);
        p.split_before_after = split_enabled != 0;
        p.split_pos = split_pos.clamp(0.0, 1.0);
        if update_hist != 0 {
            st.doc.recompute_histogram();
        }
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeApplyPreset(
    _env: JNIEnv,
    _class: JClass,
    preset: jint,
) {
    let r = rt();
    {
        let mut st = r.state.lock();
        st.doc.apply_film_preset(preset.max(0) as u32);
        st.dirty = true;
    }
    r.notify_dirty();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeViewportGesture(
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeSetViewportLocks(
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeResetViewport(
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeUpdateThermal(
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeImportPhoto(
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
        if st.doc.import_photo_bytes(&raw).is_ok() {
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
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeExportJpeg(
    env: JNIEnv,
    _class: JClass,
) -> jbyteArray {
    let bytes = {
        let st = rt().state.lock();
        st.doc.export_jpeg_bytes()
    };
    match bytes {
        Ok(b) => env
            .byte_array_from_slice(&b)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_craftstudio_tabs8_lightcraft_1tabs8_NativeBridge_nativeGetTelemetry(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = {
        let st = rt().state.lock();
        let p = st.doc.params;
        format!(
            r#"{{"thermalTier":"{}","headroom":{:.2},"targetFps":{},"renderScale":{:.2},"threads":{},"emaFrameMs":{:.2},"docW":{},"docH":{},"zoom":{:.2},"preset":{},"exposure":{:.2},"contrast":{:.2},"highlights":{:.2},"shadows":{:.2},"whites":{:.2},"blacks":{:.2},"temp":{:.2},"tint":{:.2},"vibrance":{:.2},"saturation":{:.2},"vignette":{:.2},"grain":{:.2},"histR":{:?},"histG":{:?},"histB":{:?}}}"#,
            st.thermal.tier.label(),
            st.thermal.headroom,
            st.thermal.target_fps(),
            st.thermal.canvas_render_scale(),
            st.thermal.worker_thread_budget(),
            st.thermal.ema_frame_ms,
            st.doc.width,
            st.doc.height,
            st.doc.viewport.zoom,
            p.film_preset,
            p.exposure,
            p.contrast,
            p.highlights,
            p.shadows,
            p.whites,
            p.blacks,
            p.temperature,
            p.tint,
            p.vibrance,
            p.saturation,
            p.vignette,
            p.grain,
            st.doc.hist_r,
            st.doc.hist_g,
            st.doc.hist_b,
        )
    };
    env.new_string(json)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
