#!/bin/sh
# Build and verify an OpenWrt APK v3 (.apk) package using apk-tools v3 (`apk mkpkg`).
# Mirrors OpenWrt's include/package-pack.mk layout (lib/apk/packages/{list,conffiles,conffiles_static} + lifecycle scripts).
set -eu

BIN_PATH="${1:-}"
ARCH="${2:-aarch64_generic}"
VERSION="${3:-1.1.0}"
RELEASE="${4:-1}"
APK_BIN="${5:-apk}"

if [ -z "$BIN_PATH" ] || [ ! -f "$BIN_PATH" ]; then
  echo "Usage: sh scripts/build-apk.sh <binary-path> [openwrt-arch] [version] [release] [apk-bin]" >&2
  exit 1
fi

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
DIST="$ROOT/dist"
mkdir -p "$DIST"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

ROOTFS="$TMP/rootfs"
SCRIPTS="$TMP/scripts"
mkdir -p \
  "$ROOTFS/usr/bin" \
  "$ROOTFS/etc/init.d" \
  "$ROOTFS/etc/config" \
  "$ROOTFS/usr/share/luci/menu.d" \
  "$ROOTFS/usr/share/rpcd/acl.d" \
  "$ROOTFS/www/luci-static/resources/view/rustclash" \
  "$ROOTFS/usr/share/rustclash/assets" \
  "$ROOTFS/lib/apk/packages" \
  "$SCRIPTS"

copy_lf() {
  tr -d '\r' < "$1" > "$2"
  chmod "$3" "$2"
}

cp "$BIN_PATH" "$ROOTFS/usr/bin/rustclash"
chmod 0755 "$ROOTFS/usr/bin/rustclash"

copy_lf "$ROOT/openwrt/etc/init.d/rustclash" "$ROOTFS/etc/init.d/rustclash" 0755
copy_lf "$ROOT/openwrt/etc/config/rustclash" "$ROOTFS/etc/config/rustclash" 0644
copy_lf "$ROOT/openwrt/usr/share/luci/menu.d/luci-app-rustclash.json" "$ROOTFS/usr/share/luci/menu.d/luci-app-rustclash.json" 0644
copy_lf "$ROOT/openwrt/usr/share/rpcd/acl.d/luci-app-rustclash.json" "$ROOTFS/usr/share/rpcd/acl.d/luci-app-rustclash.json" 0644
copy_lf "$ROOT/openwrt/www/luci-static/resources/view/rustclash/index.js" "$ROOTFS/www/luci-static/resources/view/rustclash/index.js" 0644

