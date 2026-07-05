use anyhow::{Result, Context};
use crate::models::{SearchResult, Track};
use scraper::{Html, Selector};
use log::{info, warn, error};

pub struct BugsSearch {
    client: reqwest::Client,
}

impl BugsSearch {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        Self { client }
    }

    pub async fn search(&self, query: &str, limit: usize) -> Result<SearchResult> {
        info!("[Bugs] Starting search for: '{}'", query);
        
        let url = format!(
            "https://music.bugs.co.kr/search?q={}&target=track",
            urlencode(query)
        );

        let resp = self.client
            .get(&url)
            .send()
            .await
            .with_context(|| format!("[Bugs] HTTP request failed for query: {}", query))?;
        
        let status = resp.status();
        info!("[Bugs] Response status: {}", status);
        
        if !status.is_success() {
            error!("[Bugs] Non-success status code: {}", status);
            return Ok(SearchResult {
                total: 0,
                tracks: vec![],
                source: "Bugs".into(),
                query: query.into(),
                error: Some(format!("Failed with status code: {}", status)),
            });
        }
        
        let html = resp.text().await
            .with_context(|| "[Bugs] Failed to read response body")?;
        
        info!("[Bugs] Received {} bytes", html.len());
        
        let tracks = self.parse(&html, limit);
        info!("[Bugs] Parsed {} tracks", tracks.len());

        Ok(SearchResult {
            total: tracks.len(),
            tracks,
            source: "Bugs".into(),
            query: query.into(),
            error: None,
        })
    }

    fn parse(&self, html: &str, limit: usize) -> Vec<Track> {
        let doc = Html::parse_document(html);
        let mut tracks = Vec::new();
        let mut idx = 0;

        let row_sel = Selector::parse("tr").unwrap();
        let title_sel = Selector::parse("a.trackInfo").unwrap_or_else(|_| Selector::parse("a").unwrap());
        let artist_sel = Selector::parse("p.artist a").unwrap_or_else(|_| Selector::parse("a").unwrap());
        let album_sel = Selector::parse("td a").unwrap_or_else(|_| Selector::parse("a").unwrap());

        for row in doc.select(&row_sel) {
            if idx >= limit { break; }

            let title = row.select(&title_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .unwrap_or_default();
            let artist = row.select(&artist_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .unwrap_or_default();
            let album = row.select(&album_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            if title.is_empty() || artist.is_empty() { continue; }

            let url = row.select(&title_sel).next()
                .and_then(|a| a.value().attr("href"))
                .map(|h| h.to_string())
                .unwrap_or_default();

            tracks.push(Track {
                id: idx,
                title,
                artist,
                album,
                duration: None,
                source: "Bugs".into(),
                url,
                cover_url: None,
                downloading: false,
                progress: 0,
                completed: false,
                error: None,
            });
            idx += 1;
        }
        
        if tracks.is_empty() {
            warn!("[Bugs] No tracks found. HTML selectors may need updating.");
        }
        
        tracks
    }
}

fn urlencode(s: &str) -> String {
    s.chars().map(|c| match c {
        'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
        _ => format!("%{:02X}", c as u32),
    }).collect()
}
