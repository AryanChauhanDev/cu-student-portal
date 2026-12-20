#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
# Requires a JDK, Kotlin compiler and the project's JUnit, Hamcrest and org.json jars.
: "${TEST_CLASSPATH:?Set TEST_CLASSPATH to the three jar paths joined with colons}"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
case "$(uname)" in
  Darwin) ext=dylib ;;
  Linux) ext=so ;;
  *) exit 1 ;;
esac
rustc --crate-type cdylib -O app/rust/forecast.rs -o "$out/libforecast.$ext"
kotlinc -cp "$TEST_CLASSPATH" -include-runtime -d "$out/tests.jar" scripts/ForecastBench.kt \
  app/src/main/java/com/aryan/custudentportal/domain/*.kt \
  app/src/test/java/com/aryan/custudentportal/{Fixture,Logic,LoginDetect,SyncParser,UidAutofill,SyncRegression}Test.kt
java -Djava.library.path="$out" -cp "$out/tests.jar:$TEST_CLASSPATH" org.junit.runner.JUnitCore \
  com.aryan.custudentportal.{Fixture,Logic,LoginDetect,SyncParser,UidAutofill,SyncRegression}Test
java -Djava.library.path="$out" -cp "$out/tests.jar:$TEST_CLASSPATH" ForecastBenchKt
