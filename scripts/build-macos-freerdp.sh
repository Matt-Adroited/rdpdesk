#!/usr/bin/env bash
set -euo pipefail

OUT_DIR="${1:-src-tauri/macos-bundle/freerdp}"
MIN_MACOS="${MACOSX_DEPLOYMENT_TARGET:-13.0}"

OPENSSL_VER="3.5.0"
SDL3_VER="3.4.22"
SDL3_TTF_VER="3.2.2"
FREERDP_VER="3.34.2"

WORK_DIR="/tmp/rdpdesk-freerdp-build"
PREFIX="/tmp/rdpdesk-freerdp-prefix"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

rm -rf "$WORK_DIR" "$PREFIX"
mkdir -p "$WORK_DIR/src" "$PREFIX"

JOBS="$(sysctl -n hw.ncpu 2>/dev/null || echo 4)"
ARCH="$(uname -m)"

if command -v ninja >/dev/null 2>&1; then
  CMAKE_GEN="Ninja"
else
  CMAKE_GEN="Unix Makefiles"
fi

echo "==> Building self-contained sdl-freerdp3 ($FREERDP_VER) for macOS $ARCH (min $MIN_MACOS, jobs=$JOBS, gen=$CMAKE_GEN)"

fetch() {
  local url="$1"
  local dest="$2"
  echo "--> Fetching $url"
  curl -fL --retry 3 --retry-delay 2 -o "$dest" "$url"
}

# 1. OpenSSL (static)
OPENSSL_TAR="$WORK_DIR/src/openssl-$OPENSSL_VER.tar.gz"
fetch "https://github.com/openssl/openssl/releases/download/openssl-${OPENSSL_VER}/openssl-${OPENSSL_VER}.tar.gz" "$OPENSSL_TAR"
tar -xzf "$OPENSSL_TAR" -C "$WORK_DIR/src"
pushd "$WORK_DIR/src/openssl-$OPENSSL_VER" >/dev/null
if [[ "$ARCH" == "arm64" ]]; then
  OPENSSL_TARGET="darwin64-arm64-cc"
else
  OPENSSL_TARGET="darwin64-x86_64-cc"
fi
./Configure "$OPENSSL_TARGET" \
  --prefix="$PREFIX" \
  --openssldir="$PREFIX/ssl" \
  no-shared \
  no-tests \
  "-mmacosx-version-min=${MIN_MACOS}"
make -j"$JOBS" build_libs
make install_sw
popd >/dev/null

# 2. SDL3 (static)
SDL3_TAR="$WORK_DIR/src/SDL3-$SDL3_VER.tar.gz"
fetch "https://github.com/libsdl-org/SDL/releases/download/release-${SDL3_VER}/SDL3-${SDL3_VER}.tar.gz" "$SDL3_TAR"
tar -xzf "$SDL3_TAR" -C "$WORK_DIR/src"
cmake -S "$WORK_DIR/src/SDL3-$SDL3_VER" -B "$WORK_DIR/build-sdl3" -G "$CMAKE_GEN" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET="$MIN_MACOS" \
  -DBUILD_SHARED_LIBS=OFF \
  -DSDL_SHARED=OFF \
  -DSDL_STATIC=ON \
  -DSDL_TESTS=OFF \
  -DSDL_TEST_LIBRARY=OFF
cmake --build "$WORK_DIR/build-sdl3" --parallel "$JOBS"
cmake --install "$WORK_DIR/build-sdl3"

# 3. SDL3_ttf (static, vendored FreeType)
SDL3_TTF_TAR="$WORK_DIR/src/SDL3_ttf-$SDL3_TTF_VER.tar.gz"
fetch "https://github.com/libsdl-org/SDL_ttf/releases/download/release-${SDL3_TTF_VER}/SDL3_ttf-${SDL3_TTF_VER}.tar.gz" "$SDL3_TTF_TAR"
tar -xzf "$SDL3_TTF_TAR" -C "$WORK_DIR/src"
rm -rf "$WORK_DIR/src/SDL3_ttf-$SDL3_TTF_VER/external/freetype"
git clone --depth 1 --branch VER-2-13-2-SDL https://github.com/libsdl-org/freetype.git "$WORK_DIR/src/SDL3_ttf-$SDL3_TTF_VER/external/freetype"
cmake -S "$WORK_DIR/src/SDL3_ttf-$SDL3_TTF_VER" -B "$WORK_DIR/build-sdl3-ttf" -G "$CMAKE_GEN" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_PREFIX_PATH="$PREFIX" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET="$MIN_MACOS" \
  -DBUILD_SHARED_LIBS=OFF \
  -DSDLTTF_VENDORED=ON \
  -DSDLTTF_HARFBUZZ=OFF \
  -DSDLTTF_PLUTOSVG=OFF \
  -DSDLTTF_SAMPLES=OFF
