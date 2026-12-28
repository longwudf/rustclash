"use strict";
// Pure Node.js POSIX ustar .ipk + .tar.gz builder for OpenWrt (zero external tar quirks, exact 0755/0644 modes & LF!)
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");
const crypto = require("crypto");

function oct(val, len) {
  const s = val.toString(8).padStart(len - 1, "0");
  return Buffer.from(s + "\0", "ascii");
}

function makeTar(entries) {
  const chunks = [];
  const mtime = Math.floor(Date.now() / 1000);
  for (const e of entries) {
    const data = Buffer.isBuffer(e.data) ? e.data : Buffer.from(e.data, "utf8");
    const hdr = Buffer.alloc(512, 0);
    const nameBuf = Buffer.from(e.name, "utf8");
    if (nameBuf.length > 100) throw new Error("Tar path > 100 bytes: " + e.name);
    nameBuf.copy(hdr, 0);
    oct(e.mode || 0o644, 8).copy(hdr, 100);
    oct(0, 8).copy(hdr, 108); // uid
    oct(0, 8).copy(hdr, 116); // gid
    oct(data.length, 12);
    oct(data.length, 12).copy(hdr, 124);
    oct(mtime, 12).copy(hdr, 136);
    hdr.fill(0x20, 148, 156); // checksum placeholder
    hdr[156] = e.type === "dir" ? 0x35 : 0x30; // '5' or '0'
    Buffer.from("ustar\0", "ascii").copy(hdr, 257);
    Buffer.from("00", "ascii").copy(hdr, 263);
    Buffer.from("root", "ascii").copy(hdr, 265);
    Buffer.from("root", "ascii").copy(hdr, 297);
    let sum = 0;
    for (let i = 0; i < 512; i++) sum += hdr[i];
    const chk = sum.toString(8).padStart(6, "0") + "\0 ";
    Buffer.from(chk, "ascii").copy(hdr, 148);
    chunks.push(hdr);
    if (data.length > 0) {
      chunks.push(data);
      const pad = (512 - (data.length % 512)) % 512;
      if (pad) chunks.push(Buffer.alloc(pad, 0));
    }
  }
  chunks.push(Buffer.alloc(1024, 0)); // EOF blocks
  return Buffer.concat(chunks);
}

function readLf(p) {
  return Buffer.from(fs.readFileSync(p, "utf8").replace(/\r\n/g, "\n"), "utf8");
}

