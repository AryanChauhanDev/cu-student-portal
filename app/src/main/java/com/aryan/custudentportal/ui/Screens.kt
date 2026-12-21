package com.aryan.custudentportal.ui

import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.aryan.custudentportal.data.*
import com.aryan.custudentportal.domain.Logic
import java.io.File
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import kotlin.math.cos
import kotlin.math.sin

// ---------- LOGIN ----------
@Composable
fun LoginScreen(vm: AppViewModel, onCuimsLogin: () -> Unit) {
    val profile by vm.profile.collectAsState()
    var uid by remember(profile.uid) { mutableStateOf(profile.uid) }
    Column(
        Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Spacer(Modifier.height(56.dp))
        // Original typographic monogram
        Box(Modifier.size(84.dp).clip(RoundedCornerShape(22.dp)).background(Palette.BrandRed), contentAlignment = Alignment.Center) {
            Text("CU", color = Color.White, fontSize = 34.sp, fontWeight = FontWeight.Bold, fontFamily = Inter)
        }
        Spacer(Modifier.height(20.dp))
        Text("CU Student Portal", style = MaterialTheme.typography.headlineMedium)
        Spacer(Modifier.height(6.dp))
        Text("Attendance, timetable, marks aur results —\nek jagah, hamesha updated.",
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(36.dp))
        PortalCard(Modifier.fillMaxWidth()) {
            Text("CUIMS se login karo", style = MaterialTheme.typography.titleLarge)
            Spacer(Modifier.height(4.dp))
            Text("Enter your UID. Use the key icon on the password page to opt into auto-fill. Complete CAPTCHA and submit yourself.",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.height(16.dp))
            OutlinedTextField(uid, { uid = it }, label = { Text("University UID") },
                singleLine = true, modifier = Modifier.fillMaxWidth(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text),
                supportingText = { Text("Saved on this phone. Tap Next if needed.") })
            Spacer(Modifier.height(14.dp))
            Button(onClick = {
                vm.startLogin(uid, onCuimsLogin)
            }, Modifier.fillMaxWidth().height(54.dp), enabled = uid.isNotBlank(), shape = RoundedCornerShape(14.dp)) {
                Icon(Icons.Filled.Lock, null); Spacer(Modifier.width(8.dp))
                Text("Login with CUIMS", style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

// ---------- HOME ----------
@Composable
fun HomeScreen(vm: AppViewModel, go: (String) -> Unit) {
    val profile by vm.profile.collectAsState()
    val summaries by vm.summaries.collectAsState()
    val records by vm.records.collectAsState()
    val results by vm.results.collectAsState()
    val lastSync by vm.lastAttendance.collectAsState()
    var sort by remember { mutableStateOf("Name") }
    var showSort by remember { mutableStateOf(false) }
    val hour = LocalTime.now().hour
    val greeting = when { hour < 12 -> "Good Morning"; hour < 17 -> "Good Afternoon"; else -> "Good Evening" }
    val cgpa = Logic.cgpa(results.map { Triple(it.gradePoint, it.credits, it.semester) })
    val sorted = when (sort) {
        "Lowest %" -> summaries.sortedBy { it.percent }
        "Credits" -> summaries.sortedByDescending { it.credits }
        else -> summaries.sortedBy { it.name }
    }
    val context = LocalContext.current
    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            val bytes = context.contentResolver.openInputStream(uri)?.readBytes()
            if (bytes != null && bytes.size < 4_000_000) {
                val f = File(context.filesDir, "profile_photo.jpg"); f.writeBytes(bytes)
                vm.saveProfile(profile.copy(photoPath = f.absolutePath))
            } else vm.toast("Photo bahut badi hai (max 4MB)")
        }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(58.dp).clip(CircleShape).background(Palette.BrandRed)
                    .clickable { photoPicker.launch("image/*") }
                    .semantics { contentDescription = "Profile photo, tap to change" }, contentAlignment = Alignment.Center) {
                    val bmp = remember(profile.photoPath) {
                        if (profile.photoPath.isNotBlank()) BitmapFactory.decodeFile(profile.photoPath) else null
                    }
                    if (bmp != null) Image(bmp.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                    else Text(profile.name.take(1).uppercase().ifBlank { "S" }, color = Color.White,
                        fontSize = 24.sp, fontWeight = FontWeight.Bold)
                }
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Text(greeting, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(profile.name.ifBlank { "Student" }, style = MaterialTheme.typography.headlineSmall)
                    if (profile.section.isNotBlank())
                        Text("Section: ${profile.section}", style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                IconButton(onClick = { go("subjects") }) { Icon(Icons.Filled.Add, "Add subject") }
                IconButton(onClick = { go("settings") }) { Icon(Icons.Outlined.Settings, "Settings") }
                IconButton(onClick = { go("more") }) { Icon(Icons.Filled.Menu, "More") }
            }
        }
        item {
            Enter(0) {
                PortalCard(Modifier.fillMaxWidth()) {
                    Row(verticalAlignment = Alignment.Top) {
                        Column(Modifier.weight(1f)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(Icons.Outlined.School, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                Spacer(Modifier.width(8.dp))
                                Text(profile.course.ifBlank { "Apna course Settings me set karo" },
                                    style = MaterialTheme.typography.titleMedium)
                            }
                            Spacer(Modifier.height(6.dp))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(Icons.Outlined.Person, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                Spacer(Modifier.width(8.dp))
                                Text(profile.mentor.ifBlank { "Mentor Details" }, style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            Text("CGPA", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(if (results.isEmpty()) "—" else "%.2f".format(cgpa),
                                    style = MaterialTheme.typography.headlineSmall,
                                    modifier = if (profile.cgpaHidden) Modifier.blur(10.dp) else Modifier)
                                IconButton(onClick = { vm.saveProfile(profile.copy(cgpaHidden = !profile.cgpaHidden)) },
                                    Modifier.size(36.dp)) {
                                    Icon(if (profile.cgpaHidden) Icons.Outlined.Visibility else Icons.Outlined.VisibilityOff,
                                        if (profile.cgpaHidden) "Show CGPA" else "Hide CGPA", Modifier.size(19.dp))
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(16.dp)); HorizontalDivider(color = MaterialTheme.colorScheme.outline); Spacer(Modifier.height(8.dp))
                    val actions = listOf(
                        Triple(Icons.Outlined.Mail, "Messages", "module:messages"),
                        Triple(Icons.Outlined.TrendingUp, "Prediction", "prediction"),
                        Triple(Icons.Outlined.EventNote, "Date Sheet", "module:datesheet"),
                        Triple(Icons.Outlined.PersonOff, "Leaves", "module:leaves"),
                        Triple(Icons.Outlined.Campaign, "Notices", "module:notices"),
                        Triple(Icons.Outlined.Payments, "Fees", "module:fees"),
                        Triple(Icons.Outlined.Apartment, "Hostel & Mess", "module:hostel"),
                        Triple(Icons.Outlined.Badge, "ID Card", "idcard")
                    )
                    actions.chunked(4).forEach { row ->
                        Row(Modifier.fillMaxWidth()) {
                            row.forEach { (icon, label, dest) ->
                                Column(Modifier.weight(1f).clip(RoundedCornerShape(12.dp))
                                    .clickable { go(dest) }.padding(vertical = 12.dp)
                                    .semantics { contentDescription = label },
                                    horizontalAlignment = Alignment.CenterHorizontally) {
                                    Icon(icon, null, Modifier.size(26.dp), tint = Palette.BrandRedBright)
                                    Spacer(Modifier.height(6.dp))
                                    Text(label, style = MaterialTheme.typography.labelMedium, maxLines = 1)
                                }
                            }
                        }
                    }
                }
            }
        }
        item {
            Row(verticalAlignment = Alignment.Bottom) {
                Column(Modifier.weight(1f)) {
                    Text("Your Subjects", style = MaterialTheme.typography.headlineSmall)
                    Text("${summaries.size} subjects · ${lastSync?.let { "synced " + relativeTime(it.at) } ?: "not refreshed"}",
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                TextButton(onClick = { go("autosync") }) {
                    Icon(Icons.Outlined.Sync, null, Modifier.size(18.dp)); Spacer(Modifier.width(4.dp)); Text("Auto Sync")
                }
                Box {
                    TextButton(onClick = { showSort = true }) {
                        Icon(Icons.Outlined.Tune, null, Modifier.size(18.dp)); Spacer(Modifier.width(4.dp)); Text("Filter")
                    }
                    DropdownMenu(showSort, { showSort = false }) {
                        listOf("Name", "Lowest %", "Credits").forEach { s ->
                            DropdownMenuItem(text = { Text(s) }, onClick = { sort = s; showSort = false })
                        }
                    }
                }
            }
        }
        if (sorted.isEmpty()) item {
            EmptyState("Koi subject nahi hai", "CUIMS sync karo ya manually subject add karo.", "CUIMS Sync") { go("sync") }
        }
        itemsIndexed(sorted, key = { _, s -> s.id }) { i, s ->
            Enter(i + 1) { SubjectCard(vm, s, records.filter { it.subjectId == s.id }.take(5).map { it.status }) { go("subject:${s.id}") } }
        }
    }
}

@Composable
fun SubjectCard(vm: AppViewModel, s: SubjectSummary, lastFive: List<String>, onClick: () -> Unit) {
    val profile by vm.profile.collectAsState()
    val target = Logic.targetFor(s.name, s.code, profile.basicTarget, s.targetOverride)
    val (canMiss, must) = com.aryan.custudentportal.domain.Forecast.predict(s.attended, s.total, target)
    PortalCard(Modifier.fillMaxWidth(), onClick) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(s.name, style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(4.dp))
                Text(listOf(s.code, "${s.credits} Credits", "${s.leaves} Leaves").filter { it.isNotBlank() }.joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Spacer(Modifier.height(10.dp))
                if (s.total == 0) Pill("Attendance data nahi hai", Palette.Orange)
                else if (must > 0) Pill("Attend next $must classes to reach $target%", Palette.Red)
                else Pill("Safe to miss $canMiss classes", Palette.Green)
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (s.total > 0) PercentRing(s.percent, target)
                    Spacer(Modifier.width(8.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        val dots = (lastFive + List(5) { "" }).take(5)
                        dots.forEach { st ->
                            Box(Modifier.size(8.dp).clip(RoundedCornerShape(2.dp)).background(
                                when (st) { "P" -> Palette.Green; "A" -> Palette.Red; else -> MaterialTheme.colorScheme.surfaceVariant }))
                        }
                    }
                }
                Spacer(Modifier.height(4.dp))
                if (s.total > 0) Text("${s.attended}/${s.total}", style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

// ---------- TIMETABLE ----------
@Composable
fun TimetableScreen(vm: AppViewModel, go: (String) -> Unit) {
    val slots by vm.slots.collectAsState()
    val summaries by vm.summaries.collectAsState()
    val lastSync by vm.lastTimetable.collectAsState()
    var now by remember { mutableStateOf(java.time.LocalDateTime.now()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = java.time.LocalDateTime.now()
            kotlinx.coroutines.delay(60000L - now.second * 1000L)
        }
    }
    val today = now.toLocalDate()
    val minute = now.hour * 60 + now.minute
    var day by remember(today) { mutableIntStateOf(today.dayOfWeek.value) }
    val dayNames = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
    val daySlots = slots.filter { it.dayOfWeek == day }.sortedBy { it.startMin }
    var editing by remember { mutableStateOf<Slot?>(null) }
    var adding by remember { mutableStateOf(false) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.CalendarMonth, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                Spacer(Modifier.width(8.dp))
                Text("${today.plusDays((day - today.dayOfWeek.value).toLong()).format(DateTimeFormatter.ofPattern("MMMM d"))}",
                    style = MaterialTheme.typography.titleLarge)
                Spacer(Modifier.width(10.dp)); if (day == today.dayOfWeek.value) Pill("TODAY", Palette.Green)
                Spacer(Modifier.weight(1f))
                IconButton(onClick = { adding = true }) { Icon(Icons.Filled.Add, "Add class") }
            }
            Text("${daySlots.size} classes scheduled · ${lastSync?.let { "synced " + relativeTime(it.at) } ?: "not refreshed"}",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.height(14.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                itemsIndexed(dayNames) { i, name ->
                    val d = i + 1; val count = slots.count { it.dayOfWeek == d }
                    val selected = day == d
                    val bg by animateColorAsState(if (selected) Palette.BrandRed else MaterialTheme.colorScheme.surface, label = "day")
                    Column(Modifier.width(62.dp).clip(RoundedCornerShape(16.dp)).background(bg)
                        .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(16.dp))
                        .clickable { day = d }.padding(vertical = 14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(name, fontWeight = FontWeight.SemiBold,
                            color = if (selected) Color.White else MaterialTheme.colorScheme.onSurface)
                        Spacer(Modifier.height(6.dp))
                        Box(Modifier.size(26.dp).clip(CircleShape)
                            .background(if (selected) Color.White.copy(alpha = 0.22f) else MaterialTheme.colorScheme.surfaceVariant),
                            contentAlignment = Alignment.Center) {
                            Text("$count", style = MaterialTheme.typography.labelMedium,
                                color = if (selected) Color.White else MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
        }
        if (daySlots.isEmpty()) item {
            EmptyState("Is din koi class nahi", "CUIMS sync karo ya + dabakar class add karo.", "CUIMS Sync") { go("sync") }
        }
        itemsIndexed(daySlots, key = { _, s -> s.id }) { i, slot ->
            val subj = summaries.firstOrNull { it.id == slot.subjectId }
            Enter(i) {
                PortalCard(Modifier.fillMaxWidth(), onClick = { editing = slot }) {
                    Row {
                        Column(Modifier.weight(1f)) {
                            Text(subj?.name ?: "Subject", style = MaterialTheme.typography.titleMedium)
                            if (day == today.dayOfWeek.value) {
                                if (minute in slot.startMin until slot.endMin) Pill("Now", Palette.Green)
                                else if (slot == daySlots.firstOrNull { it.startMin > minute }) Pill("Up next", Palette.BrandRed)
                            }
                            if (slot.teacher.isNotBlank()) {
                                Spacer(Modifier.height(3.dp))
                                Text(slot.teacher + if (slot.teacherCode.isNotBlank()) " (${slot.teacherCode})" else "",
                                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            Spacer(Modifier.height(8.dp))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(Icons.Outlined.Schedule, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                Spacer(Modifier.width(5.dp))
                                Text("${Logic.fmtTime(slot.startMin)} – ${Logic.fmtTime(slot.endMin)}",
                                    style = MaterialTheme.typography.bodySmall)
                                if (slot.room.isNotBlank()) {
                                    Spacer(Modifier.width(10.dp))
                                    Icon(Icons.Outlined.Place, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                    Spacer(Modifier.width(4.dp))
                                    Text(slot.room, style = MaterialTheme.typography.bodySmall)
                                }
                            }
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            if (slot.groupName.isNotBlank())
                                Text(slot.groupName, style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Spacer(Modifier.height(8.dp))
                            Pill(slot.type, when (slot.type.lowercase()) {
                                "practical", "lab" -> Palette.Green
                                "tutorial" -> Palette.Orange
                                else -> Palette.Blue
                            })
                        }
                    }
                }
            }
        }
    }
    if (adding || editing != null) {
        SlotDialog(vm, editing, day) { adding = false; editing = null }
    }
}

@Composable
fun SlotDialog(vm: AppViewModel, existing: Slot?, defaultDay: Int, onClose: () -> Unit) {
    val summaries by vm.summaries.collectAsState()
    var subjectId by remember { mutableLongStateOf(existing?.subjectId ?: summaries.firstOrNull()?.id ?: 0) }
    var day by remember { mutableIntStateOf(existing?.dayOfWeek ?: defaultDay) }
    var start by remember { mutableStateOf(existing?.let { "%02d:%02d".format(it.startMin / 60, it.startMin % 60) } ?: "09:00") }
    var end by remember { mutableStateOf(existing?.let { "%02d:%02d".format(it.endMin / 60, it.endMin % 60) } ?: "09:50") }
    var room by remember { mutableStateOf(existing?.room ?: "") }
    var teacher by remember { mutableStateOf(existing?.teacher ?: "") }
    var group by remember { mutableStateOf(existing?.groupName ?: "GP-A") }
    var type by remember { mutableStateOf(existing?.type ?: "Lecture") }
    AlertDialog(onDismissRequest = onClose, title = { Text(if (existing == null) "Add class" else "Edit class") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (summaries.isEmpty()) Text("Pehle ek subject add karo (Home → +).")
                summaries.forEach { s ->
                    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp))
                        .background(if (subjectId == s.id) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)
                        .clickable { subjectId = s.id }.padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        RadioButton(subjectId == s.id, { subjectId = s.id }); Text(s.name)
                    }
                }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun").forEachIndexed { i, n ->
                        FilterChip(day == i + 1, { day = i + 1 }, label = { Text(n) })
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(start, { start = it }, label = { Text("Start HH:MM") }, modifier = Modifier.weight(1f), singleLine = true)
                    OutlinedTextField(end, { end = it }, label = { Text("End HH:MM") }, modifier = Modifier.weight(1f), singleLine = true)
                }
                OutlinedTextField(room, { room = it }, label = { Text("Room / Block") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(teacher, { teacher = it }, label = { Text("Teacher") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(group, { group = it }, label = { Text("Group") }, modifier = Modifier.weight(1f), singleLine = true)
                    OutlinedTextField(type, { type = it }, label = { Text("Type") }, modifier = Modifier.weight(1f), singleLine = true)
                }
                if (existing != null) TextButton(onClick = { vm.deleteSlot(existing); onClose() }) {
                    Text("Delete class", color = Palette.Red)
                }
            }
        },
        confirmButton = {
            Button(onClick = {
                val sMin = Logic.parseTime(start); val eMin = Logic.parseTime(end)
                if (subjectId != 0L && sMin != null && eMin != null && eMin > sMin) {
                    vm.upsertSlot(Slot(id = existing?.id ?: 0, subjectId = subjectId, dayOfWeek = day,
                        startMin = sMin, endMin = eMin, room = room, teacher = teacher,
                        teacherCode = existing?.teacherCode ?: "", groupName = group, type = type))
                    onClose()
                } else vm.toast("Subject aur time check karo")
            }) { Text("Save") }
        },
        dismissButton = { TextButton(onClick = onClose) { Text("Cancel") } })
}

// ---------- MARKS ----------
@Composable
fun MarksScreen(vm: AppViewModel, go: (String) -> Unit) {
    val marks by vm.marksSummaries.collectAsState()
    val assessments by vm.assessments.collectAsState()
    val lastSync by vm.lastMarks.collectAsState()
    var expanded by remember { mutableLongStateOf(-1) }
    var selectedId by remember { mutableStateOf<Long?>(null) }
    var addingFor by remember { mutableStateOf<MarksSummary?>(null) }
    val withExams = marks.filter { it.exams > 0 }
    val syllabusItems = vm.modules.collectAsState().value.filter { it.kind == "syllabus" }
    val avg = Logic.radarAverage(withExams.map { it.percent })
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Performance Radar", style = MaterialTheme.typography.headlineSmall)
                    Text("Tap points for details · ${lastSync?.let { "synced " + relativeTime(it.at) } ?: "not refreshed"}",
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (withExams.isNotEmpty()) Pill("${"%.1f".format(avg)}% avg", Palette.BrandRedBright)
                IconButton(onClick = { go("autosync") }) { Icon(Icons.Outlined.Refresh, "Auto Sync from CUIMS") }
            }
        }
        item {
            PortalCard(Modifier.fillMaxWidth()) {
                if (withExams.size < 3) EmptyState("Marks data kam hai", "Kam se kam 3 subjects ke marks chahiye radar ke liye. CUIMS sync karo ya marks add karo.", "Auto Sync") { go("autosync") }
                else RadarChart(withExams) { selectedId = it.subjectId }
                withExams.firstOrNull { it.subjectId == selectedId }?.let { s ->
                    Spacer(Modifier.height(8.dp))
                    Text("${s.name}: ${"%.1f".format(s.percent)}% (${s.exams} exams)",
                        style = MaterialTheme.typography.titleMedium, color = Palette.BrandRedBright)
                }
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Pill("${marks.size} subjects", MaterialTheme.colorScheme.onSurfaceVariant)
                Pill("${assessments.size} exams", MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        if (syllabusItems.isNotEmpty()) {
            item {
                Text("Syllabus", style = MaterialTheme.typography.headlineSmall)
                Spacer(Modifier.height(4.dp))
                Text("Portal se auto-sync hua syllabus", style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            itemsIndexed(syllabusItems, key = { _, it -> "syllabus-${it.id}" }) { _, item ->
                PortalCard(Modifier.fillMaxWidth()) {
                    Text(item.title, style = MaterialTheme.typography.bodyMedium)
                    if (item.body.isNotBlank()) Text(item.body, style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        itemsIndexed(marks, key = { _, m -> "marks-${m.subjectId}" }) { i, m ->
            Enter(i) {
                PortalCard(Modifier.fillMaxWidth(), onClick = { expanded = if (expanded == m.subjectId) -1 else m.subjectId }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(m.name + if (m.code.isNotBlank()) " (${m.code})" else "",
                                style = MaterialTheme.typography.titleMedium)
                            Spacer(Modifier.height(4.dp))
                            Text(if (m.exams == 0 || m.maxMarks <= 0) "Marks unavailable" else "${m.exams} exams · ${"%.1f".format(m.percent)}%",
                                style = MaterialTheme.typography.bodySmall, color = Palette.BrandRedBright)
                        }
                        Icon(if (expanded == m.subjectId) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, null)
                    }
                    AnimatedVisibility(expanded == m.subjectId) {
                        Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            assessments.filter { it.subjectId == m.subjectId }.forEach { a ->
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(a.name, style = MaterialTheme.typography.bodyMedium)
                                        if (a.date.isNotBlank()) Text(a.date, style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                    Text("${trimNum(a.marks)}/${trimNum(a.maxMarks)} · ${"%.0f".format(if (a.maxMarks == 0.0) 0.0 else a.marks * 100 / a.maxMarks)}%",
                                        style = MaterialTheme.typography.labelLarge)
                                    IconButton(onClick = { vm.deleteAssessment(a) }, Modifier.size(36.dp)) {
                                        Icon(Icons.Outlined.Delete, "Delete", Modifier.size(18.dp), tint = Palette.Red)
                                    }
                                }
                            }
                            TextButton(onClick = { addingFor = m }) { Icon(Icons.Filled.Add, null); Text("Add marks") }
                        }
                    }
                }
            }
        }
    }
    addingFor?.let { m ->
        var name by remember { mutableStateOf("") }; var got by remember { mutableStateOf("") }; var max by remember { mutableStateOf("") }
        AlertDialog(onDismissRequest = { addingFor = null }, title = { Text("Add marks — ${m.name}") },
            text = { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(name, { name = it }, label = { Text("Exam name (MST-1, Quiz…)") }, singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(got, { got = it }, label = { Text("Marks") }, modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true)
                    OutlinedTextField(max, { max = it }, label = { Text("Out of") }, modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true)
                } } },
            confirmButton = { Button(onClick = {
                val g = got.toDoubleOrNull(); val mx = max.toDoubleOrNull()
                if (name.isNotBlank() && g != null && mx != null && mx > 0) {
                    vm.upsertAssessment(Assessment(subjectId = m.subjectId, name = name, marks = g, maxMarks = mx,
                        date = LocalDate.now().toString())); addingFor = null
                } else vm.toast("Saare fields sahi bharo")
            }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { addingFor = null }) { Text("Cancel") } })
    }
}

fun trimNum(d: Double): String = if (d == d.toLong().toDouble()) d.toLong().toString() else "%.1f".format(d)

@Composable
fun RadarChart(data: List<MarksSummary>, onTap: (MarksSummary) -> Unit) {
    val progress by animateFloatAsState(1f, tween(1000, easing = FastOutSlowInEasing), label = "radar")
    val line = MaterialTheme.colorScheme.outline
    val fill = Palette.BrandRedBright
    val labelColor = MaterialTheme.colorScheme.onSurfaceVariant
    Box(Modifier.fillMaxWidth().aspectRatio(1.05f)
        .pointerInput(data) {
            detectTapGestures { tap ->
                val cx = size.width / 2f; val cy = size.height / 2f; val r = minOf(cx, cy) * 0.72f
                var best: MarksSummary? = null; var bestDist = Float.MAX_VALUE
                data.forEachIndexed { i, m ->
                    val ang = Math.toRadians(-90.0 + 360.0 * i / data.size)
                    val px = cx + r * (m.percent / 100f).toFloat() * cos(ang).toFloat()
                    val py = cy + r * (m.percent / 100f).toFloat() * sin(ang).toFloat()
                    val d = (tap.x - px) * (tap.x - px) + (tap.y - py) * (tap.y - py)
                    if (d < bestDist) { bestDist = d; best = m }
                }
                best?.let(onTap)
            }
        }) {
        Canvas(Modifier.fillMaxSize()) {
            val cx = size.width / 2; val cy = size.height / 2; val r = minOf(cx, cy) * 0.72f
            val n = data.size
            fun pt(i: Int, frac: Float): Offset {
                val ang = Math.toRadians(-90.0 + 360.0 * i / n)
                return Offset(cx + r * frac * cos(ang).toFloat(), cy + r * frac * sin(ang).toFloat())
            }
            for (ring in 1..4) {
                val path = Path()
                for (i in 0 until n) { val p = pt(i, ring / 4f); if (i == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y) }
                path.close(); drawPath(path, line.copy(alpha = 0.55f), style = Stroke(1.dp.toPx()))
            }
            for (i in 0 until n) drawLine(line.copy(alpha = 0.4f), Offset(cx, cy), pt(i, 1f), 1.dp.toPx())
            val poly = Path()
            data.forEachIndexed { i, m ->
                val p = pt(i, (m.percent / 100f).toFloat() * progress)
                if (i == 0) poly.moveTo(p.x, p.y) else poly.lineTo(p.x, p.y)
            }
            poly.close()
            drawPath(poly, fill.copy(alpha = 0.18f))
            drawPath(poly, fill, style = Stroke(2.5.dp.toPx()))
            data.forEachIndexed { i, m ->
                drawCircle(fill, 4.5.dp.toPx(), pt(i, (m.percent / 100f).toFloat() * progress))
            }
        }
        // Labels around
        data.forEachIndexed { i, m ->
            val ang = Math.toRadians(-90.0 + 360.0 * i / data.size)
            val fx = 0.5f + 0.44f * cos(ang).toFloat(); val fy = 0.5f + 0.44f * sin(ang).toFloat()
            Column(Modifier.fillMaxSize().wrapContentSize(Alignment.TopStart)
                .offset(x = (fx * 320 - 40).dp, y = (fy * 320 - 18).dp).width(80.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                Text(m.name.take(9) + if (m.name.length > 9) "…" else "", style = MaterialTheme.typography.labelSmall,
                    color = labelColor, maxLines = 1)
                Text("${m.percent.toInt()}%", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

// ---------- RESULT ----------
@Composable
fun ResultScreen(vm: AppViewModel, go: (String) -> Unit) {
    val results by vm.results.collectAsState()
    val semesters = (results.map { it.semester }.distinct().sorted() + listOf(0)).distinct()
    var sem by remember { mutableIntStateOf(0) }
    // Data aate hi latest semester khud select ho — warna Sem 0 empty dikhta tha.
    LaunchedEffect(results) {
        if (results.isNotEmpty() && results.none { it.semester == sem })
            sem = results.maxOf { it.semester }
    }
    var semMenu by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }
    val semResults = results.filter { it.semester == sem }
    val sgpa = Logic.cgpa(semResults.map { Triple(it.gradePoint, it.credits, it.semester) })
    val cgpa = Logic.cgpa(results.map { Triple(it.gradePoint, it.credits, it.semester) })
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Box {
                    OutlinedButton(onClick = { semMenu = true }, shape = RoundedCornerShape(14.dp)) {
                        Text("Semester"); Icon(Icons.Filled.ArrowDropDown, null)
                    }
                    DropdownMenu(semMenu, { semMenu = false }) {
                        semesters.forEach { s ->
                            DropdownMenuItem(text = { Text(if (s == 0) "Current (Sem 0)" else "Semester $s") },
                                onClick = { sem = s; semMenu = false })
                        }
                    }
                }
                Pill(if (sem == 0) "Sem 0" else "Sem $sem", Palette.BrandRedBright)
                Spacer(Modifier.weight(1f))
                IconButton(onClick = { adding = true }) { Icon(Icons.Filled.Add, "Add result") }
                IconButton(onClick = { go("sync") }) { Icon(Icons.Outlined.Refresh, "Sync") }
            }
        }
        if (semResults.isEmpty()) {
            item {
                Spacer(Modifier.height(40.dp))
                EmptyState("No Semester Results Yet",
                    "Results will appear here once published by your university.\n\n• Semester-wise grades & SGPA\n• CGPA progression over semesters\n• Pull down / sync to check for updates",
                    "Sync from CUIMS") { go("sync") }
            }
        } else {
            item {
                PortalCard(Modifier.fillMaxWidth()) {
                    Row {
                        Column(Modifier.weight(1f)) {
                            Text("SGPA", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text("%.2f".format(sgpa), style = MaterialTheme.typography.headlineMedium)
                        }
                        Column(Modifier.weight(1f)) {
                            Text("CGPA", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text("%.2f".format(cgpa), style = MaterialTheme.typography.headlineMedium, color = Palette.BrandRedBright)
                        }
                    }
                    // CGPA progression bars
                    val bySem = results.groupBy { it.semester }.toSortedMap()
                    if (bySem.size > 1) {
                        Spacer(Modifier.height(16.dp))
                        Text("CGPA progression", style = MaterialTheme.typography.labelLarge)
                        Spacer(Modifier.height(8.dp))
                        Row(Modifier.fillMaxWidth().height(90.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.Bottom) {
                            var runCr = 0; var runPts = 0.0
                            bySem.forEach { (s, list) ->
                                runCr += list.sumOf { it.credits }; runPts += list.sumOf { it.gradePoint * it.credits }
                                val v = if (runCr == 0) 0.0 else runPts / runCr
                                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                                    Text("%.2f".format(v), style = MaterialTheme.typography.labelSmall)
                                    Spacer(Modifier.height(4.dp))
                                    Box(Modifier.fillMaxWidth().height((v / 10 * 60).dp.coerceAtLeast(6.dp))
                                        .clip(RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp)).background(Palette.BrandRedBright))
                                    Text("S$s", style = MaterialTheme.typography.labelSmall)
                                }
                            }
                        }
                    }
                }
            }
            itemsIndexed(semResults, key = { _, r -> r.id }) { i, r ->
                Enter(i) {
                    PortalCard(Modifier.fillMaxWidth()) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(r.subjectName, style = MaterialTheme.typography.titleMedium)
                                Text(listOf(r.code, "${r.credits} Credits").filter { it.isNotBlank() }.joinToString(" · "),
                                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            Column(horizontalAlignment = Alignment.End) {
                                Text(r.grade.ifBlank { "—" }, style = MaterialTheme.typography.titleLarge, color = Palette.BrandRedBright)
                                Text("%.1f pts".format(r.gradePoint), style = MaterialTheme.typography.labelMedium)
                            }
                            IconButton(onClick = { vm.deleteResult(r) }, Modifier.size(36.dp)) {
                                Icon(Icons.Outlined.Delete, "Delete", Modifier.size(18.dp), tint = Palette.Red)
                            }
                        }
                    }
                }
            }
        }
    }
    if (adding) {
        var name by remember { mutableStateOf("") }; var grade by remember { mutableStateOf("") }
        var gp by remember { mutableStateOf("") }; var semIn by remember { mutableStateOf(if (sem == 0) "1" else sem.toString()) }
        AlertDialog(onDismissRequest = { adding = false }, title = { Text("Add semester result") },
            text = { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(semIn, { semIn = it }, label = { Text("Semester") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
                OutlinedTextField(name, { name = it }, label = { Text("Subject name") }, singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(grade, { grade = it }, label = { Text("Grade") }, modifier = Modifier.weight(1f), singleLine = true)
                    OutlinedTextField(gp, { gp = it }, label = { Text("Grade point") }, modifier = Modifier.weight(1f),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true)
                } } },
            confirmButton = { Button(onClick = {
                if (name.isNotBlank()) {
                    vm.upsertResult(SemesterResult(semester = semIn.toIntOrNull() ?: 1, subjectName = name,
                        grade = grade, gradePoint = gp.toDoubleOrNull() ?: 0.0)); adding = false
                }
            }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { adding = false }) { Text("Cancel") } })
    }
}
