package com.aryan.custudentportal.domain

import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max

object Logic {
    /** Classes that can still be missed while staying at/above target%. */
    fun canMiss(attended: Int, total: Int, target: Int): Int {
        if (total == 0) return 0
        if (target !in 1..99) return 0
        return (100L * attended / target - total).coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()
    }

    /** Consecutive classes that must be attended to reach target%. */
    fun mustAttend(attended: Int, total: Int, target: Int): Int {
        if (total == 0) return 0
        val deficit = target.toLong() * total - 100L * attended
        if (deficit <= 0) return 0
        if (target >= 100) return Int.MAX_VALUE / 2
        return ((deficit + 99 - target) / (100 - target)).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
    }

    /** Count recurring slots from tomorrow through the selected horizon, including repeats. */
    fun scheduledClasses(today: Int, days: Int, weekdays: List<Int>): Int =
        weekdays.filter { it in 1..7 }.sumOf { day ->
            val first = (day - today + 6) % 7 + 1
            if (first > days) 0 else 1 + (days - first) / 7
        }

    fun percentAfter(attended: Int, total: Int, missNext: Int, attendNext: Int): Double {
        val tot = total + missNext + attendNext
        return if (tot == 0) 0.0 else (attended + attendNext) * 100.0 / tot
    }

    fun isDcpd(name: String, code: String): Boolean {
        val s = "$name $code".lowercase()
        return Regex("""\bdcpd\b|soft\s*skills?|aptitude|personality\s*development|communication\s*skills?|career\s*(skills?|development)""").containsMatchIn(s)
    }

    fun targetFor(name: String, code: String, basic: Int = 75, override: Int? = null): Int =
        override ?: if (isDcpd(name, code)) 90 else basic

    fun radarAverage(percents: List<Double>): Double =
        if (percents.isEmpty()) 0.0 else percents.average()

    fun cgpa(results: List<Triple<Double, Int, Int>>): Double { // gradePoint, credits, semester
        val cr = results.sumOf { it.second }
        return if (cr == 0) 0.0 else results.sumOf { it.first * it.second } / cr
    }

    fun fmtTime(min: Int): String {
        val h24 = (min / 60) % 24; val m = min % 60
        val ap = if (h24 < 12) "AM" else "PM"
        val h = when { h24 == 0 -> 12; h24 > 12 -> h24 - 12; else -> h24 }
        return "%d:%02d %s".format(h, m, ap)
    }

    fun parseTime(s: String): Int? {
        val m = Regex("""(\d{1,2}):(\d{2})\s*([AaPp][Mm])?""").find(s) ?: return null
        var h = m.groupValues[1].toInt(); val min = m.groupValues[2].toInt()
        val ap = m.groupValues[3].uppercase()
        if (min !in 0..59 || h !in 0..23 || (ap.isNotEmpty() && h !in 1..12)) return null
        if (ap == "PM" && h < 12) h += 12
        if (ap == "AM" && h == 12) h = 0
        return h * 60 + min
    }
}

data class ParsedAttendance(val name: String, val code: String, val attended: Int, val total: Int, val percent: Double?, val estimated: Boolean = false)
data class ParsedSlot(val day: Int, val startMin: Int, val endMin: Int, val subject: String, val room: String, val teacher: String, val group: String, val type: String, val code: String = "")
data class ParsedMark(val subject: String, val code: String, val exam: String, val marks: Double, val maxMarks: Double)
data class ParsedResultRow(val semester: Int, val subject: String, val code: String, val grade: String, val gradePoint: Double, val credits: Int)
data class ParsedModuleItem(val kind: String, val title: String, val body: String = "",
    val date: String = "", val amount: Double = 0.0)
data class ParsedProfile(val name: String = "", val course: String = "", val section: String = "", val mentor: String = "") {
    fun combine(other: ParsedProfile) = ParsedProfile(
        name.ifBlank { other.name }, course.ifBlank { other.course },
        section.ifBlank { other.section }, mentor.ifBlank { other.mentor })
    val isEmpty get() = name.isBlank() && course.isBlank() && section.isBlank() && mentor.isBlank()
}
data class ParseResult(
    val attendance: List<ParsedAttendance> = emptyList(),
    val slots: List<ParsedSlot> = emptyList(),
    val marks: List<ParsedMark> = emptyList(),
    val results: List<ParsedResultRow> = emptyList(),
    val moduleItems: List<ParsedModuleItem> = emptyList(),
    val profile: ParsedProfile? = null,
    val warnings: List<String> = emptyList(),
    val pageTitle: String = "",
    val pageUrl: String = "",
    val tablesFound: Int = 0,
    val rowsFound: Int = 0,
    val headings: List<String> = emptyList(),
    /** Candidate rows rejected as non-subject garbage (surveys, notices, documents). */
    val filteredCount: Int = 0,
    /** dashboard | attendance | timetable | marks | unknown */
    val problem: String? = null,
    val incomplete: Set<String> = emptySet(),
    val pageType: String = "unknown"
) {
    val isEmpty get() = attendance.isEmpty() && slots.isEmpty() && marks.isEmpty() &&
        results.isEmpty() && moduleItems.isEmpty() && (profile == null || profile.isEmpty)
}

