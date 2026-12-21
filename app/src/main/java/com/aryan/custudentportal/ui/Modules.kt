package com.aryan.custudentportal.ui

import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.Logic
import kotlinx.coroutines.launch
import java.time.LocalDate

@Composable
fun TopBar(title: String, back: () -> Unit, action: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
        Text(title, style = MaterialTheme.typography.headlineSmall, modifier = Modifier.weight(1f))
        action()
    }
}

@Composable
fun PredictionScreen(vm: AppViewModel, back: () -> Unit) {
    val summaries by vm.summaries.collectAsState()
    val profile by vm.profile.collectAsState()
    val slots by vm.slots.collectAsState()
    val weekdays = remember(slots) { slots.groupBy({ it.subjectId }, { it.dayOfWeek }) }
    val today = LocalDate.now().dayOfWeek.value
    var days by remember { mutableFloatStateOf(30f) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            TopBar("Prediction", back)
            PortalCard(Modifier.fillMaxWidth()) {
                Text("Forecast: agle ${days.toInt()} din", style = MaterialTheme.typography.titleMedium)
                Text("Slider ghumao — agar saari classes attend/miss ki to % kahan jayega (approx, timetable slots ke hisaab se).",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Slider(days, { days = it }, valueRange = 7f..90f, steps = 82)
            }
        }
        itemsIndexed(summaries, key = { _, s -> s.id }) { i, s ->
            val target = Logic.targetFor(s.name, s.code, profile.basicTarget, s.targetOverride)
            val scheduled = Logic.scheduledClasses(today, days.toInt(), weekdays[s.id].orEmpty())
            val (canMiss, must) = com.aryan.custudentportal.domain.Forecast.predict(s.attended, s.total, target)
            Enter(i) {
                PortalCard(Modifier.fillMaxWidth()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(s.name, style = MaterialTheme.typography.titleMedium)
                            if (s.total == 0) {
                                Text("Attendance unavailable")
                            } else {
                                Text("${s.attended}/${s.total} · target $target%", style = MaterialTheme.typography.bodySmall)
                                Spacer(Modifier.height(8.dp))
                                if (must > 0) Pill("Attend next $must in a row", Palette.Red)
                                else Pill("Safe to miss $canMiss classes", Palette.Green)
                                Spacer(Modifier.height(8.dp))
                                if (scheduled == 0) Text("No scheduled classes in this period")
                                else Text("Miss $scheduled → ${"%.1f".format(Logic.percentAfter(s.attended, s.total, scheduled, 0))}% · " +
                                    "Attend $scheduled → ${"%.1f".format(Logic.percentAfter(s.attended, s.total, 0, scheduled))}%",
                                    style = MaterialTheme.typography.bodySmall)
                            }
                        }
                        if (s.total > 0) PercentRing(s.percent, target, 68)
                    }
                }
            }
        }
        if (summaries.isEmpty()) item { EmptyState("Data nahi hai", "Pehle subjects/attendance sync karo.") }
    }
}

val moduleMeta = mapOf(
    "messages" to ("Messages" to "University messages yahan save karo (CUIMS se copy karke)."),
    "datesheet" to ("Date Sheet" to "Exam schedule, room aur seat — countdown ke saath."),
    "leaves" to ("Leaves" to "Leave applications track karo — pending, approved, rejected."),
    "notices" to ("Notices" to "Important notices yahan pin karo."),
    "fees" to ("Fees" to "Fee dues aur payments track karo."),
    "hostel" to ("Hostel & Mess" to "Hostel details, mess menu aur complaints.")
)

