package com.craftstudio.tabs8.vectorcraft_tabs8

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
        private const val CHANNEL = "com.craftstudio.tabs8.vectorcraft/engine"
        private const val REQ_EXPORT_SVG = 4301
    }

    private var surfaceProducer: TextureRegistry.SurfaceProducer? = null
    private var thermalGovernor: ThermalGovernor? = null
    private val spenController = SpenInputController()
    private var pendingSafResult: MethodChannel.Result? = null
    private var surfaceW = 1920
    private var surfaceH = 1200

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val params = window.attributes
        params.preferredRefreshRate = 120f
        window.attributes = params
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL)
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
                                NativeBridge.nativeAttachSurface(producer.surface, surfaceW, surfaceH)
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
                    spenController.updateCanvasBounds(
                        (call.argument<Double>("left") ?: 0.0).toFloat(),
                        (call.argument<Double>("top") ?: 0.0).toFloat(),
                        (call.argument<Double>("right") ?: 0.0).toFloat(),
                        (call.argument<Double>("bottom") ?: 0.0).toFloat(),
                        (call.argument<Double>("scale") ?: 1.0).toFloat(),
                    )
                    result.success(true)
                }

                "setStyle" -> {
                    NativeBridge.nativeSetStyle(
                        call.argument<Int>("tool") ?: 2,
                        call.argument<Boolean>("fillEnabled") ?: true,
                        (call.argument<Number>("fillArgb")?.toLong() ?: 0xE656B2FFL).toInt(),
                        call.argument<Boolean>("strokeEnabled") ?: true,
                        (call.argument<Number>("strokeArgb")?.toLong() ?: 0xFF1A1E28L).toInt(),
                        (call.argument<Double>("strokeWidth") ?: 6.0).toFloat(),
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

                "command" -> {
                    NativeBridge.nativeCommand(call.argument<Int>("cmd") ?: 0)
                    result.success(true)
                }

                "setPowerProfile" -> {
                    thermalGovernor?.setProfile(call.argument<Int>("profile") ?: 1)
                    result.success(true)
                }

                "getTelemetry" -> result.success(NativeBridge.nativeGetTelemetry())

                "exportSvgSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "image/svg+xml"
                        putExtra(Intent.EXTRA_TITLE, "vectorcraft_s8_artboard.svg")
                    }
                    startActivityForResult(intent, REQ_EXPORT_SVG)
                }

                else -> result.notImplemented()
            }
        }
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (spenController.handleTouch(ev)) return true
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        spenController.handleHover(ev)
        return super.dispatchGenericMotionEvent(ev)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) {
            val ctrl = event.isCtrlPressed || event.isMetaPressed
            when {
                ctrl && event.keyCode == KeyEvent.KEYCODE_Z && event.isShiftPressed -> {
                    NativeBridge.nativeCommand(1); return true
                }
                ctrl && event.keyCode == KeyEvent.KEYCODE_Z -> {
                    NativeBridge.nativeCommand(0); return true
                }
                event.keyCode == KeyEvent.KEYCODE_DEL || event.keyCode == KeyEvent.KEYCODE_FORWARD_DEL -> {
                    NativeBridge.nativeCommand(2); return true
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
        if (requestCode == REQ_EXPORT_SVG && resultCode == Activity.RESULT_OK && data?.data != null) {
            try {
                val svg = NativeBridge.nativeExportSvg()
                contentResolver.openOutputStream(data.data!!)?.use { it.write(svg.toByteArray(Charsets.UTF_8)) }
                res.success(true)
            } catch (e: Throwable) {
                res.error("SVG_ERR", e.message, null)
            }
        } else {
            res.success(false)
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
