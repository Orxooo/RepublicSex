//! 媒体层：封面解密 + HLS 代理。
//!
//! 站点封面是 AES-128-CBC 密文，m3u8 内部分片/key 又可能被 WebView 的 CORS 拦住，
//! 所以图片与视频统一走本地自定义协议（Windows/Android 为 `http://hg.localhost`，
//! macOS 为 `hg://localhost`，见 [`LOCAL_ORIGIN`]）。

use crate::net::{fetch_bytes, fetch_bytes_with_headers};
use aes::cipher::{BlockDecrypt, KeyInit};
use aes::Aes128;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use once_cell::sync::Lazy;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, Weak};
use tauri::http::{Response, StatusCode};
use tokio::sync::OnceCell;

/// 本平台自定义协议的完整基址。
///
/// Tauri 的自定义协议地址随平台不同：Windows / Android 是 `http://<scheme>.localhost`，
/// macOS / iOS / Linux 是 `<scheme>://localhost`。m3u8 里的分片与 key 地址按它改写。
/// 前端 `src/api.ts` 的 `LOCAL` 必须与此一致，否则封面与视频全部加载失败。
#[cfg(any(target_os = "windows", target_os = "android"))]
pub const LOCAL_ORIGIN: &str = "http://hg.localhost";
#[cfg(not(any(target_os = "windows", target_os = "android")))]
pub const LOCAL_ORIGIN: &str = "hg://localhost";

const IMG_KEY: &[u8] = b"f5d965df75336270";
const IMG_IV: &[u8] = b"97b60394abc2fbe1";

type Bytes = Arc<Vec<u8>>;
type Segment = (String, Bytes);
type Load<T> = OnceCell<Result<T, String>>;

#[derive(Default)]
struct Cache<T, Entries = HashMap<String, T>> {
    entries: Entries,
    pending: HashMap<String, Weak<Load<T>>>,
}

#[derive(Default)]
struct Segments {
    small: HashMap<String, Segment>,
    large: HashMap<String, Segment>,
    // Keep at most one prefetched segment above the ordinary cache limit.
    oversized: Option<(String, Segment)>,
}

static IMG_CACHE: Lazy<Mutex<Cache<Bytes>>> = Lazy::new(Default::default);
static PL_CACHE: Lazy<Mutex<Cache<Arc<String>>>> = Lazy::new(Default::default);
static SEG_CACHE: Lazy<Mutex<Cache<Segment, Segments>>> = Lazy::new(Default::default);

// A cancelled initializer lets another waiter take over. If all waiters leave,
// the weak entry retains neither the response nor a running network task.
async fn cached<T: Clone, Entries>(
    cache: &Mutex<Cache<T, Entries>>,
    key: &str,
    lookup: impl FnOnce(&mut Entries) -> Option<T>,
    fetch: impl Future<Output = Result<T, String>>,
    store: impl FnOnce(&mut Entries, T),
) -> Result<T, String> {
    let load = {
        let mut cache = cache.lock().unwrap();
        if let Some(hit) = lookup(&mut cache.entries) {
            return Ok(hit);
        }
        if let Some(active) = cache.pending.get(key).and_then(Weak::upgrade) {
            active
        } else {
            cache.pending.retain(|_, entry| entry.strong_count() > 0);
            let active = Arc::new(OnceCell::new());
            cache.pending.insert(key.to_owned(), Arc::downgrade(&active));
            active
        }
    };
    load.get_or_init(|| async {
        let result = fetch.await;
        let mut cache = cache.lock().unwrap();
        // Clearing the cache detaches old loads, including those still awaiting I/O.
        if cache.pending.get(key).is_some_and(|entry| entry.as_ptr() == Arc::as_ptr(&load)) {
            cache.pending.remove(key);
            if let Ok(value) = &result {
                store(&mut cache.entries, value.clone());
            }
        }
        result
    }).await.clone()
}

#[derive(Clone)]
struct CdnPolicy {
    m3u8: bool,
    other: bool,
    key: HeaderName,
    value: HeaderValue,
    app: HeaderValue,
}

// CDN authorization stays in the backend; the WebView receives only an opaque handle.
static CDN_POLICIES: Lazy<Mutex<HashMap<String, CdnPolicy>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

