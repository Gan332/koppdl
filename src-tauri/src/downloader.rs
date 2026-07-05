use anyhow::{Result, Context, bail};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub struct Downloader {
    client: reqwest::Client,
}

impl Downloader {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        Self { client }
    }

    pub fn validate_url(url: &str) -> Result<()> {
        if url.is_empty() {
            bail!("URL is empty");
        }
        
        let parsed = url::Url::parse(url)
            .map_err(|e| anyhow::anyhow!("Invalid URL format: {}", e))?;
        
        match parsed.scheme() {
            "http" | "https" => {},
            scheme => bail!("Unsupported URL scheme: {}. Only http and https are supported", scheme),
        }
        
        if parsed.host_str().is_none() {
            bail!("URL has no host");
        }
        
        Ok(())
    }

    pub async fn verify_url(&self, url: &str) -> Result<bool> {
        Self::validate_url(url)?;
        
        let resp = self.client
            .head(url)
            .send()
            .await
            .with_context(|| format!("Failed to verify URL: {}", url))?;
        
        let status = resp.status();
        if status.is_success() || status.as_u16() == 302 || status.as_u16() == 301 {
            Ok(true)
        } else {
            bail!("URL returned status code: {}", status);
        }
    }

    pub async fn download(&self, url: &str, filepath: &Path) -> Result<()> {
        Self::validate_url(url)?;
        
        if let Some(parent) = filepath.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let resp = self.client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Failed to download from URL: {}", url))?;
        
        let status = resp.status();
        if !status.is_success() {
            bail!("Download failed with status code: {}", status);
        }
        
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
