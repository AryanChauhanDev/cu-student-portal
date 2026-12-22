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
      timetable: ["timetable","classtimetable","weeklytimetable","mytimetable"],
      marks: ["marks","internalmarks","assessmentmarks","continuousassessment","internalassessment","sessionalmarks","sessional","mstmarks","subjectwisemarks","marksview"],
      syllabus: ["syllabus","coursecontent","courseplan"],
      result: ["result","results","semesterresult","semesterwiseresult","gradecard","marksheet","examinationresult","academicresult","semestergradecard"],
      "date-sheet": ["datesheet","examschedule","admitcard"],
      notices: ["notices","notice","announcements"],
      messages: ["messages","inbox"],
      fees: ["fees","fee","feedetails","feestatus","feereceipt","paymenthistory"],
      leaves: ["leaves","leave","leavestatus","leavehistory"],
      "hostel-mess": ["hostel","mess","hostelandmess","hosteldetails","messdetails"],
    };
    const exactRouteAliases = {
      profile:["frmstudentprofile.aspx"],
      attendance:["frmstudentcoursewiseattendancesummary.aspx"],
      timetable:["frmmytimetable.aspx"],
      marks:["frmstudentmarksview.aspx"],
      "date-sheet":["frmstudentdatesheet.aspx"],
      syllabus:["frmmycourse.aspx"],
    };
    function readonlyLeaf(targetSection, leaf, allowed) {
      // The route must be observed, never generated. Historical odd filenames
      // are exact aliases, not a blanket frm-prefix or punctuation rewrite.
      return allowed.includes(key(leaf.replace(/\.aspx$/u, ""))) ||
        (exactRouteAliases[targetSection] || []).includes(leaf);
    }
    const identityOnly = action === "identity";
    const profileBootstrap = action === "profile-bootstrap-link";
    const stagedCapture = action === "staged-capture";
    const stagedLink = action === "staged-menu-link";
    const stagedAction = stagedCapture || stagedLink;
    if (stagedAction && section === "profile") return reject("wrong_section");
    if (profileBootstrap && section !== "profile") return reject("wrong_section");
    if (!identityOnly && (typeof section !== "string" || !Object.hasOwn(headingsBySection, section) ||
        (action !== "capture" && action !== "link" && action !== "menu-link" && !profileBootstrap && !stagedAction))) return reject("wrong_section");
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
    function collapsedNavigationLinks(doc) {
      // Inspect only static navigation metadata in the observed CUIMS sidebar
      // structure. Do not open it, click its controller, or inspect hidden data.
      const accepted = new Set();
      if (doc !== document) return accepted;
      const sidebars = doc.querySelectorAll("#uims_sidebar");
      const menus = doc.querySelectorAll("#menu-content");
      if (sidebars.length !== 1 || menus.length !== 1 || !sidebars[0].contains(menus[0]) ||
          !visible(sidebars[0]) || !visible(menus[0])) return accepted;
      const menu = menus[0];
      const controllers = menu.querySelectorAll('li[data-toggle="collapse"][data-target]');
      if (controllers.length > 12) return accepted;
      const tags = new Set(["UL","LI","A","SPAN","I","B","STRONG","EM"]);
      for (const controller of controllers) {
        if (!visible(controller) || controller.closest("form") ||
            !["academics","academicmenu","academicservices","studentacademics","profile","myprofile","studentprofile"].includes(key(text(controller,80) || ""))) continue;
        const ref = controller.getAttribute("data-target");
        if (!/^#[A-Za-z][A-Za-z0-9_-]{0,63}$/u.test(ref || "") ||
            [...controllers].filter(node => node.getAttribute("data-target") === ref).length !== 1) continue;
        const targets = doc.querySelectorAll(ref);
        const target = targets[0];
        if (targets.length !== 1 || target.parentElement !== controller.parentElement ||
            controller.nextElementSibling !== target || !menu.contains(target) ||
            !target.matches("ul.sub-menu.collapse") || target.closest("form") ||
            target.matches('[hidden],[inert]') || target.parentElement.closest(excluded) ||
            doc.defaultView.getComputedStyle(target).display !== "none") continue;
        const nodes = [controller,...controller.querySelectorAll("*"),target,...target.querySelectorAll("*")];
        if (nodes.length > 100 || nodes.some(node => !tags.has(node.tagName) ||
            node.hasAttribute("contenteditable") || node.hasAttribute("hidden") || node.hasAttribute("inert") ||
            [...node.attributes].some(attr => /^on/i.test(attr.name) || ["src","srcset","formaction"].includes(attr.name)))) continue;
        const handles = controller.querySelectorAll("a.a-uims-nav[href]");
        if (handles.length !== 1 || handles[0].parentElement !== controller ||
            !["#","javascript:void(0);","javascript:void(0)"].includes(handles[0].getAttribute("href"))) continue;
        for (const link of target.querySelectorAll("a.a-uims-nav[href]")) {
          const hidden = link.closest('[hidden],[inert],[aria-hidden="true"]');
          if (hidden && hidden !== target) continue;
          if (link.querySelector('[hidden],[inert],[aria-hidden="true"]')) continue;
          const label = link.textContent;
          if (typeof label === "string" && label.length <= 80 && !/[\u0000-\u001f\u007f]/u.test(label)) accepted.add(link);
        }
      }
      return accepted;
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
    const profileIdentities = [];
    const qualifiedProfileUidNodes = new Set();
    const unqualifiedIds = new Set();
    let ambiguousUid = false;
    let mainIdentity=false;
    function idValue(value,doc) {
      if (value === null || !uid.test(value)) ambiguousUid = true;
      else { observedIds.add(value.toUpperCase()); if(doc===document) mainIdentity=true; }
    }
    // CUIMS' historical My Profile screen labels the current student as UID,
    // not Student UID. That short label is authoritative only in this tightly
    // scoped visible profile block, never in arbitrary dashboard/mentor text.
    function profileUidEvidence(doc, headings) {
      if (doc !== document || location.search || location.hash || /[%\\]/u.test(location.pathname)) return [];
      const parts = location.pathname.toLowerCase().split("/").filter(Boolean);
      const leaf = parts.pop() || "";
      // The historical account-details route is a separate exact read-only
      // destination, not permission to accept every /UIMS/ path as a profile.
      const accountDetails=location.pathname.toLowerCase()==="/uims/frmaccountstudentdetails.aspx";
      if (!accountDetails && (!["profile", "myprofile", "studentprofile", "frmstudentprofile"].some(stem => leaf === stem || leaf === stem + ".aspx") ||
          parts.length > 4 || parts.some(part => !["student", "students", "basicstudent", "portal", "academics", "academic", "studentservices", "services"].includes(part)) ||
          location.pathname.includes("//"))) return [];
      const profileHeadings = new Set(["myprofile", "studentprofile", "profile", "personaldetails", "studentdetails"]);
      const otherPerson = /(?:^|[^a-z])(?:mentor|faculty|teacher|advisor|staff|employee|parent|guardian)(?:[^a-z]|$)/i;
      const leaves = doc.querySelectorAll("dt,th,td,[role=rowheader],span,strong,b,p,label");
      if (leaves.length > 3000) return [];
      function profileScope(node) {
        for (let ancestor=node; ancestor && ancestor!==doc.body; ancestor=ancestor.parentElement) {
          const context=[ancestor.id, ancestor.className, ancestor.getAttribute("aria-label") || ""].join(" ").replace(/([a-z])([A-Z])/g,"$1 $2");
          if (otherPerson.test(context)) return false;
        }
        const table = node.closest("table");
        const caption = table && headings.find(h => h.element === table.caption);
        if (caption) {
          for(let i=headings.length-1;i>=0;i--) {
            const h=headings[i];
            if(h.element.tagName!=="CAPTION" && table.contains(h.element) &&
                h.element.compareDocumentPosition(node)&Node.DOCUMENT_POSITION_FOLLOWING) return profileHeadings.has(h.label);
          }
          return profileHeadings.has(caption.label);
        }
        for (let i=headings.length-1; i>=0; i--) {
          const h = headings[i];
          if (h.element.tagName === "CAPTION") continue;
          if (h.element.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING) return profileHeadings.has(h.label);
        }
        return false;
      }
      function plain(node, max) {
        if (!node || node.matches("a,button,label[for],input,textarea,select") || node.querySelector("a,button,label[for]")) return null;
        // innerText can include an aria-hidden descendant. Do not let a value
        // wrapper turn hidden/editable/control content into visible evidence.
        const descendants = node.querySelectorAll("*");
        if (descendants.length > 32 || [...descendants].some(child => !visible(child))) return null;
        return text(node,max);
      }
      function valueFor(node, label, inline, max) {
        if (inline && inline[1]) return plain(node, max + 24) === null ? null : inline[1];
        let anchor=node;
        // Transparent wrappers inside a field cell are common in Web Forms.
        // Only climb while the wrapper consists solely of the visible label.
        for(let depth=0;depth<2 && !anchor.nextElementSibling;depth++) {
          const parent=anchor.parentElement;
          // A static ASP.NET field can render <b>UID:</b> followed by a direct
          // text node. Read only a bounded single-field wrapper with exactly
          // that one label child; never concatenate adjacent cards or controls.
          if (parent && parent.matches("p,span,td,th,dd,div") && parent.children.length===1 && parent.firstElementChild===anchor &&
              (!parent.matches("td,th") || parent.colSpan===1 && parent.rowSpan===1)) {
            const joined=plain(parent,max+24);
            const mixed=joined && /^(uid|name|student\s+name|student\s+full\s+name)\s*:\s*(.+)$/iu.exec(joined);
            if (mixed && key(mixed[1])===key(label)) return mixed[2];
          }
          if (!parent || !parent.matches("td,th,dt,span,strong,b") || plain(parent,64)!==label) break;
          anchor=parent;
        }
        let value=anchor.nextElementSibling;
        if (anchor.tagName==="DT" && value?.tagName!=="DD") return null;
        if (anchor.matches("td,th") && (anchor.colSpan!==1 || anchor.rowSpan!==1)) return null;
        const columnHeader=anchor.tagName==="TH" && anchor.parentElement.cells.length>1 && [...anchor.parentElement.cells].every(cell=>cell.tagName==="TH");
        if (anchor.tagName==="TH" && (anchor.closest("thead") || columnHeader || anchor.getAttribute("scope")==="col")) {
          const table=anchor.closest("table");
          const rows=table ? [...table.rows].filter(row=>row.rowIndex>anchor.parentElement.rowIndex && !row.closest("thead") && visible(row)) : [];
          if(rows.length!==1 || rows[0].cells.length!==anchor.parentElement.cells.length) return null;
          value=rows[0].cells[anchor.cellIndex];
        }
        if (value && plain(value,3)===":") value=value.nextElementSibling;
        if (value?.matches("th,dt,label") || value?.matches("td") && (value.colSpan!==1 || value.rowSpan!==1)) return null;
        return plain(value,max);
      }
      const fields=[];
      for(const node of leaves) {
        if (node.querySelector("td,th,dt,dd,p,div,span,strong,b,label") || !profileScope(node)) continue;
        const label=plain(node,184);
        if (label===null) continue;
        const match=/^(uid|name|student\s+name|student\s+full\s+name)\s*:\s*(.*)$/iu.exec(label);
        const kind=match ? key(match[1]) : key(label);
        if (!["uid","name","studentname","studentfullname"].includes(kind)) continue;
        const inline=match ? [match[0],match[2]] : null;
        fields.push({node,kind:kind==="uid"?"uid":"name",value:valueFor(node,label,inline,kind==="uid"?24:160)});
      }
      const result=[];
      for(const field of fields.filter(f=>f.kind==="uid")) {
        let parent=field.node.parentElement;
        // A shared bounded field group, not a document-wide Name elsewhere,
        // must corroborate the UID. Nested profile/mentor groups remain apart.
        for(let depth=0;parent && parent!==doc.body && depth<6;depth++,parent=parent.parentElement) {
          if (!parent.matches("table,dl,fieldset,section,article,div,[role=group]")) continue;
          if (parent.querySelectorAll("*").length>500) break;
          const group=fields.filter(f=>parent.contains(f.node));
          const names=group.filter(f=>f.kind==="name");
          if (!names.length) {
            if(parent.matches("table,dl,fieldset,section,article,[role=group]")) break;
            continue;
          }
          const semanticGroup=field.node.closest("table,dl,fieldset,section,article,[role=group]");
          if(names.some(f=>f.node.closest("table,dl,fieldset,section,article,[role=group]")!==semanticGroup)) break;
          const nameValues=new Set(names.map(f=>f.value));
          if(nameValues.size!==1 || !names[0].value ||
              !/^(?=.*\p{L})[\p{L}\p{M} .,'’\-]{2,160}$/u.test(names[0].value) ||
              /^(?:unknown|not\s+available|new\s+admission|student|name)$/i.test(names[0].value)) {
            result.push({uid:null,name:null}); break;
          }
          // One distinct UID within the same student group; malformed/conflicting
          // candidates are retained for the ordinary fail-closed identity gate.
          for(const candidate of group.filter(f=>f.kind==="uid")) {
            result.push({uid:candidate.value,name:names[0].value});
            // Remember only this exact field node with a valid, scoped Profile
            // UID+Name proof. Other generic fields still undergo conflict checks.
            if (typeof candidate.value === "string" && uid.test(candidate.value)) qualifiedProfileUidNodes.add(candidate.node);
          }
          break;
        }
      }
      return result;
    }
    function unqualifiedHeaderUid(node, label, doc) {
      // This supplements, but never replaces, a prior native Profile anchor.
      // A generic UID in a table, mentor block or child frame is not eligible.
      if (doc !== document || node.closest("table,form")) return null;
      const group = node.closest('header,[role="banner"],[role="group"][aria-label]');
      if (!group || !visible(group) || group.querySelectorAll("*").length > 150) return null;
      if (group.getAttribute("role") === "group" &&
          !["studentaccount","myaccount","studentprofile","myprofile"].includes(key(group.getAttribute("aria-label") || ""))) return null;
      const otherPerson = /mentor|faculty|teacher|advisor|staff|employee|parent|guardian/i;
      for (let ancestor=node; ancestor; ancestor=ancestor.parentElement) {
        if (otherPerson.test([ancestor.id,ancestor.className,ancestor.getAttribute("aria-label") || ""].join(" "))) return null;
        if (ancestor === group) break;
      }
      const headings = group.querySelectorAll("h1,h2,h3,h4,h5,h6,[role=heading]");
      if (headings.length > 20 || [...headings].some(heading => otherPerson.test(text(heading,100) || ""))) return null;
      const inline = /^uid\s*:\s*(.*)$/iu.exec(label);
      let value;
      if (inline && inline[1]) value = inline[1];
      else {
        const next = node.nextElementSibling;
        if (!next || (node.tagName === "DT" && next.tagName !== "DD") ||
            next.matches("a,button,label,th,dt") || !group.contains(next) ||
            [...next.querySelectorAll("*")].some(child => !visible(child))) return null;
        value = text(next,24);
      }
      return typeof value === "string" && uid.test(value) ? value.toUpperCase() : null;
    }
    for (const doc of docs) {
      const credentials = doc.querySelectorAll(loginSelector);
      if (credentials.length > 500) return reject("capture_limit");
      if ([...credentials].some(input => isActiveCredentialControl(input, doc))) return reject("sign_in");
      const semanticTitle = doc===document && (/\/(?:frmstudentprofile|studentprofile|myprofile|profile)(?:\.aspx)?$/i.test(location.pathname) ||
        location.pathname.toLowerCase()==="/uims/frmaccountstudentdetails.aspx")
        ? ",.panel-heading,.panel-title,.page-header,.page-title,.box-title,.card-header" : "";
      const headingSelector="h1,h2,h3,h4,h5,h6,[role=heading],caption,legend"+semanticTitle;
      const elems = doc.querySelectorAll(headingSelector+",p,[role=alert],[role=status]");
      if (elems.length > 500) return reject("capture_limit");
      const headings = [];
      for (const element of elems) {
        const value = text(element, 100);
        if (value === null) continue;
        if (prompt.test(value)) return reject("sign_in");
        if (element.matches(headingSelector)) headings.push({element, label:key(value)});
      }
      contexts.push({doc, headings});
      // A disclosed child may still block a written action with a human
      // challenge, but can never supply final confirmation of the account.
      if (identityOnly && doc !== document) continue;
      for (const value of profileUidEvidence(doc, headings)) {
        idValue(value.uid,doc); profileIdentities.push(value);
      }
      const idNodes = doc.querySelectorAll("dt,th,td:first-child,td:nth-child(2),[role=rowheader],span,strong,b,p");
      if (idNodes.length > 3000) return reject("capture_limit");
      for (const node of idNodes) {
        if (node.querySelector("td,th,dt,dd,p,div,span,strong,b")) continue;
        const label = text(node, 64);
        if (label === null) continue;
        // Never misreport an observed generic UID as absent, nor use it as
        // qualified identity. A separate provisional type lets native compare
        // a narrowly scoped header observation with its existing Profile pin.
        if (stagedAction && (key(label) === "uid" || /^uid\s*:/iu.test(label))) {
          // The next section can first be requested while still on Profile.
          // Do not demote an already-qualified field; never exempt its neighbors.
          if (qualifiedProfileUidNodes.has(node)) continue;
          const value = unqualifiedHeaderUid(node,label,doc);
          if (!value) return reject("ambiguous_student_uid");
          unqualifiedIds.add(value);
          continue;
        }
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
    if (observedIds.size > 1 || ambiguousUid || unqualifiedIds.size > 1 ||
        (observedIds.size && unqualifiedIds.size && !observedIds.has(unqualifiedIds.values().next().value))) return reject("ambiguous_student_uid");
    if (profileBootstrap) {
      // This is navigation discovery, NOT authentication or capture. Only a
      // missing-identity page may offer one observed static Profile GET. No UID,
      // personal fields or academic records cross this pre-identity boundary.
      if (mainIdentity || observedIds.size) return reject("identity_already_visible");
      if (document.querySelector("base[href]")) return reject("section_unavailable");
      const links = document.querySelectorAll("a[href]");
      if (links.length > 600) return reject("capture_limit");
      const routes = new Set();
      const navigationMetadata = collapsedNavigationLinks(document);
      for (const link of links) {
        if ((!visible(link) && !navigationMetadata.has(link)) || link.matches('[aria-disabled="true"],[download],[formaction],[role="button"],[aria-controls],[aria-expanded]') ||
            link.querySelector(controls) || link.target && link.target !== "_self" ||
            [...link.attributes].some(attribute => /^on/i.test(attribute.name)) ||
            ["data-href","data-url","data-method","data-action"].some(attribute => link.hasAttribute(attribute))) continue;
        // Require rendered text or the separately bounded static sidebar
        // metadata, never an arbitrary hidden/ARIA-only navigation entry.
        const label = navigationMetadata.has(link) ? clean(link.textContent) : text(link, 80);
        if (!label || !headingsBySection.profile.includes(key(label))) continue;
        const attr = link.getAttribute("href");
        if (!attr || attr.length > 180 || /[\\%?#\s]/u.test(attr) || attr.startsWith("//") ||
            /(?:^|\/)\.{1,2}(?:\/|$)/u.test(attr)) continue;
        let target;
        try { target = new URL(attr, document.URL); } catch (_) { continue; }
        if (target.origin !== origin || target.username || target.password || target.hash || target.search ||
            !/^\/[A-Za-z0-9_\/.-]{1,150}$/u.test(target.pathname) || target.pathname.includes("//") ||
            target.pathname.toLowerCase() === location.pathname.toLowerCase()) continue;
        const parts = target.pathname.toLowerCase().slice(1).split("/");
        const leaf = parts.pop();
        const stem = leaf.replace(/\.aspx$/u, "");
        const olderExactProfile = target.pathname.toLowerCase() === "/uims/frmaccountstudentdetails.aspx";
        if (!olderExactProfile && (!/^[a-z0-9_-]+$/u.test(stem) || parts.length > 4 ||
            parts.some(part => !["student","students","basicstudent","portal","academics","academic","studentservices","services","examination"].includes(part)) ||
            !readonlyLeaf("profile",leaf,headingsBySection.profile))) continue;
        routes.add(target.pathname);
      }
      if (routes.size > 1) return reject("ambiguous_section");
      if (!routes.size) return reject("section_unavailable");
      return JSON.stringify({ok:true, origin, section:"profile", path:routes.values().next().value});
    }
    // A visible same-origin child can add matching academic evidence, but it
    // cannot authenticate the main page or select an account for a write.
    const stagedUnbound = stagedAction && !mainIdentity && observedIds.size === 0;
    if ((!mainIdentity || !observedIds.size) && !stagedUnbound) return reject("missing_student_uid");
    const studentUid = observedIds.values().next().value;
    // Only the separate native provisional-chain API accepts this explicit
    // absence marker. Never manufacture a studentUid or weaken ordinary capture.
    const identityFields = stagedUnbound
      ? unqualifiedIds.size ? {identityStatus:"observed-unqualified",observedUid:unqualifiedIds.values().next().value}
        : {identityStatus:"not-visible"}
      : {studentUid};
    if (identityOnly) return JSON.stringify({ok:true, origin, studentUid});
    if (action === "link" || action === "menu-link" || stagedLink) {
      function openAcademicNavigation() {
        if((action!=="menu-link" && !stagedLink) || (!mainIdentity && !stagedUnbound)) return false;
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
        const navigationMetadata = collapsedNavigationLinks(doc);
        const links = doc.querySelectorAll('a[href],button[type="button" i][data-href],button[type="button" i][data-url]');
        if (links.length > 600) return reject("capture_limit");
        for (const link of links) {
          // A Web Forms layout may wrap the whole dashboard. An anchor still
          // supplies a static destination. Never invoke a handler or submit the form.
          const button = link.tagName === "BUTTON";
          if ((!visible(link) && !navigationMetadata.has(link)) || link.matches(':disabled,[aria-disabled="true"],[download],[onclick],[formaction]') ||
              link.querySelector(controls) || link.target && link.target !== "_self") continue;
          if (button && (link.type !== "button" || link.hasAttribute("data-href") === link.hasAttribute("data-url"))) continue;
          const label = clean(navigationMetadata.has(link) ? link.textContent : link.innerText || link.getAttribute("aria-label") || "");
          if (!label || label.length > 80 || !keys.includes(key(label))) continue;
          const attr = button ? link.getAttribute("data-href") || link.getAttribute("data-url") : link.getAttribute("href");
          if (!attr || attr.length > 180 || /[\\%?#\s]/u.test(attr) || attr.startsWith("//")) continue;
          let target;
          try { target = new URL(attr, doc.URL.startsWith("https://") ? doc.URL : origin + "/"); }
          catch (_) { continue; }
          if (target.origin !== origin || target.username || target.password || target.hash || target.search ||
              !/^\/[A-Za-z0-9_\/.-]{1,150}$/u.test(target.pathname) || target.pathname.includes("//")) continue;
          const parts = target.pathname.toLowerCase().split("/").filter(Boolean);
          const leaf = parts.pop() || "";
          const stem = key(leaf.replace(/\.aspx$/u, ""));
          const readonlyKeys = section === "fees" ? ["feedetails","feestatus","feereceipt","paymenthistory"]
            : section === "leaves" ? ["leavestatus","leavehistory"]
            : section === "date-sheet" ? ["datesheet","examschedule"]
            : section === "marks" ? keys.filter(name => !["sessional","marksview"].includes(name))
            : section === "timetable" ? keys.filter(name => name !== "mytimetable") : keys;
          const olderExactProfile = section === "profile" && target.pathname.toLowerCase() === "/uims/frmaccountstudentdetails.aspx";
          if (!olderExactProfile && (!readonlyLeaf(section,leaf,readonlyKeys) || parts.length > 4 ||
              parts.some(part => !["student","students","basicstudent","portal","academics","academic","studentservices","services","examination"].includes(part))))
            continue;
          routes.add(target.pathname);
        }
      }
      if(routes.size || attempt!==0 || !openAcademicNavigation()) break;
      }
      if (routes.size > 1) return reject("ambiguous_section");
      if (!routes.size) return reject("section_unavailable");
      return JSON.stringify({ok:true, origin, ...identityFields, section, route:routes.values().next().value});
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
    if (section === "profile") for (const proof of profileIdentities) {
      if (proof.uid?.toUpperCase() === studentUid) remember(profileFields,"Student Name",proof.name);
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
      ok:true,origin,...identityFields,section,selectedSemester:semesters.values().next().value??null,
      officialCgpa:cgpas.values().next().value??null,profile:[...profileFields],tables,truncated,rejectedRows,
    });
  } catch (_) {
    return reject("capture_failed");
  }
})