pub fn register_playback(url: &str, cdn: Option<&serde_json::Value>) -> Result<String, String> {
    let Some(cdn) = cdn else { return Ok(url.to_string()); };
    let m3u8 = cdn.get("m3u8Enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let other = cdn.get("otherEnabled").and_then(|v| v.as_bool()).unwrap_or(false);
    if !m3u8 && !other { return Ok(url.to_string()); }
    let key = cdn.get("authKey").and_then(|v| v.as_str()).ok_or("CDN 授权信息无效")?;
    let key = HeaderName::from_bytes(key.as_bytes()).map_err(|_| "CDN 授权信息无效")?;
    if matches!(key.as_str(), "host" | "authorization" | "proxy-authorization" | "cookie" | "x-cdn-app") {
        return Err("CDN 授权信息无效".into());
    }
    let value = cdn.get("authValue").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
        .and_then(|s| HeaderValue::from_str(s).ok()).ok_or("CDN 授权信息无效")?;
    let app = cdn.get("app").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
        .and_then(|s| HeaderValue::from_str(s).ok()).ok_or("CDN 授权信息无效")?;
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| "无法创建播放会话")?;
    let context = URL_SAFE_NO_PAD.encode(bytes);
    let mut policies = CDN_POLICIES.lock().map_err(|_| "播放会话不可用")?;
    policies.insert(context.clone(), CdnPolicy { m3u8, other, key, value, app });
    Ok(format!("{LOCAL_ORIGIN}/hls?u={}&c={context}", enc(url)))
}

fn cdn_headers(context: Option<&str>, url: &str) -> Result<Option<HeaderMap>, String> {
    let Some(context) = context else { return Ok(None); };
    let policies = CDN_POLICIES.lock().map_err(|_| "播放会话不可用")?;
    let policy = policies.get(context).ok_or("播放会话已失效，请重新加载")?;
    let path = url::Url::parse(url).map_err(|_| "目标地址无效")?.path().to_ascii_lowercase();
    let needs_auth = (policy.m3u8 && path.ends_with(".m3u8"))
        || (policy.other && [".ts", ".m4s", ".key"].iter().any(|ext| path.ends_with(ext)));
    if !needs_auth { return Ok(None); }
    let mut headers = HeaderMap::new();
    headers.insert(policy.key.clone(), policy.value.clone());
    headers.insert("x-cdn-app", policy.app.clone());
    Ok(Some(headers))
}

const IMG_CACHE_MAX: usize = 240;
const PL_CACHE_MAX: usize = 60;
const KEY_CACHE_MAX: usize = 120;
const SEG_CACHE_MAX: usize = 36;
const SEG_CACHE_MAX_BYTES: usize = 4 * 1024 * 1024;
const PREFETCH_MAX_BYTES: usize = 8 * 1024 * 1024;

fn cache_put<V>(m: &mut HashMap<String, V>, key: String, val: V, max: usize) {
    if m.len() >= max {
        if let Some(k) = m.keys().next().cloned() {
            m.remove(&k);
        }
    }
    m.insert(key, val);
}

/* ───────────────────────── AES ───────────────────────── */

fn aes_cbc_decrypt(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let cipher = Aes128::new_from_slice(IMG_KEY).ok()?;
    let mut prev = [0u8; 16];
    prev.copy_from_slice(IMG_IV);
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(16) {
        let mut ct = [0u8; 16];
        ct.copy_from_slice(chunk);
        let mut block = ct;
        cipher.decrypt_block((&mut block).into());
        for i in 0..16 {
            out.push(block[i] ^ prev[i]);
        }
        prev = ct;
    }
    Some(out)
}

fn strip_padding(mut buf: Vec<u8>) -> Vec<u8> {
    let pad = *buf.last().unwrap_or(&0) as usize;
    if pad > 0 && pad <= 16 && buf.len() >= pad {
        if buf[buf.len() - pad..].iter().all(|b| *b as usize == pad) {
            buf.truncate(buf.len() - pad);
        }
    }
    buf
}

