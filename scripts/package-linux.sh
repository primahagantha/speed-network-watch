#!/usr/bin/env bash
# Package the Linux x64 release binary into AppImage, .deb, portable .tar.gz and standalone binary.
# Usage: bash scripts/package-linux.sh <tag> <path-to-release-binary>
# Requires on the build host: tar, gzip, dpkg-deb, and (for AppImage) appimagetool.
set -euo pipefail

TAG="${1:?usage: package-linux.sh <tag> <binary>}"
BIN="${2:?usage: package-linux.sh <tag> <binary>}"
RAW="${TAG#v}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT/dist"
APP="speed-network-watch"
APPDIR="$DIST/linux_appdir"
DEBDIR="$DIST/linux_deb"

if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "Invalid tag: $TAG" >&2
  exit 1
fi
if [[ ! -f "$BIN" ]]; then
  echo "Binary not found: $BIN" >&2
  exit 1
fi

mkdir -p "$DIST"
rm -rf "$APPDIR" "$DEBDIR"

# ---- Shared AppDir / filesystem root ----
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps"
install -m 0755 "$BIN" "$APPDIR/usr/bin/$APP"
install -m 0644 "$ROOT/assets/icon.png" "$APPDIR/$APP.png"
install -m 0644 "$ROOT/assets/icon.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APP.png"

cat > "$APPDIR/$APP.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Speed Network Watch
GenericName=Network Speed Monitor
Comment=Free native Rust + GPUI network speed meter and diagnostics toolkit
Exec=$APP
Icon=$APP
Terminal=false
Categories=Network;Monitor;System;
StartupNotify=false
EOF
install -m 0644 "$APPDIR/$APP.desktop" "$APPDIR/usr/share/applications/$APP.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$HERE/usr/bin/speed-network-watch" "$@"
EOF
chmod 0755 "$APPDIR/AppRun"

for doc in README.md LICENSE LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.md; do
  [[ -f "$ROOT/$doc" ]] && install -m 0644 "$ROOT/$doc" "$APPDIR/$doc"
done

# ---- 1. Portable tar.gz ----
TARBALL="$DIST/SpeedNetworkWatch-${TAG}-linux-x64.tar.gz"
tar -czf "$TARBALL" -C "$APPDIR" AppRun "$APP.desktop" "$APP.png" usr
echo "Created $TARBALL"

# ---- 2. Debian package (.deb) ----
mkdir -p "$DEBDIR/DEBIAN"
cat > "$DEBDIR/DEBIAN/control" <<EOF
Package: speed-network-watch
Version: $RAW
Section: net
Priority: optional
Architecture: amd64
Maintainer: primahagantha <https://github.com/primahagantha>
Homepage: https://github.com/primahagantha/speed-network-watch
Description: Native Rust + GPUI network speed meter and diagnostics toolkit
 Free, open-source floating bandwidth widget, speed test, Wi-Fi channel analyzer,
 and diagnostics toolkit. Zero telemetry, zero paywalls, zero WebView2.
Depends: libc6 (>= 2.31), libx11-6, libxcb1, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0
EOF
cp -a "$APPDIR/usr" "$DEBDIR/usr"
DEBFILE="$DIST/SpeedNetworkWatch-${TAG}-linux-x64.deb"
dpkg-deb --build --root-owner-group "$DEBDIR" "$DEBFILE"
echo "Created $DEBFILE"

# ---- 3. AppImage (optional if appimagetool is available) ----
if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGE="$DIST/SpeedNetworkWatch-${TAG}-linux-x64.AppImage"
  ARCH=x86_64 appimagetool --appimage-extract-and-run "$APPDIR" "$APPIMAGE"
  echo "Created $APPIMAGE"
else
  echo "::warning::appimagetool not installed; skipping .AppImage (install 'appimagetool' to enable)"
fi

# ---- 4. Standalone binary ----
install -m 0755 "$BIN" "$DIST/speed-network-watch-linux-x64"
echo "Created $DIST/speed-network-watch-linux-x64"

# Clean intermediate staging directories
rm -rf "$APPDIR" "$DEBDIR"
