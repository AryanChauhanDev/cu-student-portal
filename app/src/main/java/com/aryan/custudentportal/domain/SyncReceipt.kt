package com.aryan.custudentportal.domain

import kotlinx.coroutines.CancellationException

/** Room and DataStore commit independently. Never promote a click or a parsed row to a save. */
object SyncReceipt {
    suspend fun persist(r: ParseResult, saveRows: suspend () -> Int,
                        saveProfile: suspend () -> ParsedProfile): Map<String, String> {
        val status = mutableMapOf<String, String>()
        val counts = AutoSync.steps.filter { it.navigate }.associate { it.label to AutoSync.sectionCount(it, r) }
        val expected = counts.values.sum()
        if (expected > 0) {
            val committed = attempt { saveRows() } == expected
            counts.filterValues { it > 0 }.forEach { (section, count) ->
                status[section] = if (committed) "Saved ($count)" else "Save failed or unconfirmed"
            }
        }
        val incoming = r.profile
        if (incoming != null && !incoming.isEmpty) {
            val saved = attempt { saveProfile() }
            status["Profile"] = when {
                saved == null -> "Save failed"
                incoming.name.isBlank() || incoming.course.isBlank() || incoming.section.isBlank() -> "Incomplete profile"
                saved.name != incoming.name || saved.course != incoming.course ||
                    saved.section != incoming.section || incoming.mentor.isNotBlank() && incoming.mentor != saved.mentor -> "Local fields retained"
                else -> "Saved"
            }
        }
        return status
    }

    private suspend fun <T> attempt(block: suspend () -> T): T? = try {
        block()
    } catch (cancel: CancellationException) {
        throw cancel
    } catch (_: Exception) { null }
}
