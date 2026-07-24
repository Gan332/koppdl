use egui::{Color32, CornerRadius, Stroke, Visuals};

/// Miuix (HyperOS) 设计风格主题
/// 简洁、圆润、留白充分、柔和色彩
pub struct MiuixTheme;

impl MiuixTheme {
    // ── 主色调 ──
    pub const ACCENT: Color32 = Color32::from_rgb(0, 153, 255);       // HyperOS 蓝
    pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(102, 187, 255);
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(0, 115, 204);

    // ── 表面色 ──
    pub const BG: Color32 = Color32::from_rgb(242, 243, 245);          // 页面背景
    pub const SURFACE: Color32 = Color32::from_rgb(255, 255, 255);     // 卡片背景
    pub const SURFACE_VARIANT: Color32 = Color32::from_rgb(248, 249, 250);

    // ── 文字色 ──
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(30, 30, 30);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(128, 128, 128);
    pub const TEXT_ON_ACCENT: Color32 = Color32::WHITE;

    // ── 语义色 ──
    pub const SUCCESS: Color32 = Color32::from_rgb(76, 175, 80);
    pub const WARNING: Color32 = Color32::from_rgb(255, 152, 0);
    pub const ERROR: Color32 = Color32::from_rgb(244, 67, 54);
    pub const INFO: Color32 = Color32::from_rgb(33, 150, 243);

    // ── 边框色 ──
    pub const BORDER: Color32 = Color32::from_rgb(230, 230, 230);
    pub const DIVIDER: Color32 = Color32::from_rgb(240, 240, 240);

    // ── 圆角 ──
    pub const RADIUS_SMALL: f32 = 8.0;
    pub const RADIUS_MEDIUM: f32 = 12.0;
    pub const RADIUS_LARGE: f32 = 16.0;
    pub const RADIUS_XLARGE: f32 = 24.0;

    // ── 间距 ──
    pub const PADDING_SMALL: f32 = 8.0;
    pub const PADDING_MEDIUM: f32 = 16.0;
    pub const PADDING_LARGE: f32 = 24.0;
    pub const GAP_SMALL: f32 = 4.0;
    pub const GAP_MEDIUM: f32 = 8.0;
    pub const GAP_LARGE: f32 = 16.0;

