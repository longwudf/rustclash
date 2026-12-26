"use strict";
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const {setTimeout: delay} = require("node:timers/promises");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const net = require("node:net");
const assert = require("node:assert/strict");

async function smoke() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rustclash-"));
  const ready = path.join(dir, "ready");
  const addr = "127.0.0.1";
  const sockets = await Promise.all([0,1,2].map(async () => {
    const s = net.createServer().listen(0, addr);
    await once(s, "listening");
    return s;
  }));
  const [web, dns, redir] = sockets.map(s => addr + ":" + s.address().port);
  const run = () => spawn(process.argv[2], [
    "--web-addr", web, "--dns-addr", dns, "--redir-addr", redir,
    "--data-dir", dir, "--assets-dir", "assets"
  ], {stdio: "inherit", env: {...process.env, RUSTCLASH_READY_FILE:ready}});
  let child;
  try {
    sockets[0].close();
    sockets[2].close();
    child = run();
    const [code] = await once(child, "exit", {signal:AbortSignal.timeout(5000)});
    assert.equal(code, 1);
    assert.ok(!fs.existsSync(ready));
    sockets[1].close();
    child = run();
    for (let i = 0; i < 100 && !fs.existsSync(ready); i++) await delay(50);
    assert.equal(fs.readFileSync(ready,"utf8"), String(child.pid));
    const token = fs.readFileSync(path.join(dir,"admin.token"),"utf8").trim();
    const origin = "http://" + web;
    const request = (p, headers={}, method="GET") => fetch(origin+p, {headers, method, signal:AbortSignal.timeout(4000)});
    const health = await request("/health");
    assert.equal(health.status, 200);
    assert.equal((await health.json()).ok, true);
    for (const p of ["/", "/api/status", "/api/config/export.yaml", "/proxies"]) {
      assert.equal((await request(p)).status, 401);
    }
    const basic = "Basic " + Buffer.from("admin:" + token).toString("base64");
    assert.equal((await request("/", {authorization:basic})).status, 200);
    assert.equal((await request("/api/status",{authorization:"Bearer "+token})).status, 200);
    assert.equal((await request("/api/mode",{authorization:basic, origin:"http://other.invalid"},"POST")).status,403);
    assert.equal((await request("/api/mode",{authorization:basic, origin},"POST")).status,400);
    console.log("Port conflict, listener health, API and panel authentication passed");
  } finally {
    for (const s of sockets) if (s.listening) s.close();
    if (child && child.exitCode === null && !child.signalCode) {
      child.kill();
      await once(child,"exit",{signal:AbortSignal.timeout(5000)});
    }
    fs.rmSync(dir,{recursive:true,force:true});
  }
}
smoke().catch(err => {console.error(err); process.exitCode=1;});
