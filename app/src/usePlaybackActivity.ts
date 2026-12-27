import { useCallback, useLayoutEffect, useRef, useSyncExternalStore, type RefObject } from "react";
import type Hls from "hls.js";
import { isAndroid, isIos, isMacos } from "./api";

const waitForCanPlay = isIos || isMacos;

function subscribeVisibility(notify: () => void) {
  if (!isAndroid) return () => {};
  document.addEventListener("visibilitychange", notify);
  return () => document.removeEventListener("visibilitychange", notify);
}

const foreground = () => !isAndroid || !document.hidden;

/** Keep asynchronous autoplay and error recovery subject to the latest page activity. */
export function usePlaybackActivity(
  videoRef: RefObject<HTMLVideoElement | null>, hlsRef: RefObject<Hls | null>,
  { active, autoPlay, src, trace }: { active: boolean; autoPlay: boolean; src: string; trace: (event: string, data?: Record<string, unknown>) => void },
) {
  const visible = useSyncExternalStore(subscribeVisibility, foreground);
  active = active && visible;
  const latest = useRef({ active, trace }); latest.current = { active, trace };
  const wanted = useRef(autoPlay);
  const mounted = useRef(true);
  const previous = useRef(active);

  const play = useCallback((source: string, automatic = false) => {
    const v = videoRef.current;
    if (!v) return;
    if (!mounted.current || !latest.current.active || (automatic && !wanted.current)) {
      latest.current.trace("play.blocked", { source, inactive: !latest.current.active, play_wanted: wanted.current });
      return;
    }
    wanted.current = true;
    const hls = hlsRef.current;
    if (hls?.levels.length && !hls.loadingEnabled) hls.startLoad(v.currentTime);
    latest.current.trace("play.request", { source });
    v.play().then(() => {
      // The page may have changed while play() was pending.
      if (!mounted.current || !latest.current.active) v.pause();
    }).catch(e => latest.current.trace("play.rejected", { source, error_name: e?.name }));
  }, []);

  // Starting while the first A/V ranges are still being appended can make
  // hls.js seek across the initial gap and freeze the WebKit playback clock.
  useLayoutEffect(() => {
    wanted.current = autoPlay;
    const v = videoRef.current;
    if (!waitForCanPlay || !autoPlay || !v) return;
    const start = () => {
      if (hlsRef.current && v.paused) play("canplay_autoplay", true);
    };
    v.addEventListener("canplay", start, { once: true });
    return () => v.removeEventListener("canplay", start);
  }, [src, autoPlay, play]);

  const pause = useCallback((source = "handle") => {
    wanted.current = false;
    latest.current.trace("pause.request", { source });
    videoRef.current?.pause();
  }, []);

  useLayoutEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    mounted.current = true;
    const hls = hlsRef.current;
    if (!active) {
      // Include pauses made through native/PiP controls, which bypass our buttons.
      if (v.readyState >= 2) wanted.current = !v.paused;
      v.pause();
      // Let an in-flight manifest finish, but stop fragment loading for hidden pages.
      if (hls?.levels.length) hls.stopLoad();
      latest.current.trace("page.suspended", { play_wanted: wanted.current });
    } else if (!previous.current) {
      if (hls?.levels.length && !hls.loadingEnabled) hls.startLoad(v.currentTime);
      if (wanted.current && (hls?.levels.length || v.readyState > 0)) play("page_active", true);
    }
    previous.current = active;
  }, [active, play]);

  useLayoutEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    const guard = () => {
      if (latest.current.active) return;
      latest.current.trace("play.blocked", { source: "media_event", inactive: true });
      v.pause();
      if (hlsRef.current?.levels.length) hlsRef.current.stopLoad();
    };
    v.addEventListener("play", guard);
    v.addEventListener("playing", guard);
    return () => { mounted.current = false; v.removeEventListener("play", guard); v.removeEventListener("playing", guard); v.pause(); };
  }, []);
  const nativeError = (video: HTMLVideoElement) => {
    if ((!isIos && !isAndroid) || hlsRef.current || !video.error) return;
    return video.error.code === MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED
      ? "当前系统无法播放此视频格式" : "视频加载失败，请重试";
  };

  return { play, pause, nativeError, waitForCanPlay, isActive: () => mounted.current && latest.current.active };
}
