//! The two fixed sites expose their account session through their own page's
//! fetch client. Keep that page separate from the Tauri UI and its permissions.
use crate::{net, network_policy};
use serde_json::{json, Value};
#[cfg(not(target_os = "android"))]
use std::{cell::RefCell, time::Duration};
use tauri::{AppHandle, Manager};
#[cfg(not(target_os = "android"))]
use tokio::sync::mpsc;
use tokio::sync::Mutex;

static ACCOUNT_REQUEST: Mutex<()> = Mutex::const_new(());
#[cfg(not(target_os = "android"))]
thread_local! {
    static CLIENT: RefCell<Option<wry::WebView>> = const { RefCell::new(None) };
}

#[cfg(not(target_os = "android"))]
const READY: &str = r#"
if (window === window.top) {
  document.addEventListener("DOMContentLoaded", () => {
    window.ipc.postMessage(window.EdgeSession ? "ready" : "unavailable");
  }, {once:true});
}
"#;

// No script containing credentials is installed as an initialization script.
// The native side evaluates this once, after checking the loaded origin.
const SUBMIT: &str = r#"
(async ({origin, method, path, body, account}, reply = message => window.ipc.postMessage(message)) => {
  if (window !== window.top || location.origin !== origin || location.pathname !== "/") return;
  try {
    if (account != null) {
      const session = window.EdgeSession;
      if (!session?.hasToken() || String(session.getUser()?.id) !== String(account)) {
        reply("expired");
        return;
      }
    }
    const response = await fetch(path, {
      method, credentials: "same-origin", redirect: "error",
      headers: {"Content-Type":"application/json", "Accept":"application/json"},
      body: body == null ? undefined : JSON.stringify(body)
    });
    const result = await response.json();
    reply(JSON.stringify({status:result.status, msg:result.msg, data:result.data}));
  } catch {
    reply("failed");
  }
})
"#;

#[cfg(any(test, not(target_os = "android")))]
fn site(url: &str, origin: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| {
        url.origin().ascii_serialization() == origin
            && url.path() == "/"
            && url.username().is_empty()
            && url.password().is_none()
    })
}

#[cfg(not(target_os = "android"))]
struct ClientGuard(AppHandle);
#[cfg(not(target_os = "android"))]
impl Drop for ClientGuard {
    fn drop(&mut self) {
        let _ = self.0.run_on_main_thread(|| {
            CLIENT.with(|slot| {
                slot.take();
            })
        });
    }
}

pub async fn submit(
    app: &AppHandle,
    origin: &str,
    method: &str,
    path: &str,
    body: Option<Value>,
    account: Option<Value>,
) -> Result<Value, String> {
    if !net::trusted_auth_origin(origin) || !path.starts_with("/api/") {
        return Err("登录或注册请使用固定线路".into());
    }
    let _lock = ACCOUNT_REQUEST.lock().await;
    if net::account_base() != origin {
        return Err("线路已变化，请重新登录".into());
    }
    let target = network_policy::parse_target(origin)?;
    network_policy::resolve_target(&target, network_policy::strict_security()).await?;
    let args = json!({ "origin":origin,"method":method,"path":path,"body":body,"account":account });
    #[cfg(target_os = "android")]
    let message = {
        let host = app.state::<tauri::plugin::PluginHandle<tauri::Wry>>();
        let result: Value = host
            .run_mobile_plugin_async("account", json!({ "request": args, "submit": SUBMIT }))
            .await
            .map_err(|error| error.to_string())?;
        result["reply"].as_str().unwrap_or_default().to_owned()
    };
    #[cfg(not(target_os = "android"))]
    let message = submit_webview(app, origin, target, args).await?;
    if net::account_base() != origin {
        return Err("线路已变化，请重新登录".into());
    }
    if message == "expired" {
        return Err("登录已过期，请重新登录".into());
    }
    let mut result: Value =
        serde_json::from_str(&message).map_err(|_| "账号服务没有返回有效结果")?;
    if result["status"].as_i64() != Some(1) {
        return Err(result["msg"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("账号请求未成功")
            .to_owned());
    }
    Ok(result["data"].take())
}

#[cfg(not(target_os = "android"))]
async fn submit_webview(
    app: &AppHandle,
    origin: &str,
    target: url::Url,
    args: Value,
) -> Result<String, String> {
    let window = app.get_webview_window("main").ok_or("主窗口不可用")?;
    let expected = origin.to_owned();
    let allowed = expected.clone();
    let (sender, mut replies) = mpsc::channel::<String>(2);
    let _guard = ClientGuard(app.clone());
    let ui_error = |_| "无法打开账号服务".to_string();
    #[cfg(target_os = "windows")]
    let data_path = app
        .path()
        .app_data_dir()
        .map_err(ui_error)?
        .join("AccountWebView");
    app.run_on_main_thread(move || {
        #[cfg(target_os = "windows")]
        let mut context = wry::WebContext::new(Some(data_path));
        #[cfg(target_os = "windows")]
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context);
        #[cfg(target_vendor = "apple")]
        let builder = {
            use wry::WebViewBuilderExtDarwin;
            wry::WebViewBuilder::new().with_data_store_identifier(*b"RepublicAccount1")
        };
        let view = builder
            .with_visible(false)
            .with_focused(false)
            .with_autoplay(false)
            .with_devtools(false)
            .with_navigation_handler(move |url| site(&url, &allowed))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_initialization_script_for_main_only(READY, true)
            .with_ipc_handler(move |msg| {
                if site(&msg.uri().to_string(), &expected) {
                    let _ = sender.try_send(msg.into_body());
                }
            })
            .with_url(target.as_str())
            .build_as_child(&window);
        if let Ok(view) = view {
            CLIENT.with(|slot| slot.replace(Some(view)));
        }
    })
    .map_err(ui_error)?;
    let ready = tokio::select! {
        result = tokio::time::timeout(Duration::from_secs(18), replies.recv()) => result,
        true = async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            net::account_certificate_rejected(origin).await
        } => return Err("当前网络无法验证黄果官网的 HTTPS 证书，请更换网络或检查代理后再试。".into()),
    };
    if !matches!(ready, Ok(Some(ref message)) if message == "ready") {
        return Err("账号服务未就绪，请检查网络或切换固定线路".into());
    }
    if net::account_base() != origin {
        return Err("线路已变化，请重新登录".into());
    }
    let expected = origin.to_owned();
    let (sent, started) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let valid = CLIENT.with(|slot| {
            slot.borrow().as_ref().is_some_and(|view| {
                net::account_base() == expected
                    && view.url().is_ok_and(|url| site(&url, &expected))
                    && view.evaluate_script(&format!("{SUBMIT}({args})")).is_ok()
            })
        });
        let _ = sent.send(valid);
    })
    .map_err(ui_error)?;
    if started.await != Ok(true) {
        return Err("账号页面已变化，请重新登录".into());
    }
    let message = tokio::time::timeout(Duration::from_secs(20), replies.recv())
        .await
        .ok()
        .flatten()
        .ok_or("账号请求超时，请先尝试登录")?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    #[test]
    fn account_page_stays_on_its_selected_https_origin() {
        let base = crate::net::DEFAULT_BASE;
        assert!(super::site(&format!("{base}/"), base));
        for url in [
            "https://huangguoai.ai/",
            "https://huangguoai.com.evil.example/",
            "http://huangguoai.com/",
            "https://huangguoai.com/redirect",
            "about:blank",
        ] {
            assert!(!super::site(url, base));
        }
    }
}
