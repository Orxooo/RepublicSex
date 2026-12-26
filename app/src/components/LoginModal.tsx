import { useEffect, useState } from "react";
import { api, hostOf, isMobile, type LineState } from "../api";
import LinePicker from "./LinePicker";
import { useStore } from "../store";
import { Modal, Sheet } from "./ui";
import { IClose, Logo } from "../icons";

export default function LoginModal() {
  const { loginOpen, setLoginOpen, setUser, toast, strictSecurity } = useStore();
  const [mode, setMode] = useState<"login" | "register">("login");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [email, setEmail] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const [lines, setLines] = useState<LineState | null>(null);
  const [choosing, setChoosing] = useState(false);
  useEffect(() => {
    if (!loginOpen || choosing) return;
    let active = true;
    api.lineState().then(result => { if (active) setLines(result); })
      .catch(() => { if (active) setErr("无法读取账号线路，请重新打开登录页。"); });
    return () => { active = false; };
  }, [loginOpen, choosing]);
  const available = !!lines && (!strictSecurity || lines.fixed.some(item => item.url === lines.account_base));

  const submit = async () => {
    if (busy || !available) return;
    if (!username.trim() || !password) { setErr("请输入账号与密码"); return; }
    setBusy(true);
    setErr("");
    try {
      const res = mode === "login"
        ? await api.login(username.trim(), password)
        : await api.register(username.trim(), password, email.trim());
      setPassword("");
      if (!res.user) {
        setMode("login");
        setErr("注册成功，自动登录未完成。请使用刚才的账号登录。");
        return;
      }
      setUser(res.user);
      setLoginOpen(false);
      toast(mode === "login" ? `欢迎回来，${res.user.nickname || username}` : "注册并登录成功", "ok");
    } catch (e) {
      setErr((e as Error).message || "操作失败");
    } finally {
      setBusy(false);
    }
  };

  if (choosing) return <LinePicker open={loginOpen} onClose={() => setChoosing(false)} />;

  /* 移动端用底部抽屉，桌面端用居中弹窗 */
  const body = (
    <form className="lib-auth scroll-y" onSubmit={event => { event.preventDefault(); void submit(); }}>
      <div className="flex items-center gap-3">
        <Logo size={44} />
        <h2 className="text-xl font-bold">RepublicSex</h2>
        <button type="button" aria-label="关闭" onClick={() => setLoginOpen(false)} className="lib-icon-btn ml-auto">
          <IClose size={17} />
        </button>
      </div>
      <div className="lib-library-tabs">
        {([["login", "登录"], ["register", "注册"]] as const).map(([k, l]) => (
          <button key={k} type="button" aria-pressed={mode === k} disabled={busy}
            onClick={() => { setMode(k); setPassword(""); setErr(""); }}>{l}</button>
        ))}
      </div>
      <label>账号
        <input value={username} autoComplete="username" onChange={e => setUsername(e.target.value)} placeholder="输入黄果短剧账号" />
      </label>
      <label>密码
        <input type="password" autoComplete={mode === "login" ? "current-password" : "new-password"}
          value={password} onChange={e => setPassword(e.target.value)} placeholder="输入密码" />
      </label>
      {mode === "register" && (
        <label>邮箱（可选）
          <input type="email" autoComplete="email" value={email} onChange={e => setEmail(e.target.value)} placeholder="name@example.com" />
        </label>
      )}
      {err && <div className="text-sm text-danger mt-3" role="alert">{err}</div>}
      <button type="submit" disabled={busy || !available} className="lib-action mt-5 w-full">
        {busy ? "处理中…" : mode === "login" ? "登录" : "注册并登录"}
      </button>
      <div className="mt-3 flex items-center justify-between gap-2 text-xs text-mut">
        <span className="min-w-0 truncate">{!lines ? "正在读取账号线路…" : available
          ? `账号服务 · ${hostOf(lines.account_base)}` : "游客线路无法登录，请选择固定线路"}</span>
        <button type="button" disabled={busy} className="shrink-0 py-2 text-primary"
          onClick={() => { setPassword(""); setErr(""); setLines(null); setChoosing(true); }}>切换线路</button>
      </div>
    </form>
  );

  return isMobile
    ? <Sheet open={loginOpen} onClose={() => setLoginOpen(false)}>{body}</Sheet>
    : <Modal open={loginOpen} onClose={() => setLoginOpen(false)} width={400}>{body}</Modal>;
}
