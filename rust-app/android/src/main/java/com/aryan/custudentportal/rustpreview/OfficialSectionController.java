package com.aryan.custudentportal.rustpreview;

import java.net.URI;
import java.net.URISyntaxException;

/** Explicit official-pane flow. Call on the UI thread. Native calls should be
 * serialized by the Activity adapter. This class creates no WebView, network
 * client, web-to-native bridge, timers or private files. */
final class OfficialSectionController {
    // Native-only terminal result. It is never a URL and must not be treated
    // like an ordinary missing section link, which may safely be skipped.
    static final String TERMINAL_ACCOUNT_BOUNDARY = "!account-boundary";
    enum Section {
        PROFILE("profile"), ATTENDANCE("attendance"), TIMETABLE("timetable"),
        MARKS("marks"), SYLLABUS("syllabus"), RESULT("result"), DATE_SHEET("date-sheet"),
        NOTICES("notices"), MESSAGES("messages"), FEES("fees"), LEAVES("leaves"),
        HOSTEL_MESS("hostel-mess");
        final String key;
        Section(String key) { this.key = key; }
    }
    enum Task { REVIEW, CONFIRM, AUTO_READ, AUTO_LINK }
    enum Read { READY, UNAVAILABLE, RETRY, NEED_LINK, HUMAN_STEP, WRONG_ACCOUNT }
    private enum Phase { IDLE, REVIEW, REVIEW_READY, CONFIRM, AUTO_READ, AUTO_LINK, AUTO_WAIT, AUTO_READY, AUTO_RETURN_WAIT }

    /** Adapter supplies the actually committed pane, not a URL supplied by JS.
     * If the pane is paused, hidden, replaced, or between document commits,
     * pass null or call cancel(). No document blob or credentials enter here. */
    static final class Document {
        final Object view;
        final long epoch;
        private final String url;
        final String origin;
        private final String path;
        private final boolean plainGet;
        private Document(Object view, long epoch, String url, String origin, URI parsed) {
            this.view=view; this.epoch=epoch; this.url=url; this.origin=origin;
            this.path=parsed.getRawPath();
            plainGet=parsed.getRawQuery()==null && parsed.getRawFragment()==null;
        }
        static Document committed(Object view, long epoch, String url, boolean foreground) {
            if (!foreground || view==null || epoch<=0 || url==null || url.length()>2048) return null;
            String origin=OriginPolicy.portalOrigin(url);
            if (origin==null) return null;
            try { return new Document(view,epoch,url,origin,new URI(url)); }
            catch (URISyntaxException invalid) { return null; }
        }
        boolean isPlainGet() { return plainGet; }
        boolean same(Document other) {
            return other!=null && view==other.view && epoch==other.epoch
                    && origin.equals(other.origin) && url.equals(other.url);
        }
    }

    static final class Ticket {
        final Task task;
        final Section section;
        final long flow;
        private final Document document;
        private Ticket(Task task, Section section, long flow, Document document) {
            this.task=task; this.section=section; this.flow=flow; this.document=document;
        }
        String origin() { return document.origin; }
        long documentEpoch() { return document.epoch; }
    }
    static final class Step {
        final Ticket read;
        final String safeGetUrl;
        final boolean ready;
        private Step(Ticket read, String url, boolean ready) {
            this.read=read; this.safeGetUrl=url; this.ready=ready;
        }
        private static Step read(Ticket ticket) { return new Step(ticket,null,false); }
        private static Step get(String url) { return new Step(null,url,false); }
        private static Step ready() { return new Step(null,null,true); }
    }

    /** Every method is an adapter to the native typed wire/receipt boundary,
     * not a JS API. preview and autoStage must not bind an account or write. */
    interface NativeAccess {
        void invalidate(long flow);
        boolean preview(Ticket ticket, String wire);
        boolean saveReviewed(Ticket ticket, String freshWire);
        boolean beginAuto(long flow, String origin);
        Read autoStage(Ticket ticket, String wire);
        String approveGetPath(Ticket ticket, String wire);
    }

    private static final int MAX_WIRE=256*1024;
    private static final int MAX_RETRIES=3;
    private final NativeAccess nativeAccess;
    private Phase phase=Phase.IDLE;
    private long serial=0;
    private Ticket active;
    private Ticket approvedReview;
    private Document autoDocument;
    private String awaitedPath;
    private int position;
    private int retries;
    private boolean lookedForGet;

