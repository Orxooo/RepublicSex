import { useEffect, useRef, useState } from "react";
import { fmt, fmtTime } from "../api";
import type { Paged, RankItem, VideoCard } from "../types";
import { useStore, type WatchProgress } from "../store";
import { IPlayF } from "../icons";
import { Img } from "./ui";

export type PreviewProps = { active: boolean; refresh: number | string };

export function usePreview<T>({ active, refresh }: PreviewProps, load: () => Promise<T>) {
  const [data, setData] = useState<T>();
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  // A re-render with a new callback alone should not reload a visible shelf.
  const request = useRef(load);
  request.current = load;

  useEffect(() => {
    if (!active) return;
    let alive = true;
    setLoading(true);
    setError("");
    queueMicrotask(async () => {
      if (!alive) return;
      try {
        const result = await request.current();
        if (alive) setData(result);
      } catch (e) {
        if (alive) setError((e as Error).message || "加载失败");
      } finally {
        if (alive) setLoading(false);
      }
    });
    return () => { alive = false; };
  }, [active, refresh, retry]);

  return { data, loading, error, retry: () => setRetry(n => n + 1) };
}

export function useOpenVideo() {
  const { push, history } = useStore();
  return (videoIds: number[], id: number, title: string) => {
    const resume = history.find(h => h.id === id);
    push({ kind: "feed", videoIds, index: videoIds.indexOf(id), title,
      startEp: resume?.ep, startTime: resume?.t });
  };
}

function progressText(progress: WatchProgress) {
  const episode = `第 ${progress.ep} 集`;
  if (progress.dur > 0 && progress.t >= progress.dur - 1) return `${episode}已看完`;
  return progress.t > 0 ? `${episode} · ${fmtTime(progress.t)}` : `看过${episode}`;
}

function CoverProgress({ progress }: { progress?: WatchProgress }) {
  if (!progress || progress.t <= 0 || progress.dur <= 0) return null;
  return <span className="rs-watch-line">
    <span style={{ width: `${Math.min(100, progress.t / progress.dur * 100)}%` }} />
  </span>;
}

export function WaterfallCard({ v, onOpen }: { v: VideoCard; onOpen: () => void }) {
  const { history } = useStore();
  const progress = history.find(h => h.id === v.id);
  return (
    <button onClick={onOpen} className="rs-poster" title={v.title}>
      <div className="rs-art">
        {v.cover && <Img src={v.cover} />}
        <div className="rs-art-caption">
          <span>{v.episode_count > 0 ? `${v.is_finished ? "全" : "更新至"} ${v.episode_count} 集` : ""}</span>
          {v.hot > 0 && <span><IPlayF size={11} />{fmt(v.hot)}</span>}
        </div>
        <CoverProgress progress={progress} />
      </div>
      <strong className="clamp-1">{v.title}</strong>
      {progress ? <small className="text-primary">{progressText(progress)}</small> :
        <small className="clamp-1">{v.tags?.slice(0, 3).join(" · ") || v.author?.name}</small>}
    </button>
  );
}

export const RowCard = WaterfallCard;

export function Masonry({ videos, onOpen, wide, gap }: {
  videos: VideoCard[]; onOpen: (v: VideoCard) => void; wide?: boolean; gap?: string;
}) {
  return (
    <div className={`rs-gallery ${wide ? "wide" : ""} ${gap || ""}`}>
      {videos.map(v => <WaterfallCard key={v.id} v={v} onOpen={() => onOpen(v)} />)}
    </div>
  );
}

// Each query or sort selection mounts its own collection, isolating late responses.
export function VideoCollection({ loadPage, title, wide }: {
  loadPage: (page: number) => Promise<Paged<VideoCard>>; title: string; wide: boolean;
}) {
  const openVideo = useOpenVideo();
  const [items, setItems] = useState<VideoCard[]>([]);
  const [page, setPage] = useState(1);
  const [retry, setRetry] = useState(0);
  const [more, setMore] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const sentinel = useRef<HTMLButtonElement>(null);
  const request = useRef(loadPage);
  request.current = loadPage;

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setError("");
    const load = async () => {
      if (!alive) return;
      try {
        const result = await request.current(page);
        if (!alive) return;
        const batch = result.items || [];
        setItems(current => [...new Map([...current, ...batch].map(v => [v.id, v])).values()]);
        setMore(page < result.pagination?.pages && batch.length > 0);
      } catch (e) {
        if (alive) setError((e as Error).message || "加载失败");
      } finally {
        if (alive) setLoading(false);
      }
    };
    queueMicrotask(load);
    return () => { alive = false; };
  }, [page, retry]);

  useEffect(() => {
    const el = sentinel.current;
    if (loading || error || !more || !el) return;
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) setPage(page + 1);
    }, { rootMargin: "280px" });
    observer.observe(el);
    return () => observer.disconnect();
  }, [loading, error, more, page]);

  return (
    <div className="rs-body scroll-y">
      <Masonry videos={items} wide={wide} onOpen={v => openVideo(items.map(i => i.id), v.id, title)} />
      {loading ? <div className="rs-message">加载中…</div>
        : error ? <div className="rs-message">{error}<button onClick={() => setRetry(n => n + 1)}>重试</button></div>
        : more ? <button ref={sentinel} className="rs-more" onClick={() => setPage(page + 1)}>加载更多</button>
        : !items.length && <div className="rs-message">暂无相关内容</div>}
    </div>
  );
}

export function RankRow({ item, onOpen, metricMax }: {
  item: RankItem; onOpen: () => void; metricMax: number;
}) {
  const { history } = useStore();
  const progress = history.find(h => h.id === item.video_id);
  return (
    <button onClick={onOpen} className="rs-rank">
      <span className={`rs-number ${item.rank < 4 ? "top" : ""}`}>{String(item.rank).padStart(2, "0")}</span>
      <div className="rs-art">
        {item.cover && <Img src={item.cover} />}
        <CoverProgress progress={progress} />
      </div>
      <div className="rs-rank-info">
        <strong className="clamp-2">{item.title}</strong>
        {progress ? <small className="text-primary">{progressText(progress)}</small>
          : <small className="clamp-1">{item.tags?.slice(0, 3).join(" · ") || item.cate_name}</small>}
        <div className="rs-metric">
          {item.metric_label} <b>{fmt(item.metric_value)}</b>
          <span><span style={{ width: `${Math.min(100, 100 * (item.metric_value || 0) / metricMax)}%` }} /></span>
        </div>
      </div>
    </button>
  );
}
