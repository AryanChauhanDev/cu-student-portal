package com.aryan.custudentportal.data

import android.content.Context
import androidx.datastore.preferences.core.*
import androidx.datastore.preferences.preferencesDataStore
import androidx.room.withTransaction
import com.aryan.custudentportal.domain.CuimsParser
import com.aryan.custudentportal.domain.ParseResult
import com.aryan.custudentportal.domain.ParsedProfile
import com.aryan.custudentportal.domain.AutoSync
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private val Context.ds by preferencesDataStore("settings")

data class Profile(
    val name: String = "", val section: String = "", val course: String = "",
    val mentor: String = "", val uid: String = "", val photoPath: String = "",
    val darkTheme: Boolean = true, val basicTarget: Int = 75,
    val cgpaHidden: Boolean = false, val loggedIn: Boolean = false
)

class Prefs(private val context: Context) {
    val profile: Flow<Profile> = context.ds.data.map { p ->
        Profile(
            p[stringPreferencesKey("name")] ?: "", p[stringPreferencesKey("section")] ?: "",
            p[stringPreferencesKey("course")] ?: "", p[stringPreferencesKey("mentor")] ?: "",
            p[stringPreferencesKey("uid")] ?: "", p[stringPreferencesKey("photo")] ?: "",
            p[booleanPreferencesKey("dark")] ?: true, p[intPreferencesKey("target")] ?: 75,
            p[booleanPreferencesKey("cgpaHidden")] ?: false,
            p[booleanPreferencesKey("loggedIn")] ?: false
        )
    }
    // Merge against the current DataStore transaction, not a stale UI snapshot.
    suspend fun mergePortalProfile(incoming: ParsedProfile?): ParsedProfile {
        val updated = context.ds.edit { p ->
            p[booleanPreferencesKey("loggedIn")] = true
            if (incoming != null) {
                val existing = p[stringPreferencesKey("name")].orEmpty()
                val mentor = p[stringPreferencesKey("mentor")].orEmpty()
                val mistaken = existing.isNotBlank() &&
                    (existing.equals(mentor, true) || existing.equals(incoming.mentor, true))
                for ((field, value) in mapOf("name" to incoming.name, "course" to incoming.course,
                    "section" to incoming.section, "mentor" to incoming.mentor)) {
                    val key = stringPreferencesKey(field)
                    val badHeader = field == "course" && p[key]?.lowercase() in setOf("course code", "subject code", "credits", "grade")
                    if (value.isNotBlank() && (p[key].isNullOrBlank() || badHeader || (field == "name" && mistaken)))
                        p[key] = value
                }
            }
        }
        fun saved(field: String) = updated[stringPreferencesKey(field)].orEmpty()
        return ParsedProfile(saved("name"), saved("course"), saved("section"), saved("mentor"))
    }

    // Save the identifier before opening WebView without copying stale profile fields.
    suspend fun prepareLogin(uid: String, hasRecords: Boolean): Boolean {
        val requested = uid.trim()
        if (requested.isBlank()) return false
        val saved = context.ds.edit { p ->
            val key = stringPreferencesKey("uid")
            val current = p[key].orEmpty().trim()
            val bound = hasRecords || p[booleanPreferencesKey("loggedIn")] == true ||
                listOf("name", "mentor", "course", "section", "photo").any { !p[stringPreferencesKey(it)].isNullOrBlank() }
            if (current.isEmpty() || !bound) p[key] = requested
        }
        return saved[stringPreferencesKey("uid")].orEmpty().trim().equals(requested, true)
    }
    suspend fun save(p: Profile) = context.ds.edit {
        it[stringPreferencesKey("name")] = p.name; it[stringPreferencesKey("section")] = p.section
        it[stringPreferencesKey("course")] = p.course; it[stringPreferencesKey("mentor")] = p.mentor
        it[stringPreferencesKey("uid")] = p.uid; it[stringPreferencesKey("photo")] = p.photoPath
        it[booleanPreferencesKey("dark")] = p.darkTheme; it[intPreferencesKey("target")] = p.basicTarget
        it[booleanPreferencesKey("cgpaHidden")] = p.cgpaHidden
        it[booleanPreferencesKey("loggedIn")] = p.loggedIn
    }
    suspend fun clear() = context.ds.edit { it.clear() }
}

class Repo(private val db: PortalDb) {
    private val dao = db.dao()
    val summaries = dao.subjectSummaries()
    val subjects = dao.subjects()
    val slots = dao.slots()
    val records = dao.records()
    val assessments = dao.assessments()
    val marksSummaries = dao.marksSummaries()
    val results = dao.results()
    val lastSync = dao.lastSync()
    fun moduleItems(kind: String) = dao.moduleItems(kind)
    val allModuleItems = dao.allModuleItems()

