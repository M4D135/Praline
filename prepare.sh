#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
ferro=${FERRO:-"$HOME/Projects/ferro"}
mkdir -p .build work
if [[ "$(git -C "$ferro" rev-parse HEAD)" != ccae9c61ddc89282ed6a51975be68ee4af51bba0 ]]; then
    echo "Vérifier la compatibilité des fonctions Metal de Ferro.h avec cette révision de FERRO." >&2
fi
fetch_model() {
    local path="$1" digest="$2" url="$3"
    if [[ ! -f "$path" ]]; then curl -fLSs "$url" -o "$path"; fi
    printf '%s  %s\n' "$digest" "$path" | shasum -a 256 -c -
}
fetch_model work/cat.glb 477bb68dc32066e0c85c8f0cf63afdb4dfd7cb0d197ff1c89a75264dc8d06ad6 \
    https://grab3d.com/dl/maine-coon-cat-rigged/maine-coon-cat-rigged.glb
fetch_model work/domestic.glb 1f6af2bf9d0cb49765c7fd681f9d94cef0f014ddb1a000a2cb5bcc8dd3a8140c \
    https://grab3d.com/dl/cat/cat.glb
if [[ ! -f work/domestic.indices || ! -f work/domestic.verts || ! -f work/domestic.jpg || Rig.py -nt work/domestic.indices || Sculpt.py -nt work/domestic.indices ]]; then
    uv run --no-project --python 3.13 --with bpy==5.3.1 --with numpy==2.6.0 python Rig.py
fi
if [[ ! -e work/Studio/.ready || Morphology.tsv -nt work/Studio/.ready || Atelier.py -nt work/Studio/.ready || work/domestic.indices -nt work/Studio/.ready ]] ||
    ! awk '{print "work/Studio/"$1".form"}' Morphology.tsv | while read -r part; do [[ -s "$part" ]] || exit 1; done; then
    uv run --no-project --python 3.13 --with bpy==5.3.1 --with numpy==2.6.0 python Atelier.py
    touch work/Studio/.ready
fi
if [[ "${PRALINE_EXPORT_ONLY:-0}" == 1 ]]; then exit 0; fi
cargo rustc --locked --manifest-path "$ferro/Cargo.toml" --target-dir "$PWD/.build/ferro" \
    -p ferro-rendu --lib --crate-type staticlib