    /// 应用 Miuix 样式到 egui 上下文
    pub fn apply(ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();

        // ── 视觉风格配置 ──
        style.visuals = Visuals {
            dark_mode: false,
            override_text_color: Some(Self::TEXT_PRIMARY),
            window_corner_radius: CornerRadius::same(Self::RADIUS_LARGE as u8),
            window_shadow: egui::epaint::Shadow {
                offset: [0, 4].into(),
                blur: 20,
                spread: 0,
                color: Color32::from_black_alpha(30),
            },
            window_fill: Self::SURFACE,
            window_stroke: Stroke::new(1.0_f32, Self::BORDER),
            panel_fill: Self::BG,
            faint_bg_color: Self::SURFACE_VARIANT,
            extreme_bg_color: Self::SURFACE,
            code_bg_color: Self::SURFACE_VARIANT,
            warn_fg_color: Self::WARNING,
            error_fg_color: Self::ERROR,
            hyperlink_color: Self::ACCENT,
            selection: egui::style::Selection {
                bg_fill: Self::ACCENT_LIGHT,
                stroke: Stroke::new(1.0_f32, Self::ACCENT),
            },
            widgets: egui::style::Widgets {
                noninteractive: egui::style::WidgetVisuals {
                    bg_fill: Self::SURFACE_VARIANT,
                    weak_bg_fill: Self::BG,
                    bg_stroke: Stroke::new(1.0_f32, Self::BORDER),
                    corner_radius: CornerRadius::same(Self::RADIUS_SMALL as u8),
                    fg_stroke: Stroke::new(1.0_f32, Self::TEXT_SECONDARY),
                    expansion: 0.0,
                },
                inactive: egui::style::WidgetVisuals {
                    bg_fill: Self::SURFACE,
                    weak_bg_fill: Self::SURFACE_VARIANT,
                    bg_stroke: Stroke::new(1.0_f32, Self::BORDER),
                    corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
                    fg_stroke: Stroke::new(1.5_f32, Self::TEXT_PRIMARY),
                    expansion: 0.0,
                },
                hovered: egui::style::WidgetVisuals {
                    bg_fill: Color32::from_rgb(240, 248, 255),
                    weak_bg_fill: Self::SURFACE_VARIANT,
                    bg_stroke: Stroke::new(1.0_f32, Self::ACCENT_LIGHT),
                    corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
                    fg_stroke: Stroke::new(2.0_f32, Self::ACCENT),
                    expansion: 1.0,
                },
                active: egui::style::WidgetVisuals {
                    bg_fill: Color32::from_rgb(230, 244, 255),
                    weak_bg_fill: Self::SURFACE_VARIANT,
                    bg_stroke: Stroke::new(1.0_f32, Self::ACCENT),
                    corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
                    fg_stroke: Stroke::new(2.0_f32, Self::ACCENT_DARK),
                    expansion: 0.0,
                },
                open: egui::style::WidgetVisuals {
                    bg_fill: Color32::from_rgb(240, 248, 255),
                    weak_bg_fill: Self::SURFACE_VARIANT,
                    bg_stroke: Stroke::new(1.0_f32, Self::ACCENT_LIGHT),
                    corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
                    fg_stroke: Stroke::new(2.0_f32, Self::ACCENT),
                    expansion: 0.0,
                },
            },
            ..Default::default()
        };

        // ── 间距配置 ──
        style.spacing = egui::style::Spacing {
            item_spacing: egui::vec2(Self::GAP_MEDIUM, Self::GAP_MEDIUM),
            button_padding: egui::vec2(Self::PADDING_MEDIUM, Self::PADDING_SMALL),
            indent: Self::PADDING_LARGE,
            ..Default::default()
        };

        ctx.set_style(style);
    }

