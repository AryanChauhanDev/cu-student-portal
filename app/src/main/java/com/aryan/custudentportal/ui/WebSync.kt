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
import com.aryan.custudentportal.domain.PortalSync
import com.aryan.custudentportal.domain.PortalMenu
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
    data class Dashboard(val index: Int, val url: String, val uid: String)
    var dashboard: Dashboard? = null
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun CuimsSyncScreen(vm: AppViewModel, back: () -> Unit, go: (String) -> Unit) {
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
    var portalLoggedIn by remember { mutableStateOf(false) }
    var diag by remember { mutableStateOf<ParseResult?>(null) }
    var reviewing by remember { mutableStateOf(false) }
    // Auto Sync sequence state
    var autoRunning by remember { mutableStateOf(false) }
    var autoStep by remember { mutableStateOf("") }
    var outcomes by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var showReport by remember { mutableStateOf(false) }
    var passwordSeen by remember { mutableStateOf(false) }
    var autoTriggered by remember { mutableStateOf(false) }
    var autoJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }

    suspend fun extractSuspend(): ParseResult {
        val wv = webView ?: return ParseResult(problem = "No page response")
        val latch = kotlinx.coroutines.CompletableDeferred<String?>()
        wv.evaluateJavascript(CuimsParser.EXTRACT_JS) { latch.complete(it) }
        return kotlinx.coroutines.withTimeoutOrNull(8000) {
            val raw = latch.await()
            val uid = vm.profile.value.uid
            withContext(Dispatchers.Default) { CuimsParser.parseWebViewResponse(raw, uid) }
        } ?: ParseResult(problem = "Extraction timed out")
    }

    fun reviewPage() {
        if (!portalLoggedIn || autoRunning || reviewing || loading || error != null) return
        reviewing = true
        scope.launch {
            try {
                val parsed = extractSuspend()
                when {
                    parsed.problem != null -> vm.toast(parsed.problem)
                    parsed.isEmpty -> diag = parsed
                    else -> {
                        result = parsed
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    }
                }
            } finally {
                reviewing = false
            }
        }
    }

    suspend fun clickNav(keywords: List<String>): PortalMenu.Action {
        val wv = webView ?: return PortalMenu.Action.RETRY
        val latch = kotlinx.coroutines.CompletableDeferred<PortalMenu.Action>()
        wv.evaluateJavascript(PortalMenu.click(keywords)) { latch.complete(PortalMenu.decode(it)) }
        return kotlinx.coroutines.withTimeoutOrNull(4000) { latch.await() } ?: PortalMenu.Action.RETRY
    }

    suspend fun probeSignals(): LoginDetect.Signals? {
        val wv = webView ?: return null
        if (!LoginDetect.trusted(wv.url.orEmpty())) return null
        val latch = kotlinx.coroutines.CompletableDeferred<String>()
        wv.evaluateJavascript(LoginDetect.PROBE_JS) { raw ->
            val json = try {
                if (raw == null || raw == "null") "{}"
                else JSONObject("{\"v\":$raw}").optString("v")
            } catch (e: Exception) { "{}" }
            latch.complete(json)
        }
        val json = kotlinx.coroutines.withTimeoutOrNull(3000) { latch.await() } ?: return null
        return try {
            val o = JSONObject(json)
            if (!o.has("pw") || o.optString("url") != wv.url || loading) return null
            LoginDetect.Signals(
                hasPasswordField = o.optBoolean("pw", false),
                url = o.optString("url", currentUrl),
                text = o.optString("text", ""),
                passwordWasPresent = passwordSeen
            )
        } catch (e: Exception) { null }
    }

    fun isDashboard(sig: LoginDetect.Signals): Boolean {
        if (!LoginDetect.isLoggedIn(sig)) return false
        val path = runCatching { java.net.URI(sig.url).path.orEmpty() }.getOrDefault("")
        return path.contains("dashboard", true) ||
            sig.text.contains("important links", true) && sig.text.contains("student facilitation", true)
    }

    fun rememberDashboard(sig: LoginDetect.Signals) {
        if (!isDashboard(sig) || LoginDetect.conflicts(sig.text, vm.profile.value.uid)) return
        val history = webView?.copyBackForwardList() ?: return
        val item = history.currentItem ?: return
        if (history.currentIndex >= 0 && item.url == sig.url)
            CuimsWebViewHolder.dashboard = CuimsWebViewHolder.Dashboard(history.currentIndex, item.url, vm.profile.value.uid.trim())
    }

    fun startAutoSync() {
        if (autoRunning || reviewing || result != null || diag != null) return
        if (!portalLoggedIn) {
            vm.toast("Pehle login karo — login hote hi Auto Sync khud chalega")
            return
        }
        autoTriggered = true
        autoRunning = true
        outcomes = emptyMap()
        diag = null
        autoJob = scope.launch {
            try {
                // Reuse a confirmed dashboard history entry even when the user reopens
                // the sync screen on a detail page. Never return to an unknown login POST.
                probeSignals()?.let { rememberDashboard(it) }
                suspend fun openSection(keys: List<String>): PortalMenu.Action {
                    if (loading) return PortalMenu.Action.RETRY
                    val action = clickNav(keys)
                    if (action != PortalMenu.Action.UNAVAILABLE) return action
                    val view = webView ?: return PortalMenu.Action.UNAVAILABLE
                    val signals = probeSignals() ?: return PortalMenu.Action.RETRY
                    if (!LoginDetect.trusted(signals.url) || LoginDetect.isLoginForm(signals)) return PortalMenu.Action.BLOCKED
                    if (isDashboard(signals)) return PortalMenu.Action.UNAVAILABLE
                    // Prefer an actual dashboard link before using history.
                    when (clickNav(listOf("dashboard", "student dashboard", "home"))) {
                        PortalMenu.Action.OPENED, PortalMenu.Action.EXPANDED, PortalMenu.Action.RETRY ->
                            return PortalMenu.Action.RETRY
                        PortalMenu.Action.BLOCKED -> return PortalMenu.Action.BLOCKED
                        PortalMenu.Action.UNAVAILABLE -> Unit
                    }
                    val bookmark = CuimsWebViewHolder.dashboard ?: return PortalMenu.Action.UNAVAILABLE
                    if (!bookmark.uid.equals(vm.profile.value.uid.trim(), true)) return PortalMenu.Action.BLOCKED
                    val history = view.copyBackForwardList()
                    val offset = bookmark.index - history.currentIndex
                    if (offset >= 0 || history.getItemAtIndex(bookmark.index)?.url != bookmark.url)
                        return PortalMenu.Action.UNAVAILABLE
                    view.goBackOrForward(offset)
                    return PortalMenu.Action.RETRY
                }
                outcomes = PortalSync(
                    extract = {
                        when {
                            loading -> ParseResult(problem = "Still loading")
                            error != null -> ParseResult(problem = "Page error")
                            else -> extractSuspend()
                        }
                    },
                    navigate = { openSection(it) },
                    pause = { delay(it) },
                    persist = { vm.saveAutoSync(it, replace) }
                ).run { label, state ->
                    autoStep = if (label.isBlank()) state else label
                    if (label.isNotBlank()) outcomes = outcomes + (label to state)
                }
                showReport = true
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                outcomes = mapOf("Sync" to "Interrupted. Saves not confirmed")
                showReport = true
            } finally {
                autoRunning = false
                autoStep = ""
            }
        }
    }

    fun handleSignals(sig: LoginDetect.Signals, triggerAuto: Boolean = true) {
        if (LoginDetect.conflicts(sig.text, vm.profile.value.uid)) {
            CuimsWebViewHolder.dashboard = null
            portalLoggedIn = false
            if (!autoTriggered) vm.toast(LoginDetect.ACCOUNT_MISMATCH)
            autoTriggered = true
            return
        }
        if (!LoginDetect.isLoggedIn(sig)) {
            portalLoggedIn = false
            if (LoginDetect.isLoginForm(sig)) {
                CuimsWebViewHolder.dashboard = null
                autoTriggered = false
            }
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
            rememberDashboard(sig)
            passwordSeen = false

            if (triggerAuto && !reviewing && result == null && diag == null && !autoTriggered && !autoRunning && !showReport) {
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
        if (autoRunning || reviewing || result != null || diag != null) return
        scope.launch {
            val sig = if (loading || error != null) null else probeSignals()
            if (sig != null) handleSignals(sig, triggerAuto = false)
            when {
                sig != null && LoginDetect.conflicts(sig.text, vm.profile.value.uid) -> vm.toast(LoginDetect.ACCOUNT_MISMATCH)
                sig != null && portalLoggedIn -> startAutoSync()
                else -> {
                    vm.toast("Pehle login karo — login hote hi Auto Sync khud chalega")
                }
            }
        }
    }
    val tapRef = remember { mutableStateOf<() -> Unit>({}) }
    tapRef.value = { onAutoSyncTap() }

    var attemptedForm by remember { mutableStateOf<String?>(null) }
    var loginGeneration by remember { mutableIntStateOf(0) }

    suspend fun fillLogin(entered: String? = null) {
        val view = webView ?: return
        val uid = vm.profile.value.uid.trim()
        val generation = loginGeneration
        val manual = entered != null
        if (uid.isBlank() || !LoginDetect.trusted(view.url.orEmpty()) || loading || error != null) return
        val probe = kotlinx.coroutines.CompletableDeferred<String?>()
        view.evaluateJavascript(PasswordFill.probe(uid)) { raw ->
            probe.complete(if (raw?.startsWith("\"") == true) runCatching {
                JSONObject("{\"scope\":$raw}").getString("scope")
            }.getOrNull() else null)
        }
        val binding = kotlinx.coroutines.withTimeoutOrNull(2500) { probe.await() }
        if (binding == null) {
            if (manual) vm.toast("Open a supported CUIMS login form with an empty password field")
            return
        }
        if (generation != loginGeneration || (!manual && attemptedForm == binding)) return
        attemptedForm = binding
        val value = withContext(Dispatchers.IO) {
            runCatching {
                if (!entered.isNullOrEmpty()) PortalSecret.save(context, uid, entered, binding)
                PortalSecret.read(context, uid, binding) ?: if (manual) PortalSecret.read(context, uid) else null
            }.getOrNull()
        }
        if (generation != loginGeneration || vm.profile.value.uid.trim() != uid ||
            !LoginDetect.trusted(view.url.orEmpty()) || view !== webView) return
        if (value.isNullOrBlank()) {
            if (manual) vm.toast("No saved password for this login. Check UID or save again.")
            return
        }
        view.evaluateJavascript(PasswordFill.script(uid, binding, value)) { result ->
            if (manual && result != "true") vm.toast("Form changed. Enter manually.")
        }
    }

    // Poll ~1s: SPA dashboard renders after onPageFinished, so one-shot
    // detection missed it. Login (or already-logged-in session) auto-starts
    // sync with no tap; autoTriggered guards double-runs and cancel loops.
    LaunchedEffect(webView) {
        if (webView == null) return@LaunchedEffect
        while (true) {
            if (!showReport && !autoRunning && !reviewing && !loading && error == null) probeSignals()?.let {
                handleSignals(it)
                if (LoginDetect.conflicts(it.text, vm.profile.value.uid)) return@let
                if (!it.hasPasswordField) {
                    attemptedForm = null
                    if (LoginDetect.isLoginForm(it) && LoginDetect.trusted(it.url) &&
                        vm.profile.value.uid.isNotBlank()) {
                        webView?.evaluateJavascript(UidAutofill.script(vm.profile.value.uid), null)
                    }
                }
                else if (!credentials && attemptedForm == null) fillLogin()
            }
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
                    Text("Save and enable automatic filling on later visits to this CUIMS login form for your UID. Leave blank to use an existing password once. Complete CAPTCHA and submit yourself.")
                    OutlinedTextField(secret, { secret = it }, singleLine = true,
                        label = { Text("New password to remember") },
                        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                            keyboardType = androidx.compose.ui.text.input.KeyboardType.Password),
                        visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation())
                    TextButton(onClick = {
                        dismiss()
                        loginGeneration++
                        attemptedForm = null
                        scope.launch {
                            withContext(Dispatchers.IO) { PortalSecret.forget(context) }
                            webView?.reload()
                            vm.toast("Saved password removed. Auto-fill disabled.")
                        }
                    }) { Text("Forget saved password") }
                }
            },
            dismissButton = { TextButton(onClick = { dismiss() }) { Text("Cancel") } },
            confirmButton = {
                TextButton(enabled = profile.uid.isNotBlank(), onClick = {
                    val entered = secret
                    dismiss()
                    scope.launch { fillLogin(entered) }
                }) { Text(if (secret.isEmpty()) "Fill saved" else "Save & enable auto-fill") }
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
            FilterChip(url.contains("students"), { url = "https://students.cuchd.in"; CuimsWebViewHolder.dashboard = null; webView?.loadUrl(url) },
                label = { Text("students.cuchd.in", style = MaterialTheme.typography.labelSmall) },
                modifier = Modifier.height(32.dp))
            FilterChip(url.contains("uims"), {
                url = "https://uims.cuchd.in"; portalLoggedIn = false; CuimsWebViewHolder.dashboard = null
                vm.toast("Domain badla hai — dobara login karna pad sakta hai")
                webView?.loadUrl(url)
            },
                label = { Text("uims.cuchd.in", style = MaterialTheme.typography.labelSmall) },
                modifier = Modifier.height(32.dp))
        }
        if (!autoRunning && portalLoggedIn) {
            TextButton(onClick = { reviewPage() },
                enabled = !loading && !reviewing && error == null && LoginDetect.trusted(currentUrl),
                modifier = Modifier.fillMaxWidth()) {
                Text(if (reviewing) "Reading page…" else "Review this page before importing")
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
                        override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                            if (autoRunning && request?.isForMainFrame == true &&
                                !LoginDetect.trusted(request.url.toString())) {
                                error = "Navigation left CUIMS"
                                return true
                            }
                            return false
                        }
                        override fun onPageStarted(v: WebView?, u: String?, f: android.graphics.Bitmap?) {
                            loginGeneration++; attemptedForm = null
                            error = null; portalLoggedIn = false; loading = true; currentUrl = u ?: ""
                        }
                        override fun onPageFinished(v: WebView?, u: String?) {
                            loading = false; currentUrl = u ?: ""
                            CookieManager.getInstance().flush()
                            if (error == null && !autoRunning) scope.launch { probeSignals()?.let { handleSignals(it) } }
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
            if (autoRunning) {
                Box(
                    Modifier.fillMaxSize().background(Color(0xFF050505)),
                    contentAlignment = Alignment.Center
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier.verticalScroll(rememberScrollState()).padding(24.dp)) {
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
                            val state = outcomes[step.label]
                            val active = autoStep == step.label
                            Row(verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.fillMaxWidth(0.7f).padding(vertical = 3.dp)) {
                                if (active) CircularProgressIndicator(
                                    color = Palette.BrandRedBright, modifier = Modifier.size(20.dp),
                                    strokeWidth = 2.dp)
                                else Icon(Icons.Outlined.RadioButtonUnchecked, null,
                                    tint = Color(0xFF666666), modifier = Modifier.size(20.dp))
                                Spacer(Modifier.width(10.dp))
                                Text(step.label + (state?.let { " · $it" } ?: ""), color = if (state != null || active) Color.White else Color(0xFF888888),
                                    style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        Text("Found rows are saved at the end.",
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
            "Auto Sync checks available sections. Review the report for saved data.",
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Button(onClick = { tapRef.value() }, enabled = !autoRunning,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).navigationBarsPadding().padding(bottom = 12.dp).height(54.dp), shape = RoundedCornerShape(14.dp)) {
            Icon(Icons.Outlined.Sync, null); Spacer(Modifier.width(8.dp))
            Text("Auto Sync", style = MaterialTheme.typography.labelLarge)
        }
        if (showPaste) {
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(pasteText, { pasteText = it }, label = { Text("CUIMS page ka text paste karo") },
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).height(120.dp))
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = {
                scope.launch {
                    if (LoginDetect.conflicts(pasteText, vm.profile.value.uid)) {
                        vm.toast(LoginDetect.ACCOUNT_MISMATCH)
                        return@launch
                    }
                    val parsed = withContext(Dispatchers.Default) { CuimsParser.parse(pasteText) }
                    if (parsed.isEmpty)
                        vm.toast("No recognized records in pasted text")
                    else result = parsed
                }
            }, Modifier.fillMaxWidth().padding(horizontal = 16.dp)) { Text("Parse & review") }
        }
    }

    DisposableEffect(Unit) {
        onDispose { CookieManager.getInstance().flush() }
    }
    if (showReport) {
        val saved = outcomes.values.count { it.startsWith("Saved") }
        AlertDialog(onDismissRequest = { showReport = false },
            title = { Text(when (saved) {
                0 -> if (outcomes.values.any { it.startsWith("Partial") || it == "Incomplete profile" })
                    "Incomplete sync" else "No saves confirmed"
                AutoSync.steps.size -> "Sync saved"
                else -> "Partial sync"
            }) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    outcomes.forEach { (section, status) ->
                        Text("$section · $status", color = if (status.startsWith("Saved")) Palette.Green else Palette.Orange)
                    }
                    Text("For missing data, choose Stay in CUIMS, open the section and tap Review this page before importing. Older data may still appear.")
                    TextButton(onClick = {
                        val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
                        val summary = outcomes.entries.joinToString("\n") { "${it.key}: ${it.value}" }
                        val clipboard = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                        clipboard.setPrimaryClip(android.content.ClipData.newPlainText("CUIMS sync report", "App version $version\n$summary"))
                        vm.toast("Sync status copied. No student data included.")
                    }) { Text("Copy sync status") }
                }
            },
            dismissButton = { TextButton(onClick = { showReport = false }) { Text("Stay in CUIMS") } },
            confirmButton = { TextButton(onClick = { showReport = false; go(if (vm.profile.value.loggedIn) "home" else "login") }) { Text(if (profile.loggedIn) "Home" else "Login") } })
    }
    diag?.let { d ->
        val isDashboard = d.pageType == "dashboard"
        AlertDialog(onDismissRequest = { diag = null },
            title = { Text("Data nahi mila") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        if (isDashboard)
                            "Open the section in the portal menu, then review that page."
                        else
                            "No recognized data on this page. Check that the records are visible in CUIMS.",
                        style = MaterialTheme.typography.bodyMedium)
                    if (portalLoggedIn) {
                        Button(onClick = { diag = null; tapRef.value() },
                                Modifier.fillMaxWidth().height(48.dp), shape = RoundedCornerShape(12.dp)) {
                                Text("Auto Sync", style = MaterialTheme.typography.labelLarge)
                            }
                    }
                    Text("Page type: ${d.pageType}",
                        style = MaterialTheme.typography.bodySmall)
                    Text("Host: ${android.net.Uri.parse(d.pageUrl.ifBlank { currentUrl }).host.orEmpty()}",
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("Tables: ${d.tablesFound} · Rows: ${d.rowsFound} · Subjects: 0" +
                        if (d.filteredCount > 0) " · ${d.filteredCount} rows skipped" else "",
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
                        Text("${r.filteredCount} rows skipped (survey/documents/notice) — import nahi honge.",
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
                    vm.importParsed(r, replace, "cuims-webview") { saved ->
                        if (saved > 0 || vm.profile.value.loggedIn) result = null
                    }
                }) { Text("Confirm import") }
            },
            dismissButton = { TextButton(onClick = { result = null }) { Text("Cancel") } })
    }
}
