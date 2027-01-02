#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/.build/target"
mkdir -p .build
ferro=${FERRO:-"$HOME/Projects/ferro"}
revision=ccae9c61ddc89282ed6a51975be68ee4af51bba0
# Cargo follows local dependencies when formatting the whole workspace.
# Use an isolated, pinned source snapshot. It never ships with the app.
source_dir=.build/ferro-source
if [[ -L "$source_dir" ]]; then
    echo "Le répertoire de compilation FERRO ne doit pas être un lien." >&2
    exit 1
fi
if [[ ! -f "$source_dir/.revision" ]] || [[ "$(cat "$source_dir/.revision")" != "$revision" ]]; then
    mkdir -p "$source_dir"
    git -C "$ferro" archive "$revision" ferro rendu manettes dxbc | tar -xf - -C "$source_dir"
    git -C "$ferro" show "$revision:Cargo.toml" |
        sed 's/^members = .*/members = ["ferro", "rendu", "manettes", "dxbc"]/; /^\[profile.dev\]/,$d' > "$source_dir/Cargo.toml"
    echo "$revision" > "$source_dir/.revision"
fi
if [[ "${1:-}" == windows ]]; then
    export LLVM_MINGW=${LLVM_MINGW:-"$PWD/.build/llvm"}
    export PATH="$LLVM_MINGW/bin:$PATH"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$ferro/controles/lier-llvm"
    cargo build --locked --release --workspace --target x86_64-pc-windows-gnu
    mkdir -p work/Rust/Ferro
    win="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
    cp "$win/praline.exe" work/Rust/Praline.exe
    cp "$win/praline_ferro.dll" work/Rust/Ferro/
    exit
fi
cargo test --locked --release --workspace
cargo build --locked --release --workspace
app=.build/Praline.app
if [[ -d "$app/Contents/Resources/Models" || -d "$app/Contents/Resources/Frames" ]]; then
    echo "Une ancienne compilation contient des modèles. Déplacer .build/Praline.app avant de compiler." >&2
    exit 1
fi
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Info.plist "$app/Contents/"
cp Praline.icns "$app/Contents/Resources/"
cp -R resources/{fr,en}.lproj "$app/Contents/Resources/"
cp "$CARGO_TARGET_DIR/release/praline" "$app/Contents/MacOS/Praline"
lib=.build/libpraline_ferro.dylib
cp "$CARGO_TARGET_DIR/release/libpraline_ferro.dylib" "$lib"
dest="$HOME/Applications/Praline.app"
identity=${PRALINE_SIGN:-}
if [[ -d "$dest" ]]; then
    requirement=$(codesign -d -r- "$dest" 2>&1 | sed -n 's/^designated => //p')
    [[ -n "$requirement" ]] || exit 1
    if [[ -z "$identity" ]]; then
        while read -r candidate; do
            codesign --force --sign "$candidate" "$app" 2>/dev/null
            if codesign --verify "-R=$requirement" "$app" 2>/dev/null; then identity="$candidate"; break; fi
        done < <(security find-identity -v -p codesigning | awk '/"Apple Development:/{print $2}')
    fi
    if [[ -z "$identity" ]]; then echo "Signature de Praline introuvable. Installation interrompue."; exit 1; fi
fi
codesign --force --sign "${identity:--}" "$lib"
digest=$(shasum -a 256 "$lib" | cut -d' ' -f1)
plutil -insert PralineFerroSHA256 -string "$digest" "$app/Contents/Info.plist"
codesign --force --sign "${identity:--}" "$app"
codesign --verify --strict "$app"
if [[ -d "$dest" ]]; then codesign --verify "-R=$requirement" "$app"; fi

# Only the signed client and its matching runtime. Never upload from a build.
version=$(plutil -extract CFBundleShortVersionString raw -o - "$app/Contents/Info.plist")
(cd .build && /usr/bin/zip -q -X -FS "Praline-$version-macOS-arm64.zip" \
  Praline.app/Contents/{Info.plist,MacOS/Praline,Resources/Praline.icns,Resources/{fr,en}.lproj/InfoPlist.strings,_CodeSignature/CodeResources} libpraline_ferro.dylib)
if [[ "${1:-}" == update ]]; then
    inbox="$HOME/Library/Application Support/Praline/Mises à jour"
    mkdir -p "$inbox"
    file="Praline-$version-macOS-arm64.zip"
    cp ".build/$file" "$inbox/.$file.tmp"
    mv "$inbox/.$file.tmp" "$inbox/$file"
fi
