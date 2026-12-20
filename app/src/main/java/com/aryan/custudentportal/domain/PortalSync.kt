package com.aryan.custudentportal.domain

/** Keep WebView I/O at the boundary so delayed DOM updates and expiry can be tested locally. */
class PortalSync(
    private val extract: suspend () -> ParseResult,
    private val navigate: suspend (List<String>) -> Boolean,
    private val pause: suspend (Long) -> Unit,
    private val persist: suspend (ParseResult) -> Map<String, String>
) {
    private suspend fun read(): ParseResult {
        val result = extract()
        if (result.problem == LoginDetect.ACCOUNT_MISMATCH) throw AccountChanged()
        // Percent-only estimates are for manual review, never overwrite real counters.
        return result.copy(attendance = result.attendance.filterNot { it.estimated })
    }

    private class AccountChanged : Exception()

    suspend fun run(progress: (String, String) -> Unit): Map<String, String> = try {
        collectSections(progress)
    } catch (_: AccountChanged) {
        // Discard even the earlier sections when a different student is detected mid-run.
        mapOf("Account" to LoginDetect.ACCOUNT_MISMATCH)
    }

    private suspend fun collectSections(progress: (String, String) -> Unit): Map<String, String> {
        val outcomes = linkedMapOf<String, String>()
        val parts = mutableListOf<ParseResult>()
        val partial = mutableSetOf<String>()
        var expired = false
        for (step in AutoSync.steps) {
            val label = step.label
            progress(label, "Looking")
            var page = read()
            if (page.problem == "Sign in again") {
                expired = true
                outcomes[label] = page.problem.orEmpty()
                break
            }
            // The retained view may already show this section, with no menu link to itself.
            val profile = page.profile
            val needProfile = !step.navigate && (profile == null || profile.name.isBlank() ||
                profile.course.isBlank() || profile.section.isBlank())
            if (needProfile && profile != null) parts += ParseResult(profile = profile)
            val needLink = needProfile || AutoSync.sectionCount(step, page) == 0
            var clicked = false
            if (needLink) {
                val keys = if (step.navigate) step.keywords else listOf("my profile", "student profile", "profile")
                for (wait in listOf(0L, 350L, 750L)) {
                    if (wait > 0) pause(wait)
                    if (navigate(keys)) { clicked = true; break }
                }
            }
            if (clicked || needProfile) {
                for (wait in listOf(300L, 450L, 800L, 1500L, 2500L)) {
                    pause(wait)
                    page = read()
                    if (page.problem == "Sign in again") break
                    if (step.navigate && AutoSync.sectionCount(step, page) > 0) break
                    if (!step.navigate && page.profile?.let {
                            it.name.isNotBlank() && it.course.isNotBlank() && it.section.isNotBlank()
                        } == true) break
                }
            }
            expired = page.problem == "Sign in again"
            val count = AutoSync.sectionCount(step, page)
            if (label in page.incomplete) partial += label
            outcomes[label] = when {
                page.problem != null -> page.problem.orEmpty()
                count > 0 -> {
                    parts += AutoSync.onlySection(step, page)
                    "Found ($count), pending save"
                }
                label in partial -> "No valid rows. Check portal values"
                !clicked -> "Link unavailable"
                else -> "No recognized rows"
            }
            progress(label, outcomes.getValue(label))
            if (expired) break
        }
        if (expired) AutoSync.steps.forEach { outcomes.putIfAbsent(it.label, "Sign in again") }
        val merged = AutoSync.merge(parts, emptyList())
        if (!merged.isEmpty) {
            progress("", "Saving")
            outcomes.putAll(persist(merged.copy(incomplete = partial)))
            for (label in partial) {
                val state = outcomes[label].orEmpty()
                if (state.startsWith("Saved")) outcomes[label] = "Partial · $state, some rows skipped"
            }
        }
        return outcomes
    }
}
