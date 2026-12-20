package com.aryan.custudentportal.data

import androidx.room.*

@Entity(tableName = "subjects", indices = [Index("code")])
data class Subject(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val name: String,
    val code: String = "",
    val credits: Int = 3,
    val teacher: String = "",
    val leaves: Int = 0,
    val targetOverride: Int? = null,
    val baseAttended: Int = 0,
    val baseTotal: Int = 0,
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

@Entity(
    tableName = "slots",
    foreignKeys = [ForeignKey(Subject::class, ["id"], ["subjectId"], onDelete = ForeignKey.CASCADE)],
    indices = [Index("subjectId"), Index("dayOfWeek"), Index(value = ["dayOfWeek", "startMin", "subjectId"], unique = true)]
)
data class Slot(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val subjectId: Long,
    val dayOfWeek: Int, // 1=Mon .. 7=Sun
    val startMin: Int,
    val endMin: Int,
    val room: String = "",
    val teacher: String = "",
    val teacherCode: String = "",
    val groupName: String = "",
    val type: String = "Lecture",
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

@Entity(
    tableName = "attendance_records",
    foreignKeys = [ForeignKey(Subject::class, ["id"], ["subjectId"], onDelete = ForeignKey.CASCADE)],
    indices = [Index("subjectId"), Index("date"), Index(value = ["subjectId", "date"], unique = true)]
)
data class AttendanceRecord(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val subjectId: Long,
    val date: String, // ISO yyyy-MM-dd
    val status: String, // P, A, C
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

@Entity(
    tableName = "assessments",
    foreignKeys = [ForeignKey(Subject::class, ["id"], ["subjectId"], onDelete = ForeignKey.CASCADE)],
    indices = [Index("subjectId"), Index(value = ["subjectId", "name", "date"], unique = true)]
)
data class Assessment(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val subjectId: Long,
    val name: String,
    val marks: Double,
    val maxMarks: Double,
    val date: String = "",
    val type: String = "Exam",
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

@Entity(tableName = "semester_results", indices = [Index("semester")])
data class SemesterResult(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val semester: Int,
    val subjectName: String,
    val code: String = "",
    val grade: String = "",
    val gradePoint: Double = 0.0,
    val credits: Int = 3,
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

/** Generic local module rows: messages, notices, leaves, fees, datesheet, hostel. */
@Entity(tableName = "module_items", indices = [Index("kind"), Index("date")])
data class ModuleItem(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val kind: String,
    val title: String,
    val body: String = "",
    val date: String = "",
    val amount: Double = 0.0,
    val paid: Double = 0.0,
    val status: String = "",
    val extra: String = "",
    val source: String = "manual",
    val updatedAt: Long = System.currentTimeMillis()
)

@Entity(tableName = "sync_log", indices = [Index("at")])
data class SyncLog(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val at: Long = System.currentTimeMillis(),
    val source: String,
    val detail: String,
    val count: Int = 0
)

/** SQL-computed per-subject aggregate: base totals + marked records. */
data class SubjectSummary(
    val id: Long, val name: String, val code: String, val credits: Int,
    val teacher: String, val leaves: Int, val targetOverride: Int?,
    val attended: Int, val total: Int, val source: String, val updatedAt: Long
) {
    val percent: Double get() = if (total == 0) 0.0 else attended * 100.0 / total
}

data class MarksSummary(
    val subjectId: Long, val name: String, val code: String,
    val exams: Int, val marks: Double, val maxMarks: Double
) {
    val percent: Double get() = if (maxMarks == 0.0) 0.0 else marks * 100.0 / maxMarks
}
