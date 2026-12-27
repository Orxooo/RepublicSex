//! 业务命令：登录 / 列表 / 详情 / 播放 / 互动。

use crate::failover::Recovery;
use crate::home_cache::{HomeCache, PAGE_SIZE};
use crate::net::{account_base, base, edge};
use crate::session::SessionStore;
use serde_json::{json, Value};
use std::sync::{Mutex, RwLock};
use std::time::Duration;
use tauri::{Emitter, State};
use tauri_plugin_opener::OpenerExt;

pub struct Api {
    pub session: SessionStore,
    home: Mutex<HomeCache>,
    failover_lock: tokio::sync::Mutex<()>,
    app: RwLock<Option<tauri::AppHandle>>,
}

enum ReadRequest<'a> {
    Edge(&'a str),
    Playback { id: i64, ep: u32 },
}

fn usable_feed(data: &Value) -> bool {
    data["items"].as_array().is_some_and(|items| {
        !items.is_empty() && items.iter().all(|item| item["id"].as_i64().is_some_and(|id| id > 0))
    })
}

impl Api {
    pub fn new() -> Self {
        Self {
            session: SessionStore::new(),
            home: Mutex::default(),
            failover_lock: tokio::sync::Mutex::new(()),
            app: RwLock::new(None),
        }
    }

    pub fn bind_app(&self, app: tauri::AppHandle) {
        use tauri::Manager;
        if let (Ok(dir), Ok(mut cache)) = (app.path().app_cache_dir(), self.home.lock()) {
            cache.bind(dir);
        }
        if let Ok(mut handle) = self.app.write() {
            *handle = Some(app);
        }
    }

    fn clear_home(&self) {
        if let Ok(mut cache) = self.home.lock() {
            cache.clear();
        }
    }

    fn public_home(&self, origin: &str) -> bool {
        (origin == crate::net::DEFAULT_BASE || crate::net::automatic_guest(origin))
            && self.session.current.lock().is_ok_and(|session| session.token.is_empty())
            && crate::network_policy::strict_security()
    }

    async fn get(&self, path: &str) -> Result<Value, String> {
        self.read(ReadRequest::Edge(path)).await
    }

    async fn read_on(&self, origin: &str, request: &ReadRequest<'_>, quick: bool) -> Result<Value, String> {
        let token = self.session.token(origin);
        let address = matches!(request, ReadRequest::Playback { .. });
        let limit = if address && token.is_none()
            && (crate::failover::guest_with_backup(origin) || crate::net::automatic_guest(origin))
        {
            // A mirror may serve the feed but hang on the playback endpoint.
            // Bound each attempt without issuing concurrent playback POSTs.
            Duration::from_secs(5)
        } else if quick {
            Duration::from_secs(8)
        } else {
            Duration::from_secs(20)
        };

        let started = std::time::Instant::now();
        let result = tokio::time::timeout(limit, async {
            match request {
                ReadRequest::Edge(path) if quick => {
                    crate::net::edge_once(origin, "GET", path, None, token.as_deref()).await
                }
                ReadRequest::Edge(path) => edge(origin, "GET", path, None, token.as_deref()).await,
                ReadRequest::Playback { id, ep } => {
                    crate::playback::episode(origin, *id, *ep, token.as_deref()).await
                }
            }
        }).await.unwrap_or_else(|_| Err("请求超时".into()));
        if address {
            crate::playback_log::record("playback.address", || json!({
                "elapsed_ms": started.elapsed().as_millis(),
                "ok": result.is_ok(),
                "error_kind": result.as_ref().err().map(|e| crate::playback_log::error_kind(e)),
            }));
        }
        result
    }

