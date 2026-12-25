import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import ResizeHandles from "./ResizeHandles";
import { useStore } from "../store";
import { IHome, IGrid, ITrophy, IClose, IMinus, IMoon, IRestore, ISearch, ISettings, ISquare, ISun, IUser, Logo } from "../icons";

const appWindow = () => getCurrentWindow();

export function DesktopTitleBar() {
  const { theme, setTheme, setTab, platform, tab, stack, push, user } = useStore();
  const [maxed, setMaxed] = useState(false);
  const [nativeFs, setNativeFs] = useState(false);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const win = appWindow();
    const sync = () => {
      win.isMaximized().then(setMaxed).catch(() => {});
      win.isFullscreen().then(setNativeFs).catch(() => {});
    };
    sync();
    const subscription = win.onResized(sync);
    return () => { subscription.then(stop => stop()).catch(() => {}); };
  }, []);
  const page = [...stack].reverse().find(p => p.kind === "settings" || p.kind === "ranks")?.kind ?? tab;
  return (
    <header className={`win-titlebar ${nativeFs ? "is-native-fs" : ""}`}
      data-tauri-drag-region={platform === "windows" ? "deep" : ""}
      onDoubleClick={platform === "macos" ? (e) => {
        if (!(e.target as HTMLElement).closest("button")) appWindow().toggleMaximize().catch(() => {});
      } : undefined}>
      <button className="win-wordmark" onClick={() => setTab("home")}><Logo size={42} />RepublicSex</button>
      <div className="win-drag-region" data-tauri-drag-region />
      <nav aria-label="主导航">
        {([["home","首页",IHome], ["category","分类",IGrid], ["ranks","排行榜",ITrophy]] as const).map(([key,label,Icon]) =>
          <button key={key} aria-current={page === key ? "page" : undefined}
            onClick={() => key === "ranks" ? (page !== key && push({kind:"ranks"})) : setTab(key)}><Icon size={18} />{label}</button>)}
      </nav>
      <div className="win-drag-region" data-tauri-drag-region />
      <button className="win-search" aria-label="搜索" aria-pressed={page === "search"} onClick={() => setTab("search")}>
        <ISearch size={16} /><span>搜索</span><kbd>/</kbd>
      </button>
      <button className="win-tool" aria-label="切换外观" title="切换外观" onClick={() => setTheme(theme === "dark" ? "light" : "dark")}>
        {theme === "dark" ? <ISun size={19} /> : <IMoon size={19} />}
      </button>
      <button className="win-tool" aria-label="设置" title="设置" aria-pressed={page === "settings"}
        onClick={() => page !== "settings" && push({kind:"settings"})}><ISettings size={19} /></button>
      <button className="win-tool account" aria-label="我的" title={user?.nickname || "我的"} aria-pressed={page === "profile"} onClick={() => setTab("profile")}>
        {user?.nickname?.slice(0,1) || <IUser size={19} />}
      </button>
      {platform !== "macos" && <div className="win-caption-buttons">
        <button aria-label="最小化" onClick={() => appWindow().minimize()}><IMinus size={15}/></button>
        <button aria-label={maxed ? "还原" : "最大化"} onClick={() => appWindow().toggleMaximize()}>{maxed ? <IRestore size={14}/> : <ISquare size={14}/>}</button>
        <button aria-label="关闭" onClick={() => appWindow().close()}><IClose size={16}/></button>
      </div>}
      {platform === "windows" && !maxed && !nativeFs && <ResizeHandles />}
    </header>
  );
}
