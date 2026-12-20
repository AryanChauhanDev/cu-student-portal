package com.aryan.custudentportal.data

import android.content.Context
import androidx.datastore.preferences.core.*
import androidx.datastore.preferences.preferencesDataStore
import androidx.room.withTransaction
import com.aryan.custudentportal.domain.CuimsParser
import com.aryan.custudentportal.domain.ParseResult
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
    suspend fun markPortalLogin() = context.ds.edit { it[booleanPreferencesKey("loggedIn")] = true }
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

    suspend fun subjectIdFor(name: String, code: String, source: String): Long {
        val existing = (if (code.isNotBlank()) dao.subjectByCode(code) else null) ?: dao.subjectByName(name)
        if (existing != null) return existing.id
        return dao.upsertSubject(Subject(name = name, code = code, source = source))
    }

    /** Incremental merge in ONE transaction. Portal wins for totals; manual records preserved.
     *  Auto-sync refreshes valid portal baselines. Manual merge never shrinks totals; replace mode sets exact portal totals. */
    suspend fun importParsed(r: ParseResult, replace: Boolean, source: String = "cuims-webview"): Int =
        withContext(Dispatchers.IO) {
            var count = 0
            db.withTransaction {
                for (a in r.attendance) {
                    val existing = (if (a.code.isNotBlank()) dao.subjectByCode(a.code) else null) ?: dao.subjectByName(a.name)
                    if (existing == null) {
                        dao.upsertSubject(Subject(name = a.name, code = a.code, baseAttended = a.attended, baseTotal = a.total, source = source))
                    } else {
                        val refresh = replace || (source == "cuims-autosync" &&
                            existing.source.startsWith("cuims-") && a.total > 0 && a.attended in 0..a.total)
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
                    val sid = subjectIdFor(s.subject, "", source)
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
                    val existing = (if (res.code.isNotBlank()) dao.resultBySemCode(res.semester, res.code) else null)
                        ?: dao.resultBySemName(res.semester, res.subject)
                    dao.upsertResult(SemesterResult(
                        id = existing?.id ?: 0, semester = res.semester, subjectName = res.subject,
                        code = res.code, grade = res.grade, gradePoint = res.gradePoint,
                        credits = res.credits, source = source))
                    count++
                }
                for (mi in r.moduleItems) {
                    val existing = dao.moduleByKindTitleDate(mi.kind, mi.title, mi.date)
                    dao.upsertModuleItem(ModuleItem(
                        id = existing?.id ?: 0, kind = mi.kind, title = mi.title, body = mi.body,
                        date = mi.date, amount = mi.amount, source = source))
                    count++
                }
                dao.insertSyncLog(SyncLog(source = source, detail = "Imported $count records", count = count))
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
        val subjName = dao.subjectsOnce().associate { it.id to it.name }
        root.put("slots", JSONArray(dao.slotsOnce().map { JSONObject().put("subject", subjName[it.subjectId] ?: "")
            .put("day", it.dayOfWeek).put("startMin", it.startMin).put("endMin", it.endMin).put("room", it.room)
            .put("teacher", it.teacher).put("teacherCode", it.teacherCode).put("group", it.groupName).put("type", it.type) }))
        root.put("assessments", JSONArray(dao.assessmentsOnce().map { JSONObject().put("subject", subjName[it.subjectId] ?: "")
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
                val ex = (if (code.isNotBlank()) dao.subjectByCode(code) else null) ?: dao.subjectByName(name)
                val s = Subject(id = ex?.id ?: 0, name = name, code = code, credits = o.optInt("credits", 3),
                    teacher = o.optString("teacher"), leaves = o.optInt("leaves"),
                    baseAttended = o.optInt("baseAttended"), baseTotal = o.optInt("baseTotal"), source = "import")
                dao.upsertSubject(s); count++ }
            val slots = root.optJSONArray("slots") ?: JSONArray()
            for (i in 0 until slots.length()) { val o = slots.getJSONObject(i)
                val sid = subjectIdFor(o.optString("subject"), "", "import")
                dao.upsertSlot(Slot(subjectId = sid, dayOfWeek = o.optInt("day", 1), startMin = o.optInt("startMin", 540),
                    endMin = o.optInt("endMin", 590), room = o.optString("room"), teacher = o.optString("teacher"),
                    teacherCode = o.optString("teacherCode"), groupName = o.optString("group"),
                    type = o.optString("type", "Lecture"), source = "import")); count++ }
            val asm = root.optJSONArray("assessments") ?: JSONArray()
            for (i in 0 until asm.length()) { val o = asm.getJSONObject(i)
                val sid = subjectIdFor(o.optString("subject"), "", "import")
                dao.upsertAssessment(Assessment(subjectId = sid, name = o.optString("name", "Exam"),
                    marks = o.optDouble("marks"), maxMarks = o.optDouble("maxMarks", 100.0),
                    date = o.optString("date"), source = "import")); count++ }
            val res = root.optJSONArray("results") ?: JSONArray()
            for (i in 0 until res.length()) { val o = res.getJSONObject(i)
                dao.upsertResult(SemesterResult(semester = o.optInt("semester", 1), subjectName = o.optString("subjectName"),
                    code = o.optString("code"), grade = o.optString("grade"), gradePoint = o.optDouble("gradePoint"),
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