    private suspend fun matchSubject(name: String, code: String): Subject? {
        if (code.isNotBlank()) dao.subjectByCode(code)?.let { return it }
        // Never reassign a different coded course merely because the titles match.
        val candidates = dao.compatibleSubjects(name, code)
        return candidates.singleOrNull() ?: candidates.firstOrNull { it.code.isBlank() }
    }

    private suspend fun matchResult(semester: Int, name: String, code: String): SemesterResult? {
        if (code.isNotBlank()) dao.resultBySemCode(semester, code)?.let { return it }
        return dao.compatibleResults(semester, name, code).singleOrNull()
    }

    suspend fun subjectIdFor(name: String, code: String, source: String): Long {
        val existing = matchSubject(name, code)
        if (existing != null) {
            if (existing.code.isBlank() && code.isNotBlank()) dao.updateSubject(existing.copy(code = code))
            return existing.id
        }
        return dao.upsertSubject(Subject(name = name, code = code, source = source))
    }

    /** Incremental merge in ONE transaction. Portal wins for totals; manual records preserved.
     *  Auto-sync refreshes valid portal baselines. Manual merge never shrinks totals; replace mode sets exact portal totals. */
    suspend fun importParsed(r: ParseResult, replace: Boolean, source: String = "cuims-webview"): Int =
        withContext(Dispatchers.IO) {
            var count = 0
            db.withTransaction {
                for (a in r.attendance) {
                    val existing = matchSubject(a.name, a.code)
                    if (existing == null) {
                        dao.upsertSubject(Subject(name = a.name, code = a.code, baseAttended = a.attended, baseTotal = a.total, source = source))
                    } else {
                        val refresh = replace || (source.startsWith("cuims-") &&
                            existing.source.startsWith("cuims-") && a.total >= 0 && a.attended in 0..a.total)
                        val att = if (refresh) a.attended else maxOf(existing.baseAttended, a.attended)
                        val tot = if (refresh) a.total else maxOf(existing.baseTotal, a.total)
                        dao.updateSubject(existing.copy(
                            name = a.name.ifBlank { existing.name },
                            code = a.code.ifBlank { existing.code },
                            baseAttended = att, baseTotal = tot, source = source,
                            updatedAt = System.currentTimeMillis()))
                    }
                    count++
                }
                for (s in r.slots) {
                    val sid = subjectIdFor(s.subject, s.code, source)
                    dao.upsertSlot(Slot(subjectId = sid, dayOfWeek = s.day, startMin = s.startMin, endMin = s.endMin,
                        room = s.room, teacher = s.teacher, groupName = s.group, type = s.type, source = source))
                    count++
                }
                for (m in r.marks) {
                    val sid = subjectIdFor(m.subject, m.code, source)
                    dao.upsertAssessment(Assessment(subjectId = sid, name = m.exam, marks = m.marks,
                        maxMarks = m.maxMarks, source = source))
                    count++
                }
                for (res in r.results) {
                    val existing = matchResult(res.semester, res.subject, res.code)
                    dao.upsertResult(SemesterResult(
                        id = existing?.id ?: 0, semester = res.semester, subjectName = res.subject,
                        code = res.code.ifBlank { existing?.code.orEmpty() }, grade = res.grade, gradePoint = res.gradePoint,
                        credits = res.credits, source = source))
                    count++
                }
                for (mi in r.moduleItems) {
                    val existing = dao.moduleByKindTitleDate(mi.kind, mi.title, mi.date)
                    dao.upsertModuleItem(ModuleItem(
                        id = existing?.id ?: 0, kind = mi.kind, title = mi.title, body = mi.body,
                        date = mi.date, amount = mi.amount, paid = mi.paid ?: 0.0,
                        status = mi.status, source = source))
                    count++
                }
                if (count > 0) {
                    val sections = AutoSync.steps.filter {
                        it.navigate && it.label !in r.incomplete && AutoSync.sectionCount(it, r) > 0
                    }.joinToString(",") { it.label }
                    dao.insertSyncLog(SyncLog(source = source, detail = ",$sections,", count = count))
                }
            }
            count
        }


    /** Delete previously-imported dashboard garbage subjects; manual rows preserved. */
    suspend fun cleanGarbageSubjects(): Int = withContext(Dispatchers.IO) {
        var removed = 0
        db.withTransaction {
            for (sub in dao.subjectsOnce()) {
                if (CuimsParser.isGarbageSubject(sub.name, sub.code, sub.source)) {
                    dao.deleteSubject(sub); removed++
                }
            }
        }
        removed
    }

    suspend fun clearAll() = withContext(Dispatchers.IO) {
        db.withTransaction { dao.clearSubjects(); dao.clearModules(); dao.clearResults(); dao.clearSync() }
    }

