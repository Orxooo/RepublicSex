import { useEffect, useMemo, useRef, useState } from "react";
import { api, cover, fmt } from "../api";
import type { Post } from "../types";
import { useStore } from "../store";
import { Empty, Img } from "../components/ui";
import Player from "../components/Player";
import { IBack, IFireF, IPlayF } from "../icons";
import { handleArticleClick, sanitizeHtml } from "../html";

/* ================= 吃瓜列表 ================= */
export function PostsPage({ onBack }: { onBack: () => void; wide: boolean }) {
  const { push } = useStore();
  const [items, setItems] = useState<Post[]>([]);
  const [page, setPage] = useState(0);
  const [pages, setPages] = useState(1);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const busy = useRef(false);
  const sentinel = useRef<HTMLDivElement>(null);

  const loadMore = async () => {
    if (busy.current || page >= pages) return;
    busy.current = true;
    setError("");
    setLoading(true);
    try {
      const next = page + 1;
      const res = await api.posts(next, 20);
      setItems((prev) => {
        const seen = new Set(prev.map((x) => x.id));
        return [...prev, ...(res?.items || []).filter((x) => !seen.has(x.id))];
      });
      setPage(next);
      setPages(res?.pagination?.pages || next);
    } catch (e) {
      setError((e as Error).message || "加载失败");
    } finally {
      busy.current = false;
      setLoading(false);
    }
  };

  useEffect(() => { loadMore(); /* eslint-disable-next-line */ }, []);
  useEffect(() => {
    const el = sentinel.current;
    if (!el) return;
    const io = new IntersectionObserver((es) => { if (es[0].isIntersecting) loadMore(); }, { rootMargin: "600px" });
    io.observe(el);
    return () => io.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [page, pages]);

  return (
    <div className="lib-library scroll-y">
      <div className="lib-library-inner">
        <header className="lib-section-head">
          <button aria-label="返回" onClick={onBack} className="lib-icon-btn"><IBack size={20} /></button>
          <h1>吃瓜</h1>
        </header>
        <div className="lib-post-grid">
          {items.map(p => (
            <button key={p.id} onClick={() => push({ kind: "post", id: p.id })} className="lib-poster">
              <div className="lib-poster-image">
                <Img src={p.cover} />
                {p.video_url && <span className="lib-post-glyph"><IPlayF size={14} /></span>}
              </div>
              <strong className="clamp-2">{p.title}</strong>
              <small><IFireF size={13} />{fmt(p.hot)}<span>{(p.publish_time || p.created_at || "").slice(0, 10)}</span></small>
            </button>
          ))}
        </div>
        {error ? (
          <Empty icon={<IFireF size={24} />} title="帖子加载失败" sub={error} action="重试" onAction={() => void loadMore()} />
        ) : !items.length && !loading && (
          <Empty icon={<IFireF size={26} />} title="暂无帖子" />
        )}
        <div ref={sentinel} className="h-5" />
        {loading && <div className="spinner mx-auto w-7 h-7 my-6" />}
      </div>
    </div>
  );
}

const isHtml = (s: string) => /<(p|div|br|img|h[1-6]|ul|ol|li|blockquote|span|strong|em)\b/i.test(s);

/* ================= 吃瓜详情（网页式浏览） ================= */
export function PostDetail({ id, onBack, active = true }: { id: number; onBack: () => void; active?: boolean }) {
  const { toast, strictSecurity, muted, setMuted } = useStore();
  const [post, setPost] = useState<(Post & { content?: string; video_url?: string }) | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [play, setPlay] = useState(false);
  const content = post?.content || "";
  const safeHtml = useMemo(() => sanitizeHtml(content), [content, strictSecurity]);
  const openSafeLink = (url: string) => {
    api.openUrl(url).catch(() => {
      navigator.clipboard?.writeText(url).then(() => toast("链接已复制", "ok")).catch(() => {});
    });
  };

  useEffect(() => {
    let alive = true;
    api.post(id)
      .then((p) => { if (alive) setPost(p); })
      .catch((e) => { if (alive) setErr((e as Error).message || "加载失败"); });
    return () => { alive = false; };
  }, [id]);

  return (
    <div className="lib-library scroll-y">
      <article className="lib-library-inner lib-article">
        <header className="lib-section-head">
          <button aria-label="返回" onClick={onBack} className="lib-icon-btn"><IBack size={20} /></button>
          <span>帖子详情</span>
        </header>
        {err ? (
          <Empty icon={<IFireF size={26} />} title="加载失败" sub={err} />
        ) : !post ? (
          <div className="flex justify-center py-12"><div className="w-8 h-8 spinner" /></div>
        ) : (
          <>
            <h1>{post.title}</h1>
            <div className="lib-article-meta">
              <span>{post.publish_time || post.created_at}</span>
              <span className="flex items-center gap-1"><IFireF size={13} />{fmt(post.hot)}</span>
              {(post.tags || []).slice(0, 8).map(t => <span key={t}>#{t}</span>)}
            </div>
            {(post.video_url || post.cover) && <div className="lib-article-player">
              {play && post.video_url ? (
                <Player src={post.video_url} poster={cover(post.cover)} autoPlay active={active} controls muted={muted}
                  onToggleMute={() => setMuted(m => !m)} diagnosticContext={{ video_id: id, active }} className="w-full h-full" />
              ) : <>
                <Img src={post.cover} eager />
                {post.video_url && (
                  <button aria-label="播放视频" onClick={() => setPlay(true)} className="absolute inset-0 flex items-center justify-center">
                    <span className="lib-post-glyph"><IPlayF size={24} /></span>
                  </button>
                )}
              </>}
            </div>}
            <div className="mt-6">
              {post.content && (
                (isHtml(post.content) || (!strictSecurity && /<[a-z][\s\S]*>/i.test(post.content)))
                  ? <div className="article-body mt-3.5" onClick={(e) => handleArticleClick(e, openSafeLink)} dangerouslySetInnerHTML={{ __html: safeHtml }} />
                  : <div className="text-base leading-loose text-on/90 whitespace-pre-wrap">{post.content}</div>
              )}
            </div>
          </>
        )}
      </article>
    </div>
  );
}
