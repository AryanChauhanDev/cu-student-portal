#!/usr/bin/env python3
"""Synthetic only: cargo build --features host-jni-qa --example seed_editor_qa."""
import argparse
from pathlib import Path
import sqlite3
import subprocess
import tempfile

p=argparse.ArgumentParser(description=__doc__)
for option in ("lib","seed","jdk"):
    p.add_argument("--"+option,required=True,type=Path)
args=p.parse_args()
here=Path(__file__).resolve().parent
src=here.parents[1]/"android/src/main/java/com/aryan/custudentportal/rustpreview"
with tempfile.TemporaryDirectory(prefix="cu-paste-jni-") as work:
    root=Path(work)/"private"
    root.mkdir(mode=0o700)
    classes=Path(work)/"classes"
    classes.mkdir()
    subprocess.run([args.seed.resolve(),"--synthetic-empty-root",root],check=True)
    subprocess.run([args.jdk/"bin/javac","-d",classes,here/"MainActivity.java",
        here.parent/"explicit-pin-fixture/NativePinPrompt.java",src/"PasteRoutes.java",src/"PasteNative.java"],check=True)
    subprocess.run([args.jdk/"bin/java","-cp",classes,"com.aryan.custudentportal.rustpreview.MainActivity",
        args.lib.resolve(),root],check=True)
    files=list(root.glob("academic-*.db"))
    assert len(files)==1
    with sqlite3.connect(files[0].as_uri()+"?mode=ro",uri=True) as db:
        rows=db.execute("SELECT code,baseAttended,baseTotal,source FROM subjects ORDER BY code").fetchall()
        assert rows[0]==("LOCAL1",0,4,"paste:v1") and rows[1][:3]==("QAF001",9,10) and rows[1][3].startswith("cuims"),rows
        stamps=db.execute("SELECT at,source,count FROM sync_log ORDER BY id").fetchall()
        assert len(stamps)==1 and stamps[0][0]==1 and stamps[0][1].startswith("cuims") and stamps[0][2]==1,stamps
    print("SQLite provenance: one reviewed local row; official counts and sync stamp unchanged.")
