package com.aryan.custudentportal

import com.aryan.custudentportal.domain.*
import org.junit.Assert.*
import org.junit.Test

class PortalImportTest {
    @Test fun mentorIsNeverStudent() {
        assertEquals("", CuimsParser.parseProfile("Mentor Name: Dr Example").name)
        assertEquals("", CuimsParser.parseProfile("Mentor Details\nName: Dr Example").name)
    }

    @Test fun profileCells() {
        val result = CuimsParser.parseExtractorJson("""{"tables":[[["Mentor Name","Dr Example"],["Student Name","Sample Student"],["Programme Name","BSc"],["Section","A"]]]}""")
        assertEquals(ParsedProfile("Sample Student", "BSc", "A", "Dr Example"), result.profile)
    }

    @Test fun reorderedAttendance() {
        val r = CuimsParser.parseExtractorJson("""{"tables":[[["Course Code","Course Name","Lectures Delivered","Absent","Lectures Attended","Attendance %"],["CS101","Algorithms","30","6","24","80%"]]]}""")
        assertEquals(listOf(ParsedAttendance("Algorithms","CS101",24,30,80.0)),r.attendance)
    }

    @Test fun marksColumns() {
        val r = CuimsParser.parseExtractorJson("""{"tables":[[["Subject","Subject Code","Exam Name","Max Marks","Marks Obtained"],["Algorithms","CS101","Quiz 1","20","16.5"],["Algorithms","CS101","Quiz 2","10","8"]]]}""")
        assertEquals(listOf("Quiz 1","Quiz 2"),r.marks.map { it.exam })
        assertEquals(16.5,r.marks.first().marks,0.0)
    }

    @Test fun resultColumns() {
        val r = CuimsParser.parseExtractorJson("""{"tables":[[["Semester","Course Code","Course Title","Grade","Grade Point","Credits"],["4","CS101","Algorithms","A","8","3"]]]}""")
        assertEquals(listOf(ParsedResultRow(4,"Algorithms","CS101","A",8.0,3)),r.results)
    }

    @Test fun noProfileFromAcademicHeaders() {
        val page = CuimsParser.parseExtractorJson("""{"text":"Course Name\tCourse Code\tPresent\tTotal\nPhysics\tPH101\t7\t10","tables":[[["Course Name","Course Code","Present","Total"],["Physics","PH101","7","10"]]]}""")
        assertNull(page.profile)
    }

    @Test fun noUnpublishedOrMenuRowsAsNotices() {
        val page = CuimsParser.parseExtractorJson("""{"page_title":"Notices","text":"Dashboard\nMy Attendance\nInternal Marks\nNo records found\nLoading..."}""")
        assertTrue(page.moduleItems.isEmpty())
    }

    @Test fun contradictoryAttendanceDoesNotOverwriteStoredCounts() {
        val page = CuimsParser.parseExtractorJson("""{"tables":[[["Subject","Present","Total","Attendance %"],["Physics","8","10","30%"]]]}""")
        assertTrue(page.attendance.isEmpty())
    }

    @Test fun weeklyForecastMatchesCalendar() {
        val slots = listOf(1,1,3,5,7)
        for (today in 1..7) for (days in 7..90) {
            val expected = (1..days).sumOf { offset -> slots.count { it == (today + offset - 1) % 7 + 1 } }
            assertEquals(expected, Logic.scheduledClasses(today, days, slots))
        }
        assertEquals(0, Logic.scheduledClasses(1,30,emptyList()))
    }

    @Test fun invalidSlotsAndUnpublishedGrades() {
        assertTrue(CuimsParser.parse("Monday Algorithms 11:00 AM 10:00 AM").slots.isEmpty())
        val page = CuimsParser.parseExtractorJson("""{"tables":[[["Semester","Subject","Credits","Grade","Grade Point"],["2","Physics","3","Pending",""]]]}""")
        assertTrue(page.results.isEmpty())
    }

    @Test fun timetableKeepsCourseCodeRoomAndTeacher() {
        val page = CuimsParser.parseExtractorJson("""{"tables":[[["Day","Course Name","Course Code","Start Time","End Time","Room","Faculty Name","Group","Type"],["Sun","Physics Lab","PH102","12:05 PM","1:00 PM","A-2","Sample Teacher","B","Lab"]]]}""")
        assertEquals(ParsedSlot(7,725,780,"Physics Lab","A-2","Sample Teacher","B","Lab","PH102"),page.slots.single())
    }
}
