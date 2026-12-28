#!/bin/sh
# Exercise the actual init functions with private configuration and no host changes.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/etc" "$tmp/run" "$tmp/instance" "$tmp/legacy"
sed -e "s|/var/etc/|$tmp/etc/|g" -e "s|/tmp/dnsmasq.d|$tmp/legacy|g" \
    -e "s|/etc/init.d/dnsmasq restart|restart_fixture|g" openwrt/etc/init.d/rustclash > "$tmp/functions"
set -- test
. "$tmp/functions"
RUN_DIR="$tmp/run"
instance_id=""
uci() {
    case "$*" in *dnsmasq_instance*) echo "$instance_id";; *) return 1;; esac
}
restart_fixture() { echo restart >> "$tmp/restarts"; }
dnsmasq() { return 0; }
wait_dnsmasq() { return 0; }
logger() { :; }
cleanup_firewall() { :; }
firewall_active() { return 1; }
[ "$(dnsmasq_dir)" = "$tmp/legacy" ]
echo "conf-dir=$tmp/instance,*.conf" > "$tmp/etc/dnsmasq.conf.lan"
[ "$(dnsmasq_dir)" = "$tmp/instance" ]
echo "conf-dir=$tmp/legacy" > "$tmp/etc/dnsmasq.conf.guest"
if dnsmasq_dir >/dev/null 2>&1; then exit 1; fi
instance_id=lan
setup_dnsmasq 7874
grep -qx 'server=127.0.0.1#7874' "$tmp/instance/rustclash.conf"
[ ! -f "$tmp/legacy/rustclash.conf" ]
restore_network br-lan
[ ! -f "$tmp/instance/rustclash.conf" ]
[ ! -f "$RUN_DIR/dns-path" ]
[ "$(wc -l < "$tmp/restarts")" -eq 2 ]
echo 'server=1.1.1.1' >> "$tmp/etc/dnsmasq.conf.lan"
if setup_dnsmasq 7874 2>/dev/null; then exit 1; fi
[ ! -f "$tmp/instance/rustclash.conf" ]
firewall_active() { return 0; }
if restore_network br-lan; then exit 1; fi
echo "OpenWrt DNS selection, conflict and rollback checks passed"
