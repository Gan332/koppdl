use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: usize,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Option<String>,
    pub source: String,
    pub url: String,
    pub cover_url: Option<String>,
    pub downloading: bool,
    pub progress: u8,
    pub completed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub tracks: Vec<Track>,
    pub source: String,
    pub query: String,
    pub total: usize,
    pub error: Option<String>,
}
