//! Finding and starting FFmpeg, which reads and writes every video and sound file.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// `ffmpeg.exe` / `ffprobe.exe`: in `ffmpeg\` beside the program, in the
/// source tree's `third_party\ffmpeg\`, or on PATH.
fn find(name: &str) -> PathBuf {
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut places = Vec::new();
    if let Ok(me) = std::env::current_exe()
        && let Some(dir) = me.parent()
    {
        places.push(dir.join("ffmpeg").join(&exe));
        places.push(dir.join(&exe));
    }
    places.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("third_party").join("ffmpeg").join(&exe));
    places.into_iter().find(|p| p.exists()).unwrap_or_else(|| PathBuf::from(exe))
}

pub fn ffmpeg_path() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| find("ffmpeg"))
}

pub fn ffprobe_path() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| find("ffprobe"))
}

fn quiet(mut c: Command) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up for each run.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    c
}

/// `ffmpeg -hide_banner -loglevel error -nostdin …`, output piped.
pub fn ffmpeg() -> Command {
    let mut c = Command::new(ffmpeg_path());
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    quiet(c)
}

pub fn ffprobe() -> Command {
    let mut c = Command::new(ffprobe_path());
    c.args(["-hide_banner", "-loglevel", "error"]);
    quiet(c)
}

/// Whether FFmpeg can be started at all.
pub fn available() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        let mut c = ffmpeg();
        c.arg("-version");
        c.output().map(|o| o.status.success()).unwrap_or(false)
    })
}

/// Seconds as FFmpeg reads them.
pub fn secs(t: f64) -> String {
    format!("{:.6}", t.max(0.0))
}
