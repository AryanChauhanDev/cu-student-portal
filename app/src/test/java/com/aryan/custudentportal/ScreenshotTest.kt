package com.aryan.custudentportal

import android.app.Application
import android.graphics.Bitmap
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.aryan.custudentportal.ui.*
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.*
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Compose preview renders (Robolectric, no emulator/KVM in CI sandbox).
 * These render the real screen composables with generic sample fixture data (test-only; app has no demo mode).
 * Writes to build/screenshots unless the refresh script provides CU_SHOTS.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], qualifiers = "w411dp-h891dp")
class ScreenshotTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private fun vm(): AppViewModel =
        AppViewModel(ApplicationProvider.getApplicationContext<Application>())

    private fun shot(name: String, content: @Composable () -> Unit) {
        compose.mainClock.autoAdvance = false
        compose.setContent {
            CuTheme(dark = true) {
                androidx.compose.material3.Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background, contentColor = MaterialTheme.colorScheme.onBackground) { content() }
            }
        }
        compose.mainClock.advanceTimeBy(2500)
        Thread.sleep(600)
        compose.mainClock.advanceTimeBy(1000)
        org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
        compose.mainClock.autoAdvance = true
        val view = compose.activity.window.decorView
        org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
        check(view.width == 411 && view.height == 891) { "Unexpected gallery size for $name" }
        val bmp = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(android.graphics.Canvas(bmp))
        val dir = File(System.getenv("CU_SHOTS") ?: "build/screenshots").apply { mkdirs() }
        File(dir, "$name.png").outputStream().use { check(bmp.compress(Bitmap.CompressFormat.PNG, 100, it)) }
        println("SHOT $name ${bmp.width}x${bmp.height}")
    }


    /** Test-only sample fixture for screenshots. Not part of the app. */
    private fun seedFixture() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val dao = PortalDb.get(app).dao()
        runBlocking {
            // Each render uses a test-only Robolectric database. Reset shared fixture rows.
            dao.clearSubjects()
            dao.clearResults()
            dao.clearModules()
            dao.clearSync()
            val subjects = listOf(
                Triple("Data Structures", "CSE-201", 34 to 42), Triple("Operating Systems", "CSE-301", 28 to 36),
                Triple("Database Systems Lab", "CSE-302", 19 to 24), Triple("Computer Networks", "CSE-401", 31 to 40),
                Triple("Soft Skills", "DCPD-101", 27 to 30), Triple("Machine Learning", "CSE-501", 22 to 30))
            val ids = subjects.map { (n, c, t) ->
                dao.upsertSubject(Subject(name = n, code = c, credits = 3, baseAttended = t.first, baseTotal = t.second, source = "sample"))
            }
            // Offset from today so the selected day always contains a non-overlapping schedule.
            val today = java.time.LocalDate.now()
            val slotData = listOf(
                Triple(0, 0, 540), Triple(1, 0, 600), Triple(2, 0, 690), Triple(3, 0, 840),
                Triple(4, 1, 600), Triple(5, 2, 720), Triple(0, 3, 540), Triple(1, 4, 660))
            for ((idx, offset, start) in slotData) dao.upsertSlot(Slot(
                subjectId = ids[idx], dayOfWeek = today.plusDays(offset.toLong()).dayOfWeek.value,
                startMin = start, endMin = start + 50, room = "Block-A-10$idx", teacher = "Sample Faculty",
                teacherCode = "E100$idx", groupName = "GP-A", type = if (idx == 2) "Practical" else "Lecture", source = "sample"))
            ids.forEachIndexed { i, id ->
                dao.upsertAssessment(Assessment(subjectId = id, name = "MST-1", marks = 14.0 + i, maxMarks = 20.0, date = "2026-09-10", source = "sample"))
                dao.upsertAssessment(Assessment(subjectId = id, name = "Quiz 1", marks = 7.0 + (i % 3), maxMarks = 10.0, date = "2026-09-20", source = "sample"))
            }
            subjects.forEachIndexed { i, (name, code, _) ->
                dao.upsertResult(SemesterResult(semester = 1, subjectName = name, code = code,
                    grade = if (i % 2 == 0) "A+" else "A", gradePoint = if (i % 2 == 0) 9.0 else 8.0, source = "sample"))
            }
            Prefs(app).save(Profile(name = "Student", course = "B.Tech (Sample)",
                section = "CSE-A", mentor = "Sample Mentor", loggedIn = true))
        }
    }

    @Test fun importedBrowserRecordsAppearOnAppScreens() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val v = vm()
        val captures = org.json.JSONObject(requireNotNull(javaClass.getResourceAsStream("/browser-responses.json"))
            .bufferedReader().use { it.readText() })
        val parsed = AutoSync.merge(AutoSync.steps.map { step ->
            AutoSync.onlySection(step, CuimsParser.parseWebViewResponse(captures.getString(step.label), "TEST001"))
        }, emptyList())
        runBlocking {
            val dao = PortalDb.get(app).dao()
            dao.clearSubjects()
            dao.clearResults()
            dao.clearModules()
            dao.clearSync()
            Prefs(app).save(Profile(uid = "TEST001"))
            check(v.repo.importParsed(parsed, false, "cuims-autosync") == 12)
            Prefs(app).mergePortalProfile(parsed.profile)
        }

        val screen = mutableStateOf("home")
        // Marks includes animated UI; advance animations explicitly rather than waiting for perpetual idleness.
        compose.mainClock.autoAdvance = false
        compose.setContent {
            CuTheme(dark = true) {
                androidx.compose.material3.Surface(Modifier.fillMaxSize()) {
                    when (screen.value) {
                        "home" -> HomeScreen(v) {}
                        "timetable" -> TimetableScreen(v) {}
                        "marks" -> MarksScreen(v) {}
                        "result" -> ResultScreen(v) {}
                        else -> ModuleScreen(v, screen.value) {}
                    }
                }
            }
        }
        fun awaitText(text: String) {
            compose.waitUntil(10_000) {
                compose.mainClock.advanceTimeBy(200)
                org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
                compose.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty()
            }
        }
        fun show(page: String) { compose.runOnUiThread { screen.value = page } }

        awaitText("Sample Student")
        awaitText("Section: A")
        awaitText("BSc")
        awaitText("Dr Example")
        awaitText("Algorithms")
        awaitText("8/10")
        show("timetable")
        awaitText("Mon")
        compose.onNodeWithText("Mon").performClick()
        awaitText("Algorithms")
        awaitText("9:00 AM")
        show("marks")
        awaitText("2 exams")
        awaitText("Unit 1")
        show("result")
        awaitText("Sem 4")
        awaitText("Algorithms")
        for ((kind, title) in listOf("datesheet" to "Algorithms", "notices" to "Sample holiday",
            "messages" to "Sample update", "fees" to "Tuition", "leaves" to "Medical", "hostel" to "Sample Hostel")) {
            show(kind)
            awaitText(title)
        }
    }

    @Test fun login() { val v = vm(); shot("login") { LoginScreen(v) {} } }

    @Test fun home() {
        val v = vm(); seedFixture()
        shot("home") { HomeScreen(v) {} }
    }

    @Test fun timetable() {
        val v = vm(); seedFixture()
        shot("timetable") { TimetableScreen(v) {} }
    }

    @Test fun marks() {
        val v = vm(); seedFixture()
        shot("marks") { MarksScreen(v) {} }
    }

    @Test fun lock() {
        shot("lock") { LockScreen(pinLength = 4, failedAttempts = 0, error = null,
            biometricAvailable = false, onBiometric = {}) {} }
    }

    @Test fun result() {
        val v = vm(); seedFixture()
        shot("result") { ResultScreen(v) {} }
    }
}
