#!/bin/sh
# RustClash universal OpenWrt installer (extract tarball & run ./install.sh)
# Repo: https://github.com/longwudf/rustclash
set -eu

DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
echo "Installing RustClash from $DIR ..."

mkdir -p /usr/bin /etc/init.d /etc/config /etc/rustclash \
  /usr/share/rustclash/assets \
  /usr/share/luci/menu.d \
  /usr/share/rpcd/acl.d \
  /www/luci-static/resources/view/rustclash

if [ -x /etc/init.d/rustclash ]; then /etc/init.d/rustclash stop; fi
cp -f "$DIR/usr/bin/rustclash" /usr/bin/rustclash.new
mv -f /usr/bin/rustclash.new /usr/bin/rustclash
chmod 0755 /usr/bin/rustclash

cp -f "$DIR/etc/init.d/rustclash" /etc/init.d/rustclash
chmod 0755 /etc/init.d/rustclash

if [ ! -f /etc/config/rustclash ]; then
  cp -f "$DIR/etc/config/rustclash" /etc/config/rustclash
fi

cp -rf "$DIR/usr/share/rustclash/assets/." /usr/share/rustclash/assets/
cp -f "$DIR/usr/share/luci/menu.d/luci-app-rustclash.json" /usr/share/luci/menu.d/luci-app-rustclash.json
cp -f "$DIR/usr/share/rpcd/acl.d/luci-app-rustclash.json" /usr/share/rpcd/acl.d/luci-app-rustclash.json
cp -f "$DIR/www/luci-static/resources/view/rustclash/index.js" /www/luci-static/resources/view/rustclash/index.js

[ ! -x /etc/init.d/rpcd ] || /etc/init.d/rpcd reload || echo "RustClash: reload rpcd and log in again" >&2
rm -rf /tmp/luci-indexcache* /tmp/luci-modulecache/* 2>/dev/null || true
/etc/init.d/rustclash enable
/etc/init.d/rustclash restart

echo "RustClash installed! Open http://<router-ip>:9090 (admin, password in /etc/rustclash/admin.token)"
