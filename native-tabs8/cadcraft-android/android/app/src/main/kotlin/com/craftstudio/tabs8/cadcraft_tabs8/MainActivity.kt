package com.craftstudio.tabs8.cadcraft_tabs8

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
        private const val CHANNEL = "com.craftstudio.tabs8.cadcraft/engine"
        private const val REQ_IMPORT_DXF = 4401
        private const val REQ_EXPORT_DXF = 4402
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

                "setDraftingOptions" -> {
                    NativeBridge.nativeSetDraftingOptions(
                        call.argument<Int>("tool") ?: 0,
                        call.argument<Boolean>("osnap") ?: true,
                        call.argument<Boolean>("ortho") ?: false,
                        call.argument<Boolean>("gridSnap") ?: true,
                    )
                    result.success(true)
                }

                "setViewportLocks" -> {
                    NativeBridge.nativeSetViewportLocks(
                        call.argument<Boolean>("lockZoom") ?: false,
                        call.argument<Boolean>("lockFrame") ?: false,
                    )
                    result.success(true)
                }

                "layerAction" -> {
                    NativeBridge.nativeLayerAction(
                        call.argument<Int>("action") ?: 0,
                        call.argument<Int>("index") ?: 0,
                    )
                    result.success(true)
                }

                "execCommand" -> {
                    val reply = NativeBridge.nativeExecCommand(call.argument<String>("cmd") ?: "")
                    result.success(reply)
                }

                "setPowerProfile" -> {
                    thermalGovernor?.setProfile(call.argument<Int>("profile") ?: 1)
                    result.success(true)
                }

                "getTelemetry" -> result.success(NativeBridge.nativeGetTelemetry())

                "importDxfSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "*/*"
                    }
                    startActivityForResult(intent, REQ_IMPORT_DXF)
                }

                "exportDxfSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/dxf"
                        putExtra(Intent.EXTRA_TITLE, "cadcraft_s8_drawing.dxf")
                    }
                    startActivityForResult(intent, REQ_EXPORT_DXF)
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
                ctrl && event.keyCode == KeyEvent.KEYCODE_Z -> {
                    NativeBridge.nativeExecCommand("U"); return true
                }
                event.keyCode == KeyEvent.KEYCODE_ESCAPE -> {
                    NativeBridge.nativeExecCommand(""); return true
                }
                event.keyCode == KeyEvent.KEYCODE_F8 -> {
                    NativeBridge.nativeExecCommand("ORTHO"); return true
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
            REQ_IMPORT_DXF -> {
                try {
                    val txt = contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() } ?: ""
                    val n = NativeBridge.nativeImportDxf(txt)
                    res.success(n > 0)
                } catch (e: Throwable) {
                    res.error("DXF_IN_ERR", e.message, null)
                }
            }
            REQ_EXPORT_DXF -> {
                try {
                    val dxf = NativeBridge.nativeExportDxf()
                    contentResolver.openOutputStream(uri)?.use { it.write(dxf.toByteArray(Charsets.UTF_8)) }
                    res.success(true)
                } catch (e: Throwable) {
                    res.error("DXF_OUT_ERR", e.message, null)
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
