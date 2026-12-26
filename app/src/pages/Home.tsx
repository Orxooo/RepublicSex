import { useEffect, useMemo, useRef, useState } from "react";
import Feed from "../components/Feed";
import { api, isMobile } from "../api";
import type { VideoCard } from "../types";
import { useStore } from "../store";
import { IEyeOff, IRefresh, ISearch } from "../icons";
import { Empty } from "../components/ui";

const modes = { recommend: "推荐", newest: "最新", random: "随机" };
type Mode = keyof typeof modes;

function shuffle(list: VideoCard[]) {
  for (let i = list.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [list[i], list[j]] = [list[j], list[i]];
  }
}

type Props = {
  active: boolean; bottomInset: number; floating?: boolean;
  onFloat?: () => void; onDismiss?: () => void;
};

export default function Home({ active, bottomInset, floating, onFloat, onDismiss }: Props) {
  const { history, theater, fs, clean } = useStore();
  const [mode, setMode] = useState<Mode>("recommend");
  const [unseen, setUnseen] = useState(false);
  const [items, setItems] = useState<VideoCard[]>([]);
  const [generation, setGeneration] = useState(0);
  const [loading, setLoading] = useState(false);
  const [done, setDone] = useState(false);
  const [error, setError] = useState("");
  const cursor = useRef({ next: 1, pages: 0, running: false });
  const current = cursor.current;
  const cachedLaunch = useRef<"pending" | "refreshing" | null>(null);

  // A new selection owns its own cursor. Late pages cannot replace a newer selection.
  async function load(replace = false, selected = mode, filter = unseen, first = 1, launch = false) {
    if (!replace && (current.running || current !== cursor.current || done)) return;
    if (replace) {
      cachedLaunch.current = null;
      cursor.current = { next: first, pages: current.pages, running: false };
      setMode(selected);
      setUnseen(filter);
      setError("");
      setDone(false);
      setItems([]);
      setGeneration(n => n + 1);
    }
    const request = cursor.current;
    request.running = true;
    setLoading(true);
    setError("");
    const seen = new Set(replace ? [] : items.map(item => item.id));
    const watched = new Set(history.map(item => item.id));
    const batch: VideoCard[] = [];
    try {
      // At most 80 local history entries can be excluded. Continue over fully watched pages.
      do {
        const home = selected === "recommend" && !filter && request.next === 1
          ? (launch ? "launch" : "reload") : undefined;
        const result = selected === "newest"
          ? await api.discover("newest", request.next)
          : await api.feed(request.next, 16, home);
        if (request !== cursor.current) return;
        if (home === "launch" && "cached" in result && result.cached === true) cachedLaunch.current = "pending";
        request.pages = result.pagination?.pages || request.next;
        if (!result.items.length) request.pages = request.next;
        if (selected === "random" && request.next === 1 && request.pages > 1) {
          request.next = 2 + Math.floor(Math.random() * (request.pages - 1));
          continue;
        }
        for (const item of result.items) {
          if (seen.has(item.id) || (filter && watched.has(item.id))) continue;
          seen.add(item.id);
          batch.push(item);
        }
        request.next++;
      } while (!batch.length && request.next <= request.pages);
      if (selected === "random") shuffle(batch);
      if (selected === "recommend") batch.sort((a, b) => Number(watched.has(a.id)) - Number(watched.has(b.id)));
      setItems(prev => [...prev, ...batch]);
      setDone(request.next > request.pages);
    } catch (e) {
      if (request === cursor.current) setError((e as Error).message || "加载失败");
    } finally {
      request.running = false;
      if (request === cursor.current) setLoading(false);
    }
  }

  useEffect(() => {
    const cancel = () => { cachedLaunch.current = null; };
    window.addEventListener("rs-media-context-changed", cancel);
    void load(false, "recommend", false, 1, true);
    return () => {
      cancel();
      window.removeEventListener("rs-media-context-changed", cancel);
    };
  }, []);

  // Refresh missing artwork only after playback starts. Keep the selected
  // film and queue order even if the server has since reordered its feed.
  function finishLaunch(failed: boolean) {
    if (cachedLaunch.current !== "pending") return;
    if (failed) {
      void load(true, "recommend", false);
      return;
    }
    cachedLaunch.current = "refreshing";
    const initial = cursor.current;
    void api.feed(1, 16, "refresh").then(result => {
      if (cursor.current !== initial || cachedLaunch.current !== "refreshing") return;
      cachedLaunch.current = null;
      const latest = new Map(result.items.map(item => [item.id, item]));
      setItems(previous => previous.map(item => latest.get(item.id) ?? item));
    }).catch(() => { if (cursor.current === initial) cachedLaunch.current = null; });
  }

  const nextBatch = () => {
    let next = current.next > current.pages ? 1 : current.next;
    if (mode === "random" && current.pages > 2) {
      const previous = current.next - 1;
      do { next = 2 + Math.floor(Math.random() * (current.pages - 1)); } while (next === previous);
    }
    void load(true, mode, unseen, next);
  };
  const ids = useMemo(() => items.map(v => v.id), [items]);
  const immersive = isMobile ? fs || clean : theater || floating;
  return (
    <div className={`rs-home ${immersive ? "immersive" : ""}`}>
      {!immersive && <div className="rs-picker">
        {(Object.keys(modes) as Mode[]).map(key =>
          <button key={key} aria-pressed={mode === key} onClick={() => void load(true, key)}>
            {modes[key]}
          </button>)}
        <div className="flex-1" />
        <button className="rs-filter" aria-pressed={unseen} onClick={() => void load(true, mode, !unseen)}>
          <IEyeOff size={16} />未看过
        </button>
        <button className="rs-refresh" onClick={nextBatch} disabled={loading}>
          <IRefresh size={16} />换一批
        </button>
      </div>}
      <div className="relative min-h-0 flex-1">
        {items.length ? (
          <Feed key={generation} videoIds={ids} queue={items} floating={floating} onDismiss={onDismiss} onFloat={onFloat} mode="home" active={active} bottomInset={bottomInset}
            onFirstPlayback={cachedLaunch.current ? finishLaunch : undefined}
            onNearEnd={!done && !loading ? () => void load() : undefined} queueError={error} />
        ) : <div className="absolute inset-0 flex items-center justify-center">
          {loading ? <div className="w-9 h-9 spinner" /> : error ?
            <Empty icon={<ISearch size={26} />} title="首页加载失败" sub={error} action="重试" onAction={() => void load()} /> :
            <Empty icon={<ISearch size={26} />} title="暂无视频" action={unseen ? "查看全部" : "重新加载"} onAction={() => void load(true, mode, false)} />}
        </div>}
      </div>
    </div>
  );
}
