//! What a file holds: ffprobe for video and sound, the image reader for pictures.

use std::path::Path;

use serde_json::Value;

use crate::entities::project::model::{Media, MediaKind};
use crate::shared::lib::ffmpeg;

const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"];

pub fn is_picture(path: &Path) -> bool {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| PICTURES.contains(&e.as_str()))
}

/// Reads the file's kind, length, size and frame rate. The id is left 0.
pub fn probe(path: &Path) -> Result<Media, String> {
    if !path.exists() {
        return Err(format!("파일이 없습니다: {}", path.display()));
    }
    if is_picture(path) {
        let (w, h) = image::image_dimensions(path).map_err(|e| format!("그림을 읽지 못했습니다: {e}"))?;
        return Ok(Media { id: 0, path: path.to_path_buf(), kind: MediaKind::Image, duration: 5.0, width: w, height: h, fps: 0.0, has_audio: false });
    }
    let mut c = ffmpeg::ffprobe();
    c.args(["-print_format", "json", "-show_format", "-show_streams"]).arg(path);
    let out = c.output().map_err(|e| format!("FFmpeg(ffprobe)를 실행하지 못했습니다: {e}"))?;
    if !out.status.success() {
        return Err(format!("영상·소리 파일로 읽지 못했습니다: {}", path.display()));
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    parse(path, &v)
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// "30000/1001" → 29.97.
fn rate(v: &Value) -> Option<f64> {
    let s = v.as_str()?;
    let (a, b) = s.split_once('/')?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (b > 0.0 && a > 0.0).then_some(a / b)
}

fn parse(path: &Path, v: &Value) -> Result<Media, String> {
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64() != Some(1));
    let has_audio = streams.iter().any(|s| s["codec_type"] == "audio");
    let mut duration = num(&v["format"]["duration"]).unwrap_or(0.0);
    let mut m = Media { id: 0, path: path.to_path_buf(), kind: MediaKind::Audio, duration, width: 0, height: 0, fps: 0.0, has_audio };
    if let Some(s) = video {
        m.kind = MediaKind::Video;
        m.width = s["width"].as_u64().unwrap_or(0) as u32;
        m.height = s["height"].as_u64().unwrap_or(0) as u32;
        m.fps = rate(&s["avg_frame_rate"]).or_else(|| rate(&s["r_frame_rate"])).unwrap_or(30.0);
        if duration == 0.0 {
            duration = num(&s["duration"]).unwrap_or(0.0);
        }
        // Phone videos stand up by a rotation tag; FFmpeg turns the pictures upright.
        let rot = s["side_data_list"].as_array().and_then(|l| l.iter().find_map(|d| d["rotation"].as_f64())).or_else(|| num(&s["tags"]["rotate"])).unwrap_or(0.0);
        if (rot.abs() - 90.0).abs() < 1.0 || (rot.abs() - 270.0).abs() < 1.0 {
            std::mem::swap(&mut m.width, &mut m.height);
        }
        // A single picture handed over as a video (e.g. an image FFmpeg reads).
        if duration <= 0.0 || s["codec_name"] == "png" || s["codec_name"] == "mjpeg" && duration < 0.1 {
            m.kind = MediaKind::Image;
            duration = 5.0;
        }
    } else if !has_audio {
        return Err(format!("영상도 소리도 없는 파일입니다: {}", path.display()));
    }
    m.duration = duration;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_rotated_phone_video() {
        let v: Value = serde_json::json!({
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 1920, "height": 1080, "avg_frame_rate": "30000/1001",
                 "side_data_list": [{"rotation": -90}], "disposition": {"attached_pic": 0}},
                {"codec_type": "audio"}
            ],
            "format": {"duration": "12.5"}
        });
        let m = parse(Path::new("a.mp4"), &v).unwrap();
        assert_eq!((m.kind, m.width, m.height, m.has_audio), (MediaKind::Video, 1080, 1920, true));
        assert!((m.fps - 29.97).abs() < 0.01);
        assert_eq!(m.duration, 12.5);
    }

    #[test]
    fn cover_art_is_not_video() {
        let v: Value = serde_json::json!({
            "streams": [{"codec_type": "audio"}, {"codec_type": "video", "disposition": {"attached_pic": 1}}],
            "format": {"duration": "180"}
        });
        assert_eq!(parse(Path::new("a.mp3"), &v).unwrap().kind, MediaKind::Audio);
    }
}