fn image_kind(buf: &[u8]) -> Option<&'static str> {
    if buf.len() < 12 {
        return None;
    }
    if buf[0] == 0xFF && buf[1] == 0xD8 {
        return Some("image/jpeg");
    }
    if buf.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        return Some("image/png");
    }
    if buf.starts_with(b"GIF8") {
        return Some("image/gif");
    }
    if buf.starts_with(b"RIFF") && &buf[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

/// 取封面：命中缓存直接返回，否则下载并按需解密。
pub async fn load_image(url: &str) -> Result<(String, Bytes), String> {
    let bytes = cached(
        &IMG_CACHE,
        url,
        |images| images.get(url).cloned(),
        fetch_image(url),
        |images, bytes| cache_put(images, url.to_owned(), bytes, IMG_CACHE_MAX),
    ).await?;
    Ok((image_kind(&bytes).unwrap_or("image/jpeg").to_string(), bytes))
}

async fn fetch_image(url: &str) -> Result<Bytes, String> {
    let (_, bytes) = fetch_bytes(url).await?;
    let plain = if image_kind(&bytes).is_some() {
        bytes
    } else {
        let dec = aes_cbc_decrypt(&bytes).ok_or_else(|| "封面解密失败".to_string())?;
        strip_padding(dec)
    };
    Ok(Arc::new(plain))
}

/* ───────────────────────── HLS ───────────────────────── */

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

fn dec(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().to_string()
}

fn absolutize(base: &str, target: &str) -> String {
    if target.starts_with("http://") || target.starts_with("https://") {
        return target.to_string();
    }
    if let Ok(b) = url::Url::parse(base) {
        if let Ok(j) = b.join(target) {
            return j.to_string();
        }
    }
    target.to_string()
}

/// 属性列表中的引号内可含逗号，不能直接 split(',')。
fn hls_attributes(line: &str) -> Option<(&str, Vec<&str>)> {
    let (tag, rest) = line.split_once(':')?;
    let mut attributes = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, ch) in rest.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        }
        if ch == ',' && !quoted {
            attributes.push(&rest[start..i]);
            start = i + 1;
        }
    }
    attributes.push(&rest[start..]);
    Some((tag, attributes))
}

fn map_uri_attributes(line: &str, mut rewrite: impl FnMut(&str) -> String) -> String {
    let Some((tag, attributes)) = hls_attributes(line) else {
        return line.to_string();
    };
    let mapped: Vec<String> = attributes
        .into_iter()
        .map(|attribute| {
            if let Some((key, value)) = attribute.split_once('=') {
                if key.trim() == "URI" {
                    if let Some(uri) = value
                        .trim()
                        .strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                    {
                        return format!("{key}=\"{}\"", rewrite(uri));
                    }
                }
            }
            attribute.to_string()
        })
        .collect();
    format!("{tag}:{}", mapped.join(","))
}

fn local_segment(prefix: &str, uri: &str, context: Option<&str>) -> String {
    let suffix = context.map(|c| format!("&c={c}")).unwrap_or_default();
    format!("{prefix}/seg?u={}{suffix}", enc(uri))
}

fn rewrite_uri_attr(line: &str, prefix: &str, context: Option<&str>) -> String {
    map_uri_attributes(line, |uri| local_segment(prefix, uri, context))
}

/// 取 m3u8 并把 key / 子列表 / 分片地址改写到本地协议。
pub async fn load_playlist(url: &str, prefix: &str, context: Option<&str>) -> Result<Arc<String>, String> {
    let cache_key = format!("{prefix}|{}|{url}", context.unwrap_or(""));
    cached(
        &PL_CACHE,
        &cache_key,
        |lists| lists.get(&cache_key).cloned(),
        fetch_playlist(url, prefix, context),
        |lists, text| cache_put(lists, cache_key.clone(), text, PL_CACHE_MAX),
    ).await
}

async fn fetch_playlist(url: &str, prefix: &str, context: Option<&str>) -> Result<Arc<String>, String> {
    let headers = cdn_headers(context, url)?;
    let (_, bytes) = fetch_bytes_with_headers(url, headers.as_ref()).await?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "播放列表不是 UTF-8 文本")?;
    if !text.trim_start_matches('\u{feff}').starts_with("#EXTM3U") {
        return Err("响应不是 HLS 播放列表".into());
    }
    Ok(Arc::new(rewrite_playlist(url, text, prefix, context)))
}

