package com.craftstudio.tabs8.photocraft_tabs8

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import io.flutter.view.TextureRegistry

class MainActivity : FlutterActivity() {
    companion object {
        private const val CHANNEL = "com.craftstudio.tabs8.photocraft/engine"
        private const val REQ_IMPORT = 4101
        private const val REQ_EXPORT = 4102
    }

    private var surfaceProducer: TextureRegistry.SurfaceProducer? = null
    private var thermalGovernor: ThermalGovernor? = null
    private val spenController = SpenInputController()
    private var methodChannel: MethodChannel? = null
    private var pendingSafResult: MethodChannel.Result? = null
    private var surfaceW = 1920
    private var surfaceH = 1200

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Request highest refresh rate (120Hz) on Galaxy Tab S8 display
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val params = window.attributes
        params.preferredRefreshRate = 120f
        window.attributes = params
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        val channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL)
        methodChannel = channel

        thermalGovernor = ThermalGovernor(this) { _, _ -> }.also { it.start() }

        channel.setMethodCallHandler { call, result ->
            when (call.method) {
                "createCanvas" -> {
                    val w = (call.argument<Int>("width") ?: 1920).coerceIn(64, 3840)
                    val h = (call.argument<Int>("height") ?: 1200).coerceIn(64, 2560)
                    surfaceW = w
                    surfaceH = h
                    if (surfaceProducer == null) {
                        val producer = flutterEngine.renderer.createSurfaceProducer()
                        producer.setSize(w, h)
                        producer.setCallback(object : TextureRegistry.SurfaceProducer.Callback {
                            override fun onSurfaceAvailable() {
                                val surf = producer.surface
                                NativeBridge.nativeAttachSurface(surf, surfaceW, surfaceH)
                            }

                            override fun onSurfaceCleanup() {
                                NativeBridge.nativeDetachSurface()
                            }
                        })
                        surfaceProducer = producer
                        NativeBridge.nativeAttachSurface(producer.surface, w, h)
                    } else {
                        surfaceProducer?.setSize(w, h)
                        NativeBridge.nativeResizeSurface(w, h)
                    }
                    result.success(surfaceProducer?.id() ?: -1L)
                }

                "resizeCanvas" -> {
                    val w = (call.argument<Int>("width") ?: surfaceW).coerceIn(64, 3840)
                    val h = (call.argument<Int>("height") ?: surfaceH).coerceIn(64, 2560)
                    if (w != surfaceW || h != surfaceH) {
                        surfaceW = w
                        surfaceH = h
                        surfaceProducer?.setSize(w, h)
                        NativeBridge.nativeResizeSurface(w, h)
                    }
                    result.success(true)
                }

                "setCanvasRect" -> {
                    val l = (call.argument<Double>("left") ?: 0.0).toFloat()
                    val t = (call.argument<Double>("top") ?: 0.0).toFloat()
                    val r = (call.argument<Double>("right") ?: 0.0).toFloat()
                    val b = (call.argument<Double>("bottom") ?: 0.0).toFloat()
                    val s = (call.argument<Double>("scale") ?: 1.0).toFloat()
                    spenController.updateCanvasBounds(l, t, r, b, s)
                    result.success(true)
                }

                "setInputOptions" -> {
                    call.argument<Boolean>("enabled")?.let { spenController.enabled = it }
                    call.argument<Boolean>("fingerDraw")?.let { spenController.fingerDrawingAllowed = it }
                    result.success(true)
                }

                "setBrush" -> {
                    NativeBridge.nativeSetBrush(
                        call.argument<Int>("tool") ?: 0,
                        (call.argument<Double>("size") ?: 26.0).toFloat(),
                        (call.argument<Double>("opacity") ?: 0.92).toFloat(),
                        (call.argument<Double>("hardness") ?: 0.72).toFloat(),
                        (call.argument<Number>("argb")?.toLong() ?: 0xFFEB5C44L).toInt(),
                        call.argument<Boolean>("pressureSize") ?: true,
                        call.argument<Boolean>("pressureOpacity") ?: true,
                        call.argument<Boolean>("tiltShading") ?: true,
                    )
                    result.success(true)
                }

                "setViewportLocks" -> {
                    NativeBridge.nativeSetViewportLocks(
                        call.argument<Boolean>("lockRotation") ?: false,
                        call.argument<Boolean>("lockZoom") ?: false,
                        call.argument<Boolean>("lockFrame") ?: false,
                    )
                    result.success(true)
                }

                "resetViewport" -> {
                    NativeBridge.nativeResetViewport()
                    result.success(true)
                }

                "undo" -> result.success(NativeBridge.nativeUndo())
                "redo" -> result.success(NativeBridge.nativeRedo())

                "layerAction" -> {
                    val json = NativeBridge.nativeLayerAction(
                        call.argument<Int>("action") ?: 0,
                        call.argument<Int>("index") ?: 0,
                        (call.argument<Double>("value") ?: 1.0).toFloat(),
                        call.argument<String>("name") ?: "Layer",
                    )
                    result.success(json)
                }

                "setPowerProfile" -> {
                    val p = call.argument<Int>("profile") ?: 1
                    thermalGovernor?.setProfile(p)
                    result.success(true)
                }

                "getTelemetry" -> result.success(NativeBridge.nativeGetTelemetry())

                "importImageSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "image/*"
                    }
                    startActivityForResult(intent, REQ_IMPORT)
                }

                "exportPngSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "image/png"
                        putExtra(Intent.EXTRA_TITLE, "photocraft_s8_artwork.png")
                    }
                    startActivityForResult(intent, REQ_EXPORT)
                }

                else -> result.notImplemented()
            }
        }
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (spenController.handleTouch(ev)) {
            return true
        }
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        spenController.handleHover(ev)
        return super.dispatchGenericMotionEvent(ev)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        // Samsung DeX & Book Cover Keyboard shortcuts
        if (event.action == KeyEvent.ACTION_DOWN) {
            val ctrl = event.isCtrlPressed || event.isMetaPressed
            when {
                ctrl && event.keyCode == KeyEvent.KEYCODE_Z && event.isShiftPressed -> {
                    NativeBridge.nativeRedo()
                    return true
                }
                ctrl && event.keyCode == KeyEvent.KEYCODE_Z -> {
                    NativeBridge.nativeUndo()
                    return true
                }
                ctrl && event.keyCode == KeyEvent.KEYCODE_Y -> {
                    NativeBridge.nativeRedo()
                    return true
                }
                ctrl && event.keyCode == KeyEvent.KEYCODE_0 -> {
                    NativeBridge.nativeResetViewport()
                    return true
                }
            }
        }
        return super.dispatchKeyEvent(event)
    }

    @Deprecated("Uses ActivityResult for minimal dependencies")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val res = pendingSafResult ?: return
        pendingSafResult = null
        if (resultCode != Activity.RESULT_OK || data?.data == null) {
            res.success(false)
            return
        }
        val uri = data.data!!
        when (requestCode) {
            REQ_IMPORT -> {
                try {
                    val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    val ok = if (bytes != null) NativeBridge.nativeImportImage(bytes) else false
                    res.success(ok)
                } catch (e: Throwable) {
                    res.error("IMPORT_ERR", e.message, null)
                }
            }
            REQ_EXPORT -> {
                try {
                    val png = NativeBridge.nativeExportPng()
                    if (png != null) {
                        contentResolver.openOutputStream(uri)?.use { it.write(png) }
                        res.success(true)
                    } else {
                        res.success(false)
                    }
                } catch (e: Throwable) {
                    res.error("EXPORT_ERR", e.message, null)
                }
            }
        }
    }

    override fun onDestroy() {
        thermalGovernor?.stop()
        NativeBridge.nativeDetachSurface()
        surfaceProducer?.release()
        surfaceProducer = null
        super.onDestroy()
    }
}
