#!/usr/bin/env python3
"""Synthetic offline acceptance, against the host-jni-qa cdylib (JDK 17+)."""
from contextlib import closing
import argparse
import json
from pathlib import Path
import re
import sqlite3
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--library", required=True, type=Path)
    p.add_argument("--java", default="java"); p.add_argument("--javac", default="javac")
    a = p.parse_args()
    lib = a.library.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="cu-private-jni-") as t:
        base = Path(t); out = base / "classes"; private = base / "private"
        out.mkdir(mode=0o700); private.mkdir(mode=0o700)
        subprocess.run([a.javac,"--release","17","-d",str(out),str(HERE/"MainActivity.java")],check=True,timeout=40)
        result = subprocess.run([a.java,"-Djava.awt.headless=true","-cp",str(out),
            "com.aryan.custudentportal.rustpreview.MainActivity",str(lib),str(private)],
            check=True, text=True, stdout=subprocess.PIPE, timeout=90)
        count = re.fullmatch(r"PrivateServicesJNI: (\d+) checks passed\n",result.stdout)
        if not count or int(count[1])<80: raise AssertionError("no JNI receipt")
        # Reopen a protected but unrelated account independently after JVM exit;
        # the tested reset cannot affect this fixture's real SQLite rows.
        other, = (private/"two").glob("cuims-*.sqlite")
        with closing(sqlite3.connect(other.resolve().as_uri()+"?mode=ro",uri=True)) as db:
            rows=db.execute("SELECT name,baseAttended,baseTotal,source FROM subjects").fetchall()
            if rows != [("Synthetic Calculus",8,10,"cuims-webview")]: raise AssertionError("foreign row changed")
        if list((private/"one").iterdir()) != [private/"one"/"unrelated.keep"]: raise AssertionError("unexpected reset residue")
        third,=(private/"academic-clear-only").glob("cuims-*.sqlite")
        with closing(sqlite3.connect(third.resolve().as_uri()+"?mode=ro",uri=True)) as db:
            for table in ("subjects","slots","attendance_records","assessments","semester_results","module_items","sync_log"):
                if db.execute("SELECT count(*) FROM "+table).fetchone()!=(0,): raise AssertionError("academic clear incomplete")
        print(json.dumps({"jni_and_fixture_checks":int(count[1]),"foreign_account_reopened":True,
            "scoped_reset_only":True,"os_and_cookie_callbacks":"simulated","live_account":False,"android_device":False}))
if __name__=="__main__": main()
