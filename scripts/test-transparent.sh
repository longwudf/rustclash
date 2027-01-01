#!/bin/sh
set -eu
# Re-exec inside a new namespace before installing routes or tables.
if [ "$1" != --private ]; then
	exec sudo unshare -n sh "$0" --private "$1"
fi
[ "$(readlink /proc/self/ns/net)" != "$(readlink /proc/1/ns/net)" ]
export RC_ISOLATED_TEST=1
ip link set lo up
ip link add br-lan type dummy
ip link set br-lan up
ip addr add 192.168.5.1/24 dev br-lan
unshare -n sleep 180 &
peer=$!
service=""
trap 'kill "$peer" $service 2>/dev/null || true' EXIT
while [ "$(readlink /proc/$peer/ns/net)" = "$(readlink /proc/self/ns/net)" ]; do sleep .05; done
ip link add wan type veth peer name remote netns "$peer"
ip address add 10.0.0.1/30 dev wan
ip link set wan up
ip route add default via 10.0.0.2
nsenter -t "$peer" -n ip link set lo up
nsenter -t "$peer" -n ip address add 11.0.0.1/32 dev lo
nsenter -t "$peer" -n ip address add 10.0.0.2/30 dev remote
nsenter -t "$peer" -n ip link set remote up
nsenter -t "$peer" -n python3 scripts/test-transparent.py --peer &
service=$!
python3 scripts/test-transparent.py "$2"
