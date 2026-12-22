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
        for table in ["subjects","slots","assessments","semester_results","module_items","sync_log"]:
            assert db.execute("SELECT count(*) FROM "+table+" WHERE source!='cuims-webview'").fetchone() == (0,), (filename, table)
        results.append({"fixture": filename, "sections": counts, "integrity": "ok", "source": "cuims-webview"})
print(json.dumps({"synthetic_activity_sqlite_reopened": results, "live_cuims": False}))
