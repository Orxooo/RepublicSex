// This script is embedded only in the separate Windows test build.
(async () => {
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
  const report = msg => window.__TAURI_INTERNALS__.invoke("debug_log", { msg: "Windows test: " + msg });
  const find = selector => document.querySelector(selector);
  const key = key => document.body.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
  async function wait(label, condition) {
    const end = Date.now() + 15000;
    while (!condition()) {
      if (Date.now() > end) throw new Error(label);
      await new Promise(done => setTimeout(done, 100));
    }
    await report(label);
  }

  try {
    await wait("desktop", () => find(".plat-windows .win-titlebar"));
    await wait("HLS playback", () => find("video")?.currentTime > 0.3 && find("video").videoWidth > 0);
    find(".primary-play").click();
    await wait("pause", () => find("video").paused);
    key("ArrowRight");
    await wait("seek", () => find("video").currentTime >= 5 && !find("video").seeking);
    await wait("three panels", () => document.querySelectorAll(".player-glass").length === 3);
    find(".player-hide").click();
    await wait("hide", () => find(".player-restore"));
    key("h");
    await wait("restore", () => find(".desktop-controls"));
    await wait("idle", () => find(".desktop-controls.is-hidden"));
    find(".win-caption-buttons button:nth-child(2)").click();
    await wait("maximize", () => find('[aria-label="还原"]') && !find(".win-resize"));
    find(".win-caption-buttons button:nth-child(2)").click();
    await wait("restore window", () => find(".win-resize-se"));
    find(".player-more > button").click();
    await wait("menu", () => find(".player-more-menu"));
    Array.from(document.querySelectorAll(".player-more-menu button")).find(b => b.textContent.includes("悬浮小窗")).click();
    await wait("floating player", () => find(".rs-float-bar"));
    find('[aria-label="还原播放器"]').click();
    await wait("restore player", () => find(".desktop-controls") && !find(".rs-float-bar"));
    await report("PASS");
  } catch (error) {
    const v = find("video");
    await report(`FAIL ${error.message} ready=${v?.readyState} mediaError=${v?.error?.code} time=${v?.currentTime}`);
  }
})();
