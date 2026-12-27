import { useAndroidBack } from "../back";
import { useEffect, useRef, useState } from "react";
import { fmtTime, isMobile } from "../api";
import { useSeekInput } from "../useSeekInput";
import { ICompress, IExpand, IEye, IEyeOff, IFloat, IMore, ILockF, INext, IPauseF, IPip, IPlayF, ITheater, IVol, IVolMute } from "../icons";

type Props = {
  paused: boolean;
  time: number;
  duration: number;
  buffered?: number;
  rate: number;
  muted: boolean;
  volume: number;
  theater?: boolean;
  fullscreen?: boolean;
  rotated?: boolean;
  visible: boolean;
  hidden: boolean;
  onHiddenChange: (hidden: boolean) => void;
  seekEnabled?: boolean;
  seekKey?: string;
  nextDisabled?: boolean;
  nextTitle?: string;
  onToggle: () => void;
  onSeek: (t: number, source?: string) => void;
  onSeekInteraction?: (phase: string, input: string, target: number, pointerTarget?: number) => void;
  onRate: (r: number) => void;
  onMute: () => void;
  onVolume: (v: number) => void;
  onPip: () => void;
  onFloat?: () => void;
  onLock: () => void;
  onTheater?: () => void;
  onFullscreen: () => void;
  onNext?: () => void;
};

const canDrag = (target: EventTarget) => !(target as Element).closest("button, input, .desktop-seek, .player-more-menu");
const glassHighlight = {
  onPointerMove(e: React.PointerEvent<HTMLDivElement>) {
    const el = e.currentTarget;
    const rect = el.getBoundingClientRect();
    el.style.setProperty("--glint-x", `${e.clientX - rect.left}px`);
    el.style.setProperty("--glint-y", `${e.clientY - rect.top}px`);
  },
  onPointerLeave(e: React.PointerEvent<HTMLDivElement>) {
    e.currentTarget.style.removeProperty("--glint-x");
    e.currentTarget.style.removeProperty("--glint-y");
  },
};
const clock = (s: number) => fmtTime(Math.max(0, s || 0)).padStart(5, "0");

