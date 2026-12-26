use futures_util::{stream::FuturesUnordered, StreamExt};
use std::{future::Future, time::Duration};

pub(crate) const AUTO_LINES: &[&str] = &[
    "https://huangguoai.com",
    "https://huangguoai.ai",
    "https://hg.45678.eu.org",
    "https://hg1.45678.eu.org",
    "https://sp1.45678.eu.org",
];

pub(crate) fn guest_with_backup(origin: &str) -> bool {
    !crate::net::trusted_auth_origin(origin) && AUTO_LINES.windows(2).any(|pair| pair[0] == origin)
}

#[derive(Clone, Copy)]
pub(crate) enum Recovery {
    Ordered,
    GuestFeed(Duration),
    AutomaticPlayback,
}

impl Recovery {
    pub(crate) fn eligible(self, error: &str) -> bool {
        line_failure(error)
            || (matches!(self, Recovery::GuestFeed(_)) && error == crate::network_policy::ADDRESS_DENIED)
    }
}

pub(crate) async fn recover<T, H, HFut, R, RFut>(
    origin: &str,
    original_error: String,
    mode: Recovery,
    healthy: H,
    mut read: R,
) -> Result<(String, T), String>
where
    H: FnOnce(String) -> HFut,
    HFut: Future<Output = bool>,
    R: FnMut(String) -> RFut,
    RFut: Future<Output = Result<T, String>>,
{
    // The first published catalog mirror also serves the anonymous feed,
    // episode list and playback endpoint. Fixed and manual choices stay first.
    let catalog = crate::catalog::CATALOG_MIRRORS[0];
    let mut lines = AUTO_LINES.to_vec();
    if (matches!(mode, Recovery::GuestFeed(_)) && crate::net::trusted_auth_origin(origin))
        || (origin == catalog && crate::net::automatic_guest(origin))
    {
        lines.insert(3, catalog);
    }
    let Some(index) = lines.iter().position(|candidate| *candidate == origin) else {
        return Err(original_error);
    };
    // A denied DNS answer stays denied. Do not probe the rejected host again.
    if !mode.eligible(&original_error)
        || (original_error != crate::network_policy::ADDRESS_DENIED && healthy(origin.to_owned()).await)
    {
        return Err(original_error);
    }
    let later = &lines[index + 1..];
    if let Recovery::GuestFeed(delay) = mode {
        // Only the anonymous mirrors may overlap. Polling these futures here
        // cancels the remaining reads as soon as one usable feed arrives.
        let mut pending = FuturesUnordered::new();
        for &candidate in later {
            if crate::net::trusted_auth_origin(candidate) {
                if let Ok(value) = read(candidate.to_owned()).await {
                    return Ok((candidate.to_owned(), value));
                }
                continue;
            }
            let request = read(candidate.to_owned());
            pending.push(async move { (candidate, request.await) });
            if let Ok(Some((winner, Ok(value)))) = tokio::time::timeout(delay, pending.next()).await {
                return Ok((winner.to_owned(), value));
            }
        }
        while let Some((winner, result)) = pending.next().await {
            if let Ok(value) = result {
                return Ok((winner.to_owned(), value));
            }
        }
        return Err(original_error);
    }

    // An automatic feed winner can be the last mirror. The others may still
    // serve its episode, even if their feed requests were slower.
    let earlier = lines[..index].iter().filter(|url| {
        matches!(mode, Recovery::AutomaticPlayback) && !crate::net::trusted_auth_origin(url)
    });
    for &candidate in later.iter().chain(earlier) {
        if let Ok(value) = read(candidate.to_owned()).await {
            return Ok((candidate.to_owned(), value));
        }
    }
    Err(original_error)
}

