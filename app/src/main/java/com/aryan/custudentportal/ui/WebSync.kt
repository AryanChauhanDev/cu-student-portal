package com.aryan.custudentportal.ui

import com.aryan.custudentportal.security.PortalSecret
import com.aryan.custudentportal.domain.PasswordFill
import android.annotation.SuppressLint
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.aryan.custudentportal.domain.AutoSync
import com.aryan.custudentportal.domain.CuimsParser
import com.aryan.custudentportal.domain.LoginDetect
import com.aryan.custudentportal.domain.ParseResult
import com.aryan.custudentportal.domain.UidAutofill
import kotlinx.coroutines.delay
import androidx.compose.foundation.background
import androidx.compose.ui.graphics.Color
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * CUIMS sync: official portal inside WebView. The user enters UID/password/captcha
 * on the official page or explicitly requests local filling. Auto Sync reads visible text.
 */
/**
 * Single retained WebView for the whole app process. Recreating the WebView on
 * every visit (and reloading the portal root) was a root cause of "har data ke
 * liye wapas login mang raha hai": the logged-in page/session view was thrown
 * away each time. Cookies live in CookieManager, but the live page must also
 * survive navigation inside the app.
 */
object CuimsWebViewHolder {
    var webView: WebView? = null
    var loadedOnce: Boolean = false
}

private fun navClickJs(keyword: String): String = navClickJs(listOf(keyword))

