#!/bin/bash
# Optional offline export, only necessary to rebuild the data pack from Blender.
set -euo pipefail
cd "$(dirname "$0")/.."
PRALINE_EXPORT_ONLY=1 ./prepare.sh
python3 tools/export_poses.py
swiftc -O .build/export/main.swift Breeds.swift Motion.swift -o .build/export/poses
mkdir -p .build/data/{Studio,Portraits,Jouets,Sons} work/Rust
.build/export/poses "$PWD/work" "$PWD/.build/data"
cp work/Studio/*.form .build/data/Studio/
cp Portraits/*.png .build/data/Portraits/
cp Jouets/{cataire,laine,plume}-*.png .build/data/Jouets/
cp Sons/*.wav .build/data/Sons/
(cd .build && zip -qrX data.zip data -x '*/.*' '*/repas-*' '*/eau-*')
unzip -tq .build/data.zip
mv .build/data.zip work/Rust/Praline-Donnees-3D.zip
