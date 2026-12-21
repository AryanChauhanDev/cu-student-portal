package com.aryan.custudentportal.domain

/** Keep column identity even when the portal changes order or adds a serial number. */
internal class PortalTables {
    val attendance = mutableListOf<ParsedAttendance>()
    val slots = mutableListOf<ParsedSlot>()
    val incomplete = mutableSetOf<String>()
    val marks = mutableListOf<ParsedMark>()
    val results = mutableListOf<ParsedResultRow>()
    val recognized = mutableSetOf<String>()

    fun read(rows: List<List<String>>, defaultSemester: Int?): String? {
        for ((index, header) in rows.withIndex()) {
            val keys = header.map { it.lowercase().replace(Regex("[^a-z0-9]"), "") }
            fun col(vararg names: String) = keys.indexOfFirst { it in names }
            val subject = col("subjectname", "coursename", "coursetitle", "subjecttitle", "papername", "subjectdescription", "coursedescription", "nameofsubject", "nameofcourse", "subjectcodename", "coursecodename", "subjectcodeandname", "coursecodeandname")
                .takeIf { it >= 0 } ?: col("subject", "course")
            if (subject < 0) continue
            val code = col("subjectcode", "coursecode", "code", "papercode", "subjectid", "courseid")
            val present = col("present", "attended", "lecturesattended", "classesattended", "totallecturesattended", "totalclassesattended", "totalpresent", "totalattended", "attendedlectures", "attendedclasses", "lecturespresent", "classespresent", "nooflecturesattended", "noofclassesattended", "presentlectures")
            val total = col("total", "held", "delivered", "totaldelivered", "classesdelivered", "totalclassesheld", "totallecturesdelivered", "lecturesdelivered", "totallectures", "classesheld", "lecturesheld", "totalclasses", "conducted", "lecturesconducted", "classesconducted", "totalclassesconducted", "totallecturesconducted", "nooflectures", "noofclasses", "nooflecturesdelivered")
            val absent = col("absent", "totalabsent", "lecturesabsent", "classesabsent", "absentlectures", "absentclasses")
            val pct = col("percentage", "attendance", "attendancepercentage", "attpercentage", "attendancepercent", "percentageattendance", "att")
            val score = col("obtained", "marksobtained", "obtainedmarks", "score", "marks", "securedmarks", "markssecured", "obtainedscore", "marksawarded")
            val maximum = col("maxmarks", "maximummarks", "max", "maximum", "totalmarks", "outof", "maximumscore", "maxscore")
            val exam = col("exam", "examname", "examtype", "assessment", "assessmentname", "component", "testname", "assessmenttype", "componentname", "examcomponent", "examination")
            val grade = col("grade", "lettergrade")
            val point = col("gradepoint", "gradepoints", "gp")
            val credit = col("credit", "credits", "coursecredits", "creditvalue")
            val sem = col("semester", "sem")
            val weekday = col("day", "weekday", "dayofweek")
            val time = col("time", "timing", "timeslot", "classtime")
            val start = col("start", "starttime", "from", "fromtime")
            val end = col("end", "endtime", "to", "totime")
            val kind = when {
                weekday >= 0 && (time >= 0 || start >= 0 && end >= 0) -> "Timetable"
                total >= 0 && (present >= 0 || absent >= 0) -> "Attendance"
                score >= 0 && maximum >= 0 -> "Marks"
                grade >= 0 && credit >= 0 -> "Result"
                else -> continue
            }
            recognized += kind
            var semester = defaultSemester
            for ((rowIndex, row) in rows.withIndex()) {
                val heading = Regex("""(?i)^sem(?:ester)?\s*[:\-]?\s*(\d{1,2})$""")
                    .matchEntire(row.joinToString(" ").trim())
                if (heading != null) semester = heading.groupValues[1].toInt()
                if (rowIndex <= index || heading != null) continue
                fun cell(i: Int) = row.getOrNull(i).orEmpty().trim()
                val subjectCell = cell(subject)
                val combined = Regex("""(?i)^([a-z0-9]+(?:[-–][a-z0-9]+)?)[ \t]*(?:[:|–-]| {2,})[ \t]*(.+)$""")
                    .matchEntire(subjectCell)?.takeIf { it.groupValues[1].any(Char::isDigit) }
                val name = combined?.groupValues?.get(2)?.trim() ?: subjectCell
                val id = cell(code).ifBlank { combined?.groupValues?.get(1).orEmpty() }
                if (!CuimsParser.isSubjectLikeName(name) || name.lowercase() in setOf("total", "overall", "grand total")) continue
                if (name.equals(header[subject], true)) continue
                fun skip() { incomplete += kind }
                when (kind) {
                    "Timetable" -> {
                        val day = CuimsParser.days[cell(weekday).lowercase()]
                        val range = Regex("""(?i)(?<!\d)\d{1,2}:\d{2}(?:\s*[ap]m)?""")
                            .findAll(cell(time)).map { it.value }.toList()
                        val from = Logic.parseTime(if (start >= 0) cell(start) else range.firstOrNull().orEmpty())
                        val to = Logic.parseTime(if (end >= 0) cell(end) else range.getOrNull(1).orEmpty())
                        if (day == null || from == null || to == null || from >= to) { skip(); continue }
                        slots += ParsedSlot(day, from, to, name, cell(col("room", "roomno", "venue")),
                            cell(col("teacher", "faculty", "facultyname", "teachername")),
                            cell(col("group", "groupname")), cell(col("type", "classtype")).ifBlank { "Class" }, id)
                    }
                    "Attendance" -> {
                        val n = cell(total).toIntOrNull()
                        val missing = cell(absent).toIntOrNull()
                        val a = if (present >= 0) cell(present).toIntOrNull() else
                            if (n != null && missing != null) n - missing else null
                        if (a == null || n == null || n < 0 || a !in 0..n ||
                            missing != null && missing !in 0..n) { skip(); continue }
                        val calculated = if (n == 0) 0.0 else a * 100.0 / n
                        val reported = cell(pct).removeSuffix("%").trim().toDoubleOrNull()
                        if (reported != null && (reported !in 0.0..100.0 || kotlin.math.abs(reported - calculated) > 1.0)) { skip(); continue }
                        attendance += ParsedAttendance(name, id, a, n, reported ?: calculated)
                    }
                    "Marks" -> {
                        val a = cell(score).toDoubleOrNull()
                        val n = cell(maximum).toDoubleOrNull()
                        if (a != null && n != null && n.isFinite() && n > 0 && a in 0.0..n)
                            marks += ParsedMark(name,id,cell(exam).ifBlank { "Exam" },a,n)
                        else skip()
                    }
                    "Result" -> {
                        val s = (if (sem >= 0) cell(sem).toIntOrNull() else semester)
                        val c = cell(credit).toIntOrNull()
                        val g = cell(grade).uppercase()
                        val gp = (if (point >= 0) cell(point).toDoubleOrNull() else CuimsParser.gradePoints[g])
                        if (s != null && s in 1..12 && c != null && c > 0 && gp != null && gp in 0.0..10.0 && g in CuimsParser.gradePoints)
                            results += ParsedResultRow(s,name,id,g,gp,c)
                        else skip()
                    }
                }
            }
            return kind
        }
        return null
    }
}