    async fn read(&self, request: ReadRequest<'_>) -> Result<Value, String> {
        let origin = base();
        let guest = self.session.token(&origin).is_none();
        let automatic = guest && matches!(&request, ReadRequest::Playback { .. })
            && crate::net::automatic_guest(&origin);
        let mode = match &request {
            ReadRequest::Edge(path) if guest && path.starts_with("/api/videos?page=1&") => {
                Recovery::GuestFeed(Duration::from_millis(750))
            }
            _ if automatic => Recovery::AutomaticPlayback,
            _ => Recovery::Ordered,
        };
        let error = match self.read_on(&origin, &request, false).await {
            Ok(value) => return Ok(value),
            Err(error) if mode.eligible(&error) => error,
            Err(error) => return Err(error),
        };

        let _guard = self.failover_lock.lock().await;
        let current = base();
        if current != origin {
            return self.read_on(&current, &request, false).await;
        }

        let operation = &request;
        // The feed already uses the health endpoint. Avoid a second TLS handshake
        // there when the first one rejected the server certificate.
        let feed_tls_failure = matches!(operation, ReadRequest::Edge(path) if path.starts_with("/api/videos?"))
            && crate::net::invalid_certificate(&error);
        let guest_address_timeout = guest && matches!(operation, ReadRequest::Playback { .. })
            && (automatic || crate::failover::guest_with_backup(&origin))
            && error == "请求超时";
        let (next, value) = crate::failover::recover(
            &origin,
            error,
            mode,
            |candidate| async move {
                if feed_tls_failure || guest_address_timeout {
                    return false;
                }
                match tokio::time::timeout(
                    Duration::from_secs(8),
                    crate::net::edge_once(&candidate, "GET", "/api/videos?page=1&size=1", None, None),
                ).await {
                    Ok(Ok(_)) => true,
                    Ok(Err(error)) => !crate::failover::line_failure(&error),
                    Err(_) => false,
                }
            },
            |candidate| async move {
                if let (Recovery::GuestFeed(_), ReadRequest::Edge(path)) = (mode, operation) {
                    let read = crate::net::edge_once(&candidate, "GET", path, None, None);
                    let feed = tokio::time::timeout(Duration::from_secs(8), read)
                        .await.map_err(|_| "请求超时")??;
                    if !usable_feed(&feed) {
                        return Err("备用线路没有返回可播放的片单".into());
                    }
                    return Ok(feed);
                }
                self.read_on(&candidate, operation, true).await
            },
        ).await?;

        if !crate::net::set_automatic_base(&origin, &next) {
            return self.read_on(&base(), &request, false).await;
        }
        if let Some(app) = self.app.read().ok().and_then(|handle| handle.clone()) {
            let _ = app.emit("line-changed", json!({ "base": next }));
        }
        Ok(value)
    }

    async fn authed(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let origin = account_base();
        let token = self
            .session
            .token(&origin)
            .ok_or_else(|| "请先登录".to_string())?;
        account_request(self, &origin, method, path, body, Some(&token)).await
    }
}

/// API/运行错误与自检统一写入 debug.log，每行附 RFC 3339 UTC 时间和进程编号。
#[tauri::command]
pub async fn debug_log(app: tauri::AppHandle, msg: String) -> Result<(), String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    crate::logging::append_debug(&dir, &msg)
}

/// 网络自检：系统代理 / DNS / 连通性快照，用于远程定位「打不开」。
#[tauri::command]
pub async fn net_diag() -> Result<Value, String> {
    Ok(crate::net::diagnose().await)
}

/* ───────────────────────── 线路（数据源） ───────────────────────── */

/// 当前线路 + 固定线路清单（镜像线路另外按需拉取）。
#[tauri::command]
pub async fn line_state() -> Result<Value, String> {
    Ok(json!({
        "base": base(),
        "account_base": account_base(),
        "default": crate::net::DEFAULT_BASE,
        "fixed": crate::lines::fixed(),
        "fallback": crate::lines::fallback(),
    }))
}

/// 手动切换线路：立即生效并落盘（下次启动沿用）。
#[tauri::command]
pub async fn line_set(state: State<'_, Api>, url: String) -> Result<String, String> {
    let previous = account_base();
    let next = crate::net::set_base(&url)?;
    state.clear_home();
    if previous != next {
        state.session.clear();
    }
    Ok(next)
}

