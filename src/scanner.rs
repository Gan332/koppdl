use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 扫描结果中的单个条目
#[derive(Debug, Clone)]
pub struct ScanEntry {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub children: Vec<ScanEntry>,
    pub file_count: u64,
    pub dir_count: u64,
}

/// 扫描进度
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ScanProgress {
    pub scanned_paths: u64,
    pub total_bytes: u64,
    pub current_path: String,
    pub elapsed: Duration,
    pub is_complete: bool,
    pub has_error: bool,
    pub error_message: String,
}

impl Default for ScanProgress {
    fn default() -> Self {
        Self {
            scanned_paths: 0,
            total_bytes: 0,
            current_path: String::new(),
            elapsed: Duration::ZERO,
            is_complete: false,
            has_error: false,
            error_message: String::new(),
        }
    }
}

/// 扫描状态
#[derive(Debug, Clone)]
pub enum ScanState {
    Idle,
    Scanning(ScanProgress),
    Complete(Box<ScanEntry>),
    Error(String),
}

impl ScanState {
    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self, Self::Scanning(_))
    }

    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Complete(_))
    }

    pub fn progress(&self) -> Option<&ScanProgress> {
        match self {
            Self::Scanning(p) => Some(p),
            _ => None,
        }
    }

    pub fn result(&self) -> Option<&ScanEntry> {
        match self {
            Self::Complete(e) => Some(e),
            _ => None,
        }
    }
}

/// 扫描过程中的共享计数器，便于 UI 周期性读取实时进度
#[derive(Clone)]
pub struct ScanHandles {
    pub scanned: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub current_path: Arc<Mutex<String>>,
}

impl Default for ScanHandles {
    fn default() -> Self {
        Self {
            scanned: Arc::new(AtomicU64::new(0)),
            total: Arc::new(AtomicU64::new(0)),
            current_path: Arc::new(Mutex::new(String::new())),
        }
    }
}

impl ScanHandles {
    pub fn snapshot(&self, elapsed: Duration) -> ScanProgress {
        ScanProgress {
            scanned_paths: self.scanned.load(Ordering::Relaxed),
            total_bytes: self.total.load(Ordering::Relaxed),
            current_path: self
                .current_path
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            elapsed,
            is_complete: false,
            has_error: false,
            error_message: String::new(),
        }
    }
}

/// 磁盘扫描器
pub struct Scanner {
    cancel_flag: Arc<AtomicBool>,
}

impl Default for Scanner {
    fn default() -> Self {
        Self::new()
    }
}

impl Scanner {
    pub fn new() -> Self {
        Scanner {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 基于已有的取消标志构造，便于跨线程共享取消信号
    pub fn with_cancel_flag(cancel_flag: Arc<AtomicBool>) -> Self {
        Scanner { cancel_flag }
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

    /// 返回取消标志的共享句柄，便于后台线程与主线程共享取消信号
    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }

    /// 扫描指定路径（单遍构建树）。
    /// 调用方提供进度句柄 `handles`（可克隆一份用于后台扫描期间读取实时进度）。
    pub fn scan_into(&self, path: &Path, handles: &ScanHandles) -> ScanState {
        self.cancel_flag.store(false, Ordering::SeqCst);

        if !path.exists() {
            return ScanState::Error(format!("路径不存在: {}", path.display()));
        }

        // 跳过符号链接根，避免循环
        if let Ok(meta) = path.symlink_metadata() {
            if meta.file_type().is_symlink() {
                return ScanState::Error("不能扫描符号链接".to_string());
            }
        }

        self.build_tree(path, handles, &self.cancel_flag)
    }

    fn build_tree(
        &self,
        path: &Path,
        handles: &ScanHandles,
        cancel: &Arc<AtomicBool>,
    ) -> ScanState {
        if cancel.load(Ordering::SeqCst) {
            return ScanState::Error("已取消".to_string());
        }

        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());

        let Ok(meta) = path.symlink_metadata() else {
            return ScanState::Error(format!("无法访问: {}", path.display()));
        };
        // 跳过符号链接
        if meta.file_type().is_symlink() {
            return ScanState::Error("跳过符号链接".to_string());
        }

        let is_dir = meta.is_dir();
        let mut entry = ScanEntry {
            path: path.to_path_buf(),
            name,
            size: 0,
            is_dir,
            children: Vec::new(),
            file_count: 0,
            dir_count: 0,
        };

        if is_dir {
            entry.dir_count = 1;
            let entries = match std::fs::read_dir(path) {
                Ok(e) => e,
                Err(_) => return ScanState::Complete(Box::new(entry)),
            };

            for dir_entry in entries {
                if cancel.load(Ordering::SeqCst) {
                    return ScanState::Error("已取消".to_string());
                }

                let Ok(dir_entry) = dir_entry else { continue };
                let child_path = dir_entry.path();
                handles.scanned.fetch_add(1, Ordering::Relaxed);

                if let Ok(mut cp) = handles.current_path.lock() {
                    *cp = child_path.to_string_lossy().into_owned();
                }

                let Ok(child_meta) = child_path.symlink_metadata() else {
                    continue;
                };
                if child_meta.file_type().is_symlink() {
                    continue;
                }

                if child_meta.is_dir() {
                    match self.build_tree(&child_path, handles, cancel) {
                        ScanState::Complete(child) => {
                            let child = *child;
                            entry.size += child.size;
                            entry.file_count += child.file_count;
                            entry.dir_count += child.dir_count;
                            entry.children.push(child);
                        }
                        ScanState::Error(e) if e == "已取消" => {
                            return ScanState::Error(e);
                        }
                        _ => { /* 单项失败继续扫描其余项 */ }
                    }
                } else {
                    let file_size = child_meta.len();
                    entry.file_count += 1;
                    entry.size += file_size;
                    handles.total.fetch_add(file_size, Ordering::Relaxed);
                }
            }
        } else {
            let file_size = meta.len();
            entry.size = file_size;
            entry.file_count = 1;
            handles.total.fetch_add(file_size, Ordering::Relaxed);
        }

        ScanState::Complete(Box::new(entry))
    }

    /// 获取所有逻辑驱动器
    pub fn get_drives() -> Vec<(String, PathBuf)> {
        let mut drives = Vec::new();
        for letter in 'A'..='Z' {
            let path = format!("{}:\\", letter);
            let path_buf = PathBuf::from(&path);
            if path_buf.exists() {
                let label = get_drive_label(&path);
                let name = if label.is_empty() {
                    format!("本地磁盘 ({})", letter)
                } else {
                    format!("{} ({})", label, letter)
                };
                drives.push((name, path_buf));
            }
        }
        drives
    }
}

/// 获取驱动器卷标（简单实现）
fn get_drive_label(path: &str) -> String {
    path.trim_end_matches('\\')
        .trim_end_matches(':')
        .to_string()
}