pub(crate) fn line_failure(error: &str) -> bool {
    if let Some(status) = error
        .strip_prefix("HTTP ")
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.parse::<u16>().ok())
    {
        return status == 404 || (500..=599).contains(&status);
    }
    let lower = error.to_ascii_lowercase();
    error.contains("DNS")
        || error.contains("请求超时")
        || lower.contains("error sending request")
        || lower.contains("connection")
        || lower.contains("timed out")
        || lower.contains("tunnel")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn failed_line_tries_following_entries_in_order_until_a_request_succeeds() {
        let tried = Arc::new(Mutex::new(Vec::new()));
        let calls = tried.clone();
        let result = recover(
            "https://huangguoai.com",
            "HTTP 503 Service Unavailable".into(),
            Recovery::Ordered,
            |_| async { false },
            move |origin| {
                calls.lock().unwrap().push(origin.clone());
                async move {
                    if origin == "https://hg1.45678.eu.org" {
                        Ok("video list")
                    } else {
                        Err("not available".to_string())
                    }
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(result, ("https://hg1.45678.eu.org".into(), "video list"));
        assert_eq!(
            *tried.lock().unwrap(),
            vec![
                "https://huangguoai.ai",
                "https://hg.45678.eu.org",
                "https://hg1.45678.eu.org",
            ]
        );
    }

    #[tokio::test]
    async fn business_errors_and_healthy_or_custom_lines_are_not_switched() {
        for (origin, error, healthy) in [
            ("https://huangguoai.com", "401", false),
            ("https://huangguoai.com", "HTTP 404 Not Found", true),
            ("https://huangguoai.com", "剧集不存在", false),
            ("https://huangguoai.com", "HTTP 503", true),
            ("https://my-mirror.example", "请求超时", false),
        ] {
            let result = recover(
                origin,
                error.into(),
                Recovery::Ordered,
                move |_| async move { healthy },
                |_| async { Ok::<_, String>("unexpected switch") },
            )
            .await;
            assert_eq!(result.unwrap_err(), error, "{origin}: {error}");
        }
    }

    #[tokio::test]
    async fn missing_api_gateway_falls_back_but_a_missing_item_does_not() {
        let switched = recover(
            "https://huangguoai.ai",
            "HTTP 404 Not Found".into(),
            Recovery::Ordered,
            |_| async { false },
            |_| async { Ok::<_, String>("feed") },
        ).await.unwrap();
        assert_eq!(switched, ("https://hg.45678.eu.org".into(), "feed"));

        let missing_item = recover(
            "https://huangguoai.ai",
            "HTTP 404 Not Found".into(),
            Recovery::Ordered,
            |_| async { true },
            |_| async { Ok::<_, String>("unexpected switch") },
        ).await;
        assert_eq!(missing_item.unwrap_err(), "HTTP 404 Not Found");
    }

    #[test]
    fn only_builtin_guest_mirrors_with_a_successor_get_a_short_playback_deadline() {
        assert!(!guest_with_backup(AUTO_LINES[0]));
        assert!(!guest_with_backup(AUTO_LINES[1]));
        assert!(guest_with_backup(AUTO_LINES[2]));
        assert!(guest_with_backup(AUTO_LINES[3]));
        assert!(!guest_with_backup(AUTO_LINES[4]));
        assert!(!guest_with_backup("https://example.org"));
    }

    #[tokio::test]
    async fn stalled_guest_feed_can_use_the_next_mirror_without_waiting_for_a_timeout() {
        let result = recover(
            AUTO_LINES[1],
            "请求超时".into(),
            Recovery::GuestFeed(Duration::from_millis(5)),
            |_| async { false },
            |candidate| async move {
                if candidate == AUTO_LINES[2] {
                    std::future::pending().await
                } else {
                    Ok::<_, String>("feed")
                }
            },
        );
        let (origin, _) = tokio::time::timeout(Duration::from_secs(1), result).await.unwrap().unwrap();
        assert_eq!(origin, crate::catalog::CATALOG_MIRRORS[0]);
    }

    #[tokio::test]
    async fn a_failed_secondary_does_not_cancel_the_preferred_guest_mirror() {
        let (origin, _) = recover(
            AUTO_LINES[1],
            "请求超时".into(),
            Recovery::GuestFeed(Duration::from_millis(5)),
            |_| async { false },
            |candidate| async move {
                if candidate != AUTO_LINES[2] { return Err("unavailable".to_string()); }
                tokio::time::sleep(Duration::from_millis(30)).await;
                Ok("feed")
            },
        ).await.unwrap();
        assert_eq!(origin, AUTO_LINES[2]);
    }

    #[tokio::test]
    async fn blocked_guest_feed_skips_that_host_without_reprobing_it() {
        use crate::network_policy::ADDRESS_DENIED;
        assert!(!Recovery::Ordered.eligible(ADDRESS_DENIED));
        assert!(!Recovery::AutomaticPlayback.eligible(ADDRESS_DENIED));
        let mode = Recovery::GuestFeed(Duration::from_millis(5));
        let (winner, _) = recover(
            AUTO_LINES[0],
            ADDRESS_DENIED.into(),
            mode,
            |_| async { panic!("the rejected address must not be probed") },
            |candidate| async move {
                assert_eq!(candidate, AUTO_LINES[1]);
                Ok::<_, String>("ready")
            },
        ).await.unwrap();
        assert_eq!(winner, AUTO_LINES[1]);

        let custom = recover(
            "https://custom.example",
            ADDRESS_DENIED.into(),
            mode,
            |_| async { false },
            |_| async { Ok::<_, String>("unreachable") },
        ).await;
        assert_eq!(custom.unwrap_err(), ADDRESS_DENIED);
    }

    #[tokio::test]
    async fn guest_feed_stops_launching_requests_after_a_fast_success() {
        let (origin, _) = recover(
            AUTO_LINES[1],
            "HTTP 503".into(),
            Recovery::GuestFeed(Duration::from_secs(1)),
            |_| async { false },
            |candidate| async move {
                assert_eq!(candidate, AUTO_LINES[2]);
                Ok::<_, String>("ready")
            },
        ).await.unwrap();
        assert_eq!(origin, AUTO_LINES[2]);
    }

    #[tokio::test]
    async fn third_guest_can_win_while_both_earlier_feeds_are_pending() {
        let result = recover(
            AUTO_LINES[1],
            "HTTP 503".into(),
            Recovery::GuestFeed(Duration::from_millis(5)),
            |_| async { false },
            |candidate| async move {
                if candidate == AUTO_LINES[3] {
                    Ok::<_, String>("ready")
                } else {
                    std::future::pending().await
                }
            },
        );
        let (origin, _) = tokio::time::timeout(Duration::from_secs(1), result).await.unwrap().unwrap();
        assert_eq!(origin, AUTO_LINES[3]);
    }

    #[tokio::test]
    async fn only_automatic_playback_can_return_to_an_earlier_guest() {
        for mode in [Recovery::Ordered, Recovery::AutomaticPlayback] {
            let tried = Arc::new(Mutex::new(Vec::new()));
            let calls = tried.clone();
            let result = recover(
                AUTO_LINES[4],
                "请求超时".into(),
                mode,
                |_| async { false },
                move |candidate| {
                    calls.lock().unwrap().push(candidate.clone());
                    async move {
                        if candidate == AUTO_LINES[2] { Err("timeout".into()) } else { Ok("stream") }
                    }
                },
            ).await;
            let calls = tried.lock().unwrap();
            if matches!(mode, Recovery::Ordered) {
                assert!(result.is_err());
                assert!(calls.is_empty());
            } else {
                assert_eq!(result.unwrap().0, AUTO_LINES[3]);
                assert_eq!(calls.as_slice(), &AUTO_LINES[2..4]);
            }
        }
    }

    #[tokio::test]
    async fn exhausted_entries_return_the_original_failure() {
        let tried = Arc::new(Mutex::new(Vec::new()));
        let calls = tried.clone();
        let result = recover(
            "https://hg1.45678.eu.org",
            "请求超时".into(),
            Recovery::Ordered,
            |_| async { false },
            move |origin| {
                calls.lock().unwrap().push(origin);
                async { Err::<(), _>("backup unavailable".into()) }
            },
        )
        .await;
        assert_eq!(result.unwrap_err(), "请求超时");
        assert_eq!(*tried.lock().unwrap(), vec!["https://sp1.45678.eu.org"]);
    }
}
