#!/bin/bash
# Assemble both downloads in a fresh staging directory, outside the live site.
set -euo pipefail
stage=$(cd "$1" && pwd)
version=$2
out="$stage/telechargements"
mac="Praline-$version-macOS-arm64.zip"
win="Praline-$version-Windows-x64.zip"
mkdir -p "$out"
test ! -e "$out/$mac" && test ! -e "$out/$win" || exit 1
mkdir "$stage/Ferro"
unzip -q "$3" 'data/*' -d "$stage/Ferro"
cd "$stage"
data=Ferro/data
for file in "$data"/{cats.json,motion.json,{Maine,Roux}.{verts,skel,indices,jpg}}; do
    test -s "$file"
done
for dir in Meshes Skeletons Studio Portraits Jouets Sons; do test -d "$data/$dir"; done
# Compress the models once. Each ZIP gets its own copy and native runtime.
zip -qX "$out/$mac" "$data"/{cats.json,motion.json,{Maine,Roux}.{verts,skel,indices,jpg}} \
    "$data"/Meshes/*.mesh "$data"/Skeletons/*.rig "$data"/Studio/*.form \
    "$data"/Portraits/*.png "$data"/Jouets/*.png "$data"/Sons/*.wav
cp "$out/$mac" "$out/$win"
(cd mac && zip -qXg "$out/$mac" \
    Praline.app/Contents/{Info.plist,MacOS/Praline,Resources/Praline.icns,Resources/{fr,en}.lproj/InfoPlist.strings,_CodeSignature/CodeResources} Ferro/libpraline_ferro.dylib)
(cd win && zip -qXg "$out/$win" Praline.exe Ferro/praline_ferro.dll)
cd "$out"
for file in "$mac" "$win"; do unzip -tq "$file" >/dev/null; done
shasum -a 256 "$mac" "$win" >SHA256SUMS
