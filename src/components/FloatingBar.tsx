import { useRef } from "react";
import { IClose, IExpand, IPauseF, IPlayF, IVol, IVolMute } from "../icons";

type Props = {
  paused: boolean; muted: boolean; title: string; toggle: () => void;
  mute: () => void; restore: () => void; dismiss: () => void;
};

export function FloatingBar({ paused, muted, title, toggle, mute, restore, dismiss }: Props) {
  const drag = useRef<{ x: number; y: number; el: HTMLElement } | null>(null);
  return <div className="rs-float-bar">
    <div className="rs-grip" title="拖动小窗"
      onPointerDown={e => {
        const el = e.currentTarget.closest<HTMLElement>(".rs-viewer");
        if (!el || e.button !== 0) return;
        drag.current = { x: e.clientX - el.offsetLeft, y: e.clientY - el.offsetTop, el };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onLostPointerCapture={() => { drag.current = null; }}
      onPointerMove={e => {
        if (!drag.current) return;
        const { el, x, y } = drag.current;
        el.style.setProperty("--float-x", (e.clientX - x) + "px");
        el.style.setProperty("--float-y", (e.clientY - y) + "px");
      }}>
      <span className="truncate">{title}</span>
    </div>
    <div className="rs-float-buttons">
      <button onClick={toggle} aria-label={paused ? "播放" : "暂停"}>{paused ? <IPlayF size={16}/> : <IPauseF size={16}/>}</button>
      <button onClick={mute} aria-label={muted ? "开启声音" : "静音"}>{muted ? <IVolMute size={18}/> : <IVol size={18}/>}</button>
      <button onClick={restore} aria-label="还原播放器" title="还原播放器"><IExpand size={16}/></button>
      <button onClick={dismiss} aria-label="关闭小窗" title="关闭小窗"><IClose size={17}/></button>
    </div>
  </div>;
}
