package com.craftstudio.tabs8.lightcraft_tabs8

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import io.flutter.view.TextureRegistry

class MainActivity : FlutterActivity() {
    companion object {
        private const val CHANNEL = "com.craftstudio.tabs8.lightcraft/engine"
        private const val REQ_IMPORT = 4201
        private const val REQ_EXPORT = 4202
    }

    private var surfaceProducer: TextureRegistry.SurfaceProducer? = null
    private var thermalGovernor: ThermalGovernor? = null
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

                "setDevelop" -> {
                    NativeBridge.nativeSetDevelop(
                        (call.argument<Double>("exposure") ?: 0.0).toFloat(),
                        (call.argument<Double>("contrast") ?: 0.0).toFloat(),
                        (call.argument<Double>("highlights") ?: 0.0).toFloat(),
                        (call.argument<Double>("shadows") ?: 0.0).toFloat(),
                        (call.argument<Double>("whites") ?: 0.0).toFloat(),
                        (call.argument<Double>("blacks") ?: 0.0).toFloat(),
                        (call.argument<Double>("temp") ?: 0.0).toFloat(),
                        (call.argument<Double>("tint") ?: 0.0).toFloat(),
                        (call.argument<Double>("vibrance") ?: 0.0).toFloat(),
                        (call.argument<Double>("saturation") ?: 0.0).toFloat(),
                        (call.argument<Double>("vignette") ?: 0.0).toFloat(),
                        (call.argument<Double>("grain") ?: 0.0).toFloat(),
                        call.argument<Boolean>("splitEnabled") ?: false,
                        (call.argument<Double>("splitPos") ?: 0.5).toFloat(),
                        call.argument<Boolean>("updateHist") ?: false,
                    )
                    result.success(true)
                }

                "applyPreset" -> {
                    NativeBridge.nativeApplyPreset(call.argument<Int>("preset") ?: 0)
                    result.success(true)
                }

                "viewportGesture" -> {
                    NativeBridge.nativeViewportGesture(
                        (call.argument<Double>("dx") ?: 0.0).toFloat(),
                        (call.argument<Double>("dy") ?: 0.0).toFloat(),
                        (call.argument<Double>("scale") ?: 1.0).toFloat(),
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

                "resetViewport" -> {
                    NativeBridge.nativeResetViewport()
                    result.success(true)
                }

                "setPowerProfile" -> {
                    thermalGovernor?.setProfile(call.argument<Int>("profile") ?: 1)
                    result.success(true)
                }

                "getTelemetry" -> result.success(NativeBridge.nativeGetTelemetry())

                "importPhotoSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "image/*"
                    }
                    startActivityForResult(intent, REQ_IMPORT)
                }

                "exportJpegSaf" -> {
                    pendingSafResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "image/jpeg"
                        putExtra(Intent.EXTRA_TITLE, "lightcraft_s8_graded.jpg")
                    }
                    startActivityForResult(intent, REQ_EXPORT)
                }

                else -> result.notImplemented()
            }
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) {
            if ((event.isCtrlPressed || event.isMetaPressed) && event.keyCode == KeyEvent.KEYCODE_0) {
                NativeBridge.nativeResetViewport()
                return true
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
                    res.success(if (bytes != null) NativeBridge.nativeImportPhoto(bytes) else false)
                } catch (e: Throwable) {
                    res.error("IMPORT_ERR", e.message, null)
                }
            }
            REQ_EXPORT -> {
                try {
                    val jpg = NativeBridge.nativeExportJpeg()
                    if (jpg != null) {
                        contentResolver.openOutputStream(uri)?.use { it.write(jpg) }
                        res.success(true)
                    } else res.success(false)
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
