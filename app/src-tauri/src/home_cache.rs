//! Short-lived, local first page for anonymous launches. Signed cover and
//! playback URLs are deliberately absent from the serialized representation.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, time::Duration};

const TTL: Duration = Duration::from_secs(15 * 60);
pub const PAGE_SIZE: u32 = 16;

#[derive(Serialize, Deserialize)]
struct Card {
    id: i64,
    title: String,
    episode_count: Option<u32>,
    total_episodes: Option<u32>,
    is_finished: Option<bool>,
    score: Option<f64>,
}

#[derive(Serialize, Deserialize)]
struct Page {
    items: Vec<Card>,
    pages: u32,
    total: u64,
    source: String,
}

fn supported(source: &str) -> bool {
    crate::failover::AUTO_LINES.contains(&source) || source == crate::catalog::CATALOG_MIRRORS[0]
}

#[derive(Default)]
pub struct HomeCache {
    file: Option<PathBuf>,
    revision: u64,
}

impl HomeCache {
    pub fn bind(&mut self, dir: PathBuf) {
        self.file = Some(dir.join("recommendations-v1.json"));
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clear(&mut self) {
        self.revision += 1;
        if let Some(file) = &self.file {
            let _ = fs::remove_file(file);
        }
    }

    pub fn read(&mut self) -> Option<(String, Value)> {
        let file = self.file.as_ref()?;
        let age = file.metadata().ok()?.modified().ok()?.elapsed().ok()?;
        if age >= TTL {
            self.clear();
            return None;
        }
        let page: Page = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        if !supported(&page.source)
            || page.items.is_empty()
            || page.items.len() > PAGE_SIZE as usize
            || page.items.iter().any(|card| card.id <= 0)
        {
            return None;
        }
        Some((
            page.source,
            json!({
                "cached": true,
                "items": page.items,
                "pagination": {"page": 1, "pages": page.pages, "size": PAGE_SIZE, "total": page.total}
            }),
        ))
    }

    pub fn save(&mut self, revision: u64, source: &str, data: &Value) {
        if self.revision != revision || !supported(source) {
            return;
        }
        let Some(file) = &self.file else { return };
        let Some(rows) = data["items"].as_array() else {
            return;
        };
        if rows.is_empty() || rows.len() > PAGE_SIZE as usize {
            self.clear();
            return;
        }
        let Ok(items) = rows
            .iter()
            .map(Card::deserialize)
            .collect::<Result<Vec<_>, _>>()
        else {
            return;
        };
        let pagination = &data["pagination"];
        let page = Page {
            total: pagination["total"].as_u64().unwrap_or(items.len() as u64),
            pages: pagination["pages"].as_u64().unwrap_or(1) as u32,
            source: source.to_string(),
            items,
        };
        if let (Some(dir), Ok(bytes)) = (file.parent(), serde_json::to_vec(&page)) {
            if fs::create_dir_all(dir).is_ok() {
                let _ = fs::write(file, bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_page_drops_urls_expires_and_respects_clear_during_a_request() {
        let dir = std::env::temp_dir().join(format!("republicsex-home-{}", std::process::id()));
        let mut cache = HomeCache::default();
        cache.bind(dir.clone());
        let origin = crate::catalog::CATALOG_MIRRORS[0];
        let feed = json!({"items":[{"id":13,"title":"Test","score":8.2,
            "cover":"https://example.com/a?auth_key=test","preview_url":"https://example.com/",
            "playback_endpoint":"/private","author":{"name":"test"}}],
            "pagination":{"pages":4,"total":60}});
        let revision = cache.revision();
        cache.save(revision, origin, &feed);
        let (source, hit) = cache.read().unwrap();
        assert_eq!(source, origin);
        assert_eq!(hit["items"][0]["id"], 13);
        assert_eq!(hit["pagination"]["pages"], 4);
        let file = cache.file.clone().unwrap();
        let raw = fs::read_to_string(&file).unwrap();
        for field in [
            "auth_key",
            "cover",
            "preview_url",
            "playback_endpoint",
            "author",
        ] {
            assert!(!raw.contains(field));
        }
        cache.clear();
        cache.save(revision, origin, &feed);
        assert!(cache.read().is_none());
        cache.save(cache.revision(), "https://custom.example", &feed);
        assert!(cache.read().is_none());
        cache.save(cache.revision(), origin, &feed);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - TTL)
            .unwrap();
        assert!(cache.read().is_none());
        assert!(!file.exists());
        let _ = fs::remove_dir(dir);
    }
}
