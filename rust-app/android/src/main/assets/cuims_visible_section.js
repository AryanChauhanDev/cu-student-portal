/* Static official section capture/link/identity are read-only. The explicit
   Auto Sync menu-link mode may open one ordinary visible <details> academic
   navigation disclosure. This code never clicks, submits, fetches or reads
   hidden records. Actual GET navigation requires separate native validation. */
(function (action, section, expectedOrigin) {
  "use strict";
  const reject = error => JSON.stringify({ok: false, error});
  try {
    if (window !== window.top) return reject("not_main_frame");
    const origin = location.origin;
    if (!["https://students.cuchd.in", "https://uims.cuchd.in"].includes(origin) || expectedOrigin !== origin) return reject("wrong_origin");
    if (document.readyState === "loading") return reject("not_ready");
    const headingsBySection = {
      profile: ["profile","myprofile","studentprofile","studentdetails","personaldetails"],
      attendance: ["attendance","myattendance","attendanceoverview","attendancesummary","studentattendance",
        "subjectwiseattendance","attendancesubjectwise","attendancepercentage","attendancerecord"],
      timetable: ["timetable","classtimetable","weeklytimetable"],
      marks: ["marks","internalmarks","assessmentmarks","continuousassessment","internalassessment","sessionalmarks","sessional","mstmarks","subjectwisemarks"],
      syllabus: ["syllabus","coursecontent","courseplan"],
      result: ["result","results","semesterresult","semesterwiseresult","gradecard","marksheet","examinationresult","academicresult","semestergradecard"],
      "date-sheet": ["datesheet","examschedule","admitcard"],
      notices: ["notices","notice","announcements"],
      messages: ["messages","inbox"],
      fees: ["fees","fee","feedetails","feestatus","feereceipt","paymenthistory"],
      leaves: ["leaves","leave","leavestatus","leavehistory"],
      "hostel-mess": ["hostel","mess","hostelandmess","hosteldetails","messdetails"],
    };
    const identityOnly = action === "identity";
    if (!identityOnly && (typeof section !== "string" || !Object.hasOwn(headingsBySection, section) ||
        (action !== "capture" && action !== "link" && action !== "menu-link"))) return reject("wrong_section");
    const keys = identityOnly ? [] : headingsBySection[section];
    const prompt = /^(?:(?:enter|type)\s+(?:your\s+)?(?:user\s*id|uid)|(?:enter|type|fill)\s+(?:(?:your|the)\s+)?(?:captcha(?:\s+code)?|verification\s+code)|(?:your\s+)?session\s+(?:has\s+)?expired|(?:please\s+)?sign\s+in\s+again)[.!:*]?\s*$/i;
    const loginSelector = 'input[type="password"],input[autocomplete="one-time-code"],input[id*="captcha" i],input[name*="captcha" i],'
      + 'input[aria-label*="captcha" i],input[placeholder*="captcha" i],input[id="uid" i],input[name="uid" i],'
      + 'input[id*="userid" i],input[name*="userid" i],input[autocomplete="username"]';
    const authPath = /(?:^|\/)[^\/]*(?:log[-_ ]?in|sign[-_ ]?in|captcha|password|auth)[^\/]*(?:\/|$)/i;
    if (authPath.test(location.pathname)) return reject("sign_in");
    const excluded = '[hidden],[inert],[aria-hidden="true"],details:not([open]),template,[contenteditable]:not([contenteditable="false"])';
    const controls = "input,textarea,select,iframe,frame,script,style,object,embed,button,form";
    const clean = value => value.trim().replace(/\s+/gu, " ");
    const key = value => value.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
    function visible(element) {
      if (!element || !element.isConnected || !element.getClientRects().length || element.closest(excluded)) return false;
      const view = element.ownerDocument.defaultView;
      if (!view) return false;
      for (let node = element; node; node = node.parentElement) {
        const style = view.getComputedStyle(node);
        if (style.visibility !== "visible" || style.display === "none" || Number(style.opacity) === 0) return false;
      }
      return true;
    }
    // Server fields and inactive UI templates can remain in the authenticated
    // DOM. A real rendered or focused credential control still blocks capture.
    // Do not use content visibility here: aria-hidden does not make an input
    // visually hidden, and a descendant can override inherited visibility.
    function isActiveCredentialControl(input, doc) {
      if (!input.isConnected || input.type === "hidden") return false;
      if (doc.activeElement === input) return true;
      const view = doc.defaultView;
      if (!view || ![...input.getClientRects()].some(rect => rect.width > 0 && rect.height > 0) ||
          view.getComputedStyle(input).visibility !== "visible") return false;
      for (let node = input; node; node = node.parentElement) {
        const style = view.getComputedStyle(node);
        if (style.display === "none" || Number(style.opacity) === 0) return false;
      }
      return true;
    }
    function text(element, max) {
      if (!visible(element) || element.matches(controls) || element.querySelector(controls)) return null;
      const value = element.innerText;
      if (typeof value !== "string" || value.length > max * 2) return null;
      const normalized = clean(value);
      return normalized.length <= max && !/[\u0000-\u001f\u007f]/u.test(normalized) ? normalized : null;
    }
    const docs = [document];
    const frames = document.querySelectorAll("iframe,frame");
    if (frames.length > 16) return reject("capture_limit");
    for (const frame of frames) {
      if (!visible(frame)) continue;
      try {
        // Explicit inherited srcdoc origins must be browser-readable and
        // equal in Window.origin; opaque sandboxed or foreign content fails.
        const view = frame.contentWindow;
        const child = frame.contentDocument;
        if (!view || !child || child === document || view.origin !== origin) continue;
        if (authPath.test(view.location.pathname)) return reject("sign_in");
        if (!docs.includes(child)) docs.push(child);
      } catch (_) { /* foreign, opaque or still uncommitted */ }
    }
    if (docs.length > 5) return reject("capture_limit");
    const contexts = [];
    const uid = /^(?=[A-Za-z0-9-]*[0-9])[A-Za-z0-9][A-Za-z0-9-]{4,23}$/;
    const uidLabels = new Set(["studentuid","studentuniversityid"]);
    const observedIds = new Set();
    let ambiguousUid = false;
    let mainIdentity=false;
    function idValue(value,doc) {
      if (value === null || !uid.test(value)) ambiguousUid = true;
      else { observedIds.add(value.toUpperCase()); if(doc===document) mainIdentity=true; }
    }
    for (const doc of docs) {
      const credentials = doc.querySelectorAll(loginSelector);
      if (credentials.length > 500) return reject("capture_limit");
      if ([...credentials].some(input => isActiveCredentialControl(input, doc))) return reject("sign_in");
      const elems = doc.querySelectorAll("h1,h2,h3,h4,[role=heading],caption,p,[role=alert],[role=status]");
      if (elems.length > 500) return reject("capture_limit");
      const headings = [];
      for (const element of elems) {
        const value = text(element, 100);
        if (value === null) continue;
        if (prompt.test(value)) return reject("sign_in");
        if (element.matches("h1,h2,h3,h4,[role=heading],caption")) headings.push({element, label:key(value)});
      }
      contexts.push({doc, headings});
      // A disclosed child may still block a written action with a human
      // challenge, but can never supply final confirmation of the account.
      if (identityOnly && doc !== document) continue;
      const idNodes = doc.querySelectorAll("dt,th,td:first-child,td:nth-child(2),[role=rowheader],span,strong,b,p");
      if (idNodes.length > 3000) return reject("capture_limit");
      for (const node of idNodes) {
        if (node.querySelector("td,th,dt,dd,p,div,span,strong,b")) continue;
        const label = text(node, 64);
        if (label === null) continue;
        const inline = /^(?:student\s+uid|student\s+university\s+id)\s*:\s*(.*)$/iu.exec(label);
        // A trailing colon can label a separate visible value in the same row.
        // A nonempty malformed inline value must still reject, not fall through.
        if (inline && inline[1]) { idValue(inline[1],doc); continue; }
        if (!uidLabels.has(key(label))) continue;
        let value = node.nextElementSibling;
        if (node.tagName === "DT" && value?.tagName !== "DD") value = null;
        if (node.tagName === "TH" && (node.closest("thead") || node.nextElementSibling?.tagName === "TH" || node.getAttribute("scope") === "col")) {
          const row = node.closest("table")?.rows[node.parentElement.rowIndex+1];
          if (node.colSpan !== 1 || node.rowSpan !== 1 || !row || row.cells.length !== node.parentElement.cells.length) {
            ambiguousUid = true; continue;
          }
          value = row.cells[node.cellIndex];
        }
        if (value?.matches("a,button,th,dt,label")) value = null;
        idValue(text(value,24),doc);
      }
    }
    if (observedIds.size > 1 || ambiguousUid) return reject("ambiguous_student_uid");
    // A visible same-origin child can add matching academic evidence, but it
    // cannot authenticate the main page or select an account for a write.
    if (!mainIdentity || !observedIds.size) return reject("missing_student_uid");
    const studentUid = observedIds.values().next().value;
    if (identityOnly) return JSON.stringify({ok:true, origin, studentUid});
    if (action === "link" || action === "menu-link") {
      function openAcademicNavigation() {
        if(action!=="menu-link" || !mainIdentity) return false;
        // Only a native HTML summary can be opened here. Never dispatch a
        // synthetic click, call a custom widget handler, or submit site forms.
        const candidates=document.querySelectorAll("nav details:not([open]),[role=navigation] details:not([open])");
        if(candidates.length>12) return false;
        const matches=[];
        for(const details of candidates){
          const nav=details.closest("nav,[role=navigation]");
          if(!nav || !visible(nav) || details.parentElement?.closest(excluded) || details.closest("form")) continue;
          const summary=details.firstElementChild;
          if(!summary || summary.tagName!=="SUMMARY" || !summary.getClientRects().length ||
                summary.matches('[hidden],[inert],[aria-hidden=true]')) continue;
          const descendants=details.querySelectorAll("*");
          if(descendants.length>100 || ![...descendants].every(e=>["SUMMARY","UL","OL","LI","SPAN","DIV","P","A","STRONG","B","EM","NAV"].includes(e.tagName))) continue;
          if([details,...descendants].some(e=>[...e.attributes].some(a=>/^on/i.test(a.name)) ||
              e.hasAttribute("contenteditable") || e.hasAttribute("src") || e.hasAttribute("srcset"))) continue;
          if(summary.querySelector("a,button,input,select,textarea") || summary.innerText.length>80) continue;
          let shown=true;
          for(let node=summary;node;node=node.parentElement){
            const st=getComputedStyle(node);
            if(st.display==="none" || st.visibility!=="visible" || Number(st.opacity)===0){shown=false;break;}
          }
          if(!shown || !["academics","academicmenu","academicservices","studentacademics"].includes(key(clean(summary.innerText)))) continue;
          matches.push(details);
        }
        if(matches.length!==1) return false;
        matches[0].open=true; return matches[0].open===true;
      }
      // Never execute href, onclick or data handlers. Return one bounded
      // same-origin academic GET path; Android must validate it again.
      const routes = new Set();
      for(let attempt=0;attempt<2;attempt++) {
      for (const {doc} of contexts) {
        const links = doc.querySelectorAll('a[href],button[type="button" i][data-href],button[type="button" i][data-url]');
        if (links.length > 600) return reject("capture_limit");
        for (const link of links) {
          // A Web Forms layout may wrap the whole dashboard. An anchor still
          // supplies a static destination. Never invoke a handler or submit the form.
          const button = link.tagName === "BUTTON";
          if (!visible(link) || link.matches(':disabled,[aria-disabled="true"],[download],[onclick],[formaction]') ||
              link.querySelector(controls) || link.target && link.target !== "_self") continue;
          if (button && (link.type !== "button" || link.hasAttribute("data-href") === link.hasAttribute("data-url"))) continue;
          const label = clean(link.innerText || link.getAttribute("aria-label") || "");
          if (!label || label.length > 80 || !keys.includes(key(label))) continue;
          const attr = button ? link.getAttribute("data-href") || link.getAttribute("data-url") : link.getAttribute("href");
          if (!attr || attr.length > 180 || /[\\%?#\s]/u.test(attr) || attr.startsWith("//")) continue;
          let target;
          try { target = new URL(attr, doc.URL.startsWith("https://") ? doc.URL : origin + "/"); }
          catch (_) { continue; }
          if (target.origin !== origin || target.username || target.password || target.hash || target.search ||
              !/^\/[A-Za-z0-9_\/.-]{1,150}$/u.test(target.pathname) || target.pathname.includes("//")) continue;
          const parts = target.pathname.toLowerCase().split("/").filter(Boolean);
          const stem = key(parts.pop()?.replace(/\.aspx$/u, "") || "");
          const readonlyKeys = section === "fees" ? ["feedetails","feestatus","feereceipt","paymenthistory"]
            : section === "leaves" ? ["leavestatus","leavehistory"]
            : section === "date-sheet" ? ["datesheet","examschedule"]
            : section === "marks" ? keys.filter(name => name !== "sessional") : keys;
          if (!readonlyKeys.includes(stem) || parts.length > 4 ||
              parts.some(part => !["student","students","basicstudent","portal","academics","academic","studentservices","services","examination"].includes(part)))
            continue;
          routes.add(target.pathname);
        }
      }
      if(routes.size || attempt!==0 || !openAcademicNavigation()) break;
      }
      if (routes.size > 1) return reject("ambiguous_section");
      if (!routes.size) return reject("section_unavailable");
      return JSON.stringify({ok:true, origin, studentUid, section, route:routes.values().next().value});
    }

    function inSection(element, headings) {
      const cap = element.tagName === "TABLE" && headings.find(h => h.element === element.caption);
      if (cap) return keys.includes(cap.label);
      for (let i = headings.length - 1; i >= 0; i--) {
        if (headings[i].element.tagName === "CAPTION") continue;
        if (headings[i].element.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING)
          return keys.includes(headings[i].label);
      }
      return false;
    }
    if (!contexts.some(entry => entry.headings.some(heading => keys.includes(heading.label)))) {
      return reject(document.querySelector('[aria-busy="true"]') ? "not_ready" : "wrong_section");
    }

    const subject = ["subject","subjectname","course","coursename","coursetitle","subjecttitle","papername",
      "subjectdescription","coursedescription","nameofsubject","nameofcourse","subjectcodename","coursecodename",
      "subjectcodeandname","coursecodeandname"];
    const codes = ["subjectcode","coursecode","code","papercode","subjectid","courseid"];
    const semester = ["semester","sem"];
    const shapes = {
      attendance: {"Subject":subject,"Course Code":codes,"Present":["present","attended","classesattended","lecturesattended",
        "totalpresent","totalattended","totalclassesattended","totallecturesattended","attendedlectures","attendedclasses",
        "lecturespresent","classespresent","nooflecturesattended","noofclassesattended","presentlectures"],
        "Total":["total","held","delivered","totaldelivered","classesdelivered","totalclassesheld","totallecturesdelivered",
        "lecturesdelivered","totallectures","classesheld","lecturesheld","totalclasses","conducted","lecturesconducted",
        "classesconducted","totalclassesconducted","totallecturesconducted","nooflectures","noofclasses","nooflecturesdelivered"],
        "Absent":["absent","totalabsent","lecturesabsent","classesabsent","absentlectures","absentclasses"],
        "Attendance %":["attendance","percentage","attendancepercentage","attpercentage","attendancepercent","percentageattendance","att"]},
      timetable: {"Subject":subject,"Course Code":codes,"Day":["day","weekday","dayofweek"],
        "Time Slot":["time","timing","timeslot","classtime"],"Start Time":["start","starttime","from","fromtime"],
        "End Time":["end","endtime","to","totime"],"Room":["room","roomno","venue","classroom"],
        "Teacher":["teacher","faculty","teachername","facultyname"],"E-Code":["ecode","teachercode","facultycode","teacherecode"],
        "Group":["group","groupname","subgroup","batch"],"Class Type":["type","classtype","sessiontype"],"Semester":semester},
      marks: {"Subject":subject,"Course Code":codes,"Exam Name":["exam","examname","examtype","assessment","assessmentname",
        "component","testname","assessmenttype","componentname","examcomponent","examination"],
        "Exam ID":["examid","assessmentid","componentid","assessmentcode"],
        "Marks Obtained":["obtained","marksobtained","obtainedmarks","score","marks","securedmarks","markssecured","obtainedscore","marksawarded"],
        "Max Marks":["maxmarks","maximummarks","max","maximum","totalmarks","outof","maximumscore","maxscore"],"Semester":semester},
      result: {"Subject":subject,"Course Code":codes,"Grade":["grade","lettergrade"],"Grade Point":["gradepoint","gradepoints","gp"],
        "Credits":["credit","credits","coursecredits","creditvalue"],"Semester":semester},
      syllabus: {"Topic":["topic","unit","chapter","subject","subjectname","course","coursename"],"Course Code":codes,
        "Details":["details","description","content","remarks"],"Date":["date"]},
      "date-sheet": {"Subject":["subject","subjectname","course","coursename","coursetitle","paper"],"Course Code":codes,
        "Exam Date":["date","examdate"],"Exam Time":["time","examtime","timing"],"Room":["room","roomno","allocatedroom"],
        "Seat Number":["seat","seatno","seatnumber"]},
      notices: {"Notice Title":["notice","noticetitle","announcement","subject","title"],"Posted Date":["date","posteddate"],
        "Details":["details","description","content","remarks"],"Notice ID":["noticeid","recordid"]},
      messages: {"Subject":["subject","title","messagetitle"],"Message":["message","content","details","description"],
        "Sender":["sender","sentby","from"],"Received Date":["date","posteddate","receiveddate"],"Message ID":["messageid","recordid"]},
      fees: {"Fee Type":["feetype","feehead","head","particulars","description","installment"],
        "Receipt No":["receiptno","receipt"],"Total Amount":["amount","feeamount","totalamount","fees"],
        "Paid Amount":["paid","paidamount","amountpaid","paymentamount"],
        "Due Amount":["due","dueamount","balance","balanceamount","outstandingamount"],
        "Date":["date"],"Due Date":["duedate"],"Payment Date":["paymentdate"],"Status":["status","paymentstatus","feestatus"]},
      leaves: {"Leave Type":["leavetype","reason","leavereason","type","leave"],
        "Date":["date"],"From Date":["fromdate","startdate"],"To Date":["enddate","todate"],
        "Applied Date":["applieddate","applicationdate"],"Status":["status","leavestatus"],"Application ID":["applicationid","recordid"]},
       "hostel-mess": {"Hostel":["hostel","hostelname","mess","messname","particulars","service"],
        "Date":["date"],"Details":["details","description","content","remarks","room","roomno","allocatedroom"],"Status":["status"]},
    };
    function editableSelectorLabel(select) {
      // Use only the label and the text of the currently displayed option, not its value.
      const names = [select.id,select.name,select.getAttribute("aria-label"),
        ...Array.from(select.labels || []).map(label => text(label, 48))].filter(Boolean);
      return names.some(name => /semester|(?:^|[^a-z])sem(?:[^a-z]|$)/i.test(name));
    }
    const semesters = new Set();
    const cgpas = new Set();
    const profileFields = new Map();
    let truncated = false, rejectedRows = 0, encodedBudget = 90_000;
    const utf8 = new TextEncoder();
    const tables = [];
    function remember(map, field, value) {
      if (!value || /[<>\u0000-\u001f\u007f]/u.test(value) || value.length > 160) {
        truncated = true; return;
      }
      if (map.has(field) && map.get(field) !== value) throw new Error("conflicting field");
      map.set(field, value);
    }
    function profileRole(label) {
      const norm = key(label);
      if (uidLabels.has(norm)) return "UID";
      if (norm === "name") return "Name";
      if (["studentname","studentsname","nameofstudent","studentfullname"].includes(norm)) return "Student Name";
      if (["programname","programmename","degreeprogramme","degree","programme","program","coursename","course"].includes(norm)) return "Programme Name";
      if (["section","classsection","sectionname"].includes(norm)) return "Class Section";
      if (["mentorname","classmentor","facultymentor","mentor"].includes(norm)) return "Mentor Name";
      return null;
    }
    function profileGroup(pairs) {
      const bound = pairs.some(([role,value]) => role === "UID" && value?.toUpperCase() === studentUid)
        && pairs.every(([role,value]) => role !== "UID" || value?.toUpperCase() === studentUid);
      for (let [role,value] of pairs) {
        if (role === "UID" || role === "Name" && !bound) continue;
        if (role === "Name") role = "Student Name";
        if (role) remember(profileFields,role,value);
      }
    }
    function grid(table) {
      const carried=[];
      const rows=[];
      const source = table.rows;
      if (source.length > 212) truncated = true;
      for (let i=0;i<Math.min(source.length,212);i++) {
        const row = source[i];
        if (!visible(row)) {
          // Do not stretch a visible row span across a hidden physical row.
          if (carried.some(Boolean)) return null;
          continue;
        }
        const values = [];
        for (let j=0;j<carried.length;j++) if (carried[j]) {
          values[j]=carried[j].cell;
          if (--carried[j].remaining === 0) carried[j]=null;
        }
        let col = 0;
        for (const cell of row.cells) {
          while (values[col]) col++;
          const width=cell.colSpan,height=cell.rowSpan;
          if (width<1||width>16||height<1||height>200||col+width>40) return null;
          for (let index=col;index<col+width;index++) {
            if (values[index]) return null;
            values[index]=cell;
            if (height>1) carried[index]={cell,remaining:height-1};
          }
          col+=width;
        }
        rows.push(values);
      }
      if (carried.some(Boolean)) truncated = true;
      return rows;
    }
    function rowHeader(row) {
      const schema = shapes[section];
      const fields = Object.create(null);
      let duplicate = false, combined = false;
      for (let i=0;i<row.length;i++) {
        const heading=text(row[i],72);
        if (!heading) continue;
        const label=key(heading);
        const field = section === "attendance" && heading === "%" ? "Attendance %" :
          Object.keys(schema).find(field => schema[field].includes(label));
        if (!field) continue;
        if (fields[field] !== undefined) duplicate = true;
        fields[field] = i;
        if (field === "Subject" && ["subjectcodename","coursecodename","subjectcodeandname","coursecodeandname"].includes(label)) combined = true;
      }
      const has=field=>fields[field]!==undefined;
      const recognized = {
        attendance: has("Subject") && (has("Attendance %") || has("Total") && (has("Present") || has("Absent"))),
        timetable: has("Subject") && has("Day") && (has("Time Slot") || has("Start Time") && has("End Time")),
        marks: has("Subject") && has("Exam Name") && has("Marks Obtained") && has("Max Marks"),
        result: has("Subject") && (has("Grade") || has("Grade Point")),
        syllabus: has("Topic"),
        "date-sheet": has("Subject") && has("Exam Date"),
        notices: has("Notice Title"), messages: has("Subject"),
        fees: (has("Fee Type")||has("Receipt No")) && (has("Total Amount")||has("Paid Amount")||has("Due Amount")),
        leaves: has("Leave Type") && (has("Date")||has("From Date")||has("To Date")||has("Applied Date")||has("Status")),
        "hostel-mess": has("Hostel"),
      }[section];
      if (!recognized) return null;
      return {fields,duplicate,combined};
    }
    function encodeTable(rows) {
      let at=-1, head=null;
      for (let i=0;i<Math.min(12,rows.length);i++) {
        head=rowHeader(rows[i]); if (head) { at=i; break; }
      }
      if (at<0) return;
      if (head.duplicate) throw new Error("ambiguous grid");
      const headers=Object.keys(head.fields);
      if (head.combined && !headers.includes("Course Code")) headers.push("Course Code");
      if (headers.length === 1) {
        const fixedOptional = {syllabus:"Details",notices:"Details",messages:"Message","hostel-mess":"Details"};
        if (fixedOptional[section]) headers.push(fixedOptional[section]);
      }
      const cleanRows=[];
      const first = headers.find(h=>["Subject","Fee Type","Receipt No","Leave Type","Notice Title","Topic","Hostel"].includes(h));
      for (const row of rows.slice(at+1,at+201)) {
        if (rowHeader(row)) continue;
        const values = Object.create(null);
        for (const column of headers) values[column] =
          head.fields[column] === undefined ? "" : text(row[head.fields[column]],160);
        let name=values[first];
        if (name && /^(?:total|overall|grand\s+total|no\s+(?:data|records(?:\s+found)?)|loading)[. ]*$/iu.test(name)) continue;
        if (name && head.combined) {
          const parts=/^([A-Za-z0-9][A-Za-z0-9\-–]{0,31})\s*(?::|\||\s[-–]\s)\s*(.+)$/u.exec(name);
          if (parts && /[0-9]/.test(parts[1])) {
            const separate=values["Course Code"];
            if (separate && separate.toUpperCase() !== parts[1].toUpperCase()) {
              rejectedRows++; continue;
            }
            if (!separate) values["Course Code"] = parts[1];
            values.Subject = name = parts[2];
          }
        }
        if (!name || headers.some(column=>values[column] === null || /[<>\u0000-\u001f\u007f]/u.test(values[column]))) {
          truncated=true; rejectedRows++; continue;
        }
        const serialized = headers.map(column=>values[column]);
        const cost = utf8.encode(JSON.stringify(serialized)).length + 1;
        if (cost > encodedBudget) { truncated=true; continue; }
        encodedBudget -= cost;
        cleanRows.push(serialized);
      }
      if (rows.length > at+201) truncated=true;
      if (cleanRows.length) {
        if (tables.length >= 4) truncated=true;
        else tables.push({headers,rows:cleanRows});
      }
    }
    for (const {doc,headings} of contexts) {
      if (doc.querySelector('[aria-busy="true"]') && headings.some(h=>keys.includes(h.label))) return reject("not_ready");
      if (["result","marks","timetable"].includes(section)) {
        const items=doc.querySelectorAll("select");
        if (items.length>64) return reject("capture_limit");
        for (const select of items) {
          if (!visible(select) || !inSection(select,headings) || !editableSelectorLabel(select)) continue;
          const selected = select.selectedOptions?.[0]?.textContent?.trim() || "";
          const match = /^(?:semester\s*[-:]?\s*)?(\d{1,2})(?:st|nd|rd|th)?(?:\s+semester)?$/iu.exec(selected);
          if (match && Number(match[1])>=1 && Number(match[1])<=12) semesters.add(String(Number(match[1])));
        }
      }
      const nodes=doc.querySelectorAll("table");
      if (nodes.length>40) return reject("capture_limit");
      for (const table of nodes) {
        if (!visible(table) || !inSection(table,headings) || table.querySelector("table")) continue;
        const rows=grid(table);
        if (!rows) { truncated=true; continue; }
        if (section === "profile") {
          for (let index=0;index<rows.length;index++) {
            const values=rows[index].map(cell=>text(cell,160));
            const roles=values.map(label=>label ? profileRole(label) : null);
            const wide=roles.filter(Boolean).length>=2&&values.every((value,i)=>!value||roles[i]);
            if (wide && index+1<rows.length && rows[index+1].length===values.length) {
              profileGroup(roles.map((role,i)=>[role,text(rows[index+1][i],160)]));
              index++;
            } else {
              for (let i=0;i+1<values.length;i++) if (roles[i]&&!roles[i+1])
                profileGroup([[roles[i],values[i+1]]]);
            }
          }
        } else encodeTable(rows);
      }
      const labels=doc.querySelectorAll("dt,p,span,strong");
      if (labels.length>1500) return reject("capture_limit");
      for (const current of labels) {
        if (current.querySelector("p,span,strong")) continue;
        const label=text(current,120);
        if (!label || !inSection(current,headings)) continue;
        if (section === "result") {
          const shown = /^(?:(?:cumulative\s+)?cgpa|cumulative\s+grade\s+point\s+average)\s*:\s*((?:10|[0-9])(?:\.[0-9]{1,4})?)$/iu.exec(label);
          const adjacent = current.tagName==="DT" && /^(?:cgpa|cumulativegradepointaverage)$/iu.test(key(label)) &&
            current.nextElementSibling?.tagName==="DD" ? text(current.nextElementSibling,6) : null;
          const point=shown?.[1]||adjacent;
          if (point && /^(?:10|[0-9])(?:\.[0-9]{1,4})?$/u.test(point)&&Number(point)<=10) cgpas.add(point);
        }
        if (section === "profile") {
          const inline=/^([^:]{1,40}):\s*(.+)$/u.exec(label);
          if (inline) profileGroup([[profileRole(inline[1]),inline[2]]]);
          else if (current.tagName==="DT" && current.nextElementSibling?.tagName==="DD")
            profileGroup([[profileRole(label),text(current.nextElementSibling,160)]]);
        }
      }
    }
    if (semesters.size > 1 || cgpas.size > 1) return reject("ambiguous_section");
    if (!(tables.length || profileFields.size || cgpas.size)) return reject(truncated ? "ambiguous_section" : "section_unavailable");
    return JSON.stringify({
      ok:true,origin,studentUid,section,selectedSemester:semesters.values().next().value??null,
      officialCgpa:cgpas.values().next().value??null,profile:[...profileFields],tables,truncated,rejectedRows,
    });
  } catch (_) {
    return reject("capture_failed");
  }
})
