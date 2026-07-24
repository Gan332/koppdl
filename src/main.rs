#![allow(dead_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod scanner;
mod analyzer;
mod cleaner;
mod theme;

use app::DiskApp;

#[cfg(target_os = "windows")]
fn setup_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            unsafe {
                extern "system" {
                    fn MessageBoxA(hwnd: *mut core::ffi::c_void, text: *const core::ffi::c_char, caption: *const core::ffi::c_char, kind: u32) -> i32;
                }
                let text = std::ffi::CString::new(format!("程序遇到错误即将关闭:\n{}", msg)).unwrap_or_default();
                let caption = std::ffi::CString::new("CDisk 错误").unwrap_or_default();
                MessageBoxA(std::ptr::null_mut(), text.as_ptr() as *const core::ffi::c_char, caption.as_ptr() as *const core::ffi::c_char, 0x00000010);
            }
        }));
        prev(info);
    }));
}

#[cfg(not(target_os = "windows"))]
fn setup_panic_hook() {}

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
    setup_panic_hook();
    hide_console_window();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CDisk 清理大师 - 磁盘占用分析工具")
            .with_inner_size([1100.0, 750.0])
            .with_min_inner_size([800.0, 500.0])
            .with_resizable(true)
            .with_decorations(true)
            .with_transparent(false)
            .with_visible(true)
            .with_active(true),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "CDisk 清理大师",
        options,
        Box::new(|cc| {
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
