import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, hostOf, isMobile, type LineItem, type LineProbe, type LineState } from "../api";
import { useStore } from "../store";
import { Modal, Sheet } from "./ui";
import { ICheck, IClose, IRefresh, IBoltF } from "../icons";

type ProbeMap = Record<string, LineProbe>;

/* 单条线路：左侧点一下即切换，右侧单独检测 */
function Row({ item, current, probe, busy, disabled, onPick, onProbe }: {
  item: LineItem; current: boolean; probe?: LineProbe; busy: boolean; disabled: boolean;
  onPick: (url: string) => void; onProbe: (url: string) => void;
}) {
  return (
    <div className={`flex items-center gap-2 px-3.5 py-3 ${current ? "bg-primary/10" : ""}`}>
      <button onClick={() => onPick(item.url)} disabled={disabled} className="flex-1 min-w-0 text-left pressable disabled:opacity-60">
        <div className="flex items-center gap-1.5 text-sm text-on">
          <span className="truncate">{item.name || item.host || hostOf(item.url)}</span>
          {current && <ICheck size={13} className="text-mint shrink-0" />}
        </div>
        <div className="text-xs text-mut truncate mt-0.5">{item.url}</div>
      </button>
      <span
        title={probe ? (probe.error || (probe.status ? `HTTP ${probe.status}` : "")) : ""}
        className={`text-xs tabular-nums shrink-0 ${probe ? (probe.ok ? "text-mint" : "text-danger") : "text-dim"}`}>
        {busy ? "…" : probe ? (probe.ok ? `${probe.ms}ms` : probe.status ? `HTTP ${probe.status}` : "失败") : "—"}
      </span>
      <button onClick={() => onProbe(item.url)} disabled={busy || disabled}
        className="shrink-0 h-8 px-2.5 rounded-[9px] bg-s4 text-[11px] text-on/80 pressable disabled:opacity-50">检测</button>
    </div>
  );
}

