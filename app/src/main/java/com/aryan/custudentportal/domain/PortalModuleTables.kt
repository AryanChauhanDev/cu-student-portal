package com.aryan.custudentportal.domain

/** Module rows require an identified section and explicit table columns. */
internal object PortalModuleTables {
    data class Read(val recognized: Boolean, val items: List<ParsedModuleItem>, val incomplete: Boolean)

    fun read(kind: String, rows: List<List<String>>): Read {
        if (kind.isBlank()) return Read(false, emptyList(), false)
        for ((index, header) in rows.withIndex()) {
            val keys = header.map { it.lowercase().replace(Regex("[^a-z0-9]"), "") }
            fun col(vararg names: String) = keys.indexOfFirst { it in names }
            val title = when (kind) {
                "datesheet" -> col("subject", "subjectname", "course", "coursename", "coursetitle", "paper")
                "syllabus" -> col("topic", "unit", "chapter", "subject", "subjectname", "course", "coursename")
                "notices" -> col("notice", "noticetitle", "announcement", "subject", "title")
                "messages" -> col("message", "subject", "title", "messagetitle")
                "fees" -> col("feetype", "feehead", "head", "particulars", "description", "installment", "receiptno")
                "leaves" -> col("leavetype", "reason", "leavereason", "type", "leave")
                "hostel" -> col("hostel", "hostelname", "mess", "messname", "particulars", "service", "description")
                else -> -1
            }
            val date = col("date", "examdate", "posteddate", "receiveddate", "duedate", "paymentdate", "fromdate", "startdate",
                "applieddate", "applicationdate")
            val detail = col("details", "description", "message", "content", "sender", "faculty", "remarks",
                "room", "roomno", "allocatedroom", "enddate", "todate")
            val amount = col("amount", "feeamount", "totalamount", "fees")
            val paid = col("paid", "paidamount", "amountpaid", "paymentamount")
            val due = col("due", "dueamount", "balance", "balanceamount", "outstandingamount")
            val status = col("status", "leavestatus", "paymentstatus", "feestatus")
            val code = col("subjectcode", "coursecode", "papercode")
            val time = col("time", "examtime", "timing")
            if (title < 0 || (kind == "datesheet" && date < 0) ||
                (kind == "fees" && amount < 0 && paid < 0 && due < 0) ||
                (kind == "leaves" && date < 0 && detail < 0 && status < 0)) continue
            var incomplete = false
            val items = mutableListOf<ParsedModuleItem>()
            for (row in rows.drop(index + 1)) {
                fun cell(i: Int) = row.getOrNull(i).orEmpty().trim()
                val name = cell(title)
                if (name.isBlank() || name.equals(header[title], true) ||
                    name.lowercase() in setOf("total","grand total","no records found","no data","loading")) continue
                val rawDate = cell(date)
                val iso = CuimsParser.parseExamDate(rawDate).orEmpty()
                fun money(index: Int): Double? = cell(index).replace(Regex("(?i)₹|rs\\.?|inr|,|\\s"), "")
                    .toDoubleOrNull()?.takeIf { it.isFinite() && it >= 0 }
                val total = money(amount)
                val paidValue = money(paid)
                val dueValue = money(due)
                val rawAmountsValid = listOf(amount, paid, due).all { cell(it).isBlank() || money(it) != null }
                if ((kind == "datesheet" && iso.isBlank()) || (rawDate.isNotBlank() && iso.isBlank()) ||
                    !rawAmountsValid) {
                    incomplete = true
                    continue
                }
                val feeTotal = total ?: if (paidValue != null && dueValue != null) paidValue + dueValue else paidValue ?: dueValue
                val feePaid = paidValue ?: if (total != null && dueValue != null) total - dueValue else null
                if (kind == "fees" && (feeTotal == null ||
                        feePaid != null && feePaid !in 0.0..feeTotal ||
                        total != null && paidValue != null && dueValue != null && kotlin.math.abs(total - paidValue - dueValue) > 0.01)) {
                    incomplete = true
                    continue
                }
                val itemStatus = when {
                    kind != "fees" -> cell(status)
                    total == null && paidValue != null && dueValue == null -> "Paid receipt"
                    total == null && paidValue == null -> "Due amount only"
                    feePaid == null -> "Payment status unavailable"
                    else -> cell(status)
                }
                val itemTitle = if (cell(code).isNotBlank()) "$name (${cell(code)})" else name
                val body = listOf(cell(detail), cell(time)).filter { it.isNotBlank() && it != name }.distinct().joinToString(" · ")
                items += ParsedModuleItem(kind, itemTitle, body, iso, feeTotal ?: 0.0, feePaid, itemStatus)
            }
            return Read(true, items, incomplete)
        }
        return Read(false, emptyList(), false)
    }
}