/// 从地址发布页抓镜像线路（只在用户点开「线路」时调用）。
#[tauri::command]
pub async fn line_mirrors() -> Result<Value, String> {
    // 用户手动点「刷新 / 打开线路」时重新读一次系统代理：代理软件开关过之后旧客户端会卡死
    crate::net::refresh_client();
    crate::lines::mirrors().await
}

/// 可达性探测：只报结果，不做自动检查 / 自动切换。
#[tauri::command]
pub async fn line_probe(urls: Vec<String>) -> Result<Value, String> {
    crate::net::refresh_client();
    Ok(crate::lines::probe(urls).await)
}

/* ───────────────────────── 更新检查 ───────────────────────── */

const REPO: &str = "Orxooo/RepublicSex";

fn ver_parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map(|s| s.trim().parse::<u64>().unwrap_or(0))
        .collect()
}

/// 只比较数字段：`v1.2.0` > `1.1.9`；解析不出的段按 0 处理。
fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (ver_parts(latest), ver_parts(current));
    for i in 0..a.len().max(b.len()) {
        let x = *a.get(i).unwrap_or(&0);
        let y = *b.get(i).unwrap_or(&0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// 对比 GitHub Release 的 tag 与当前版本（未认证 60 次/小时/IP，够用）。
#[tauri::command]
pub async fn check_update() -> Result<Value, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = crate::net::get(
        &url,
        std::time::Duration::from_secs(12),
        Some("application/vnd.github+json"),
        None,
    )
    .await?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Err("私人仓库无法直接检查更新，请登录 GitHub 查看".into());
    }
    if !status.is_success() {
        return Err(format!("GitHub 返回 HTTP {status}"));
    }

    let v: Value = resp.json().await.map_err(|e| crate::net::err_text(&e))?;
    let tag = v
        .get("tag_name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let html = v
        .get("html_url")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases"));
    let notes = v.get("body").and_then(|x| x.as_str()).unwrap_or("");

    Ok(json!({
        "current": current,
        "latest": tag.trim_start_matches(['v', 'V']).to_string(),
        "tag": tag,
        "has_update": !tag.is_empty() && is_newer(&tag, &current),
        "url": html,
        "name": v.get("name").and_then(|x| x.as_str()).unwrap_or(""),
        "published_at": v.get("published_at").and_then(|x| x.as_str()).unwrap_or(""),
        "notes": notes.chars().take(800).collect::<String>(),
    }))
}

/// 用系统默认浏览器打开链接（只允许 http/https）。
#[tauri::command]
pub async fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let target = crate::network_policy::parse_target(&url)?;
    // 固定使用默认处理器；不向前端暴露可指定程序的 opener 命令。
    app.opener()
        .open_url(target.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn android_player_mode(
    player: State<'_, tauri::plugin::PluginHandle<tauri::Wry>>,
    fullscreen: bool,
    landscape: bool,
) -> Result<(), String> {
    player
        .run_mobile_plugin_async(
            "setMode",
            json!({ "fullscreen": fullscreen, "landscape": landscape }),
        )
        .await
        .map_err(|error| error.to_string())
}

/// Request rotation on the window that owns the player.
#[tauri::command]
pub fn set_orientation(webview: tauri::Webview, landscape: bool) -> Result<(), String> {
    #[cfg(target_os = "ios")]
    {
        use objc2::AnyThread;
        use objc2_ui_kit::{
            UIInterfaceOrientationMask, UIViewController, UIWindowSceneGeometryPreferencesIOS,
        };
        webview
            .with_webview(move |view| {
                // SAFETY: Tauri supplies its live UIViewController on the main thread.
                let controller = unsafe { view.view_controller().cast::<UIViewController>().as_ref() };
                let Some(scene) = controller
                    .and_then(|c| c.view())
                    .and_then(|v| v.window())
                    .and_then(|w| w.windowScene())
                else {
                    return;
                };
                let mask = if landscape {
                    UIInterfaceOrientationMask::Landscape
                } else {
                    UIInterfaceOrientationMask::Portrait
                };
                let preferences = UIWindowSceneGeometryPreferencesIOS::initWithInterfaceOrientations(
                    UIWindowSceneGeometryPreferencesIOS::alloc(),
                    mask,
                );
                scene.requestGeometryUpdateWithPreferences_errorHandler(&preferences, None);
            })
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "ios"))]
    let _ = (webview, landscape);
    Ok(())
}

