package com.aryan.custudentportal

import android.app.Application
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.*
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.flow.first
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class RoomSyncTest {
    @Test fun actualOfflineBrowserResponsesReachEveryStoredSection() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val db = Room.inMemoryDatabaseBuilder(app, PortalDb::class.java).build()
        try {
            runBlocking {
                val repo = Repo(db)
                val prefs = Prefs(app)
                prefs.save(Profile(uid = "TEST001"))
                val captures = org.json.JSONObject(requireNotNull(RoomSyncTest::class.java.getResourceAsStream("/browser-responses.json"))
                    .bufferedReader().use { it.readText() })
                var current: AutoSync.Step? = null
                val report = PortalSync(extract = {
                    val raw = current?.let { captures.getString(it.label) }
                        ?: org.json.JSONObject.quote("""{"tables":[[["Mentor Name","Dr Example"]]]}""")
                    CuimsParser.parseWebViewResponse(raw, "TEST001")
                }, navigate = { keys ->
                    val target = AutoSync.steps.firstOrNull { it.keywords == keys } ?: AutoSync.steps.first()
                    current = target
                    PortalMenu.Action.OPENED
                }, pause = {}, persist = { parsed ->
                    SyncReceipt.persist(parsed, { repo.importParsed(parsed, false, "cuims-autosync") },
                        { prefs.mergePortalProfile(parsed.profile) })
                }).run { _, _ -> }
                assertEquals("Saved", report["Profile"])
                assertEquals("Saved (2)", report["Marks"])
                for (section in AutoSync.steps.filter { it.navigate && it.label != "Marks" })
                    assertEquals(section.label, "Saved (1)", report[section.label])

                val profile = prefs.profile.first()
                assertTrue(profile.loggedIn)
                assertEquals("Sample Student", profile.name)
                assertEquals("Dr Example", profile.mentor)
                assertEquals("BSc", profile.course)
                assertEquals("A", profile.section)
                assertEquals(8, repo.summaries.first().single().attended)
                assertEquals(10, repo.summaries.first().single().total)
                assertEquals(540, db.dao().slotsOnce().single().startMin)
                assertEquals(listOf(7.0,9.0), repo.assessments.first().map { it.marks }.sorted())
                assertEquals("A", repo.results.first().single().grade)
                val modules = repo.allModuleItems.first()
                assertEquals(AutoSync.moduleKinds.values.toSet(), modules.map { it.kind }.toSet())
                assertEquals(1200.0, modules.single { it.kind == "fees" }.amount, 0.0)
                assertEquals("2026-12-28", modules.single { it.kind == "datesheet" }.date)
                assertEquals("Approved", modules.single { it.kind == "leaves" }.status)
                assertEquals("Payment status unavailable", modules.single { it.kind == "fees" }.status)
                for (step in AutoSync.steps.filter { it.navigate })
                    assertNotNull(step.label, db.dao().lastSectionSync(step.label).first())
            }
        } finally { db.close() }
    }

    @Test fun repeatedImportsPreserveLinkedRecordsAndRefreshCorrections() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val db = Room.inMemoryDatabaseBuilder(context, PortalDb::class.java).build()
        try {
            runBlocking {
                val repo = Repo(db)
                val dao = db.dao()
                val slots = listOf("Algebra", "Physics").mapIndexed { i, name ->
                    ParsedSlot(1, 540 + i * 60, 600 + i * 60, name, "A", "", "", "Lecture")
                }
                val source = "cuims-autosync"
                repeat(2) { repo.importParsed(ParseResult(slots = slots), false, source) }
                assertEquals(2, dao.subjectCount())
                assertEquals(2, dao.slotsOnce().size)
                val subject = dao.subjectByName("Algebra")!!
                dao.upsertSubject(subject.copy(credits = 4))
                for (count in listOf(10, 8)) {
                    val row = ParsedAttendance("Algebra", "MA-101", count, 12, null)
                    repo.importParsed(ParseResult(attendance = listOf(row)), false, source)
                }
                assertEquals(8, dao.subjectByCode("MA-101")!!.baseAttended)
                assertEquals(2, dao.slotsOnce().size)
            }
        } finally { db.close() }
    }

    @Test fun dashboardToStoredFieldsAndIndependentTimestamps() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val db = Room.inMemoryDatabaseBuilder(context, PortalDb::class.java).build()
        try {
            runBlocking {
                val repo = Repo(db)
                val prefs = Prefs(context)
                prefs.save(Profile(name = "Dr Example", mentor = "Dr Example", course = "Course Code", uid = "sample"))
                val profile = ParsedProfile("Sample Student","BSc","A","Dr Example")
                val student = prefs.mergePortalProfile(profile)
                assertEquals(profile, student)
                assertEquals("sample",prefs.profile.first().uid)
                assertEquals("Sample Student",prefs.mergePortalProfile(profile.copy(name = "Other")).name)
                val dao = db.dao()
                repo.importParsed(ParseResult(profile = profile),false,"cuims-autosync")
                assertNull(dao.lastSync().first())
                val pages = listOf(
                    """{"tables":[[["Course Name","Course Code","Present","Total"],["Algorithms","CS101","8","10"]]]}""",
                    """{"tables":[[["Course Name","Course Code","Exam","Obtained","Max Marks"],["Algorithms","CS101","Quiz 1","9","10"],["Algorithms","CS101","Quiz 2","7","10"]]]}""",
                    """{"tables":[[["Semester","Course Code","Course Title","Grade","Grade Point","Credits"],["4","CS101","Algorithms","A","8","3"]]]}"""
                ).map { CuimsParser.parseExtractorJson(it) }
                val merged = AutoSync.merge(pages.mapIndexed { i, page ->
                    AutoSync.onlySection(AutoSync.steps.first { it.label == listOf("Attendance","Marks","Result")[i] }, page)
                }, emptyList())
                repeat(2) {
                    val receipt = SyncReceipt.persist(merged, { repo.importParsed(merged,false,"cuims-autosync") }, { error("profile") })
                    assertEquals("Saved (2)",receipt["Marks"])
                    assertEquals("Saved (1)",receipt["Attendance"])
                    assertEquals("Saved (1)",receipt["Result"])
                }
                assertEquals(8,repo.summaries.first().single().attended)
                assertEquals(2,repo.marksSummaries.first().single().exams)
                assertEquals(4,repo.results.first().single().semester)
                assertNull(dao.lastSectionSync("Timetable").first())
                val attendance = dao.lastSectionSync("Attendance").first()!!
                repo.importParsed(ParseResult(marks = merged.marks),false,"cuims-autosync")
                assertEquals(attendance.id,dao.lastSectionSync("Attendance").first()!!.id)
                assertTrue(dao.lastSectionSync("Marks").first()!!.id > attendance.id)
            }
        } finally { db.close() }
    }

    @Test fun sameTitleDifferentCodesStaySeparate() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val db = Room.inMemoryDatabaseBuilder(app, PortalDb::class.java).build()
        try {
            runBlocking {
                val repo = Repo(db)
                val codes = listOf("CS101", "CS102")
                val data = ParseResult(
                    attendance = codes.mapIndexed { i, code -> ParsedAttendance("Algorithms",code,6+i,10,null) },
                    slots = codes.mapIndexed { i, code -> ParsedSlot(i + 1,540,590,"Algorithms","A","","","Lecture",code) },
                    marks = codes.map { ParsedMark("Algorithms",it,"Quiz",8.0,10.0) },
                    results = codes.mapIndexed { i, code -> ParsedResultRow(2,"Algorithms",code,"A",8.0,3+i) }
                )
                repeat(2) { repo.importParsed(AutoSync.merge(listOf(data),emptyList()),false,"cuims-autosync") }
                assertEquals(mapOf("CS101" to 6,"CS102" to 7),repo.summaries.first().associate { it.code to it.attended })
                assertEquals(codes,repo.marksSummaries.first().filter { it.exams == 1 }.map { it.code }.sorted())
                assertEquals(codes,repo.results.first().map { it.code }.sorted())
                val before = repo.lastSync.first()
                assertNotNull(before)
                val backup = repo.exportJson()
                repo.clearAll()
                repeat(2) { repo.importJson(backup) }
                val subjects = repo.subjects.first().associateBy { it.id }
                assertEquals(codes,repo.slots.first().sortedBy { it.dayOfWeek }.map { subjects[it.subjectId]?.code })
                assertEquals(codes,repo.marksSummaries.first().filter { it.exams == 1 }.map { it.code }.sorted())
                assertEquals(codes,repo.results.first().map { it.code }.sorted())
            }
        } finally { db.close() }
    }

    @Test fun logoutCannotReassignSavedRecordsToAnotherUid() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        runBlocking {
            val prefs = Prefs(app)
            prefs.clear()
            assertFalse(prefs.prepareLogin("  ",false))
            assertTrue(prefs.prepareLogin(" TEST001 ",false))
            assertEquals("TEST001",prefs.profile.first().uid)
            assertFalse(prefs.profile.first().loggedIn)
            assertTrue(prefs.prepareLogin("TEST002",false))
            assertFalse(prefs.prepareLogin("TEST003",true))
            prefs.mergePortalProfile(ParsedProfile(name = "Sample Student"))
            prefs.save(prefs.profile.first().copy(loggedIn = false))
            assertFalse(prefs.prepareLogin("TEST003",false))
            assertTrue(prefs.prepareLogin("test002",true))
            assertEquals("TEST002",prefs.profile.first().uid)
            assertEquals("Sample Student",prefs.profile.first().name)
        }
    }
}
