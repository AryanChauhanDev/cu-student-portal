package com.aryan.custudentportal.data

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.sqlite.db.SupportSQLiteDatabase

@Database(
    entities = [Subject::class, Slot::class, AttendanceRecord::class, Assessment::class,
        SemesterResult::class, ModuleItem::class, SyncLog::class],
    version = 2, exportSchema = true
)
abstract class PortalDb : RoomDatabase() {
    abstract fun dao(): PortalDao

    companion object {
        @Volatile private var instance: PortalDb? = null
        fun get(context: Context): PortalDb = instance ?: synchronized(this) {
            instance ?: Room.databaseBuilder(context.applicationContext, PortalDb::class.java, "cu_portal.db")
                .addMigrations(object : androidx.room.migration.Migration(1, 2) {
                    override fun migrate(db: SupportSQLiteDatabase) {
                        // Blank codes are normal for timetable-only subjects.
                        db.execSQL("DROP INDEX IF EXISTS index_subjects_code")
                        db.execSQL("CREATE INDEX index_subjects_code ON subjects(code)")
                    }
                })
                .setJournalMode(JournalMode.WRITE_AHEAD_LOGGING)
                .addCallback(object : Callback() {
                    override fun onOpen(db: SupportSQLiteDatabase) {
                        db.execSQL("PRAGMA foreign_keys=ON")
                        db.execSQL("PRAGMA synchronous=NORMAL")
                    }
                })
                // No destructive fallback: future schema changes ship explicit migrations.
                .build().also { instance = it }
        }
    }
}
