import { useEffect, useState } from "react";
import { api, fmt, fmtTime } from "../api";
import type { Detail } from "../types";
import { useStore } from "../store";
import { Avatar, Empty, Img, Modal } from "../components/ui";
import { IClock, ILogout, ISettings, IStar, IUser } from "../icons";
import "../library.css";

const batch = 12;

export default function Profile(_props: { wide: boolean }) {
  const { user, tab, stack, setLoginOpen, logout, history, favs, clearHistory, push } = useStore();
  const [section, setSection] = useState<"fav" | "history">("history");
  const [details, setDetails] = useState<Record<number, Detail>>({});
  const [limit, setLimit] = useState(batch);
  const [loading, setLoading] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [retry, setRetry] = useState(0);

  const ids = section === "fav" ? favs : history.map(h => h.id);
  const visible = ids.slice(0, limit);
  const cards = visible.map(id => details[id]).filter(Boolean);
  const active = tab === "profile" && !stack.length;

  // 播放时本地历史不断变化，只在片库可见时读取尚未加载的详情。
  useEffect(() => {
    if (!active) return;
    const missing = visible.filter(id => !details[id]);
    setLoading(missing.length > 0);
    if (!missing.length) return;
    let alive = true;
    Promise.allSettled(missing.map(id => api.video(id))).then(results => {
      if (!alive) return;
      const loaded: Record<number, Detail> = {};
      for (const result of results) {
        if (result.status === "fulfilled" && result.value) loaded[result.value.id] = result.value;
      }
      setDetails(prev => ({ ...prev, ...loaded }));
      setLoading(false);
    });
    return () => { alive = false; };
  }, [active, visible.join(","), retry]);

  return (
    <>
      <div className="lib-library scroll-y">
        <div className="lib-library-inner">
          <header className="lib-section-head">
            <h1>我的片库</h1>
            <button className="lib-icon-btn ml-auto" onClick={() => push({ kind: "settings" })} aria-label="设置">
              <ISettings size={19} />
            </button>
          </header>

          <section className="lib-account">
            {user ? <Avatar size={50} name={user.nickname} hue={285} /> : <span className="lib-guest"><IUser size={25} /></span>}
            <div className="min-w-0 flex-1">
              <h2 className="truncate">{user?.nickname || "本机片库"}</h2>
              {user ? <>
                <p className="truncate">@{user.username} · ID {user.id}</p>
                <p>点赞 {fmt(user.counts?.like)}　收藏 {fmt(user.counts?.collect)}　关注 {fmt(user.counts?.following)}</p>
              </> : <p>登录后可参与评论、点赞和收藏</p>}
            </div>
            {user
              ? <button className="lib-icon-btn" onClick={() => void logout()} aria-label="退出登录"><ILogout size={18} /></button>
              : <button className="lib-action" onClick={() => setLoginOpen(true)}>登录</button>}
          </section>

          <div className="lib-library-tabs">
            {([["history", "观看历史", history.length], ["fav", "我的收藏", favs.length]] as const).map(([key, label, count]) => (
              <button key={key} aria-pressed={section === key} onClick={() => { setSection(key); setLimit(batch); }}>
                {label}<small>{count}</small>
              </button>
            ))}
            {section === "history" && !!history.length && (
              <button className="lib-clear-link" onClick={() => setConfirmClear(true)}>清空记录</button>
            )}
          </div>
          {!!cards.length && <div className="lib-posters">
            {cards.map((card, index) => {
              const p = history.find(h => h.id === card.id);
              return (
                <button key={card.id} className="lib-poster" onClick={() => push({
                  kind: "feed", videoIds: cards.map(x => x.id), index,
                  title: section === "fav" ? "我的收藏" : "观看历史",
                  startEp: p?.ep, startTime: p?.t,
                })}>
                  <div className="lib-poster-image">
                    <Img src={card.cover} />
                    {p && p.dur > 0 && <span className="lib-progress"><i style={{ width: Math.min(100, 100 * p.t / p.dur) + "%" }} /></span>}
                  </div>
                  <strong className="clamp-2">{card.title}</strong>
                  <small>{p ? `第 ${p.ep} 集 · ${fmtTime(p.t)}${p.dur > 0 ? " / " + fmtTime(p.dur) : ""}` : `共 ${card.episode_count} 集`}</small>
                </button>
              );
            })}
          </div>}
          {!ids.length ? (
            <Empty icon={section === "fav" ? <IStar size={24} /> : <IClock size={24} />}
              title={section === "fav" ? "还没有收藏" : "还没有观看记录"}
              sub={section === "fav" ? "收藏的剧集会保存在这里" : "看过的剧集可以从上次的位置继续播放"}
              action="浏览排行榜" onAction={() => push({ kind: "ranks" })} />
          ) : loading ? <div className="spinner w-7 h-7 mx-auto my-10" /> : (
            <div className="flex items-center justify-center gap-4 mt-6 text-sm">
              {cards.length < visible.length && <button className="text-primary" onClick={() => setRetry(r => r + 1)}>重新加载缺失剧集</button>}
              {limit < ids.length && <button className="lib-secondary" onClick={() => setLimit(n => n + batch)}>加载更多</button>}
            </div>
          )}
        </div>
      </div>
      <Modal open={confirmClear} onClose={() => setConfirmClear(false)}>
        <div className="p-6">
          <h2 className="text-lg font-bold">清空观看历史？</h2>
          <p className="mt-2 text-sm text-mut">本机的观看记录和续播进度将一并删除。</p>
          <div className="flex justify-end gap-2 mt-5">
            <button className="lib-secondary" onClick={() => setConfirmClear(false)}>取消</button>
            <button className="lib-action" onClick={() => { clearHistory(); setConfirmClear(false); }}>清空记录</button>
          </div>
        </div>
      </Modal>
    </>
  );
}
