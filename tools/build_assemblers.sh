#!/usr/bin/env bash
# Builds ACME and 64tass from vendor/ as companion programs of the app.
# Usage: tools/build_assemblers.sh [rust target]   (needs a C compiler; MinGW gcc on Windows)
set -euo pipefail
cd "$(dirname "$0")/.."
T="${1:-$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')}"
CC="${CC:-gcc}"
FLAGS=(-O2 -w)
LINK=(-lm)
EXE=""
case "$T" in
  aarch64-apple-darwin) FLAGS+=(-arch arm64 -mmacosx-version-min=11.0) ;;
  x86_64-apple-darwin)  FLAGS+=(-arch x86_64 -mmacosx-version-min=10.13) ;;
  *windows*)            FLAGS+=(-s -static); EXE=".exe" ;;
  *)                    FLAGS+=(-s) ;;
esac
mkdir -p src-tauri/bin
A=()
for f in vendor/acme/src/*.c; do
  case "$f" in */_*.c) ;; *) A+=("$f") ;; esac   # _dos.c and friends are included by platform.c
done
"$CC" "${FLAGS[@]}" -o "src-tauri/bin/asmconv-acme-$T$EXE" "${A[@]}" "${LINK[@]}"
"$CC" "${FLAGS[@]}" -o "src-tauri/bin/asmconv-64tass-$T$EXE" vendor/64tass/*.c "${LINK[@]}"
ls -l src-tauri/bin
