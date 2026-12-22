//! Controlled Android-only transport for visible official sections. No method
//! is exported to a WebView. Raw/UID inputs do not enter rendered receipts.
use super::{doc, string};
use crate::section_review::{named, Error, Receipt, SectionReviewSession, Summary};
use jni::{
    objects::{JClass, JString},
    sys::{jlong, jstring},
    JNIEnv,
};
use std::{
    collections::BTreeMap,
    fmt::Write,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default)]
struct Registry {
    counter: i64,
    map: BTreeMap<i64, Arc<Mutex<SectionReviewSession>>>,
}
fn table() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(Default::default)
}
fn session(h: i64) -> Option<Arc<Mutex<SectionReviewSession>>> {
    table().lock().ok()?.map.get(&h).cloned()
}
fn escaped(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
}
fn start(title: &str) -> String {
    let mut s = String::from(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="referrer" content="no-referrer"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'none'; connect-src 'none'; img-src 'none'; form-action 'none'; base-uri 'none'"><title>CUIMS section review</title><style>:root{color-scheme:light dark;font:1rem/1.5 system-ui}body{margin:auto;max-width:45rem;padding:1rem;overflow-wrap:anywhere}li{border-bottom:1px solid;padding:.6em 0}p{margin:.3em 0}</style><main><h1>"#,
    );
    escaped(title, &mut s);
    s.push_str("</h1>");
    s
}
fn html_review(r: &Summary) -> String {
    let mut s = start(r.section.label());
    s.push_str("<p role=\"status\">Preview only. Nothing has been saved. A first save links this device to the student now shown in CUIMS. Records from another student will not be merged.</p>");
    let _ = write!(
        s,
        "<p>{} record(s) offered; {} withheld.</p><ol>",
        r.lines.len(),
        r.withheld
    );
    for row in &r.lines {
        s.push_str("<li>");
        for text in row {
            s.push_str("<p>");
            escaped(text, &mut s);
            s.push_str("</p>")
        }
        s.push_str("</li>")
    }
    s.push_str("</ol>");
    if let Some(x) = r.cgpa {
        let _ = write!(s, "<p>Official cumulative GPA reported here: {x}</p>");
    }
    s.push_str("<p>Use Save reviewed records to confirm, or Cancel.</p></main></html>");
    s
}
// UI-only outcome flag. It is emitted exclusively by this trusted native
// renderer after a store receipt confirms one or more persisted observations.
const CONFIRMED_SAVE_MARKER: &str = "<!--cuims-native-save-confirmed-->";

fn mark_confirmed_save(html: &mut String, persisted: bool) {
    if persisted {
        html.insert_str("<!doctype html>".len(), CONFIRMED_SAVE_MARKER);
    }
}