for f in "$ROOT"/assets/*; do
  [ -f "$f" ] || continue
  base="$(basename "$f")"
  copy_lf "$f" "$ROOTFS/usr/share/rustclash/assets/$base" 0644
done

# OpenWrt APK package metadata files (matching include/package-pack.mk)
(cd "$ROOTFS" && find . -type f -o -type l | sed 's|^\./|/|' | sort) > "$TMP/rustclash.list"
mv "$TMP/rustclash.list" "$ROOTFS/lib/apk/packages/rustclash.list"
chmod 0644 "$ROOTFS/lib/apk/packages/rustclash.list"

printf '/etc/config/rustclash\n' > "$ROOTFS/lib/apk/packages/rustclash.conffiles"
chmod 0644 "$ROOTFS/lib/apk/packages/rustclash.conffiles"

CONF_SHA="$(sha256sum "$ROOTFS/etc/config/rustclash" | awk '{print $1}')"
printf '/etc/config/rustclash %s\n' "$CONF_SHA" > "$ROOTFS/lib/apk/packages/rustclash.conffiles_static"
chmod 0644 "$ROOTFS/lib/apk/packages/rustclash.conffiles_static"

cat > "$SCRIPTS/post-install" <<'EOF'
#!/bin/sh
[ "${IPKG_NO_SCRIPT}" = "1" ] && exit 0
[ -n "${IPKG_INSTROOT}" ] && exit 0
chmod +x /usr/bin/rustclash /etc/init.d/rustclash
/etc/init.d/rustclash enable >/dev/null 2>&1 || true
/etc/init.d/rustclash restart || exit 1
echo "RustClash: use admin and the password in /etc/rustclash/admin.token on a trusted LAN."
[ ! -x /etc/init.d/rpcd ] || /etc/init.d/rpcd reload || echo "RustClash: reload rpcd and log in again" >&2
rm -rf /tmp/luci-indexcache* /tmp/luci-modulecache/* 2>/dev/null || true
exit 0
EOF

cat > "$SCRIPTS/post-upgrade" <<'EOF'
#!/bin/sh
export PKG_UPGRADE=1
[ "${IPKG_NO_SCRIPT}" = "1" ] && exit 0
[ -n "${IPKG_INSTROOT}" ] && exit 0
chmod +x /usr/bin/rustclash /etc/init.d/rustclash
/etc/init.d/rustclash enable >/dev/null 2>&1 || true
/etc/init.d/rustclash restart || exit 1
echo "RustClash: upgraded; keeping existing /etc/rustclash/admin.token and config."
[ ! -x /etc/init.d/rpcd ] || /etc/init.d/rpcd reload || echo "RustClash: reload rpcd and log in again" >&2
rm -rf /tmp/luci-indexcache* /tmp/luci-modulecache/* 2>/dev/null || true
exit 0
EOF

cat > "$SCRIPTS/pre-deinstall" <<'EOF'
#!/bin/sh
[ -n "${IPKG_INSTROOT}" ] && exit 0
/etc/init.d/rustclash stop >/dev/null 2>&1 || true
/etc/init.d/rustclash disable >/dev/null 2>&1 || true
exit 0
EOF

chmod 0755 "$SCRIPTS/post-install" "$SCRIPTS/post-upgrade" "$SCRIPTS/pre-deinstall"

APK_NAME="rustclash_${VERSION}-r${RELEASE}_${ARCH}.apk"
OUT_APK="$DIST/$APK_NAME"

if command -v fakeroot >/dev/null 2>&1; then
  WRAP="fakeroot"
else
  WRAP=""
fi

SOURCE_DATE_EPOCH=0 $WRAP "$APK_BIN" mkpkg \
  --info "name:rustclash" \
  --info "version:${VERSION}-r${RELEASE}" \
  --info "tags:openwrt:section=net" \
  --info "description:Pure Rust zero-GC transparent proxy and smart routing service for OpenWrt" \
  --info "arch:${ARCH}" \
  --info "license:GPL-3.0-only" \
  --info "origin:rustclash" \
  --info "url:https://github.com/longwudf/rustclash" \
  --info "maintainer:longwudf <https://github.com/longwudf/rustclash>" \
  --info "depends:libc ca-bundle" \
  --script "post-install:$SCRIPTS/post-install" \
  --script "post-upgrade:$SCRIPTS/post-upgrade" \
  --script "pre-deinstall:$SCRIPTS/pre-deinstall" \
  --files "$ROOTFS" \
  --output "$OUT_APK"

[ -s "$OUT_APK" ] || { echo "Failed to generate $OUT_APK" >&2; exit 1; }

# Verify APK ADB structure & metadata with apk-tools v3
DUMP="$TMP/adbdump.txt"
"$APK_BIN" adbdump "$OUT_APK" > "$DUMP"
head -n 30 "$DUMP"
grep -q "name: rustclash" "$DUMP"
grep -q "version: ${VERSION}-r${RELEASE}" "$DUMP"
grep -q "arch: ${ARCH}" "$DUMP"
grep -q "usr/bin" "$DUMP"
grep -q "etc/config" "$DUMP"
grep -q "usr/share/rpcd/acl.d" "$DUMP"
grep -q "rustclash.conffiles_static" "$DUMP"

SIZE="$(wc -c < "$OUT_APK" | tr -d ' ')"
SHA="$(sha256sum "$OUT_APK" | awk '{print $1}')"
echo "=== OPENWRT APK SUMMARY ==="
echo "OpenWrt APK: $APK_NAME — $SIZE bytes"
echo "SHA256 APK : $SHA"
