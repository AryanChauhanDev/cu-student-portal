#!/usr/bin/env python3
"""Reopen synthetic Activity/JNI outputs; never inspect a user's app database."""
import json
from pathlib import Path
import sqlite3
import sys

root = Path(sys.argv[1]).resolve()
results = []
for filename, name in [("uidless-chain-all-sections.sqlite", "Fixture Student"),
                       ("direct-profile-all-sections.sqlite", "Sample Student")]:
    path = root / filename
    if not path.is_file():
        raise SystemExit("Missing successful Activity receipt: " + filename)
    with sqlite3.connect(path.as_uri()+"?mode=ro", uri=True) as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",), filename
        profile = dict(db.execute("SELECT field,value FROM observed_profile"))
        assert profile.get("student_name") == name, (filename, profile)
        counts = {"profile": 1}
        for section, table in [("attendance","subjects"), ("timetable","slots"),
                               ("marks","assessments"), ("result","semester_results")]:
            counts[section] = db.execute("SELECT count(*) FROM "+table).fetchone()[0]
            assert counts[section] > 0, (filename, section)
        assert db.execute("SELECT max(baseTotal) FROM subjects").fetchone()[0] > 0
        for kind in ["syllabus", "datesheet", "notices", "messages", "fees", "leaves", "hostel"]:
            counts[kind] = db.execute("SELECT count(*) FROM module_items WHERE kind=?", (kind,)).fetchone()[0]
            assert counts[kind] > 0, (filename, kind)
        assert len(counts) == 12
        assert db.execute("SELECT value FROM official_cgpa WHERE slot=1").fetchone() == (8.25,)
        for table in ["subjects","slots","assessments","semester_results","sync_log"]:
            assert db.execute("SELECT count(*) FROM "+table+" WHERE source!='cuims-webview'").fetchone() == (0,), (filename, table)
        assert db.execute("SELECT count(*) FROM module_items WHERE kind!='fees' AND source!='cuims-webview'").fetchone() == (0,)
        # Existing typed Fees v2 provenance binds receipt 9 and the amount-only
        # presence mask 1. Missing paid/balance values must remain unavailable,
        # not be converted into a manufactured zero or a generic source string.
        assert db.execute("SELECT title,date,amount,paid,status,source FROM module_items WHERE kind='fees'").fetchall() == [
            ("Tuition", "2026-12-28", 1200.0, -1.0, "", "cuims-webview:fee:v2:9:1:-")
        ], filename
        assert db.execute("SELECT source,detail,count FROM sync_log WHERE id=9").fetchone() == ("cuims-webview", ",Fees,", 1), filename
        results.append({"fixture": filename, "sections": counts, "integrity": "ok", "source": "cuims-webview"})
partial = root / "unavailable-attendance-partial.sqlite"
if not partial.is_file():
    raise SystemExit("Missing explicit-unavailable Activity receipt")
with sqlite3.connect(partial.as_uri()+"?mode=ro", uri=True) as db:
    assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    assert db.execute("SELECT count(*) FROM sync_log WHERE instr(detail,',Attendance,')>0").fetchone() == (0,)
    assert db.execute("SELECT count(*) FROM subjects WHERE baseTotal!=0 OR baseAttended!=0").fetchone() == (0,)
    assert db.execute("SELECT count(*) FROM slots").fetchone()[0] > 0
    assert db.execute("SELECT count(*) FROM assessments").fetchone()[0] > 0
    assert db.execute("SELECT count(*) FROM semester_results").fetchone()[0] > 0
print(json.dumps({"synthetic_activity_sqlite_reopened": results, "partial_attendance": "unavailable, not invented", "live_cuims": False}))
