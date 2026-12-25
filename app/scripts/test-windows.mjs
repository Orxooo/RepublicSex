// Serve HLS media to the native Windows test build.
// The Rust media handler fetches the synthetic HLS recording via a local proxy.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

assert(process.platform === "win32" && process.env.GITHUB_ACTIONS === "true", "Use the disposable Windows CI runner");
const dir = process.env.RUNNER_TEMP;
const served = new Set();
const proxy = createServer(async (req, res) => {
  const file = /^http:\/\/example\.com\/(list\.m3u8|seg\d+\.ts)$/.exec(req.url)?.[1];
  if (!file) return res.writeHead(404).end();
  const data = await readFile(join(dir, file));
  served.add(file);
  res.writeHead(200, { "Content-Type": file.endsWith(".ts") ? "video/mp2t" : "application/vnd.apple.mpegurl" });
  res.end(data);
});
proxy.on("connect", (_, socket) => socket.destroy());
await new Promise(done => proxy.listen(0, "127.0.0.1", done));

const app = spawn(resolve("src-tauri/target/release/republicsex.exe"), [], {
  env: { ...process.env, HGHUB_PROXY: `http://127.0.0.1:${proxy.address().port}` },
});
const log = join(process.env.APPDATA, "com.hghub.huangguo", "debug.log");
try {
  const end = Date.now() + 60000;
  let results = [];
  while (Date.now() < end) {
    assert.equal(app.exitCode, null, "Test app exited during startup");
    await delay(500);
    const content = await readFile(log, "utf8").catch(() => "");
    results = content.split("\n").filter(line => line.includes(`[pid=${app.pid}] Windows test: `));
    if (results.some(line => /Windows test: (PASS|FAIL)/.test(line))) break;
  }
  console.log(results.join("\n"));
  assert(results.at(-1)?.trim().endsWith("Windows test: PASS"), "Native WebView2 test failed");
  assert(served.has("list.m3u8") && served.has("seg000.ts"), "No HLS data received");
} finally {
  console.log("Fixture files served:", served.size);
  app.kill();
  proxy.close();
}
