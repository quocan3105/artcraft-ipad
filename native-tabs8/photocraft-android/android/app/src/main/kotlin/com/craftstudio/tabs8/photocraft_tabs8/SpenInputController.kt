package com.craftstudio.tabs8.photocraft_tabs8

import android.graphics.RectF
import android.os.SystemClock
import android.view.MotionEvent
import kotlin.math.atan2
import kotlin.math.hypot

/**
 * Direct Kotlin -> JNI -> Rust 240Hz S Pen & Multi-touch Canvas Controller.
 * Bypasses Dart gesture arena for zero-latency stylus strokes, Air View Hover,
 * barrel button detection, hardware palm rejection, and 2-finger pinch/zoom/rotate.
 */
class SpenInputController {
    val canvasRect = RectF(0f, 0f, 0f, 0f)
    @Volatile var surfaceScale: Float = 1.0f
    @Volatile var enabled: Boolean = true
    @Volatile var fingerDrawingAllowed: Boolean = false

    private var stylusGraceUntilMs: Long = 0L
    private var activeCanvasStroke: Boolean = false
    private var activeTwoFinger: Boolean = false
    private var prevMidX = 0f
    private var prevMidY = 0f
    private var prevSpan = 0f
    private var prevAngle = 0f

    fun updateCanvasBounds(left: Float, top: Float, right: Float, bottom: Float, scale: Float) {
        canvasRect.set(left, top, right, bottom)
        surfaceScale = scale.coerceIn(0.5f, 1.0f)
    }

    private fun toSurfaceX(rawX: Float): Float = (rawX - canvasRect.left) * surfaceScale
    private fun toSurfaceY(rawY: Float): Float = (rawY - canvasRect.top) * surfaceScale

    private fun barrelFlags(ev: MotionEvent): Int {
        val state = ev.buttonState
        var flags = 0
        if ((state and MotionEvent.BUTTON_STYLUS_PRIMARY) != 0 ||
            (state and MotionEvent.BUTTON_SECONDARY) != 0
        ) {
            flags = flags or 1
        }
        return flags
    }

    fun handleHover(ev: MotionEvent): Boolean {
        if (!enabled || canvasRect.isEmpty) return false
        val tool = ev.getToolType(0)
        if (tool != MotionEvent.TOOL_TYPE_STYLUS && tool != MotionEvent.TOOL_TYPE_ERASER) {
            return false
        }
        val x = ev.x
        val y = ev.y
        if (!canvasRect.contains(x, y)) {
            NativeBridge.nativePointerEvent(4, 0f, 0f, 0f, 0f, 0f, 0, ev.eventTime.toDouble())
            return false
        }
        stylusGraceUntilMs = SystemClock.uptimeMillis() + 300L
        when (ev.actionMasked) {
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> {
                NativeBridge.nativePointerEvent(
                    3,
                    toSurfaceX(x),
                    toSurfaceY(y),
                    0f,
                    ev.getAxisValue(MotionEvent.AXIS_TILT, 0),
                    ev.getOrientation(0),
                    barrelFlags(ev),
                    ev.eventTime.toDouble(),
                )
            }
            MotionEvent.ACTION_HOVER_EXIT -> {
                NativeBridge.nativePointerEvent(4, 0f, 0f, 0f, 0f, 0f, 0, ev.eventTime.toDouble())
            }
        }
        return false
    }

