import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, fmt } from "../api";
import { useStore } from "../store";
import { RowCard, useOpenVideo, usePreview, type PreviewProps, VideoCollection } from "../components/cards";
import { Img } from "../components/ui";
import { IBack, IChevR, IRefresh, ITrophy } from "../icons";
import "./browse.css";

export const CHANNELS = [
  { cate: "newest", name: "最近上新" },
  { cate: "ai-duanju", name: "AI 短剧" },
  { cate: "ai-manju", name: "AI 漫剧" },
  { cate: "original", name: "原创剧场" },
] as const;

function Shelf({ name, onOpen, status, children }: {
  name: string; onOpen?: () => void; status: ReturnType<typeof usePreview>; children: ReactNode;
}) {
  const { loading, error, retry } = status;
  const strip = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ left: true, right: true });
  const hasItems = !!children;
  useEffect(() => {
    const el = strip.current;
    if (!el) return;
    const update = () => {
      const left = el.scrollLeft <= 1;
      const right = el.scrollWidth - el.clientWidth - el.scrollLeft <= 1;
      setEdges(prev => prev.left === left && prev.right === right ? prev : { left, right });
    };
    const observer = new ResizeObserver(update);
    observer.observe(el);
    el.addEventListener("scroll", update);
    return () => { observer.disconnect(); el.removeEventListener("scroll", update); };
  }, [hasItems, status.data]);
  const shift = (dir: number) => {
    const el = strip.current;
    if (el) el.scrollBy({ left: dir * el.clientWidth * .85, behavior: "smooth" });
  };
  return (
    <section className="rs-shelf" aria-label={name}>
      <div className="rs-section-heading">
        <h2>{onOpen ? <button onClick={onOpen}>{name}<IChevR size={16} /></button> : name}</h2>
        {loading && children && <small>更新中…</small>}
        {error && <button className="rs-link" aria-label={`重试${name}`} onClick={retry}>重试</button>}
        {hasItems && !(edges.left && edges.right) && <div className="rs-arrows">
          <button disabled={edges.left} onClick={() => shift(-1)} aria-label={`向前浏览${name}`}><IBack size={15} /></button>
          <button disabled={edges.right} onClick={() => shift(1)} aria-label={`向后浏览${name}`}><IChevR size={15} /></button>
        </div>}
        {onOpen && <button className="rs-link" onClick={onOpen} aria-label={`全部${name}`}>全部</button>}
      </div>
      {children ? <div className="rs-strip scroll-x" ref={strip}>{children}</div>
        : <div className="rs-message">{loading ? "加载中…" : error || "暂无内容"}</div>}
    </section>
  );
}

function VideoShelf({ channel: { cate, name }, ...preview }: PreviewProps & { channel: typeof CHANNELS[number] }) {
  const { push } = useStore();
  const openVideo = useOpenVideo();
  const status = usePreview(preview, () =>
    cate === "newest" || cate === "original" ? api.discover(cate) :
      api.category(cate, 1, 8, cate === "ai-duanju" ? "hot" : "latest"));
  const items = status.data?.items.slice(0, 8) || [];
  return (
    <Shelf name={name} status={status} onOpen={() => push({ kind: "channel", cate, name })}>
      {items.length > 0 && items.map(v =>
        <RowCard key={v.id} v={v} onOpen={() => openVideo(items.map(x => x.id), v.id, name)} />)}
    </Shelf>
  );
}

export default function Category({ active }: { wide: boolean; active: boolean }) {
  const { push } = useStore();
  const [refresh, setRefresh] = useState(0);
  const preview = { active, refresh };
  const topics = usePreview(preview, api.discovery);
  const posts = usePreview(preview, () => api.posts(1, 8));

  return (
    <div className="rs-browse">
      <header className="rs-heading">
        <h1>分类</h1>
        <button className="rs-link" onClick={() => push({ kind: "ranks" })}><ITrophy size={17} />排行榜</button>
        <button className="rs-tool" aria-label="刷新分类" title="刷新分类" onClick={() => setRefresh(n => n + 1)}><IRefresh size={18} /></button>
      </header>
      <div className="rs-body scroll-y">
        <VideoShelf channel={CHANNELS[0]} {...preview} />
        <Shelf name="专题" status={topics}>
          {!!topics.data?.topics.length && topics.data.topics.map(t => (
            <button className="rs-topic" key={t.slug} onClick={() => push({ kind: "channel", cate: `topic/${t.slug}`, name: t.title })}>
              {t.cover && <Img src={t.cover} />}
              <strong className="clamp-2">{t.title}</strong>
            </button>
          ))}
        </Shelf>
        {CHANNELS.slice(1).map(channel => <VideoShelf key={channel.cate} channel={channel} {...preview} />)}
        <Shelf name="吃瓜" status={posts} onOpen={() => push({ kind: "posts" })}>
          {!!posts.data?.items.length && posts.data.items.map(p => (
            <button className="rs-poster" key={p.id} onClick={() => push({ kind: "post", id: p.id })}>
              <div className="rs-art">{p.cover && <Img src={p.cover} />}</div>
              <strong className="clamp-2">{p.title}</strong>
              {p.hot > 0 && <small>热度 {fmt(p.hot)}</small>}
            </button>
          ))}
        </Shelf>
      </div>
    </div>
  );
}

export function ChannelPage({ cate, name, onBack, wide }: { cate: string; name: string; onBack: () => void; wide: boolean }) {
  const [refresh, setRefresh] = useState(0);
  const category = cate === "ai-duanju" || cate === "ai-manju";
  const tabs = category ? [["latest", "最近更新"], ["hot", "当前热播"]] :
    cate === "original" ? [["original", "全部原创"], ["original/duanju", "原创短剧"], ["original/manju", "原创漫剧"]] : [];
  const [tab, setTab] = useState(category ? "latest" : cate);
  return (
    <div className="rs-browse">
      <header className="rs-heading">
        <button className="rs-tool" onClick={onBack} aria-label="返回"><IBack size={19} /></button>
        <h1 className="clamp-1">{name}</h1>
        <button className="rs-tool" aria-label="刷新频道" title="刷新频道" onClick={() => setRefresh(n => n + 1)}><IRefresh size={18} /></button>
      </header>
      {tabs.length > 0 && <div className="rs-tabs">
        {tabs.map(([key, label]) => <button key={key} onClick={() => setTab(key)} aria-pressed={tab === key}>{label}</button>)}
      </div>}
      <VideoCollection key={`${tab}:${refresh}`} wide={wide} title={name}
        loadPage={page => category ? api.category(cate, page, 20, tab === "hot" ? "hot" : "latest") : api.discover(tab, page)} />
    </div>
  );
}
