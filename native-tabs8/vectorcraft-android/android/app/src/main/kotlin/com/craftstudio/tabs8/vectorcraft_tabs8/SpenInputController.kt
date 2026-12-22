package com.craftstudio.tabs8.vectorcraft_tabs8

import android.graphics.RectF
import android.os.SystemClock
import android.view.MotionEvent
import kotlin.math.atan2
import kotlin.math.hypot

class SpenInputController {
    val canvasRect = RectF(0f, 0f, 0f, 0f)
    @Volatile var surfaceScale: Float = 1.0f
    @Volatile var enabled: Boolean = true
    @Volatile var fingerDrawingAllowed: Boolean = true

    private var stylusGraceUntilMs = 0L
    private var activeCanvas = false
    private var activeTwoFinger = false
    private var prevMidX = 0f
    private var prevMidY = 0f
    private var prevSpan = 0f
    private var prevAngle = 0f

    fun updateCanvasBounds(l: Float, t: Float, r: Float, b: Float, s: Float) {
        canvasRect.set(l, t, r, b)
        surfaceScale = s.coerceIn(0.5f, 1.0f)
    }

    private fun sx(x: Float) = (x - canvasRect.left) * surfaceScale
    private fun sy(y: Float) = (y - canvasRect.top) * surfaceScale

    private fun barrelFlags(ev: MotionEvent): Int {
        val st = ev.buttonState
        return if ((st and MotionEvent.BUTTON_STYLUS_PRIMARY) != 0 || (st and MotionEvent.BUTTON_SECONDARY) != 0) 1 else 0
    }

    fun handleHover(ev: MotionEvent): Boolean {
        if (!enabled || canvasRect.isEmpty) return false
        val tool = ev.getToolType(0)
        if (tool != MotionEvent.TOOL_TYPE_STYLUS && tool != MotionEvent.TOOL_TYPE_MOUSE) return false
        if (!canvasRect.contains(ev.x, ev.y)) {
            NativeBridge.nativePointerEvent(4, 0f, 0f, 0)
            return false
        }
        if (tool == MotionEvent.TOOL_TYPE_STYLUS) {
            stylusGraceUntilMs = SystemClock.uptimeMillis() + 300L
        }
        when (ev.actionMasked) {
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE ->
                NativeBridge.nativePointerEvent(3, sx(ev.x), sy(ev.y), barrelFlags(ev))
            MotionEvent.ACTION_HOVER_EXIT ->
                NativeBridge.nativePointerEvent(4, 0f, 0f, 0)
        }
        return false
    }

    fun handleTouch(ev: MotionEvent): Boolean {
        if (!enabled || canvasRect.isEmpty) return false
        val action = ev.actionMasked
        val tool0 = ev.getToolType(0)
        val isStylus = tool0 == MotionEvent.TOOL_TYPE_STYLUS || tool0 == MotionEvent.TOOL_TYPE_MOUSE
        val now = SystemClock.uptimeMillis()
        if (tool0 == MotionEvent.TOOL_TYPE_STYLUS) stylusGraceUntilMs = now + 280L

        if (action == MotionEvent.ACTION_DOWN) {
            if (!canvasRect.contains(ev.x, ev.y)) {
                activeCanvas = false
                activeTwoFinger = false
                return false
            }
            if (!isStylus && now < stylusGraceUntilMs) return true
            if (isStylus || fingerDrawingAllowed) {
                activeCanvas = true
                activeTwoFinger = false
                NativeBridge.nativePointerEvent(0, sx(ev.x), sy(ev.y), barrelFlags(ev))
                return true
            }
            activeCanvas = false
            return true
        }

        if (!isStylus && ev.pointerCount >= 2) {
            if (action == MotionEvent.ACTION_POINTER_DOWN) {
                if (activeCanvas) {
                    NativeBridge.nativePointerEvent(2, 0f, 0f, 0)
                    activeCanvas = false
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
                var dRot = angle - prevAngle
                while (dRot > Math.PI) dRot -= (2.0 * Math.PI).toFloat()
                while (dRot < -Math.PI) dRot += (2.0 * Math.PI).toFloat()
                NativeBridge.nativeViewportGesture(
                    (mx - prevMidX) * surfaceScale,
                    (my - prevMidY) * surfaceScale,
                    (span / prevSpan.coerceAtLeast(8f)).coerceIn(0.7f, 1.4f),
                    dRot,
                )
                prevMidX = mx; prevMidY = my; prevSpan = span; prevAngle = angle
                return true
            }
        }

        if (activeTwoFinger) {
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL || ev.pointerCount < 2) {
                activeTwoFinger = false
            }
            return true
        }
        if (!activeCanvas) return false

        when (action) {
            MotionEvent.ACTION_MOVE -> {
                for (h in 0 until ev.historySize) {
                    NativeBridge.nativePointerEvent(1, sx(ev.getHistoricalX(0, h)), sy(ev.getHistoricalY(0, h)), barrelFlags(ev))
                }
                NativeBridge.nativePointerEvent(1, sx(ev.x), sy(ev.y), barrelFlags(ev))
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                activeCanvas = false
                NativeBridge.nativePointerEvent(2, sx(ev.x), sy(ev.y), 0)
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
