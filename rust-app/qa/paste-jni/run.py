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
    academic = sorted([*root.glob("academic-*.db"), *root.glob("cuims-*.sqlite")])
    assert len(academic) == 2, academic
    before = {f.name: f.read_bytes() for f in academic}
    subprocess.run([args.jdk/"bin/javac","-d",classes,here/"MainActivity.java",
        here.parent/"explicit-pin-fixture/NativePinPrompt.java",src/"PasteRoutes.java",src/"PasteNative.java"],check=True)
    subprocess.run([args.jdk/"bin/java","-cp",classes,"com.aryan.custudentportal.rustpreview.MainActivity",
        args.lib.resolve(),root],check=True)
    assert {f.name: f.read_bytes() for f in academic} == before, "retired JNI altered cache bytes"
    official, = root.glob("cuims-*.sqlite")
    legacy, = root.glob("academic-*.db")
    for file, expected in [(official, ("QAF001",9,10)), (legacy, ("OLD001",1,3))]:
        with sqlite3.connect(file.as_uri()+"?mode=ro",uri=True) as db:
            rows=db.execute("SELECT code,baseAttended,baseTotal FROM subjects").fetchall()
            assert rows == [expected], rows
            stamps=db.execute("SELECT at,source,count FROM sync_log ORDER BY id").fetchall()
            assert len(stamps) == (2 if file == official else 1), stamps
    print("SQLite bytes, reviewed records, and receipt counts unchanged after denied paste JNI.")