export default function PlayerControls({
  paused, time, duration, buffered = 0, rate, muted, volume, theater = false, fullscreen = false, rotated = false,
  visible, hidden, onHiddenChange, seekEnabled = true, seekKey, nextDisabled = false, nextTitle = "下一个", onToggle, onSeek, onSeekInteraction, onRate, onMute, onVolume, onPip, onFloat, onLock, onTheater, onFullscreen, onNext,
}: Props) {
  const [moreOpen, setMoreOpen] = useState(false);
  useAndroidBack(visible && moreOpen, () => setMoreOpen(false));
  const [position, setPosition] = useState({ x: 50, y: 100 });
  const drag = useRef<{ x: number; y: number } | null>(null);
  const moreRef = useRef<HTMLDivElement>(null);
  const seek = useSeekInput({ time, duration, rotated, enabled: seekEnabled && !hidden, resetKey: seekKey, onInteraction: onSeekInteraction,
    onSeek: (target, input) => onSeek(target, isMobile ? "mobile_bar" : `desktop_${input}`) });
  const pct = duration ? Math.min(100, (seek.time / duration) * 100) : 0;

  useEffect(() => {
    if (hidden) setMoreOpen(false);
  }, [hidden]);

  useEffect(() => {
    if (!moreOpen) return;
    const outside = (e: PointerEvent) => { if (!moreRef.current?.contains(e.target as Node)) setMoreOpen(false); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") setMoreOpen(false); };
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", escape);
    };
  }, [moreOpen]);

  if (hidden) return (
    <button className={`player-restore ${visible ? "" : "is-hidden"}`} title={isMobile ? "显示播放栏" : "显示播放栏 H"} aria-label="显示播放栏"
      onClick={() => onHiddenChange(false)}><IEye size={18} /></button>
  );

  // 以剩余空间的百分比记录位置，窗口大小变化时仍能完整显示播放栏。
  const x = `${position.x}%`, y = `${position.y}%`;
  return (
    <div className="player-control-area">
      <div className={`desktop-controls ${position.y < 50 ? "opens-down" : ""} ${visible || moreOpen ? "" : "is-hidden"}`}
        style={{ left: x, top: y, transform: `translate(-${x}, -${y})`,
          "--menu-space": `${Math.max(position.y, 100 - position.y)}cqh` } as React.CSSProperties}
        onDoubleClick={e => {
          if (canDrag(e.target)) setPosition({ x: 50, y: 100 });
        }}
        onPointerDown={e => {
          e.stopPropagation();
          if (!e.isPrimary || e.button !== 0 || !canDrag(e.target)) return;
          const rect = e.currentTarget.getBoundingClientRect();
          drag.current = rotated
            ? { x: e.clientY - rect.top, y: rect.right - e.clientX }
            : { x: e.clientX - rect.left, y: e.clientY - rect.top };
          e.currentTarget.setPointerCapture(e.pointerId);
        }}
        onPointerMove={e => {
          if (!drag.current || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
          const bar = e.currentTarget;
          const parent = bar.parentElement!;
          const area = parent.getBoundingClientRect();
          const percent = (distance: number, room: number) => room > 0 ? Math.max(0, Math.min(100, 100 * distance / room)) : 50;
          setPosition({
            x: percent((rotated ? e.clientY - area.top : e.clientX - area.left) - drag.current.x, parent.clientWidth - bar.offsetWidth),
            y: percent((rotated ? area.right - e.clientX : e.clientY - area.top) - drag.current.y, parent.clientHeight - bar.offsetHeight),
          });
        }}
        onLostPointerCapture={() => { drag.current = null; }}>
        <div className="player-glass player-transport" {...glassHighlight}>
          <button className="player-control primary-play" data-paused={paused || undefined} aria-label={paused ? "播放" : "暂停"} title={paused ? "播放 Space" : "暂停 Space"} onClick={onToggle}>
            {paused ? <IPlayF size={21} /> : <IPauseF size={18} />}
          </button>
          {onNext && (
            <button className="player-control" aria-label={nextTitle} title={nextTitle} disabled={nextDisabled} onClick={onNext}>
              <INext size={16} />
            </button>
          )}
        </div>
        <div className="player-glass player-timeline" {...glassHighlight}>
          <div className="player-timecode" title="拖动播放栏，双击复位">
            <span>{clock(seek.time)}</span><span>{clock(duration)}</span>
          </div>
          <div className={`desktop-seek ${seekEnabled ? "is-seekable" : ""}`}>
            <div className="desktop-seek-track">
              <span className="desktop-seek-buffer" style={{ width: `${Math.min(1, buffered) * 100}%` }} />
              <span className="desktop-seek-played" style={{ width: `${pct}%` }} />
            </div>
            <input aria-label="播放进度" type="range" {...seek.inputProps} />
          </div>
        </div>
        <div className="player-glass player-tools" {...glassHighlight}>
          <div className="player-volume">
            <button className="player-control" aria-label={muted ? "开启声音" : "静音"} title="静音 M" onClick={onMute}>
              {muted || volume === 0 ? <IVolMute size={20} /> : <IVol size={20} />}
            </button>
            {!isMobile && <div className="player-volume-slider">
              <input aria-label="音量" type="range" min={0} max={1} step={0.01} value={muted ? 0 : volume}
                style={{ "--fill": `${(muted ? 0 : volume) * 100}%` } as React.CSSProperties}
                onChange={(e) => onVolume(Number(e.target.value))} />
            </div>}
          </div>
          <div className="player-more" ref={moreRef}>
            <button className="player-control" aria-label="更多播放选项" title="更多播放选项" aria-expanded={moreOpen}
              onClick={() => setMoreOpen(v => !v)}><IMore size={23} /></button>
            {moreOpen && (
              <div className="player-more-menu" onClick={e => {
                if ((e.target as Element).closest("button")) setMoreOpen(false);
              }}>
                <div className="player-menu-title">播放速度</div>
                <div className="player-rates" role="group" aria-label="倍速">
                  {[0.5, 0.75, 1, 1.25, 1.5, 2].map(v => (
                    <button key={v} aria-pressed={rate === v} onClick={() => onRate(v)}>{v}×</button>
                  ))}
                </div>
                {onFloat && <button onClick={onFloat}><IFloat size={18} />悬浮小窗</button>}
                <button onClick={onPip}><IPip size={18} />画中画</button>
                {!fullscreen && onTheater && (
                  <button aria-pressed={theater} title="影院模式 T" onClick={onTheater}><ITheater size={18} />影院模式</button>
                )}
                <button onClick={onLock}><ILockF size={18} />锁定播放控制</button>
              </div>
            )}
          </div>
          <button className="player-control" aria-label={fullscreen ? "退出全屏" : "全屏"} title={fullscreen ? "退出全屏 Esc" : "全屏 F"} onClick={onFullscreen}>
            {fullscreen ? <ICompress size={19} /> : <IExpand size={19} />}
          </button>
          <button className="player-control player-hide" aria-label="隐藏播放栏" title={isMobile ? "隐藏播放栏" : "隐藏播放栏 H"} onClick={() => onHiddenChange(true)}>
            <IEyeOff size={18} />
          </button>
        </div>
      </div>
    </div>
  );
}