/** Auto Sync sequence: Profile -> Attendance -> Timetable -> Marks -> Result. */
object AutoSync {
    data class Step(val label: String, val keywords: List<String>, val navigate: Boolean)
    val steps = listOf(
        Step("Profile", emptyList(), navigate = false),
        Step("Attendance", listOf("attendance", "my attendance", "attendance details", "subject wise attendance", "attendance summary"), navigate = true),
        Step("Timetable", listOf("timetable", "time table"), navigate = true),
        Step("Marks", listOf("marks", "internal marks", "my marks", "assessment marks", "continuous assessment"), navigate = true),
        Step("Syllabus", listOf("syllabus", "course content", "course plan"), navigate = true),
        Step("Result", listOf("result", "results", "semester result", "semester wise result", "grade card", "marksheet"), navigate = true),
        Step("Date Sheet", listOf("date sheet", "exam schedule", "admit card", "datesheet"), navigate = true),
        Step("Notices", listOf("notices", "notice", "announcements"), navigate = true),
        Step("Messages", listOf("messages", "inbox"), navigate = true),
        Step("Fees", listOf("fees", "fee", "payment"), navigate = true),
        Step("Leaves", listOf("leaves", "leave"), navigate = true),
        Step("Hostel & Mess", listOf("hostel", "mess"), navigate = true)
    )
    val moduleKinds = mapOf("Date Sheet" to "datesheet", "Notices" to "notices",
        "Messages" to "messages", "Fees" to "fees", "Leaves" to "leaves", "Hostel & Mess" to "hostel",
        "Syllabus" to "syllabus")
    fun progressText(step: Step): String = "${step.label} sync ho raha hai…"

    /** Merge per-section extracts into one review; skipped sections become notes. */
    fun merge(parts: List<ParseResult>, notes: List<String>): ParseResult {
        val att = parts.flatMap { it.attendance }
            .associateBy { (it.code.ifBlank { it.name }).lowercase() }.values.toList()
        val slots = parts.flatMap { it.slots }
            .distinctBy { "${it.day}-${it.startMin}-${it.code.ifBlank { it.subject }.lowercase()}" }
        val marks = parts.flatMap { it.marks }
            .distinctBy { "${it.code.ifBlank { it.subject }.lowercase()}-${it.exam}-${it.marks}/${it.maxMarks}" }
        val results = parts.flatMap { it.results }
            .associateBy { "${it.semester}-${(it.code.ifBlank { it.subject }).lowercase()}" }.values.toList()
        val prof = parts.mapNotNull { it.profile }.fold(ParsedProfile()) { old, new ->
            old.combine(new)
        }.takeUnless { it.isEmpty }
        val mods = parts.flatMap { it.moduleItems }
            .distinctBy { "${it.kind}-${it.title.lowercase()}-${it.date}" }
        return ParseResult(
            attendance = att, slots = slots, marks = marks, results = results,
            moduleItems = mods, profile = prof,
            warnings = (notes + parts.flatMap { it.warnings }).distinct(),
            tablesFound = parts.sumOf { it.tablesFound }, rowsFound = parts.sumOf { it.rowsFound },
            filteredCount = parts.sumOf { it.filteredCount }, pageType = "autosync"
        )
    }

    // Avoid importing unrelated navigation text or stale rows from another section.
    fun onlySection(step: Step, r: ParseResult): ParseResult = when (step.label) {
        "Profile" -> ParseResult(profile = r.profile)
        "Attendance" -> ParseResult(attendance = r.attendance)
        "Timetable" -> ParseResult(slots = r.slots)
        "Marks" -> ParseResult(marks = r.marks)
        "Result" -> ParseResult(results = r.results)
        else -> ParseResult(moduleItems = r.moduleItems.filter { it.kind == moduleKinds[step.label] })
    }

    fun sectionCount(step: Step, r: ParseResult): Int = when (step.label) {
        "Profile" -> if (r.profile != null && !r.profile.isEmpty) 1 else 0
        "Attendance" -> r.attendance.size
        "Timetable" -> r.slots.size
        "Marks" -> r.marks.size
        "Result" -> r.results.size
        else -> r.moduleItems.count { it.kind == moduleKinds[step.label] }
    }
}

object CuimsParser {
    private val codeRe = Regex("""\b\d{2}[A-Z]{2,6}\s*[-–]\s*\d{2,4}[A-Z]?\b|\b[A-Z]{2,7}\s*[-–]\s*\d{2,4}[A-Z]?\b""")
    internal val days = mapOf("monday" to 1, "mon" to 1, "tuesday" to 2, "tue" to 2, "wednesday" to 3, "wed" to 3,
        "thursday" to 4, "thu" to 4, "friday" to 5, "fri" to 5, "saturday" to 6, "sat" to 6, "sunday" to 7, "sun" to 7)

