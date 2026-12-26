//! Public catalog pages supply sections and ranking order absent from the JSON feed.
//! Return only structured fields to the WebView. Never render remote markup or send a session.
use crate::{failover::AUTO_LINES, lines, net, network_policy};
use dom_query::{Document, Selection};
use serde_json::{json, Value};
use std::time::Duration;

pub fn category_path(cate: &str, page: u32, size: u32, sort: Option<&str>) -> Result<String, String> {
    if !matches!(cate, "ai-duanju" | "ai-manju") {
        return Err("频道不可用".into());
    }
    let sort = match sort {
        Some("latest") => "latest",
        Some("hot") | None => "hot",
        _ => return Err("频道排序方式无效".into()),
    };
    Ok(format!("/api/videos/category/{cate}?page={page}&size={size}&sort={sort}"))
}

fn valid_slug(slug: &str) -> bool {
    !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn section_path(section: &str, page: u32) -> Result<String, String> {
    let prefix = match section {
        "newest" | "original" | "original/manju" | "original/duanju" => section.to_owned(),
        _ => {
            let slug = section.strip_prefix("topic/").filter(|s| valid_slug(s)).ok_or("专题无效")?;
            format!("topics/{slug}")
        }
    };
    match page {
        0 => Err("页码无效".into()),
        1 if section == "newest" => Ok("/newest".into()),
        1 => Ok(format!("/{prefix}/")),
        _ => Ok(format!("/{prefix}/{page}/")),
    }
}

// Published guest catalog hosts from publish.js on 2026-12-26. The directory
// itself can time out on a connection where both catalog hosts are reachable.
pub(crate) const CATALOG_MIRRORS: [&str; 2] = ["https://thu.urmzmurai.cc", "https://thu.neczdwfwj.cc"];

// Category shelves load together. Share one anonymous publication lookup, separate from the API line.
static GUEST_SITES: tokio::sync::OnceCell<Vec<String>> = tokio::sync::OnceCell::const_new();

async fn guest_sites() -> Result<&'static [String], String> {
    let lookup = GUEST_SITES.get_or_try_init(|| async {
        let published = lines::mirrors().await?;
        let sites = published["items"].as_array().into_iter().flatten()
            .filter_map(|item| net::normalize_base(item["url"].as_str()?))
            .filter(|site| !CATALOG_MIRRORS.contains(&site.as_str()))
            .take(2).collect();
        Ok::<_, String>(sites)
    });
    let sites = tokio::time::timeout(Duration::from_secs(5), lookup)
        .await.map_err(|_| "目录镜像请求超时")??;
    Ok(sites)
}

async fn page_html(origin: &str, path: &str) -> Result<String, String> {
    let response = net::get(&format!("{origin}{path}"), Duration::from_secs(4),
        Some("text/html"), Some(&format!("{origin}/"))).await?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    response.text().await.map_err(|e| net::err_text(&e.without_url()))
}

