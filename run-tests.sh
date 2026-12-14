#!/usr/bin/env bash
# Builds the pup and runs its tests (src/test/java). Used by GitHub on every pull request. Exits 1 if any test fails.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/build"
"$HERE/build-jar.sh" "$OUT"
rm -rf "$OUT/test-classes" "$OUT/test-run"
mkdir -p "$OUT/test-classes" "$OUT/test-run"
find "$HERE/src/test/java" -name "*.java" > "$OUT/test-sources.txt"
javac -nowarn -encoding UTF-8 -cp "$OUT/WhiteBagPuppy.jar" -d "$OUT/test-classes" @"$OUT/test-sources.txt"|javac --release 8 -nowarn -encoding UTF-8 -cp "$LIB" -d "$CLS" @"$OUT/sources.txt"|_JAVA_OPTIONS" || true
# run in an empty folder: the pup writes its logs next to where it runs
cd "$OUT/test-run"
java -Djava.awt.headless=true -cp "$OUT/test-classes:$OUT/WhiteBagPuppy.jar" whitebag.AllTests
