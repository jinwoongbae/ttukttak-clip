#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod entities;
mod features;
#[cfg(test)]
mod layers;
mod shared;
mod widgets;

use std::path::{Path, PathBuf};

use entities::media::api::probe;
use entities::project::model::{Project, Source, TextStyle, TransitionKind, Transition};
use entities::project::api;
use features::export::model::{self as export, Encoder};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str);
    let cli = |r: Result<String, String>| {
        attach_console();
        match r {
            Ok(m) => println!("{m}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    };
    match cmd {
        // ttukttak-clip --probe <file>                     what the file holds
        Some("--probe") if args.len() >= 2 => return cli(probe::probe(Path::new(&args[1])).map(|m| format!("{m:?}"))),
        // ttukttak-clip --shot <project|file> <seconds> <out.png> [width]
        Some("--shot") if args.len() >= 4 => return cli(shot(&args)),
        // ttukttak-clip --export <project> <out.mp4> [cpu|nvidia|amd|intel]
        Some("--export") if args.len() >= 3 => return cli(export_cli(&args)),
        // ttukttak-clip --demo <out.ttv> <video> [video…]  a project to try things on
        Some("--demo") if args.len() >= 3 => return cli(demo(&args)),
        _ => {}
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

/// A project file, or a media file put alone on a new project.
fn open_any(path: &Path) -> Result<Project, String> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)) {
        return api::load(path);
    }
    let mut p = Project::new();
    let id = p.add_media(probe::probe(path)?);
    p.place_media(id, 0.0, None);
    Ok(p)
}

fn shot(args: &[String]) -> Result<String, String> {
    let p = open_any(Path::new(&args[1]))?;
    let t: f64 = args[2].parse().map_err(|_| "시간은 초로 적어 주세요")?;
    let w: u32 = args.get(4).and_then(|w| w.parse().ok()).unwrap_or(p.width);
    let h = ((w as f64 * p.height as f64 / p.width as f64).round() as u32).max(2);
    let start = std::time::Instant::now();
    let mut dec = entities::media::Decoders::default();
    let img = entities::render::compose::render(&p, &mut dec, t, w, h);
    img.save_png(&args[3]).map_err(|e| e.to_string())?;
    Ok(format!("{w}x{h} at {t}s in {:?}", start.elapsed()))
}

fn export_cli(args: &[String]) -> Result<String, String> {
    let p = open_any(Path::new(&args[1]))?;
    let encoder = match args.get(3).map(String::as_str) {
        Some("nvidia") => Encoder::Nvidia,
        Some("amd") => Encoder::Amd,
        Some("intel") => Encoder::Intel,
        _ => Encoder::Cpu,
    };
    let audio = entities::media::load_audio(&p);
    let s = export::Settings { out: PathBuf::from(&args[2]), width: p.width, height: p.height, quality: 20, encoder };
    let start = std::time::Instant::now();
    export::run_blocking(&p, &audio, &s, |d, t| eprintln!("{d}/{t}"))?;
    Ok(format!("{} ({:.1}s of video) in {:?}", args[2], p.duration(), start.elapsed()))
}

/// Clips laid end to end with transitions, a title that moves, and a second
/// clip shrunk into a corner: most of what the renderer does, in one file.
fn demo(args: &[String]) -> Result<String, String> {
    let mut p = Project::new();
    let ids: Vec<_> = args[2..].iter().map(|f| probe::probe(Path::new(f)).map(|m| p.add_media(m))).collect::<Result<_, _>>()?;
    let mut at = 0.0;
    let mut first = None;
    for (i, &id) in ids.iter().enumerate() {
        let c = p.place_media(id, at, None).ok_or("클립을 놓지 못했습니다")?;
        let ti = p.find(c).unwrap().0;
        if let Some(f) = first {
            // Everything on the first clip's track, one after another.
            if ti != f {
                p.move_clip(c, f, at);
            }
        } else {
            first = Some(ti);
        }
        let clip = p.clip_mut(c).unwrap();
        if i > 0 {
            clip.transition = Some(Transition { kind: TransitionKind::ALL[i % TransitionKind::ALL.len()], dur: 1.0 });
        }
        at = clip.end();
    }
    // Picture in picture: the first file again, small, top right.
    if let Some(&id) = ids.first() {
        let ti = p.add_track(entities::project::model::TrackKind::Video);
        let c = p.place_media(id, 1.0, Some(ti)).unwrap();
        let (pw, ph) = (p.width as f32, p.height as f32);
        let clip = p.clip_mut(c).unwrap();
        clip.len = clip.len.min(3.0);
        clip.transform.scale.value = 0.3;
        clip.transform.x.value = pw * 0.32;
        clip.transform.y.value = -ph * 0.3;
        clip.color.saturation.value = -1.0;
        clip.fade_in = 0.5;
        clip.audio_detached = true;
    }
    let title = TextStyle { text: "뚝딱클립\n멀티트랙 편집".into(), size: p.height as f32 * 0.09, outline: 4.0, ..Default::default() };
    let t = p.place_generated(Source::Text(title), "제목", 0.0, 3.0);
    let c = p.clip_mut(t).unwrap();
    c.transform.y.toggle_key(0.0);
    c.transform.y.set(0.0, 200.0);
    c.transform.y.toggle_key(1.0);
    c.transform.y.set(1.0, 0.0);
    c.transform.opacity.toggle_key(0.0);
    c.transform.opacity.set(0.0, 0.0);
    c.transform.opacity.toggle_key(0.6);
    c.transform.opacity.set(0.6, 1.0);
    c.fade_out = 0.5;
    api::save(&p, Path::new(&args[1]))?;
    Ok(format!("{} — {:.1}s, {} tracks", args[1], p.duration(), p.tracks.len()))
}

#[cfg(windows)]
fn attach_console() {
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    unsafe {
        AttachConsole(u32::MAX);
    }
}

#[cfg(not(windows))]
fn attach_console() {}