fn rewrite_playlist(url: &str, text: &str, prefix: &str, context: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len() + 512);
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim_end();
        if line.is_empty() {
            out.push('\n');
            continue;
        }
        if line.starts_with('#') {
            // 禁用可派生 URL 的内容引导；DATERANGE 保留时间线/SCTE-35 元数据。
            if line.starts_with("#EXT-X-CONTENT-STEERING:") {
                continue;
            }
            if line.starts_with("#EXT-X-DATERANGE:") {
                if let Some((tag, attributes)) = hls_attributes(line) {
                    let safe: Vec<&str> = attributes
                        .into_iter()
                        .filter(|attribute| {
                            let key = attribute
                                .split('=')
                                .next()
                                .unwrap_or("")
                                .trim()
                                .to_ascii_uppercase();
                            !key.contains("URI") && key != "X-ASSET-LIST"
                        })
                        .collect();
                    out.push_str(&format!("{tag}:{}\n", safe.join(",")));
                }
                continue;
            }
            if line.contains("URI=\"") {
                // KEY/MAP/MEDIA/SESSION-KEY/PART/PRELOAD-HINT 等 URI 都必须经过目标检查。
                let absolute = absolutize_uri_in_attr(url, line);
                out.push_str(&rewrite_uri_attr(&absolute, prefix, context));
            } else {
                out.push_str(line);
            }
        } else {
            let absolute = absolutize(url, line);
            out.push_str(&local_segment(prefix, &absolute, context));
        }
        out.push('\n');
    }

    out
}

fn absolutize_uri_in_attr(base: &str, line: &str) -> String {
    map_uri_attributes(line, |uri| absolutize(base, uri))
}

/// 加载分片或 AES Key（带内存缓存，避免拖动进度条时重复拉取同一 Key 或分片导致卡顿）。
async fn load_segment(url: &str, context: Option<&str>, warm: bool) -> Result<Segment, String> {
    let key = format!("{}|{url}", context.unwrap_or(""));
    cached(
        &SEG_CACHE,
        &key,
        |entries| {
            if let Some((saved, segment)) = &entries.oversized {
                if saved == &key {
                    return if warm {
                        Some(segment.clone())
                    } else {
                        entries.oversized.take().map(|(_, part)| part)
                    };
                }
            }
            entries.small.get(&key).or_else(|| entries.large.get(&key)).cloned()
        },
        fetch_segment(url, context),
        |entries, segment| {
            let length = segment.1.len();
            if length <= 65536 {
                cache_put(&mut entries.small, key.clone(), segment, KEY_CACHE_MAX);
            } else if length <= SEG_CACHE_MAX_BYTES {
                cache_put(&mut entries.large, key.clone(), segment, SEG_CACHE_MAX);
            } else if warm && length <= PREFETCH_MAX_BYTES {
                entries.oversized = Some((key.clone(), segment));
            }
        },
    ).await
}

async fn fetch_segment(url: &str, context: Option<&str>) -> Result<Segment, String> {
    let headers = cdn_headers(context, url)?;
    let (ctype, bytes) = fetch_bytes_with_headers(url, headers.as_ref()).await?;
    let mime = ctype.unwrap_or_else(|| {
        let p = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
        if p.ends_with(".ts") {
            "video/mp2t".to_string()
        } else if p.ends_with(".m4s") || p.ends_with(".mp4") {
            "video/mp4".to_string()
        } else {
            "application/octet-stream".to_string()
        }
    });
    Ok((mime, Arc::new(bytes)))
}

/// 清空封面 / 播放列表 / 分片内存缓存
pub fn clear_caches() {
    if let Ok(mut g) = IMG_CACHE.lock() { *g = Cache::default(); }
    if let Ok(mut g) = PL_CACHE.lock() { *g = Cache::default(); }
    if let Ok(mut g) = SEG_CACHE.lock() { *g = Cache::default(); }
}

/* ───────────────────────── 协议响应 ───────────────────────── */