cmake --build "$WORK_DIR/build-sdl3-ttf" --parallel "$JOBS"
cmake --install "$WORK_DIR/build-sdl3-ttf"

# 4. FreeRDP 3 (SDL3 client)
FREERDP_TAR="$WORK_DIR/src/freerdp-$FREERDP_VER.tar.gz"
fetch "https://github.com/FreeRDP/FreeRDP/archive/refs/tags/${FREERDP_VER}.tar.gz" "$FREERDP_TAR"
tar -xzf "$FREERDP_TAR" -C "$WORK_DIR/src"
cmake -S "$WORK_DIR/src/FreeRDP-$FREERDP_VER" -B "$WORK_DIR/build-freerdp" -G "$CMAKE_GEN" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_PREFIX_PATH="$PREFIX" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET="$MIN_MACOS" \
  -DOPENSSL_ROOT_DIR="$PREFIX" \
  -DOPENSSL_USE_STATIC_LIBS=ON \
  -DWITH_SDL_LINK_SHARED=OFF \
  -DWITH_CLIENT=ON \
  -DWITH_CLIENT_SDL=ON \
  -DWITH_CLIENT_SDL3=ON \
  -DWITH_CLIENT_SDL2=OFF \
  -DWITH_CLIENT_SDL_VERSIONED=OFF \
  -DWITH_X11=OFF \
  -DWITH_WAYLAND=OFF \
  -DWITH_SERVER=OFF \
  -DWITH_SAMPLE=OFF \
  -DWITH_MANPAGES=OFF \
  -DWITH_FFMPEG=OFF \
  -DWITH_VIDEO_FFMPEG=OFF \
  -DWITH_SWSCALE=OFF \
  -DWITH_DSP_FFMPEG=OFF \
  -DWITH_CAIRO=OFF \
  -DWITH_WEBP=OFF \
  -DWITH_AAD=OFF \
  -DWITH_WEBVIEW=OFF \
  -DWITH_PKCS11=OFF \
  -DWITH_KRB5=OFF \
  -DWITH_KERBEROS_MIT=OFF \
  -DWITH_PCSC=OFF \
  -DWITH_PULSE=OFF \
  -DWITH_ALSA=OFF \
  -DWITH_OSS=OFF \
  -DWITH_FUSE=OFF \
  -DWITH_LIBSYSTEMD=OFF \
  -DWITH_GSM=OFF \
  -DWITH_LAME=OFF \
  -DWITH_FAAD2=OFF \
  -DWITH_FAAC=OFF \
  -DWITH_SOXR=OFF \
  -DWITH_OPUS=OFF \
  -DWITH_JPEG=OFF \
  -DWITH_ICU=OFF \
  -DWITH_URIPARSER=OFF \
  -DWITH_JSON_DISABLED=ON \
  -DWITH_CUPS=ON \
  -DWITH_MACAUDIO=ON \
  -DWITH_INTERNAL_RC4=ON \
  -DWITH_INTERNAL_MD4=ON \
  -DWITH_INTERNAL_MD5=ON \
  -DCHANNEL_URBDRC=OFF
cmake --build "$WORK_DIR/build-freerdp" --parallel "$JOBS"
cmake --install "$WORK_DIR/build-freerdp"

# 5. Locate built SDL3 binary
BIN_SRC=""
for cand in "$PREFIX/bin/sdl-freerdp" "$PREFIX/bin/sdl3-freerdp" "$PREFIX/bin/sdl-freerdp3"; do
  if [[ -f "$cand" ]]; then
    BIN_SRC="$cand"
    break
  fi
done
if [[ -z "$BIN_SRC" ]]; then
  echo "ERROR: Could not find built sdl-freerdp binary in $PREFIX/bin:" >&2
  ls -la "$PREFIX/bin" >&2 || true
  exit 1
fi

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/lib"
cp -L "$BIN_SRC" "$OUT_DIR/sdl-freerdp3"
chmod 0755 "$OUT_DIR/sdl-freerdp3"

