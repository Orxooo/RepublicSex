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

pub(crate) async fn recover<T, H, HFut, R, RFut>(
    origin: &str,
    original_error: String,
    guest_feed_delay: Option<Duration>,
    healthy: H,
    mut read: R,
) -> Result<(String, T), String>
where
    H: FnOnce(String) -> HFut,
    HFut: Future<Output = bool>,
    R: FnMut(String) -> RFut,
    RFut: Future<Output = Result<T, String>>,
{
    let Some(index) = AUTO_LINES.iter().position(|candidate| *candidate == origin) else {
        return Err(original_error);
    };
    if !line_failure(&original_error) || healthy(origin.to_string()).await {
        return Err(original_error);
    }
    let mut remaining = &AUTO_LINES[index + 1..];
    while let Some((&candidate, rest)) = remaining.split_first() {
        remaining = rest;
        let current = read(candidate.to_owned());
        tokio::pin!(current);
        // Give the preferred guest mirror a head start. Keep it alive if the
        // next one fails, and drop the other future as soon as one succeeds.
        if let (Some(delay), Some((&next, tail))) = (guest_feed_delay, rest.split_first()) {
            if !crate::net::trusted_auth_origin(candidate) && !crate::net::trusted_auth_origin(next) {
                match tokio::time::timeout(delay, &mut current).await {
                    Ok(Ok(value)) => return Ok((candidate.to_owned(), value)),
                    Ok(Err(_)) => continue,
                    Err(_) => {
                        remaining = tail;
                        tokio::select! {
                            biased;
                            Ok(value) = &mut current => return Ok((candidate.to_owned(), value)),
                            Ok(value) = read(next.to_owned()) => return Ok((next.to_owned(), value)),
                            else => continue,
                        }
                    }
                }
            }
        }
        if let Ok(value) = current.await {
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
            None,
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
                None,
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
            None,
            |_| async { false },
            |_| async { Ok::<_, String>("feed") },
        ).await.unwrap();
        assert_eq!(switched, ("https://hg.45678.eu.org".into(), "feed"));

        let missing_item = recover(
            "https://huangguoai.ai",
            "HTTP 404 Not Found".into(),
            None,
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
            Some(Duration::from_millis(5)),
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
        assert_eq!(origin, AUTO_LINES[3]);
    }

    #[tokio::test]
    async fn a_failed_secondary_does_not_cancel_the_preferred_guest_mirror() {
        let (origin, _) = recover(
            AUTO_LINES[1],
            "请求超时".into(),
            Some(Duration::from_millis(5)),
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
    async fn exhausted_entries_return_the_original_failure() {
        let tried = Arc::new(Mutex::new(Vec::new()));
        let calls = tried.clone();
        let result = recover(
            "https://hg1.45678.eu.org",
            "请求超时".into(),
            None,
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
