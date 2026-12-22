package com.craftstudio.tabs8.photocraft_tabs8

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("photocraft_vulkan")
    }

    external fun nativeAttachSurface(surface: Surface, width: Int, height: Int)
    external fun nativeResizeSurface(width: Int, height: Int)
    external fun nativeDetachSurface()

    external fun nativePointerEvent(
        action: Int,
        x: Float,
        y: Float,
        pressure: Float,
        tilt: Float,
        orientation: Float,
        buttons: Int,
        timeMs: Double,
    )

    external fun nativeViewportGesture(dx: Float, dy: Float, scale: Float, deltaRot: Float)

    external fun nativeSetBrush(
        tool: Int,
        sizePx: Float,
        opacity: Float,
        hardness: Float,
        argb: Int,
        pressureSize: Boolean,
        pressureOpacity: Boolean,
        tiltShading: Boolean,
    )

    external fun nativeSetViewportLocks(lockRot: Boolean, lockZoom: Boolean, lockFrame: Boolean)
    external fun nativeResetViewport()
    external fun nativeUndo(): Boolean
    external fun nativeRedo(): Boolean
    external fun nativeLayerAction(action: Int, index: Int, value: Float, name: String): String
    external fun nativeUpdateThermal(statusCode: Int, headroom: Float, profile: Int)
    external fun nativeImportImage(bytes: ByteArray): Boolean
    external fun nativeExportPng(): ByteArray?
    external fun nativeGetTelemetry(): String
}
