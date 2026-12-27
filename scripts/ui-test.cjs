"use strict";
const fs = require("fs");
const path = require("path");

const root = path.resolve(__dirname, "..");
const html = fs.readFileSync(path.join(root, "assets", "index.html"), "utf8");
const js = fs.readFileSync(path.join(root, "assets", "app.js"), "utf8");
const css = fs.readFileSync(path.join(root, "assets", "style.css"), "utf8");

if (/<script(?![^>]*\bsrc=)[^>]*>/i.test(html)) {
  throw new Error("CSP violation: inline <script> detected in index.html");
}
if (/\son[a-z]+\s*=/i.test(html)) {
  throw new Error("CSP violation: inline event handler attribute detected in index.html");
}
if (html.includes("/api/v1/rpkg-sdk/")) {
  throw new Error("OpenWrt standalone UI must not reference ZTEPlus rpkg-sdk assets");
}

const dynamicIds = new Set(["impGroups", "impAutoGroup", "impRules", "impSkipVerify", "btnCommitSub"]);
const missing = [];
for (const m of js.matchAll(/\$\("([A-Za-z0-9_-]+)"\)/g)) {
  const id = m[1];
  if (dynamicIds.has(id)) continue;
  if (!html.includes(`id="${id}"`)) missing.push(id);
}
if (missing.length) {
  throw new Error("Missing DOM IDs in index.html: " + [...new Set(missing)].join(", "));
}
if (/fetch\(\s*["'`]\//.test(js)) {
  throw new Error("Use relative './api/...' fetches in app.js");
}

console.log(
  `OpenWrt UI & CSP audit PASS: index.html=${html.length}B, style.css=${css.length}B, app.js=${js.length}B`
);
