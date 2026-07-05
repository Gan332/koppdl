use anyhow::Result;
use crate::models::{SearchResult, Track};
use crate::{melon::MelonSearch, genie::GenieSearch, bugs::BugsSearch};

pub async fn search_all(query: &str, limit: usize) -> Vec<SearchResult> {
    let melon = MelonSearch::new();
    let genie = GenieSearch::new();
    let bugs = BugsSearch::new();

    let (m, g, b) = tokio::join!(
        async { melon.search(query, limit).await },
        async { genie.search(query, limit).await },
        async { bugs.search(query, limit).await },
    );

    let mut results = Vec::new();
    if let Ok(r) = m { results.push(r); }
    if let Ok(r) = g { results.push(r); }
    if let Ok(r) = b { results.push(r); }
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
