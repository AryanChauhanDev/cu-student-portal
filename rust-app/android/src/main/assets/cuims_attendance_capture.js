/* Read-only native-injected CUIMS attendance snapshot; evaluate only on explicit Review or Save. */
(function () {
  "use strict";
  const reject = error => JSON.stringify({ok: false, error});
  try {
    if (window !== window.top) return reject("not_main_frame");
    const origin = location.origin;
    if (origin !== "https://students.cuchd.in" && origin !== "https://uims.cuchd.in") {
      return reject("wrong_origin");
    }
    if (document.readyState === "loading") return reject("not_ready");
    // Detect credential/challenge surfaces by structure only. Never read field values.
    if (/(?:^|\/)[^\/]*(?:log[-_ ]?in|sign[-_ ]?in|captcha|password|auth)[^\/]*(?:\/|$)/i.test(location.pathname)
        || document.querySelector('input[type="password"],input[autocomplete="one-time-code"],'
          + 'input[id*="captcha" i],input[name*="captcha" i],input[aria-label*="captcha" i],'
          + 'input[placeholder*="captcha" i],input[id="uid" i],input[name="uid" i],'
          + 'input[id*="userid" i],input[name*="userid" i],input[autocomplete="username"]')) {
      return reject("sign_in");
    }

    const collapse = value => value.trim().replace(/\s+/gu, " ");
    const key = value => value.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
    const excluded = '[hidden],[inert],[aria-hidden="true"],details:not([open]),form,'
      + 'template,[contenteditable]:not([contenteditable="false"])';
    const interactive = 'input,textarea,select,iframe,frame,script,style,object,embed';
    function visible(element) {
      if (!element || !element.isConnected || !element.getClientRects().length || element.closest(excluded)) return false;
      for (let owner = element; owner; owner = owner.parentElement) {
        const style = getComputedStyle(owner);
        if (style.visibility !== "visible" || style.display === "none" || Number(style.opacity) === 0) return false;
      }
      return true;
    }
    function text(element, max) {
      if (!visible(element) || element.matches(interactive) || element.querySelector(interactive)) return null;
      const value = element.innerText;
      if (typeof value !== "string" || value.length > max * 2) return null;
      const normalized = collapse(value);
      return normalized.length <= max ? normalized : null;
    }

    const prompt = /^(?:(?:enter|type)\s+(?:your\s+)?(?:user\s*id|uid)|(?:enter|type|fill)\s+(?:(?:your|the)\s+)?(?:captcha(?:\s+code)?|verification\s+code)|(?:your\s+)?session\s+(?:has\s+)?expired|(?:please\s+)?sign\s+in\s+again)[.!:*]?\s*$/i;
    const headings = document.querySelectorAll("h1,h2,h3,h4,[role=heading],caption");
    if (headings.length > 100) return reject("capture_limit");
    const titles = [];
    for (const heading of headings) {
      const label = text(heading, 100);
      if (label === null) continue;
      if (prompt.test(label)) return reject("sign_in");
      titles.push({element: heading, label: key(label)});
    }
    const prompts = document.querySelectorAll("p,[role=alert],[role=status]");
    if (prompts.length > 500) return reject("capture_limit");
    for (const candidate of prompts) {
      const label = text(candidate, 100);
      if (label !== null && prompt.test(label)) return reject("sign_in");
    }
    const attendanceLabels = [
      "attendance", "myattendance", "attendanceoverview", "attendancesummary",
      "studentattendance", "subjectwiseattendance", "attendancesubjectwise",
      "attendancepercentage", "attendancerecord",
    ];
    if (!titles.some(title => attendanceLabels.includes(title.label))) return reject("attendance_page_unverified");
    function attendanceTable(table) {
      const caption = titles.find(title => title.element === table.caption);
      if (caption) return attendanceLabels.includes(caption.label);
      // An Attendance heading elsewhere on a dashboard does not authorize
      // the table under its next, unrelated section.
      for (let index = titles.length - 1; index >= 0; index--) {
        const heading = titles[index];
        if (heading.element.tagName === "CAPTION") continue;
        if (heading.element.compareDocumentPosition(table) & Node.DOCUMENT_POSITION_FOLLOWING) {
          return attendanceLabels.includes(heading.label);
        }
      }
      return false;
    }

    const idPattern = /^(?=[A-Za-z0-9-]*[0-9])[A-Za-z0-9][A-Za-z0-9-]{4,23}$/;
    const inlineId = /^(?:student\s+uid|student\s+university\s+id)\s*:\s*(.*)$/iu;
    const idLabels = new Set(["studentuid", "studentuniversityid"]);
    const ids = new Set();
    let unreadableId = false;
    const idElements = document.querySelectorAll("dt,th,td:first-child,td:nth-child(2),[role=rowheader],span,strong,b,p");
    if (idElements.length > 3000) return reject("capture_limit");
    function acceptId(value) {
      if (value === null || !idPattern.test(value)) unreadableId = true;
      else ids.add(value.toUpperCase());
    }
    for (const item of idElements) {
      // Do not treat an arbitrary ancestor concatenating multiple fields as an identity label.
      if (item.querySelector("td,th,dt,dd,p,div,span,strong,b")) continue;
      const label = text(item, 64);
      if (label === null) continue;
      const inline = inlineId.exec(label);
      // A trailing colon can label the adjacent visible value, not an empty UID.
      // A nonempty malformed inline value stays invalid even if a sibling exists.
      if (inline && inline[1]) {
        acceptId(inline[1]);
        continue;
      }
      if (!idLabels.has(key(label))) continue;
      let value = item.nextElementSibling;
      if (item.tagName === "DT" && value?.tagName !== "DD") value = null;
      if (item.tagName === "TH" && item.closest("thead")) {
        // In a wide grid a TH labels the value in the same column of the first
        // disclosed body row, never the neighboring heading.
        const table = item.closest("table");
        const first = table?.tBodies[0]?.rows[0];
        if (item.colSpan !== 1 || item.rowSpan !== 1
            || !first || first.cells.length !== item.parentElement.cells.length) {
          unreadableId = true;
          continue;
        }
        value = first.cells[item.cellIndex];
      }
      if (value?.matches("a,button,th,dt,label")) value = null;
      acceptId(text(value, 24));
    }
    if (ids.size !== 1 || unreadableId) return reject(ids.size > 1 || unreadableId ? "ambiguous_student_uid" : "missing_student_uid");

    const roles = Object.freeze({
      subject: ["subjectname","coursename","coursetitle","subjecttitle","papername","subjectdescription",
        "coursedescription","nameofsubject","nameofcourse","subject","course"],
      combined: ["subjectcodename","coursecodename","subjectcodeandname","coursecodeandname"],
      code: ["subjectcode","coursecode","code","papercode","subjectid","courseid"],
      present: ["present","attended","lecturesattended","classesattended","totallecturesattended",
        "totalclassesattended","totalpresent","totalattended","attendedlectures","attendedclasses",
        "lecturespresent","classespresent","nooflecturesattended","noofclassesattended","presentlectures"],
      total: ["total","held","delivered","totaldelivered","classesdelivered","totalclassesheld",
        "totallecturesdelivered","lecturesdelivered","totallectures","classesheld","lecturesheld",
        "totalclasses","conducted","lecturesconducted","classesconducted","totalclassesconducted",
        "totallecturesconducted","nooflectures","noofclasses","nooflecturesdelivered"],
      absent: ["absent","totalabsent","lecturesabsent","classesabsent","absentlectures","absentclasses"],
      percent: ["","percentage","attendance","attendancepercentage","attpercentage","attendancepercent",
        "percentageattendance","att"],
    });
    function columns(row) {
      if (!visible(row) || !row.cells.length || row.cells.length > 32) return null;
      const mapped = Object.create(null);
      let ambiguous = false;
      for (let index = 0; index < row.cells.length; index++) {
        const cell = row.cells[index];
        const label = text(cell, 80);
        if (!label) continue;
        const role = label.trim() === "%" ? "percent" :
          Object.keys(roles).find(name => roles[name].includes(key(label)) && key(label));
        if (!role) continue;
        if (mapped[role] !== undefined || cell.colSpan !== 1 || cell.rowSpan !== 1) ambiguous = true;
        mapped[role] = index;
      }
      const has = name => mapped[name] !== undefined;
      const names = Number(has("subject")) + Number(has("combined"));
      if (!names || (!has("total") && !has("percent"))
          || (!has("present") && !has("absent") && !has("percent"))) return null;
      if (names !== 1 || (has("total") !== (has("present") || has("absent")))) ambiguous = true;
      return {mapped, width: row.cells.length, ambiguous};
    }

    const tables = document.querySelectorAll("table");
    if (tables.length > 40) return reject("capture_limit");
    const choices = [];
    for (const table of tables) {
      if (!visible(table) || table.parentElement?.closest("table") || table.querySelector("table") || !attendanceTable(table)) continue;
      for (let index = 0; index < Math.min(table.rows.length, 12); index++) {
        const result = columns(table.rows[index]);
        if (!result) continue;
        if (result.ambiguous) return reject("ambiguous_attendance_table");
        choices.push({table, first: index + 1, ...result});
        break;
      }
    }
    if (choices.length !== 1) return reject(choices.length ? "ambiguous_attendance_table" : "attendance_table_missing");
    const {table, first, mapped, width} = choices[0];
    const has = name => mapped[name] !== undefined;
    const headers = [
      "Subject", ...(has("code") || has("combined") ? ["Course Code"] : []),
      ...(has("present") ? ["Present"] : []), ...(has("total") ? ["Total"] : []),
      ...(has("absent") ? ["Absent"] : []), ...(has("percent") ? ["Attendance %"] : []),
    ];
    const rows = [];
    let rejectedRows = 0;
    const maxRows = 200;
    const countPattern = /^[0-9]{1,9}$/;
    const percentPattern = /^(?:100(?:\.0{1,4})?|[0-9]{1,2}(?:\.[0-9]{1,4})?)\s*%?$/;
    const subjectPattern = /^(?=.*\p{L})[\p{L}\p{M}\p{N}\s().,&'’\/+\-–]{1,120}$/u;
    const codePattern = /^[A-Za-z0-9][A-Za-z0-9._\/\-– ]{0,31}$/u;
    for (let i = first; i < Math.min(table.rows.length, first + maxRows); i++) {
      const row = table.rows[i];
      if (!visible(row)) continue;
      if (row.cells.length !== width) { rejectedRows++; continue; }
      const get = (role, max) => {
        if (!has(role)) return "";
        const cell = row.cells[mapped[role]];
        return cell && cell.colSpan === 1 && cell.rowSpan === 1 ? text(cell, max) : null;
      };
      let name = get(has("combined") ? "combined" : "subject", 120);
      if (name !== null && /^(?:total|overall|grand\s+total|no\s+(?:data|records(?:\s+found)?)|loading)[. ]*$/i.test(name)) continue;
      if (columns(row)?.ambiguous === false) continue; // a repeated header, not a data row
      let code = get("code", 32);
      if (name && has("combined")) {
        const parts = /^([A-Za-z0-9][A-Za-z0-9\-–]{0,31})\s*(?::|\||\s[-–]\s)\s*(.+)$/u.exec(name);
        if (parts && /[0-9]/.test(parts[1])) { code = code || parts[1]; name = parts[2]; }
      }
      const present = get("present", 9);
      const total = get("total", 9);
      const absent = get("absent", 9);
      const percent = get("percent", 12);
      if (!name || !subjectPattern.test(name) || code === null || (code && !codePattern.test(code))
          || present === null || total === null || absent === null || percent === null
          || (has("present") && !countPattern.test(present)) || (has("total") && !countPattern.test(total))
          || (has("absent") && !countPattern.test(absent))
          || (percent ? !percentPattern.test(percent) : !has("total"))) {
        rejectedRows++; continue;
      }
      rows.push([
        name, ...(has("code") || has("combined") ? [code] : []),
        ...(has("present") ? [present] : []), ...(has("total") ? [total] : []),
        ...(has("absent") ? [absent] : []), ...(has("percent") ? [percent] : []),
      ]);
    }
    if (!rows.length) return reject("no_visible_attendance_rows");
    return JSON.stringify({
      ok: true, origin, studentUid: ids.values().next().value,
      tables: [{headers, rows}], truncated: table.rows.length > first + maxRows || rejectedRows > 0, rejectedRows,
    });
  } catch (_) {
    return reject("capture_failed");
  }
})()
