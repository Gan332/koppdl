use std::collections::HashMap;

use crate::scanner::ScanEntry;

/// 文件类型分类信息
#[derive(Debug, Clone)]
pub struct FileTypeInfo {
    pub category: &'static str,
    pub count: u64,
    pub size: u64,
    pub color: egui::Color32,
}

/// 按大小的条目排序
#[derive(Debug, Clone)]
pub struct SizeEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub percentage: f64,
}

/// 分析结果
#[derive(Debug, Clone)]
pub struct AnalysisResult {
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_size: u64,
    pub file_types: HashMap<String, FileTypeInfo>,
    pub top_large_files: Vec<SizeEntry>,
    pub top_large_dirs: Vec<SizeEntry>,
    pub scan_path: String,
}

/// 分析扫描结果
pub fn analyze(entry: &ScanEntry) -> AnalysisResult {
    let mut file_types: HashMap<String, FileTypeInfo> = HashMap::new();
    let mut large_files: Vec<SizeEntry> = Vec::new();
    let mut large_dirs: Vec<SizeEntry> = Vec::new();
    let scan_path = entry.path.to_string_lossy().to_string();

    collect_stats(entry, &mut file_types, &mut large_files, &mut large_dirs);

    // 排序
    large_files.sort_by(|a, b| b.size.cmp(&a.size));
    large_dirs.sort_by(|a, b| b.size.cmp(&a.size));

    // 限制数量
    large_files.truncate(100);
    large_dirs.truncate(100);

    // 计算百分比
    let total = entry.size.max(1);
    for f in &mut large_files {
        f.percentage = f.size as f64 / total as f64 * 100.0;
    }
    for d in &mut large_dirs {
        d.percentage = d.size as f64 / total as f64 * 100.0;
    }

    AnalysisResult {
        total_files: entry.file_count,
        total_dirs: entry.dir_count,
        total_size: entry.size,
        file_types,
        top_large_files: large_files,
        top_large_dirs: large_dirs,
        scan_path,
    }
}

fn collect_stats(
    entry: &ScanEntry,
    file_types: &mut HashMap<String, FileTypeInfo>,
    large_files: &mut Vec<SizeEntry>,
    large_dirs: &mut Vec<SizeEntry>,
) {
    if entry.is_dir {
        // 收集目录信息
        if !entry.children.is_empty() {
            large_dirs.push(SizeEntry {
                path: entry.path.to_string_lossy().into_owned(),
                name: entry.name.clone(),
                size: entry.size,
                is_dir: true,
                percentage: 0.0,
            });
        }

        for child in &entry.children {
            collect_stats(child, file_types, large_files, large_dirs);
        }
    } else {
        // 收集文件信息
        let ext = entry
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("(无扩展名)")
            .to_lowercase();

        let (category, color) = categorize_file(&ext);

        // 直接用 ext 作 key，避免再次 clone
        let info = file_types
            .entry(ext)
            .or_insert(FileTypeInfo {
                category,
                count: 0,
                size: 0,
                color,
            });
        info.count += 1;
        info.size += entry.size;

        // 收集大文件（> 1MB）
        if entry.size > 1024 * 1024 {
            large_files.push(SizeEntry {
                path: entry.path.to_string_lossy().into_owned(),
                name: entry.name.clone(),
                size: entry.size,
                is_dir: false,
                percentage: 0.0,
            });
        }
    }
}

/// 文件类型分类
fn categorize_file(ext: &str) -> (&'static str, egui::Color32) {
    match ext {
        // 图片
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tiff" | "tif" | "raw" | "psd" => {
            ("图片", egui::Color32::from_rgb(233, 30, 99))
        }
        // 视频
        "mp4" | "avi" | "mkv" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "3gp" | "mpeg" | "mpg" => {
            ("视频", egui::Color32::from_rgb(156, 39, 176))
        }
        // 音频
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "wma" | "m4a" | "opus" | "ape" => {
            ("音频", egui::Color32::from_rgb(63, 81, 181))
        }
        // 文档
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" |
        "csv" | "rtf" | "odt" | "ods" | "odp" | "pages" | "numbers" | "key" => {
            ("文档", egui::Color32::from_rgb(33, 150, 243))
        }
        // 压缩包
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "cab" => {
            ("压缩包", egui::Color32::from_rgb(255, 152, 0))
        }
        // 代码
        "rs" | "py" | "js" | "ts" | "java" | "c" | "cpp" | "h" | "hpp" | "go" |
        "toml" | "json" | "xml" | "yaml" | "yml" | "html" | "css" | "scss" | "less" |
        "rb" | "php" | "swift" | "kt" | "scala" | "lua" | "sql" | "sh" | "bash" | "ps1" => {
            ("代码", egui::Color32::from_rgb(0, 200, 83))
        }
        // 可执行文件
        "exe" | "dll" | "msi" | "app" | "bin" | "bat" | "cmd" | "com" | "scr" |
        "pif" | "gadget" | "jar" => {
            ("可执行文件", egui::Color32::from_rgb(244, 67, 54))
        }
        // 系统/临时
        "tmp" | "temp" | "log" | "cache" | "bak" | "swp" | "swo" | "~" | "old" | "dmp" => {
            ("临时/系统", egui::Color32::from_rgb(158, 158, 158))
        }
        _ => ("其他", egui::Color32::from_rgb(121, 134, 203)),
    }
}

/// 获取临时文件目录
pub fn get_temp_dirs() -> Vec<String> {
    let mut dirs = Vec::new();
    if let Ok(tmp) = std::env::var("TEMP") {
        dirs.push(tmp);
    }
    if let Ok(tmp) = std::env::var("TMP") {
        if !dirs.contains(&tmp) {
            dirs.push(tmp);
        }
    }
    dirs
}

/// 清理建议
#[derive(Debug, Clone)]
pub struct CleanupSuggestion {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub category: CleanupCategory,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CleanupCategory {
    TempFiles,
    RecycleBin,
    Cache,
    Logs,
    LargeFiles,
    Duplicates,
}

impl CleanupCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::TempFiles => "临时文件",
            Self::RecycleBin => "回收站",
            Self::Cache => "缓存",
            Self::Logs => "日志",
            Self::LargeFiles => "大文件",
            Self::Duplicates => "重复文件",
        }
    }
}

/// 获取清理建议：大文件
pub fn get_large_file_suggestions(entry: &ScanEntry, threshold: u64) -> Vec<CleanupSuggestion> {
    let mut suggestions = Vec::new();
    collect_large_files(entry, threshold, &mut suggestions);
    suggestions.sort_by(|a, b| b.size.cmp(&a.size));
    suggestions.truncate(50);
    suggestions
}

fn collect_large_files(entry: &ScanEntry, threshold: u64, result: &mut Vec<CleanupSuggestion>) {
    if entry.is_dir {
        for child in &entry.children {
            collect_large_files(child, threshold, result);
        }
    } else if entry.size >= threshold {
        result.push(CleanupSuggestion {
            path: entry.path.to_string_lossy().to_string(),
            name: entry.name.clone(),
            size: entry.size,
            category: CleanupCategory::LargeFiles,
            description: format!("大文件 (> {})", crate::theme::MiuixTheme::format_size(threshold)),
        });
    }
}
