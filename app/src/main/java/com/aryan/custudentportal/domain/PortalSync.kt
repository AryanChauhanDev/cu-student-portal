package com.aryan.custudentportal.domain

import com.aryan.custudentportal.domain.PortalMenu.Action

/** The same coordinator handles full-page loads, client-side navigation and disclosed menus. */
class PortalSync(
    private val extract: suspend () -> ParseResult,
    private val navigate: suspend (List<String>) -> Action,
    private val pause: suspend (Long) -> Unit,
    private val persist: suspend (ParseResult) -> Map<String, String>
) {
    private suspend fun read(): ParseResult {
        val result = extract()
        if (result.problem == LoginDetect.ACCOUNT_MISMATCH) throw AccountChanged()
        val estimated = result.attendance.any { it.estimated }
        return result.copy(attendance = result.attendance.filterNot { it.estimated },
            incomplete = if (estimated) result.incomplete + "Attendance" else result.incomplete)
    }

    private class AccountChanged : Exception()

    suspend fun run(progress: (String, String) -> Unit): Map<String, String> = try {
        collectSections(progress)
    } catch (_: AccountChanged) {
        mapOf("Account" to LoginDetect.ACCOUNT_MISMATCH)
    }

    private fun complete(profile: ParsedProfile?) = profile != null &&
        profile.name.isNotBlank() && profile.course.isNotBlank() && profile.section.isNotBlank()

    private fun transient(page: ParseResult) = page.problem in setOf("Still loading", "No page response", "Extraction timed out")

    private suspend fun collectSections(progress: (String, String) -> Unit): Map<String, String> {
        val outcomes = linkedMapOf<String, String>()
        val parts = mutableListOf<ParseResult>()
        val partial = mutableSetOf<String>()
        var profile = ParsedProfile()
        var expired = false

        fun observe(page: ParseResult) {
            if (page.problem != null) return
            page.profile?.let { profile = profile.combine(it) }
        }

        fun hasData(step: AutoSync.Step, page: ParseResult) =
            page.problem == null && if (step.navigate) AutoSync.sectionCount(step, page) > 0 else complete(profile)

        for (step in AutoSync.steps) {
            val label = step.label
            progress(label, "Looking")
            var page = read()
            // A previous navigation may still be finishing. Do not search a disappearing DOM.
            for (wait in listOf(350L, 750L, 1500L, 2500L, 4000L)) {
                if (!transient(page)) break
                pause(wait)
                page = read()
            }
            observe(page)
            var clicked = false
            if (page.problem != "Sign in again" && !hasData(step, page)) {
                val keys = if (step.navigate) step.keywords else listOf("my profile", "student profile", "profile", "student details", "personal details")
                var unavailable = 0
                for (wait in listOf(0L, 350L, 750L, 1250L, 2000L, 3000L, 4000L)) {
                    if (wait > 0) pause(wait)
                    when (navigate(keys)) {
                        Action.OPENED -> { clicked = true; break }
                        Action.BLOCKED -> {
                            page = read()
                            observe(page)
                            break
                        }
                        Action.UNAVAILABLE -> { if (++unavailable >= 2) break }
                        Action.EXPANDED, Action.RETRY -> unavailable = 0
                    }
                    page = read()
                    observe(page)
                    if (page.problem == "Sign in again" || hasData(step, page)) break
                }
            }
            if (clicked) {
                // Wait for the target rows to settle, including delayed frame/AJAX content.
                var previous: ParseResult? = null
                var stable = false
                for (wait in listOf(300L, 450L, 800L, 1500L, 2500L, 4000L, 5000L)) {
                    pause(wait)
                    page = read()
                    observe(page)
                    if (page.problem == "Sign in again") break
                    if (!hasData(step, page)) { previous = null; continue }
                    val section = if (step.navigate) AutoSync.onlySection(step, page) else ParseResult(profile = profile)
                    if (section == previous) { stable = true; break }
                    previous = section
                }
                if (step.navigate && hasData(step, page) && !stable) partial += label
            }
            expired = page.problem == "Sign in again"
            val count = if (step.navigate) AutoSync.sectionCount(step, page) else if (profile.isEmpty) 0 else 1
            if (label in page.incomplete || page.captureLimited) partial += label
            outcomes[label] = when {
                page.problem != null -> page.problem.orEmpty()
                count > 0 -> {
                    if (step.navigate) parts += AutoSync.onlySection(step, page)
                    "Found ($count), pending save"
                }
                label in partial -> "No valid rows. Check portal values"
                !clicked -> "Link unavailable"
                else -> "No recognized rows (tables: ${page.tablesFound}, rows: ${page.rowsFound})"
            }
            progress(label, outcomes.getValue(label))
            if (expired) break
        }
        if (expired) AutoSync.steps.forEach { outcomes.putIfAbsent(it.label, "Sign in again") }
        if (!profile.isEmpty) parts += ParseResult(profile = profile)
        val merged = AutoSync.merge(parts, emptyList())
        if (!merged.isEmpty) {
            progress("", "Saving")
            outcomes.putAll(persist(merged.copy(incomplete = partial)))
            for (label in partial) {
                val state = outcomes[label].orEmpty()
                if (state.startsWith("Saved")) outcomes[label] = "Partial · $state, some rows skipped or still loading"
            }
        }
        return outcomes
    }
}
