import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useStore, type Page, type Tab } from "./store";
import { isMobile, selfTest } from "./api";
import { exit, onBackButtonPress } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { runBack } from "./back";
import Home from "./pages/Home";
import Search, { RankPage } from "./pages/Search";
import Category, { ChannelPage } from "./pages/Category";
import Profile from "./pages/Profile";
import SettingsPage from "./pages/Settings";
import Feed from "./components/Feed";
import { PostsPage, PostDetail } from "./pages/Posts";
import LoginModal from "./components/LoginModal";
import { ToastHost } from "./components/ui";
import { DesktopTitleBar } from "./components/DesktopChrome";
import { tracePlayback } from "./playbackDiagnostics";
import { IGrid, IHome, ISearch, IUser, ITrophy } from "./icons";

function TabBar() {
  const { tab, setTab, push } = useStore();
  return <nav className="hg-tabbar" aria-label="主导航">
    {([
      ["home", "首页", IHome], ["category", "分类", IGrid], ["ranks", "排行榜", ITrophy],
      ["search", "搜索", ISearch], ["profile", "我的", IUser],
    ] as const).map(([key, label, Icon]) => (
      <button key={key} aria-current={tab === key ? "page" : undefined}
        onClick={() => key === "ranks" ? push({ kind: "ranks" }) : setTab(key)}>
        <Icon size={20} />{label}
      </button>
    ))}
  </nav>;
}

/* ============ 堆栈页面 ============ */
function StackPage({ page, onBack, wide, top, bottomInset }: {
  page: Page; onBack: () => void; wide: boolean; top: boolean; bottomInset: number;
}) {
  if (page.kind === "feed") {
    return (
      <Feed videoIds={page.videoIds} startIndex={page.index} title={page.title} kind={page.feedKind || "video"}
        startEp={page.startEp} startTime={page.startTime}
        mode="context" active={top} bottomInset={bottomInset} onBack={onBack} />
    );
  }
  if (page.kind === "channel") return <ChannelPage cate={page.cate} name={page.name} onBack={onBack} wide={wide} />;
  if (page.kind === "ranks") return <RankPage onBack={onBack} wide={wide} />;
  if (page.kind === "settings") return <SettingsPage onBack={onBack} wide={wide} />;
  if (page.kind === "posts") return <PostsPage onBack={onBack} wide={wide} />;
  if (page.kind === "post") return <PostDetail id={page.id} onBack={onBack} active={top} />;
  return null;
}

