package com.aryan.custudentportal

import com.aryan.custudentportal.domain.*
import com.aryan.custudentportal.domain.PortalMenu.Action
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test

class PortalSyncTest {
    private val row = ParsedAttendance("Algorithms","CS101",24,30,80.0)
    private val full = ParsedProfile("Sample Student","BSc","A","Dr Example")

    @Test fun webViewEvaluationFailuresAreNotEmptyPages() = runBlocking {
        for (raw in listOf(null, "null", "undefined", "{}", "42", "\"{}\"", "\"oops\"")) {
            val parsed = CuimsParser.parseWebViewResponse(raw, "TEST001")
            assertTrue(parsed.isEmpty)
            assertNotNull(parsed.problem)
            val report = PortalSync({ parsed }, { Action.UNAVAILABLE }, {}, { error("unexpected write") }).run { _,_ -> }
            assertEquals(12, report.size)
            assertTrue(report.values.all { it == parsed.problem })
        }
    }

    @Test fun webViewErrorsAndUidConflictsSurviveResponseDecoding() {
        fun decoded(json: String) = CuimsParser.parseWebViewResponse(org.json.JSONObject.quote(json), "TEST001")
        assertEquals(LoginDetect.ACCOUNT_MISMATCH, decoded("""{"text":"Student UID: TEST002"}""").problem)
        assertEquals("Sign in again", decoded("""{"error":"login"}""").problem)
        assertEquals("Extraction failed", decoded("""{"error":"origin"}""").problem)
        assertNull(decoded("""{"tables":[]}""").problem)
    }

    @Test fun emptyOrMissingNeverSaves() = runBlocking {
        val report = PortalSync({ ParseResult() }, { if ("attendance" in it) Action.OPENED else Action.UNAVAILABLE }, {},
            { error("No persistence expected") }).run { _,_ -> }
        assertTrue(report["Attendance"]!!.startsWith("No recognized rows"))
        assertEquals("Link unavailable",report["Marks"])
        assertFalse(report.values.any { it.startsWith("Saved") })
    }

    @Test fun delayedPageAndProfileOnlyProgress() = runBlocking {
        var clicked = false
        var attempts = 0
        var polls = 0
        var committed = false
        val report = PortalSync({
            if (!clicked) ParseResult(profile = full)
            else if (++polls < 3) ParseResult()
            else ParseResult(attendance = listOf(row))
        }, { keys ->
            if ("attendance" in keys && ++attempts == 2) { clicked = true; Action.OPENED } else Action.UNAVAILABLE
        }, {}, { r ->
            assertEquals(listOf(row),r.attendance)
            SyncReceipt.persist(r, { committed = true; 1 }, { full })
        }).run { _, state ->
            assertFalse(committed)
            assertFalse(state.startsWith("Saved"))
        }
        assertTrue(committed)
        assertEquals("Saved (1)",report["Attendance"])
        assertEquals("Saved",report["Profile"])
        assertEquals("Link unavailable",report["Result"])
    }

    @Test fun persistenceFailuresAreIndependent() = runBlocking {
        val r = ParseResult(profile = full, attendance = listOf(row))
        for (count in listOf(-1,0,1)) {
            val report = SyncReceipt.persist(r, { if (count < 0) error("rollback") else count }, { error("write") })
            assertEquals(count == 1, report["Attendance"]!!.startsWith("Saved"))
            assertEquals("Save failed", report["Profile"])
        }
    }

    @Test fun expiredSessionStopsNavigation() = runBlocking {
        val r = CuimsParser.parseExtractorJson("""{"error":"login"}""")
        val report = PortalSync({ r }, { error("navigation") }, {}, { error("write") }).run { _,_ -> }
        assertEquals(12,report.size)
        assertTrue(report.values.all { it == "Sign in again" })
        assertFalse(LoginDetect.isLoggedIn(LoginDetect.Signals(false,"https://students.cuchd.in/dashboard","Session expired Dashboard")))
    }

    @Test fun estimatedAttendanceAndMentorAloneAreNotSuccess() = runBlocking {
        val page = CuimsParser.parse("Mentor Name: Dr Example\nAlgorithms 26CAT-611 82%")
        assertTrue(page.attendance.single().estimated)
        val report = PortalSync({ page }, { Action.UNAVAILABLE }, {}, { r ->
            SyncReceipt.persist(r, { error("unexpected rows") }, { r.profile!! })
        }).run { _,_ -> }
        assertEquals("Incomplete profile",report["Profile"])
        assertEquals("No valid rows. Check portal values",report["Attendance"])
    }

    @Test fun mixedValidityCannotProduceCompleteSuccess() = runBlocking {
        val page = CuimsParser.parseExtractorJson("""{"tables":[[["Subject","Present","Total","Attendance %"],["Physics","8","10","80%"],["Biology","8","10","20%"]]]}""")
        val report = PortalSync({ page }, { Action.UNAVAILABLE }, {}, { r ->
            assertEquals("Physics",r.attendance.single().name)
            assertTrue("Attendance" in r.incomplete)
            SyncReceipt.persist(r,{ 1 },{ error("unexpected profile") })
        }).run { _,_ -> }
        assertTrue(report.getValue("Attendance").startsWith("Partial"))
    }

    @Test fun accountChangeAbortsAllPendingWrites() = runBlocking {
        var page = 0
        val report = PortalSync({
            if (++page == 1) ParseResult(profile = full)
            else CuimsParser.parseExtractorJson("""{"tables":[[["Student UID","TEST002"]]]}""", "TEST001")
        }, { error("unexpected navigation") }, {}, { error("mixed profile must never persist") }).run { _,_ -> }
        assertEquals(mapOf("Account" to LoginDetect.ACCOUNT_MISMATCH),report)
    }

    @Test fun checksOnlyExplicitStudentIdentifiers() {
        assertTrue(LoginDetect.conflicts("Student UID: TEST002","TEST001"))
        assertTrue(LoginDetect.conflicts("UID\nTEST002","TEST001"))
        assertFalse(LoginDetect.conflicts("Mentor UID: TEST002\nUID: test001","TEST001"))
        assertFalse(LoginDetect.conflicts("Enter UID\nPassword","TEST001"))
        assertFalse(LoginDetect.isLoggedIn(LoginDetect.Signals(false,"https://students.cuchd.in/login","Attendance Important Links")))
    }
}
