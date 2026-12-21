#!/bin/bash
# macOS optional integration check using the system WebKit and an existing Kotlin test classpath.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${KOTLIN_COMPILER_CLASSPATH:?Set the path list for the existing Kotlin compiler}"
: "${KOTLIN_TEST_CLASSPATH:?Set the path list for Kotlin stdlib, kotlinx-coroutines and org.json}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
swiftc scripts/check-webkit.swift -o "$tmp/portal-webkit"
java -cp "$KOTLIN_COMPILER_CLASSPATH" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler \
    -no-stdlib -no-reflect -cp "$KOTLIN_TEST_CLASSPATH" -d "$tmp/webkit.jar" \
    app/src/main/java/com/aryan/custudentportal/domain/*.kt scripts/PortalWebKitTest.kt
java -cp "$KOTLIN_TEST_CLASSPATH:$tmp/webkit.jar" PortalWebKitTestKt "$tmp/portal-webkit" "$@"
