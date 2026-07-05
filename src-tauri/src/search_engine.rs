use anyhow::Result;
use crate::models::{SearchResult, Track};
use crate::{melon::MelonSearch, genie::GenieSearch, bugs::BugsSearch};
use log::{info, warn, error};

pub async fn search_all(query: &str, limit: usize) -> Vec<SearchResult> {
    let melon = MelonSearch::new();
    let genie = GenieSearch::new();
    let bugs = BugsSearch::new();

    info!("Starting parallel search for '{}' from all sources", query);

    let (m, g, b) = tokio::join!(
        async { melon.search(query, limit).await },
        async { genie.search(query, limit).await },
        async { bugs.search(query, limit).await },
    );

    let mut results = Vec::new();
    
    match m {
        Ok(r) => results.push(r),
        Err(e) => {
            warn!("[Melon] Search failed: {}", e);
            results.push(SearchResult {
                total: 0,
                tracks: vec![],
                source: "Melon".into(),
                query: query.into(),
                error: Some(e.to_string()),
            });
        }
    }
    
    match g {
        Ok(r) => results.push(r),
        Err(e) => {
            warn!("[Genie] Search failed: {}", e);
            results.push(SearchResult {
                total: 0,
                tracks: vec![],
                source: "Genie".into(),
                query: query.into(),
                error: Some(e.to_string()),
            });
        }
    }
    
    match b {
        Ok(r) => results.push(r),
        Err(e) => {
            warn!("[Bugs] Search failed: {}", e);
            results.push(SearchResult {
                total: 0,
                tracks: vec![],
                source: "Bugs".into(),
                query: query.into(),
                error: Some(e.to_string()),
            });
        }
    }
    
    info!("Search complete: {} results from {} sources", 
        results.iter().map(|r| r.tracks.len()).sum::<usize>(),
        results.len());
    
    results
}

pub async fn search_source(query: &str, source: &str, limit: usize) -> Result<SearchResult> {
    match source.to_lowercase().as_str() {
        "melon" => MelonSearch::new().search(query, limit).await,
        "genie" => GenieSearch::new().search(query, limit).await,
        "bugs" => BugsSearch::new().search(query, limit).await,
        _ => anyhow::bail!("Unknown source: {}", source),
    }
}

pub fn flatten(results: &[SearchResult]) -> Vec<Track> {
    let mut tracks: Vec<Track> = results.iter()
        .flat_map(|r| r.tracks.clone())
        .collect();
    for (i, t) in tracks.iter_mut().enumerate() {
        t.id = i;
    }
    tracks
}
