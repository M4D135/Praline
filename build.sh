#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
./prepare.sh
app=.build/Praline.app
mkdir -p "$app/Contents/"{MacOS,Resources}
swiftc -O -swift-version 5 -target arm64-apple-macosx14.0 -import-objc-header Ferro.h Render.swift Breeds.swift Motion.swift .build/ferro/debug/libferro_rendu.a Art.swift Care.swift Cat.swift Play.swift Interior.swift Desktop.swift Menu.swift main.swift -o "$app/Contents/MacOS/Praline"
cp Info.plist "$app/Contents/"
cp Praline.icns "$app/Contents/Resources/"
mkdir -p "$app/Contents/Resources/Models"
cp work/cat.glb work/domestic.{jpg,verts,indices} "$app/Contents/Resources/Models/"
ditto work/Studio "$app/Contents/Resources/Models/Studio"
ditto Portraits "$app/Contents/Resources/Portraits"
ditto Sons "$app/Contents/Resources/Sons"
ditto Jouets "$app/Contents/Resources/Jouets"
if [ -d "$app/Contents/Resources/Frames" ]; then rm -rf "$app/Contents/Resources/Frames"; fi
ditto Frames "$app/Contents/Resources/Frames"
codesign --force --sign "${PRALINE_SIGN:--}" "$app"
codesign --verify --strict "$app"
"$app/Contents/MacOS/Praline" --test