# 6. Collect all non-system dylibs recursively and rewrite Mach-O references
resolve_dep() {
  local dep="$1"
  if [[ "$dep" == @rpath/* ]]; then
    local name="${dep#@rpath/}"
    if [[ -f "$PREFIX/lib/$name" ]]; then
      echo "$PREFIX/lib/$name"
      return 0
    fi
  elif [[ -f "$dep" ]]; then
    echo "$dep"
    return 0
  else
    local base
    base="$(basename "$dep")"
    if [[ -f "$PREFIX/lib/$base" ]]; then
      echo "$PREFIX/lib/$base"
      return 0
    fi
  fi
  return 1
}

queue=("$OUT_DIR/sdl-freerdp3")
processed=()

already_processed() {
  local needle="$1"
  for item in "${processed[@]:-}"; do
    [[ "$item" == "$needle" ]] && return 0
  done
  return 1
}

while ((${#queue[@]} > 0)); do
  target="${queue[0]}"
  queue=("${queue[@]:1}")
  if already_processed "$target"; then
    continue
  fi
  processed+=("$target")

  while IFS= read -r dep; do
    [[ -z "$dep" ]] && continue
    if [[ "$dep" == /usr/lib/* || "$dep" == /System/Library/* ]]; then
      continue
    fi
    base="$(basename "$dep")"
    # Skip self-id line on dylibs
    if [[ "$target" == "$OUT_DIR/lib/$base" ]]; then
      continue
    fi
    if src_path="$(resolve_dep "$dep")"; then
      dest_lib="$OUT_DIR/lib/$base"
      if [[ ! -f "$dest_lib" ]]; then
        cp -L "$src_path" "$dest_lib"
        chmod 0755 "$dest_lib"
        queue+=("$dest_lib")
      fi
    elif [[ "$dep" != @* ]]; then
      echo "ERROR: Unresolved non-system dependency $dep in $target" >&2
      exit 1
    fi
  done < <(otool -L "$target" | tail -n +2 | awk '{print $1}')
done

# Rewrite main binary rpath & dependencies
install_name_tool -add_rpath "@executable_path/lib" "$OUT_DIR/sdl-freerdp3" 2>/dev/null || true
while IFS= read -r dep; do
  [[ -z "$dep" ]] && continue
  if [[ "$dep" == /usr/lib/* || "$dep" == /System/Library/* || "$dep" == @rpath/* ]]; then
    continue
  fi
  base="$(basename "$dep")"
  install_name_tool -change "$dep" "@rpath/$base" "$OUT_DIR/sdl-freerdp3"
done < <(otool -L "$OUT_DIR/sdl-freerdp3" | tail -n +2 | awk '{print $1}')

# Rewrite each bundled dylib id, rpath & dependencies
for lib in "$OUT_DIR/lib/"*.dylib; do
  [[ -e "$lib" ]] || continue
  lib_base="$(basename "$lib")"
  install_name_tool -id "@rpath/$lib_base" "$lib"
  install_name_tool -add_rpath "@loader_path" "$lib" 2>/dev/null || true
  while IFS= read -r dep; do
    [[ -z "$dep" ]] && continue
    if [[ "$dep" == /usr/lib/* || "$dep" == /System/Library/* || "$dep" == @rpath/* ]]; then
      continue
    fi
    base="$(basename "$dep")"
    install_name_tool -change "$dep" "@rpath/$base" "$lib"
  done < <(otool -L "$lib" | tail -n +2 | awk '{print $1}')
done

# 7. Ad-hoc sign all dylibs first, then the binary
for lib in "$OUT_DIR/lib/"*.dylib; do
  [[ -e "$lib" ]] || continue
  codesign --force --sign - "$lib"
done
codesign --force --sign - "$OUT_DIR/sdl-freerdp3"

# 8. Hard verification: no stray Homebrew/temp paths and binary executes cleanly
verify_macho() {
  local f="$1"
  while IFS= read -r dep; do
    [[ -z "$dep" ]] && continue
    if [[ "$dep" != /usr/lib/* && "$dep" != /System/Library/* && "$dep" != @rpath/* ]]; then
      echo "ERROR: Non-relocatable dependency '$dep' remains in $f" >&2
      otool -L "$f" >&2
      exit 1
    fi
  done < <(otool -L "$f" | tail -n +2 | awk '{print $1}')
}

verify_macho "$OUT_DIR/sdl-freerdp3"
for lib in "$OUT_DIR/lib/"*.dylib; do
  [[ -e "$lib" ]] || continue
  verify_macho "$lib"
done

echo "==> Verifying bundled sdl-freerdp3 execution:"
"$OUT_DIR/sdl-freerdp3" --version
printf '/version\n' | "$OUT_DIR/sdl-freerdp3" /args-from:stdin

rm -rf "$WORK_DIR" "$PREFIX"
echo "==> Self-contained bundle ready at $OUT_DIR"
ls -lh "$OUT_DIR" "$OUT_DIR/lib"