@Composable
fun ModuleScreen(vm: AppViewModel, kind: String, back: () -> Unit) {
    val modules by vm.modules.collectAsState()
    val items = modules.filter { it.kind == kind }
    val (title, sub) = moduleMeta[kind] ?: (kind to "")
    var adding by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<ModuleItem?>(null) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            TopBar(title, back) { IconButton(onClick = { adding = true }) { Icon(Icons.Filled.Add, "Add") } }
            Text(sub, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (kind == "fees" && items.isNotEmpty() && items.any {
                    it.status in setOf("Payment status unavailable", "Due amount only", "Paid receipt")
                }) {
                Text("Full fee totals unavailable. Individual portal entries are shown below.",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else if (kind == "fees" && items.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                val total = items.sumOf { it.amount }; val paid = items.sumOf { it.paid }
                PortalCard(Modifier.fillMaxWidth()) {
                    Row {
                        Column(Modifier.weight(1f)) { Text("Total", style = MaterialTheme.typography.labelMedium)
                            Text("₹${"%,.0f".format(total)}", style = MaterialTheme.typography.titleLarge) }
                        Column(Modifier.weight(1f)) { Text("Paid", style = MaterialTheme.typography.labelMedium)
                            Text("₹${"%,.0f".format(paid)}", style = MaterialTheme.typography.titleLarge, color = Palette.Green) }
                        Column(Modifier.weight(1f)) { Text("Due", style = MaterialTheme.typography.labelMedium)
                            Text("₹${"%,.0f".format(total - paid)}", style = MaterialTheme.typography.titleLarge,
                                color = if (total - paid > 0) Palette.Red else Palette.Green) }
                    }
                }
            }
        }
        if (items.isEmpty()) item { EmptyState("Abhi kuch nahi hai", "Upar + dabakar pehli entry add karo.", "Add karo") { adding = true } }
        itemsIndexed(items, key = { _, i -> i.id }) { idx, item ->
            Enter(idx) {
                PortalCard(Modifier.fillMaxWidth(), onClick = { editing = item }) {
                    Row(verticalAlignment = Alignment.Top) {
                        Column(Modifier.weight(1f)) {
                            Text(item.title, style = MaterialTheme.typography.titleMedium)
                            if (item.body.isNotBlank()) { Spacer(Modifier.height(4.dp))
                                Text(item.body, style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant) }
                            val meta = listOf(item.date, item.status,
                                if (kind == "fees") when (item.status) {
                                    "Payment status unavailable", "Due amount only", "Paid receipt" -> "₹${"%,.0f".format(item.amount)}"
                                    else -> "₹${"%,.0f".format(item.paid)} / ₹${"%,.0f".format(item.amount)}"
                                } else "",
                                if (kind == "datesheet" && item.date.isNotBlank()) countdown(item.date) else ""
                            ).filter { it.isNotBlank() }.joinToString(" · ")
                            if (meta.isNotBlank()) { Spacer(Modifier.height(6.dp))
                                Text(meta, style = MaterialTheme.typography.labelMedium, color = Palette.BrandRedBright) }
                        }
                        IconButton(onClick = { vm.deleteModule(item) }, Modifier.size(36.dp)) {
                            Icon(Icons.Outlined.Delete, "Delete", Modifier.size(18.dp), tint = Palette.Red)
                        }
                    }
                }
            }
        }
    }
    if (adding || editing != null) {
        val ex = editing
        var t by remember(ex) { mutableStateOf(ex?.title ?: "") }
        var b by remember(ex) { mutableStateOf(ex?.body ?: "") }
        var d by remember(ex) { mutableStateOf(ex?.date ?: LocalDate.now().toString()) }
        var amt by remember(ex) { mutableStateOf(if (ex != null && ex.amount > 0) ex.amount.toLong().toString() else "") }
        var paid by remember(ex) { mutableStateOf(if (ex != null && ex.paid > 0) ex.paid.toLong().toString() else "") }
        var status by remember(ex) { mutableStateOf(ex?.status ?: "") }
        AlertDialog(onDismissRequest = { adding = false; editing = null },
            title = { Text(if (ex == null) "Add — $title" else "Edit — $title") },
            text = { Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(t, { t = it }, label = { Text("Title") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(b, { b = it }, label = { Text("Details") }, modifier = Modifier.fillMaxWidth(), minLines = 2)
                OutlinedTextField(d, { d = it }, label = { Text("Date (yyyy-MM-dd)") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                if (kind == "fees") Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(amt, { amt = it }, label = { Text("Amount ₹") }, modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
                    OutlinedTextField(paid, { paid = it }, label = { Text("Paid ₹") }, modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
                }
                if (kind == "leaves" || kind == "fees") Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    (if (kind == "leaves") listOf("Pending", "Approved", "Rejected") else listOf("Due", "Partial", "Paid")).forEach { s ->
                        FilterChip(status == s, { status = s }, label = { Text(s) })
                    }
                }
            } },
            confirmButton = { Button(onClick = {
                if (t.isNotBlank()) {
                    vm.upsertModule(ModuleItem(id = ex?.id ?: 0, kind = kind, title = t, body = b, date = d,
                        amount = amt.toDoubleOrNull() ?: 0.0, paid = paid.toDoubleOrNull() ?: 0.0, status = status))
                    adding = false; editing = null
                }
            }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { adding = false; editing = null }) { Text("Cancel") } })
    }
}

fun countdown(date: String): String = try {
    val days = java.time.temporal.ChronoUnit.DAYS.between(LocalDate.now(), LocalDate.parse(date))
    when { days < 0 -> "${-days} din pehle"; days == 0L -> "Aaj hai!"; days == 1L -> "Kal hai"; else -> "$days din baaki" }
} catch (e: Exception) { "" }

@Composable
fun IdCardScreen(vm: AppViewModel, back: () -> Unit) {
    val profile by vm.profile.collectAsState()
    var showUid by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().padding(20.dp).verticalScroll(rememberScrollState())) {
        TopBar("ID Card", back)
        PortalCard(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(76.dp).clip(CircleShape).background(Palette.BrandRed), contentAlignment = Alignment.Center) {
                    val bmp = remember(profile.photoPath) {
                        if (profile.photoPath.isNotBlank()) BitmapFactory.decodeFile(profile.photoPath) else null }
                    if (bmp != null) Image(bmp.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                    else Text(profile.name.take(1).uppercase().ifBlank { "S" }, color = Color.White, fontSize = 30.sp, fontWeight = FontWeight.Bold)
                }
                Spacer(Modifier.width(16.dp))
                Column {
                    Text(profile.name.ifBlank { "Student" }, style = MaterialTheme.typography.headlineSmall)
                    Text(profile.course, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("Section: ${profile.section}", style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Spacer(Modifier.height(20.dp)); HorizontalDivider(color = MaterialTheme.colorScheme.outline); Spacer(Modifier.height(16.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("University UID", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(if (profile.uid.isBlank()) "Settings me UID set karo" else if (showUid) profile.uid else "••••••••",
                        style = MaterialTheme.typography.titleLarge)
                }
                IconButton(onClick = { showUid = !showUid }) {
                    Icon(if (showUid) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, "Toggle UID")
                }
            }
            Spacer(Modifier.height(16.dp))
            // Decorative barcode-style visual (not scannable, not official)
            Row(Modifier.fillMaxWidth().height(44.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                val widths = listOf(3, 1, 2, 1, 4, 1, 2, 3, 1, 2, 1, 4, 2, 1, 3, 1, 2, 2, 1, 3)
                widths.forEach { w -> Box(Modifier.width(w.dp).fillMaxHeight().background(MaterialTheme.colorScheme.onSurface)) }
            }
            Spacer(Modifier.height(10.dp))
            Text("Ye digital card sirf personal reference ke liye hai — official university ID nahi hai.",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun SubjectsScreen(vm: AppViewModel, back: () -> Unit, go: (String) -> Unit) {
    val summaries by vm.summaries.collectAsState()
    val records by vm.records.collectAsState()
    var adding by remember { mutableStateOf(false) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { TopBar("Subjects", back) { IconButton(onClick = { adding = true }) { Icon(Icons.Filled.Add, "Add subject") } } }
        itemsIndexed(summaries, key = { _, s -> s.id }) { i, s ->
            Enter(i) { SubjectCard(vm, s, records.filter { it.subjectId == s.id }.take(5).map { it.status }) { go("subject:${s.id}") } }
        }
        if (summaries.isEmpty()) item { EmptyState("Koi subject nahi", "Add karo ya CUIMS sync karo.", "Add subject") { adding = true } }
    }
    if (adding) SubjectDialog(vm, null) { adding = false }
}

@Composable
fun SubjectDialog(vm: AppViewModel, existing: SubjectSummary?, onClose: () -> Unit) {
    var name by remember { mutableStateOf(existing?.name ?: "") }
    var code by remember { mutableStateOf(existing?.code ?: "") }
    var credits by remember { mutableStateOf((existing?.credits ?: 3).toString()) }
    var attended by remember { mutableStateOf((existing?.attended ?: 0).toString()) }
    var total by remember { mutableStateOf((existing?.total ?: 0).toString()) }
    var leaves by remember { mutableStateOf((existing?.leaves ?: 0).toString()) }
    AlertDialog(onDismissRequest = onClose, title = { Text(if (existing == null) "Add subject" else "Edit subject") },
        text = { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedTextField(name, { name = it }, label = { Text("Subject name") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(code, { code = it }, label = { Text("Code") }, modifier = Modifier.weight(1f), singleLine = true)
                OutlinedTextField(credits, { credits = it }, label = { Text("Credits") }, modifier = Modifier.weight(1f),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(attended, { attended = it }, label = { Text("Attended") }, modifier = Modifier.weight(1f),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
                OutlinedTextField(total, { total = it }, label = { Text("Total") }, modifier = Modifier.weight(1f),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
                OutlinedTextField(leaves, { leaves = it }, label = { Text("Leaves") }, modifier = Modifier.weight(1f),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), singleLine = true)
            }
        } },
        confirmButton = { Button(onClick = {
            if (name.isNotBlank()) {
                vm.upsertSubject(Subject(id = existing?.id ?: 0, name = name, code = code,
                    credits = credits.toIntOrNull() ?: 3, leaves = leaves.toIntOrNull() ?: 0,
                    baseAttended = attended.toIntOrNull() ?: 0, baseTotal = total.toIntOrNull() ?: 0))
                onClose()
            }
        }) { Text("Save") } },
        dismissButton = { TextButton(onClick = onClose) { Text("Cancel") } })
}

@Composable
fun SubjectDetailScreen(vm: AppViewModel, subjectId: Long, back: () -> Unit) {
    val summaries by vm.summaries.collectAsState()
    val records by vm.records.collectAsState()
    val profile by vm.profile.collectAsState()
    val s = summaries.firstOrNull { it.id == subjectId }
    var editing by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().padding(20.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        TopBar(s?.name ?: "Subject", back) {
            if (s != null) IconButton(onClick = { editing = true }) { Icon(Icons.Outlined.Edit, "Edit") }
        }
        if (s == null) { EmptyState("Subject nahi mila", "Shayad delete ho gaya hai."); return@Column }
        val target = Logic.targetFor(s.name, s.code, profile.basicTarget, s.targetOverride)
        PortalCard(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (s.total > 0) PercentRing(s.percent, target, 96)
                Spacer(Modifier.width(18.dp))
                Column {
                    Text("${s.attended}/${s.total} classes", style = MaterialTheme.typography.titleLarge)
                    Text("Target $target%${if (Logic.isDcpd(s.name, s.code)) " (DCPD)" else ""}", style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.height(8.dp))
                    val must = Logic.mustAttend(s.attended, s.total, target)
                    if (s.total == 0) Pill("Attendance unavailable", Palette.Orange)
                    else if (must > 0) Pill("Attend next $must in a row", Palette.Red)
                    else Pill("Safe to miss ${Logic.canMiss(s.attended, s.total, target)} classes", Palette.Green)
                }
            }
        }
        PortalCard(Modifier.fillMaxWidth()) {
            Text("Aaj ki attendance mark karo", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                val today = LocalDate.now().toString()
                Button(onClick = { vm.mark(s.id, today, "P"); vm.toast("Present marked") },
                    Modifier.weight(1f), colors = ButtonDefaults.buttonColors(containerColor = Palette.Green)) { Text("Present") }
                Button(onClick = { vm.mark(s.id, today, "A"); vm.toast("Absent marked") },
                    Modifier.weight(1f), colors = ButtonDefaults.buttonColors(containerColor = Palette.Red)) { Text("Absent") }
                OutlinedButton(onClick = { vm.mark(s.id, today, "C"); vm.toast("Cancelled marked") },
                    Modifier.weight(1f)) { Text("Cancelled") }
            }
        }
        val mine = records.filter { it.subjectId == s.id }
        if (mine.isNotEmpty()) PortalCard(Modifier.fillMaxWidth()) {
            Text("Recent records", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(8.dp))
            mine.take(10).forEach { r ->
                Row(Modifier.padding(vertical = 4.dp)) {
                    Text(r.date, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    Pill(when (r.status) { "P" -> "Present"; "A" -> "Absent"; else -> "Cancelled" },
                        when (r.status) { "P" -> Palette.Green; "A" -> Palette.Red; else -> Palette.Orange })
                }
            }
        }
        TextButton(onClick = { vm.deleteSubject(Subject(id = s.id, name = s.name, code = s.code)); back() }) {
            Text("Delete subject", color = Palette.Red)
        }
    }
    if (editing && s != null) SubjectDialog(vm, s) { editing = false }
}

@Composable
fun SettingsScreen(vm: AppViewModel, back: () -> Unit, go: (String) -> Unit) {
    val profile by vm.profile.collectAsState()
    var name by remember(profile.name) { mutableStateOf(profile.name) }
    var section by remember(profile.section) { mutableStateOf(profile.section) }
    var course by remember(profile.course) { mutableStateOf(profile.course) }
    var mentor by remember(profile.mentor) { mutableStateOf(profile.mentor) }
    var uid by remember(profile.uid) { mutableStateOf(profile.uid) }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var backupKey by remember { mutableStateOf("") }
    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        val key = backupKey
        backupKey = ""
        if (uri != null) scope.launch {
            val ok = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching {
                    val sealedData = com.aryan.custudentportal.domain.BackupEnvelope.seal(vm.exportJson(), key)
                    requireNotNull(context.contentResolver.openOutputStream(uri, "wt")).use {
                        it.write(sealedData.toByteArray())
                    }
                }.isSuccess
            }
            vm.toast(if (ok) "Encrypted backup saved" else "Backup failed")
        }
    }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        val key = backupKey
        backupKey = ""
        if (uri != null) scope.launch {
            val json = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching {
                    val data = requireNotNull(context.contentResolver.openInputStream(uri)).bufferedReader().use { it.readText() }
                    com.aryan.custudentportal.domain.BackupEnvelope.open(data, key)
                }.getOrNull()
            }
            if (json == null) vm.toast("Check backup and passphrase") else vm.importJson(json)
        }
    }
    Column(Modifier.fillMaxSize().padding(20.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        TopBar("Settings", back)
        PortalCard(Modifier.fillMaxWidth()) {
            Text("Profile", style = MaterialTheme.typography.titleLarge); Spacer(Modifier.height(12.dp))
            OutlinedTextField(name, { name = it }, label = { Text("Name") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(course, { course = it }, label = { Text("Course") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(section, { section = it }, label = { Text("Section") }, modifier = Modifier.weight(1f), singleLine = true)
                OutlinedTextField(uid, { uid = it }, readOnly = profile.uid.isNotBlank(), label = { Text("UID") }, modifier = Modifier.weight(1f), singleLine = true)
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(mentor, { mentor = it }, label = { Text("Mentor details") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Spacer(Modifier.height(14.dp))
            Button(onClick = {
                vm.saveProfile(profile.copy(name = name, section = section, course = course, mentor = mentor, uid = uid.trim()))
                vm.toast("Profile saved")
            }, Modifier.fillMaxWidth()) { Text("Save profile") }
        }
        PortalCard(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Dark theme", style = MaterialTheme.typography.titleMedium)
                    Text("Warm paper light theme bhi hai", style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Switch(profile.darkTheme, { vm.saveProfile(profile.copy(darkTheme = it)) })
            }
            Spacer(Modifier.height(14.dp))
            Text("Attendance target: ${profile.basicTarget}% (DCPD subjects 90%)", style = MaterialTheme.typography.titleMedium)
            Slider(profile.basicTarget.toFloat(), { vm.saveProfile(profile.copy(basicTarget = it.toInt())) },
                valueRange = 60f..95f, steps = 34)
        }
        SecuritySettingsCard(vm, go)
        PortalCard(Modifier.fillMaxWidth()) {
            Text("Data", style = MaterialTheme.typography.titleLarge); Spacer(Modifier.height(12.dp))
            Button(onClick = { go("sync") }, Modifier.fillMaxWidth()) { Text("CUIMS Sync") }
            Spacer(Modifier.height(10.dp))
            Text("Use a separate passphrase of at least 12 characters. Keep it for restore. Leave blank for old unencrypted imports.")
            OutlinedTextField(backupKey, { backupKey = it }, singleLine = true,
                label = { Text("Backup passphrase") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation())
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedButton(enabled = backupKey.trim().length >= 12, onClick = { exportLauncher.launch("cu-student-portal-backup.json") }, modifier = Modifier.weight(1f)) { Text("Export backup") }
                OutlinedButton(onClick = { importLauncher.launch("application/json") }, Modifier.weight(1f)) { Text("Import backup") }
            }
            Spacer(Modifier.height(10.dp))
            OutlinedButton(onClick = { vm.clearAll() }, Modifier.fillMaxWidth()) {
                Text("Clear academic records", color = Palette.Red)
            }
            Spacer(Modifier.height(10.dp))
            OutlinedButton(onClick = {
                android.webkit.CookieManager.getInstance().removeAllCookies(null)
                android.webkit.CookieManager.getInstance().flush()
                android.webkit.WebStorage.getInstance().deleteAllData()
                CuimsWebViewHolder.loadedOnce = false; CuimsWebViewHolder.webView?.loadUrl("about:blank")
                vm.saveProfile(profile.copy(loggedIn = false)); go("login")
            }, Modifier.fillMaxWidth()) { Text("Logout (data phone par rahega)") }
        }
        PortalCard(Modifier.fillMaxWidth()) {
            Text("About", style = MaterialTheme.typography.titleLarge); Spacer(Modifier.height(8.dp))
            Text("CU Student Portal v1.3 — offline-first student companion. Saara data is phone ke local database me rehta hai; sync sirf tumhare CUIMS login session se, tumhare tap par hota hai.",
                style = MaterialTheme.typography.bodyMedium)
        }
    }
}

@Composable
fun MoreScreen(vm: AppViewModel, back: () -> Unit, go: (String) -> Unit) {
    Column(Modifier.fillMaxSize().padding(20.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        TopBar("More", back)
        listOf(
            Triple(Icons.Outlined.Sync, "CUIMS Sync", "sync"),
            Triple(Icons.Outlined.TrendingUp, "Prediction", "prediction"),
            Triple(Icons.Outlined.Book, "Subjects", "subjects"),
            Triple(Icons.Outlined.Mail, "Messages", "module:messages"),
            Triple(Icons.Outlined.EventNote, "Date Sheet", "module:datesheet"),
            Triple(Icons.Outlined.PersonOff, "Leaves", "module:leaves"),
            Triple(Icons.Outlined.Campaign, "Notices", "module:notices"),
            Triple(Icons.Outlined.Payments, "Fees", "module:fees"),
            Triple(Icons.Outlined.Apartment, "Hostel & Mess", "module:hostel"),
            Triple(Icons.Outlined.Badge, "ID Card", "idcard"),
            Triple(Icons.Outlined.Settings, "Settings", "settings")
        ).forEach { (icon, label, dest) ->
            PortalCard(Modifier.fillMaxWidth(), onClick = { go(dest) }) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(icon, null, tint = Palette.BrandRedBright); Spacer(Modifier.width(14.dp))
                    Text(label, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                    Icon(Icons.Filled.ChevronRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}