fn html_receipt(r: Result<Receipt, Error>) -> String {
    let mut s = start("CUIMS save result");
    mark_confirmed_save(
        &mut s,
        r.as_ref().is_ok_and(|receipt| receipt.saved > 0 || receipt.cgpa_saved),
    );
    match r{
Ok(r)=>{let _=write!(s,"<p role=\"status\">{}: {} of {} reviewed records saved; {} withheld.</p>",r.section.label(),r.saved,r.offered,r.withheld);if r.cgpa_offered{s.push_str(if r.cgpa_saved{"<p>The official cumulative GPA was saved.</p>"}else{"<p>Saving the official cumulative GPA was not confirmed.</p>"})}},
Err(Error::Stale)=>s.push_str("<p role=\"status\">The page, account or session changed. Nothing from this review was saved.</p>"),Err(_)=>s.push_str("<p role=\"status\">Save not confirmed. Existing records have not been replaced by an empty reading.</p>")}
    s.push_str("</main></html>");
    s
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeNewSectionSession(
    _: JNIEnv,
    _: JClass,
) -> jlong {
    let Some(_reset_admission) = super::android_reset::operation_guard() else {
        return 0;
    };
    let Ok(mut t) = table().lock() else { return 0 };
    if t.map.len() >= 16 {
        return 0;
    };
    let Some(n) = t.counter.checked_add(1) else {
        return 0;
    };
    t.counter = n;
    t.map
        .insert(n, Arc::new(Mutex::new(SectionReviewSession::default())));
    n
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeEndSectionSession(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) {
    let Some(_reset_admission) = super::android_reset::operation_guard() else {
        return;
    };
    let old = table().lock().ok().and_then(|mut t| t.map.remove(&h));
    if let Some(old) = old {
        if let Ok(mut s) = old.lock() {
            s.invalidate()
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeInvalidateSectionReview(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) {
    if let Some(x) = session(h) {
        if let Ok(mut s) = x.lock() {
            s.invalidate()
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeReviewSection(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    raw: JString,
    origin: JString,
    g: jlong,
) -> jstring {
    let Some(state) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(mut s) = state.lock() else {
        return std::ptr::null_mut();
    };
    s.invalidate();
    let (Some(section), Some(raw), Some(origin), Ok(epoch)) = (
        string(&mut env, &key, 28).and_then(|k| named(&k)),
        string(&mut env, &raw, 256 * 1024),
        string(&mut env, &origin, 64),
        u64::try_from(g),
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(summary) = s.begin(section, &origin, epoch, &raw, Instant::now()) else {
        return std::ptr::null_mut();
    };
    let html = html_review(&summary);
    let ret = doc(&env, &html);
    if ret.is_null() {
        s.invalidate()
    };
    ret
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitSection(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    raw: JString,
    origin: JString,
    root: JString,
    g: jlong,
) -> jstring {
    commit_section(env, h, key, raw, origin, root, g, 0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitSectionWithOfflineSession(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    raw: JString,
    origin: JString,
    root: JString,
    g: jlong,
    offline_handle: jlong,
) -> jstring {
    commit_section(env, h, key, raw, origin, root, g, offline_handle)
}
fn commit_section(
    mut env: JNIEnv,
    h: jlong,
    key: JString,
    raw: JString,
    origin: JString,
    root: JString,
    g: jlong,
    offline_handle: jlong,
) -> jstring {
    let Some(state) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(mut s) = state.lock() else {
        return std::ptr::null_mut();
    };
    let (Some(section), Some(raw), Some(origin), Some(root), Ok(epoch), Some(at)) = (
        string(&mut env, &key, 28).and_then(|k| named(&k)),
        string(&mut env, &raw, 256 * 1024),
        string(&mut env, &origin, 64),
        string(&mut env, &root, 4096),
        u64::try_from(g),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|s| i64::try_from(s.as_millis()).ok()),
    ) else {
        s.invalidate();
        return std::ptr::null_mut();
    };
    let root = Path::new(&root);
    let result = super::android_pin::with_official_write(offline_handle, root, || {
        s.confirm(section, &origin, epoch, &raw, root, at, Instant::now())
    });
    let Some(result) = result else {
        s.invalidate();
        return std::ptr::null_mut();
    };
    doc(&env, &html_receipt(result))
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeBeginAutoSections(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    origin: JString,
) -> jni::sys::jboolean {
    let Some(s) = session(h) else { return 0 };
    let Ok(mut s) = s.lock() else { return 0 };
    s.invalidate();
    let Some(origin) = string(&mut env, &origin, 64) else {
        return 0;
    };
    u8::from(s.auto.begin(&origin, Instant::now()))
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeBeginAutoSectionsFromIdentity(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    origin: JString,
    wire: JString,
    root: JString,
    g: jlong,
) -> jni::sys::jboolean {
    let Some(s) = session(h) else { return 0 };
    let Ok(mut s) = s.lock() else { return 0 };
    s.invalidate();
    let (Some(origin), Some(wire), Some(root), Ok(epoch)) = (
        string(&mut env, &origin, 64),
        string(&mut env, &wire, 1024),
        string(&mut env, &root, 4096),
        u64::try_from(g),
    ) else {
        return 0;
    };
    u8::from(s.auto.begin_after_identity(&origin, &wire, Path::new(&root), epoch, Instant::now()))
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAutoSectionStage(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    wire: JString,
    origin: JString,
    _unused_root: JString,
    g: jlong,
) -> jni::sys::jint {
    let Some(s) = session(h) else { return 5 };
    let Ok(mut s) = s.lock() else { return 5 };
    let (Some(section), Some(origin), Ok(epoch)) = (
        string(&mut env, &key, 28).and_then(|k| named(&k)),
        string(&mut env, &origin, 64),
        u64::try_from(g),
    ) else {
        s.invalidate();
        return 5;
    };
    if s.profile_chain.is_some() {s.invalidate();return 5;}
    let raw = string(&mut env, &wire, 256 * 1024).unwrap_or_default();
    s.auto.stage(section, &raw, &origin, epoch, Instant::now()) as i32
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeSectionLink(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    wire: JString,
    origin: JString,
    path: JString,
    _unused_root: JString,
    g: jlong,
) -> jstring {
    let Some(s) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(mut s) = s.lock() else {
        return std::ptr::null_mut();
    };
    let (Some(section), Some(origin), Some(path), Some(wire), Ok(epoch)) = (
        string(&mut env, &key, 28).and_then(|k| named(&k)),
        string(&mut env, &origin, 64),
        string(&mut env, &path, 1024),
        string(&mut env, &wire, 4096),
        u64::try_from(g),
    ) else {
        return std::ptr::null_mut();
    };
    if s.profile_chain.is_some() {s.invalidate();return std::ptr::null_mut();}
    s.auto
        .link(section, &wire, &origin, &path, epoch, Instant::now())
        .map(|p| doc(&env, &p))
        .unwrap_or(std::ptr::null_mut())
}
/// Dedicated opt-in for UID-less section pages. The existing strict auto
/// protocol remains separate and cannot consume provisional captures.
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeBeginAutoSectionsFromProfile(
    mut env: JNIEnv, _: JClass, h: jlong, origin: JString, wire: JString,
    root: JString, path: JString, g: jlong,
) -> jni::sys::jboolean {
    let Some(_guard) = super::android_reset::operation_guard() else { return 0; };
    let Some(state)=session(h) else {return 0;};
    let Ok(mut s)=state.lock() else {return 0;};
    s.invalidate();
    let (Some(origin),Some(wire),Some(root),Some(path),Ok(epoch))=(
        string(&mut env,&origin,64),string(&mut env,&wire,1024),string(&mut env,&root,4096),
        string(&mut env,&path,1024),u64::try_from(g)) else {return 0;};
    s.profile_chain=crate::profile_chain::ProfileChain::begin(&origin,&wire,Path::new(&root),&path,epoch,Instant::now());
    u8::from(s.profile_chain.is_some())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAutoSectionStageAt(
    mut env: JNIEnv, _: JClass, h: jlong, key: JString, wire: JString,
    origin: JString, path: JString, _unused_root: JString, g: jlong,
) -> jni::sys::jint {
    let Some(state)=session(h) else {return 5;};
    let Ok(mut s)=state.lock() else {return 5;};
    let (Some(section),Some(origin),Some(path),Some(wire),Ok(epoch))=(
        string(&mut env,&key,28).and_then(|key|named(&key)),string(&mut env,&origin,64),
        string(&mut env,&path,1024),string(&mut env,&wire,256*1024),u64::try_from(g))
        else {s.invalidate();return 5;};
    s.profile_chain.as_mut().map_or(5,|chain|chain.stage(section,&wire,&origin,&path,epoch,Instant::now()) as i32)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeSectionLinkAt(
    mut env: JNIEnv, _: JClass, h: jlong, key: JString, wire: JString,
    origin: JString, path: JString, _unused_root: JString, g: jlong,
) -> jstring {
    use crate::profile_chain::{LinkOutcome, LINK_ACCOUNT_BOUNDARY};
    let Some(state)=session(h) else {return doc(&env,LINK_ACCOUNT_BOUNDARY);};
    let Ok(mut s)=state.lock() else {return doc(&env,LINK_ACCOUNT_BOUNDARY);};
    let (Some(section),Some(origin),Some(path),Some(wire),Ok(epoch))=(
        string(&mut env,&key,28).and_then(|key|named(&key)),string(&mut env,&origin,64),
        string(&mut env,&path,1024),string(&mut env,&wire,4096),u64::try_from(g))
        else {s.invalidate();return doc(&env,LINK_ACCOUNT_BOUNDARY);};
    let outcome=s.profile_chain.as_mut().map_or(LinkOutcome::AccountBoundary,
        |chain|chain.link_outcome(section,&wire,&origin,&path,epoch,Instant::now()));
    match outcome {
        LinkOutcome::Path(path) => doc(&env,&path),
        LinkOutcome::Unavailable => std::ptr::null_mut(),
        LinkOutcome::AccountBoundary => doc(&env,LINK_ACCOUNT_BOUNDARY),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeProfileReturnPath(
    mut env: JNIEnv, _: JClass, h: jlong, origin: JString, path: JString, g: jlong,
) -> jstring {
    let Some(state)=session(h) else {return std::ptr::null_mut();};
    let Ok(mut s)=state.lock() else {return std::ptr::null_mut();};
    let (Some(origin),Some(path),Ok(epoch))=(string(&mut env,&origin,64),string(&mut env,&path,1024),u64::try_from(g))
        else {s.invalidate();return std::ptr::null_mut();};
    s.profile_chain.as_mut().and_then(|chain|chain.return_path(&origin,&path,epoch,Instant::now()))
        .map(|path|doc(&env,&path)).unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeVerifyProfileReturn(
    mut env: JNIEnv, _: JClass, h: jlong, wire: JString, origin: JString, path: JString, g: jlong,
) -> jni::sys::jboolean {
    let Some(state)=session(h) else {return 0;};
    let Ok(mut s)=state.lock() else {return 0;};
    let (Some(wire),Some(origin),Some(path),Ok(epoch))=(string(&mut env,&wire,1024),string(&mut env,&origin,64),
        string(&mut env,&path,1024),u64::try_from(g)) else {s.invalidate();return 0;};
    u8::from(s.profile_chain.as_mut().is_some_and(|chain|chain.verify_return(&wire,&origin,&path,epoch,Instant::now())))
}

/// Read-only route approval before account identity exists. An existing
/// short-lived section handle only bounds this native operation; it is never
/// promoted to an account or auto-sync session by discovering a Profile URL.
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeProfileBootstrapLink(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    wire: JString,
    origin: JString,
    current_path: JString,
    g: jlong,
) -> jstring {
    let Some(_reset_admission) = super::android_reset::operation_guard() else {
        return std::ptr::null_mut();
    };
    let Some(state) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(_unchanged_session) = state.lock() else {
        return std::ptr::null_mut();
    };
    let (Some(wire), Some(origin), Some(current_path), Ok(epoch)) = (
        string(&mut env, &wire, 4096),
        string(&mut env, &origin, 64),
        string(&mut env, &current_path, 1024),
        u64::try_from(g),
    ) else {
        return std::ptr::null_mut();
    };
    if epoch == 0 {
        return std::ptr::null_mut();
    }
    crate::sync::wire::profile_bootstrap_path(&origin, &current_path, &wire)
        .map(|path| doc(&env, &path))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAutoSummary(
    env: JNIEnv,
    _: JClass,
    h: jlong,
) -> jstring {
    let Some(s) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(mut s) = s.lock() else {
        return std::ptr::null_mut();
    };
    let groups = match s.profile_chain.as_mut() {
        Some(chain) => chain.summary(Instant::now()),
        None => s.auto.summary(Instant::now()),
    };
    let Ok(groups) = groups else {
        return std::ptr::null_mut();
    };
    let mut out = start("Review collected sections");
    out.push_str("<p>Nothing has been saved. These are records read during this foreground pass, not a fresh measurement when you tap Save. A first save links this preview to the student shown on the official page.</p><ul>");
    for g in groups {
        let _ = write!(out, "<li>{}: ", g.section.label());
        if g.collected {
            let _ = write!(out, "{} records offered, {} withheld", g.rows, g.withheld);
            if g.has_cgpa {
                out.push_str("; official cumulative GPA available")
            }
        } else {
            out.push_str("unavailable; no saved records will be removed")
        };
        out.push_str("</li>")
    }
    out.push_str("</ul></main></html>");
    doc(&env, &out)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAutoSaveIdentityMatches(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    wire: JString,
    origin: JString,
    g: jlong,
) -> jni::sys::jboolean {
    let Some(s) = session(h) else { return 0 };
    let Ok(mut s) = s.lock() else { return 0 };
    let (Some(wire), Some(origin), Ok(epoch)) = (
        string(&mut env, &wire, 1024),
        string(&mut env, &origin, 64),
        u64::try_from(g),
    ) else {
        s.invalidate();
        return 0;
    };
    u8::from(match s.profile_chain.as_mut() {
        Some(chain) => chain.can_confirm(&wire,&origin,epoch,Instant::now()),
        None => s.auto.can_confirm_identity(&wire, &origin, epoch, Instant::now()),
    })
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitAutoSections(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    wire: JString,
    origin: JString,
    root: JString,
    g: jlong,
) -> jstring {
    commit_auto_sections(env, h, wire, origin, root, g, 0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitAutoSectionsWithOfflineSession(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    wire: JString,
    origin: JString,
    root: JString,
    g: jlong,
    offline_handle: jlong,
) -> jstring {
    commit_auto_sections(env, h, wire, origin, root, g, offline_handle)
}
fn commit_auto_sections(
    mut env: JNIEnv,
    h: jlong,
    wire: JString,
    origin: JString,
    root: JString,
    g: jlong,
    offline_handle: jlong,
) -> jstring {
    let Some(s) = session(h) else {
        return std::ptr::null_mut();
    };
    let Ok(mut s) = s.lock() else {
        return std::ptr::null_mut();
    };
    let (Some(wire), Some(origin), Some(root), Ok(epoch), Some(at)) = (
        string(&mut env, &wire, 1024),
        string(&mut env, &origin, 64),
        string(&mut env, &root, 4096),
        u64::try_from(g),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|t| i64::try_from(t.as_millis()).ok()),
    ) else {
        s.invalidate();
        return std::ptr::null_mut();
    };
    let root = Path::new(&root);
    let mut out = start("Collected records: save receipt");
    // One admitted Auto Save may bind a genuinely unbound account and then
    // write its several agreed sections. Check admission once around ALL of
    // auto.confirm, never downgrade or re-interpret its intermediate binding
    // as a second unrelated returning operation.
    let receipt = super::android_pin::with_official_write(offline_handle, root, || {
        match s.profile_chain.as_mut() {
            Some(chain) => chain.confirm(&wire,&origin,epoch,root,at,Instant::now()),
            None => s.auto.confirm(&wire, &origin, epoch, root, at, Instant::now()),
        }
    });
    match receipt {
        Some(Ok(receipt)) => {
            mark_confirmed_save(
                &mut out,
                receipt.groups.iter().any(|(_, r)| {
                    r.as_ref().is_some_and(|r| r.saved > 0 || r.cgpa_saved)
                }),
            );
            out.push_str("<ul>");
            for (section, receipt) in receipt.groups {
                let _ = write!(out, "<li>{}: ", section.label());
                if let Some(r) = receipt {
                    let _ = write!(out, "{} of {} records saved; {} withheld", r.saved, r.offered, r.withheld);
                    if r.cgpa_offered {
                        out.push_str(if r.cgpa_saved { "; official cumulative GPA saved" } else { "; GPA save unconfirmed" });
                    }
                } else { out.push_str("no confirmed save"); }
                out.push_str("</li>");
            }
            out.push_str("</ul>");
        }
        Some(Err(_)) => out.push_str("<p>Save not confirmed. Check that the official account and current page are unchanged and start a new review.</p>"),
        None => {
            s.invalidate();
            out.push_str("<p>Save not confirmed. Unlock this local account again and start a new review.</p>");
        }
    }
    out.push_str("</main></html>");
    doc(&env, &out)
}

pub(super) fn any_handles() -> bool {
    table().lock().map_or(true, |t| !t.map.is_empty())
}


#[cfg(test)]
mod save_receipt_tests {
    use super::*;

    #[test]
    fn native_marker_requires_a_real_row_or_official_cgpa_receipt() {
        let make = |saved, cgpa_saved| Receipt {
            section: crate::sync::Section::Attendance,
            saved,
            offered: 1,
            withheld: 0,
            cgpa_offered: cgpa_saved,
            cgpa_saved,
        };
        let marker = format!("<!doctype html>{CONFIRMED_SAVE_MARKER}<html");
        assert!(html_receipt(Ok(make(1, false))).starts_with(&marker));
        assert!(html_receipt(Ok(make(0, true))).starts_with(&marker));
        assert!(!html_receipt(Ok(make(0, false))).contains(CONFIRMED_SAVE_MARKER));
        assert!(!html_receipt(Err(Error::Stale)).contains(CONFIRMED_SAVE_MARKER));
        assert!(!html_receipt(Err(Error::NotSaved)).contains(CONFIRMED_SAVE_MARKER));
    }
}
