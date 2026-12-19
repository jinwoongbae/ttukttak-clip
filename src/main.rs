#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod entities;
mod features;
#[cfg(test)]
mod layers;
mod shared;
mod widgets;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // An MCP server for AI tools, on stdin/stdout.
    if args.first().is_some_and(|a| a == "--mcp") {
        if let Err(e) = app::mcp::serve() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    // Command-line use (`--help` lists it): no window.
    if let Some(r) = app::cli::run(&args) {
        attach_console();
        if let Err(e) = r {
            eprintln!("오류: {e}");
            std::process::exit(1);
        }
        return;
    }
    let open = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || !matches!(args[i - 1].as_str(), "--capture"))).map(|(_, a)| PathBuf::from(a));
    let capture = args.iter().position(|a| a == "--capture").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let mut vb = eframe::egui::ViewportBuilder::default().with_title("뚝딱클립").with_inner_size([1440.0, 900.0]);
    vb = if capture.is_some() { vb.with_active(false).with_position([40.0, 40.0]) } else { vb.with_maximized(true) };
    let options = eframe::NativeOptions {
        viewport: vb
            .with_min_inner_size([960.0, 600.0])
            .with_drag_and_drop(true)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    let r = eframe::run_native("뚝딱클립", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, open, capture)))));
    if let Err(e) = r {
        eprintln!("{e}");
    }
}

/// Gives a command-line run the console it was started from, unless its
/// output already goes somewhere (a pipe or a file).
fn attach_console() {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn AttachConsole(pid: u32) -> i32;
        }
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        // SAFETY: plain Win32 calls with no pointers.
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == -1 {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}
