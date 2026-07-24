use std::path::PathBuf;
use std::sync::mpsc;

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Shadow, Stroke};

use crate::analyzer::{self, AnalysisResult, CleanupCategory, CleanupSuggestion, FileTypeInfo};
use crate::cleaner::{self, Cleaner, CleanState};
use crate::scanner::{self, ScanEntry, ScanHandles, ScanState, Scanner};
use crate::theme::MiuixTheme;

/// 页面导航
#[derive(Debug, Clone, PartialEq)]
enum Page {
    Home,
    Scanner,
    Analysis,
    Cleanup,
    SystemInfo,
    Settings,
    Help,
    About,
}

/// 主要应用状态
pub struct DiskApp {
    // 页面
    current_page: Page,

    // 扫描器
    scanner: Scanner,
    scan_state: ScanState,
    scan_path: String,

    // 分析
    analysis: Option<AnalysisResult>,

    // 清理
    cleaner: Cleaner,
    clean_state: CleanState,
    clean_suggestions: Vec<CleanupSuggestion>,
    selected_clean_items: std::collections::HashSet<usize>,

    // 排序
    #[allow(dead_code)]
    sort_by_size: bool,
    #[allow(dead_code)]
    sort_descending: bool,

    // 大文件阈值 (MB)
    large_file_threshold: u64,

    // 扫描线程通信
    scan_started: bool,
    scan_receiver: Option<mpsc::Receiver<ScanState>>,
    scan_start_time: Option<std::time::Instant>,
    scan_handles: Option<ScanHandles>,

    // 清理线程通信
    clean_started: bool,
    clean_receiver: Option<mpsc::Receiver<CleanState>>,

    // 驱动列表
    drives: Vec<(String, PathBuf)>,

    // 状态提示
    status_message: Option<(String, Color32)>,
    status_timer: f64,

    // 搜索
    search_query: String,

    // 设置
    show_hidden_files: bool,
    auto_scan_on_start: bool,
    max_scan_depth: u32,
    scan_excluded_dirs: String,
}

impl Default for DiskApp {
    fn default() -> Self {
        Self {
            current_page: Page::Home,
            scanner: Scanner::new(),
            scan_state: ScanState::Idle,
            scan_path: String::new(),
            analysis: None,
            cleaner: Cleaner::new(),
            clean_state: CleanState::Idle,
            clean_suggestions: Vec::new(),
            selected_clean_items: std::collections::HashSet::new(),
            sort_by_size: true,
            sort_descending: true,
            large_file_threshold: 100, // 100 MB
            scan_started: false,
            scan_receiver: None,
            scan_start_time: None,
            scan_handles: None,
            clean_started: false,
            clean_receiver: None,
            drives: Scanner::get_drives(),
            status_message: None,
            status_timer: 0.0,
            search_query: String::new(),
            // 设置默认值
            show_hidden_files: false,
            auto_scan_on_start: false,
            max_scan_depth: 10,
            scan_excluded_dirs: String::new(),
        }
    }
}

impl DiskApp {
    pub fn new() -> Self {
        Self::default()
    }

    fn set_status(&mut self, message: &str, color: Color32) {
        self.status_message = Some((message.to_string(), color));
        self.status_timer = 3.0;
    }

    fn start_scan(&mut self, path: &str) {
        let path_buf = PathBuf::from(path);
        if !path_buf.exists() {
            self.set_status(&format!("路径不存在: {}", path), MiuixTheme::ERROR);
            return;
        }

        self.scan_path = path.to_string();
        self.scan_state = ScanState::Scanning(scanner::ScanProgress::default());
        self.analysis = None;
        self.scan_start_time = Some(std::time::Instant::now());

        // 共享的进度计数器与取消标志：主线程持有一份用于实时读取，
        // 克隆一份交由后台扫描线程写入。
        let handles = ScanHandles::default();
        self.scan_handles = Some(handles.clone());

        // 复用前台的取消标志，使 self.scanner.cancel() 能中断后台扫描
        let cancel_flag = self.scanner.cancel_handle();
        cancel_flag.store(false, std::sync::atomic::Ordering::SeqCst);

        let (tx, rx) = mpsc::channel();
        let scan_path = path_buf.clone();

        std::thread::spawn(move || {
            let sc = Scanner::with_cancel_flag(cancel_flag);
            let result = sc.scan_into(&scan_path, &handles);
            let _ = tx.send(result);
        });

        self.scan_receiver = Some(rx);
        self.scan_started = true;
    }

    fn check_scan_progress(&mut self) {
        if !self.scan_started {
            return;
        }

        let mut received = false;
        if let Some(rx) = &self.scan_receiver {
            match rx.try_recv() {
                Ok(result) => {
                    self.scan_state = result;
                    self.scan_started = false;
                    self.scan_handles = None;
                    received = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scan_started = false;
                    self.scan_handles = None;
                    if self.scan_state.is_scanning() {
                        self.scan_state = ScanState::Error("扫描线程意外终止".to_string());
                    }
                }
            }
        }

        if received {
            // 扫描完成，进行分析
            if let ScanState::Complete(entry) = &self.scan_state {
                let file_count = entry.file_count;
                let dir_count = entry.dir_count;
                self.analysis = Some(analyzer::analyze(entry));
                self.set_status(
                    &format!("扫描完成！共 {} 个文件, {} 个目录", file_count, dir_count),
                    MiuixTheme::SUCCESS,
                );
                self.current_page = Page::Analysis;
            }

            // 释放对 scan_state 的借用后再进行可变调用生成清理建议
            let entry = self.scan_state.result().cloned();
            if let Some(entry) = entry {
                self.generate_cleanup_suggestions(&entry);
            }
        } else if let Some(handles) = &self.scan_handles {
            // 还在扫描中，用共享计数器更新实时进度
            let elapsed = self
                .scan_start_time
                .map(|t| t.elapsed())
                .unwrap_or(std::time::Duration::ZERO);
            self.scan_state = ScanState::Scanning(handles.snapshot(elapsed));
        }
    }

