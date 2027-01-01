#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
./prepare.sh
mkdir -p Portraits Frames/{Maine,Roux}
swiftc -D BAKE -O -import-objc-header Ferro.h Render.swift Breeds.swift Motion.swift .build/ferro/debug/libferro_rendu.a -o .build/render
.build/render --album
.build/render
.build/render --roux
