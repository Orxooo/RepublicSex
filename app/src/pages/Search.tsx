import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { VideoCard } from "../types";
import { useStore } from "../store";
import { Masonry, RankRow, useOpenVideo, usePreview, VideoCollection } from "../components/cards";
import { IBack, IClose, IRefresh, ISearch, ITrophy } from "../icons";

const RANK_TABS = [
  { key: "hot", label: "热播榜" },
  { key: "recommend", label: "推荐榜" },
  { key: "potential", label: "飙升榜" },
] as const;

function SearchPicks({ active, wide, submit }: { active: boolean; wide: boolean; submit: (query: string) => void }) {
  const { searchHist, clearSearchHist, history } = useStore();
  const openVideo = useOpenVideo();
  const discovery = usePreview({ active, refresh: 0 }, api.discovery);
  const tags = discovery.data?.tags || [];
  const [items, setItems] = useState<VideoCard[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const lastPage = useRef({ page: 0, pages: 1 });

  const shuffle = async () => {
    const { page, pages } = lastPage.current;
    const next = pages > 1 ? (page + Math.floor(Math.random() * (pages - 1))) % pages + 1 : 1;
    setLoading(true);
    setError("");
    try {
      const result = await api.feed(next, 20);
      lastPage.current = { page: next, pages: result.pagination.pages };
      const batch = result.items.slice();
      for (let i = batch.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [batch[i], batch[j]] = [batch[j], batch[i]];
      }
      const seen = new Set([...history, ...items].map(x => x.id));
      batch.sort((a, b) => Number(seen.has(a.id)) - Number(seen.has(b.id)));
      setItems(batch.slice(0, 10));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setLoading(false);
    }
  };
  useEffect(() => {
    if (!active || lastPage.current.page || loading) return;
    let alive = true;
    queueMicrotask(() => { if (alive) void shuffle(); });
    return () => { alive = false; };
  }, [active]);

  return (
    <div className="rs-body scroll-y">
      {!!searchHist.length && <section className="rs-shelf">
        <div className="rs-section-heading">
          <h2>搜索历史</h2>
          <button className="rs-link" onClick={clearSearchHist}>清空</button>
        </div>
        <div className="rs-tags">{searchHist.map(h => <button key={h} onClick={() => submit(h)}>{h}</button>)}</div>
      </section>}
      <section className="rs-shelf">
        <div className="rs-section-heading">
          <h2>热门题材</h2>
          {discovery.error && <button className="rs-link" onClick={discovery.retry}>重试</button>}
        </div>
        {tags.length > 0 ? <div className="rs-tags">{tags.map(t => <button key={t} onClick={() => submit(t)}>{t}</button>)}</div>
          : <div className="rs-message">{discovery.loading ? "加载中…" : discovery.error || "暂无题材"}</div>}
      </section>
      <section className="rs-shelf">
        <div className="rs-section-heading">
          <h2>随心发现</h2>
          <button className="rs-link" disabled={loading} onClick={shuffle}><IRefresh size={16} />换一批</button>
        </div>
        {error && <div className="rs-message">{error}</div>}
        {items.length ? <Masonry videos={items} wide={wide} onOpen={v => openVideo(items.map(x => x.id), v.id, "随心发现")} />
          : !error && <div className="rs-message">{loading ? "加载中…" : "暂无内容"}</div>}
      </section>
    </div>
  );
}

export default function Search({ active, wide }: { active: boolean; wide: boolean }) {
  const { push, addSearch } = useStore();
  const [query, setQuery] = useState("");
  const [submitted, setSubmitted] = useState("");
  const [revision, setRevision] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (active && !submitted && !/Android/i.test(navigator.userAgent)) inputRef.current?.focus();
  }, [active, submitted]);

  const submit = (query: string) => {
    const term = query.trim();
    if (!term) return;
    setQuery(term);
    setSubmitted(term);
    setRevision(n => n + 1);
    addSearch(term);
    inputRef.current?.blur();
  };

  return (
    <div className="rs-browse">
      <header className="rs-heading">
        <h1>搜索</h1>
        <button className="rs-link" onClick={() => push({ kind: "ranks" })}><ITrophy size={17} />排行榜</button>
      </header>
      <form className="rs-search" onSubmit={e => { e.preventDefault(); submit(query); }}>
        <ISearch size={20} />
        <input ref={inputRef} placeholder="搜索剧名、作者或题材" aria-label="搜索关键词" value={query} enterKeyHint="search"
          onChange={e => { setQuery(e.target.value); if (!e.target.value.trim()) setSubmitted(""); }} />
        {query && <button type="button" className="rs-tool" aria-label="清除搜索"
          onClick={() => { setQuery(""); setSubmitted(""); inputRef.current?.focus(); }}><IClose size={15} /></button>}
        <button type="submit" disabled={!query.trim()}>搜索</button>
      </form>
      {submitted ?
        <VideoCollection key={revision} title={`搜索 · ${submitted}`} wide={wide} loadPage={page => api.search(submitted, page, 20)} /> :
        <SearchPicks active={active} wide={wide} submit={submit} />}
    </div>
  );
}

export function RankPage({ onBack }: { onBack: () => void; wide: boolean }) {
  const openVideo = useOpenVideo();
  const [tab, setTab] = useState<typeof RANK_TABS[number]>(RANK_TABS[0]);
  const { data, loading, error, retry: reload } = usePreview({ active: true, refresh: tab.key }, async () => ({
    tab, result: await api.rank(tab.key),
  }));
  const result = data?.tab === tab ? data.result : undefined;
  const items = result?.items || [];
  const max = Math.max(1, ...items.map(x => x.metric_value || 0));
  return (
    <div className="rs-browse">
      <header className="rs-heading">
        <button className="rs-tool" onClick={onBack} aria-label="返回"><IBack size={19} /></button>
        <h1>排行榜</h1>
        <small>{loading ? "更新中…" : tab.key === "hot" && result?.source === "api" ? "备用榜单" : "每日更新"}</small>
        <button className="rs-tool" aria-label="刷新排行榜" title="刷新排行榜" disabled={loading} onClick={reload}><IRefresh size={18} /></button>
      </header>
      <div className="rs-tabs">
        {RANK_TABS.map(t => <button key={t.key} aria-pressed={t === tab} onClick={() => setTab(t)}>{t.label}</button>)}
      </div>
      <div className="rs-body scroll-y" key={tab.key}>
        {error && <div className="rs-message">{error}<button onClick={reload}>重试</button></div>}
        {items.length ? <div className="rs-chart">
          {items.map(item => <RankRow key={item.video_id} item={item} metricMax={max}
            onOpen={() => openVideo(items.map(x => x.video_id), item.video_id, tab.label)} />)}
        </div> : !error && <div className="rs-message">{loading ? "加载中…" : "榜单暂时为空"}</div>}
      </div>
    </div>
  );
}