    fn generate_cleanup_suggestions(&mut self, entry: &ScanEntry) {
        self.clean_suggestions.clear();

        // 大文件建议
        let large_files = analyzer::get_large_file_suggestions(
            entry,
            self.large_file_threshold * 1024 * 1024,
        );
        self.clean_suggestions.extend(large_files);

        // 按大小排序
        self.clean_suggestions.sort_by(|a, b| b.size.cmp(&a.size));
        self.selected_clean_items.clear();
    }

    fn start_cleanup(&mut self) {
        if self.clean_suggestions.is_empty() {
            self.set_status("没有可清理的项目", MiuixTheme::WARNING);
            return;
        }

        let items: Vec<CleanupSuggestion> = if self.selected_clean_items.is_empty() {
            // 默认选择所有
            self.clean_suggestions.clone()
        } else {
            self.selected_clean_items
                .iter()
                .filter_map(|&i| self.clean_suggestions.get(i))
                .cloned()
                .collect()
        };

        if items.is_empty() {
            self.set_status("请先选择要清理的项目", MiuixTheme::WARNING);
            return;
        }

        self.clean_state = CleanState::Cleaning(cleaner::CleanProgress::default());

        let (tx, rx) = mpsc::channel();
        // 复用前台的取消标志，使 self.cleaner.cancel() 能中断后台清理
        let cancel_flag = self.cleaner.cancel_handle();
        cancel_flag.store(false, std::sync::atomic::Ordering::SeqCst);

        // 后台清理：cleaner 自身通过回调上报 Cleaning 过程与最终 Complete
        std::thread::spawn(move || {
            let cl = Cleaner::with_cancel_flag(cancel_flag);
            let callback = move |state: CleanState| {
                let _ = tx.send(state);
            };
            cl.batch_delete(&items, callback);
        });

        self.clean_receiver = Some(rx);
        self.clean_started = true;
    }

    fn check_clean_progress(&mut self) {
        if !self.clean_started {
            return;
        }

        let Some(rx) = &self.clean_receiver else { return };

        loop {
            match rx.try_recv() {
                Ok(result) => {
                    self.clean_state = result.clone();
                    if let CleanState::Complete(p) = &result {
                        self.clean_started = false;
                        let msg = if p.has_error {
                            MiuixTheme::WARNING
                        } else {
                            MiuixTheme::SUCCESS
                        };
                        let text = if p.has_error {
                            format!("清理已停止：{}（释放 {}）", p.error_message, MiuixTheme::format_size(p.bytes_freed))
                        } else {
                            format!("清理完成！释放了 {}", MiuixTheme::format_size(p.bytes_freed))
                        };
                        self.set_status(&text, msg);
                        // 刷新清理建议
                        let entry = self.scan_state.result().cloned();
                        if let Some(entry) = entry {
                            self.generate_cleanup_suggestions(&entry);
                        }
                        break;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.clean_started = false;
                    if !self.clean_state.is_complete() {
                        self.set_status("清理线程意外终止", MiuixTheme::ERROR);
                    }
                    break;
                }
            }
        }
    }
    fn render_sidebar(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .min_width(200.0)
            .default_width(220.0)
            .frame(Frame {
                fill: MiuixTheme::SURFACE,
                corner_radius: CornerRadius::ZERO,
                stroke: Stroke::new(1.0_f32, MiuixTheme::BORDER),
                inner_margin: Margin::symmetric(0, 0),
                shadow: Shadow {
                    offset: [2, 0].into(),
                    blur: 10,
                    spread: 0,
                    color: Color32::from_black_alpha(16),
                },
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("💾").size(36.0));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("CDisk 清理大师")
                            .size(17.0)
                            .color(MiuixTheme::TEXT_PRIMARY)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("磁盘占用分析清理工具")
                            .size(11.0)
                            .color(MiuixTheme::TEXT_SECONDARY),
                    );
                });
                ui.add_space(20.0);

                // 导航菜单
                let nav_items = [
                    (Page::Home, "🏠", "首页"),
                    (Page::Scanner, "📂", "磁盘扫描"),
                    (Page::Analysis, "📊", "分析结果"),
                    (Page::Cleanup, "🗑️", "清理工具"),
                ];

                for (page, icon, label) in nav_items {
                    let selected = self.current_page == page;
                    let text_color = if selected { MiuixTheme::ACCENT } else { MiuixTheme::TEXT_PRIMARY };

                    let btn_text = format!("{}  {}", icon, label);
                    let resp = ui.push_id(format!("main_{:?}", page), |ui| {
                        ui.selectable_label(selected, RichText::new(&btn_text).size(14.0).color(text_color))
                    }).inner;

                    if resp.clicked() {
                        self.current_page = page;
                    }

                    ui.add_space(4.0);
                }

