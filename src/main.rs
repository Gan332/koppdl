#![allow(dead_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod scanner;
mod analyzer;
mod cleaner;
mod theme;

use app::DiskApp;

/// 隐藏 Windows 控制台窗口（debug 和 release 模式均生效）
#[cfg(target_os = "windows")]
fn hide_console_window() {
    extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn ShowWindow(hwnd: *mut core::ffi::c_void, nCmdShow: i32) -> i32;
    }
    const SW_HIDE: i32 = 0;
    unsafe {
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn hide_console_window() {}

fn main() -> eframe::Result<()> {
    hide_console_window();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CDisk 清理大师 - 磁盘占用分析工具")
            .with_inner_size([1100.0, 750.0])
            .with_min_inner_size([800.0, 500.0])
            .with_decorations(true)
            .with_transparent(false),
        ..Default::default()
    };

    eframe::run_native(
        "CDisk 清理大师",
        options,
        Box::new(|cc| {
            // 加载中文字体
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "msyh".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/msyh.ttc"))),
            );
            fonts.families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "msyh".to_owned());
            fonts.families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "msyh".to_owned());
            cc.egui_ctx.set_fonts(fonts);

            theme::MiuixTheme::apply(&cc.egui_ctx);
            Ok(Box::new(DiskApp::new()))
        }),
    )
}
