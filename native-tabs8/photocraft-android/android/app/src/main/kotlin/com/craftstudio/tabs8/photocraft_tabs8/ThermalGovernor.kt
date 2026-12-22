package com.craftstudio.tabs8.photocraft_tabs8

import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PerformanceHintManager
import android.os.PowerManager
import android.os.Process

/**
 * Snapdragon 8 Gen 1 (Galaxy Tab S8) Thermal & ADPF Performance Governor.
 * Monitors Android thermal status + 10s predictive headroom and coordinates with
 * PerformanceHintManager so Cortex-X2/Adreno 730 stay cool without stuttering.
 */
class ThermalGovernor(
    context: Context,
    private val onThermalUpdate: (status: Int, headroom: Float) -> Unit,
) {
    private val powerManager = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
    private val hintManager = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        context.getSystemService(PerformanceHintManager::class.java)
    } else null

    private var hintSession: PerformanceHintManager.Session? = null
    private val handler = Handler(Looper.getMainLooper())
    private var lastStatus = 0
    private var lastHeadroom = 0.15f
    private var currentProfile = 1 // Balanced
    private var started = false

    private val statusListener = PowerManager.OnThermalStatusChangedListener { status ->
        lastStatus = status
        pushUpdate()
    }

    private val headroomPoller = object : Runnable {
        override fun run() {
            if (!started) return
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    val h = powerManager?.getThermalHeadroom(10) ?: Float.NaN
                    if (!h.isNaN() && h >= 0f) {
                        lastHeadroom = h
                        pushUpdate()
                    }
                }
            } catch (_: Throwable) {
                // Ignore transient OEM throttling of headroom queries
            }
            // Android docs recommend >= 10s between getThermalHeadroom calls
            handler.postDelayed(this, 12_000L)
        }
    }

    fun start() {
        if (started) return
        started = true
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                lastStatus = powerManager?.currentThermalStatus ?: 0
                powerManager?.addThermalStatusListener(statusListener)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                val targetNs = 8_333_333L // 120 Hz default target
                hintSession = hintManager?.createHintSession(intArrayOf(Process.myTid()), targetNs)
            }
        } catch (_: Throwable) {
            // Safe fallback if OEM restricts hint session
        }
        pushUpdate()
        handler.postDelayed(headroomPoller, 2_000L)
    }

    fun setProfile(profile: Int) {
        currentProfile = profile.coerceIn(0, 2)
        updateAdpfTarget()
        NativeBridge.nativeUpdateThermal(lastStatus, lastHeadroom, currentProfile)
    }

    private fun updateAdpfTarget() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val targetNs = when {
                currentProfile == 0 -> 16_666_666L // 60 Hz Eco
                lastStatus >= 3 -> 16_666_666L
                lastStatus == 2 -> 11_111_111L // 90 Hz Warm
                else -> 8_333_333L // 120 Hz Cool
            }
            try {
                hintSession?.updateTargetWorkDuration(targetNs)
            } catch (_: Throwable) {
            }
        }
    }

    private fun pushUpdate() {
        updateAdpfTarget()
        NativeBridge.nativeUpdateThermal(lastStatus, lastHeadroom, currentProfile)
        onThermalUpdate(lastStatus, lastHeadroom)
    }

    fun stop() {
        if (!started) return
        started = false
        handler.removeCallbacks(headroomPoller)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                powerManager?.removeThermalStatusListener(statusListener)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                hintSession?.close()
                hintSession = null
            }
        } catch (_: Throwable) {
        }
    }
}