/* ───────────────────────── 会话 ───────────────────────── */

#[tauri::command]
pub async fn app_boot(state: State<'_, Api>) -> Result<Value, String> {
    let origin = account_base();
    Ok(json!({
        "user": state.session.user(&origin),
        "logged_in": state.session.token(&origin).is_some(),
        "base": base(),
        "strict_security": crate::network_policy::strict_security(),
        "cli_relaxed": crate::network_policy::cli_strict_override() == Some(false),
    }))
}

/// 切换严格安全模式（关闭后回退到兼容清洗与网络守卫模式，立即生效并落盘）。
#[tauri::command]
pub async fn security_set(state: State<'_, Api>, strict: bool) -> Result<bool, String> {
    crate::network_policy::set_strict_security(strict)?;
    state.clear_home();
    crate::net::refresh_client();
    crate::media::clear_caches();
    crate::playback_log::record(
        "security.mode_changed",
        || json!({"strict": crate::network_policy::strict_security()}),
    );
    Ok(crate::network_policy::strict_security())
}

fn login_token(data: &Value) -> Option<&str> {
    data.get("token")?.as_str().map(str::trim).filter(|value| !value.is_empty())
}

fn public_profile(mut user: Value) -> Value {
    if let Some(fields) = user.as_object_mut() {
        for field in ["token", "access_token", "refresh_token", "_USER_TOKEN_", "password"] {
            fields.remove(field);
        }
    }
    user
}

async fn account_request(
    state: &Api, origin: &str, method: &str, path: &str,
    body: Option<Value>, token: Option<&str>,
) -> Result<Value, String> {
    if account_base() != origin {
        return Err("线路已变化，请重新登录".into());
    }
    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "windows", target_os = "android"))]
    if crate::net::trusted_auth_origin(origin) {
        let app = state.app.read().ok().and_then(|handle| handle.clone())
            .ok_or("登录服务尚未就绪")?;
        let account = if token.is_some() {
            Some(state.session.user(origin).get("id").cloned().ok_or("请先登录")?)
        } else {
            None
        };
        return crate::account_web::submit(&app, origin, method, path, body, account).await;
    }
    edge(origin, method, path, body, token).await
}

async fn password_login(state: &Api, origin: &str, username: &str, password: &str) -> Result<Value, String> {
    account_request(state, origin, "POST", "/api/account/loginByPassword",
        Some(json!({ "username": username, "password": password })), None).await
}

// Registration can succeed without issuing a session. Start a password login
// only when needed, on the same line that received the registration.
async fn sign_in(
    state: &Api,
    origin: &str,
    registration: Option<Value>,
    login: impl std::future::Future<Output = Result<Value, String>>,
) -> Result<Value, String> {
    let check_line = || {
        if account_base() == origin { Ok(()) } else { Err("线路已变化，请重新登录".to_string()) }
    };
    check_line()?;
    let data = match registration {
        Some(data) if login_token(&data).is_some() => data,
        _ => login.await?,
    };
    check_line()?;
    let token = login_token(&data).ok_or("账号服务没有返回登录凭据，请检查当前线路")?;
    let has_id = |user: &Value| user.get("id").is_some_and(|id| !id.is_null());
    let user = match data.get("user") {
        Some(user) if has_id(user) => user.clone(),
        _ => crate::net::edge_once(origin, "GET", "/api/account/me", None, Some(token)).await?,
    };
    check_line()?;
    if !has_id(&user) {
        return Err("未获取到账号资料，请重新登录".into());
    }
    let user = public_profile(user);
    state.session.set(origin, token.to_owned(), user.clone());
    state.clear_home();
    Ok(json!({ "user": user }))
}

