package com.aryan.custudentportal.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.ParseResult
import com.aryan.custudentportal.security.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch

class AppViewModel(app: Application) : AndroidViewModel(app) {
    private val db = PortalDb.get(app)
    val repo = Repo(db)
    private val prefs = Prefs(app)
    private val secPrefs = SecurityPrefs(app)
    private val appContext = app.applicationContext
    private val dao = db.dao()

    private fun <T> Flow<T>.state(initial: T): StateFlow<T> =
        distinctUntilChanged().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), initial)

    val profile = prefs.profile.state(Profile())
    /** null while loading — UI shows splash, never data, until security state is known. */
    val security: StateFlow<SecurityState?> =
        secPrefs.state.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)
    val summaries = repo.summaries.state(emptyList())
    val slots = repo.slots.state(emptyList())
    val records = repo.records.state(emptyList())
    val assessments = repo.assessments.state(emptyList())
    val marksSummaries = repo.marksSummaries.state(emptyList())
    val results = repo.results.state(emptyList())
    val lastAttendance = dao.lastSectionSync("Attendance").state(null)
    val lastTimetable = dao.lastSectionSync("Timetable").state(null)
    val lastMarks = dao.lastSectionSync("Marks").state(null)

    suspend fun saveAutoSync(r: ParseResult, replace: Boolean): Map<String, String> {
        val receipt = com.aryan.custudentportal.domain.SyncReceipt.persist(r,
            { repo.importParsed(r, replace, "cuims-autosync") },
            { prefs.mergePortalProfile(r.profile) })
        if (r.profile == null && receipt.values.any { it.startsWith("Saved") }) prefs.mergePortalProfile(null)
        return receipt
    }
    val modules = repo.allModuleItems.state(emptyList())

    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message
    fun toast(m: String) { _message.value = m }
    fun clearToast() { _message.value = null }

    init {
        // v1.5 cleanup: purane dashboard-garbage subjects hatao, manual bache rahenge.
        viewModelScope.launch { repo.cleanGarbageSubjects() }
    }

    fun startLogin(uid: String, openPortal: () -> Unit) = viewModelScope.launch {
        if (!prefs.prepareLogin(uid, dao.lastSync().first() != null || dao.subjectCount() > 0)) {
            toast("Use the UID linked to your saved data. No account data was changed.")
            return@launch
        }
        profile.first { it.uid.trim().equals(uid.trim(), true) }
        openPortal()
    }
    fun saveProfile(p: Profile) = viewModelScope.launch { prefs.save(p) }


    fun clearAll() = viewModelScope.launch {
        repo.clearAll()
        toast("Academic records cleared")
    }

    fun importParsed(r: ParseResult, replace: Boolean, source: String, onDone: (Int) -> Unit = {}) =
        viewModelScope.launch {
            val affected = com.aryan.custudentportal.domain.AutoSync.steps.filter {
                it.navigate && com.aryan.custudentportal.domain.AutoSync.sectionCount(it, r) > 0
            }.map { it.label }.toSet()
            val safe = r.copy(attendance = r.attendance.filterNot { it.estimated },
                incomplete = r.incomplete + (if (r.captureLimited) affected else emptySet()) +
                    (if (r.attendance.any { it.estimated }) setOf("Attendance") else emptySet()))
            var count = 0
            val receipt = com.aryan.custudentportal.domain.SyncReceipt.persist(safe,
                { repo.importParsed(safe, replace, source).also { count = it } },
                { prefs.mergePortalProfile(safe.profile) })
            if (safe.profile == null && receipt.values.any { it.startsWith("Saved") }) prefs.mergePortalProfile(null)
            val states = receipt.map { (section, status) ->
                "$section: " + if (section in safe.incomplete && status.startsWith("Saved")) "Partial · $status" else status
            }
            toast(if (states.isEmpty()) "No records saved. Check the portal page." else states.joinToString(" · "))
            onDone(count)
        }

    fun upsertSubject(s: Subject) = viewModelScope.launch {
        val code = s.code.trim()
        val conflict = dao.subjectByCode(code)
        if (conflict != null && conflict.id != s.id) {
            toast("A subject with this code already exists")
            return@launch
        }
        val original = dao.subjectsOnce().firstOrNull { it.id == s.id }
        val summary = summaries.value.firstOrNull { it.id == s.id }
        if (original != null && summary != null) {
            // Editor shows combined totals. Preserve local attendance rows separately.
            dao.updateSubject(original.copy(name = s.name, code = code, credits = s.credits, leaves = s.leaves,
                baseAttended = (s.baseAttended - summary.attended + original.baseAttended).coerceAtLeast(0),
                baseTotal = (s.baseTotal - summary.total + original.baseTotal).coerceAtLeast(0),
                updatedAt = System.currentTimeMillis()))
        } else dao.upsertSubject(s.copy(code = code))
    }
    fun deleteSubject(s: Subject) = viewModelScope.launch {
        summaries.value.firstOrNull { it.id == s.id }?.let {
            dao.deleteSubject(Subject(id = it.id, name = it.name, code = it.code))
        }
    }
    fun upsertSlot(s: Slot) = viewModelScope.launch { dao.upsertSlot(s) }
    fun deleteSlot(s: Slot) = viewModelScope.launch { dao.deleteSlot(s) }
    fun mark(subjectId: Long, date: String, status: String) = viewModelScope.launch {
        dao.upsertRecord(AttendanceRecord(subjectId = subjectId, date = date, status = status))
    }
    fun upsertAssessment(a: Assessment) = viewModelScope.launch { dao.upsertAssessment(a) }
    fun deleteAssessment(a: Assessment) = viewModelScope.launch { dao.deleteAssessment(a) }
    fun upsertResult(r: SemesterResult) = viewModelScope.launch { dao.upsertResult(r) }
    fun deleteResult(r: SemesterResult) = viewModelScope.launch { dao.deleteResult(r) }
    fun upsertModule(i: ModuleItem) = viewModelScope.launch { dao.upsertModuleItem(i) }
    fun deleteModule(i: ModuleItem) = viewModelScope.launch { dao.deleteModuleItem(i) }

    suspend fun exportJson(): String = repo.exportJson()
    fun importJson(json: String, onDone: (Int) -> Unit = {}) = viewModelScope.launch {
        try { val n = repo.importJson(json); toast("Imported $n records"); onDone(n) }
        catch (e: Exception) { toast("Import failed. Check the file format.") }
    }

    // ---- Security pack (app PIN lock; separate from optional CUIMS password) ----
    fun setPin(pin: String, onDone: () -> Unit = {}) = viewModelScope.launch {
        val salt = PinHasher.newSalt()
        val hash = withContext(Dispatchers.Default) { PinHasher.hash(pin, salt) }
        val cur = security.value ?: SecurityState()
        secPrefs.save(cur.copy(pinEnabled = true, pinHash = hash, pinSalt = salt,
            pinLength = pin.length, failedAttempts = 0, setupPrompted = true))
        toast("App PIN set ho gaya")
        onDone()
    }

    fun disablePin(currentPin: String, onResult: (Boolean) -> Unit) = viewModelScope.launch {
        val cur = security.value ?: SecurityState()
        val ok = withContext(Dispatchers.Default) { PinHasher.verify(currentPin, cur.pinSalt, cur.pinHash) }
        if (ok) secPrefs.save(cur.copy(pinEnabled = false, pinHash = "", pinSalt = "",
            biometricEnabled = false, failedAttempts = 0))
        onResult(ok)
    }

    fun changePin(currentPin: String, newPin: String, onResult: (Boolean) -> Unit) = viewModelScope.launch {
        val cur = security.value ?: SecurityState()
        val ok = withContext(Dispatchers.Default) { PinHasher.verify(currentPin, cur.pinSalt, cur.pinHash) }
        if (ok) {
            val salt = PinHasher.newSalt()
            val hash = withContext(Dispatchers.Default) { PinHasher.hash(newPin, salt) }
            secPrefs.save(cur.copy(pinHash = hash, pinSalt = salt, pinLength = newPin.length, failedAttempts = 0))
            toast("PIN badal gaya")
        }
        onResult(ok)
    }

    /** Verify unlock PIN. Wrong PIN increments the persisted counter; 5th failure wipes everything. */
    fun verifyPin(pin: String, onResult: (PinResult) -> Unit) = viewModelScope.launch {
        val cur = security.value ?: SecurityState()
        val ok = withContext(Dispatchers.Default) { PinHasher.verify(pin, cur.pinSalt, cur.pinHash) }
        when {
            ok -> { if (cur.failedAttempts != 0) secPrefs.save(cur.copy(failedAttempts = 0)); onResult(PinResult.OK) }
            else -> {
                val failed = cur.failedAttempts + 1
                if (AttemptPolicy.shouldWipe(failed)) { wipeEverything(); onResult(PinResult.WIPED) }
                else { secPrefs.save(cur.copy(failedAttempts = failed)); onResult(PinResult.WRONG) }
            }
        }
    }

    fun updateSecurity(transform: (SecurityState) -> SecurityState) = viewModelScope.launch {
        secPrefs.save(transform(security.value ?: SecurityState()))
    }

    fun markSetupPrompted() = updateSecurity { it.copy(setupPrompted = true) }

    /** Wipe ALL local data: Room tables, profile/UID, PIN, WebView cookies/session/cache, files. */
    suspend fun wipeEverything() {
        withContext(Dispatchers.IO) { com.aryan.custudentportal.security.PortalSecret.forget(appContext) }
        repo.clearAll()
        prefs.clear()
        secPrefs.clear()
        withContext(Dispatchers.Main) {
            try {
                android.webkit.CookieManager.getInstance().removeAllCookies(null)
                android.webkit.CookieManager.getInstance().flush()
                android.webkit.WebStorage.getInstance().deleteAllData()
                CuimsWebViewHolder.loadedOnce = false
                CuimsWebViewHolder.webView?.loadUrl("about:blank")
            } catch (e: Exception) { /* best effort */ }
        }
        withContext(Dispatchers.IO) {
            // Delete user files (photo etc.) but keep DataStore dirs managed above.
            appContext.filesDir.listFiles()?.forEach { f ->
                if (f.name != "datastore") f.deleteRecursively()
            }
            appContext.cacheDir.deleteRecursively()
        }
    }

    fun wipeNow(onDone: () -> Unit = {}) = viewModelScope.launch {
        wipeEverything(); toast("Saara local data wipe ho gaya"); onDone()
    }
}

enum class PinResult { OK, WRONG, WIPED }
