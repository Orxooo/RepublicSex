import { useState } from "react";
import { api, isMobile } from "../api";
import { useStore } from "../store";
import { Modal, Sheet } from "./ui";
import { IClose, Logo } from "../icons";

export default function LoginModal() {
  const { loginOpen, setLoginOpen, setUser, toast } = useStore();
  const [mode, setMode] = useState<"login" | "register">("login");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [email, setEmail] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const submit = async () => {
    if (busy) return;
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
      <button type="submit" disabled={busy} className="lib-action mt-5 w-full">
        {busy ? "处理中…" : mode === "login" ? "登录" : "注册并登录"}
      </button>
      <p className="text-xs text-mut mt-4 leading-relaxed">
        登录和注册使用黄果短剧官网账号，请先选择固定线路。
      </p>
    </form>
  );

  return isMobile
    ? <Sheet open={loginOpen} onClose={() => setLoginOpen(false)}>{body}</Sheet>
    : <Modal open={loginOpen} onClose={() => setLoginOpen(false)} width={400}>{body}</Modal>;
}
