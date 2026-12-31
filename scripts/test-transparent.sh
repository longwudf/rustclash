#!/bin/sh
set -eu
# Re-exec inside a new namespace before installing routes or tables.
if [ "$1" != --private ]; then
	exec sudo unshare -n sh "$0" --private "$1"
fi
[ "$(readlink /proc/self/ns/net)" != "$(readlink /proc/1/ns/net)" ]
ip link set lo up
ip link add br-lan type dummy
ip link set br-lan up
ip addr add 192.168.5.1/24 dev br-lan
ip addr add 11.0.0.1/32 dev lo
ip route add 198.18.0.0/16 dev lo src 127.0.0.1
python3 scripts/test-transparent.py "$2"
