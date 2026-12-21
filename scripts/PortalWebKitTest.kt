import com.aryan.custudentportal.domain.*
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import java.io.File

/** Exercises the production menu script, extractor, decoder and coordinator in a real offline DOM. */
fun main(args: Array<String>) = runBlocking {
    val process = ProcessBuilder(args.first()).redirectError(ProcessBuilder.Redirect.INHERIT).start()
    try {
        val writer = process.outputStream.bufferedWriter()
        val reader = process.inputStream.bufferedReader()
        check(reader.readLine() == "READY")
        fun evaluate(script: String): String {
            writer.write(JSONObject.quote(script))
            writer.newLine()
            writer.flush()
            return checkNotNull(reader.readLine()) { "WebKit closed" }
        }
        val first = CuimsParser.parseWebViewResponse(evaluate(CuimsParser.EXTRACT_JS), "TEST001")
        check(first.profile == ParsedProfile(mentor = "Dr Example"))
        check(first.attendance.isEmpty() && first.marks.isEmpty() && first.results.isEmpty())

        var navigationCalls = 0
        var expanded = 0
        var readCalls = 0
        var currentLabel = ""
        val captures = linkedMapOf<String, String>()
        val report = PortalSync(
            extract = {
                readCalls++
                val raw = evaluate(CuimsParser.EXTRACT_JS)
                val parsed = CuimsParser.parseWebViewResponse(raw, "TEST001")
                val step = AutoSync.steps.firstOrNull { it.label == currentLabel }
                if (step != null && parsed.problem == null && AutoSync.sectionCount(step, parsed) > 0)
                    captures[currentLabel] = raw
                parsed
            },
            navigate = {
                navigationCalls++
                PortalMenu.decode(evaluate(PortalMenu.click(it))).also { action ->
                    if (action == PortalMenu.Action.EXPANDED) expanded++
                }
            },
            pause = { delay(it) },
            persist = { parsed ->
                check(parsed.profile == ParsedProfile("Sample Student", "BSc", "A", "Dr Example")) { "Profile mismatch: ${parsed.profile}" }
                check(parsed.attendance.single().attended == 8)
                check(parsed.attendance.single().total == 10)
                check(parsed.slots.single().startMin == 540)
                check(parsed.marks.map { it.marks } == listOf(9.0,7.0))
                check(parsed.results.single().grade == "A" && parsed.results.single().semester == 4)
                check(parsed.moduleItems.size == 7) { "Missing modules: ${parsed.moduleItems.map { it.kind }}" }
                check(parsed.moduleItems.first { it.kind == "fees" }.amount == 1200.0)
                check(parsed.moduleItems.first { it.kind == "datesheet" }.date == "2026-12-28")
                SyncReceipt.persist(parsed, { 12 }, { parsed.profile!! })
            }
        ).run { label, status ->
            if (label.isNotBlank()) {
                currentLabel = label
                println("$label: $status")
            }
        }
        check(report.size == 12 && report.values.all { it.startsWith("Saved") }) { report.toString() }
        check(expanded >= 14 && navigationCalls > 12)
        check(evaluate("window.invalidAction") == "false")
        evaluate("""document.querySelector("#content").innerHTML='<iframe srcdoc="<input type=password>"></iframe>';""")
        delay(500)
        val expired = CuimsParser.parseWebViewResponse(evaluate(CuimsParser.EXTRACT_JS), "TEST001")
        check(expired.problem == "Sign in again")
        check(PortalMenu.decode(evaluate(PortalMenu.click(listOf("attendance")))) == PortalMenu.Action.BLOCKED)
        val signal = JSONObject(org.json.JSONArray("[" + evaluate(LoginDetect.PROBE_JS) + "]").getString(0))
        check(signal.getBoolean("pw"))
        println("WebKit integration passed: 12 saved sections, $expanded menu expansions, $readCalls DOM reads")
        check(captures.size == 12)
        args.getOrNull(1)?.let { output ->
            // Only the generic fixture responses. Quote each wire response exactly as WebView does.
            File(output).writeText(JSONObject(captures).toString(2) + "\n")
        }
        writer.close()
        check(process.waitFor() == 0)
    } finally {
        process.destroyForcibly()
    }
}
