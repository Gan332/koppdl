use anyhow::{Result, Context};
use crate::models::{SearchResult, Track};
use regex::Regex;
use scraper::{Html, Selector};
use log::{info, warn, error};

pub struct MelonSearch {
    client: reqwest::Client,
}

impl MelonSearch {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        Self { client }
    }

    pub async fn search(&self, query: &str, limit: usize) -> Result<SearchResult> {
        info!("[Melon] Starting search for: '{}'", query);
        
        let url = format!(
            "https://www.melon.com/search/song/index.htm?q={}&section=song&sortGubu=D&sortGubuValue=1",
            urlencode(query)
        );

        let resp = self.client
            .get(&url)
            .send()
            .await
            .with_context(|| format!("[Melon] HTTP request failed for query: {}", query))?;
        
        let status = resp.status();
        info!("[Melon] Response status: {}", status);
        
        if !status.is_success() {
            error!("[Melon] Non-success status code: {}", status);
        Ok(SearchResult {
            total: 0,
            tracks: vec![],
            source: "Melon".into(),
            query: query.into(),
            error: Some(format!("Failed with status code: {}", status)),
        })
        }
        
        let html = resp.text().await
            .with_context(|| "[Melon] Failed to read response body")?;
        
        info!("[Melon] Received {} bytes", html.len());
        
        let tracks = self.parse(&html, limit);
        info!("[Melon] Parsed {} tracks", tracks.len());

        Ok(SearchResult {
            total: tracks.len(),
            tracks,
            source: "Melon".into(),
            query: query.into(),
            error: None,
        })
    }

    fn parse(&self, html: &str, limit: usize) -> Vec<Track> {
        let doc = Html::parse_document(html);
        let mut tracks = Vec::new();
        let mut idx = 0;

        let row_sel = Selector::parse("form#frm_defaultSearchSong div tbody tr")
            .unwrap_or_else(|_| Selector::parse("tr").unwrap());
        let title_sel = Selector::parse("div.ellipsis.rank01 a")
            .unwrap_or_else(|_| Selector::parse("a").unwrap());
        let artist_sel = Selector::parse("div.ellipsis.rank02 span a")
            .unwrap_or_else(|_| Selector::parse("a").unwrap());
        let album_sel = Selector::parse("div.ellipsis.rank03 a")
            .unwrap_or_else(|_| Selector::parse("a").unwrap());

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

            let song_id = Regex::new(r"playSong\('(\d+)'\)")
                .ok()
                .and_then(|re| {
                    row.select(&title_sel).next()
                        .and_then(|a| a.value().attr("href"))
                        .and_then(|href| re.captures(href))
                        .and_then(|caps| caps.get(1))
                        .map(|m| m.as_str().to_string())
                });

            let url = song_id.map(|id| format!("https://www.melon.com/song/detail.htm?songId={}", id))
                .unwrap_or_default();

            tracks.push(Track {
                id: idx,
                title,
                artist,
                album,
                duration: None,
                source: "Melon".into(),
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
            warn!("[Melon] No tracks found. HTML selectors may need updating.");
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