// A working JSON API may return a 404 or an unrelated 200 page for the HTML catalog.
// Only retry the same validated path, and never send an account token or change the API line.
async fn public_page<T>(origin: &str, path: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<T, String> {
    let load = async |base: &str| parse(&page_html(base, path).await?);
    if !AUTO_LINES.contains(&origin) {
        return load(origin).await;
    }
    let error = match load(net::DEFAULT_BASE).await {
        Ok(data) => return Ok(data),
        Err(error) => error,
    };
    for site in CATALOG_MIRRORS {
        if let Ok(data) = load(site).await {
            return Ok(data);
        }
    }
    if let Ok(sites) = guest_sites().await {
        for site in sites {
            if let Ok(data) = load(site).await {
                return Ok(data);
            }
        }
    }
    Err(error)
}

fn text(el: &Selection<'_>, selector: &str) -> String {
    el.select_single(selector).text().trim().to_string()
}

fn labels(el: &Selection<'_>, selector: &str) -> Vec<String> {
    el.select(selector).iter().map(|s| s.text().trim().to_string())
        .filter(|label| !label.is_empty()).collect()
}

fn cover(el: &Selection<'_>) -> Option<String> {
    let raw = el.select_single("img[data-src]").attr("data-src")?;
    network_policy::parse_target(&raw).ok().map(|url| url.to_string())
}

fn count(raw: &str) -> Option<u64> {
    let digits = raw.trim_start_matches(|c: char| !c.is_ascii_digit());
    digits.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

fn magnitude(raw: &str) -> Option<u64> {
    let scale = if raw.ends_with(['W', 'w', '万']) { 10_000.0 }
        else if raw.ends_with('亿') { 100_000_000.0 } else { 1.0 };
    let n: f64 = raw.trim_end_matches(['W', 'w', '万', '亿']).parse().ok()?;
    Some((n * scale).round() as u64)
}

fn video_id(card: &Selection<'_>) -> Option<u64> {
    let href = card.select_single("a[href^='/video/']").attr("href")?;
    href.strip_prefix("/video/")?.trim_end_matches('/').parse().ok()
}

fn page_count(list: &Selection<'_>) -> u32 {
    list.select_single(".hg-pager__jump").attr("data-pages")
        .or_else(|| list.select_single(".hg-pager__jump-input").attr("max"))
        .and_then(|x| x.parse().ok())
        .or_else(|| list.select(".hg-pager__page").iter()
            .filter_map(|p| p.text().trim().parse::<u32>().ok()).max())
        .unwrap_or(1)
}

fn parse_list(html: &str, page: u32) -> Result<Value, String> {
    let doc = Document::from(html);
    let list = doc.select_single(".hg-list-page");
    let grid = list.select_single(".hg-card-grid");
    let current = text(&list, ".hg-pager__page.is-active").parse().unwrap_or(1);
    if current != page {
        return Err("未找到指定页".into());
    }

    let mut items = Vec::new();
    for card in grid.select(".hg-drama-card").iter() {
        let Some(id) = video_id(&card) else { continue };
        let title = text(&card, ".hg-drama-card__title");
        if title.is_empty() { continue; }
        let episodes = text(&card, ".hg-drama-card__episode");
        let episode_count = count(&episodes).unwrap_or_default();
        let finished = episodes.starts_with('全') || episodes.contains("完结");
        let original = card.select(".hg-drama-card__badge").iter().any(|b| b.text().trim() == "原创");
        let new_at = card.select_single("[data-new-at]").attr("data-new-at").and_then(|t| t.parse::<u64>().ok());
        items.push(json!({
            "id":id, "title":title, "cover":cover(&card).unwrap_or_default(),
            "tags":labels(&card, ".hg-drama-card__tags a"),
            "score":text(&card, ".hg-drama-card__score").trim_end_matches('分').parse::<f64>().unwrap_or_default(),
            "episode_count":episode_count, "total_episodes":if finished { episode_count } else { 0 },
            "is_finished":finished, "is_original":u8::from(original), "new_at":new_at,
            "hot":magnitude(&text(&card, ".hg-drama-card__views")).unwrap_or_default(),
            "like_count":0, "collect_count":0, "comment_count":0
        }));
    }
    if items.is_empty() {
        return Err("未能读取片单，请稍后刷新".into());
    }
    let pages = page_count(&list);
    let total = grid.attr("data-panel-total").and_then(|x| x.parse().ok())
        .or_else(|| count(&text(&list, ".hg-page-header__extra"))).unwrap_or(items.len() as u64);
    Ok(json!({"pagination":{"page":page,"pages":pages,"size":items.len(),"total":total},"items":items}))
}

pub async fn discover(origin: &str, section: &str, page: u32) -> Result<Value, String> {
    let path = section_path(section, page)?;
    public_page(origin, &path, |html| parse_list(html, page)).await
}

fn parse_topics(html: &str) -> Result<(Vec<Value>, u32), String> {
    let doc = Document::from(html);
    let list = doc.select_single(".hg-list-page");
    let topics: Vec<Value> = list.select(".hg-topic-grid a.hg-topic-card").iter().filter_map(|card| {
        let href = card.attr("href")?;
        let slug = href.strip_prefix("/topics/")?.trim_end_matches('/');
        let title = text(&card, ".hg-topic-card__title");
        if !valid_slug(slug) || title.is_empty() { return None; }
        Some(json!({"slug":slug,"title":title,"cover":cover(&card)}))
    }).collect();
    if topics.is_empty() { return Err("未能读取专题".into()); }
    Ok((topics, page_count(&list)))
}

async fn topics(origin: &str) -> Result<Vec<Value>, String> {
    let (mut items, pages) = public_page(origin, "/topics/", parse_topics).await?;
    for p in 2..=pages {
        let path = format!("/topics/page/{p}/");
        let Ok((more, _)) = public_page(origin, &path, parse_topics).await else { break };
        items.extend(more);
    }
    Ok(items)
}

pub async fn discovery(origin: &str) -> Result<Value, String> {
    let tags = public_page(origin, "/", |html| {
        let doc = Document::from(html);
        let tags = labels(&doc.select("body"), ".hg-tagrow__item");
        if tags.is_empty() { return Err("未能读取题材".into()); }
        Ok(tags)
    });
    let (tags, topics) = tokio::join!(tags, topics(origin));
    let tags = tags.unwrap_or_default();
    let topics = topics.unwrap_or_default();
    if tags.is_empty() && topics.is_empty() {
        return Err("未能读取题材和专题，请稍后刷新".into());
    }
    Ok(json!({"tags":tags,"topics":topics}))
}

fn parse_hot(html: &str) -> Result<Value, String> {
    let doc = Document::from(html);
    let mut items = Vec::new();
    for row in doc.select(".hg-rank-page--hot .hg-rank-item").iter() {
        let id = video_id(&row).ok_or("热播榜缺少影片编号")?;
        let episodes = text(&row, ".hg-rank-item__ep");
        let title = text(&row, ".hg-rank-item__title");
        let heat = magnitude(&text(&row, ".hg-rank-item__heat-value")).ok_or("热播榜缺少热度")?;
        if title.is_empty() { return Err("热播榜缺少标题".into()); }
        items.push(json!({
            "video_id":id, "title":title, "rank":items.len()+1,
            "cover":cover(&row).unwrap_or_default(),
            "tags":labels(&row, ".hg-rank-item__tags a"),
            "cate_name":text(&row, ".hg-rank-item__tags > span:first-child"),
            "score":text(&row, ".hg-rank-item__score").trim_end_matches('分').parse::<f64>().unwrap_or_default(),
            "episode_count":count(&episodes).unwrap_or_default(),
            "is_finished":episodes.starts_with('全') || episodes.contains("完结"),
            "metric_label":text(&row, ".hg-rank-item__heat-label"), "metric_value":heat
        }));
    }
    if items.is_empty() { return Err("未能读取热播榜".into()); }
    Ok(json!({"items":items,"type":"hot","source":"web"}))
}

pub async fn hot_rank(origin: &str) -> Result<Value, String> {
    public_page(origin, "/ranks/hot/", parse_hot).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_routes_keep_topic_links_relative_and_sort_on_the_server() {
        assert_eq!(category_path("ai-duanju", 2, 8, Some("latest")).unwrap(),
            "/api/videos/category/ai-duanju?page=2&size=8&sort=latest");
        assert_eq!(section_path("topic/favorites-1", 2).unwrap(), "/topics/favorites-1/2/");
        assert_eq!(section_path("original", 1).unwrap(), "/original/");
        assert!(section_path("topic/../api", 1).is_err());
        assert!(category_path("ai-manju", 1, 8, Some("score")).is_err());
    }

    #[test]
    fn catalog_excludes_unrelated_cards_and_keeps_paging_metadata() {
        let html = r#"<div class="hg-card-grid"><div class="hg-drama-card"><a href="/video/1/">Side</a></div></div>
        <section class="hg-list-page"><span class="hg-page-header__extra">共 80 部</span>
        <div class="hg-card-grid"><div class="hg-drama-card">
        <a href="/video/33/"><img data-src="https://example.org/image.jpg?x=1&amp;y=2"></a>
        <span class="hg-drama-card__episode">全15集</span>
        <span class="hg-drama-card__views">2.1w</span>
        <h3 class="hg-drama-card__title"><a>A &amp; B</a></h3>
        </div></div>
        <span class="hg-pager__page is-active">2</span>
        <input class="hg-pager__jump-input" max="3"></section>"#;
        let data = parse_list(html, 2).unwrap();
        assert_eq!(data["pagination"]["total"], 80);
        assert_eq!(data["pagination"]["pages"], 3);
        assert_eq!(data["items"].as_array().unwrap().len(), 1);
        let first = &data["items"][0];
        assert_eq!(first["id"], 33);
        assert_eq!(first["title"], "A & B");
        assert_eq!(first["cover"], "https://example.org/image.jpg?x=1&y=2");
        assert_eq!(first["episode_count"], 15);
        assert_eq!(first["hot"], 21_000);
        assert!(parse_list(html, 1).is_err());
    }

    #[test]
    fn pagination_supports_current_catalog_and_topic_markup() {
        let html = r#"<div class="hg-pager__jump" data-pages="81"></div>
            <input class="hg-pager__jump-input" value="1">"#;
        assert_eq!(page_count(&Document::from(html).select("body")), 81);
        let html = r#"<span class="hg-pager__page is-active">1</span>
            <a class="hg-pager__page" href="/topics/page/2/">2</a>"#;
        assert_eq!(page_count(&Document::from(html).select("body")), 2);
        assert!(parse_topics("<html><body>unrelated</body></html>").is_err());
    }

    #[test]
    fn hot_ranks_follow_page_order_and_handle_compact_heat_values() {
        let html = r#"<section class="hg-rank-page--hot">
        <div class="hg-rank-item"><a href="/video/77/" class="hg-rank-item__title">A</a>
            <span class="hg-rank-item__heat-value">40.1W</span></div>
        <div class="hg-rank-item"><a href="/video/55/" class="hg-rank-item__title">B</a>
            <span class="hg-rank-item__heat-value">988</span></div></section>"#;
        let data = parse_hot(html).unwrap();
        assert_eq!(data["items"][0]["video_id"], 77);
        assert_eq!(data["items"][0]["metric_value"], 401_000);
        assert_eq!(data["items"][1]["rank"], 2);
        assert!(parse_hot("<html></html>").is_err());
    }

    #[tokio::test]
    #[ignore = "Reads sorted category lists on the default line"]
    async fn live_category_sort() {
        for cate in ["ai-duanju", "ai-manju"] {
            for sort in ["latest", "hot"] {
                let path = category_path(cate, 1, 8, Some(sort)).unwrap();
                let data = net::edge(net::DEFAULT_BASE, "GET", &path, None, None).await.unwrap();
                let count = data["items"].as_array().unwrap().len();
                println!("{cate} {sort}: count={count}");
                assert!(count > 0);
            }
        }
    }

    #[tokio::test]
    #[ignore = "Reads the published guest catalog without changing the selected line"]
    async fn live_catalog_on_guest() {
        let previous = net::base();
        let origin = &guest_sites().await.unwrap()[0];
        let (data, list, rank) = tokio::join!(
            discovery(origin), discover(origin, "newest", 1), hot_rank(origin)
        );
        let data = data.unwrap();
        let list = list.unwrap();
        let rank = rank.unwrap();
        let tags = data["tags"].as_array().unwrap().len();
        let topics = data["topics"].as_array().unwrap().len();
        let ranks = rank["items"].as_array().unwrap().len();
        println!("guest: tags={tags} topics={topics} ranks={ranks} paging={}", list["pagination"]);
        assert!(tags > 0 && topics > 0 && ranks > 0);
        assert!(list["pagination"]["pages"].as_u64().unwrap() > 1);
        assert_eq!(net::base(), previous);
    }

    #[tokio::test]
    #[ignore = "Reads the public catalog with a built-in JSON backup selected"]
    async fn live_catalog() {
        let origin = AUTO_LINES[2];
        let (meta, ranks, first, next, originals) = tokio::join!(
            discovery(origin), hot_rank(origin), discover(origin, "newest", 1),
            discover(origin, "newest", 2), discover(origin, "original", 1)
        );
        let meta = meta.unwrap();
        let tags = meta["tags"].as_array().unwrap();
        let topics = meta["topics"].as_array().unwrap();
        println!("tags={} topics={}", tags.len(), topics.len());
        assert!(!tags.is_empty() && !topics.is_empty());
        let topic = format!("topic/{}", topics[0]["slug"].as_str().unwrap());
        let topic = discover(origin, &topic, 1).await.unwrap();
        let ranks = ranks.unwrap();
        let first = first.unwrap();
        let next = next.unwrap();
        let originals = originals.unwrap();
        for (name, data) in [("newest", &first), ("page2", &next), ("original", &originals),
                             ("topic", &topic), ("hot", &ranks)] {
            let items = data["items"].as_array().unwrap();
            println!("{name}: count={} paging={}", items.len(), data["pagination"]);
            assert!(!items.is_empty());
            assert!(items.iter().all(|item| item["cover"].as_str().is_some_and(|s| !s.is_empty())));
        }
        assert_ne!(first["items"][0]["id"], next["items"][0]["id"]);
        assert!(ranks["items"][0]["metric_value"].as_u64().unwrap() > 0);
    }
}
