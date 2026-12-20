package com.aryan.custudentportal

import com.aryan.custudentportal.domain.*
import org.junit.Assert.*
import org.junit.Test

class SyncRegressionTest {
    private val origin = "https://students.cuchd.in/"
    @Test fun uidOverridesPublicLinks() {
        assertFalse(LoginDetect.isLoggedIn(LoginDetect.Signals(false, origin, "Enter UserID  Important Links CU LMS", true)))
    }
    @Test fun loadingAfterPasswordIsNotSuccess() {
        assertFalse(LoginDetect.isLoggedIn(LoginDetect.Signals(false, origin, "Loading...", true)))
    }
    @Test fun unrelatedOriginsCannotStartSync() {
        for (url in listOf("https://students.cuchd.in.example.org/", "https://example.org/?cuchd.in",
            "http://uims.cuchd.in", "https://uims.cuchd.in:8443", "https://uims.cuchd.in@example.org/")) {
            assertFalse(LoginDetect.isLoggedIn(LoginDetect.Signals(false, url, "Dashboard")))
        }
    }
    @Test fun dashboardWhitespace() {
        assertTrue(LoginDetect.isLoggedIn(LoginDetect.Signals(false, origin, "Important\nLinks")))
    }
    @Test fun invalidClockTimes() {
        for (time in listOf("13:10 PM", "24:00", "8:61", "00:30 AM")) assertNull(Logic.parseTime(time))
    }
    @Test fun selectsOnlyRequestedSection() {
        val all = ParseResult(profile = ParsedProfile("Student"),
            attendance = listOf(ParsedAttendance("Algebra", "MA-101", 8, 10, 80.0)),
            slots = listOf(ParsedSlot(2, 600, 660, "Algebra", "", "", "", "")),
            marks = listOf(ParsedMark("Algebra", "MA-101", "Quiz", 8.0, 10.0)),
            results = listOf(ParsedResultRow(1, "Algebra", "MA-101", "A", 9.0, 3)),
            moduleItems = AutoSync.moduleKinds.values.map { ParsedModuleItem(it, "Sample") })
        for (step in AutoSync.steps) {
            val part = AutoSync.onlySection(step, all)
            assertEquals(1, AutoSync.sectionCount(step, part))
            assertEquals(1, AutoSync.steps.sumOf { AutoSync.sectionCount(it, part) })
        }
    }
    @Test fun portableBackupRoundTrip() {
        val sample = """{"app":"cu-student-portal","version":1,"subjects":["Sample"]}"""
        val key = "sample backup phrase"
        val sealedData = BackupEnvelope.seal(sample, key)
        assertFalse(sealedData.contains("Sample"))
        assertEquals(sample, BackupEnvelope.open(sealedData, key))
        assertEquals(sample, BackupEnvelope.open(sample, ""))
        assertTrue(runCatching { BackupEnvelope.open(sealedData, "wrong passphrase") }.isFailure)
    }
}
