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

# Exercise start_service with procd's replace/append semantics in a subshell.
(
    DATA_DIR="$tmp/data"
    config_load() { :; }
    config_get() {
        local value="$4"
        case "$3" in
            low_memory) value="$profile";;
            redirect_mode) value=custom;;
            redirect_cidrs) value="11.0.0.0/8, 12.0.0.0/8";;
            transparent_udp) value=1;;
            proxy_router) value=0;;
            routing_mark) value=987;;
        esac
        export "$1=$value"
    }
    config_get_bool() { config_get "$@"; }
    get_lan_ip() { echo 192.168.5.1; }
    ip() { :; }
    nft() { cat >/dev/null; }
    procd_open_instance() { sets=0; : > "$tmp/env"; }
    procd_close_instance() { :; }
    procd_set_param() {
        [ "$1" = env ] || return 0
        sets=$((sets + 1))
        : > "$tmp/env"
        procd_append_param "$@"
    }
    procd_append_param() {
        [ "$1" = env ] || return 0
        shift
        printf '%s\n' "$@" >> "$tmp/env"
    }
    for profile in 1 0 auto; do
        start_service
        for pair in RC_MODE=custom 'RC_CIDRS=11.0.0.0/8, 12.0.0.0/8' RC_ROUTER=0 \
                    RC_MARK=987 RC_UDP=1 RC_UDP_MARK=1 RC_TABLE=100 RC_PORT=7893 RC_QUIC=1; do
            grep -Fxq "$pair" "$tmp/env" || { echo "low_memory=$profile lost $pair" >&2; exit 1; }
        done
        [ "$sets" -eq 1 ]
        if [ "$profile" = auto ]; then
            if grep -q '^RUSTCLASH_LOW_MEMORY=' "$tmp/env"; then exit 1; fi
        else
            grep -Fxq "RUSTCLASH_LOW_MEMORY=$profile" "$tmp/env"
        fi
    done
    [ "$(grep -Ec '^[[:space:]]*procd_set_param[[:space:]]+env[[:space:]]' openwrt/etc/init.d/rustclash)" -eq 1 ]
    echo "OpenWrt procd environment retained for low_memory=1, 0 and auto"
)

valid_cidrs '11.0.0.0/8, 12.1.0.0/16'
for bad in '1.2.3.4/33' '256.1.1.1/8' '1.1.1.1/8;id' '1.2.3.4' '1.2.3.4/1$(id)' '01.2.3.4/5' ''; do
    if valid_cidrs "$bad"; then exit 1; fi
done
if RC_UDP_MARK=354 setup_firewall 7892 br-lan; then exit 1; fi
# Capture both nft transactions without touching a host table.
nft() { cat > "$tmp/nft"; }
setup_firewall 7892 br-lan 1 1
grep -Fq 'elements = { 443, 5228, 5229, 5230 }' "$tmp/nft"
setup_firewall 7892 br-lan 1 0
if grep -Fq 'elements = { 443,' "$tmp/nft"; then exit 1; fi
grep -Fq 'tcp dport @cached_ports' "$tmp/nft"
grep -Fq '198.18.0.0/16' "$tmp/nft"
grep -Fq 'th dport 53' "$tmp/nft"

if [ "${RUSTCLASH_TEST_NFT:-0}" = 1 ]; then
    sudo unshare -n sh -eu -c '
        nft -f "$1"
        nft "add element inet rustclash cached_ports { 443, 5228, 5229, 5230 }"
        nft list set inet rustclash cached_ports | grep -q 5228
        nft flush set inet rustclash cached_ports
        if nft list set inet rustclash cached_ports | grep -q 5228; then exit 1; fi
    ' sh "$tmp/nft"
fi
