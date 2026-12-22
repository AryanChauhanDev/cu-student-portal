#!/usr/bin/env python3
"""Synthetic JVM checks of the exact host-jni-qa library. Never uses CUIMS."""
import argparse
from pathlib import Path
import subprocess
import tempfile
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--lib',required=True,type=Path)
p.add_argument('--jdk',required=True,type=Path)
a=p.parse_args();here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory(prefix='cu-profile-chain-jni-') as tmp:
    work=Path(tmp);root=work/'private';root.mkdir(mode=0o700);classes=work/'classes';classes.mkdir()
    subprocess.run([a.jdk/'bin/javac','-d',classes,here/'MainActivity.java'],check=True)
    subprocess.run([a.jdk/'bin/java','-cp',classes,'com.aryan.custudentportal.rustpreview.MainActivity',a.lib.resolve(),root],check=True)
    assert not list(root.iterdir()), 'native readonly chain changed private root'
