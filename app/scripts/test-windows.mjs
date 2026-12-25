// Launch the packaged WebView2 client. Only the catalog responses are simulated.
// The Rust media handler fetches the synthetic HLS recording via a local proxy.
import assert from "node:assert/strict";
import { spawn, execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { chromium } from "playwright-core";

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

const app = spawn(resolve("portable/RepublicSex.exe"), [], { env: {
  ...process.env, HGHUB_PROXY: `http://127.0.0.1:${proxy.address().port}`,
  WEBVIEW2_USER_DATA_FOLDER: join(dir, "test-webview"),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222",
} });
let browser, lastStatus;
try {
  for (let i = 0; i < 60 && !browser; i++) {
    assert.equal(app.exitCode, null, "App exited during startup");
    await delay(500);
    const targets = await fetch("http://127.0.0.1:9222/json/list")
      .then(r => r.json()).catch(e => { lastStatus = e.cause?.code || e.message; return []; });
    if (targets.length) lastStatus = targets.map(t => [t.type, new URL(t.url || "about:blank").origin]);
    if (targets.some(t => t.type === "page" || t.type === "webview")) {
      browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
    }
  }
  if (!browser) {
    console.log("CDP status", lastStatus);
    console.log(execFileSync("powershell", ["-NoProfile", "-Command",
      "Get-Process RepublicSex,msedgewebview2 -ErrorAction SilentlyContinue | Select-Object ProcessName,MainWindowTitle,Responding | Out-String"], { encoding: "utf8" }));
    throw new Error("WebView2 did not load the packaged frontend");
  }
  const page = browser.contexts()[0].pages()[0];
  page.setDefaultTimeout(15000);
  await page.waitForURL(/^https?:\/\/tauri\.localhost\//);
  console.log("WebView2 origin", new URL(page.url()).origin);
  const button = name => page.getByRole("button", { name, exact: true });
  await page.locator(".plat-windows .win-titlebar").waitFor();
  console.log("WebView2", browser.version(), await page.evaluate(() => [innerWidth, innerHeight]));
  await button("最大化").click();
  await button("还原").waitFor();
  assert.equal(await page.locator(".win-resize").count(), 0);
  await button("还原").click();
  await page.locator(".win-resize-se").waitFor();
  console.log("PASS native window maximize and restore");

  await page.addInitScript(() => {
    const video = {
      id: 1, title: "本地播放测试", cover: "", tags: [], episode_count: 1, total_episodes: 1,
      author: { id: 1, name: "演示" }, counts: { like: 0, comment: 0, collect: 0, hot: 0 },
      episodes: [{ ep_num: 1, title: "测试片", duration: 30, status: 1 }],
    };
    const results = {
      api_feed: { items: [video], pagination: { page: 1, pages: 1 } },
      api_video: video, api_play: { video_url: "http://example.com/list.m3u8" },
      api_category: { items: [] }, api_discover: { items: [] }, api_posts: { items: [] },
      api_discovery: { topics: [], tags: [] },
    };
    const original = window.fetch;
    window.fetch = (input, init) => {
      const url = new URL(input instanceof Request ? input.url : input, location.href);
      const cmd = url.pathname.slice(1);
      if (url.hostname === "ipc.localhost" && Object.hasOwn(results, cmd)) {
        return Promise.resolve(Response.json(results[cmd], { headers: { "Tauri-Response": "ok" } }));
      }
      return original(input, init);
    };
  });
  await page.reload();
  await page.waitForFunction(() => document.querySelector("video")?.currentTime > 0.3);
  assert(served.has("list.m3u8") && served.has("seg000.ts"));
  await page.locator(".player-root").hover();
  await button("暂停").first().click();
  await page.screenshot({ path: "artifacts/Windows-playback.png" });
  const positions = () => page.locator(".player-glass").evaluateAll(els => els.map(el => el.getBoundingClientRect().y));
  const clock = page.locator(".player-timecode");
  const before = await positions();
  const box = await clock.boundingBox();
  await page.mouse.move(box.x + 10, box.y + 10);
  await page.mouse.down();
  await page.mouse.move(box.x + 10, box.y - 80, { steps: 6 });
  await page.mouse.up();
  const after = await positions();
  assert(after.length === 3 && after.every((y, i) => Math.abs(before[i] - y - 90) < 2));
  await clock.dblclick();
  assert.deepEqual(await positions(), before);
  await button("隐藏播放栏").click();
  await button("显示播放栏").waitFor();
  await page.keyboard.press("h");
  await page.locator(".desktop-controls.is-hidden").waitFor();
  await page.mouse.move(box.x + 10, box.y + 10);
  await page.locator(".desktop-seek input").click();
  await page.waitForFunction(() => document.querySelector("video").currentTime > 10);
  await button("全屏").click();
  await button("退出全屏").click();
  await button("更多播放选项").click();
  await button("悬浮小窗").click();
  await button("还原播放器").click();
  await clock.waitFor();
  console.log("PASS HLS, pause, group drag, reset, hide, H, auto-hide, seek, fullscreen, floating and restore");
} finally {
  console.log("Fixture files served:", served.size);
  await browser?.close();
  app.kill();
  proxy.close();
}