function main() {
  const args = process.argv.slice(2);
  const binPath = args[0];
  const arch = args[1] || "aarch64_generic";
  const version = args[2] || "1.0.4";
  const release = args[3] || "1";
  if (!binPath || !fs.existsSync(binPath)) {
    throw new Error("Usage: node scripts/build-ipk.cjs <binary-path> [openwrt-arch] [version] [release]");
  }

  const root = path.resolve(__dirname, "..");
  const dist = path.join(root, "dist");
  fs.mkdirSync(dist, { recursive: true });

  const binBuf = fs.readFileSync(binPath);
  const dataEntries = [
    { name: "./usr/bin/rustclash", mode: 0o755, data: binBuf },
    { name: "./etc/init.d/rustclash", mode: 0o755, data: readLf(path.join(root, "openwrt/etc/init.d/rustclash")) },
    { name: "./etc/config/rustclash", mode: 0o644, data: readLf(path.join(root, "openwrt/etc/config/rustclash")) },
    {
      name: "./usr/share/luci/menu.d/luci-app-rustclash.json",
      mode: 0o644,
      data: readLf(path.join(root, "openwrt/usr/share/luci/menu.d/luci-app-rustclash.json")),
    },
    {
      name: "./usr/share/rpcd/acl.d/luci-app-rustclash.json",
      mode: 0o644,
      data: readLf(path.join(root, "openwrt/usr/share/rpcd/acl.d/luci-app-rustclash.json")),
    },
    {
      name: "./www/luci-static/resources/view/rustclash/index.js",
      mode: 0o644,
      data: readLf(path.join(root, "openwrt/www/luci-static/resources/view/rustclash/index.js")),
    },
  ];

  const assetsDir = path.join(root, "assets");
  for (const f of fs.readdirSync(assetsDir)) {
    const full = path.join(assetsDir, f);
    if (fs.statSync(full).isFile()) {
      dataEntries.push({
        name: "./usr/share/rustclash/assets/" + f,
        mode: 0o644,
        data: readLf(full),
      });
    }
  }

  const installedSize = Math.ceil(dataEntries.reduce((s, e) => s + e.data.length, 0) / 1024);
  const dataTarGz = zlib.gzipSync(makeTar(dataEntries), { level: 9 });

  const controlTxt = [
    "Package: rustclash",
    `Version: ${version}-${release}`,
    "Depends: libc, ca-bundle",
    "Section: net",
    "Category: Network",
    "Maintainer: longwudf <https://github.com/longwudf/rustclash>",
    "License: GPL-3.0-only",
    `Architecture: ${arch}`,
    `Installed-Size: ${installedSize}`,
    "Description: Pure Rust zero-GC transparent proxy and smart routing service for OpenWrt with multi-protocol subscriptions, proxy groups, and per-device routing.",
    "",
  ].join("\n");

  const conffilesTxt = "/etc/config/rustclash\n";
  const postinstTxt = [
    "#!/bin/sh",
    "[ -n \"${IPKG_INSTROOT}\" ] || {",
    "  chmod +x /usr/bin/rustclash /etc/init.d/rustclash",
    "  /etc/init.d/rustclash enable >/dev/null 2>&1 || true",
    "  /etc/init.d/rustclash restart || exit 1",
    "  echo \"RustClash: use admin and the password in /etc/rustclash/admin.token on a trusted LAN.\"",
    "  [ ! -x /etc/init.d/rpcd ] || /etc/init.d/rpcd reload || echo \"RustClash: reload rpcd and log in again\" >&2",
    "  rm -rf /tmp/luci-indexcache* /tmp/luci-modulecache/* 2>/dev/null || true",
    "}",
    "exit 0",
    "",
  ].join("\n");

  const prermTxt = [
    "#!/bin/sh",
    "[ -n \"${IPKG_INSTROOT}\" ] || {",
    "  /etc/init.d/rustclash stop >/dev/null 2>&1 || true",
    "  /etc/init.d/rustclash disable >/dev/null 2>&1 || true",
    "}",
    "exit 0",
    "",
  ].join("\n");

  const controlTarGz = zlib.gzipSync(
    makeTar([
      { name: "./control", mode: 0o644, data: controlTxt },
      { name: "./conffiles", mode: 0o644, data: conffilesTxt },
      { name: "./postinst", mode: 0o755, data: postinstTxt },
      { name: "./prerm", mode: 0o755, data: prermTxt },
    ]),
    { level: 9 }
  );

  const ipkBuf = zlib.gzipSync(
    makeTar([
      { name: "./debian-binary", mode: 0o644, data: "2.0\n" },
      { name: "./data.tar.gz", mode: 0o644, data: dataTarGz },
      { name: "./control.tar.gz", mode: 0o644, data: controlTarGz },
    ]),
    { level: 9 }
  );

  const ipkName = `rustclash_${version}-${release}_${arch}.ipk`;
  const ipkPath = path.join(dist, ipkName);
  fs.writeFileSync(ipkPath, ipkBuf);

  // Also emit a standalone tarball with install.sh for generic OpenWrt/Linux routers
  const tarEntries = [
    ...dataEntries.map((e) => ({ ...e, name: e.name.replace(/^\.\//, "rustclash/") })),
    { name: "rustclash/install.sh", mode: 0o755, data: readLf(path.join(root, "scripts/install.sh")) },
  ];
  const tgzName = `rustclash-${version}-linux-${arch}.tar.gz`;
  const tgzPath = path.join(dist, tgzName);
  const tgzBuf = zlib.gzipSync(makeTar(tarEntries), { level: 9 });
  fs.writeFileSync(tgzPath, tgzBuf);

  const sha = (buf) => crypto.createHash("sha256").update(buf).digest("hex");
  const sums = `${sha(ipkBuf)}  ${ipkName}\n${sha(tgzBuf)}  ${tgzName}\n`;
  fs.writeFileSync(path.join(dist, "SHA256SUMS.txt"), sums);

  console.log("=== OPENWRT PACKAGE SUMMARY ===");
  console.log(`Raw ELF    : ${binBuf.length.toLocaleString()} bytes (${(binBuf.length / 1048576).toFixed(2)} MiB)`);
  console.log(`OpenWrt IPK: ${ipkName} — ${ipkBuf.length.toLocaleString()} bytes (${(ipkBuf.length / 1048576).toFixed(2)} MiB)`);
  console.log(`Tarball    : ${tgzName} — ${tgzBuf.length.toLocaleString()} bytes (${(tgzBuf.length / 1048576).toFixed(2)} MiB)`);
  console.log(`SHA256 IPK : ${sha(ipkBuf)}`);
}

main();