    OfficialSectionController(NativeAccess nativeAccess) {
        if (nativeAccess==null) throw new IllegalArgumentException("native access required");
        this.nativeAccess=nativeAccess;
    }

    void cancel() {
        long previous=serial;
        phase=Phase.IDLE; active=null; approvedReview=null; autoDocument=null;
        awaitedPath=null; position=0; retries=0; lookedForGet=false;
        if (previous>0) nativeAccess.invalidate(previous);
    }

    private boolean freshFlow() {
        cancel();
        if (serial==Long.MAX_VALUE) return false;
        serial++;
        return true;
    }

    private Ticket issue(Task task, Section section, Document doc) {
        active=new Ticket(task,section,serial,doc);
        return active;
    }

    private boolean matches(Ticket callback, Document current) {
        return callback!=null && active==callback && callback.flow==serial && callback.document.same(current);
    }

    private static boolean wireAvailable(String wire) {
        return wire!=null && !wire.isEmpty() && wire.length()<=MAX_WIRE;
    }

    /** Button handler: never call automatically on the sign-in page callback. */
    Ticket beginReview(Section target, Document committed) {
        if (target==null || committed==null || !freshFlow()) return null;
        phase=Phase.REVIEW;
        return issue(Task.REVIEW,target,committed);
    }

    boolean didReview(Ticket callback, Document committed, String wire) {
        if (phase!=Phase.REVIEW || !matches(callback,committed)) return false;
        active=null;
        if (!wireAvailable(wire) || !nativeAccess.preview(callback,wire)) { cancel(); return false; }
        approvedReview=callback;
        phase=Phase.REVIEW_READY;
        return true;
    }

    /** Independent positive user action. Caller re-evaluates the fixed capture
     * asset on the same document; passed wire must be the fresh result. */
    Ticket beginConfirm(Document committed) {
        if (phase!=Phase.REVIEW_READY || !approvedReview.document.same(committed)) return null;
        phase=Phase.CONFIRM;
        return issue(Task.CONFIRM,approvedReview.section,committed);
    }

    boolean didConfirm(Ticket callback, Document committed, String freshWire) {
        if (phase!=Phase.CONFIRM || !matches(callback,committed)) return false;
        // Consume before JNI: duplicates cannot authorize another write.
        active=null; approvedReview=null; phase=Phase.IDLE;
        if (!wireAvailable(freshWire)) { cancel(); return false; }
        return nativeAccess.saveReviewed(callback,freshWire);
    }

    /** Explicit foreground selection; native validates existing scope before
     * admitting a multi-section capture. This controller only stages reads. */
    Step beginAuto(Document committed) {
        if (committed==null || !freshFlow()) return null;
        if (!nativeAccess.beginAuto(serial,committed.origin)) { cancel(); return null; }
        autoDocument=committed;
        phase=Phase.AUTO_READ;
        return Step.read(issue(Task.AUTO_READ,Section.values()[0],committed));
    }

    Step didAutoRead(Ticket callback, Document committed, String wire) {
        if (phase!=Phase.AUTO_READ || !matches(callback,committed)) return null;
        active=null;
        Read result=wireAvailable(wire) ? nativeAccess.autoStage(callback,wire) : Read.UNAVAILABLE;
        if (result==null || result==Read.HUMAN_STEP || result==Read.WRONG_ACCOUNT) { cancel(); return null; }
        if (result==Read.RETRY && retries<MAX_RETRIES) {
            // Adapter may wait before evaluating, but must recheck this ticket.
            retries++;
            return Step.read(issue(Task.AUTO_READ,callback.section,committed));
        }
        // A dashboard card can repeat a section heading without its data.
        // Try one independently account- and origin-checked visible GET link
        // after bounded reads, even if the heading was already recognized.
        if (!lookedForGet && (result==Read.NEED_LINK || result==Read.RETRY)) {
            lookedForGet=true;
            phase=Phase.AUTO_LINK;
            return Step.read(issue(Task.AUTO_LINK,callback.section,committed));
        }
        return advance(committed);
    }

    Step didFindGet(Ticket callback, Document committed, String wire) {
        if (phase!=Phase.AUTO_LINK || !matches(callback,committed)) return null;
        active=null;
        String path=wireAvailable(wire) ? nativeAccess.approveGetPath(callback,wire) : null;
        if (TERMINAL_ACCOUNT_BOUNDARY.equals(path)) { cancel(); return null; }
        if (!plainRelativePath(path) || path.equals(committed.path)) return advance(committed);
        awaitedPath=path;
        autoDocument=committed;
        phase=Phase.AUTO_WAIT;
        return Step.get(committed.origin+path);
    }

