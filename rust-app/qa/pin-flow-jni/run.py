#!/usr/bin/env python3
"""Synthetic desktop JNI proof; test no actual Android enrollment or credentials."""
import argparse
from contextlib import closing
import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
CLASS = "com.aryan.custudentportal.rustpreview.MainActivity"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--library", type=Path, required=True)
    p.add_argument("--java", default="java")
    p.add_argument("--javac", default="javac")
    n = p.parse_args()
    library = n.library.resolve(strict=True)
    java, javac = map(shutil.which, (n.java, n.javac))
    if not java or not javac:
        p.error("local JDK unavailable")
    with tempfile.TemporaryDirectory(prefix="cu-pin-flow-jni-") as temp:
        temp = Path(temp)
        classes, root = temp/"classes", temp/"private"
        for path in (classes,root):
            path.mkdir(mode=0o700)
        subprocess.run((javac,"--release","17","-d",str(classes),str(HERE/"MainActivity.java")),
                       check=True,timeout=35)
        output = subprocess.run((java,"-cp",str(classes),CLASS,str(library),str(root)),
                                check=True,capture_output=True,text=True,timeout=60)
        tested = re.fullmatch(r"PinFlowJni: (\d+) checks passed", output.stdout.strip())
        if not tested or not int(tested[1]):
            raise SystemExit("no actual host JNI receipt")
        stores = list(root.glob("academic-*.db"))
        if len(stores) != 1:
            raise AssertionError("expected one exact current-account SQLite database")
        with closing(sqlite3.connect(stores[0].resolve().as_uri()+"?mode=ro",uri=True)) as db:
            rows = db.execute("SELECT name,baseAttended,baseTotal,source FROM subjects").fetchall()
            receipts = db.execute("SELECT detail,count FROM sync_log ORDER BY id").fetchall()
            if rows != [("Synthetic Calculus",9,10,"cuims-webview")] or receipts != [(",Attendance,",1)]*2:
                raise AssertionError("returning or stale admission changed the exact recorded writes")
        print(json.dumps({"jvm_checks":int(tested[1]),"confirmed_writes":2,"retained_rows":1,
                          "lock_replay_admits_old_lease":False,"system_credential_callback_simulated":True,
                          "physical_android_verified":False,"network_requests":0}))


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        if error.stderr:
            print(error.stderr)
        raise SystemExit("native app-PIN acceptance failed")
