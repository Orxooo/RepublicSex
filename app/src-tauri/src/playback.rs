//! Retrieve playback addresses from the current upstream playback endpoint.

use serde_json::{json, Value};

pub async fn episode(origin: &str, id: i64, ep: u32, token: Option<&str>) -> Result<Value, String> {
    if id <= 0 || ep == 0 {
        return Err("无效的剧集编号".into());
    }
    if token.is_some() && crate::network_policy::strict_security() && !crate::net::trusted_auth_origin(origin) {
        return Err("镜像线路仅供游客浏览；请切换到固定线路".into());
    }
    let path = format!("/api/videos/{id}/episodes/{ep}/playback");
    let response = crate::net::post_playback(origin, &path, token).await?;
    if response.get("status").and_then(Value::as_i64) != Some(1) {
        return Err(response.get("msg").and_then(Value::as_str).filter(|s| !s.is_empty())
            .unwrap_or("获取播放地址失败").to_string());
    }
    playback_info(response.get("data").ok_or("缺少播放信息")?, id, ep)
}

fn playback_info(data: &Value, id: i64, ep: u32) -> Result<Value, String> {
    let response_id = data.get("id").and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()));
    let response_ep = data.get("ep").and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()));
    if response_id != Some(id) || response_ep != Some(ep as u64)
        || data.get("manifest_method").and_then(Value::as_str) != Some("GET")
    {
        return Err("播放信息与剧集不匹配".into());
    }
    let main = data.pointer("/streams/main").and_then(Value::as_str)
        .filter(|s| !s.is_empty()).ok_or("暂无播放地址")?;
    crate::network_policy::parse_target(main)?;
    let video_url = crate::media::register_playback(main, data.get("cdn"))?;
    Ok(json!({ "id": id, "ep_num": ep, "duration": 0, "title": "", "video_url": video_url }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_playback_payload_for_another_episode() {
        let data = json!({"id":"323", "ep":2, "manifest_method":"GET", "streams":{"main":"https://cdn.example/v.m3u8"}});
        assert!(playback_info(&data, 323, 1).is_err());
    }
}