    /** Invoke ONLY for the host's main-frame onPageCommitVisible callback.
     * An unexpected redirect, origin change, or mismatched view cancels the run.
     * The old same-URL epoch cannot admit any capture. */
    Step didCommitGet(Document current) {
        boolean returning = phase==Phase.AUTO_RETURN_WAIT;
        if (phase!=Phase.AUTO_WAIT && !returning) return null;
        if (current==null || autoDocument==null || current.view!=autoDocument.view ||
                !current.origin.equals(autoDocument.origin) || !current.plainGet ||
                !awaitedPath.equals(current.path)) { cancel(); return null; }
        if (current.epoch<=autoDocument.epoch) return null;
        autoDocument=current; awaitedPath=null; retries=0;
        if (returning) {
            phase=Phase.AUTO_READY;
            return Step.ready();
        }
        phase=Phase.AUTO_READ;
        return Step.read(issue(Task.AUTO_READ,Section.values()[position],current));
    }

    private Step advance(Document committed) {
        position++;
        retries=0;
        lookedForGet=false;
        if (position>=Section.values().length) {
            phase=Phase.AUTO_READY;
            return Step.ready();
        }
        autoDocument=committed;
        phase=Phase.AUTO_READ;
        return Step.read(issue(Task.AUTO_READ,Section.values()[position],committed));
    }

    /** A native-authorized return to the original observed Profile. No new
     * section read is issued here. The adapter must verify fresh final identity
     * before asking native to promote provisional observations or save them. */
    Step beginProfileReturn(Document committed, String nativeApprovedPath) {
        if (phase!=Phase.AUTO_READY || committed==null || autoDocument==null
                || !autoDocument.same(committed) || !plainRelativePath(nativeApprovedPath)) return null;
        if (nativeApprovedPath.equals(committed.path)) return Step.ready();
        awaitedPath=nativeApprovedPath;
        phase=Phase.AUTO_RETURN_WAIT;
        return Step.get(committed.origin+nativeApprovedPath);
    }

    /** Only for retrieving an in-memory native staged review; supply no output
     * here other than a summary until a separate trusted user Save. */
    long readyFlow(Document committed) {
        return phase==Phase.AUTO_READY && autoDocument.same(committed) ? serial : 0;
    }

    boolean isPending(Ticket ticket, Document committed) {
        return matches(ticket,committed);
    }

    /** Protocol selection only, never permission to navigate or save. Native
     * repeats the full path and identity validation before admitting the chain. */
    static boolean selectsProfileProtocol(String path) {
        if (!plainRelativePath(path)) return false;
        if ("/UIMS/frmAccountStudentDetails.aspx".equalsIgnoreCase(path)) return true;
        String[] parts=path.substring(1).toLowerCase(java.util.Locale.ROOT).split("/",-1);
        if (parts.length>5) return false;
        for(int i=0;i<parts.length-1;i++) {
            String dir=parts[i];
            if (!(dir.equals("student") || dir.equals("students") || dir.equals("basicstudent")
                    || dir.equals("portal") || dir.equals("academics") || dir.equals("academic")
                    || dir.equals("studentservices") || dir.equals("services") || dir.equals("examination"))) return false;
        }
        String leaf=parts[parts.length-1];
        if (leaf.equals("frmstudentprofile.aspx")) return true;
        if (leaf.endsWith(".aspx")) leaf=leaf.substring(0,leaf.length()-5);
        if (!leaf.matches("[a-z0-9_-]+")) return false;
        String key=leaf.replace("-","").replace("_","");
        return key.equals("profile") || key.equals("myprofile") || key.equals("studentprofile")
                || key.equals("studentdetails") || key.equals("personaldetails");
    }

    private static boolean plainRelativePath(String path) {
        if (path==null || path.length()<2 || path.length()>151 || path.charAt(0)!='/' ||
                path.contains("//") || !path.matches("/[A-Za-z0-9/_.-]+")) return false;
        for (String segment:path.split("/")) if (".".equals(segment)||"..".equals(segment)) return false;
        return true; // native must separately approve exact known read-only academic route.
    }
}
