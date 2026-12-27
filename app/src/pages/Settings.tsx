import phosphorLicense from "../licenses/phosphor-icons.txt?raw";
import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, APP_VERSION, hostOf, isIos, isMobile, logLine, type UpdateInfo } from "../api";
import { useStore } from "../store";
import { Modal, Toggle } from "../components/ui";
import LinePicker from "../components/LinePicker";
import { copyPlaybackLog, initPlaybackLog, setPlaybackLog, usePlaybackLog } from "../playbackDiagnostics";
import { IBack, IBoltF, IBroom, IChevR, IHeart, IInfo, ILink, ILockF, IMoon, IRefresh, ISun, IVolMute, Logo } from "../icons";
import "../library.css";

const versionLabel = __APP_BUILD__ ? `${APP_VERSION} (Build ${__APP_BUILD__})` : APP_VERSION;

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="lib-setting-section">
      <h2>{title}</h2>
      <div>{children}</div>
    </section>
  );
}

export default function Settings({ onBack }: { onBack: () => void; wide: boolean }) {
  const { theme, setTheme, favs, history, muteOnStartup, setMuteOnStartup, strictSecurity, strictSecurityReady, securityPending, cliRelaxed, setStrictSecurity, toast } = useStore();
  const [about, setAbout] = useState(false);
  const [clearOpen, setClearOpen] = useState(false);
  const [clearing, setClearing] = useState(false);
  const [lineOpen, setLineOpen] = useState(false);
  const [lineBase, setLineBase] = useState("");
  const [checking, setChecking] = useState(false);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const playbackLog = usePlaybackLog();
  const [copyingLog, setCopyingLog] = useState(false);

  const readLine = () => {
    api.lineState().then((s) => setLineBase(s.base)).catch(() => {});
  };
  useEffect(readLine, []);
  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    listen<{ base: string }>("line-changed", ({ payload }) => setLineBase(payload.base)).then((unlisten) => {
      if (disposed) unlisten(); else stop = unlisten;
    }).catch(() => {});
    return () => { disposed = true; stop?.(); };
  }, []);
  useEffect(() => { void initPlaybackLog(); }, []);

  const checkUpdate = async () => {
    setChecking(true);
    try {
      const info = await api.checkUpdate();
      if (info.has_update) setUpdate(info);
      else toast(`已是最新版本 v${info.current}`, "ok");
    } catch (e) {
      toast((e as Error).message || "检查更新失败", "info");
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="absolute inset-0 bg-bg">
      <div className="lib-library scroll-y">
        <div className="lib-library-inner">
          <header className="lib-section-head">
            <button aria-label="返回" onClick={onBack} className="lib-icon-btn"><IBack size={20} /></button>
            <h1>设置</h1>
          </header>
          <div className="lib-preferences">
            <div>
              <Section title="外观与播放">
                <div className="flex items-center gap-3 px-3.5 py-3">
                  <span className="lib-setting-symbol">{theme === "dark" ? <IMoon size={16} /> : <ISun size={16} />}</span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">深色外观</div>
                    <div className="text-xs text-mut">切换深色或浅色界面</div>
                  </div>
                  <Toggle on={theme === "dark"} onChange={(on) => setTheme(on ? "dark" : "light")} label="深色外观" />
                </div>

                <div className="flex items-center gap-3 px-3.5 py-3">
                  <span className="lib-setting-symbol"><IVolMute size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">启动时静音</div>
                    <div className="text-xs text-mut">关闭后，下次启动会沿用上次的声音设置。</div>
                  </div>
                  <Toggle on={muteOnStartup} onChange={setMuteOnStartup} label="启动时静音" />
                </div>
              </Section>

              <Section title="本地数据">
                <div className="flex items-center gap-3 px-3.5 py-3">
                  <span className="lib-setting-symbol"><IHeart size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">我的片库</div>
                    <div className="text-xs text-mut">{favs.length} 部收藏 · {history.length} 条观看记录</div>
                  </div>
                </div>
                <button onClick={() => setClearOpen(true)} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable">
                  <span className="lib-setting-symbol"><IBroom size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">清理缓存</div>
                    <div className="text-xs text-mut">清理首页推荐、封面和播放缓存，保留观看记录</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
              </Section>

              <Section title="应用">
                <button onClick={checkUpdate} disabled={checking} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable disabled:opacity-60">
                  <span className="lib-setting-symbol"><IRefresh size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">检查更新</div>
                    <div className="text-xs text-mut">{checking ? "检查中…" : `当前版本 ${versionLabel}`}</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
                <button onClick={() => setAbout(true)} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable">
                  <span className="lib-setting-symbol"><IInfo size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">关于 RepublicSex</div>
                    <div className="text-xs text-mut">版本下载、项目地址与许可</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
              </Section>
            </div>
            <div>
              <Section title="网络">
                <button onClick={() => setLineOpen(true)} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable">
                  <span className="lib-setting-symbol"><IBoltF size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">线路</div>
                    <div className="text-xs text-mut truncate">{lineBase ? hostOf(lineBase) : "固定线路 1（默认）"}</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
                <div className="flex items-center gap-3 px-3.5 py-3">
                  <span className="lib-setting-symbol"><ILockF size={15} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">严格安全模式</div>
                    <div className="text-xs text-mut">
                      {cliRelaxed
                        ? "已通过 --no-strict 启动，可以手动重新开启。"
                        : "过滤不安全的网页内容，限制对内网地址的访问。"}
                    </div>
                  </div>
                  <Toggle
                    on={strictSecurity}
                    disabled={!strictSecurityReady || securityPending}
                    onChange={(on) => {
                      void setStrictSecurity(on).then(() => {
                        toast(on ? "已开启严格安全模式" : "已切换为兼容模式", "info");
                      }).catch(() => toast("安全设置保存失败，已保持原模式", "info"));
                    }}
                    label="严格安全模式"
                  />
                </div>
                {/* 打不开时先点这里：把 DNS / 代理 / HTTP 结果复制给维护者 */}
                <button onClick={async () => {
                  try {
                    const text = JSON.stringify(await api.netDiag(), null, 2);
                    logLine(`[net_diag] ${text}`);
                    await navigator.clipboard?.writeText(text);
                    toast("网络诊断结果已复制", "ok");
                  } catch (e) {
                    toast((e as Error).message || "诊断失败", "info");
                  }
                }} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable">
                  <span className="lib-setting-symbol"><ILink size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">网络诊断</div>
                    <div className="text-xs text-mut">检查 DNS、系统代理和官网连接并复制结果</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
              </Section>

              <Section title="播放诊断">
                <div className="flex items-center gap-3 px-3.5 py-3">
                  <span className="lib-setting-symbol"><IInfo size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">播放诊断日志</div>
                    <div className="text-xs text-mut">记录本机的播放、定位和缓冲情况。关闭后保留已有日志。</div>
                    {playbackLog.error && <div role="alert" className="text-[10.5px] text-danger">{playbackLog.error}</div>}
                  </div>
                  <Toggle label="播放诊断日志" on={playbackLog.enabled} disabled={!playbackLog.ready || playbackLog.pending}
                    onChange={(on) => { void setPlaybackLog(on).then(() => toast(on ? "已开启播放诊断" : "已关闭播放诊断，已有日志保留", "ok")).catch(() => toast("日志设置保存失败，请重试", "info")); }} />
                </div>
                <button disabled={!playbackLog.ready || playbackLog.pending || copyingLog} onClick={async () => {
                  setCopyingLog(true);
                  try { await copyPlaybackLog(); toast("播放诊断日志已复制", "ok"); }
                  catch (e) { toast((e as Error).message || "复制日志失败", "info"); }
                  finally { setCopyingLog(false); }
                }} className="w-full flex items-center gap-3 px-3.5 py-3 text-left pressable disabled:opacity-60">
                  <span className="lib-setting-symbol"><ILink size={16} /></span>
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-on">{copyingLog ? "正在复制…" : "复制播放诊断日志"}</div>
                    <div className="text-xs text-mut break-all">{playbackLog.path || "日志仅保存在本机"}</div>
                  </div>
                  <IChevR size={15} className="text-mut" />
                </button>
              </Section>
            </div>
          </div>
        </div>
      </div>

      <LinePicker open={lineOpen} onClose={() => { setLineOpen(false); readLine(); }} />

      <Modal open={about} onClose={() => setAbout(false)} width={392}>
        <div className="lib-about scroll-y">
          <div className="flex items-center gap-3">
            <Logo size={56} />
            <div>
              <h2 className="text-xl font-bold">RepublicSex</h2>
              <p className="text-sm text-mut">版本 {versionLabel}</p>
            </div>
          </div>
          <p className="mt-5 text-sm text-on leading-relaxed">{isMobile
            ? `适用于 ${isIos ? "iOS" : "Android"} 的第三方 HG 播放器。上下滑动切换影片，轻触左下角播放或暂停，在「更多播放选项」中选择倍速。轻触画面可隐藏或恢复控制栏。`
            : "适用于 macOS 和 Windows x64 的第三方 HG 播放器，支持悬浮小窗、三段式播放栏和本地续播。"}基于 HGhub 开发，仅限非商业用途。</p>
          <div className="mt-3 divide-y divide-s4">
            {[
              ["版本下载与更新说明", "https://github.com/Orxooo/RepublicSex/releases/latest"],
              ["项目地址", "https://github.com/Orxooo/RepublicSex"],
              ["内容来源", "https://huangguoai.com"],
              ["PolyForm Noncommercial 1.0.0", "https://polyformproject.org/licenses/noncommercial/1.0.0"],
            ].map(([label, url]) => (
              <button key={url} className="lib-about-link" onClick={async () => {
                try { await navigator.clipboard.writeText(url); toast("地址已复制", "ok"); }
                catch { toast("复制失败", "info"); }
              }}>
                <span className="min-w-0">
                  <strong>{label}</strong>
                  <span className="block break-all text-xs text-mut">{url.replace("https://", "")}</span>
                </span>
                <span className="text-primary shrink-0">复制</span>
              </button>
            ))}
          </div>
          <p className="text-xs text-mut leading-relaxed select-text break-words mt-3">
            Required Notice: Copyright (c) 2026 Orxooo (https://github.com/Orxooo/RepublicSex) — Original contributions to RepublicSex
          </p>
          <p className="text-xs text-mut leading-relaxed select-text break-words mt-2">
            Required Notice: Copyright (c) 2026 HGhub contributors (https://github.com/Minireel/HGhub)
          </p>
          <details className="mt-3 text-xs text-mut">
            <summary className="cursor-pointer">Phosphor Icons · MIT</summary>
            <p className="mt-2 whitespace-pre-wrap select-text">{phosphorLicense}</p>
          </details>
          <button onClick={() => setAbout(false)} className="lib-action w-full mt-5">关闭</button>
        </div>
      </Modal>

      <Modal open={clearOpen} onClose={() => setClearOpen(false)} width={330}>
        <div className="p-5">
          <div className="text-[14.5px] font-bold text-on">清理缓存</div>
          <p className="text-[12px] text-mut leading-relaxed mt-2">
            将清除首页推荐、封面和播放缓存。收藏、观看记录、搜索历史与登录状态都会保留。
          </p>
          <div className="flex gap-2 mt-5">
            <button onClick={() => setClearOpen(false)} className="flex-1 h-9 rounded-(--r-ctl) bg-s3 text-[14px] text-on/80 pressable">取消</button>
            <button disabled={clearing} onClick={async () => {
              setClearing(true);
              try {
                await api.clearCache();
                setClearOpen(false);
                toast("缓存已清理", "ok");
              } catch {
                toast("缓存清理失败，请重试", "info");
              } finally {
                setClearing(false);
              }
            }} className="flex-1 h-9 rounded-(--r-ctl) bg-primary text-[12.5px] font-semibold text-on-primary pressable disabled:opacity-60">
              {clearing ? "清理中…" : "确定清理"}
            </button>
          </div>
        </div>
      </Modal>

      <Modal open={!!update?.has_update} onClose={() => setUpdate(null)} width={392}>
        <div className="p-5">
          <div className="text-[15px] font-bold text-on">发现新版本</div>
          <p className="text-[11.5px] text-mut mt-1.5">
            v{update?.current} → <b className="text-on">v{update?.latest}</b>
            {update?.published_at ? ` · ${update.published_at.slice(0, 10)}` : ""}
          </p>
          {!!update?.notes && (
            <div className="mt-3 max-h-[180px] scroll-y rounded-(--r-sm) bg-s2 p-3 text-[11px] text-mut whitespace-pre-wrap leading-relaxed">{update.notes}</div>
          )}
          <div className="flex gap-2 mt-4">
            <button onClick={() => setUpdate(null)} className="flex-1 h-9 rounded-(--r-ctl) bg-s3 text-[14px] text-on/80 pressable">稍后</button>
            <button onClick={() => {
              if (!update) return;
              api.openUrl(update.url).catch(() => {
                navigator.clipboard?.writeText(update.url).then(() => toast("下载地址已复制", "ok")).catch(() => {});
              });
            }} className="flex-1 h-9 rounded-(--r-ctl) bg-primary text-[12.5px] font-semibold text-on-primary pressable">前往下载</button>
          </div>
          <div className="text-[10px] text-dim mt-2.5 break-all">{update?.url}</div>
        </div>
      </Modal>
    </div>
  );
}
