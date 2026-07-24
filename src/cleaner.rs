use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::analyzer::CleanupSuggestion;

/// 清理进度
#[derive(Debug, Clone)]
pub struct CleanProgress {
    pub items_scanned: u64,
    pub items_deleted: u64,
    pub bytes_freed: u64,
    pub current_item: String,
    pub elapsed: Duration,
    pub is_complete: bool,
    pub has_error: bool,
    pub error_message: String,
}

impl Default for CleanProgress {
    fn default() -> Self {
        Self {
            items_scanned: 0,
            items_deleted: 0,
            bytes_freed: 0,
            current_item: String::new(),
            elapsed: Duration::ZERO,
            is_complete: false,
            has_error: false,
            error_message: String::new(),
        }
    }
}

/// 清理状态
#[derive(Debug, Clone)]
pub enum CleanState {
    Idle,
    Cleaning(CleanProgress),
    Complete(CleanProgress),
    Error(String),
}

impl CleanState {
    pub fn progress(&self) -> Option<&CleanProgress> {
        match self {
            Self::Cleaning(p) | Self::Complete(p) => Some(p),
            _ => None,
        }
    }

    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Complete(_))
    }
}

/// 删除结果
#[derive(Debug, Clone)]
pub struct DeleteResult {
    pub success: bool,
    pub path: String,
    pub size: u64,
    pub error: Option<String>,
}

/// 文件清理器
pub struct Cleaner {
    cancel_flag: Arc<AtomicBool>,
}

impl Cleaner {
    pub fn new() -> Self {
        Cleaner {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 基于已有的取消标志构造，便于跨线程共享取消信号
    pub fn with_cancel_flag(cancel_flag: Arc<AtomicBool>) -> Self {
        Cleaner { cancel_flag }
    }

    /// 返回取消标志的共享句柄
    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.cancel_flag.store(false, Ordering::SeqCst);
    }

    pub fn is_canceled(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }

    /// 删除文件或目录
    pub fn delete(&self, path: &str) -> Result<DeleteResult, String> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(format!("路径不存在: {}", path));
        }

        let meta = p.symlink_metadata().map_err(|e| format!("无法访问元数据: {}", e))?;
        // 跳过符号链接，避免误删链接目标
        if meta.file_type().is_symlink() {
            return Ok(DeleteResult {
                success: false,
                path: path.to_string(),
                size: 0,
                error: Some("跳过符号链接".to_string()),
            });
        }

        let is_dir = meta.is_dir();
        let size = if !is_dir { meta.len() } else { 0 };

        let result = if is_dir {
            // 递归计算目录大小（用于报告）
            let dir_size = calculate_dir_size(p);

            match std::fs::remove_dir_all(p) {
                Ok(_) => DeleteResult {
                    success: true,
                    path: path.to_string(),
                    size: dir_size,
                    error: None,
                },
                Err(e) => DeleteResult {
                    success: false,
                    path: path.to_string(),
                    size: 0,
                    error: Some(format!("删除目录失败: {}", e)),
                },
            }
        } else {
            match std::fs::remove_file(p) {
                Ok(_) => DeleteResult {
                    success: true,
                    path: path.to_string(),
                    size,
                    error: None,
                },
                Err(e) => DeleteResult {
                    success: false,
                    path: path.to_string(),
                    size: 0,
                    error: Some(format!("删除文件失败: {}", e)),
                },
            }
        };

        Ok(result)
    }

    /// 批量删除，通过回调实时上报清理状态（Cleaning / Complete）
    pub fn batch_delete<F>(&self, items: &[CleanupSuggestion], progress_callback: F)
    where
        F: Fn(CleanState) + Send + 'static,
    {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let start = Instant::now();
        let mut progress = CleanProgress::default();

        for item in items {
            if self.cancel_flag.load(Ordering::SeqCst) {
                progress.has_error = true;
                progress.error_message = "用户取消了清理操作".to_string();
                break;
            }

            progress.items_scanned += 1;
            progress.current_item = item.name.clone();
            progress.elapsed = start.elapsed();
            progress_callback(CleanState::Cleaning(progress.clone()));

            match self.delete(&item.path) {
                Ok(result) => {
                    if result.success {
                        progress.items_deleted += 1;
                        progress.bytes_freed += result.size;
                    } else if let Some(err) = &result.error {
                        // 单文件失败继续清理其余项
                        eprintln!("删除失败: {}", err);
                    }
                }
                Err(e) => {
                    eprintln!("删除错误: {}", e);
                }
            }
        }

        progress.is_complete = true;
        progress.elapsed = start.elapsed();
        progress_callback(CleanState::Complete(progress));
    }

    /// 清理临时文件
    pub fn clean_temp_files<F>(&self, progress_callback: F)
    where
        F: Fn(CleanProgress) + Send + 'static,
    {
        let start = Instant::now();
        let mut progress = CleanProgress::default();

        // Windows 临时目录
        let mut temp_dirs = Vec::new();
        if let Ok(t) = std::env::var("TEMP") {
            temp_dirs.push(t);
        } else {
            temp_dirs.push(r"C:\Windows\Temp".to_string());
        }
        if let Ok(t) = std::env::var("TMP") {
            if !temp_dirs.contains(&t) {
                temp_dirs.push(t);
            }
        }

        for temp_dir in temp_dirs {
            let path = Path::new(&temp_dir);
            if !path.exists() {
                continue;
            }

            self.clean_directory_recursive(path, &mut progress, &start, &progress_callback);
        }

        progress.is_complete = true;
        progress.elapsed = start.elapsed();
        progress_callback(progress);
    }

    fn clean_directory_recursive<F>(
        &self,
        dir: &Path,
        progress: &mut CleanProgress,
        start: &Instant,
        progress_callback: &F,
    ) where
        F: Fn(CleanProgress) + Send + 'static,
    {
        if self.cancel_flag.load(Ordering::SeqCst) {
            return;
        }

        let Ok(entries) = std::fs::read_dir(dir) else { return };

        for entry in entries {
            if self.cancel_flag.load(Ordering::SeqCst) {
                return;
            }

            let Ok(entry) = entry else { continue };
            let path = entry.path();

            progress.items_scanned += 1;
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                progress.current_item = name.to_string();
            }
            progress.elapsed = start.elapsed();
            progress_callback(progress.clone());

            if path.is_dir() {
                self.clean_directory_recursive(&path, progress, start, progress_callback);
                // 尝试删除空目录（非空时无害失败）
                let _ = std::fs::remove_dir(&path);
            } else if path.is_file() {
                if let Ok(meta) = path.metadata() {
                    let size = meta.len();
                    if std::fs::remove_file(&path).is_ok() {
                        progress.items_deleted += 1;
                        progress.bytes_freed += size;
                        progress_callback(progress.clone());
                    }
                }
            }
        }
    }
}

impl Default for Cleaner {
    fn default() -> Self {
        Self::new()
    }
}

/// 递归计算目录大小
fn calculate_dir_size(path: &Path) -> u64 {
    let mut size = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let child_path = entry.path();
        // 跳过符号链接，避免重复计数或循环
        let Ok(meta) = child_path.symlink_metadata() else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            size += calculate_dir_size(&child_path);
        } else {
            size += meta.len();
        }
    }
    size
}