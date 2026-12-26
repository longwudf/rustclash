#!/bin/sh
# Run the real supervisor against disposable files and stub firewall commands.
set -eu
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export TEST_ROOT="$tmp"
sed -e "s|/var/run/|$tmp/|g" -e "s|/tmp/dnsmasq.d|$tmp/dns|g" \
    -e "s|/etc/init.d/dnsmasq|$tmp/dnsmasq|g" openwrt/etc/init.d/rustclash > "$tmp/init"
cat > "$tmp/nft" <<'EOF'
#!/bin/sh
case "$1" in
  delete) rm -f "$TEST_ROOT/fw" ;;
  -f) cat > "$TEST_ROOT/fw"; test -z "${FAIL_FIREWALL:-}" ;;
esac
EOF
cat > "$tmp/dnsmasq" <<'EOF'
#!/bin/sh
if [ -f "$TEST_ROOT/dns/rustclash.conf" ]; then
    test -s "$TEST_ROOT/fw" || exit 2
    echo activated >> "$TEST_ROOT/log"
    test -z "${FAIL_DNS:-}"
else
    echo restored >> "$TEST_ROOT/log"
fi
EOF
cat > "$tmp/child" <<'EOF'
#!/bin/sh
test ! -e "$TEST_ROOT/fw" || exit 5
test ! -e "$TEST_ROOT/dns/rustclash.conf" || exit 6
echo "$$" > "$RUSTCLASH_READY_FILE"
sleep 2
exit 7
EOF
# Never invoke the host firewall, even if iptables is installed.
printf '#!/bin/sh\nexit 0\n' > "$tmp/iptables"
chmod +x "$tmp/child" "$tmp/nft" "$tmp/iptables" "$tmp/dnsmasq"
export PATH="$tmp:$PATH"

check_failure() {
    rc=0
    sh "$tmp/init" --supervise 1 1 7874 7892 br-lan "$1" || rc=$?
    test "$rc" = "$2"
    test ! -e "$tmp/fw"
    test ! -e "$tmp/dns/rustclash.conf"
    test -z "$(find "$tmp" -name '*.ready')"
}

check_failure false 1
test ! -e "$tmp/log"
FAIL_FIREWALL=1 check_failure "$tmp/child" 1
test ! -e "$tmp/log"
FAIL_DNS=1 check_failure "$tmp/child" 1
test "$(cat "$tmp/log")" = "$(printf 'activated\nrestored')"
: > "$tmp/log"
check_failure "$tmp/child" 7
test "$(cat "$tmp/log")" = "$(printf 'activated\nrestored')"
echo "Supervisor startup, rollback and child-exit tests passed"
