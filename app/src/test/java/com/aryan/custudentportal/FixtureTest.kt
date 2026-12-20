package com.aryan.custudentportal

import com.aryan.custudentportal.domain.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.Parameterized

@RunWith(Parameterized::class)
class FixtureTest(private val target: Int, private val total: Int, private val attended: Int) {
    companion object {
        @JvmStatic @Parameterized.Parameters(name = "{2}/{1} at {0}%")
        fun cases() = listOf(60, 70, 75, 80, 85, 90, 95).flatMap { target ->
            (1..24).flatMap { total -> (0..total).map { arrayOf(target, total, it) } }
        }
    }

    @Test fun forecastMatchesSimulatedClasses() {
        var need = 0
        while ((attended + need) * 100 < target * (total + need)) need++
        var spare = 0
        while (attended * 100 >= target * (total + spare + 1)) spare++
        assertEquals(spare to need, Forecast.predict(attended, total, target))
        assertEquals(need, Logic.mustAttend(attended, total, target))
        assertEquals(spare, Logic.canMiss(attended, total, target))
    }
}
