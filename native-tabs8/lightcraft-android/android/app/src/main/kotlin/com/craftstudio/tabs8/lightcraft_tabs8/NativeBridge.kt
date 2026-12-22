package com.craftstudio.tabs8.lightcraft_tabs8

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("lightcraft_vulkan")
    }

    external fun nativeAttachSurface(surface: Surface, width: Int, height: Int)
    external fun nativeResizeSurface(width: Int, height: Int)
    external fun nativeDetachSurface()

    external fun nativeSetDevelop(
        exposure: Float,
        contrast: Float,
        highlights: Float,
        shadows: Float,
        whites: Float,
        blacks: Float,
        temp: Float,
        tint: Float,
        vibrance: Float,
        saturation: Float,
        vignette: Float,
        grain: Float,
        splitEnabled: Boolean,
        splitPos: Float,
        updateHist: Boolean,
    )

    external fun nativeApplyPreset(preset: Int)
    external fun nativeViewportGesture(dx: Float, dy: Float, scale: Float)
    external fun nativeSetViewportLocks(lockZoom: Boolean, lockFrame: Boolean)
    external fun nativeResetViewport()
    external fun nativeUpdateThermal(statusCode: Int, headroom: Float, profile: Int)
    external fun nativeImportPhoto(bytes: ByteArray): Boolean
    external fun nativeExportJpeg(): ByteArray?
    external fun nativeGetTelemetry(): String
}