    // Dashboard garbage that must never become a "subject": surveys, document
    // notices, announcements. Seen live 2026-12-18: "Q. How often do you work
    // out? 1/3", ".Pending Documents: ... 1/1", "times/week 1/2".
    private val junkRe = Regex(
        """(?i)how often|work ?out|times\s*/\s*week|pending documents?|submit|room no\.?|""" +
        """general category|scholarship|abbreviation|migration|character|original|rarely|""" +
        """survey|feedback|questionnaire|documents?|notice|announcement|welcome|""" +
        """^\s*q\s*[.)]|daily times|never\b|block [a-z]\b"""
    )

    /** A subject name is short and title-like, never a sentence. */
    fun isSubjectLikeName(name: String): Boolean {
        val n = name.trim()
        if (n.length < 3 || n.length > 60) return false
        if (n.contains('?') || n.contains(':') || n.contains(';')) return false
        // Sentence punctuation: a period followed by space/end (allow "PL/SQL", "St.").
        if (Regex("""\.\s""").containsMatchIn(n) || n.endsWith(".")) return false
        val words = n.split(Regex("""\s+""")).filter { it.isNotBlank() }
        if (words.size > 9) return false
        val letters = n.count { it.isLetter() }
        if (letters < 3 || letters < n.length / 2) return false
        if (junkRe.containsMatchIn(n)) return false
        return true
    }

    /** Previously-imported dashboard garbage subject? Only portal-sourced rows. */
    fun isGarbageSubject(name: String, code: String, source: String): Boolean {
        if (!source.startsWith("cuims")) return false
        if (junkRe.containsMatchIn(name)) return true
        if (!isSubjectLikeName(name)) return true
        if (code.isBlank() && name.split(Regex("\\s+")).size > 6) return true
        return false
    }

    /** Attendance table header context: subject/course + attended/total/% words together. */
    fun isAttendanceHeader(line: String): Boolean {
        val low = line.lowercase()
        val subjectWord = low.contains("subject") || low.contains("course")
        val attWord = low.contains("attended") || low.contains("present") ||
            low.contains("total") || low.contains("percentage") || low.contains("attendance")
        return subjectWord && attWord
    }

    internal val gradePoints = mapOf("O" to 10.0, "A+" to 9.0, "A" to 8.0, "B+" to 7.0,
        "B" to 6.0, "C" to 5.0, "P" to 4.0, "F" to 0.0)

    /** Label-value profile extraction from dashboard/profile visible text. */
    fun parseProfile(text: String): ParsedProfile {
        val labels = """student(?:'s)? name|name of student|programme? name|program name|programme|program|course name|course|class section|section|mentor name|class mentor|faculty mentor|mentor|uid|semester|batch|roll"""
        val boundary = Regex("""(?i)\b($labels)\s*:""")
        val lines = text.replace(boundary, "\n$1:").lines().map { it.trim() }.filter { it.isNotBlank() }
        val fields = mutableMapOf<String,String>()
        val label = Regex("""(?i)^($labels)(?:\s*[:|\-]\s*|\t+| {2,}|$)(.*)$""")
        for ((i,line) in lines.withIndex()) {
            val match = label.matchEntire(line) ?: continue
            val key = match.groupValues[1].lowercase()
            val value = match.groupValues[2].ifBlank { lines.getOrNull(i + 1).orEmpty() }
                .substringBefore('|').substringBefore('\t').trim()
            if (value.length !in 1..80 || label.matches(value) || junkRe.containsMatchIn(value)) continue
            if (value.lowercase() in setOf("course code","subject code","credits","grade","semester","attendance","total","present","marks","subject name")) continue
            fields.putIfAbsent(key,value)
        }
        fun field(vararg keys: String) = keys.firstNotNullOfOrNull { fields[it] }.orEmpty()
        return ParsedProfile(
            name = field("student name", "student's name", "name of student"),
            course = field("program name","programme name","programme","program","course name","course"),
            section = field("section","class section"),
            mentor = field("mentor name","class mentor","faculty mentor","mentor")
        )
    }

    private val monthNums = mapOf("jan" to 1, "feb" to 2, "mar" to 3, "apr" to 4, "may" to 5,
        "jun" to 6, "jul" to 7, "aug" to 8, "sep" to 9, "oct" to 10, "nov" to 11, "dec" to 12)

    /** Exam date in any common portal format -> ISO yyyy-MM-dd, or null. */
    fun parseExamDate(line: String): String? {
        Regex("""(\d{4})-(\d{2})-(\d{2})""").find(line)?.let {
            return "%04d-%02d-%02d".format(it.groupValues[1].toInt(), it.groupValues[2].toInt(), it.groupValues[3].toInt())
        }
        Regex("""(?i)(\d{1,2})[-/ ]([A-Za-z]{3,9})[-/ ,]*(\d{2,4})""").find(line)?.let {
            val mon = monthNums[it.groupValues[2].lowercase().take(3)] ?: return@let
            var y = it.groupValues[3].toInt(); if (y < 100) y += 2000
            return "%04d-%02d-%02d".format(y, mon, it.groupValues[1].toInt())
        }
        Regex("""(\d{1,2})[-/](\d{1,2})[-/](\d{2,4})""").find(line)?.let {
            var y = it.groupValues[3].toInt(); if (y < 100) y += 2000
            val d = it.groupValues[1].toInt(); val m = it.groupValues[2].toInt()
            if (d in 1..31 && m in 1..12) return "%04d-%02d-%02d".format(y, m, d)
        }
        return null
    }

