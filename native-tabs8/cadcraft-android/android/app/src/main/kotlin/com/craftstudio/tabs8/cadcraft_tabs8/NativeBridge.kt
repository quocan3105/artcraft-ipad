package com.craftstudio.tabs8.cadcraft_tabs8

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("cadcraft_vulkan")
    }

    external fun nativeAttachSurface(surface: Surface, width: Int, height: Int)
    external fun nativeResizeSurface(width: Int, height: Int)
    external fun nativeDetachSurface()
    external fun nativePointerEvent(action: Int, x: Float, y: Float, buttons: Int)
    external fun nativeViewportGesture(dx: Float, dy: Float, scale: Float)
    external fun nativeSetDraftingOptions(tool: Int, osnap: Boolean, ortho: Boolean, gridSnap: Boolean)
    external fun nativeSetViewportLocks(lockZoom: Boolean, lockFrame: Boolean)
    external fun nativeLayerAction(action: Int, index: Int)
    external fun nativeExecCommand(cmd: String): String
    external fun nativeUpdateThermal(statusCode: Int, headroom: Float, profile: Int)
    external fun nativeExportDxf(): String
    external fun nativeImportDxf(dxf: String): Int
    external fun nativeGetTelemetry(): String
}