#[tauri::command]
pub async fn api_login(
    state: State<'_, Api>,
    username: String,
    password: String,
) -> Result<Value, String> {
    let origin = account_base();
    sign_in(&state, &origin, None, password_login(&state, &origin, &username, &password)).await
}

#[tauri::command]
pub async fn api_register(
    state: State<'_, Api>,
    username: String,
    password: String,
    email: String,
) -> Result<Value, String> {
    let origin = account_base();
    let mut body = json!({
        "username": username,
        "password": password,
        "confirm_password": password,
    });
    if !email.trim().is_empty() {
        body["email"] = json!(email);
    }
    let data = account_request(&state, &origin, "POST", "/api/account/registerByPassword", Some(body), None).await?;
    let login = password_login(&state, &origin, &username, &password);
    // Registration already succeeded. Retrying the form must never register twice.
    Ok(sign_in(&state, &origin, Some(data), login).await
        .unwrap_or_else(|_| json!({ "user": null, "login_required": true })))
}

#[tauri::command]
pub async fn api_logout(state: State<'_, Api>) -> Result<Value, String> {
    let origin = account_base();
    let token = state.session.token(&origin);
    if token.is_some() {
        let _ = account_request(&state, &origin, "POST", "/api/account/logout",
            Some(json!({})), token.as_deref()).await;
    }
    state.session.clear();
    state.clear_home();
    Ok(json!({ "ok": true }))
}

#[tauri::command]
pub async fn api_me(state: State<'_, Api>) -> Result<Value, String> {
    let origin = account_base();
    let token = state.session.token(&origin);
    let me = public_profile(account_request(&state, &origin, "GET", "/api/account/me",
        None, Some(token.as_deref().ok_or("请先登录")?)).await?);
    if account_base() != origin || token != state.session.token(&origin) {
        return Err("读取账号期间线路已变化".into());
    }
    if let Some(token) = token {
        state.session.set(&origin, token, me.clone());
    }
    Ok(me)
}

/* ───────────────────────── 列表 ───────────────────────── */

#[tauri::command]
pub async fn api_feed(
    state: State<'_, Api>, page: u32, size: u32, home: Option<String>,
) -> Result<Value, String> {
    let path = format!("/api/videos?page={page}&size={size}");
    let origin = base();
    let refresh = home.as_deref() == Some("refresh");
    let eligible = page == 1 && size == PAGE_SIZE && state.public_home(&origin);
    if refresh && !eligible {
        return Err("推荐页已变化".into());
    }
    if !eligible || !matches!(home.as_deref(), Some("launch" | "reload" | "refresh")) {
        return state.get(&path).await;
    }

    let launch = home.as_deref() == Some("launch");
    let revision = if let Ok(mut cache) = state.home.lock() {
        if home.as_deref() == Some("reload") {
            cache.clear();
        }
        if launch && origin == crate::net::DEFAULT_BASE && origin == base() && state.public_home(&origin) {
            if let Some((source, data)) = cache.read() {
                // A cached page must use the working public origin for the
                // fresh playback request, without changing the saved line.
                if source == origin || crate::net::set_automatic_base(&origin, &source) {
                    crate::playback_log::record("home.cache_hit", || json!({"size": size}));
                    return Ok(data);
                }
            }
        }
        Some(cache.revision())
    } else {
        None
    };

    // Background refresh must never switch the route of the playing film.
    let feed = if refresh {
        crate::net::edge_once(&origin, "GET", &path, None, None).await?
    } else {
        state.get(&path).await?
    };
    let source = base();
    if state.public_home(&source) && (!refresh || source == origin) {
        if let (Some(revision), Ok(mut cache)) = (revision, state.home.lock()) {
            cache.save(revision, &source, &feed);
        }
    }
    Ok(feed)
}

