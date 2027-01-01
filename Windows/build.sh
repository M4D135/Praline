#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
dest="$PWD/.build/Windows/Praline"
dotnet publish Windows/Praline.csproj -c Release -r win-x64 --artifacts-path "$PWD/.build/dotnet" -o "$dest"
mkdir -p work
for dir in Frames Portraits Jouets Sons; do
    mkdir -p "$dest/$dir"
    cp -R "$dir/." "$dest/$dir/"
done
(cd .build/Windows && zip -q -0 -r -X ../../work/Praline-Windows-x64.zip Praline -x "*.DS_Store")
