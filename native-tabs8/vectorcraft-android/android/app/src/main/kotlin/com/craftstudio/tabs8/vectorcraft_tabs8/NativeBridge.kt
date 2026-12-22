package com.craftstudio.tabs8.vectorcraft_tabs8

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("vectorcraft_vulkan")
    }

    external fun nativeAttachSurface(surface: Surface, width: Int, height: Int)
    external fun nativeResizeSurface(width: Int, height: Int)
    external fun nativeDetachSurface()
    external fun nativePointerEvent(action: Int, x: Float, y: Float, buttons: Int)
    external fun nativeViewportGesture(dx: Float, dy: Float, scale: Float, dRot: Float)
    external fun nativeSetStyle(
        tool: Int,
        fillEnabled: Boolean,
        fillArgb: Int,
        strokeEnabled: Boolean,
        strokeArgb: Int,
        strokeWidth: Float,
    )
    external fun nativeSetViewportLocks(lockRot: Boolean, lockZoom: Boolean, lockFrame: Boolean)
    external fun nativeCommand(cmd: Int)
    external fun nativeUpdateThermal(statusCode: Int, headroom: Float, profile: Int)
    external fun nativeExportSvg(): String
    external fun nativeGetTelemetry(): String
}
