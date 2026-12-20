package com.aryan.custudentportal

import android.app.Application
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.*
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class RoomSyncTest {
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
}
