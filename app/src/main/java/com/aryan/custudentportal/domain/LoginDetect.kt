package com.aryan.custudentportal.domain

/**
 * Login-success detection for the official CUIMS page inside the WebView.
 *
 * v1.5 bug (live photo 2026-12-18 23:05 IST): Aryan was logged in on the
 * CUIMS dashboard (Important Links / Student Facilitation / Anti Ragging /
 * CU LMS / My University Email) yet auto-sync never started, and tapping
 * Auto Sync said "Pehle login karo". Root causes: the marker list only knew
 * logout/dashboard/attendance+timetable, and detection ran once on
 * onPageFinished — before the SPA dashboard rendered — while the button
 * trusted that stale flag instead of re-probing the page.
 *
 * Fix: poll the page ~every second, decide with this pure predicate over
 * live signals, and re-probe at button-tap time. Password/captcha are never
 * read — only whether a password field exists.
 */
object LoginDetect {

    data class Signals(
        val hasPasswordField: Boolean,
        val url: String = "",
        val text: String = "",
        /** A password field was seen earlier in this visit and is now gone. */
        val passwordWasPresent: Boolean = false
    )

    /** Strong dashboard markers, lowercase. Exact strings seen on the live dashboard. */
    val strongMarkers = listOf(
        "important links", "student facilitation", "anti ragging", "cu lms",
        "my university email", "logout", "log out", "dashboard",
        "my profile", "mentor details", "pending documents"
    )

    /** Menu markers: only trusted when not on the UID entry page. */
    val menuMarkers = listOf("attendance", "timetable", "time table", "date sheet", "internal marks", "grade card", "semester result", "syllabus", "fee details", "leave status", "student name", "course code")

    val markers = strongMarkers + menuMarkers

    /** JS probe: returns JSON {pw,url,text}. Reads no input values. */
    const val PROBE_JS = """
(function(){
  var docs=[document];
  for(var i=0;i<docs.length && docs.length<12;i++){
    for(const frame of docs[i].querySelectorAll('iframe,frame')){
      if(!frame.getClientRects().length||getComputedStyle(frame).visibility==='hidden')continue;
      try{
        if(frame.contentWindow && (frame.contentWindow.location.origin===location.origin ||
           ['about:blank','about:srcdoc'].includes(frame.contentWindow.location.href)) && frame.contentDocument)
          docs.push(frame.contentDocument);
      }catch(_){}
      if(docs.length>=12)break;
    }
  }
  var pw=docs.some(doc=>Array.from(doc.querySelectorAll('input[type=password]')).some(e=>
    e.getClientRects().length && getComputedStyle(e).visibility!=='hidden'));
  var txt=docs.map(doc=>doc.body?.innerText||'').join('\n');
  if(!pw && docs.some(doc=>Array.from(doc.querySelectorAll('input')).some(e=>
      /^(text|email)$/.test(e.type) && e.getClientRects().length &&
      /^(enter)?(user(id|name)?|uid|loginid|txtuserid|txtuid|txtusername)$/i.test((e.id||e.name||e.placeholder||'').replace(/[ _-]/g,'')) &&
      e.form && Array.from(e.form.querySelectorAll('button,input[type=submit],input[type=button]')).some(b=>/^next$/i.test((b.innerText||b.value||'').trim())))))
      txt='Enter UID '+txt;
  return JSON.stringify({pw:!!pw,url:location.href,text:txt.slice(0,12000)});
})()
"""

    const val ACCOUNT_MISMATCH = "Different CUIMS account. No import."
    private val studentId = Regex(
        """(?im)^[ \t]*(?:student[ \t]+)?(?:uid|university[ \t]+id)[ \t]*(?:[:|=-][ \t]*|\t+|\n[ \t]*)([a-z0-9-]{5,24})(?=[ \t|\r\n]|$)"""
    )

    // Check explicit student identifiers only. Never treat a mentor or faculty ID as the student.
    fun conflicts(text: String, uid: String): Boolean = uid.isNotBlank() &&
        studentId.findAll(text).any { match ->
            val id = match.groupValues[1]
            id.any { it.isDigit() } && !id.equals(uid.trim(), true)
        }

    fun isLoginForm(s: Signals): Boolean = s.hasPasswordField ||
        Regex("""(?i)\b(?:enter\s+(?:user\s*id|uid|captcha)|session\s+expired|sign\s+in\s+again)\b""").containsMatchIn(s.text)

    fun isLoggedIn(s: Signals): Boolean {
        if (isLoginForm(s)) return false
        if (!trusted(s.url)) return false
        val text = s.text.lowercase().replace(Regex("""\s+"""), " ").trim()
        if (text.isEmpty() && s.passwordWasPresent) return false
        if (java.net.URI(s.url).path.orEmpty().lowercase().contains("login") &&
            !text.contains("logout") && !text.contains("log out") && !text.contains("student facilitation")) return false
        if (strongMarkers.any { text.contains(it) }) return true
        if (menuMarkers.any { text.contains(it) }) return true
        if (isPortalContentUrl(s.url)) return true
        // Password step completed: field was there, now gone, and we are not
        // back on the UID page -> login went through.
        if (s.passwordWasPresent && text.startsWith("welcome")) return true
        return false
    }

    /** cuchd.in URL whose path is a real content page, not login/root. */
    fun trusted(url: String): Boolean = runCatching {
        val uri = java.net.URI(url)
        uri.scheme == "https" && uri.host?.lowercase() in setOf("students.cuchd.in", "uims.cuchd.in") &&
            uri.userInfo == null && uri.port in listOf(-1, 443)
    }.getOrDefault(false)

    fun isPortalContentUrl(url: String): Boolean {
        val u = url.lowercase()
        if (!trusted(url)) return false
        val path = u.substringAfter("cuchd.in", "").substringBefore("?").substringBefore("#")
            .trim('/')
        if (path.isBlank()) return false
        val loginish = listOf("login", "signin", "sign-in", "auth", "forgot", "register")
        if (loginish.any { path.contains(it) }) return false
        return listOf("student/", "dashboard", "attendance", "timetable", "profile", "marks", "result", "syllabus", "datesheet").any { path.startsWith(it) }
    }
}
