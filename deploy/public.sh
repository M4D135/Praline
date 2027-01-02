#!/bin/bash
# Build from Cargo products only. Never copy a development-signed package.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/.build/target"
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}
version=$(plutil -extract CFBundleShortVersionString raw -o - Info.plist)
target="$CARGO_TARGET_DIR/release"
mkdir -p .build/public
stage=$(mktemp -d "$PWD/.build/public/$version.XXXXXX")
mac="$stage/mac"
app="$mac/Praline.app"
win="$stage/win"
artifacts="$stage/telechargements"
mkdir -p "$app/Contents/"{MacOS,Resources} "$mac/Ferro" "$win/Ferro" "$artifacts"

cargo build --locked --release --workspace
cp Info.plist "$app/Contents/"
cp Praline.icns "$app/Contents/Resources/"
cp -R resources/{fr,en}.lproj "$app/Contents/Resources/"
cp "$target/praline" "$app/Contents/MacOS/Praline"
lib="$mac/Ferro/libpraline_ferro.dylib"
cp "$target/libpraline_ferro.dylib" "$lib"
install_name_tool -id "@rpath/libpraline_ferro.dylib" "$lib"
codesign --force --sign - "$lib"
digest=$(shasum -a 256 "$lib" | cut -d' ' -f1)
plutil -insert PralineFerroSHA256 -string "$digest" "$app/Contents/Info.plist"
codesign --force --sign - "$app"
for signed in "$lib" "$app"; do
  codesign --verify --strict "$signed"
  codesign --display --verbose=2 "$signed" 2>&1 | grep -x 'Signature=adhoc' >/dev/null
done

export LLVM_MINGW=${LLVM_MINGW:-"$PWD/.build/llvm"}
export PATH="$LLVM_MINGW/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${FERRO:-$HOME/Projects/ferro}/controles/lier-llvm"
cargo build --locked --release --workspace --target x86_64-pc-windows-gnu
target="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
cp "$target/praline.exe" "$win/Praline.exe"
cp "$target/praline_ferro.dll" "$win/Ferro/"
for file in "$lib" "$app/Contents/MacOS/Praline" "$win/Praline.exe" "$win/Ferro/praline_ferro.dll"; do
  if LC_ALL=C grep -aFq -e "$HOME/" -e 'Apple Development:' "$file"; then
    echo 'Local build metadata found, refusing to package.' >&2; exit 1
  fi
done
(cd "$mac" && zip -qX "$artifacts/Praline-$version-macOS-arm64.zip" \
  Praline.app/Contents/{Info.plist,MacOS/Praline,Resources/Praline.icns,Resources/{fr,en}.lproj/InfoPlist.strings,_CodeSignature/CodeResources} Ferro/libpraline_ferro.dylib)
(cd "$win" && zip -qX "$artifacts/Praline-$version-Windows-x64.zip" Praline.exe Ferro/praline_ferro.dll)
echo "$artifacts"
