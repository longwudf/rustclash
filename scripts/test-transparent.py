"""Run only inside scripts/test-transparent.sh's private network namespace."""
import json
import os
import pathlib
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

if os.environ.get("RC_ISOLATED_TEST")!="1" or os.path.samefile("/proc/self/ns/net","/proc/1/ns/net"):
    raise SystemExit("Use scripts/test-transparent.sh in an isolated Linux test environment")

IP = "11.0.0.1"
LAN = "192.168.5.1"
exe = pathlib.Path(sys.argv[1]).resolve()
init = pathlib.Path("openwrt/etc/init.d/rustclash").read_text()
socket.setdefaulttimeout(4)


def command(*args):
    return subprocess.check_output(args, text=True)


def serve(s, dns=False):
    s.settimeout(None)
    while True:
        if s.type == socket.SOCK_STREAM:
            peer, _ = s.accept()
            with peer:
                peer.sendall(peer.recv(1024))
        else:
            msg, addr = s.recvfrom(2048)
            if dns:
                end = msg.index(b"\0", 12) + 5
                msg = (msg[:2] + bytes.fromhex("81800001000100000000") + msg[12:end] +
                       bytes.fromhex("c00c000100010000003c0004") + socket.inet_aton(IP))
            s.sendto(msg, addr)


def endpoint(ip, port, kind):
    s = socket.socket(socket.AF_INET, kind)
    s.bind((ip, port))
    if kind == socket.SOCK_STREAM:
        s.listen()
    threading.Thread(target=serve, args=(s, port == 5353), daemon=True).start()


def exchange(ip, port, kind):
    with socket.socket(socket.AF_INET, kind) as s:
        s.connect((ip, port))
        body = b"GET / HTTP/1.0\r\n\r\n"
        s.sendall(body)
        assert s.recv(1024) == body, (ip, port)


def clean():
    assert "inet rustclash" not in command("nft", "list", "tables")
    assert "10354:" not in command("ip", "-4", "rule")
    assert "table 100 " not in command("ip", "-4", "route", "show", "table", "all")


if sys.argv[1] == "--peer":
    endpoint(IP, 8443, socket.SOCK_STREAM)
    endpoint(IP, 443, socket.SOCK_DGRAM)
    signal.pause()
    sys.exit(0)
endpoint("127.0.0.1", 5353, socket.SOCK_DGRAM)
for mode, udp, reject in [("fakeip", 0, 1), ("all", 0, 1), ("custom", 0, 0), ("all", 1, 0), ("all", 1, 1)]:
    with tempfile.TemporaryDirectory() as folder:
        root = pathlib.Path(folder)
        script = root / "init"
        script.write_text(init.replace("RUN_DIR=/var/run/rustclash", "RUN_DIR=" + folder))
        (root / "config.json").write_text(json.dumps({
            "enabled": True, "mode": "global", "default_group": "PROXY",
            "groups": [{"name": "PROXY", "type": "select", "proxies": ["DIRECT"]}]
        }))
        args = ["sh", str(script), "--supervise", "0", "1", "7874", "7892", "br-lan",
                str(exe), "--lan-ip", LAN, "--redir-addr", LAN + ":7892",
                "--routing-mark", "354", "--data-dir", folder, "--upstream-dns", "127.0.0.1:5353"]
        if udp:
            args += ["--tproxy-addr", "127.0.0.1:7893"]
        proc = subprocess.Popen(args, env=dict(os.environ, RC_MODE=mode, RC_UDP=str(udp),
                                RC_CIDRS="11.0.0.1/32, 12.0.0.0/8", RC_QUIC=str(reject)))
        try:
            for _ in range(120):
                if (root / "network").exists():
                    break
                assert proc.poll() is None, mode
                time.sleep(.1)
            else:
                raise TimeoutError(mode)
            if mode == "fakeip":
                with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
                    client.sendto(bytes.fromhex("000101000001000000000000") +
                                  b"\x04echo\x07example\x03org\0\0\x01\0\x01", ("127.0.0.1", 7874))
                    ip = socket.inet_ntoa(client.recv(2048)[-4:])
                    assert ip.startswith("198.18."), ip
                exchange(ip, 8443, socket.SOCK_STREAM)
            else:
                exchange(IP, 8443, socket.SOCK_STREAM)
            rules = command("nft", "list", "chain", "inet", "rustclash", "tcp_redirect")
            assert rules.count("packets 1 ") == 1, rules
            output = command("nft", "list", "chain", "inet", "rustclash", "output")
            assert "counter packets" in output and "packets 0 " not in output, output
            if udp or mode == "custom":
                exchange(IP, 443, socket.SOCK_DGRAM)
            elif mode == "all":
                try:
                    exchange(IP, 443, socket.SOCK_DGRAM)
                except (ConnectionRefusedError, PermissionError):
                    blocked = command("nft", "list", "chain", "inet", "rustclash", "quic_output")
                    assert "packets 1 " in blocked, blocked
                else:
                    raise AssertionError("QUIC was not rejected")
            if udp:
                rules = command("nft", "list", "chain", "inet", "rustclash", "udp_proxy")
                assert "packets 1 " in rules, rules
                assert "10354:" in command("ip", "-4", "rule")
            if udp and reject:
                child = int((root / f"{proc.pid}.ready").read_text())
                os.kill(child, signal.SIGKILL)
                assert proc.wait(timeout=8) != 0
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=8)
            clean()
        print("verified", mode, udp, reject, flush=True)

# Roll back the whole transaction without removing a route owned by another service.
with tempfile.TemporaryDirectory() as folder:
    root = pathlib.Path(folder)
    path = root / "init"
    path.write_text(init.replace("RUN_DIR=/var/run/rustclash", "RUN_DIR=" + folder))
    test = 'set -- test; . "$0"; setup_firewall 7892 br-lan 0 1'
    command("ip", "route", "add", "12.0.0.0/8", "dev", "wan", "table", "100")
    assert subprocess.run(["sh", "-c", test, str(path)], env=dict(os.environ, RC_UDP="1")).returncode != 0
    assert "12.0.0.0/8" in command("ip", "route", "show", "table", "100")
    command("ip", "route", "del", "12.0.0.0/8", "dev", "wan", "table", "100")
    clean()
    assert subprocess.run(["sh", "-c", test, str(path)], env=dict(os.environ, RC_MODE="custom",
                          RC_CIDRS="1.1.1.1/32; false")).returncode != 0
    clean()
    print("verified policy conflict and invalid CIDR rollback")
