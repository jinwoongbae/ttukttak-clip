//! Working without a window: looking into, editing, drawing and exporting
//! projects from the command line (for people, scripts and AI agents).

use std::path::Path;

use crate::app::{describe, headless, ops};
use crate::entities::media::{Decoders, api::probe};
use crate::entities::project::api;
use crate::entities::project::model::{Project, Source, TextStyle, TrackKind, Transition, TransitionKind};
use crate::shared::lib::fonts;

pub const USAGE: &str = "뚝딱클립 (TtukttakClip) — 무료 멀티트랙 영상 편집기

사용법:
  ttukttak-clip [프로젝트.ttv | 영상 …]           창으로 열기
  ttukttak-clip --help                            이 도움말
  ttukttak-clip --ops                             편집 단계(JSON) 쓰는 법 (--edit에 씀)
  ttukttak-clip --info <프로젝트|파일>             프로젝트(트랙, 클립 번호, 시간…)나 파일 정보를 JSON으로
  ttukttak-clip --edit <프로젝트|new> <단계.json> <결과.ttv>
        편집 단계를 차례로 적용해 저장합니다. 한 단계라도 실패하면 저장하지 않고 종료 코드 1.
        단계 파일 안의 상대 경로는 단계 파일 기준입니다.
  ttukttak-clip --shot <프로젝트|파일> <초> <그림.png> [너비]       한 장면을 그림으로
  ttukttak-clip --sheet <프로젝트> <그림.png> [장수] [너비]         고르게 뽑은 장면들을 한 장에 (기본 12장, 320)
  ttukttak-clip --export <프로젝트> <결과.mp4> [cpu|nvidia|amd|intel] [--quality 18~28] [--width 1280]
        mp4로 내보내기 (기본 cpu, 품질 20, 프로젝트 크기)
  ttukttak-clip --fonts [찾을 말]                 설치된 글꼴 이름 (글자 클립의 font에 씀)
  ttukttak-clip --demo <결과.ttv> <영상> [영상 …]  기능을 고루 쓴 시험용 프로젝트
  ttukttak-clip --mcp                             AI 도구용 MCP 서버 (stdin/stdout)
";

/// The first arguments that mean the command line, not the window.
pub const COMMANDS: [&str; 13] = ["--help", "-h", "/?", "--ops", "--info", "--probe", "--edit", "--shot", "--sheet", "--export", "--fonts", "--demo", "--commands"];

/// Handles a command-line call; `None` when the arguments are for the window.
pub fn run(args: &[String]) -> Option<Result<(), String>> {
    let cmd = args.first()?.as_str();
    if !COMMANDS.contains(&cmd) {
        return None;
    }
    let rest = &args[1..];
    let say = |r: Result<String, String>| r.map(|m| println!("{m}"));
    Some(match (cmd, rest) {
        ("--help" | "-h" | "/?", _) => {
            print!("{USAGE}");
            Ok(())
        }
        ("--ops" | "--commands", _) => {
            println!("{}", ops::GUIDE);
            Ok(())
        }
        ("--info" | "--probe", [f, ..]) => say(info(Path::new(f))),
        ("--edit", [from, steps, to, ..]) => edit(from, Path::new(steps), Path::new(to)),
        ("--shot", [f, t, out, more @ ..]) => say(shot(Path::new(f), t, Path::new(out), more.first())),
        ("--sheet", [f, out, more @ ..]) => say(sheet_cmd(Path::new(f), Path::new(out), more)),
        ("--export", [f, out, more @ ..]) => say(export_cmd(Path::new(f), Path::new(out), more)),
        ("--fonts", _) => {
            let q = rest.first().map(|q| q.to_lowercase());
            for f in fonts::list_now().iter().filter(|f| q.as_ref().is_none_or(|q| f.name.to_lowercase().contains(q.as_str()))) {
                println!("{}", f.name);
            }
            Ok(())
        }
        ("--demo", [out, files @ ..]) if !files.is_empty() => say(demo(Path::new(out), files)),
        _ => Err(format!("사용법이 맞지 않습니다: {cmd} (ttukttak-clip --help)")),
    })
}

fn info(path: &Path) -> Result<String, String> {
    let v = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)) {
        describe::project(&api::load(path)?)
    } else {
        describe::media(&probe::probe(path)?)
    };
    Ok(serde_json::to_string_pretty(&v).unwrap_or_default())
}

