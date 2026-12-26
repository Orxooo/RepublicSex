import { memo, useEffect, useRef } from "react";
import { useStore } from "../store";
import type { VideoCard } from "../types";
import { Img } from "./ui";
import { IPlayF } from "../icons";

type Props = {
  items: VideoCard[]; current: number; select: (i: number) => void;
  loadMore?: () => void; error?: string;
};

export const Queue = memo(function Queue({ items, current, select, loadMore, error }: Props) {
  const { history } = useStore();
  const selected = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    selected.current?.scrollIntoView({ block: "nearest" });
  }, [current]);

  return <aside className="rs-queue" aria-label="播放列表">
    <div className="rs-queue-title"><h2>播放列表</h2><span>{current + 1} / {items.length}</span></div>
    <div className="rs-tracks scroll-y">
      {items.map((item, i) => {
        const watched = history.find(entry => entry.id === item.id);
        const count = item.episode_count || item.total_episodes;
        return <button key={item.id} ref={i === current ? selected : null} aria-current={i === current ? "true" : undefined}
          className="rs-track" onClick={() => select(i)}>
          <span className="rs-track-art [content-visibility:auto]">
            <Img src={item.cover} />
            {i === current && <span className="rs-playing"><IPlayF size={16} /></span>}
            {watched && watched.dur > 0 && <span className="rs-track-progress" style={{width: Math.min(100, watched.t / watched.dur * 100) + "%"}} />}
          </span>
          <span className="rs-track-copy">
            <strong className="clamp-2">{item.title}</strong>
            <small>{watched?.t ? `看到第 ${watched.ep} 集` : count ? `${item.is_finished ? "全" : "更新至"} ${count} 集` : "单集"}
              {item.score > 0 && <b>{Number(item.score).toFixed(1)} 分</b>}
            </small>
          </span>
        </button>;
      })}
      {loadMore && <button className="rs-track-more" onClick={loadMore}>{error ? "加载失败，点击重试" : "加载更多"}</button>}
    </div>
  </aside>;
});
