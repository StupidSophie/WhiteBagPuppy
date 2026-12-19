#!/usr/bin/env bash
# Builds "White Bag Puppy.exe" from a built jar (used by GitHub when a release is published).
# Needs python3 with pip. Downloads zig (to compile the launcher) and the Windows Java runtime from PyPI.
#
# Usage: installer/build-exe.sh <WhiteBagPuppy.jar> <output folder> <version text>
#   The version text must change whenever the jar does, so installed copies update themselves.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
VERSION="$3"
# full paths: the launcher is compiled from inside the installer folder
JAR="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
mkdir -p "$2"; OUT="$(cd "$2" && pwd)"
JDK4PY="25.0.5.1"   # the Java runtime the exe brings (jdk4py's win_amd64 wheel)
WORK="$OUT/exe-work"
rm -rf "$WORK"; mkdir -p "$WORK/payload" "$WORK/wheel"

python3 -m pip install --quiet "ziglang" 2>/dev/null || python3 -m pip install --quiet --break-system-packages "ziglang"
# jni.h from the JDK that builds the jar (the launcher runs Java inside itself); jni_md.h for Windows is ours
JDK_HOME="${JAVA_HOME:-$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
(cd "$HERE" && python3 -m ziglang cc -target x86_64-windows-gnu -O2 -s -municode -Wl,--subsystem,windows -I"$HERE" -I"$JDK_HOME/include" \
    -o "$WORK/stub.exe" wbp.c wbp.rc -lshell32 -lole32 -luuid)

python3 -m pip download --quiet --no-deps --only-binary=:all: --platform win_amd64 "jdk4py==$JDK4PY" -d "$WORK/wheel"
(cd "$WORK/wheel" && unzip -q jdk4py-*.whl)
cp -r "$WORK/wheel/jdk4py/java-runtime" "$WORK/payload/runtime"
cp "$JAR" "$WORK/payload/WhiteBagPuppy.jar"
cp "$HERE/pup.ico" "$WORK/payload/pup.ico"
cp "$HERE/payload-README.txt" "$WORK/payload/README.txt"

python3 "$HERE/build.py" "$WORK/payload" "$WORK/stub.exe" "$OUT/White Bag Puppy.exe" "$VERSION"
# the launcher on its own too: the pup's self-updater fetches it from the release (WhiteBagPuppyLauncher.exe)
cp "$WORK/stub.exe" "$OUT/WhiteBagPuppyLauncher.exe"
rm -rf "$WORK"