    suspend fun exportJson(): String = withContext(Dispatchers.IO) {
        val root = JSONObject(); root.put("app", "cu-student-portal"); root.put("version", 1)
        root.put("exported_at", System.currentTimeMillis())
        root.put("subjects", JSONArray(dao.subjectsOnce().map { JSONObject().put("name", it.name).put("code", it.code)
            .put("credits", it.credits).put("teacher", it.teacher).put("leaves", it.leaves)
            .put("baseAttended", it.baseAttended).put("baseTotal", it.baseTotal).put("source", it.source) }))
        val subjects = dao.subjectsOnce().associateBy { it.id }
        root.put("slots", JSONArray(dao.slotsOnce().map { JSONObject().put("subject", subjects[it.subjectId]?.name.orEmpty()).put("subjectCode", subjects[it.subjectId]?.code.orEmpty())
            .put("day", it.dayOfWeek).put("startMin", it.startMin).put("endMin", it.endMin).put("room", it.room)
            .put("teacher", it.teacher).put("teacherCode", it.teacherCode).put("group", it.groupName).put("type", it.type) }))
        root.put("assessments", JSONArray(dao.assessmentsOnce().map { JSONObject().put("subject", subjects[it.subjectId]?.name.orEmpty()).put("subjectCode", subjects[it.subjectId]?.code.orEmpty())
            .put("name", it.name).put("marks", it.marks).put("maxMarks", it.maxMarks).put("date", it.date) }))
        root.put("results", JSONArray(dao.resultsOnce().map { JSONObject().put("semester", it.semester)
            .put("subjectName", it.subjectName).put("code", it.code).put("grade", it.grade)
            .put("gradePoint", it.gradePoint).put("credits", it.credits) }))
        root.put("modules", JSONArray(dao.modulesOnce().map { JSONObject().put("kind", it.kind).put("title", it.title)
            .put("body", it.body).put("date", it.date).put("amount", it.amount).put("paid", it.paid).put("status", it.status) }))
        root.toString(2)
    }

    suspend fun importJson(json: String): Int = withContext(Dispatchers.IO) {
        val root = JSONObject(json); var count = 0
        db.withTransaction {
            val subs = root.optJSONArray("subjects") ?: JSONArray()
            for (i in 0 until subs.length()) { val o = subs.getJSONObject(i)
                val name = o.optString("name"); if (name.isBlank()) continue
                val code = o.optString("code")
                val ex = matchSubject(name, code)
                val s = Subject(id = ex?.id ?: 0, name = name, code = code, credits = o.optInt("credits", 3),
                    teacher = o.optString("teacher"), leaves = o.optInt("leaves"),
                    baseAttended = o.optInt("baseAttended"), baseTotal = o.optInt("baseTotal"), source = "import")
                dao.upsertSubject(s); count++ }
            val slots = root.optJSONArray("slots") ?: JSONArray()
            for (i in 0 until slots.length()) { val o = slots.getJSONObject(i)
                val sid = subjectIdFor(o.optString("subject"), o.optString("subjectCode"), "import")
                dao.upsertSlot(Slot(subjectId = sid, dayOfWeek = o.optInt("day", 1), startMin = o.optInt("startMin", 540),
                    endMin = o.optInt("endMin", 590), room = o.optString("room"), teacher = o.optString("teacher"),
                    teacherCode = o.optString("teacherCode"), groupName = o.optString("group"),
                    type = o.optString("type", "Lecture"), source = "import")); count++ }
            val asm = root.optJSONArray("assessments") ?: JSONArray()
            for (i in 0 until asm.length()) { val o = asm.getJSONObject(i)
                val sid = subjectIdFor(o.optString("subject"), o.optString("subjectCode"), "import")
                dao.upsertAssessment(Assessment(subjectId = sid, name = o.optString("name", "Exam"),
                    marks = o.optDouble("marks"), maxMarks = o.optDouble("maxMarks", 100.0),
                    date = o.optString("date"), source = "import")); count++ }
            val res = root.optJSONArray("results") ?: JSONArray()
            for (i in 0 until res.length()) { val o = res.getJSONObject(i)
                val semester = o.optInt("semester", 1)
                val name = o.optString("subjectName")
                val code = o.optString("code")
                val previous = matchResult(semester, name, code)
                dao.upsertResult(SemesterResult(id = previous?.id ?: 0, semester = semester, subjectName = name,
                    code = code.ifBlank { previous?.code.orEmpty() }, grade = o.optString("grade"), gradePoint = o.optDouble("gradePoint"),
                    credits = o.optInt("credits", 3), source = "import")); count++ }
            val mods = root.optJSONArray("modules") ?: JSONArray()
            for (i in 0 until mods.length()) { val o = mods.getJSONObject(i)
                dao.upsertModuleItem(ModuleItem(kind = o.optString("kind", "notices"), title = o.optString("title"),
                    body = o.optString("body"), date = o.optString("date"), amount = o.optDouble("amount"),
                    paid = o.optDouble("paid"), status = o.optString("status"), source = "import")); count++ }
            dao.insertSyncLog(SyncLog(source = "import", detail = "JSON import  records", count = count))
        }
        count
    }
}