    /** Returns true if consumed directly by Rust Vulkan Canvas (bypassing Flutter). */
    fun handleTouch(ev: MotionEvent): Boolean {
        if (!enabled || canvasRect.isEmpty) return false

        val action = ev.actionMasked
        val tool0 = ev.getToolType(0)
        val isStylus = tool0 == MotionEvent.TOOL_TYPE_STYLUS || tool0 == MotionEvent.TOOL_TYPE_ERASER
        val now = SystemClock.uptimeMillis()

        if (isStylus) {
            stylusGraceUntilMs = now + 280L
        }

        // Start check: only capture if initial down is inside canvas rect
        if (action == MotionEvent.ACTION_DOWN) {
            if (!canvasRect.contains(ev.x, ev.y)) {
                activeCanvasStroke = false
                activeTwoFinger = false
                return false
            }
            // Strict S Pen palm rejection: ignore palm/accidental finger while stylus is near
            if (!isStylus && now < stylusGraceUntilMs) {
                return true
            }
            if (isStylus || fingerDrawingAllowed) {
                activeCanvasStroke = true
                activeTwoFinger = false
                val flags = barrelFlags(ev) or (if (tool0 == MotionEvent.TOOL_TYPE_ERASER) 1 else 0)
                NativeBridge.nativePointerEvent(
                    0,
                    toSurfaceX(ev.x),
                    toSurfaceY(ev.y),
                    if (isStylus) ev.pressure else 0.75f,
                    ev.getAxisValue(MotionEvent.AXIS_TILT, 0),
                    ev.getOrientation(0),
                    flags,
                    ev.eventTime.toDouble(),
                )
                return true
            }
            // Single finger when finger drawing is OFF: wait for 2nd finger for pinch/zoom/rotate
            activeCanvasStroke = false
            return true
        }

        // Two-finger pan/zoom/rotate when stylus is lifted
        if (!isStylus && ev.pointerCount >= 2) {
            if (action == MotionEvent.ACTION_POINTER_DOWN) {
                if (activeCanvasStroke) {
                    NativeBridge.nativePointerEvent(2, 0f, 0f, 0f, 0f, 0f, 0, ev.eventTime.toDouble())
                    activeCanvasStroke = false
                }
                if (canvasRect.contains(ev.getX(0), ev.getY(0)) || canvasRect.contains(ev.getX(1), ev.getY(1))) {
                    activeTwoFinger = true
                    captureTwoFinger(ev)
                    return true
                }
            } else if (action == MotionEvent.ACTION_MOVE && activeTwoFinger) {
                val mx = (ev.getX(0) + ev.getX(1)) * 0.5f
                val my = (ev.getY(0) + ev.getY(1)) * 0.5f
                val span = hypot(ev.getX(1) - ev.getX(0), ev.getY(1) - ev.getY(0)).coerceAtLeast(8f)
                val angle = atan2(ev.getY(1) - ev.getY(0), ev.getX(1) - ev.getX(0))

                val dx = (mx - prevMidX) * surfaceScale
                val dy = (my - prevMidY) * surfaceScale
                val scale = (span / prevSpan.coerceAtLeast(8f)).coerceIn(0.7f, 1.4f)
                var dRot = angle - prevAngle
                while (dRot > Math.PI) dRot -= (2.0 * Math.PI).toFloat()
                while (dRot < -Math.PI) dRot += (2.0 * Math.PI).toFloat()

                NativeBridge.nativeViewportGesture(dx, dy, scale, dRot)
                prevMidX = mx
                prevMidY = my
                prevSpan = span
                prevAngle = angle
                return true
            }
        }

        if (activeTwoFinger) {
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL || ev.pointerCount < 2) {
                activeTwoFinger = false
            }
            return true
        }

        if (!activeCanvasStroke) return false

        when (action) {
            MotionEvent.ACTION_MOVE -> {
                val flags = barrelFlags(ev) or (if (tool0 == MotionEvent.TOOL_TYPE_ERASER) 1 else 0)
                // Unpack ALL 240Hz historical samples for silky smooth S Pen curves
                val hSize = ev.historySize
                for (h in 0 until hSize) {
                    NativeBridge.nativePointerEvent(
                        1,
                        toSurfaceX(ev.getHistoricalX(0, h)),
                        toSurfaceY(ev.getHistoricalY(0, h)),
                        if (isStylus) ev.getHistoricalPressure(0, h) else 0.75f,
                        ev.getHistoricalAxisValue(MotionEvent.AXIS_TILT, 0, h),
                        ev.getHistoricalOrientation(0, h),
                        flags,
                        ev.getHistoricalEventTime(h).toDouble(),
                    )
                }
                NativeBridge.nativePointerEvent(
                    1,
                    toSurfaceX(ev.x),
                    toSurfaceY(ev.y),
                    if (isStylus) ev.pressure else 0.75f,
                    ev.getAxisValue(MotionEvent.AXIS_TILT, 0),
                    ev.getOrientation(0),
                    flags,
                    ev.eventTime.toDouble(),
                )
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                activeCanvasStroke = false
                NativeBridge.nativePointerEvent(
                    2,
                    toSurfaceX(ev.x),
                    toSurfaceY(ev.y),
                    0f,
                    0f,
                    0f,
                    0,
                    ev.eventTime.toDouble(),
                )
                return true
            }
        }
        return false
    }

    private fun captureTwoFinger(ev: MotionEvent) {
        prevMidX = (ev.getX(0) + ev.getX(1)) * 0.5f
        prevMidY = (ev.getY(0) + ev.getY(1)) * 0.5f
        prevSpan = hypot(ev.getX(1) - ev.getX(0), ev.getY(1) - ev.getY(0)).coerceAtLeast(8f)
        prevAngle = atan2(ev.getY(1) - ev.getY(0), ev.getX(1) - ev.getX(0))
    }
}
