package com.aryan.custudentportal

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.*
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.aryan.custudentportal.ui.*
import android.view.WindowManager
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.aryan.custudentportal.security.RootDetector

class CuApp : Application()

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val vm: AppViewModel = viewModel()
            val profile by vm.profile.collectAsState()
            CuTheme(dark = profile.darkTheme) {
                AppRoot(vm)
            }
        }
    }
}

private data class Tab(val route: String, val label: String, val icon: ImageVector)

@Composable
fun AppRoot(vm: AppViewModel) {
    val profile by vm.profile.collectAsState()
    val security by vm.security.collectAsState()
    val context = LocalContext.current
    val activity = context as? android.app.Activity
    val rooted = remember { RootDetector.isRooted(context) }
    var route by remember { mutableStateOf<String?>(null) }
    var locked by remember { mutableStateOf<Boolean?>(null) }
    var lockError by remember { mutableStateOf<String?>(null) }
    val message by vm.message.collectAsState()
    val snackbar = remember { SnackbarHostState() }
    val haptics = LocalHapticFeedback.current

    // Initial lock decision once security state loads; never show data before that.
    LaunchedEffect(security) {
        val sec = security ?: return@LaunchedEffect
        if (locked == null) locked = sec.pinEnabled
        if (!sec.pinEnabled) locked = false
    }
    // Re-lock after background timeout.
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, security?.lockTimeoutMin, security?.pinEnabled) {
        var stoppedAt = 0L
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_STOP -> stoppedAt = System.currentTimeMillis()
                Lifecycle.Event.ON_START -> {
                    val sec = security
                    if (sec != null && sec.pinEnabled && stoppedAt > 0 &&
                        System.currentTimeMillis() - stoppedAt >= sec.lockTimeoutMin * 60_000L) {
                        locked = true; lockError = null
                    }
                }
                else -> {}
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val current = route ?: if (profile.loggedIn) "home" else "login"
    // Screenshot block: lock + login/sync always, whole app if user enabled it.
    val secureScreen = locked == true || current == "login" || current == "sync" || current == "autosync" ||
        (security?.screenshotBlockAll == true)
    LaunchedEffect(secureScreen) {
        val window = activity?.window ?: return@LaunchedEffect
        if (secureScreen) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }

    LaunchedEffect(message) {
        message?.let { snackbar.showSnackbar(it); vm.clearToast() }
    }

    val sec = security
    when {
        rooted -> { RootBlockedScreen(); return }
        sec == null || locked == null -> {
            Box(Modifier.fillMaxSize().background(Palette.Ink), contentAlignment = Alignment.Center) { CuLogo() }
            return
        }
        locked == true -> {
            // Platform BiometricPrompt (API 28+, no extra dependency).
            val biometricAvailable = sec.biometricEnabled && activity != null &&
                (context.getSystemService(android.hardware.biometrics.BiometricManager::class.java)
                    ?.canAuthenticate(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK) ==
                    android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS)
            fun launchBiometric() {
                val act = activity ?: return
                val prompt = android.hardware.biometrics.BiometricPrompt.Builder(context)
                    .setTitle("CU Student Portal unlock karo")
                    .setSubtitle("Fingerprint / face se unlock")
                    .setNegativeButton("PIN dalo", context.mainExecutor) { _, _ -> }
                    .setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK)
                    .build()
                prompt.authenticate(android.os.CancellationSignal(), context.mainExecutor,
                    object : android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() {
                        override fun onAuthenticationSucceeded(result: android.hardware.biometrics.BiometricPrompt.AuthenticationResult) {
                            vm.updateSecurity { it.copy(failedAttempts = 0) }
                            locked = false; lockError = null
                        }
                        override fun onAuthenticationError(code: Int, msg: CharSequence) {
                            if (code != android.hardware.biometrics.BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED &&
                                code != 13 /* negative button */) {
                                lockError = msg.toString()
                            }
                        }
                    })
            }
            LaunchedEffect(Unit) { if (biometricAvailable) launchBiometric() }
            LockScreen(
                pinLength = sec.pinLength,
                failedAttempts = sec.failedAttempts,
                error = lockError,
                biometricAvailable = biometricAvailable,
                onBiometric = { launchBiometric() },
                onSubmit = { pin ->
                    vm.verifyPin(pin) { result ->
                        when (result) {
                            PinResult.OK -> { locked = false; lockError = null }
                            PinResult.WRONG -> lockError = "Galat PIN"
                            PinResult.WIPED -> {
                                locked = false; lockError = null; route = "login"
                                vm.toast("5 galat PIN — saara local data wipe ho gaya")
                            }
                        }
                    }
                }
            )
            return
        }
        current !in setOf("sync", "autosync") && profile.loggedIn && !sec.setupPrompted && !sec.pinEnabled -> {
            PinSetupScreen(
                onSetPin = { pin -> vm.setPin(pin) },
                onSkip = { vm.markSetupPrompted() }
            )
            return
        }
    }

    val tabs = listOf(
        Tab("marks", "Marks", Icons.Outlined.DonutLarge),
        Tab("home", "Home", Icons.Filled.Home),
        Tab("timetable", "TimeTable", Icons.Outlined.CalendarMonth),
        Tab("result", "Result", Icons.Outlined.BarChart)
    )
    val isTab = tabs.any { it.route == current }
    BackHandler(enabled = !isTab && current != "login") { route = if (profile.loggedIn) "home" else "login" }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (current != "login" && current != "sync" && current != "autosync") {
                Surface(color = MaterialTheme.colorScheme.surface, tonalElevation = 2.dp) {
                    Row(
                        Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceAround, verticalAlignment = Alignment.CenterVertically
                    ) {
                        tabs.forEach { tab ->
                            val selected = current == tab.route
                            val scale by animateFloatAsState(if (selected) 1.08f else 1f, spring(), label = "tab")
                            Row(
                                Modifier.clip(RoundedCornerShape(50))
                                    .background(if (selected) MaterialTheme.colorScheme.surfaceVariant else androidx.compose.ui.graphics.Color.Transparent)
                                    .clickable {
                                        if (!selected) haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        route = tab.route
                                    }
                                    .padding(horizontal = if (selected) 18.dp else 14.dp, vertical = 12.dp)
                                    .semantics { contentDescription = tab.label },
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(tab.icon, tab.label, Modifier.size(24.dp).scale(scale),
                                    tint = if (selected) MaterialTheme.colorScheme.onSurface
                                    else MaterialTheme.colorScheme.onSurfaceVariant)
                                AnimatedVisibility(selected) {
                                    Text("  ${tab.label}", style = MaterialTheme.typography.labelLarge)
                                }
                            }
                        }
                    }
                }
            }
        }
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding).background(MaterialTheme.colorScheme.background)) {
            AnimatedContent(current, transitionSpec = {
                fadeIn() + slideInHorizontally { it / 12 } togetherWith fadeOut()
            }, label = "screen") { r ->
                when {
                    r == "login" -> LoginScreen(vm, onCuimsLogin = { route = "sync" })
                    r == "home" -> HomeScreen(vm) { route = it }
                    r == "timetable" -> TimetableScreen(vm) { route = it }
                    r == "marks" -> MarksScreen(vm) { route = it }
                    r == "result" -> ResultScreen(vm) { route = it }
                    r == "sync" -> CuimsSyncScreen(vm, back = { route = if (profile.loggedIn) "home" else "login" }) { route = it }
                    r == "autosync" -> CuimsSyncScreen(vm, back = { route = if (profile.loggedIn) "home" else "login" }) { route = it }
                    r == "prediction" -> PredictionScreen(vm) { route = "home" }
                    r == "subjects" -> SubjectsScreen(vm, back = { route = "home" }) { route = it }
                    r.startsWith("subject:") -> SubjectDetailScreen(vm, r.removePrefix("subject:").toLongOrNull() ?: 0) { route = "home" }
                    r.startsWith("module:") -> ModuleScreen(vm, r.removePrefix("module:")) { route = "home" }
                    r == "idcard" -> IdCardScreen(vm) { route = "home" }
                    r == "settings" -> SettingsScreen(vm, back = { route = "home" }) { route = it }
                    r == "more" -> MoreScreen(vm, back = { route = "home" }) { route = it }
                    else -> HomeScreen(vm) { route = it }
                }
            }
        }
    }
}