fn respond(status: u16, ctype: &str, body: Vec<u8>, cache: &str) -> Response<Vec<u8>> {
    let len = body.len().to_string();
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::OK))
        .header("Content-Type", ctype)
        .header("Content-Length", len)
        .header("Accept-Ranges", "bytes")
        .header("X-Content-Type-Options", "nosniff")
        .header("Access-Control-Expose-Headers", "Content-Length, Content-Type, Accept-Ranges")
        .header("Cache-Control", cache)
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// 主清单的子清单也经 /seg 返回：必须继续改写，不能把内层 URL 原样交给播放器。
fn segment_response(
    target: &str,
    ctype: Option<&str>,
    bytes: Bytes,
    origin: &str,
    context: Option<&str>,
) -> Response<Vec<u8>> {
    let playlist = ctype.is_some_and(|t| t.to_ascii_lowercase().contains("mpegurl"))
        || bytes.starts_with(b"#EXTM3U")
        || bytes.starts_with(b"\xef\xbb\xbf#EXTM3U");
    if playlist {
        return match std::str::from_utf8(&bytes) {
            Ok(text) => respond(
                200,
                "application/vnd.apple.mpegurl",
                rewrite_playlist(target, text, origin, context).into_bytes(),
                // Rewriting nested URIs does not require disabling the upstream cache policy.
                "public, max-age=3600",
            ),
            Err(_) => respond(
                502,
                "text/plain",
                b"invalid playlist encoding".to_vec(),
                "no-store",
            ),
        };
    }
    respond(
        200,
        ctype.unwrap_or("application/octet-stream"),
        Arc::unwrap_or_clone(bytes),
        "public, max-age=3600",
    )
}

