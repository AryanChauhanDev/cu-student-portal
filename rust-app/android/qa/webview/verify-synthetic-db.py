#!/usr/bin/env python3
"""Only opens a fresh lab emulator's project-owned synthetic receipt."""
import json, sqlite3, sys
from pathlib import Path
p=Path(sys.argv[1]).resolve()
with sqlite3.connect(p.as_uri()+'?mode=ro',uri=True) as db:
    assert db.execute('PRAGMA integrity_check').fetchone()==('ok',)
    profile=dict(db.execute('SELECT field,value FROM observed_profile'))
    assert profile.get('student_name')=='Fixture Student', profile
    counts={'profile':1}
    for name,table in [('attendance','subjects'),('timetable','slots'),('marks','assessments'),('result','semester_results')]:
        counts[name]=db.execute('SELECT count(*) FROM '+table).fetchone()[0]
        assert counts[name]>0,name
        assert db.execute("SELECT count(*) FROM "+table+" WHERE source!='cuims-webview'").fetchone()==(0,)
    for kind in ['syllabus','datesheet','notices','messages','fees','leaves','hostel']:
        counts[kind]=db.execute('SELECT count(*) FROM module_items WHERE kind=?',(kind,)).fetchone()[0]
        assert counts[kind]>0,kind
    assert db.execute('SELECT max(baseAttended),max(baseTotal) FROM subjects').fetchone()==(8,10)
    assert db.execute('SELECT value FROM official_cgpa WHERE slot=1').fetchone()==(8.25,)
    print(json.dumps({'sections':counts,'integrity':'ok','synthetic':True}))
