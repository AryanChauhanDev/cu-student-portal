// Run on a host JVM with a host build of libforecast on java.library.path.
// This measures forecasts including JNI, not WebView or network latency.
import com.aryan.custudentportal.domain.*
fun main() {
    check(Forecast.native)
    println("Native library loaded. Median of 9 rounds, 1 million calls each, 5 warmups per path")
    fun run(useNative: Boolean): Long {
        val times = mutableListOf<Long>()
        var hash = 0L
        repeat(14) { r ->
            val start = System.nanoTime()
            for (i in 1..1000000) {
                val total = i % 201 + 1
                val attended = i % (total+1)
                val target = 60 + i % 40
                val (spare, needed) = if (useNative) Forecast.predict(attended,total,target)
                    else Logic.canMiss(attended,total,target) to Logic.mustAttend(attended,total,target)
                hash += spare * 31L + needed
            }
            if (r >= 5) times.add(System.nanoTime()-start)
        }
        println("native=$useNative median ns/forecast="+times.sorted()[4]/1e6+" checksum="+hash)
        return hash
    }
    check(run(false)==run(true))
}