/// 统一入口：`<LOCAL_ORIGIN>/img?u=` / `hls?u=` / `seg?u=`
///
/// `origin` 是本平台自定义协议的完整基址，见 [`LOCAL_ORIGIN`]；用于改写 m3u8 里的
/// 分片与 key 地址。正常情况下调用方直接传 [`LOCAL_ORIGIN`]。
pub async fn handle(path: &str, query: &str, origin: &str) -> Response<Vec<u8>> {
    let target = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("u="))
        .map(dec)
        .unwrap_or_default();
    let context = query.split('&').find_map(|kv| kv.strip_prefix("c="));

    if target.is_empty() {
        return respond(400, "text/plain", b"missing u".to_vec(), "no-store");
    }

    let warm = path == "/seg" && query.split('&').any(|pair| pair == "warm=1");
    let started = std::time::Instant::now();
    let route = match path {
        "/img" => "image",
        "/hls" => "playlist",
        "/seg" => "segment_or_key",
        _ => "unknown",
    };
    crate::playback_log::record(
        "proxy.begin",
        || serde_json::json!({"route": route, "warm": warm, "resource": crate::playback_log::resource_id(&target)}),
    );
    let response = match path {
        "/img" => match load_image(&target).await {
            Ok((kind, bytes)) => {
                respond(200, &kind, Arc::unwrap_or_clone(bytes), "public, max-age=86400")
            }
            Err(e) => respond(502, "text/plain", e.into_bytes(), "no-store"),
        },
        "/hls" => match load_playlist(&target, origin, context).await {
            Ok(text) => respond(
                200,
                "application/vnd.apple.mpegurl",
                Arc::unwrap_or_clone(text).into_bytes(),
                "no-store",
            ),
            Err(e) => respond(502, "text/plain", e.into_bytes(), "no-store"),
        },
        "/seg" => match load_segment(&target, context, warm).await {
            Ok(_) if warm => respond(200, "application/octet-stream", Vec::new(), "no-store"),
            Ok((ctype, bytes)) => {
                segment_response(&target, Some(&ctype), bytes, origin, context)
            }
            Err(e) => respond(502, "text/plain", e.into_bytes(), "no-store"),
        },
        _ => respond(404, "text/plain", b"not found".to_vec(), "no-store"),
    };
    crate::playback_log::record(
        "proxy.end",
        || serde_json::json!({"route": route, "warm": warm, "resource": crate::playback_log::resource_id(&target), "status": response.status().as_u16(), "bytes": response.body().len(), "elapsed_ms": started.elapsed().as_millis() as u64}),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn sample(
        cache: &Mutex<Cache<u32>>,
        key: &str,
        fetch: impl Future<Output = Result<u32, String>>,
    ) -> Result<u32, String> {
        cached(
            cache,
            key,
            |entries| entries.get(key).copied(),
            fetch,
            |entries, value| cache_put(entries, key.to_owned(), value, 4),
        )
        .await
    }

    #[tokio::test]
    async fn concurrent_misses_share_one_result_but_failure_does_not_poison_retries() {
        let cache = Mutex::new(Cache::default());
        let first = sample(&cache, "same", async {
            tokio::task::yield_now().await;
            Err("offline".to_string())
        });
        let duplicate = sample(&cache, "same", async { panic!("duplicate fetch") });
        let (a, b) = tokio::join!(biased; first, duplicate);
        assert_eq!(a.unwrap_err(), "offline");
        assert_eq!(b.unwrap_err(), "offline");
        assert_eq!(sample(&cache, "same", async { Ok(42) }).await, Ok(42));
        assert_eq!(sample(&cache, "same", async { panic!("cached") }).await, Ok(42));
    }

    #[tokio::test]
    async fn cancelling_the_leader_releases_the_waiter_and_other_keys_are_independent() {
        let cache = Mutex::new(Cache::default());
        let mut leader = Box::pin(sample(&cache, "a", std::future::pending()));
        let mut waiter = Box::pin(sample(&cache, "a", async { Ok(2) }));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(leader.as_mut().poll(&mut cx).is_pending());
        assert!(waiter.as_mut().poll(&mut cx).is_pending());
        assert_eq!(sample(&cache, "b", async { Ok(3) }).await, Ok(3));
        drop(leader);
        assert_eq!(waiter.await, Ok(2));
    }

    #[tokio::test]
    async fn late_response_cannot_overwrite_a_load_started_after_clear() {
        let cache = Mutex::new(Cache::default());
        let (send, receive) = tokio::sync::oneshot::channel();
        let mut old = Box::pin(sample(&cache, "same", async { Ok(receive.await.unwrap()) }));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(old.as_mut().poll(&mut cx).is_pending());
        *cache.lock().unwrap() = Cache::default();
        assert_eq!(sample(&cache, "same", async { Ok(2) }).await, Ok(2));
        send.send(1).unwrap();
        assert_eq!(old.await, Ok(1));
        assert_eq!(sample(&cache, "same", async { panic!("cached") }).await, Ok(2));
    }

    #[test]
    fn dateranges_keep_timing_and_scte_metadata_but_drop_external_resources() {
        let line = "#EXTM3U\n#EXT-X-DATERANGE:ID=\"event\",START-DATE=\"2026-11-07T00:00:00Z\",DURATION=4,SCTE35-OUT=0xFC,X-TEXT=\"a,b\",X-ASSET-URI=\"https://evil.example/ad\",X-ASSET-LIST=\"https://evil.example/list.json\"\n";
        let out = rewrite_playlist("https://cdn.example/master.m3u8", line, LOCAL_ORIGIN, None);
        assert!(out.contains("DURATION=4,SCTE35-OUT=0xFC,X-TEXT=\"a,b\""));
        assert!(out.contains("START-DATE="));
        assert!(!out.contains("evil.example") && !out.contains("X-ASSET"));
    }

    #[test]
    fn every_uri_attribute_is_rewritten_without_splitting_quoted_commas() {
        let line = "#EXT-X-MEDIA:NAME=\"audio,main\",URI=\"first.m3u8\",URI=\"second.m3u8\"";
        let absolute = absolutize_uri_in_attr("https://cdn.example/master.m3u8", line);
        let rewritten = rewrite_uri_attr(&absolute, LOCAL_ORIGIN, None);
        assert_eq!(
            rewritten.matches(&format!("{LOCAL_ORIGIN}/seg?u=")).count(),
            2
        );
        assert!(rewritten.contains("NAME=\"audio,main\""));
        assert!(!rewritten.contains("URI=\"https://"));
    }

    #[test]
    fn nested_playlists_and_alternate_uris_stay_behind_proxy() {
        let text = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"audio/list.m3u8\"\n#EXT-X-SESSION-KEY:METHOD=AES-128,URI=\"http://127.0.0.1/key\"\n#EXT-X-PART:DURATION=1,URI=\"part.ts\"\nvariant/list.m3u8\n";
        let response = segment_response(
            "https://cdn.example/master.m3u8",
            Some("application/octet-stream"),
            Arc::new(text.as_bytes().to_vec()),
            LOCAL_ORIGIN,
            None,
        );
        let body = std::str::from_utf8(response.body()).unwrap();
        assert_eq!(body.matches(&format!("{LOCAL_ORIGIN}/seg?u=")).count(), 4);
        assert!(!body.contains("URI=\"http://127.0.0.1"));
        assert!(body.contains("https%3A%2F%2Fcdn%2Eexample%2Faudio%2Flist%2Em3u8"));
        assert_eq!(
            response.headers()["Content-Type"],
            "application/vnd.apple.mpegurl"
        );
        assert_eq!(response.headers()["X-Content-Type-Options"], "nosniff");
        assert!(!response
            .headers()
            .contains_key("Access-Control-Allow-Origin"));
        let optional = rewrite_playlist("https://cdn.example/list.m3u8",
            "#EXTM3U\n#EXT-X-CONTENT-STEERING:SERVER-URI=\"https://other.example/list.json\"\n#EXT-X-DATERANGE:ID=\"ad\",X-ASSET-LIST=\"http://127.0.0.1/assets\"\nsegment.ts\n", LOCAL_ORIGIN, None);
        assert!(!optional.contains("CONTENT-STEERING") && !optional.contains("X-ASSET-LIST"));
        assert!(optional.contains("#EXT-X-DATERANGE:ID=\"ad\""));
        let bom = segment_response(
            "https://cdn.example/list.m3u8",
            None,
            Arc::new(b"\xef\xbb\xbf#EXTM3U\nsegment.ts\n".to_vec()),
            LOCAL_ORIGIN,
            None,
        );
        assert!(bom.body().starts_with(b"#EXTM3U\n"));
    }

    #[test]
    fn playback_context_carries_cdn_headers_through_playlist_rewrites() {
        let source = "https://cdn.example/master.m3u8";
        let cdn = serde_json::json!({"m3u8Enabled":true, "otherEnabled":false,
            "authKey":"x-example-auth", "authValue":"test-value", "app":"test-app"});
        let local = register_playback(source, Some(&cdn)).unwrap();
        let parsed = url::Url::parse(&local).unwrap();
        let context = parsed.query_pairs().find(|(key, _)| key == "c").unwrap().1.to_string();
        assert!(!local.contains("test-value"));
        let headers = cdn_headers(Some(&context), source).unwrap().unwrap();
        assert_eq!(headers["x-example-auth"], "test-value");
        assert_eq!(headers["x-cdn-app"], "test-app");
        assert!(cdn_headers(Some(&context), "https://cdn.example/part.ts").unwrap().is_none());
        let output = rewrite_playlist(source, "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.key\"\nchild.m3u8\n", LOCAL_ORIGIN, Some(&context));
        assert_eq!(output.matches(&format!("&c={context}")).count(), 2);
        assert!(cdn_headers(Some("unknown-context"), source).is_err());
    }

    /// 联网测试：默认跳过，手动跑 `cargo test --lib -- --ignored`。
    /// 依赖上游播放接口返回的实时播放地址。
    #[tokio::test]
    #[ignore = "联网测试：依赖上游实时播放地址，手动用 --ignored 运行"]
    async fn live_play_chain() {
        let play = crate::playback::episode(&crate::net::base(), 117, 3, None)
        .await
        .expect("play api");
        let url = play["video_url"].as_str().expect("video_url").to_string();
        let q = if url.starts_with(LOCAL_ORIGIN) {
            url::Url::parse(&url).unwrap().query().unwrap().to_string()
        } else {
            format!("u={}", enc(&url))
        };
        let resp = handle("/hls", &q, LOCAL_ORIGIN).await;
        let body = String::from_utf8_lossy(resp.body()).to_string();
        println!("proxied status={} len={}", resp.status(), body.len());
        assert!(body.contains("#EXTM3U"), "playlist status {}", resp.status());
        // 取一个分片验证
        let seg_line = body
            .lines()
            .find(|l| !l.starts_with('#') && l.contains("/seg?u="))
            .expect("seg line")
            .to_string();
        let seg_q = seg_line.split("?u=").nth(1).unwrap();
        let seg = handle("/seg", &format!("u={seg_q}"), LOCAL_ORIGIN).await;
        println!("segment status={} len={}", seg.status(), seg.body().len());
        assert_eq!(seg.status(), 200);
        assert!(seg.body().len() > 1000);
        if let Some(uri) = body.lines().find(|line| line.starts_with("#EXT-X-KEY:"))
            .and_then(|line| line.split("URI=\"").nth(1))
            .and_then(|rest| rest.split('"').next())
        {
            let key = url::Url::parse(uri).expect("key proxy URL");
            let response = handle("/seg", key.query().unwrap_or(""), LOCAL_ORIGIN).await;
            assert_eq!(response.status(), 200, "key request");
            assert_eq!(response.body().len(), 16, "AES-128 key length");
            println!("AES-128 key fetched");
        }
    }

    /// 离线回归：不再依赖带 auth_key 时效的真实上游地址（旧地址已过期，会 403）。
    /// 与真实播放列表同构：带签名的分片地址 + 加密 KEY + 相对路径分片。
    #[test]
    fn playlist_rewrite_works() {
        let base = "https://cdn.example/videos5/abc/abc.m3u8?auth_key=9999999999-0-0-deadbeef&v=3&via=hgdj";
        let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin?auth_key=9999999999-0-0-deadbeef\"\n#EXTINF:4,\nseg-1.ts?auth_key=9999999999-0-0-deadbeef\n";
        let body = rewrite_playlist(base, text, LOCAL_ORIGIN, None);

        assert!(body.contains("#EXTM3U"), "not a playlist: {body}");
        assert!(
            body.contains(&format!("{LOCAL_ORIGIN}/seg?u=")),
            "segments not rewritten: {body}"
        );
        // 分片必须绝对化到源站，并保留签名查询串。
        assert!(
            body.contains("https%3A%2F%2Fcdn%2Eexample%2Fvideos5%2Fabc%2Fseg%2D1%2Ets%3Fauth%5Fkey%3D"),
            "segment not absolutized with query: {body}"
        );
        // 加密 KEY 也要走本地代理，否则 hls.js 会直接打源站被 CORS 拦住。
        assert!(
            body.contains("URI=\"") && body.contains("%2Fkey%2Ebin%3Fauth%5Fkey%3D"),
            "key uri not rewritten: {body}"
        );
        assert!(!body.contains("URI=\"key.bin"), "key uri left relative");
    }

    /// 离线回归：用已知明文 + 项目内置 key/IV 构造密文，验证解密、去填充与类型识别。
    /// 真实封面抓取那条仍保留为 `#[ignore]` 联网测试。
    #[test]
    fn cover_decrypt_roundtrip() {
        use aes::cipher::BlockEncrypt;

        let plain = b"\xFF\xD8\xFF\xE0cover-payload-for-test".to_vec();
        let mut buf = plain.clone();
        let pad = 16 - plain.len() % 16;
        buf.extend(std::iter::repeat_n(pad as u8, pad));

        let cipher = Aes128::new_from_slice(IMG_KEY).expect("key");
        let mut prev = [0u8; 16];
        prev.copy_from_slice(IMG_IV);
        let mut encrypted = Vec::with_capacity(buf.len());
        for chunk in buf.chunks(16) {
            let mut block = [0u8; 16];
            block.copy_from_slice(chunk);
            for i in 0..16 {
                block[i] ^= prev[i];
            }
            let mut out_block = block;
            cipher.encrypt_block((&mut out_block).into());
            encrypted.extend_from_slice(&out_block);
            prev = out_block;
        }

        let decrypted = aes_cbc_decrypt(&encrypted).expect("decrypt");
        let stripped = strip_padding(decrypted);
        assert_eq!(stripped, plain);
        assert_eq!(image_kind(&stripped), Some("image/jpeg"));
    }

    /// 联网测试：默认跳过。封面地址带时效签名，不能硬编码进仓库，
    /// 需要用当次上游返回的地址显式传入：
    /// `HGHUB_TEST_COVER_URL='https://…?auth_key=…' cargo test --lib -- --ignored`
    #[tokio::test]
    #[ignore = "联网测试：需要 HGHUB_TEST_COVER_URL，手动用 --ignored 运行"]
    async fn cover_decrypt_works() {
        let url = std::env::var("HGHUB_TEST_COVER_URL")
            .expect("需要设置 HGHUB_TEST_COVER_URL 为当前有效的封面地址");
        match load_image(&url).await {
            Ok((kind, bytes)) => {
                println!("kind={kind} len={}", bytes.len());
                assert!(kind.starts_with("image/"));
            }
            Err(e) => panic!("image failed: {e}"),
        }
    }
}