fn edit(from: &str, steps: &Path, to: &Path) -> Result<(), String> {
    let mut p = if from == "new" { Project::new() } else { headless::open_any(Path::new(from))? };
    let text = std::fs::read_to_string(steps).map_err(|e| format!("{}: {e}", steps.display()))?;
    let list = ops::parse(&text)?;
    let done = ops::apply_all(&mut p, &list, steps.parent())?;
    for (i, d) in done.iter().enumerate() {
        println!("{}. {d}", i + 1);
    }
    api::save(&p, to)?;
    println!("저장: {} ({:.1}초, 트랙 {}개, 클립 {}개)", to.display(), p.duration(), p.tracks.len(), p.tracks.iter().map(|t| t.clips.len()).sum::<usize>());
    Ok(())
}

fn shot(f: &Path, t: &str, out: &Path, width: Option<&String>) -> Result<String, String> {
    let p = headless::open_any(f)?;
    let t: f64 = t.parse().map_err(|_| "시간은 초로 적어 주세요")?;
    let w = width.and_then(|w| w.parse().ok()).unwrap_or(0);
    let start = std::time::Instant::now();
    let img = headless::frame(&p, &mut Decoders::default(), t, w);
    img.save_png(out).map_err(|e| e.to_string())?;
    Ok(format!("{}x{} at {t}s in {:?}", img.width(), img.height(), start.elapsed()))
}

fn sheet_cmd(f: &Path, out: &Path, more: &[String]) -> Result<String, String> {
    let p = headless::open_any(f)?;
    let n = more.first().and_then(|n| n.parse().ok()).unwrap_or(12usize).clamp(1, 60);
    let w = more.get(1).and_then(|w| w.parse().ok()).unwrap_or(320u32).clamp(64, 1920);
    let times = headless::spread(&p, n);
    let img = headless::sheet(&p, &times, w, 4)?;
    img.save_png(out).map_err(|e| e.to_string())?;
    Ok(format!("{} ({}장, 왼쪽 위부터 4장씩: {}초)", out.display(), times.len(), times.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ")))
}

fn export_cmd(f: &Path, out: &Path, more: &[String]) -> Result<String, String> {
    let p = headless::open_any(f)?;
    let mut enc = headless::encoder("cpu")?;
    let (mut quality, mut width) = (20u8, None);
    let mut it = more.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--quality" => quality = it.next().and_then(|q| q.parse().ok()).ok_or("--quality 다음에 숫자 (18~28)")?,
            "--width" => width = Some(it.next().and_then(|w| w.parse().ok()).ok_or("--width 다음에 너비")?),
            e => enc = headless::encoder(e)?,
        }
    }
    headless::export(&p, out, enc, quality, width, |d, t| eprint!("\r{d}/{t}"))
}

/// Clips laid end to end with transitions, a title that moves, and a second
/// clip shrunk into a corner: most of what the renderer does, in one file.
fn demo(out: &Path, files: &[String]) -> Result<String, String> {
    let mut p = Project::new();
    let ids: Vec<_> = files.iter().map(|f| probe::probe(Path::new(f)).map(|m| p.add_media(m))).collect::<Result<_, _>>()?;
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
        let ti = p.add_track(TrackKind::Video);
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
    api::save(&p, out)?;
    Ok(format!("{} — {:.1}s, {} tracks", out.display(), p.duration(), p.tracks.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edit_then_look() {
        let dir = std::env::temp_dir().join(format!("ttclip-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples");
        std::fs::copy(samples.join("testsrc.mp4"), dir.join("a.mp4")).unwrap();
        // Relative paths are read from the steps file's folder.
        std::fs::write(dir.join("steps.json"), "{\"op\":\"project\",\"shape\":\"정사각\",\"quality\":720}\n{\"op\":\"add_media\",\"path\":\"a.mp4\",\"len\":2}\n{\"op\":\"add_title\",\"text\":\"끝\",\"at\":1,\"len\":1}\n").unwrap();
        edit("new", &dir.join("steps.json"), &dir.join("out.ttv")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&info(&dir.join("out.ttv")).unwrap()).unwrap();
        assert_eq!(v["width"], 720);
        assert_eq!(v["duration"], 2.0);
        assert!(v["tracks"].as_array().unwrap().iter().any(|t| t["clips"].as_array().unwrap().iter().any(|c| c["text"] == "끝")));
        sheet_cmd(&dir.join("out.ttv"), &dir.join("s.png"), &["4".into(), "100".into()]).unwrap();
        assert!(dir.join("s.png").is_file());
        // A bad step: nothing saved.
        std::fs::write(dir.join("bad.json"), json!([{"op": "cut", "clip": 99, "at": 1}]).to_string()).unwrap();
        assert!(edit(&dir.join("out.ttv").display().to_string(), &dir.join("bad.json"), &dir.join("bad.ttv")).is_err());
        assert!(!dir.join("bad.ttv").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