/* ============ 应用主体 ============ */
function AppBody() {
  const { platform, tab, setTab, stack, pop, loginOpen, setLoginOpen, fs, clean } = useStore();
  const mainRef = useRef<HTMLDivElement>(null);
  const [wide, setWide] = useState(!isMobile);
  useLayoutEffect(() => {
    const el = mainRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWide(el.clientWidth > 640));
    ro.observe(el);
    setWide(el.clientWidth > 640);
    return () => ro.disconnect();
  }, []);

  /* 全局键盘 */
  useEffect(() => {
    const fn = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA")) {
        if (e.key === "Escape") t.blur();
        return;
      }
      if (loginOpen) { if (e.key === "Escape") setLoginOpen(false); return; }
      if (e.key === "Escape") { if (document.fullscreenElement) return; if (runBack()) return; if (stack.length) pop(); return; }
      if (e.key === "/") { e.preventDefault(); setTab("search"); return; }
      if (["1", "2", "3", "4"].includes(e.key) && !e.repeat) {
        setTab((["home", "search", "category", "profile"] as Tab[])[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", fn);
    return () => window.removeEventListener("keydown", fn);
  }, [stack.length, pop, setTab, loginOpen, setLoginOpen]);

  const vis = (k: Tab) => (tab === k ? "absolute inset-0" : "absolute inset-0 invisible pointer-events-none");
  const pageActive = stack.length === 0 && !loginOpen;
  const immersive = isMobile && (fs || clean);
  const showTabs = isMobile && !immersive && !stack.length;
  const [pinned, setPinned] = useState(false);
  const home = tab === "home" && !stack.length;
  const showingVideo = stack.some(p => p.kind === "feed" || p.kind === "post");
  const floating = pinned && !home && !showingVideo;
  useEffect(() => {
    if (home || showingVideo) setPinned(false);
  }, [home, showingVideo]);

  return (
    <div className={`absolute inset-0 flex flex-col win-root plat-${platform} ${immersive ? "is-immersive" : ""}`}
      style={isMobile ? { "--sat": "max(env(safe-area-inset-top), 10px)", "--sab": "max(env(safe-area-inset-bottom), 10px)" } as React.CSSProperties : undefined}>
      {!isMobile && <DesktopTitleBar />}
      <main ref={mainRef} className="relative flex-1 min-h-0 overflow-hidden win-main">
        <div className={floating ? "absolute inset-0 z-40 pointer-events-none" : vis("home")}>
          <Home active={!loginOpen && (home || floating)} bottomInset={0} floating={floating}
            onFloat={() => { setPinned(true); setTab("category"); }}
            onDismiss={() => setPinned(false)} />
        </div>
        <div className={vis("search")}><Search active={pageActive && tab === "search"} wide={wide} /></div>
        <div className={vis("category")}><Category wide={wide} active={pageActive && tab === "category"} /></div>
        <div className={vis("profile")}><Profile wide={wide} /></div>
        {stack.map((page, i) => (
          <div key={page.key} className="absolute inset-0 z-30 bg-bg win-page-in">
            <StackPage page={page} onBack={pop} wide={wide} top={!loginOpen && i === stack.length - 1} bottomInset={0} />
          </div>
        ))}
      </main>
      {showTabs && <TabBar />}
    </div>
  );
}

/* ============ 入口 ============ */
export default function App() {
  const { platform, loginOpen, setLoginOpen, tab, setTab, stack, pop, fs, setFs, clean, setClean } = useStore();
  useEffect(() => {
    tracePlayback("navigation.change", { tab, stack: stack.map(p => ({ page: p.kind, key: p.key })), login_open: loginOpen });
  }, [tab, stack, loginOpen]);

  // 先关闭最上层的菜单或弹窗，再退出播放模式，最后返回上一页。
  const backRef = useRef<() => void>(() => {});
  backRef.current = () => {
    if (runBack()) return;
    if (loginOpen) { setLoginOpen(false); return; }
    if (document.fullscreenElement) { document.exitFullscreen().catch(() => {}); return; }
    if (fs || clean) { setClean(false); setFs(false); return; }
    if (stack.length) { pop(); return; }
    if (tab !== "home") { setTab("home"); return; }
    void exit(0).catch(() => {});
  };

  useEffect(() => {
    if (platform !== "android") return undefined;
    let disposed = false;
    let handle: { unregister: () => Promise<void> } | null = null;
    onBackButtonPress(() => backRef.current())
      .then((l) => { if (disposed) l.unregister().catch(() => {}); else handle = l; })
      .catch(() => { /* 非安卓宿主忽略 */ });
    return () => {
      disposed = true;
      handle?.unregister().catch(() => {});
    };
  }, [platform]);

  useEffect(() => {
    const prevent = (e: Event) => e.preventDefault();
    document.addEventListener("contextmenu", prevent);
    return () => document.removeEventListener("contextmenu", prevent);
  }, []);

  useEffect(() => {
    if (!import.meta.env.DEV) return;
    const t = window.setTimeout(() => {
      selfTest().then((r) => { invoke("debug_log", { msg: r }).catch(() => {}); }).catch(() => {});
    }, 2500);
    return () => window.clearTimeout(t);
  }, []);

  return (
    <>
      <AppBody />
      <LoginModal />
      <ToastHost />
    </>
  );
}