private fun navClickJs(keywords: List<String>): String =
    "(function(){if(!['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return 'blocked';var ks=" + org.json.JSONArray(keywords).toString() + ";" +
    "var els=document.querySelectorAll('a,button,[role=link],[role=menuitem],[role=button],li,span,div');" +
    "for(var j=0;j<ks.length;j++){var k=ks[j];" +
    "for(var i=0;i<els.length;i++){var e=els[i];if(!e.getClientRects().length||e.disabled||e.form&&e.type==='submit'||e.querySelector('a,button,[role=link]'))continue;var t=(e.innerText||'').trim().toLowerCase().replace(/\\s+/g,' ');" +
    "if(t===k||t==='my '+k||t===k+' details'||t===k+' report'||t==='view '+k||t==='student '+k){e.click();return 'clicked';}}}" +
    "return 'notfound';})()"

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun CuimsSyncScreen(vm: AppViewModel, back: () -> Unit, autoStart: Boolean = false, go: (String) -> Unit) {
    var url by remember { mutableStateOf("https://students.cuchd.in") }
    var currentUrl by remember { mutableStateOf("") }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var result by remember { mutableStateOf<ParseResult?>(null) }
    var pasteText by remember { mutableStateOf("") }
    var showPaste by remember { mutableStateOf(false) }
    var replace by remember { mutableStateOf(false) }
    val profile by vm.profile.collectAsState()
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current.applicationContext
    var credentials by remember { mutableStateOf(false) }
    var secret by remember { mutableStateOf("") }
    val haptics = LocalHapticFeedback.current
    var webView by remember { mutableStateOf<WebView?>(null) }
    var advancing by remember { mutableStateOf(false) }
    var portalLoggedIn by remember { mutableStateOf(false) }
    var diag by remember { mutableStateOf<ParseResult?>(null) }
    // Guided one-tap sync: user picks Attendance/Timetable/Marks, app navigates
    // via the portal menu link, then auto-extracts on the new page -> review.
    var pendingTarget by remember { mutableStateOf<String?>(null) }
    var guidedBusy by remember { mutableStateOf(false) }
    val extractRef = remember { mutableStateOf<() -> Unit>({}) }
    val guidedRef = remember { mutableStateOf<(String) -> Unit>({}) }
    // Auto Sync sequence state
    var autoRunning by remember { mutableStateOf(false) }
    var autoStep by remember { mutableStateOf("") }
    var autoDone by remember { mutableStateOf<List<String>>(emptyList()) }
    var autoArmed by remember { mutableStateOf(autoStart) }
    var passwordSeen by remember { mutableStateOf(false) }
    var autoTriggered by remember { mutableStateOf(false) }
    val autoRef = remember { mutableStateOf<() -> Unit>({}) }
    var autoJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }

    fun extractNow() {
        val wv = webView
        if (wv == null) { vm.toast("Portal abhi load ho raha hai"); guidedBusy = false; return }
        loading = true
        wv.evaluateJavascript(CuimsParser.EXTRACT_JS) { raw ->
            scope.launch {
                val parsed = withContext(Dispatchers.Default) {
                    val json = try {
                        if (raw == null || raw == "null") "{}"
                        else JSONObject("{\"v\":$raw}").optString("v")
                    } catch (e: Exception) { "{}" }
                    CuimsParser.parseExtractorJson(json)
                }
                loading = false
                guidedBusy = false
                if (parsed.isEmpty) {
                    diag = parsed
                } else {
                    result = parsed
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                }
            }
        }
    }
    extractRef.value = { extractNow() }

    fun guidedSync(label: String) {
        val wv = webView
        if (wv == null) { vm.toast("Portal abhi load ho raha hai"); return }
        diag = null
        guidedBusy = true
        pendingTarget = label
        wv.evaluateJavascript(navClickJs(label.lowercase())) { r ->
            if (r == null || !r.contains("clicked")) {
                pendingTarget = null
                guidedBusy = false
                vm.toast("$label ka link is page par nahi mila — portal menu (☰) se kholo, phir Sync dabao")
            } else {
                vm.toast("$label page khul raha hai… data khud sync hoga")
                // Safety: if navigation never finishes, extract whatever is open.
                scope.launch {
                    delay(12000)
                    if (pendingTarget == label) { pendingTarget = null; extractRef.value() }
                }
            }
        }
    }
    guidedRef.value = { guidedSync(it) }

    suspend fun extractSuspend(): ParseResult {
        val wv = webView ?: return ParseResult()
        val latch = kotlinx.coroutines.CompletableDeferred<String>()
        wv.evaluateJavascript(CuimsParser.EXTRACT_JS) { raw ->
            val json = try {
                if (raw == null || raw == "null") "{}"
                else JSONObject("{\"v\":$raw}").optString("v")
            } catch (e: Exception) { "{}" }
            latch.complete(json)
        }
        val json = try { kotlinx.coroutines.withTimeout(8000) { latch.await() } }
            catch (e: Exception) { "{}" }
        return withContext(Dispatchers.Default) { CuimsParser.parseExtractorJson(json) }
    }

    suspend fun clickNav(keywords: List<String>): Boolean {
        val wv = webView ?: return false
        val latch = kotlinx.coroutines.CompletableDeferred<Boolean>()
        wv.evaluateJavascript(navClickJs(keywords)) { r ->
            latch.complete(r != null && r.contains("clicked"))
        }
        return try { kotlinx.coroutines.withTimeout(4000) { latch.await() } }
            catch (e: Exception) { false }
    }

    fun startAutoSync() {
        if (autoRunning) return
        if (!portalLoggedIn) {
            autoArmed = true
            vm.toast("Pehle login karo — login hote hi Auto Sync khud chalega")
            return
        }
        autoArmed = false
        autoTriggered = true
        autoRunning = true
        autoDone = emptyList()
        diag = null
        autoJob = scope.launch {
            val parts = mutableListOf<ParseResult>()
            val notes = mutableListOf<String>()
            try {
                for (step in AutoSync.steps) {
                    autoStep = AutoSync.progressText(step)
                    if (step.navigate) {
                        val clicked = clickNav(step.keywords)
                        if (!clicked) {
                            notes += "${step.label}: portal menu me link nahi mila, skip kiya"
                            autoDone = autoDone + step.label
                            continue
                        }
                    }
                    var parsed = ParseResult()
                    for (pause in listOf(0L, 350L, 650L, 1000L, 1500L, 2000L)) {
                        if (pause == 0L && step.navigate) delay(300) else delay(pause)
                        if (loading) continue
                        val candidate = extractSuspend()
                        if (AutoSync.sectionCount(step, candidate) > 0) {
                            parsed = candidate
                            break
                        }
                        if (!step.navigate && !candidate.isEmpty) parsed = candidate
                        if (!step.navigate && pause >= 650L) break
                    }
                    if (!parsed.isEmpty) parts += AutoSync.onlySection(step, parsed)
                    if (AutoSync.sectionCount(step, parsed) == 0)
                        notes += "${step.label}: is page se data nahi mila, skip kiya"
                    autoDone = autoDone + step.label
                }
                val merged = AutoSync.merge(parts, notes)
                autoRunning = false
                autoStep = ""
                if (merged.isEmpty) {
                    // Sirf total fail par dialog — warna koi review screen nahi.
                    diag = merged.copy(pageType = "dashboard")
                } else {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    vm.importParsed(merged, replace, "cuims-autosync") { go("home") }
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                autoRunning = false
                autoStep = ""
                vm.toast("Auto Sync band kar diya")
                throw e
            }
        }
    }
    autoRef.value = { startAutoSync() }

    suspend fun probeSignals(): LoginDetect.Signals? {
        val wv = webView ?: return null
        val latch = kotlinx.coroutines.CompletableDeferred<String>()
        wv.evaluateJavascript(LoginDetect.PROBE_JS) { raw ->
            val json = try {
                if (raw == null || raw == "null") "{}"
                else JSONObject("{\"v\":$raw}").optString("v")
            } catch (e: Exception) { "{}" }
            latch.complete(json)
        }
        val json = try { kotlinx.coroutines.withTimeout(3000) { latch.await() } }
            catch (e: Exception) { return null }
        return try {
            val o = JSONObject(json)
            LoginDetect.Signals(
                hasPasswordField = o.optBoolean("pw", false),
                url = o.optString("url", currentUrl),
                text = o.optString("text", ""),
                passwordWasPresent = passwordSeen
            )
        } catch (e: Exception) { null }
    }

    fun handleSignals(sig: LoginDetect.Signals, triggerAuto: Boolean = true) {
        if (!LoginDetect.isLoggedIn(sig)) {
            portalLoggedIn = false
            if (sig.hasPasswordField || sig.text.contains("enter user", true) || sig.text.contains("enter uid", true)) autoTriggered = false
        }
        if (sig.hasPasswordField) {
            passwordSeen = true
            portalLoggedIn = false
            autoTriggered = false
            return
        }
        if (LoginDetect.isLoggedIn(sig)) {
            val justLoggedIn = !portalLoggedIn
            portalLoggedIn = true
            passwordSeen = false
            advancing = false
            if (!vm.profile.value.loggedIn) vm.markPortalLogin()
            if (triggerAuto && !autoTriggered && !autoRunning) {
                autoTriggered = true
                if (justLoggedIn) vm.toast("Login ho gaya — Auto Sync shuru ho raha hai")
                startAutoSync()
            }
        }
    }

    // Button tap: re-probe the LIVE page, never trust a stale flag (v1.5 bug:
    // logged-in dashboard + tap = "Pehle login karo"). If detection is still
    // uncertain but no password/UID page is showing, user tap is not sufficient.
    fun onAutoSyncTap() {
        if (autoRunning) return
        scope.launch {
            val sig = if (loading) null else probeSignals()
            if (sig != null) handleSignals(sig, triggerAuto = false)
            when {
                sig != null && LoginDetect.isLoggedIn(sig) -> startAutoSync()
                else -> {
                    autoArmed = true
                    vm.toast("Pehle login karo — login hote hi Auto Sync khud chalega")
                }
            }
        }
    }
    val tapRef = remember { mutableStateOf<() -> Unit>({}) }
    tapRef.value = { onAutoSyncTap() }

    // Poll ~1s: SPA dashboard renders after onPageFinished, so one-shot
    // detection missed it. Login (or already-logged-in session) auto-starts
    // sync with no tap; autoTriggered guards double-runs and cancel loops.
    LaunchedEffect(webView) {
        if (webView == null) return@LaunchedEffect
        while (true) {
            if (!autoRunning && !loading) probeSignals()?.let { handleSignals(it) }
            delay(1000)
        }
    }

    if (credentials) {
        fun dismiss() { secret = ""; credentials = false }
        AlertDialog(onDismissRequest = { dismiss() },
            properties = androidx.compose.ui.window.DialogProperties(
                securePolicy = androidx.compose.ui.window.SecureFlagPolicy.SecureOn),
            title = { Text("CUIMS password") },
            text = {
                Column {
                    Text("Optional. Saved on this device for your UID. Open the official password page before filling. Enter CAPTCHA and submit yourself.")
                    OutlinedTextField(secret, { secret = it }, singleLine = true,
                        label = { Text("New password to remember") },
                        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                            keyboardType = androidx.compose.ui.text.input.KeyboardType.Password),
                        visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation())
                    TextButton(onClick = {
                        dismiss()
                        scope.launch { withContext(Dispatchers.IO) { PortalSecret.forget(context) } }
                    }) { Text("Forget saved password") }
                }
            },
            dismissButton = { TextButton(onClick = { dismiss() }) { Text("Cancel") } },
            confirmButton = {
                TextButton(enabled = profile.uid.isNotBlank(), onClick = {
                    val uid = profile.uid.trim()
                    val entered = secret
                    val view = webView
                    dismiss()
                    scope.launch {
                        val value = withContext(Dispatchers.IO) {
                            runCatching {
                                if (entered.isNotEmpty()) PortalSecret.save(context, uid, entered)
                                PortalSecret.read(context, uid)
                            }.getOrNull()
                        }
                        if (value == null) vm.toast("No saved password available for this UID")
                        else if (view == null || !LoginDetect.trusted(view.url.orEmpty()) || vm.profile.value.uid.trim() != uid)
                            vm.toast("Open the official CUIMS password page")
                        else view.evaluateJavascript(PasswordFill.script(value)) {
                            if (it != "true") vm.toast("Check the CUIMS password page or enter manually")
                        }
                    }
                }) { Text(if (secret.isEmpty()) "Fill saved" else "Save and fill") }
            })
    }

    Column(Modifier.fillMaxSize().imePadding()) {
        // Slim header only — official login page gets nearly the whole screen.
        Row(
            Modifier.fillMaxWidth()
                .padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 2.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            IconButton(onClick = back) { Icon(Icons.Outlined.ArrowBack, "Back") }
            Icon(Icons.Outlined.Lock, null, tint = Palette.Green, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Column(Modifier.weight(1f)) {
                Text("Official CUIMS Login", style = MaterialTheme.typography.titleMedium, maxLines = 1)
                Text(
                    currentUrl.removePrefix("https://").substringBefore("/").ifBlank { "students.cuchd.in" } +
                        " · manual CAPTCHA",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1
                )
            }
            IconButton(onClick = { credentials = true }) { Icon(Icons.Filled.Key, "Saved password") }
            IconButton(onClick = { showPaste = !showPaste }) {
                Icon(Icons.Outlined.ContentPaste, "Paste data instead")
            }
            IconButton(onClick = { webView?.reload() }) { Icon(Icons.Outlined.Refresh, "Reload portal") }
        }
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            FilterChip(url.contains("students"), { url = "https://students.cuchd.in"; webView?.loadUrl(url) },
                label = { Text("students.cuchd.in", style = MaterialTheme.typography.labelSmall) },
                modifier = Modifier.height(32.dp))
            FilterChip(url.contains("uims"), {
                url = "https://uims.cuchd.in"; portalLoggedIn = false
                vm.toast("Domain badla hai — dobara login karna pad sakta hai")
                webView?.loadUrl(url)
            },
                label = { Text("uims.cuchd.in", style = MaterialTheme.typography.labelSmall) },
                modifier = Modifier.height(32.dp))
        }
        if (portalLoggedIn) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp)) {
                Text("Login ho gaya ✓ Auto Sync sab data khud le aayega — Profile, Attendance, Timetable, Marks, Result.",
                    style = MaterialTheme.typography.bodySmall, color = Palette.Green)
                Spacer(Modifier.height(6.dp))
                Button(onClick = { tapRef.value() }, enabled = !autoRunning,
                    modifier = Modifier.fillMaxWidth().height(48.dp), shape = RoundedCornerShape(12.dp)) {
                    Icon(Icons.Outlined.Sync, null); Spacer(Modifier.width(8.dp))
                    Text("Auto Sync — sab data ek saath", style = MaterialTheme.typography.labelLarge)
                }
            }
        }
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth().height(2.dp))
        error?.let {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Portal load nahi hua: $it", Modifier.weight(1f),
                    style = MaterialTheme.typography.bodySmall, color = Palette.Red, maxLines = 2)
                TextButton(onClick = { error = null; webView?.reload() }) { Text("Retry") }
            }
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            AndroidView(factory = { ctx ->
                (CuimsWebViewHolder.webView ?: WebView(ctx).also { CuimsWebViewHolder.webView = it }).apply {
                    // Detach from any previous parent before re-attaching.
                    (parent as? android.view.ViewGroup)?.removeView(this)
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.databaseEnabled = true
                    settings.cacheMode = android.webkit.WebSettings.LOAD_DEFAULT
                    settings.loadWithOverviewMode = true
                    settings.useWideViewPort = true
                    settings.setSupportZoom(true)
                    settings.builtInZoomControls = true
                    settings.displayZoomControls = false
                    settings.textZoom = 100
                    CookieManager.getInstance().setAcceptCookie(true)
                    CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
                    webChromeClient = WebChromeClient()
                    webViewClient = object : WebViewClient() {
                        override fun onPageStarted(v: WebView?, u: String?, f: android.graphics.Bitmap?) {
                            portalLoggedIn = false; loading = true; currentUrl = u ?: ""
                        }
                        override fun onPageFinished(v: WebView?, u: String?) {
                            loading = false; currentUrl = u ?: ""
                            CookieManager.getInstance().flush()
                            // Guided sync: user chose a target, we navigated via the
                            // portal menu — now auto-extract once the page settles.
                            if (pendingTarget != null) {
                                pendingTarget = null
                                scope.launch { delay(1500); extractRef.value() }
                            }
                            // UID saved in-app -> fill ONLY the User Id field and click
                            // NEXT once, landing directly on password + captcha.
                            // Password/captcha are never touched; final login is never clicked.
                            // Login detection also runs on the 1s poll; probe now too.
                            scope.launch { probeSignals()?.let { handleSignals(it) } }
                            val uid = vm.profile.value.uid.trim()
                            if (uid.isNotEmpty() && v != null && LoginDetect.trusted(u.orEmpty()) && !autoRunning) {
                                advancing = true
                                scope.launch {
                                    var done = false
                                    for (wait in listOf(0L, 400L, 900L, 1600L, 2500L)) {
                                        if (wait > 0) delay(wait)
                                        if (autoRunning || portalLoggedIn || v.url != u) break
                                        var status = ""
                                        val latch = kotlinx.coroutines.CompletableDeferred<String>()
                                        v.evaluateJavascript(UidAutofill.script(uid)) { r ->
                                            latch.complete(r?.trim('"') ?: "")
                                        }
                                        status = try {
                                            kotlinx.coroutines.withTimeout(2000) { latch.await() }
                                        } catch (e: Exception) { "" }
                                        if (status == "password") { advancing = false; done = true; break }
                                        if (status == "next") { done = true; break }
                                        if (status == "already") { advancing = false; done = true; break }
                                        // "filled"/"notfound": page may still be rendering, retry.
                                    }
                                    if (!done) advancing = false
                                    // If NEXT was clicked, next onPageFinished (password step)
                                    // clears the overlay via status "password"; safety timeout:
                                    if (done && advancing) { delay(6000); advancing = false }
                                }
                            } else {
                                advancing = false
                            }
                        }
                        override fun onReceivedError(v: WebView?, req: WebResourceRequest?, e: WebResourceError?) {
                            if (req?.isForMainFrame == true) {
                                loading = false
                                error = e?.description?.toString() ?: "Network error — internet check karo"
                            }
                        }
                    }
                    if (!CuimsWebViewHolder.loadedOnce) {
                        loadUrl(url)
                        CuimsWebViewHolder.loadedOnce = true
                    }
                    webView = this
                }
            }, modifier = Modifier.fillMaxSize())
            if (advancing) {
                Box(
                    Modifier.fillMaxSize().background(Color(0xFF050505)),
                    contentAlignment = Alignment.Center
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        CircularProgressIndicator(color = Palette.BrandRed)
                        Spacer(Modifier.height(16.dp))
                        Text("Password page khul raha hai…",
                            style = MaterialTheme.typography.titleMedium, color = Color.White)
                        Spacer(Modifier.height(4.dp))
                        Text("UID bhar diya hai, sirf password + captcha dalna hoga",
                            style = MaterialTheme.typography.bodySmall, color = Color(0xFFBDBDBD))
                    }
                }
            }
            if (autoRunning) {
                Box(
                    Modifier.fillMaxSize().background(Color(0xFF050505)),
                    contentAlignment = Alignment.Center
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier.padding(32.dp)) {
                        Box(
                            Modifier.size(64.dp).background(Palette.BrandRed, RoundedCornerShape(16.dp)),
                            contentAlignment = Alignment.Center
                        ) {
                            Text("CU", style = MaterialTheme.typography.headlineSmall, color = Color.White)
                        }
                        Spacer(Modifier.height(16.dp))
                        Text(autoStep.ifBlank { "Auto Sync ho raha hai…" },
                            style = MaterialTheme.typography.titleMedium, color = Color.White)
                        Spacer(Modifier.height(12.dp))
                        AutoSync.steps.forEach { step ->
                            val done = step.label in autoDone
                            val active = autoStep.startsWith(step.label)
                            Row(verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.fillMaxWidth(0.7f).padding(vertical = 3.dp)) {
                                if (done) Icon(Icons.Outlined.CheckCircle, null,
                                    tint = Palette.Green, modifier = Modifier.size(20.dp))
                                else if (active) CircularProgressIndicator(
                                    color = Palette.BrandRedBright, modifier = Modifier.size(20.dp),
                                    strokeWidth = 2.dp)
                                else Icon(Icons.Outlined.RadioButtonUnchecked, null,
                                    tint = Color(0xFF666666), modifier = Modifier.size(20.dp))
                                Spacer(Modifier.width(10.dp))
                                Text(step.label, color = if (done || active) Color.White else Color(0xFF888888),
                                    style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        Text("Kuch dabana nahi hai — data aate hi app khud Home par le jayegi",
                            style = MaterialTheme.typography.bodySmall, color = Color(0xFFBDBDBD))
                        Spacer(Modifier.height(20.dp))
                        OutlinedButton(onClick = { autoJob?.cancel() }) {
                            Text("Cancel", color = Color.White)
                        }
                    }
                }
            }
        }
        Text(
            "Login ke baad sab data khud sync hoga — website ghumna nahi padega.",
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Button(onClick = { tapRef.value() }, enabled = !autoRunning,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).navigationBarsPadding().padding(bottom = 12.dp).height(54.dp), shape = RoundedCornerShape(14.dp)) {
            Icon(Icons.Outlined.Sync, null); Spacer(Modifier.width(8.dp))
            Text("Auto Sync — sab data ek saath", style = MaterialTheme.typography.labelLarge)
        }
        if (showPaste) {
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(pasteText, { pasteText = it }, label = { Text("CUIMS page ka text paste karo") },
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).height(120.dp))
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = {
                scope.launch {
                    val parsed = withContext(Dispatchers.Default) { CuimsParser.parse(pasteText) }
                    if (parsed.attendance.isEmpty() && parsed.slots.isEmpty() && parsed.marks.isEmpty())
                        vm.toast("Paste me data nahi mila — attendance table copy karke dekho")
                    else result = parsed
                }
            }, Modifier.fillMaxWidth().padding(horizontal = 16.dp)) { Text("Parse & review") }
        }
    }

    DisposableEffect(Unit) {
        onDispose { CookieManager.getInstance().flush() }
    }
    diag?.let { d ->
        val isDashboard = d.pageType == "dashboard"
        AlertDialog(onDismissRequest = { diag = null },
            title = { Text("Data nahi mila") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        if (isDashboard)
                            "Auto Sync me koi data nahi mila. Dobara try karo — sahi pages khud khulenge, data khud sync hoga."
                        else
                            "Auto Sync me koi data nahi mila. Login pakka karke dobara Auto Sync dabao.",
                        style = MaterialTheme.typography.bodyMedium)
                    if (portalLoggedIn) {
                        Button(onClick = { diag = null; tapRef.value() },
                                Modifier.fillMaxWidth().height(48.dp), shape = RoundedCornerShape(12.dp)) {
                                Text("Auto Sync — sab data ek saath", style = MaterialTheme.typography.labelLarge)
                            }
                    }
                    Text("Abhi khula page: ${d.pageTitle.ifBlank { "(title nahi mila)" }} (${d.pageType})",
                        style = MaterialTheme.typography.bodySmall)
                    Text("URL: ${d.pageUrl.ifBlank { currentUrl }}",
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("Tables: ${d.tablesFound} · Rows: ${d.rowsFound} · Subjects: 0" +
                        if (d.filteredCount > 0) " · ${d.filteredCount} bakwas rows filter hue" else "",
                        style = MaterialTheme.typography.bodySmall)
                    if (!portalLoggedIn)
                        Text("Lagta hai login abhi pura nahi hua — pehle UID, password aur captcha bhar kar login karo.",
                            style = MaterialTheme.typography.bodySmall, color = Palette.Orange)
                }
            },
            confirmButton = { TextButton(onClick = { diag = null }) { Text("Band karo") } })
    }
    result?.let { r ->
        AlertDialog(onDismissRequest = { result = null }, title = { Text("Review sync data") },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("${r.attendance.size} subjects · ${r.slots.size} classes · ${r.marks.size} marks · ${r.results.size} results mile. (Tables: ${r.tablesFound}, rows: ${r.rowsFound})",
                        style = MaterialTheme.typography.bodyMedium)
                    r.profile?.takeIf { !it.isEmpty }?.let { p ->
                        Text("Profile: " + listOf(p.name, p.course, p.section, p.mentor)
                            .filter { it.isNotBlank() }.joinToString(" · ") +
                            " (sirf khali fields bharenge)",
                            style = MaterialTheme.typography.bodySmall, color = Palette.Green)
                    }
                    if (r.filteredCount > 0)
                        Text("${r.filteredCount} bakwas rows filter hue (survey/documents/notice) — import nahi honge.",
                            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    r.warnings.forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = Palette.Orange) }
                    r.attendance.take(20).forEach { a ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(a.name, style = MaterialTheme.typography.bodyMedium)
                                if (a.code.isNotBlank())
                                    Text(a.code, style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            Text("${a.attended}/${a.total}", style = MaterialTheme.typography.labelLarge)
                        }
                    }
                    if (r.slots.isNotEmpty()) Text("Timetable: ${r.slots.size} slots import honge", style = MaterialTheme.typography.bodySmall)
                    if (r.marks.isNotEmpty()) Text("Marks: ${r.marks.size} entries import hongi", style = MaterialTheme.typography.bodySmall)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(replace, { replace = it })
                        Text("Replace totals (off = merge, totals kabhi kam nahi honge)", style = MaterialTheme.typography.bodySmall)
                    }
                }
            },
            confirmButton = {
                Button(onClick = {
                    vm.importParsed(r, replace, "cuims-webview") { result = null; go("home") }
                }) { Text("Confirm import") }
            },
            dismissButton = { TextButton(onClick = { result = null }) { Text("Cancel") } })
    }
}
