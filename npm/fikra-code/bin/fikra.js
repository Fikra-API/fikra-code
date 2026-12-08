#!/usr/bin/env node
"use strict";
const { spawnSync } = require("node:child_process");
const { ensure } = require("../lib/install");

let bin;
try {
  bin = ensure();
} catch (err) {
  console.error(`fikra: ${err.message}`);
  process.exit(1);
}
const res = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
if (res.error) { console.error(`fikra: ${res.error.message}`); process.exit(1); }
process.exit(res.status == null ? 1 : res.status);