#[tauri::command]
pub async fn api_category(
    state: State<'_, Api>,
    cate: String,
    page: u32,
    size: u32,
    sort: Option<String>,
) -> Result<Value, String> {
    let path = crate::catalog::category_path(&cate, page, size, sort.as_deref())?;
    state.get(&path).await
}

#[tauri::command]
pub async fn api_discover(section: String, page: u32) -> Result<Value, String> {
    crate::catalog::discover(&base(), &section, page).await
}

#[tauri::command]
pub async fn api_discovery() -> Result<Value, String> {
    crate::catalog::discovery(&base()).await
}

#[tauri::command]
pub async fn api_rank(state: State<'_, Api>, kind: String) -> Result<Value, String> {
    let kind = match kind.as_str() {
        "recommend" | "potential" => kind,
        _ => "hot".to_string(),
    };
    // The JSON heat ranking and the public Top 20 use different orders.
    if kind == "hot" {
        if let Ok(ranking) = crate::catalog::hot_rank(&base()).await {
            return Ok(ranking);
        }
    }
    let mut ranking = state.get(&format!("/api/ranks/{kind}")).await?;
    if let Some(data) = ranking.as_object_mut() {
        data.insert("source".into(), json!("api"));
    }
    Ok(ranking)
}

#[tauri::command]
pub async fn api_search(
    state: State<'_, Api>,
    q: String,
    page: u32,
    size: u32,
) -> Result<Value, String> {
    let encoded: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    state
        .get(&format!("/api/search?q={encoded}&page={page}&size={size}"))
        .await
}

#[tauri::command]
pub async fn api_posts(state: State<'_, Api>, page: u32, size: u32) -> Result<Value, String> {
    state
        .get(&format!("/api/posts?page={page}&size={size}"))
        .await
}

#[tauri::command]
pub async fn api_post(state: State<'_, Api>, id: i64) -> Result<Value, String> {
    state.get(&format!("/api/posts/{id}")).await
}

/* ───────────────────────── 详情 / 播放 ───────────────────────── */

#[tauri::command]
pub async fn api_video(state: State<'_, Api>, id: i64) -> Result<Value, String> {
    state.get(&format!("/api/videos/{id}")).await
}

#[tauri::command]
pub async fn api_play(state: State<'_, Api>, id: i64, ep: u32) -> Result<Value, String> {
    state.read(ReadRequest::Playback { id, ep }).await
}

// Speculation cannot select a new line or queue retries ahead of a foreground play.
#[tauri::command]
pub async fn api_prepare_play(state: State<'_, Api>, id: i64, ep: u32) -> Result<Value, String> {
    let origin = base();
    let token = state.session.token(&origin);
    let started = std::time::Instant::now();
    let result = tokio::time::timeout(
        Duration::from_secs(3),
        crate::playback::episode(&origin, id, ep, token.as_deref()),
    ).await.unwrap_or_else(|_| Err("预加载超时".into()));
    crate::playback_log::record("preload.address", || json!({
        "elapsed_ms": started.elapsed().as_millis(), "ok": result.is_ok()
    }));
    if origin != base() || token != state.session.token(&origin) {
        return Err("播放线路或登录状态已变化".into());
    }
    result
}

/* ───────────────────────── 评论 / 互动 ───────────────────────── */

#[tauri::command]
pub async fn api_comments(
    state: State<'_, Api>,
    id: i64,
    ep: u32,
    page: u32,
    size: u32,
) -> Result<Value, String> {
    state
        .get(&format!(
            "/api/videos/{id}/comments?ep={ep}&page={page}&size={size}"
        ))
        .await
}

#[tauri::command]
pub async fn api_comment_send(
    state: State<'_, Api>,
    id: i64,
    ep: u32,
    text: String,
    reply_id: Option<i64>,
) -> Result<Value, String> {
    let mut body = json!({ "text": text });
    let path = match reply_id {
        Some(rid) if rid > 0 => {
            body["reply_id"] = json!(rid);
            format!("/api/videos/{id}/comments")
        }
        _ => format!("/api/videos/{id}/comments?ep={ep}"),
    };
    state.authed("POST", &path, Some(body)).await
}

