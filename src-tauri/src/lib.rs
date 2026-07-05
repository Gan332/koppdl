mod models;
mod melon;
mod genie;
mod bugs;
mod search_engine;
mod downloader;

use models::{SearchResult, Track};
use search_engine::{search_all, search_source, flatten};
use downloader::Downloader;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

fn emit_download_progress(downloaded: u64, total: u64, pct: u8) -> Result<(), tauri::Error> {
    STATE.get().unwrap().app.emit("download-progress", serde_json::json!({
        "downloaded": downloaded,
        "total": total,
        "percent": pct,
    }))
}

use std::sync::Mutex;
use once_cell::sync::OnceCell;

struct AppState {
    app: AppHandle,
    cached_tracks: Mutex<Vec<Track>>,
}

static STATE: OnceCell<AppState> = OnceCell::new();

#[tauri::command]
async fn search(query: String, source: Option<String>, limit: Option<usize>) -> Result<Vec<SearchResult>, String> {
    let limit = limit.unwrap_or(20);
    let results = if let Some(src) = source {
        vec![search_source(&query, &src, limit).await.map_err(|e| e.to_string())?]
    } else {
        search_all(&query, limit).await
    };

    let all = flatten(&results);
    if let Some(s) = STATE.get() {
        *s.cached_tracks.lock().unwrap() = all;
    }

    Ok(results)
}

#[tauri::command]
async fn get_sources() -> Vec<String> {
    vec!["Melon".into(), "Genie".into(), "Bugs".into()]
}

#[tauri::command]
async fn download_track(index: usize, output_dir: Option<String>) -> Result<String, String> {
    let tracks = STATE.get()
        .ok_or("App not initialized")?
        .cached_tracks.lock().unwrap()
        .clone();

    let track = tracks.get(index)
        .ok_or_else(|| format!("Track index {} out of range", index))?
        .clone();

    let out = output_dir.unwrap_or_else(|| {
        dirs::audio_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("kpop-dl")
            .to_string_lossy()
            .to_string()
    });

    let filepath = Downloader::build_filepath(PathBuf::from(&out).as_path(), &track.artist, &track.title);

    if filepath.exists() {
        return Ok(filepath.to_string_lossy().to_string());
    }

    let url = if !track.url.is_empty() { &track.url } else {
        return Err("No URL available for this track".into());
    };

    let downloader = Downloader::new();
    
    downloader.verify_url(url).await
        .map_err(|e| format!("URL verification failed: {}. The track may not be downloadable.", e))?;

    downloader.download(url, &filepath).await.map_err(|e| e.to_string())?;
    Ok(filepath.to_string_lossy().to_string())
}

#[tauri::command]
async fn choose_directory(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = app.dialog().file().blocking_pick_directory();
    dir.map(|p| p.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .init();
    
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let handle = app.handle().clone();
            STATE.set(AppState {
                app: handle,
                cached_tracks: Mutex::new(Vec::new()),
            }).unwrap();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![search, get_sources, download_track, choose_directory])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