/* 线路选择：桌面居中弹窗，移动端底部抽屉 */
export default function LinePicker({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { toast, setUser } = useStore();
  const [state, setState] = useState<LineState | null>(null);
  const [mirrors, setMirrors] = useState<LineItem[] | null>(null);
  const [mirrorErr, setMirrorErr] = useState("");
  const [loadingMirrors, setLoadingMirrors] = useState(false);
  const [probes, setProbes] = useState<ProbeMap>({});
  const [probing, setProbing] = useState("");
  const [switching, setSwitching] = useState("");
  const [customUrl, setCustomUrl] = useState("");

  const readState = () => {
    api.lineState().then(setState).catch((e) => toast((e as Error).message || "读取线路失败", "info"));
  };

  const readMirrors = async () => {
    setLoadingMirrors(true);
    setMirrorErr("");
    try {
      const res = await api.lineMirrors();
      setMirrors(res?.items || []);
    } catch (e) {
      setMirrors([]);
      setMirrorErr((e as Error).message || "镜像线路获取失败");
    } finally {
      setLoadingMirrors(false);
    }
  };

  /* 首次打开面板时加载可选线路，之后可手动刷新。 */
  useEffect(() => {
    if (!open) return;
    readState();
    if (mirrors === null) void readMirrors();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    if (!open) return;
    let disposed = false;
    let stop: (() => void) | undefined;
    listen("line-changed", readState).then((unlisten) => {
      if (disposed) unlisten(); else stop = unlisten;
    }).catch(() => {});
    return () => { disposed = true; stop?.(); };
  }, [open]);

  const probe = async (list: LineItem[], key: string) => {
    if (!list.length) return;
    setProbing(key);
    try {
      const res = await api.lineProbe(list.map((x) => x.url));
      setProbes((p) => {
        const next = { ...p };
        for (const r of res) next[r.url] = r;
        return next;
      });
    } catch (e) {
      toast((e as Error).message || "检测失败", "info");
    } finally {
      setProbing("");
    }
  };

  const pick = async (url: string) => {
    if (switching || (state?.base === url && state.account_base === url)) return;
    setSwitching(url);
    try {
      const next = await api.lineSet(url);
      const changedAccount = next !== state?.account_base;
      if (changedAccount) setUser(null);
      setState((s) => (s ? { ...s, base: next, account_base: next } : s));
      toast(`线路已切换到 ${hostOf(next)}${changedAccount ? "，跨站点需重新登录" : ""}`, "ok");
    } catch (e) {
      toast((e as Error).message || "切换失败", "info");
    } finally {
      setSwitching("");
    }
  };

  const fixed = state?.fixed || [];
  const fallback = state?.fallback || [];
  const busyAll = !!probing || !!switching;

  const body = (
    <div className="lib-lines flex flex-col min-h-0" style={{ maxHeight: isMobile ? "74vh" : "min(72vh, 620px)" }}>
      <div className="shrink-0 flex items-center gap-2 px-5 pt-5 pb-4">
        <span className="lib-setting-symbol"><IBoltF size={18} /></span>
        <div className="flex-1 min-w-0">
          <div className="text-xl font-bold text-on leading-tight">播放线路</div>
          <div className="text-xs text-mut mt-0.5 truncate">当前播放 · {state ? hostOf(state.base) : "读取中…"}</div>
          {state && state.account_base !== state.base &&
            <div className="text-xs text-mut mt-0.5 truncate">手动选择 · {hostOf(state.account_base)}</div>}
        </div>
        <button onClick={onClose} aria-label="关闭" className="lib-icon-btn"><IClose size={16} /></button>
      </div>

      <div className="flex-1 scroll-y px-5 pb-5">
        <div className="flex items-center gap-2 px-1 mt-1 mb-1.5">
          <span className="text-[13px] font-semibold text-on">固定线路</span>
          <span className="text-[11px] text-dim">支持登录</span>
          <button onClick={() => probe(fixed, "fixed")} disabled={busyAll || !fixed.length}
            className="ml-auto text-xs text-primary pressable disabled:opacity-50">
            {probing === "fixed" ? "检测中…" : "全部检测"}
          </button>
        </div>
        <div className="rounded-[16px] bg-s2 divide-y divide-s3 overflow-hidden">
          {fixed.map((it) => (
            <Row key={it.url} item={it} current={state?.base === it.url} probe={probes[it.url]}
              busy={probing === it.url} disabled={busyAll} onPick={pick} onProbe={(u) => probe([{ url: u }], u)} />
          ))}
          {!fixed.length && <div className="px-3.5 py-3 text-[11px] text-mut">读取中…</div>}
        </div>

        <div className="flex items-center gap-2 px-1 mt-4 mb-1.5">
          <span className="text-[13px] font-semibold text-on">备用线路</span>
          <span className="text-[11px] text-dim">仅游客</span>
          <button onClick={() => probe(fallback, "fallback")} disabled={busyAll || !fallback.length}
            className="ml-auto text-xs text-primary pressable disabled:opacity-50">
            {probing === "fallback" ? "检测中…" : "全部检测"}
          </button>
        </div>
        <div className="rounded-[16px] bg-s2 divide-y divide-s3 overflow-hidden">
          {fallback.map((it) => (
            <Row key={it.url} item={it} current={state?.base === it.url} probe={probes[it.url]}
              busy={probing === it.url} disabled={busyAll} onPick={pick} onProbe={(u) => probe([{ url: u }], u)} />
          ))}
        </div>

        <div className="flex items-center gap-2 px-1 mt-4 mb-1.5">
          <span className="text-[13px] font-semibold text-on">自定义线路</span>
          <span className="text-[11px] text-dim">仅游客</span>
        </div>
        <div className="flex gap-2 rounded-[16px] bg-s2 p-2">
          <input aria-label="自定义线路地址" type="url" value={customUrl}
            onChange={(event) => setCustomUrl(event.target.value)}
            onKeyDown={(event) => { if (event.key === "Enter" && customUrl.trim() && !busyAll) void pick(customUrl.trim()); }}
            placeholder="https://example.com" className="flex-1 min-w-0 h-9 rounded-[9px] bg-s4 px-2.5 text-[11px] text-on outline-none focus:ring-2 focus:ring-[var(--p-primary)]" />
          <button onClick={() => void pick(customUrl.trim())} disabled={busyAll || !customUrl.trim()}
            className="shrink-0 h-9 px-3 rounded-[9px] bg-s4 text-[11px] text-on pressable disabled:opacity-50">使用</button>
        </div>

        <div className="flex items-center gap-2 px-1 mt-4 mb-1.5">
          <span className="text-[13px] font-semibold text-on">镜像线路</span>
          <span className="text-[11px] text-dim">仅游客</span>
          <button onClick={() => { void readMirrors(); }} disabled={loadingMirrors}
            className="ml-auto inline-flex items-center gap-1 text-xs text-primary pressable disabled:opacity-50">
            <IRefresh size={12} />{loadingMirrors ? "获取中…" : "刷新"}
          </button>
        </div>
        <div className="rounded-[16px] bg-s2 divide-y divide-s3 overflow-hidden">
          {loadingMirrors && <div className="flex justify-center py-6"><div className="w-6 h-6 spinner" /></div>}
          {!loadingMirrors && mirrorErr && (
            <div className="px-3.5 py-3">
              <div className="text-[11.5px] text-danger">镜像线路获取失败</div>
              <div className="text-xs text-mut mt-1 break-all">{mirrorErr}</div>
            </div>
          )}
          {!loadingMirrors && !mirrorErr && mirrors?.length === 0 && (
            <div className="px-3.5 py-3 text-[11px] text-mut">地址发布页里没有可用的镜像地址</div>
          )}
          {!loadingMirrors && (mirrors || []).map((it) => (
            <Row key={it.url} item={it} current={state?.base === it.url} probe={probes[it.url]}
              busy={probing === it.url} disabled={busyAll} onPick={pick} onProbe={(u) => probe([{ url: u }], u)} />
          ))}
        </div>
        {!loadingMirrors && !!mirrors?.length && (
          <div className="flex justify-end px-1 mt-2">
            <button onClick={() => probe(mirrors, "mirrors")} disabled={busyAll}
              className="text-xs text-primary pressable disabled:opacity-50">
              {probing === "mirrors" ? "检测中…" : `全部检测（${mirrors.length}）`}
            </button>
          </div>
        )}

        <div className="text-[11px] text-dim leading-relaxed px-1 mt-4">
          自动切换播放线路时，账号仍使用原来的固定站点。手动更换站点需要重新登录。
        </div>
      </div>
    </div>
  );

  return isMobile
    ? <Sheet open={open} onClose={onClose}>{body}</Sheet>
    : <Modal open={open} onClose={onClose} width={500}>{body}</Modal>;
}