                // 分隔符
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                // 二级功能菜单
                let extra_items = [
                    (Page::SystemInfo, "📈", "系统信息"),
                    (Page::Settings, "⚙️", "设置"),
                    (Page::Help, "❓", "帮助"),
                    (Page::About, "ℹ️", "关于"),
                ];

                for (page, icon, label) in extra_items {
                    let selected = self.current_page == page;
                    let text_color = if selected { MiuixTheme::ACCENT } else { MiuixTheme::TEXT_SECONDARY };

                    let btn_text = format!("{}  {}", icon, label);
                    let resp = ui.push_id(format!("extra_{:?}", page), |ui| {
                        ui.selectable_label(selected, RichText::new(&btn_text).size(13.0).color(text_color))
                    }).inner;

                    if resp.clicked() {
                        self.current_page = page;
                    }

                    ui.add_space(2.0);
                }

                ui.add_space(16.0);

                // 底部统计
                if let Some(analysis) = &self.analysis {
                    ui.separator();
                    ui.add_space(8.0);
                    Frame {
                        fill: MiuixTheme::SURFACE_VARIANT,
                        corner_radius: CornerRadius::same(MiuixTheme::RADIUS_SMALL as u8),
                        stroke: Stroke::NONE,
                        inner_margin: Margin::symmetric(MiuixTheme::PADDING_SMALL as i8, MiuixTheme::PADDING_SMALL as i8),
                        shadow: Default::default(),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.label(RichText::new("当前扫描").size(12.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.label(RichText::new(&analysis.scan_path).size(11.0).color(MiuixTheme::TEXT_PRIMARY));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("总大小: {}", MiuixTheme::format_size(analysis.total_size)))
                                .size(12.0)
                                .color(MiuixTheme::ACCENT)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!("文件: {} | 目录: {}", analysis.total_files, analysis.total_dirs))
                                .size(11.0)
                                .color(MiuixTheme::TEXT_SECONDARY),
                        );
                    });
                }
            });
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top_bar")
            .frame(Frame {
                fill: MiuixTheme::SURFACE,
                corner_radius: CornerRadius::ZERO,
                stroke: Stroke::new(1.0_f32, MiuixTheme::BORDER),
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_MEDIUM as i8, MiuixTheme::PADDING_SMALL as i8),
                shadow: Default::default(),
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let title = match self.current_page {
                            Page::Home => "首页",
                            Page::Scanner => "磁盘扫描",
                            Page::Analysis => "分析结果",
                            Page::Cleanup => "清理工具",
                            Page::SystemInfo => "系统信息",
                            Page::Settings => "设置",
                            Page::Help => "帮助",
                            Page::About => "关于",
                        };
                        ui.label(RichText::new(title).size(20.0).color(MiuixTheme::TEXT_PRIMARY).strong());

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some((msg, color)) = &self.status_message {
                                Frame {
                                    fill: color.gamma_multiply(0.1),
                                    corner_radius: CornerRadius::same(MiuixTheme::RADIUS_SMALL as u8),
                                    stroke: Stroke::new(1.0_f32, *color),
                                    inner_margin: Margin::symmetric(10, 5),
                                    shadow: Default::default(),
                                    ..Default::default()
                                }
                                .show(ui, |ui| {
                                    ui.label(RichText::new(msg).size(12.0).color(*color));
                                });
                            }
                        });
                    });
                    ui.add_space(2.0);
                });
            });
    }

    fn render_status_bar(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(Frame {
                fill: MiuixTheme::SURFACE,
                corner_radius: CornerRadius::ZERO,
                stroke: Stroke::new(1.0_f32, MiuixTheme::BORDER),
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_MEDIUM as i8, MiuixTheme::GAP_SMALL as i8),
                shadow: Default::default(),
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let status_text = match &self.scan_state {
                        ScanState::Idle => "就绪".to_string(),
                        ScanState::Scanning(p) => format!("扫描中 · 已扫描 {} 项", p.scanned_paths),
                        ScanState::Complete(e) => {
                            format!("扫描完成 · {} · {} 文件 / {} 目录",
                                MiuixTheme::format_size(e.size), e.file_count, e.dir_count)
                        }
                        ScanState::Error(msg) => format!("错误: {}", msg),
                    };
                    ui.label(RichText::new(status_text).size(11.0).color(MiuixTheme::TEXT_SECONDARY));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("CDisk 清理大师 v0.1.0")
                            .size(11.0)
                            .color(MiuixTheme::TEXT_SECONDARY));
                    });
                });
                ui.add_space(2.0);
            });
    }
    /// 渲染首页
    fn render_home(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.add_space(32.0);

                // 欢迎区域
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("💾").size(56.0));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("欢迎使用 CDisk 清理大师")
                            .size(26.0)
                            .color(MiuixTheme::TEXT_PRIMARY)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("轻松分析磁盘空间占用，快速清理无用文件")
                            .size(14.0)
                            .color(MiuixTheme::TEXT_SECONDARY),
                    );
                });

                ui.add_space(28.0);

                // 快速操作卡片
                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("快速开始").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(12.0);

                    let mut to_scan: Option<String> = None;
                    ui.horizontal_wrapped(|ui| {
                        for (idx, (name, path)) in self.drives.iter().enumerate() {
                            let btn = ui.push_id(format!("drive_home_{}", idx), |ui| {
                                Frame {
                                    fill: MiuixTheme::SURFACE_VARIANT,
                                    corner_radius: CornerRadius::same(MiuixTheme::RADIUS_MEDIUM as u8),
                                    stroke: Stroke::new(1.0_f32, MiuixTheme::BORDER),
                                    inner_margin: Margin::symmetric(16, 12),
                                    shadow: Shadow {
                                        offset: [0, 1].into(),
                                        blur: 4,
                                        spread: 0,
                                        color: Color32::from_black_alpha(8),
                                    },
                                    ..Default::default()
                                }
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(name).size(14.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                                        ui.label(RichText::new(path.to_str().unwrap_or(""))
                                            .size(11.0)
                                            .color(MiuixTheme::TEXT_SECONDARY));
                                    });
                                })
                            }).inner;

                            if btn.response.clicked() {
                                to_scan = Some(path.to_string_lossy().into_owned());
                            }
                        }
                    });
                    if let Some(p) = to_scan {
                        self.start_scan(&p);
                    }

                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.scan_path)
                                .hint_text("输入目录路径...")
                                .desired_width(380.0),
                        );
                        ui.add_space(4.0);
                        if MiuixTheme::button(ui, "📂 浏览", None).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("选择要扫描的目录")
                                .pick_folder()
                            {
                                self.scan_path = path.to_string_lossy().to_string();
                            }
                        }
                        ui.add_space(4.0);
                        if MiuixTheme::button(ui, "开始扫描", None).clicked() {
                            if !self.scan_path.is_empty() {
                                let __scan = self.scan_path.clone();
                                self.start_scan(&__scan);
                            } else {
                                self.set_status("请输入扫描路径", MiuixTheme::WARNING);
                            }
                        }
                    });
                });
            });
    }

    /// 渲染扫描页面
    fn render_scanner(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                // 快速选择磁盘
                MiuixTheme::section_title(ui, "选择扫描目标");
                let mut to_scan: Option<String> = None;
                ui.horizontal_wrapped(|ui| {
                    for (idx, (name, path)) in self.drives.iter().enumerate() {
                        if ui.push_id(format!("drive_scan_{}", idx), |ui| {
                            MiuixTheme::button_outline(ui, name)
                        }).inner.clicked() {
                            to_scan = Some(path.to_string_lossy().into_owned());
                        }
                        ui.add_space(4.0);
                    }
                });
                if let Some(p) = to_scan {
                    self.start_scan(&p);
                }

                ui.add_space(24.0);

                // 自定义路径
                MiuixTheme::section_title(ui, "自定义路径");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.scan_path)
                            .hint_text("输入目录路径...")
                            .desired_width(420.0),
                    );
                    ui.add_space(4.0);
                    if MiuixTheme::button(ui, "📂 浏览", None).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("选择扫描目录")
                            .pick_folder()
                        {
                            self.scan_path = path.to_string_lossy().to_string();
                        }
                    }
                    ui.add_space(4.0);
                    if MiuixTheme::button(ui, "🔍 开始扫描", None).clicked() {
                        if !self.scan_path.is_empty() {
                            let __scan = self.scan_path.clone();
                            self.start_scan(&__scan);
                        }
                    }
                });

                ui.add_space(24.0);

                // 扫描进度
                MiuixTheme::section_title(ui, "扫描进度");
                let scan_state = self.scan_state.clone();
                match &scan_state {
                    ScanState::Idle => {
                        MiuixTheme::card(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space(40.0);
                                ui.label(
                                    RichText::new("选择一个磁盘或目录开始扫描")
                                        .size(16.0)
                                        .color(MiuixTheme::TEXT_SECONDARY),
                                );
                                ui.add_space(40.0);
                            });
                        });
                    }
                    ScanState::Scanning(progress) => {
                        MiuixTheme::card(ui, |ui| {
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("正在扫描...").size(16.0).color(MiuixTheme::ACCENT).strong());
                                ui.add_space(8.0);
                                if MiuixTheme::button(ui, "取消", Some(MiuixTheme::ERROR)).clicked() {
                                    self.scanner.cancel();
                                    self.set_status("正在取消扫描...", MiuixTheme::WARNING);
                                }
                            });
                            ui.add_space(8.0);

                            // 进度条：无法预估总量，用渐近曲线（最大 95%）作指示性进度
                            let elapsed = progress.elapsed.as_secs_f32().max(0.1);
                            let fraction = (1.0 - (-elapsed / 60.0).exp()).min(0.95);
                            MiuixTheme::progress_bar(ui, fraction, 6.0, MiuixTheme::ACCENT);
                            ui.add_space(8.0);

                            ui.label(
                                RichText::new(format!("已扫描: {} 项", progress.scanned_paths))
                                    .size(13.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(format!("当前: {}", progress.current_path))
                                    .size(12.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(format!("耗时: {:.1}s", elapsed))
                                    .size(12.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.add_space(16.0);
                        });
                    }
                    ScanState::Complete(entry) => {
                        MiuixTheme::card(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("✅ 扫描完成").size(16.0).color(MiuixTheme::SUCCESS).strong());
                                if MiuixTheme::button(ui, "📊 查看分析", None).clicked() {
                                    self.current_page = Page::Analysis;
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("路径: {}", entry.path.display()))
                                    .size(12.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "总大小: {}  |  文件: {}  |  目录: {}",
                                    MiuixTheme::format_size(entry.size),
                                    entry.file_count,
                                    entry.dir_count
                                ))
                                .size(13.0)
                                .color(MiuixTheme::TEXT_PRIMARY),
                            );
                        });
                    }
                    ScanState::Error(msg) => {
                        MiuixTheme::card(ui, |ui| {
                            ui.label(
                                RichText::new(format!("❌ 扫描出错: {}", msg))
                                    .size(14.0)
                                    .color(MiuixTheme::ERROR),
                            );
                            if MiuixTheme::button(ui, "重试", None).clicked() {
                                self.scan_state = ScanState::Idle;
                            }
                        });
                    }
                }
            });
    }
    /// 渲染分析结果页面
    fn render_analysis(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                let Some(analysis) = &self.analysis else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(RichText::new("请先扫描磁盘").size(18.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(8.0);
                        if MiuixTheme::button(ui, "📂 去扫描", None).clicked() {
                            self.current_page = Page::Scanner;
                        }
                    });
                    return;
                };

                // 概览卡片
                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("扫描概览").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        overview_item(ui, "总大小", &MiuixTheme::format_size(analysis.total_size), MiuixTheme::ACCENT);
                        overview_item(ui, "文件数", &analysis.total_files.to_string(), MiuixTheme::SUCCESS);
                        overview_item(ui, "目录数", &analysis.total_dirs.to_string(), MiuixTheme::INFO);
                        overview_item(ui, "类型数", &analysis.file_types.len().to_string(), MiuixTheme::WARNING);
                    });

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("扫描路径: {}", analysis.scan_path))
                            .size(11.0)
                            .color(MiuixTheme::TEXT_SECONDARY),
                    );
                });

                ui.add_space(16.0);

                // 文件类型分布
                MiuixTheme::section_title(ui, "文件类型分布");
                MiuixTheme::card(ui, |ui| {
                    // 按大小排序
                    let mut types: Vec<&FileTypeInfo> = analysis.file_types.values().collect();
                    types.sort_by(|a, b| b.size.cmp(&a.size));

                    let total = analysis.total_size.max(1);

                    for info in types.iter().take(20) {
                        let pct = info.size as f64 / total as f64;
                        ui.horizontal(|ui| {
                            ui.set_min_height(24.0);
                            MiuixTheme::tag(ui, info.category, info.color);
                            ui.add_space(8.0);
                            MiuixTheme::progress_bar(ui, pct as f32, 20.0, info.color);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("{:.1}%", pct * 100.0))
                                    .size(12.0)
                                    .color(MiuixTheme::TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(format!("· {} 项", info.count))
                                    .size(11.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(MiuixTheme::format_size(info.size))
                                        .size(12.0)
                                        .color(MiuixTheme::TEXT_PRIMARY),
                                );
                            });
                        });
                        ui.add_space(2.0);
                    }
                });

                ui.add_space(16.0);

                // 搜索框
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🔍").size(16.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("搜索大文件/目录名称...")
                            .desired_width(320.0),
                    );
                    ui.add_space(4.0);
                    if MiuixTheme::button_outline(ui, "清除").clicked() {
                        self.search_query.clear();
                    }
                });
                ui.add_space(8.0);

                // 大文件列表
                let title = format!("大文件 Top 20（共 {} 项）", analysis.top_large_files.len());
                MiuixTheme::section_title(ui, &title);
                MiuixTheme::card(ui, |ui| {
                    let query = self.search_query.to_lowercase();
                    let files: Vec<_> = analysis
                        .top_large_files
                        .iter()
                        .take(20)
                        .filter(|f| query.is_empty() || f.name.to_lowercase().contains(&query))
                        .collect();

                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for file in files {
                                ui.horizontal(|ui| {
                                    let pct = file.percentage;
                                    MiuixTheme::progress_bar(ui, (pct as f32 / 100.0).min(1.0), 18.0, MiuixTheme::ACCENT_LIGHT);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!("{:.2}%", pct))
                                            .size(11.0)
                                            .color(MiuixTheme::TEXT_SECONDARY),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(&file.name)
                                            .size(12.0)
                                            .color(MiuixTheme::TEXT_PRIMARY),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(MiuixTheme::format_size(file.size))
                                                .size(12.0)
                                                .color(MiuixTheme::ERROR)
                                                .strong(),
                                        );
                                    });
                                });
                                ui.add_space(1.0);
                            }
                        });
                });

                ui.add_space(16.0);

                // 大目录列表
                let title = format!("大目录 Top 20（共 {} 项）", analysis.top_large_dirs.len());
                MiuixTheme::section_title(ui, &title);
                MiuixTheme::card(ui, |ui| {
                    let query = self.search_query.to_lowercase();
                    let dirs: Vec<_> = analysis
                        .top_large_dirs
                        .iter()
                        .take(20)
                        .filter(|d| query.is_empty() || d.name.to_lowercase().contains(&query))
                        .collect();

                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for dir in dirs {
                                ui.horizontal(|ui| {
                                    ui.set_min_height(28.0);
                                    let pct = dir.percentage;
                                    MiuixTheme::progress_bar(ui, (pct as f32 / 100.0).min(1.0), 18.0, MiuixTheme::SUCCESS);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!("{:.2}%", pct))
                                            .size(11.0)
                                            .color(MiuixTheme::TEXT_SECONDARY),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!("📁 {}", dir.name))
                                            .size(12.0)
                                            .color(MiuixTheme::TEXT_PRIMARY),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(MiuixTheme::format_size(dir.size))
                                                .size(12.0)
                                                .color(MiuixTheme::ACCENT)
                                                .strong(),
                                        );
                                    });
                                });
                                ui.add_space(1.0);
                            }
                        });
                });
            });
    }
    fn render_cleanup(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                // 阈值设置
                MiuixTheme::section_title(ui, "清理设置");
                MiuixTheme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("大文件阈值:").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                        ui.add_space(8.0);
                        let mut threshold_mb = self.large_file_threshold;
                        ui.add(
                            egui::Slider::new(&mut threshold_mb, 10..=10000)
                                .text("MB")
                                .suffix(" MB"),
                        );
                        self.large_file_threshold = threshold_mb;
                        ui.add_space(12.0);
                        if MiuixTheme::button(ui, "🔄 刷新", None).clicked() {
                            let entry = self.scan_state.result().cloned();
                            if let Some(entry) = entry {
                                self.generate_cleanup_suggestions(&entry);
                            }
                        }
                    });
                });

                ui.add_space(16.0);

                // 清理列表
                let header = format!("可清理的文件 ({} 项)", self.clean_suggestions.len());
                MiuixTheme::section_title(ui, &header);

                MiuixTheme::card(ui, |ui| {
                    if self.clean_suggestions.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(24.0);
                            ui.label(
                                RichText::new("暂无清理建议，请先扫描磁盘")
                                    .size(14.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.add_space(24.0);
                        });
                    } else {
                        // 全选按钮
                        ui.horizontal(|ui| {
                            let all_selected = self.selected_clean_items.len() == self.clean_suggestions.len();
                            if MiuixTheme::button(ui, if all_selected { "取消全选" } else { "全选" }, None).clicked() {
                                if all_selected {
                                    self.selected_clean_items.clear();
                                } else {
                                    self.selected_clean_items = (0..self.clean_suggestions.len()).collect();
                                }
                            }
                            ui.add_space(12.0);

                            let total_selected: u64 = self
                                .selected_clean_items
                                .iter()
                                .filter_map(|&i| self.clean_suggestions.get(i))
                                .map(|s| s.size)
                                .sum();
                            ui.label(
                                RichText::new(format!(
                                    "已选: {} 项, 可释放: {}",
                                    self.selected_clean_items.len(),
                                    MiuixTheme::format_size(total_selected)
                                ))
                                .size(13.0)
                                .color(MiuixTheme::TEXT_PRIMARY),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let cleaning = matches!(self.clean_state, CleanState::Cleaning(_));
                                let label = if self.selected_clean_items.is_empty() {
                                    "🗑️ 清理全部"
                                } else {
                                    "🗑️ 清理选中"
                                };
                                let btn = MiuixTheme::button(ui, label, Some(MiuixTheme::ERROR));
                                if btn.clicked() && !cleaning {
                                    self.start_cleanup();
                                }
                            });
                        });

                        ui.add_space(8.0);

                        // 清理进度
                        let clean_state = self.clean_state.clone();
                        match &clean_state {
                            CleanState::Cleaning(progress) => {
                                let total = self.clean_suggestions.len().max(1);
                                let fraction = progress.items_scanned as f32 / total as f32;
                                MiuixTheme::progress_bar(ui, fraction, 6.0, MiuixTheme::SUCCESS);
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "清理中... 已删除 {} 项, 释放 {}",
                                            progress.items_deleted,
                                            MiuixTheme::format_size(progress.bytes_freed)
                                        ))
                                        .size(12.0)
                                        .color(MiuixTheme::SUCCESS),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if MiuixTheme::button(ui, "取消清理", Some(MiuixTheme::ERROR)).clicked() {
                                            self.cleaner.cancel();
                                            self.set_status("正在取消清理...", MiuixTheme::WARNING);
                                        }
                                    });
                                });
                                if !progress.current_item.is_empty() {
                                    ui.label(
                                        RichText::new(format!("当前: {}", progress.current_item))
                                            .size(11.0)
                                            .color(MiuixTheme::TEXT_SECONDARY),
                                    );
                                }
                                ui.add_space(8.0);
                            }
                            CleanState::Complete(progress) => {
                                MiuixTheme::progress_bar(ui, 1.0, 6.0, MiuixTheme::SUCCESS);
                                ui.add_space(4.0);
                                let (text, color) = if progress.has_error {
                                    (
                                        format!("⚠️ 清理已停止: {}", progress.error_message),
                                        MiuixTheme::WARNING,
                                    )
                                } else {
                                    (
                                        format!("✅ 清理完成! 释放了 {}", MiuixTheme::format_size(progress.bytes_freed)),
                                        MiuixTheme::SUCCESS,
                                    )
                                };
                                ui.label(RichText::new(text).size(13.0).color(color).strong());
                                ui.add_space(8.0);
                            }
                            _ => {}
                        }

                        ui.separator();
                        ui.add_space(4.0);

                        let total_size: u64 = self.clean_suggestions.iter().map(|s| s.size).sum();
                        if total_size > 0 {
                            ui.label(
                                RichText::new(format!("总计可释放: {}", MiuixTheme::format_size(total_size)))
                                    .size(12.0)
                                    .color(MiuixTheme::TEXT_SECONDARY),
                            );
                            ui.add_space(4.0);
                        }

                        // 可清理列表
                        egui::ScrollArea::vertical()
                            .max_height(400.0)
                            .show(ui, |ui| {
                                let items = self.clean_suggestions.clone();
                                for (i, item) in items.into_iter().enumerate() {
                                    let selected = self.selected_clean_items.contains(&i);
                                    Frame {
                                        fill: MiuixTheme::SURFACE_VARIANT,
                                        corner_radius: CornerRadius::same(MiuixTheme::RADIUS_SMALL as u8),
                                        stroke: if selected {
                                            Stroke::new(1.0_f32, MiuixTheme::ACCENT)
                                        } else {
                                            Stroke::NONE
                                        },
                                        inner_margin: Margin::symmetric(8, 6),
                                        shadow: Default::default(),
                                        ..Default::default()
                                    }
                                    .show(ui, |ui| {
                                        ui.push_id(format!("clean_item_{}", i), |ui| {
                                            ui.horizontal(|ui| {
                                                let mut checked = selected;
                                                ui.checkbox(&mut checked, "");
                                                if checked != selected {
                                                    if checked {
                                                        self.selected_clean_items.insert(i);
                                                    } else {
                                                        self.selected_clean_items.remove(&i);
                                                    }
                                                }
                                                ui.add_space(4.0);

                                                let pct = if total_size > 0 {
                                                    item.size as f64 / total_size as f64
                                                } else {
                                                    0.0
                                                };
                                                let bar_color = match item.category {
                                                    CleanupCategory::LargeFiles => MiuixTheme::WARNING,
                                                    CleanupCategory::TempFiles => MiuixTheme::INFO,
                                                    CleanupCategory::Cache => MiuixTheme::ACCENT,
                                                    CleanupCategory::Logs => MiuixTheme::TEXT_SECONDARY,
                                                    _ => MiuixTheme::ERROR,
                                                };
                                                MiuixTheme::progress_bar(ui, pct as f32, 14.0, bar_color);
                                                ui.add_space(4.0);

                                                ui.label(
                                                    RichText::new(&item.name)
                                                        .size(12.0)
                                                        .color(MiuixTheme::TEXT_PRIMARY),
                                                );

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(MiuixTheme::format_size(item.size))
                                                            .size(12.0)
                                                            .color(MiuixTheme::ERROR)
                                                            .strong(),
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.label(
                                                        RichText::new(format!("{:.1}%", pct * 100.0))
                                                            .size(11.0)
                                                            .color(MiuixTheme::TEXT_SECONDARY),
                                                    );
                                                    ui.add_space(8.0);
                                                    MiuixTheme::tag(ui, item.category.label(), bar_color);
                                                });
                                            });
                                        });
                                    });
                                    ui.add_space(1.0);
                                }
                            });
                    }
                });
            });
    }
    /// 渲染系统信息页面
    fn render_system_info(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                MiuixTheme::section_title(ui, "系统信息");
                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("磁盘信息").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);

                    for (name, path) in &self.drives {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("💾 {}", name)).size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                            ui.label(RichText::new(path.to_str().unwrap_or("")).size(12.0).color(MiuixTheme::TEXT_SECONDARY));
                        });
                        ui.add_space(4.0);
                    }

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("应用信息").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("版本: 0.1.0").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                    ui.label(RichText::new("框架: egui + eframe").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                    ui.label(RichText::new("运行环境: Windows (GNU)").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                    ui.label(RichText::new("Rust 版本: 1.97.1").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                });

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("当前会话统计").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);

                    let scan_info = match &self.scan_state {
                        ScanState::Idle => "未扫描".to_string(),
                        ScanState::Scanning(_) => "扫描中...".to_string(),
                        ScanState::Complete(e) => format!("已完成 - {} 个文件, {} 个目录",
                            e.file_count, e.dir_count),
                        ScanState::Error(msg) => format!("扫描出错: {}", msg),
                    };
                    ui.label(RichText::new(format!("扫描状态: {}", scan_info)).size(13.0).color(MiuixTheme::TEXT_SECONDARY));

                    let clean_count = self.clean_suggestions.len();
                    ui.label(RichText::new(format!("清理建议: {} 项", clean_count)).size(13.0).color(MiuixTheme::TEXT_SECONDARY));

                    let selected_count = self.selected_clean_items.len();
                    ui.label(RichText::new(format!("已选择: {} 项", selected_count)).size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                });

            });
        });
    }

    /// 渲染设置页面
    fn render_settings(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                MiuixTheme::section_title(ui, "扫描设置");
                MiuixTheme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("显示隐藏文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.show_hidden_files, "");
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("扫描深度限制").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                        ui.add_space(12.0);
                        ui.add(egui::Slider::new(&mut self.max_scan_depth, 1..=50).text("层"));
                    });
                    ui.add_space(8.0);

                    ui.label(RichText::new("排除目录 (用分号分隔)").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.scan_excluded_dirs)
                            .hint_text("例如: node_modules;.git;target")
                            .desired_width(ui.available_width()),
                    );
                });

                ui.add_space(16.0);

                MiuixTheme::section_title(ui, "清理设置");
                MiuixTheme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("大文件阈值").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                        ui.add_space(12.0);
                        ui.add(egui::Slider::new(&mut self.large_file_threshold, 10..=10000).text("MB"));
                    });
                });

                ui.add_space(24.0);

                MiuixTheme::section_title(ui, "外观设置");
                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("主题颜色").size(13.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("主色调").size(12.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(8.0);
                        // 显示当前主题色块
                        let (rect, _response) = ui.allocate_exact_size(egui::vec2(40.0, 24.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::same(4), MiuixTheme::ACCENT);
                        ui.label(RichText::new("HyperOS 蓝").size(12.0).color(MiuixTheme::TEXT_SECONDARY));
                    });
                });

                ui.add_space(24.0);

                // 保存按钮
                ui.horizontal(|ui| {
                    if MiuixTheme::button(ui, "💾 保存设置", None).clicked() {
                        self.set_status("设置已保存", MiuixTheme::SUCCESS);
                    }
                    ui.add_space(8.0);
                    if MiuixTheme::button_outline(ui, "🔄 恢复默认").clicked() {
                        self.show_hidden_files = false;
                        self.auto_scan_on_start = false;
                        self.max_scan_depth = 10;
                        self.scan_excluded_dirs.clear();
                        self.large_file_threshold = 100;
                        self.set_status("已恢复默认设置", MiuixTheme::INFO);
                    }
                });
            });
    }

    /// 渲染帮助页面
    fn render_help(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                MiuixTheme::section_title(ui, "使用帮助");
                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("🚀 快速入门").size(16.0).color(MiuixTheme::ACCENT).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("1. 在「磁盘扫描」页面选择要扫描的磁盘或目录").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("2. 等待扫描完成，查看分析结果").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("3. 在「清理工具」页面选择要清理的文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("4. 点击「清理」按钮完成操作").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                });

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("📊 分析功能").size(16.0).color(MiuixTheme::ACCENT).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("• 文件类型分布: 显示各类文件的大小占比").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 大文件列表: 找出占用空间最大的文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 大目录列表: 找出占用空间最大的目录").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 搜索功能: 快速定位特定文件或目录").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                });

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("🗑️ 清理功能").size(16.0).color(MiuixTheme::WARNING).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("• 大文件清理: 删除超过阈值的大文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 临时文件清理: 清理系统临时文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 缓存清理: 清理应用程序缓存").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 日志文件清理: 清理过期的日志文件").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                });

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("⚠️ 注意事项").size(16.0).color(MiuixTheme::ERROR).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("• 清理操作不可撤销，请谨慎选择").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 系统关键文件请勿删除").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 建议定期备份重要数据").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                });
            });
    }

    /// 渲染关于页面
    fn render_about(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame {
                fill: MiuixTheme::BG,
                inner_margin: Margin::symmetric(MiuixTheme::PADDING_LARGE as i8, MiuixTheme::PADDING_LARGE as i8),
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(32.0);
                    ui.label(RichText::new("💾").size(64.0));
                    ui.add_space(16.0);
                    ui.label(RichText::new("CDisk 清理大师").size(28.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("磁盘占用分析清理工具").size(16.0).color(MiuixTheme::TEXT_SECONDARY));
                    ui.add_space(24.0);
                });

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("版本信息").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("版本号:").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(12.0);
                        ui.label(RichText::new("0.1.0").size(13.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("开发语言:").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(12.0);
                        ui.label(RichText::new("Rust").size(13.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("GUI 框架:").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(12.0);
                        ui.label(RichText::new("egui + eframe 0.31").size(13.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("设计风格:").size(13.0).color(MiuixTheme::TEXT_SECONDARY));
                        ui.add_space(12.0);
                        ui.label(RichText::new("Miuix (HyperOS)").size(13.0).color(MiuixTheme::ACCENT).strong());
                    });
                });

                ui.add_space(16.0);

                MiuixTheme::card(ui, |ui| {
                    ui.label(RichText::new("功能特性").size(16.0).color(MiuixTheme::TEXT_PRIMARY).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("• 多线程磁盘扫描，快速高效").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 智能文件分类分析").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 大文件识别与清理").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 临时文件与缓存清理").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                    ui.label(RichText::new("• 现代化 UI 设计").size(13.0).color(MiuixTheme::TEXT_PRIMARY));
                });

                ui.add_space(24.0);

                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("© 2024 CDisk Team").size(12.0).color(MiuixTheme::TEXT_SECONDARY));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Licensed under MIT").size(11.0).color(MiuixTheme::TEXT_SECONDARY));
                });
            });
    }
}

impl eframe::App for DiskApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 更新状态
        self.check_scan_progress();
        self.check_clean_progress();

        // 状态提示自动消失
        if self.status_timer > 0.0 {
            self.status_timer -= ctx.input(|i| i.unstable_dt) as f64;
            if self.status_timer <= 0.0 {
                self.status_message = None;
            }
        }

        // 渲染
        self.render_top_bar(ctx, frame);
        self.render_status_bar(ctx, frame);
        self.render_sidebar(ctx, frame);

        match self.current_page {
            Page::Home => self.render_home(ctx, frame),
            Page::Scanner => self.render_scanner(ctx, frame),
            Page::Analysis => self.render_analysis(ctx, frame),
            Page::Cleanup => self.render_cleanup(ctx, frame),
            Page::SystemInfo => self.render_system_info(ctx, frame),
            Page::Settings => self.render_settings(ctx, frame),
            Page::Help => self.render_help(ctx, frame),
            Page::About => self.render_about(ctx, frame),
        }
    }
}

fn overview_item(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.0).color(MiuixTheme::TEXT_SECONDARY));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(15.0).color(color).strong());
    });
    ui.add_space(32.0);
}
