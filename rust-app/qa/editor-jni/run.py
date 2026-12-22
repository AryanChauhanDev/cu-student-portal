#!/usr/bin/env python3
"""Synthetic data only. Prebuild --features host-jni-qa and --example seed_editor_qa."""
import argparse,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
for x in ('lib','seed','jdk'): p.add_argument('--'+x,required=True,type=Path)
a=p.parse_args();base=Path(__file__).resolve().parent
d=base.parents[1]/'android/src/main/java/com/aryan/custudentportal/rustpreview'
with tempfile.TemporaryDirectory(prefix='cu-editor-jni-') as temp:
    t=Path(temp);root=t/'account';root.mkdir(mode=0o700);cls=t/'cls';cls.mkdir()
    subprocess.run([a.seed.resolve(),'--synthetic-empty-root',root],check=True)
    academic=sorted([*root.glob("cuims-*.sqlite"), *root.glob("academic-*.db")])
    assert len(academic)==2
    before={p.name:p.read_bytes() for p in academic}
    subprocess.run([a.jdk/'bin/javac','-d',cls,base/'MainActivity.java',base.parent/'explicit-pin-fixture/NativePinPrompt.java',d/'EditorNative.java',d/'EditorRoutes.java',d/'InlineChoices.java',d/'DateSheetClock.java'],check=True)
    subprocess.run([a.jdk/'bin/java','-cp',cls,'com.aryan.custudentportal.rustpreview.MainActivity',a.lib.resolve(),root],check=True)
    assert {p.name:p.read_bytes() for p in academic}==before, "retired editor changed academic caches"
    print("Both authoritative and legacy database bytes stayed unchanged.")
