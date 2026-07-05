use anyhow::Result;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub struct Downloader {
    client: reqwest::Client,
}

impl Downloader {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .build()
            .unwrap();
        Self { client }
    }

    pub async fn download(&self, url: &str, filepath: &Path) -> Result<()> {
        if let Some(parent) = filepath.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let resp = self.client.get(url).send().await?;
        let total = resp.content_length().unwrap_or(0);

        let mut file = tokio::fs::File::create(filepath).await?;
        let mut stream = resp.bytes_stream();
        use futures::StreamExt;

        let mut downloaded: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            if total > 0 {
                let pct = ((downloaded as f64 / total as f64) * 100.0) as u8;
                let _ = crate::emit_download_progress(downloaded, total, pct);
            }
        }
        file.flush().await?;
        Ok(())
    }

    pub fn build_filepath(output_dir: &Path, artist: &str, title: &str) -> PathBuf {
        let filename = sanitize_filename::sanitize(format!("{} - {}.mp3", artist, title));
        output_dir.join(filename)
    }
}