    /** Generic module page (notices/messages/fees/leaves/hostel/syllabus) list rows. */
    fun parseModulePage(kind: String, text: String): List<ParsedModuleItem> {
        val out = mutableListOf<ParsedModuleItem>()
        val menu = AutoSync.steps.flatMap { it.keywords }.toSet()
        val placeholder = Regex("""^(?:no (?:data|records?|results?|messages?|notices?|entries)(?: (?:found|available|to display))?|loading|please wait|not available|something went wrong)[.!… ]*$""")
        for (raw in text.lines()) {
            val line = raw.replace("\t", "  ").trim()
            if (line.length < 8 || line.length > 220) continue
            val low = line.lowercase()
            if (low in listOf("notices", "notice", "messages", "fees", "leaves", "hostel", "mess", "syllabus")) continue
            if (low.contains("logout") || low.contains("dashboard") || placeholder.matches(low)) continue
            if (low.removePrefix("my ").removePrefix("view ") in menu) continue
            val date = parseExamDate(line) ?: ""
            val amount = Regex("""(?:₹|rs\.?|inr)\s*([\d,]+(?:\.\d+)?)""", RegexOption.IGNORE_CASE)
                .find(line)?.groupValues?.get(1)?.replace(",", "")?.toDoubleOrNull() ?: 0.0
            val title = line.replace(Regex("""\s+"""), " ").trim()
            if (kind == "syllabus" && !Regex("""(?i)\b(unit|module|chapter|topic|syllabus)\b""").containsMatchIn(line)
                && codeRe.find(line) == null) continue
            if (kind == "fees" && amount <= 0 && date.isBlank()) continue
            out += ParsedModuleItem(kind, title.take(120), "", date, amount)
            if (out.size >= 50) break
        }
        return out.distinctBy { it.title.lowercase() }
    }

