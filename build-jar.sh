#!/usr/bin/env bash
# Builds WhiteBagPuppy.jar from this repo alone (used by GitHub Actions too).
#
# lib/puppy-lib.jar holds the Puppy library (game packets, assets, capture) and its dependencies (gson, pcap, JNA,
# flatbuffers) with their licences. Their source isn't in this repo; the files in src/main/java replace their
# library copies. build.sh is the older route that compiles the library from source checkouts instead.
#
# Usage: ./build-jar.sh [output folder]   (default: build/)   Needs a JDK 11 or newer (it targets Java 8).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$HERE/build}"
LIB="$HERE/lib/puppy-lib.jar"
CLS="$OUT/classes"
rm -rf "$CLS"; mkdir -p "$CLS"

find "$HERE/src/main/java" -name "*.java" > "$OUT/sources.txt"
javac --release 8 -nowarn -encoding UTF-8 -cp "$LIB" -d "$CLS" @"$OUT/sources.txt"|warning: \[options\]\|^1 warning\|^[0-9]* warnings\|javac -nowarn -encoding UTF-8 -cp "$OUT/WhiteBagPuppy.jar" -d "$OUT/test-classes" @"$OUT/test-sources.txt"|_JAVA_OPTIONS" || true
test -f "$CLS/whitebag/WhiteBagNotifier.class"
cp -r "$HERE/src/main/resources/." "$CLS/"
mkdir -p "$CLS/META-INF/licenses"
cp "$HERE/licenses/Nunito-OFL.txt" "$CLS/META-INF/licenses/Nunito-OFL.txt"

# the library first, then this repo's classes and resources on top
(cd "$CLS" && unzip -qn "$LIB")
printf "Main-Class: whitebag.WhiteBagNotifier\n" > "$OUT/manifest.txt"
rm -f "$OUT/WhiteBagPuppy.jar"
jar cfm "$OUT/WhiteBagPuppy.jar" "$OUT/manifest.txt" -C "$CLS" .
echo "Built $OUT/WhiteBagPuppy.jar ($(stat -c %s "$OUT/WhiteBagPuppy.jar" 2>/dev/null || stat -f %z "$OUT/WhiteBagPuppy.jar") bytes)"