    /// 绘制卡片背景
    pub fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
        egui::Frame {
            fill: Self::SURFACE,
            corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
            stroke: Stroke::new(1.0_f32, Self::BORDER),
            inner_margin: egui::Margin::symmetric(Self::PADDING_MEDIUM as i8, Self::PADDING_MEDIUM as i8),
            shadow: egui::epaint::Shadow {
                offset: [0, 2].into(),
                blur: 8,
                spread: 0,
                color: Color32::from_black_alpha(16),
            },
            ..Default::default()
        }
        .show(ui, add_contents);
    }

    /// 绘制小卡片（紧凑布局）
    pub fn card_small(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
        egui::Frame {
            fill: Self::SURFACE,
            corner_radius: CornerRadius::same(Self::RADIUS_SMALL as u8),
            stroke: Stroke::new(1.0_f32, Self::BORDER),
            inner_margin: egui::Margin::symmetric(Self::PADDING_SMALL as i8, Self::PADDING_SMALL as i8),
            shadow: egui::epaint::Shadow {
                offset: [0, 1].into(),
                blur: 4,
                spread: 0,
                color: Color32::from_black_alpha(8),
            },
            ..Default::default()
        }
        .show(ui, add_contents);
    }

    /// 渲染带圆角的进度条
    pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, height: f32, color: Color32) {
        let desired = egui::vec2(ui.available_width().max(10.0), height);
        let (rect, _response) = ui.allocate_exact_size(desired, egui::Sense::hover());

        // 背景
        ui.painter().rect_filled(
            rect,
            CornerRadius::same((height / 2.0) as u8),
            Self::SURFACE_VARIANT,
        );

        // 填充
        let filled_w = rect.width() * fraction.clamp(0.0, 1.0);
        if filled_w > 2.0 {
            let filled_rect = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(filled_w, height),
            );
            ui.painter().rect_filled(
                filled_rect,
                CornerRadius::same((height / 2.0) as u8),
                color,
            );
        }
    }

    /// Miuix 风格的按钮
    pub fn button(ui: &mut egui::Ui, text: &str, color: Option<Color32>) -> egui::Response {
        let bg = color.unwrap_or(Self::ACCENT);
        let _visuals = egui::style::WidgetVisuals {
            bg_fill: bg,
            weak_bg_fill: bg,
            bg_stroke: Stroke::NONE,
            corner_radius: CornerRadius::same(Self::RADIUS_MEDIUM as u8),
            fg_stroke: Stroke::new(1.0_f32, Self::TEXT_ON_ACCENT),
            expansion: 0.0,
        };
        let button = egui::Button::new(
            egui::RichText::new(text)
                .color(Self::TEXT_ON_ACCENT)
                .size(14.0)
        )
        .fill(bg)
        .corner_radius(CornerRadius::same(Self::RADIUS_MEDIUM as u8))
        .min_size(egui::vec2(80.0, 36.0));

        ui.add(button)
    }

    /// 次要按钮（线框样式）
    pub fn button_outline(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let button = egui::Button::new(
            egui::RichText::new(text)
                .color(Self::ACCENT)
                .size(14.0)
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, Self::ACCENT))
        .corner_radius(CornerRadius::same(Self::RADIUS_MEDIUM as u8))
        .min_size(egui::vec2(80.0, 36.0));

        ui.add(button)
    }

    /// 区块标题
    pub fn section_title(ui: &mut egui::Ui, text: &str) {
        ui.add_space(Self::GAP_LARGE);
        egui::Frame {
            fill: Color32::TRANSPARENT,
            corner_radius: Default::default(),
            stroke: Stroke::NONE,
            inner_margin: egui::Margin::symmetric(0, Self::GAP_SMALL as i8),
            shadow: Default::default(),
            ..Default::default()
        }
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .color(Self::TEXT_PRIMARY)
                    .size(18.0)
                    .strong()
            );
            ui.separator();
        });
        ui.add_space(Self::GAP_SMALL);
    }

    /// 小型标签
    pub fn tag(ui: &mut egui::Ui, text: &str, color: Color32) {
        let label = egui::Label::new(
            egui::RichText::new(text)
                .color(Color32::WHITE)
                .size(11.0)
        );
        egui::Frame {
            fill: color,
            corner_radius: CornerRadius::same(4),
            stroke: Stroke::NONE,
            inner_margin: egui::Margin::symmetric(6, 2),
            shadow: Default::default(),
            ..Default::default()
        }
        .show(ui, |ui| {
            ui.add(label);
        });
    }

    /// 文件类型到颜色的映射
    pub fn file_type_color(ext: &str) -> Color32 {
        match ext.to_lowercase().as_str() {
            // 图片
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tiff" => Color32::from_rgb(233, 30, 99),
            // 视频
            "mp4" | "avi" | "mkv" | "mov" | "wmv" | "flv" | "webm" => Color32::from_rgb(156, 39, 176),
            // 音频
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "wma" => Color32::from_rgb(63, 81, 181),
            // 文档
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" => Color32::from_rgb(33, 150, 243),
            // 压缩包
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => Color32::from_rgb(255, 152, 0),
            // 代码
            "rs" | "py" | "js" | "ts" | "java" | "c" | "cpp" | "h" | "go" | "toml" | "json" | "xml" | "yaml" | "yml" => Color32::from_rgb(0, 200, 83),
            // 可执行文件
            "exe" | "dll" | "msi" | "app" | "bin" | "sh" | "bat" => Color32::from_rgb(244, 67, 54),
            // 系统/临时
            "tmp" | "log" | "cache" | "bak" | "swp" => Color32::from_rgb(158, 158, 158),
            _ => Color32::from_rgb(121, 134, 203),
        }
    }

    /// 格式化字节数为人类可读
    pub fn format_size(bytes: u64) -> String {
        const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
        if bytes == 0 {
            return "0 B".to_string();
        }
        let bytes = bytes as f64;
        let unit_idx = (bytes.log10() / 3.0) as usize;
        let unit_idx = unit_idx.min(UNITS.len() - 1);
        let value = bytes / 1000_f64.powi(unit_idx as i32);
        format!("{:.1} {}", value, UNITS[unit_idx])
    }
}