#[tauri::command]
pub async fn api_like(state: State<'_, Api>, id: i64, ep: u32, on: bool) -> Result<Value, String> {
    let method = if on { "POST" } else { "DELETE" };
    state
        .authed(method, &format!("/api/videos/{id}/like?ep={ep}"), None)
        .await
}

#[tauri::command]
pub async fn api_collect(state: State<'_, Api>, id: i64, on: bool) -> Result<Value, String> {
    let method = if on { "POST" } else { "DELETE" };
    state
        .authed(method, &format!("/api/videos/{id}/collect"), None)
        .await
}

#[tauri::command]
pub async fn api_follow(state: State<'_, Api>, uid: i64, on: bool) -> Result<Value, String> {
    let method = if on { "POST" } else { "DELETE" };
    state
        .authed(method, &format!("/api/users/{uid}/follow"), None)
        .await
}

/* ───────────────────────── 本地缓存 ───────────────────────── */

#[tauri::command]
pub async fn cache_clear(state: State<'_, Api>) -> Result<(), String> {
    state.clear_home();
    crate::media::clear_caches();
    Ok(())
}

/* ───────────────────────── 吃瓜帖子互动 ───────────────────────── */

#[tauri::command]
pub async fn api_post_like(state: State<'_, Api>, id: i64, on: bool) -> Result<Value, String> {
    let method = if on { "POST" } else { "DELETE" };
    state
        .authed(method, &format!("/api/posts/{id}/like"), None)
        .await
}

#[tauri::command]
pub async fn api_post_collect(state: State<'_, Api>, id: i64, on: bool) -> Result<Value, String> {
    let method = if on { "POST" } else { "DELETE" };
    state
        .authed(method, &format!("/api/posts/{id}/collect"), None)
        .await
}

#[tauri::command]
pub async fn api_post_comments(
    state: State<'_, Api>,
    id: i64,
    page: u32,
    size: u32,
) -> Result<Value, String> {
    state
        .get(&format!("/api/posts/{id}/comments?page={page}&size={size}"))
        .await
}
#[cfg(test)]
mod tests {
    use super::is_newer;
    use serde_json::Value;

    #[tokio::test]
    async fn registration_reuses_a_session_or_signs_in_once_without_returning_the_token() {
        use serde_json::json;
        let origin = crate::net::base();
        for result in [Value::Null, json!({}), json!({"token":"  "}), json!({"token":null})] {
            let state = super::Api::new();
            let login = async { Ok(json!({"token":"fixture", "user":{"id":7}})) };
            let reply = super::sign_in(&state, &origin, Some(result), login).await.unwrap();
            assert_eq!(reply, json!({"user":{"id":7}}));
            assert_eq!(state.session.token(&origin).as_deref(), Some("fixture"));
        }
        let state = super::Api::new();
        let registered = json!({"token":"direct","user":{"id":9,"access_token":"fixture","token":"fixture"}});
        let unused = async { panic!("registration already provided a session") };
        let result = super::sign_in(&state, &origin, Some(registered), unused).await.unwrap();
        assert_eq!(result, json!({"user":{"id":9}}));
        assert_eq!(state.session.token(&origin).as_deref(), Some("direct"));
    }

    #[tokio::test]
    async fn failed_login_or_changed_line_cannot_replace_a_session() {
        use serde_json::json;
        let origin = crate::net::base();
        let state = super::Api::new();
        state.session.set(&origin, "old".into(), json!({"id":2}));
        for login in [Ok(json!({"token":"  "})), Err("login rejected".to_string())] {
            assert!(super::sign_in(&state, &origin, Some(Value::Null), async { login }).await.is_err());
        }
        let unused = async { panic!("line changed before login") };
        assert!(super::sign_in(&state, "https://other.invalid", Some(Value::Null), unused).await.is_err());
        assert_eq!(state.session.user(&origin), json!({"id":2}));
        assert_eq!(state.session.token(&origin).as_deref(), Some("old"));
    }

