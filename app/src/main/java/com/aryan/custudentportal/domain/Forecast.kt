package com.aryan.custudentportal.domain

object Forecast {
    val native = try {
        System.loadLibrary("forecast")
        true
    } catch (_: UnsatisfiedLinkError) { false }

    private external fun compute(attended: Int, total: Int, target: Int): Long

    fun predict(attended: Int, total: Int, target: Int): Pair<Int, Int> {
        if (!native) return Logic.canMiss(attended, total, target) to Logic.mustAttend(attended, total, target)
        val packed = compute(attended, total, target)
        return packed.toInt() to (packed ushr 32).toInt()
    }
}
