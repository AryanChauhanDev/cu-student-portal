#!/usr/bin/env python3
"""Verify actual SDK-compiled Java descriptors against Rust and exported ELF symbols.

This is a build-time ABI audit, not a call, Android install, or device claim.
Run from any directory; provide SDK platform and the actual Android candidate ELF path. A host
fixture build omits the Android-only device-properties symbol and should fail.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

PROJECT = Path(__file__).resolve().parents[1]
PACKAGE = "com.aryan.custudentportal.rustpreview"
PREFIX = "Java_" + PACKAGE.replace(".", "_") + "_"
# Kept to drive the explicit host JNI compatibility fixtures.
# They are not declared by the APK's Java classes and not a production route.
BASELINE_HOST_FIXTURES = {
    PREFIX + "MainActivity_" + name
    for name in ("nativeCommitAttendance", "nativeCommitSection", "nativeCommitAutoSections",
                 "nativeAcceptVerifiedUnlock")
}
TYPES = {
    "jboolean":"Z", "jint":"I", "jlong":"J", "i32":"I", "jstring":"Ljava/lang/String;",
    "JString":"Ljava/lang/String;", "JByteArray":"[B", "JCharArray":"[C",
    "jbyteArray":"[B", "jintArray":"[I", "jlongArray":"[J", "void":"V",
}
RUST_NATIVE = re.compile(r'pub extern "system" fn (Java_[A-Za-z\d_]+)\(\s*([^)]*?)\s*\)(?:\s*->\s*([\w:]+))?\s*\{', re.S)


def run(*args):
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE, timeout=90).stdout


def read_rust():
    seen = {}
    for path in sorted((PROJECT / "src").glob("android*.rs")):
        for m in RUST_NATIVE.finditer(path.read_text(encoding="utf-8")):
            name, args, ret = m.groups()
            argtypes = [a.split(":", 1)[1].strip() for a in args.split(",") if a.strip()]
            if argtypes[:2] != ["JNIEnv", "JClass"] or name in seen:
                raise ValueError(f"Unexpected receiver or duplicate native export: {name}")
            seen[name] = "(" + "".join(TYPES[t] for t in argtypes[2:]) + ")" + TYPES[(ret or "void").rsplit("::", 1)[-1]]
    if not seen:
        raise ValueError("No native Rust declarations found")
    return seen


def read_bytecode(classes, javap):
    seen = {}
    classes_by_name = [".".join(p.relative_to(classes).with_suffix("").parts)
                       for p in sorted(classes.rglob("*.class"))]
    classes_by_name = [c for c in classes_by_name if c.startswith(PACKAGE + ".")]
    # One javap process to avoid JVM startup cost for every generated class.
    lines = run(javap, "-p", "-s", "-classpath", str(classes), *classes_by_name).splitlines()
    klass = None
    for i, line in enumerate(lines):
        header = re.search(r"(?:class|interface|enum)\s+("+re.escape(PACKAGE)+r"\.[\w.$]+)", line)
        if header:
            klass = header.group(1)
            continue
        if not re.search(r"\bnative\b", line):
            continue
        match = re.search(r"\bstatic\b.*\bnative\b.*\s(\w+)\(", line)
        descriptor = re.fullmatch(r"\s*descriptor:\s*(\S+)\s*", lines[i+1])
        if not (klass and match and descriptor) or "$" in klass:
            raise ValueError(f"Unsupported JNI declaration {klass}: {line.strip()}")
        name = PREFIX + klass.rsplit(".", 1)[1] + "_" + match.group(1)
        if name in seen:
            raise ValueError(f"Duplicate or overloaded JNI declaration: {name}")
        seen[name] = descriptor.group(1)
    if not seen:
        raise ValueError("No JNI declarations found in compiled Java")
    return seen


def read_elf_symbols(library, nm):
    out = run(nm, "--dynamic", "--defined-only", "--format=posix", str(library))
    return {s.split()[0] for s in out.splitlines() if s.startswith(PREFIX)}


def verify(bytecode, rust, symbols):
    absent = sorted(set(bytecode) - set(rust))
    extra = sorted(set(rust) - set(bytecode) - BASELINE_HOST_FIXTURES)
    desc = sorted((k, bytecode[k], rust[k]) for k in (set(bytecode) & set(rust)) if bytecode[k] != rust[k])
    no_elf = sorted(set(rust) - symbols)
    unrecognized_elf = sorted(symbols - set(rust))
    if absent or extra or desc or no_elf or unrecognized_elf:
        raise ValueError(json.dumps({"missing_rust": absent, "undeclared_rust": extra,
                                     "descriptors_java_rust": desc, "not_exported": no_elf,
                                     "unrecognized_exports": unrecognized_elf}, sort_keys=True))
    return {"compiled_java_declarations": len(bytecode), "matched_rust_elf_exports": len(rust),
            "explicit_fixture_only_exports": len(set(rust) - set(bytecode)),
            "scope": "Android SDK Java bytecode and provided ELF ABI; no Android runtime evidence"}


def main():
    cmd = argparse.ArgumentParser(description=__doc__)
    cmd.add_argument("--jdk", type=Path, required=True)
    cmd.add_argument("--sdk", type=Path, required=True)
    cmd.add_argument("--library", type=Path, required=True)
    cmd.add_argument("--nm", default="nm")
    args = cmd.parse_args()
    if not args.library.is_file():
        cmd.error("Missing exact compiled libcu_portal.so")
    try:
        with tempfile.TemporaryDirectory(prefix="cu-jni-surface-") as home:
            classes = Path(home)
            java = sorted((PROJECT / "android/src/main/java").rglob("*.java"))
            boot = str(args.sdk / "build-tools/36.0.0/core-lambda-stubs.jar") + ":" + str(args.sdk / "platforms/android-36/android.jar")
            run(str(args.jdk / "bin/javac"), "-encoding", "UTF-8", "-source", "8", "-target", "8",
                "-bootclasspath", boot, "-d", str(classes), *(str(p) for p in java))
            report = verify(read_bytecode(classes, str(args.jdk / "bin/javap")), read_rust(),
                            read_elf_symbols(args.library, args.nm))
    except (OSError, subprocess.SubprocessError, ValueError, KeyError) as error:
        cmd.exit(1, f"JNI audit failed: {error}\n")
    print(json.dumps(report, sort_keys=True))


if __name__ == "__main__":
    main()