    #[test]
    fn guest_feed_needs_video_ids_before_it_can_win() {
        use serde_json::json;
        for empty in [Value::Null, json!({}), json!({"items":[]}), json!({"items":[{}]})] {
            assert!(!super::usable_feed(&empty));
        }
        assert!(super::usable_feed(&json!({"items":[{"id": 12}]})));
    }

    #[tokio::test]
    #[ignore = "live backup servers; requires a fault-injecting HTTPS proxy and HGHUB_FAILOVER_TEST_DIR"]
    async fn live_failover_preserves_manual_preference_and_origin_bound_session() {
        let dir = std::path::PathBuf::from(std::env::var("HGHUB_FAILOVER_TEST_DIR").unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        crate::net::bind_base(&dir);
        crate::net::set_base("https://huangguoai.com").unwrap();
        let api = super::Api::new();
        api.session.set("https://huangguoai.com", "fixture-token".into(), serde_json::json!({"id": 1}));

        let feed = api.get("/api/videos?page=1&size=1").await.unwrap();
        assert_eq!(crate::net::base(), "https://hg.45678.eu.org");
        assert_eq!(crate::net::account_base(), "https://huangguoai.com");
        assert!(api.session.token("https://hg.45678.eu.org").is_none());
        assert_eq!(api.session.token("https://huangguoai.com").as_deref(), Some("fixture-token"));
        let id = feed["items"][0]["id"].as_i64().expect("video id");
        let video = api.read(super::ReadRequest::Playback { id, ep: 1 }).await.unwrap();
        assert!(video["video_url"].as_str().is_some_and(|url| !url.is_empty()));

        crate::net::bind_base(&dir);
        assert_eq!(crate::net::base(), "https://huangguoai.com");
        crate::net::set_base("https://huangguoai.ai").unwrap();
        let second_feed = api.get("/api/videos?page=1&size=1").await.unwrap();
        assert!(second_feed["items"].as_array().is_some_and(|items| !items.is_empty()));
        assert_eq!(crate::net::base(), "https://hg.45678.eu.org");
        crate::net::bind_base(&dir);
        assert_eq!(crate::net::base(), "https://huangguoai.ai");
        assert!(!crate::net::set_automatic_base("https://huangguoai.com", "https://hg.45678.eu.org"));
        assert_eq!(crate::net::base(), "https://huangguoai.ai");
    }

    #[test]
    fn frontend_cannot_bypass_url_policy_with_opener_commands() {
        let capability: Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        for permission in capability["permissions"].as_array().unwrap() {
            let name = permission
                .as_str()
                .or_else(|| permission["identifier"].as_str())
                .unwrap();
            assert!(
                !name.starts_with("opener:"),
                "frontend opener command exposed: {name}"
            );
        }
    }

    #[test]
    fn external_links_are_urls_not_shell_commands() {
        for raw in [
            "https://example.com/|calc.exe",
            "https://example.com/?a=1&b=2",
            "https://example.com/%25PATH%25",
            "https://example.com/%VAR%",
        ] {
            assert!(crate::network_policy::parse_target(raw).is_ok());
        }
        for raw in [
            "file:///etc/passwd",
            "mailto:user@example.com",
            "tel:123",
            "data:text/html,test",
            "javascript:alert(1)",
            "https://example.com/\0cmd",
            "https://user:password@example.com/",
        ] {
            assert!(crate::network_policy::parse_target(raw).is_err());
        }
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("v1.0.2", "1.0.1"));
        assert!(is_newer("v1.1", "1.0.9"));
        assert!(is_newer("1.0.10", "1.0.9"));
        assert!(!is_newer("v1.0.1", "1.0.1"));
        assert!(!is_newer("v0.9.9", "1.0.1"));
        assert!(!is_newer("", "1.0.1"));
    }
}
