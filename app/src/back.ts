import { useLayoutEffect, useRef } from "react";
import { isAndroid } from "./api";

// 只登记打开的弹层。回调更新时保留打开顺序，避免下层重绘抢走返回键。
const overlays = new Set<() => void>();

export function useAndroidBack(open: boolean, close: () => void) {
  const latest = useRef(close);
  latest.current = close;
  useLayoutEffect(() => {
    if (!isAndroid || !open) return;
    const dismiss = () => latest.current();
    overlays.add(dismiss);
    return () => { overlays.delete(dismiss); };
  }, [open]);
}

/** 全局返回拦截：面板等临时层优先消费，未消费则走导航栈。 */
type Handler = () => boolean;

let handler: Handler | null = null;

export function setBackHandler(h: Handler | null) {
  handler = h;
}

/** 返回 true 表示已被消费（不再退栈） */
export function runBack(): boolean {
  const dismiss = Array.from(overlays).pop();
  if (dismiss) { dismiss(); return true; }
  try {
    return handler ? handler() : false;
  } catch {
    return false;
  }
}