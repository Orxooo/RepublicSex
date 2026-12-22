import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import Home from "../src/pages/Home";
import Category, { ChannelPage } from "../src/pages/Category";
import Search, { RankPage } from "../src/pages/Search";
import { AppProvider, useStore } from "../src/store";
import "../src/index.css";

type Request = { cmd: string; args: Record<string, unknown>; resolve: (value: unknown) => void; reject: (error: string) => void };
const pending: Request[] = [];
const fixture = {
  history: [] as { cmd: string; args: Record<string, unknown> }[],
  debug: [] as string[],
  ready: false,
  setActive: (_active: boolean) => {},
  complete(cmd: string, key: string, result: "404" | "503" | "empty" | "item") {
    const index = pending.findIndex(r => r.cmd === cmd && (!key || [r.args.cate, r.args.section, r.args.kind, r.args.q].includes(key)));
    if (index < 0) throw new Error(`No pending request: ${cmd}/${key}`);
    const request = pending.splice(index, 1)[0];
    if (result === "404" || result === "503") {
      request.reject(`HTTP ${result} Gateway: <html><h1>nginx error</h1></html>`);
      return;
    }
    if (cmd === "api_discovery") {
      request.resolve({ tags: ["当前题材"], topics: [{ slug: "film", title: "本周专题" }] });
      return;
    }
    const page = Number(request.args.page || 1);
    request.resolve({
      source: "web",
      items: result === "empty" ? [] : [{
        id: 991 + page, video_id: 991 + page, rank: 1, metric_label: "热度", metric_value: 18,
        title: `已加载${key || cmd}${cmd === "api_feed" ? page : ""}`, cover: "", tags: [], score: 0, hot: 0,
        episode_count: 1, total_episodes: 1, is_finished: true, is_original: 0,
        like_count: 0, comment_count: 0, collect_count: 0,
      }],
      pagination: { page, pages: cmd === "api_feed" && result !== "empty" ? 2 : 1, size: 8, total: result === "empty" ? 0 : 1 },
    });
  },
};

// Preserve the real api.call error formatting and React pages; replace only Tauri IPC.
Object.assign(window, {
  apiLoadingFixture: fixture,
  __TAURI_INTERNALS__: { invoke(cmd: string, args: Record<string, unknown> = {}) {
    if (cmd === "app_boot") return Promise.resolve({ user: null, logged_in: false, base: "https://fixture.invalid" });
    if (cmd === "debug_log") { fixture.debug.push(String(args.msg)); return Promise.resolve(); }
    if (!["api_feed", "api_category", "api_posts", "api_discovery", "api_discover", "api_search", "api_rank"].includes(cmd)) return Promise.reject(`Unexpected IPC: ${cmd}`);
    fixture.history.push({ cmd, args });
    return new Promise((resolve, reject) => pending.push({ cmd, args, resolve, reject }));
  } },
});

function Fixture() {
  const [active, setActive] = useState(false);
  fixture.setActive = setActive;
  fixture.ready = true;
  const view = new URLSearchParams(location.search).get("page");
  const { stack, pop } = useStore();
  const top = stack[stack.length - 1];
  return <div style={{ position: "relative", width: "min(900px, 100vw)", height: "min(1000px, 100vh)" }}>
    {view === "home" ? <Home active bottomInset={0} /> :
      view === "search" ? <Search wide active /> :
      <Category wide active={active && !top} />}
    {top?.kind === "channel" && <ChannelPage wide name={top.name} cate={top.cate} onBack={pop} />}
    {top?.kind === "ranks" && <RankPage wide onBack={pop} />}
  </div>;
}
createRoot(document.querySelector("#root")!).render(<React.StrictMode><AppProvider><Fixture /></AppProvider></React.StrictMode>);