    fun parse(text: String): ParseResult {
        val att = mutableListOf<ParsedAttendance>(); val slots = mutableListOf<ParsedSlot>()
        val marks = mutableListOf<ParsedMark>(); val warn = mutableListOf<String>()
        val resultRows = mutableListOf<ParsedResultRow>()
        val moduleItems = mutableListOf<ParsedModuleItem>()
        var filtered = 0
        var headerContext = false
        var resultHeader = false
        var marksHeader = false
        var currentSem = 0
        for (raw in text.lines()) {
            val line = raw.replace("\t", "  ").trim()
            if (line.length < 4) continue
            val low = line.lowercase()
            if (isAttendanceHeader(line)) { headerContext = true; continue }
            // Semester context for result rows: "Semester 1", "Sem-2", "3rd Semester"
            Regex("""(?i)\b(?:semester|sem)\s*[-:]?\s*(\d{1,2})\b|\b(\d{1,2})(?:st|nd|rd|th)\s+semester\b""")
                .find(line)?.let { m ->
                    val s = (m.groupValues[1].ifBlank { m.groupValues[2] }).toIntOrNull()
                    if (s != null && s in 1..12) currentSem = s
                }
            if (low.contains("grade") && (low.contains("subject") || low.contains("course") || low.contains("credit"))) {
                resultHeader = true; continue
            }
            if ((low.contains("marks") || low.contains("obtained")) &&
                (low.contains("subject") || low.contains("course") || low.contains("max"))) {
                marksHeader = true; continue
            }
            // Date-sheet row: exam date + subject/code (+ time/room/seat).
            var dateSheetDone = false
            run {
                val iso = parseExamDate(line)
                val codeM = codeRe.find(line)
                if (iso != null && (codeM != null || low.contains("exam"))) {
                    val code = codeM?.value?.replace(" ", "") ?: ""
                    val time = Regex("""\d{1,2}:\d{2}\s*(?:[AaPp][Mm])?""").find(line)?.value ?: ""
                    val room = Regex("""(?i)(block[-\s]?[A-Z0-9-]+|room\s*[A-Z0-9-]+|seat\s*[A-Z0-9-]+)""")
                        .find(line)?.value ?: ""
                    var name = line
                    if (code.isNotEmpty()) name = name.replace(code, " ")
                    name = name.replace(Regex("""(?i)\d{1,2}[-/ ](?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*[-/ ,]*\d{2,4}"""), " ")
                        .replace(Regex("""\d{4}-\d{2}-\d{2}|\d{1,2}[-/]\d{1,2}[-/]\d{2,4}"""), " ")
                        .replace(Regex("""\d{1,2}:\d{2}\s*(?:[AaPp][Mm])?"""), " ")
                        .let { if (room.isBlank()) it else it.replace(room, " ") }
                        .replace(Regex("""(?i)\b(exam|date|time|room|seat|subject|code)\b"""), " ")
                        .replace(Regex("""[-–|•·,]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(name)) {
                        moduleItems += ParsedModuleItem("datesheet",
                            if (code.isBlank()) name else "$name ($code)",
                            listOf(time, room).filter { it.isNotBlank() }.joinToString(" · "), iso)
                        dateSheetDone = true
                    }
                }
            }
            if (dateSheetDone) continue
            // Timetable line: contains a day name and a time range
            val dayEntry = days.entries.firstOrNull { Regex("""\b${it.key}\b""").containsMatchIn(low) }
            val times = Regex("""\d{1,2}:\d{2}\s*(?:[AaPp][Mm])?""").findAll(line).map { it.value }.toList()
            if (dayEntry != null && times.size >= 2) {
                val start = Logic.parseTime(times[0]); val end = Logic.parseTime(times[1])
                if (start != null && end != null && end > start) {
                    val room = Regex("""(?i)(block[-\s]?[A-Z0-9-]+|room\s*[A-Z0-9-]+)""").find(line)?.value ?: ""
                    val group = Regex("""(?i)GP[-\s]?(A|B|All|\d+)""").find(line)?.value ?: ""
                    val type = listOf("Practical", "Tutorial", "Lecture", "Lab").firstOrNull { low.contains(it.lowercase()) } ?: "Lecture"
                    var subj = line.replace(Regex("""(?i)\b${dayEntry.key}\b"""), "")
                        .replace(Regex("""\d{1,2}:\d{2}\s*(?:[AaPp][Mm])?"""), " ")
                        .let { if (room.isBlank()) it else it.replace(room, " ") }.let { if (group.isBlank()) it else it.replace(group, " ") }.replace(Regex("""(?i)\b(practical|tutorial|lecture|lab)\b"""), " ")
                        .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(subj)) slots += ParsedSlot(dayEntry.value, start, end, subj, room, "", group, type)
                    else filtered++
                    continue
                }
            }
            // Dashboard garbage (survey/document/notice rows) never becomes data.
            if (junkRe.containsMatchIn(line)) {
                if (Regex("""\d""").containsMatchIn(line)) filtered++
                continue
            }
            // Result grade row: code + subject + credits + grade (+ grade point).
            // Strict: needs a course code (or result table headers) and a clean
            // subject-like name; dashboard garbage never qualifies.
            var gradeRowDone = false
            run {
                val codeM = codeRe.find(line)
                val gradeM = Regex("""(?<![A-Za-z])(O|A\+|A|B\+|B|C|P|F)(?![A-Za-z])""").findAll(line).lastOrNull()
                if (gradeM != null && (codeM != null || resultHeader) &&
                    !Regex("""\d\s*/\s*\d""").containsMatchIn(line) && !line.contains("%") &&
                    (resultHeader || low.contains("grade") || low.contains("credit"))) {
                    val code = codeM?.value?.replace(" ", "") ?: ""
                    val nums = Regex("""\d+(?:\.\d+)?""").findAll(
                        if (code.isEmpty()) line else line.replace(code, " ")).map { it.value.toDouble() }.toList()
                    val credits = nums.firstOrNull { it == floor(it) && it in 1.0..6.0 }?.toInt() ?: 3
                    val gp = nums.firstOrNull { it in 0.0..10.0 && it != credits.toDouble() }
                        ?: gradePoints[gradeM.value] ?: 0.0
                    var name = line
                    if (code.isNotEmpty()) name = name.replace(code, " ")
                    name = name.replace(Regex("""\d+(?:\.\d+)?"""), " ")
                        .replace(Regex("""(?i)\b(grade|points?|credits?|semester|sem)\b"""), " ")
                        .replace(Regex("""(?<![A-Za-z])(O|A\+|A|B\+|B|C|P|F)(?![A-Za-z])"""), " ")
                        .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(name)) {
                        resultRows += ParsedResultRow(
                            if (currentSem > 0) currentSem else 1, name, code, gradeM.value, gp, credits)
                        gradeRowDone = true
                    } else filtered++
                }
            }
            if (gradeRowDone) continue
            // Marks line: a/b pattern
            val frac = Regex("""(\d+(?:\.\d+)?)\s*/\s*(\d+(?:\.\d+)?)""").find(line)
            val code = codeRe.find(line)?.value?.replace(" ", "") ?: ""
            val examWords = low.contains("mst") || low.contains("quiz") || low.contains("test") || low.contains("exam") || low.contains("assignment") || low.contains("marks obtained")
            val attWords = low.contains("attendance") || low.contains("present") || low.contains("absent") || low.contains("attended") || low.contains("leaves")
            // Strict: a fraction alone is NOT attendance. Need a course code,
            // attendance table headers, or explicit attendance words on the row.
            if (frac != null && !examWords && (attWords || code.isNotEmpty() || headerContext)) {
                // Combined attended/total like "PL/SQL Lab 26CAP-602 19/25 76%"
                val attended = frac.groupValues[1].toDouble().toInt()
                val total = frac.groupValues[2].toDouble().toInt()
                val pctF = Regex("""(\d+(?:\.\d+)?)\s*%""").find(line)?.groupValues?.get(1)?.toDoubleOrNull()
                var name = line.substringBefore(frac.value).let { if (code.isEmpty()) it else it.replace(code, " ") }
                    .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                name = name.replace(Regex("""(?i)\b(present|absent|total|attended|held|percentage|attendance|leaves)\b"""), " ")
                    .replace(Regex("""\s+"""), " ").trim()
                if (isSubjectLikeName(name) && total > 0 && attended in 0..total) {
                    att += ParsedAttendance(name, code, attended, total, pctF)
                    continue
                } else filtered++
            } else if (frac != null && !examWords) {
                // Fraction with no code/header/attendance words: dashboard garbage.
                filtered++
                continue
            }
            if (frac != null && examWords) {
                val namePart = line.substringBefore(frac.value).let { if (code.isEmpty()) it else it.replace(code, " ") }.replace(Regex("""[-–|•·]"""), " ")
                    .replace(Regex("""\s+"""), " ").trim()
                if (isSubjectLikeName(namePart) && (code.isNotEmpty() || headerContext || low.contains("marks"))) {
                    marks += ParsedMark(namePart, code, "Exam", frac.groupValues[1].toDouble(), frac.groupValues[2].toDouble())
                    continue
                } else filtered++
            }
            // Percentage-only row: "Advanced DBMS 26CAT-601 79%" (no attended/total)
            val pctOnly = Regex("""(\d+(?:\.\d+)?)\s*%""").find(line)?.groupValues?.get(1)?.toDoubleOrNull()
            if (pctOnly != null && code.isNotEmpty() && frac == null) {
                val otherNums = Regex("""\d+""").findAll(line.replace(code, " ").replace(Regex("""\d+(?:\.\d+)?\s*%"""), " ")).count()
                if (otherNums == 0) {
                    var name = line.replace(code, " ").replace(Regex("""\d+(?:\.\d+)?\s*%"""), " ")
                        .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(name)) {
                        att += ParsedAttendance(name, code, pctOnly.toInt(), 100, pctOnly, estimated = true)
                        warn += "$name: sirf percentage mila, attended/total nahi — 100 me se dikhaya hai, asal numbers ke liye Attendance page sync karo"
                        continue
                    }
                }
            }
            // Marks row without fraction: "Subject 26CAT-601 MST-1 14 20" under marks headers
            if (examWords && (code.isNotEmpty() || marksHeader)) {
                val mNums = Regex("""\d+(?:\.\d+)?""").findAll(
                    if (code.isEmpty()) line else line.replace(code, " ")).map { it.value.toDouble() }.toList()
                if (mNums.size >= 2) {
                    val obtained = mNums[mNums.size - 2]; val maxM = mNums.last()
                    val examName = listOf("MST-1", "MST-2", "MST", "Quiz", "Assignment", "Practical", "Test", "Exam")
                        .firstOrNull { low.contains(it.lowercase()) } ?: "Exam"
                    var mName = line
                    if (code.isNotEmpty()) mName = mName.replace(code, " ")
                    mName = mName.replace(Regex("""\d+(?:\.\d+)?"""), " ")
                        .replace(Regex("""(?i)\b(mst|quiz|assignment|practical|test|exam|marks|obtained|max)\b"""), " ")
                        .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(mName) && maxM > 0 && obtained in 0.0..maxM) {
                        marks += ParsedMark(mName, code, examName, obtained, maxM)
                        continue
                    }
                }
            }
            // Attendance line: name [code] numbers... percent?
            val nums = Regex("""\d+(?:\.\d+)?""").findAll(if (code.isEmpty()) line else line.replace(code, " ")).map { it.value.toDouble() }.toList()
            val pct = Regex("""(\d+(?:\.\d+)?)\s*%""").find(line)?.groupValues?.get(1)?.toDoubleOrNull()
            val ints = nums.filter { it == floor(it) && it < 1000 }.map { it.toInt() }
            // Strict: bare numbers are not attendance without a course code,
            // attendance headers, or explicit attendance words. This branch
            // previously turned dashboard survey rows ("1/3") into subjects.
            if (ints.size >= 2 && code.isEmpty() && !headerContext && !attWords) {
                if (frac != null || pct != null) filtered++
            } else if (ints.size >= 2) {
                // Common CUIMS orders: total attended absent %  OR  attended total %
                var attended = -1; var total = -1
                if (ints.size >= 3 && ints[0] >= ints[1] && ints[0] - ints[1] == ints[2]) { total = ints[0]; attended = ints[1] }
                else if (ints[0] <= ints[1]) { attended = ints[0]; total = ints[1] }
                else { total = ints[0]; attended = ints[1] }
                if (total > 0 && attended in 0..total) {
                    var name = (if (code.isEmpty()) line else line.replace(code, " "))
                        .replace(Regex("""\d+(?:\.\d+)?\s*%?"""), " ")
                        .replace(Regex("""[-–|•·]"""), " ").replace(Regex("""\s+"""), " ").trim()
                    // strip trailing header words
                    name = name.replace(Regex("""(?i)\b(present|absent|total|attended|held|percentage|attendance)\b"""), " ")
                        .replace(Regex("""\s+"""), " ").trim()
                    if (isSubjectLikeName(name) && !low.startsWith("subject") && !low.contains("course code")) {
                        val calc = attended * 100.0 / total
                        if (pct != null && kotlin.math.abs(calc - pct) > 1.5)
                            warn += "$name: portal % ($pct) attended/total se match nahi karta (${"%.1f".format(calc)}%) — review me check karo"
                        att += ParsedAttendance(name, code, attended, total, pct)
                    }
                }
            }
        }
        // dedupe attendance by code/name keeping last
        val attDedup = att.associateBy { (it.code.ifBlank { it.name }).lowercase() }.values.toList()
        val resDedup = resultRows.associateBy {
            "${it.semester}-${(it.code.ifBlank { it.subject }).lowercase()}" }.values.toList()
        val prof = parseProfile(text).takeIf { !it.isEmpty }
        return ParseResult(attDedup, slots, marks, resDedup,
            moduleItems.distinctBy { "${it.kind}-${it.title.lowercase()}-${it.date}" }, prof, warn, filteredCount = filtered)
    }

    /** Classify the open portal page from title/url/headings/text markers. */
    fun detectPageType(title: String, url: String, headings: List<String>, text: String,
                       hasAttendance: Boolean, hasSlots: Boolean, hasMarks: Boolean): String {
        val hay = (title + " " + url + " " + headings.joinToString(" ")).lowercase()
        val body = text.lowercase()
        return when {
            hasAttendance || hay.contains("attendance") ||
                (body.contains("subject") && body.contains("attended")) -> "attendance"
            hasSlots || hay.contains("timetable") || hay.contains("time table") -> "timetable"
            hasMarks || hay.contains("marks") || hay.contains("result") || hay.contains("grade") -> "marks"
            hay.contains("dashboard") || hay.contains("home") || hay.contains("welcome") ||
                body.contains("pending documents") || body.contains("logout") -> "dashboard"
            else -> "unknown"
        }
    }

    /** JS injected into the logged-in CUIMS WebView. Read-only: visible tables only,
     *  never reads input/password fields, no network calls. Returns JSON string. */
    val EXTRACT_JS = """
(function(){
  try{
    if(!['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return JSON.stringify({error:'origin'});
    if(Array.from(document.querySelectorAll('input[type=password]')).some(e=>e.getClientRects().length && getComputedStyle(e).visibility!=='hidden'))return JSON.stringify({error:'login'});
    if(/\b(enter\s+(user\s*id|uid|captcha)|session\s+expired|sign\s+in\s+again)\b/i.test(document.body?.innerText||''))return JSON.stringify({error:'login'});
    var out={source:'cuims-webview',exported_at:new Date().toISOString(),page_title:document.title,url:location.origin+location.pathname,tables:[],blocks:[],headings:[]};
    var tables=document.querySelectorAll('table,[role=table],[role=grid]');
    out.tables_found=tables.length;
    for(var i=0;i<tables.length && out.tables.length<12;i++){
      if(!tables[i].getClientRects().length)continue;
      var rows=[];var trs=tables[i].querySelectorAll('tr,[role=row]');
      for(var j=0;j<trs.length && rows.length<200;j++){
        if(!trs[j].getClientRects().length)continue;
        var cells=[];var tds=trs[j].querySelectorAll('th,td,[role=columnheader],[role=cell],[role=gridcell]');
        for(var k=0;k<tds.length;k++){cells.push((tds[k].innerText||'').replace(/\s+/g,' ').trim());}
        if(cells.some(function(c){return c.length>0;}))rows.push(cells);
      }
      if(rows.length>0)out.tables.push(rows);
    }
    // Div/card grids (CUIMS may not use <table>): leaf-ish visible blocks with digits.
    var seen={};
    var els=document.querySelectorAll('div,li,section,article,tr');
    for(var i=0;i<els.length && out.blocks.length<300;i++){
      var el=els[i];
      if(el.querySelectorAll('div,li,section,article').length>4)continue;
      var t=(el.innerText||'').replace(/\s+/g,' ').trim();
      if(t.length<8||t.length>220)continue;
      if(!/\d/.test(t))continue;
      if(seen[t])continue;seen[t]=1;
      out.blocks.push(t);
    }
    var hs=document.querySelectorAll('h1,h2,h3,h4,[class*=title],[class*=heading]');
    for(var i=0;i<hs.length && out.headings.length<8;i++){
      var h=(hs[i].innerText||'').replace(/\s+/g,' ').trim();
      if(h.length>=3&&h.length<=80&&out.headings.indexOf(h)<0)out.headings.push(h);
    }
    out.text=(document.body?document.body.innerText:'').slice(0,60000);
    return JSON.stringify(out);
  }catch(e){return JSON.stringify({error:String(e)});}
})()
""".trimIndent()

    /** evaluateJavascript returns a JSON-quoted string, or null on script failure. */
    fun parseWebViewResponse(raw: String?, expectedUid: String): ParseResult {
        if (raw == null || raw == "null") return ParseResult(problem = "No page response")
        val payload = try {
            org.json.JSONArray("[$raw]").get(0) as? String
        } catch (_: org.json.JSONException) { null }
        if (payload.isNullOrBlank() || payload == "{}") return ParseResult(problem = "Invalid page response")
        return parseExtractorJson(payload, expectedUid)
    }

    /** Convert extractor JSON (tables + div blocks + text) into ParseResult with diagnostics. */
    fun parseExtractorJson(json: String, expectedUid: String = ""): ParseResult {
        return try {
            val obj = org.json.JSONObject(json)
            if (obj.has("error")) return ParseResult(problem = if (obj.optString("error") == "login") "Sign in again" else "Extraction failed")
            if (LoginDetect.conflicts(obj.optString("text"), expectedUid))
                return ParseResult(problem = LoginDetect.ACCOUNT_MISMATCH)
            val sb = StringBuilder()
            var rowsFound = 0
            val mapped = PortalTables()
            val semester = Regex("""(?i)\bsem(?:ester)?\s*[:\-]?\s*(\d{1,2})\b""")
                .find(obj.optString("text"))?.groupValues?.get(1)?.toIntOrNull()
            val profileCells = StringBuilder()
            val tables = obj.optJSONArray("tables")
            if (tables != null) for (i in 0 until tables.length()) {
                val rows = tables.optJSONArray(i) ?: continue
                val grid = mutableListOf<List<String>>()
                for (j in 0 until rows.length()) {
                    val cells = rows.optJSONArray(j) ?: continue
                    rowsFound++
                    val parts = (0 until cells.length()).map { cells.optString(it) }
                    grid += parts
                }
                if (grid.any { LoginDetect.conflicts(it.joinToString("\t"), expectedUid) })
                    return ParseResult(problem = LoginDetect.ACCOUNT_MISMATCH)
                mapped.read(grid, semester)
                for (parts in grid) {
                    if (parts.size == 2) profileCells.appendLine(parts.joinToString("\t"))
                    sb.appendLine(parts.joinToString("  "))
                }
            }
            val blocks = obj.optJSONArray("blocks")
            if (blocks != null) for (i in 0 until blocks.length()) {
                sb.append(blocks.optString(i)).append('\n'); rowsFound++
            }
            val structured = parse(sb.toString())
            val fromText = parse(obj.optString("text"))
            val att = if (mapped.recognized.isNotEmpty()) mapped.attendance.distinct() else (structured.attendance + fromText.attendance)
                .associateBy { (it.code.ifBlank { it.name }).lowercase() }.values.toList()
            val slots = if ("Timetable" in mapped.recognized) mapped.slots.distinct() else (structured.slots + fromText.slots)
                .distinctBy { "${it.day}-${it.startMin}-${it.code.ifBlank { it.subject }.lowercase()}" }
            val marks = if (mapped.recognized.isNotEmpty()) mapped.marks.distinct() else (structured.marks + fromText.marks)
                .distinctBy { "${it.code.ifBlank { it.subject }.lowercase()}-${it.exam}-${it.marks}/${it.maxMarks}" }
            val headings = mutableListOf<String>()
            obj.optJSONArray("headings")?.let { h -> for (i in 0 until h.length()) headings += h.optString(i) }
            val pageHay = (obj.optString("page_title") + " " + obj.optString("url") + " " +
                headings.joinToString(" ")).lowercase()
            val moduleKind = when {
                pageHay.contains("date sheet") || pageHay.contains("datesheet") ||
                    pageHay.contains("exam schedule") || pageHay.contains("admit") -> "datesheet"
                pageHay.contains("syllabus") || pageHay.contains("course content") || pageHay.contains("course plan") -> "syllabus"
                pageHay.contains("notice") || pageHay.contains("announcement") -> "notices"
                pageHay.contains("message") || pageHay.contains("inbox") -> "messages"
                pageHay.contains("fee") || pageHay.contains("payment") -> "fees"
                pageHay.contains("leave") -> "leaves"
                pageHay.contains("hostel") || pageHay.contains("mess") -> "hostel"
                else -> ""
            }
            val pageMods = if (moduleKind.isNotBlank() && moduleKind != "datesheet")
                parseModulePage(moduleKind, obj.optString("text")) else emptyList()
            val allMods = (structured.moduleItems + fromText.moduleItems + pageMods)
                .distinctBy { "${it.kind}-${it.title.lowercase()}-${it.date}" }
            val resRows = if (mapped.recognized.isNotEmpty()) mapped.results.distinct() else (structured.results + fromText.results)
                .associateBy { "${it.semester}-${(it.code.ifBlank { it.subject }).lowercase()}" }.values.toList()
            // Academic headers such as "Course Name" are not profile labels.
            val profileText = if (mapped.recognized.isEmpty()) obj.optString("text") else ""
            val prof = parseProfile(profileCells.toString() + profileText).takeUnless { it.isEmpty }
            ParseResult(
                att, slots, marks, resRows, allMods, prof,
                (structured.warnings + fromText.warnings).distinct(),
                incomplete = mapped.incomplete,
                pageTitle = obj.optString("page_title"),
                pageUrl = obj.optString("url"),
                tablesFound = obj.optInt("tables_found", tables?.length() ?: 0),
                rowsFound = rowsFound,
                headings = headings,
                filteredCount = maxOf(structured.filteredCount, fromText.filteredCount),
                pageType = detectPageType(
                    obj.optString("page_title"), obj.optString("url"), headings,
                    obj.optString("text"), att.isNotEmpty(), slots.isNotEmpty(), marks.isNotEmpty() || resRows.isNotEmpty()
                )
            )
        } catch (e: Exception) {
            ParseResult(problem = "Invalid page response")
        }
    }
}
