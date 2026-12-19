//! The tools the server offers, and the project they work on.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::app::{describe, headless, ops};
use crate::entities::media::{Decoders, api::probe};
use crate::entities::project::api;
use crate::entities::project::model::Project;
use crate::shared::lib::fonts;

/// How many earlier states `undo` can go back to.
const UNDO: usize = 50;

pub fn list() -> Value {
    let path = json!({"type": "string", "description": "파일 경로 (절대 경로)"});
    json!([
        {
            "name": "new_project",
            "description": "빈 프로젝트로 시작합니다 (트랙 V1 V2 A1 A2). 크기를 안 주면 처음 넣은 영상이 정합니다.",
            "inputSchema": {"type": "object", "properties": {
                "shape": {"type": "string", "enum": ["가로", "세로", "정사각", "세로45"], "description": "가로 16:9, 세로 9:16(쇼츠), 정사각 1:1, 세로45 4:5"},
                "quality": {"type": "integer", "enum": [720, 1080, 2160]},
                "fps": {"type": "number"}
            }}
        },
        {
            "name": "open_project",
            "description": "뚝딱클립 프로젝트(.ttv)를 엽니다. 영상 파일을 주면 그 파일 하나를 놓은 새 프로젝트가 됩니다.",
            "inputSchema": {"type": "object", "properties": {"path": path}, "required": ["path"]}
        },
        {
            "name": "project_info",
            "description": "프로젝트 전체: 크기, 길이, 파일, 트랙(위에서 아래로)과 클립(번호, 시작·끝 초, 글자, 효과). edit 전에 클립 번호를 여기서 봅니다.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "probe_media",
            "description": "영상·소리·그림 파일의 길이, 크기, 프레임 수, 소리 유무.",
            "inputSchema": {"type": "object", "properties": {"path": path}, "required": ["path"]}
        },
        {
            "name": "edit",
            "description": format!("편집 단계를 차례로 적용합니다. 하나라도 실패하면 아무것도 바뀌지 않습니다.\n{}", ops::GUIDE),
            "inputSchema": {"type": "object", "properties": {
                "steps": {"type": "array", "items": {"type": "object"}, "description": "[{\"op\": \"…\", …}, …]"}
            }, "required": ["steps"]}
        },
        {
            "name": "undo",
            "description": "마지막 edit(또는 new_project, open_project) 전으로 되돌립니다.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "render_frames",
            "description": "장면을 그림으로 봅니다. times를 주면 그 시간들, 아니면 count장을 영상 전체에 고르게 (기본 8). 여러 장은 한 그림에 왼쪽 위부터 4장씩.",
            "inputSchema": {"type": "object", "properties": {
                "times": {"type": "array", "items": {"type": "number"}, "description": "초"},
                "count": {"type": "integer"},
                "width": {"type": "integer", "description": "한 장의 너비 (한 장이면 기본 640, 여러 장이면 320)"}
            }}
        },
        {
            "name": "save_project",
            "description": "프로젝트(.ttv)로 저장합니다. 뚝딱클립 창에서 열어 이어서 편집할 수 있습니다.",
            "inputSchema": {"type": "object", "properties": {"path": path}, "required": ["path"]}
        },
        {
            "name": "export_video",
            "description": "mp4로 내보냅니다 (영상 길이에 따라 오래 걸릴 수 있음).",
            "inputSchema": {"type": "object", "properties": {
                "path": path,
                "encoder": {"type": "string", "enum": ["cpu", "nvidia", "amd", "intel"], "description": "기본 cpu (어디서나)"},
                "quality": {"type": "integer", "description": "18 원본에 가깝게, 20 기본, 23 보통, 28 작게"},
                "width": {"type": "integer", "description": "너비를 줄여 내보낼 때 (높이는 비율대로)"}
            }, "required": ["path"]}
        },
        {
            "name": "list_fonts",
            "description": "글자 클립에 쓸 수 있는 글꼴: 뚝딱체 Bold, 뚝딱체 Black, 맑은 고딕과 설치된 글꼴.",
            "inputSchema": {"type": "object", "properties": {"query": {"type": "string", "description": "이 말이 든 이름만"}}}
        }
    ])
}

pub struct Server {
    p: Project,
    path: Option<PathBuf>,
    undo: Vec<Project>,
}

fn text(t: impl Into<String>) -> Value {
    json!({"content": [{"type": "text", "text": t.into()}]})
}

fn fail(t: impl Into<String>) -> Value {
    json!({"content": [{"type": "text", "text": t.into()}], "isError": true})
}

fn path_arg(a: &Value) -> Result<PathBuf, String> {
    a.get("path").and_then(Value::as_str).map(PathBuf::from).ok_or_else(|| "path가 필요합니다".into())
}

fn folder_exists(p: &Path) -> Result<(), String> {
    match p.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) if !d.is_dir() => Err(format!("폴더가 없습니다: {}", d.display())),
        _ => Ok(()),
    }
}

impl Server {
    pub fn new() -> Server {
        Server { p: Project::new(), path: None, undo: Vec::new() }
    }

    fn remember(&mut self) {
        self.undo.push(self.p.clone());
        if self.undo.len() > UNDO {
            self.undo.remove(0);
        }
    }

    fn summary(&self) -> String {
        let clips: usize = self.p.tracks.iter().map(|t| t.clips.len()).sum();
        format!("{}x{} {}fps, {:.2}초, 트랙 {}개, 클립 {}개", self.p.width, self.p.height, self.p.fps, self.p.duration(), self.p.tracks.len(), clips)
    }

    /// A tool's answer; `None` when there is no such tool.
    pub fn call(&mut self, name: &str, a: &Value) -> Option<Value> {
        let r = match name {
            "new_project" => {
                self.remember();
                self.p = Project::new();
                self.path = None;
                let mut step = a.clone();
                step["op"] = json!("project");
                let chosen = ["shape", "width", "fps"].iter().any(|k| a.get(*k).is_some());
                let r = ops::apply(&mut self.p, &step, None);
                self.p.frame_set = chosen;
                r.map(|_| text(format!("새 프로젝트: {}{}", self.summary(), if chosen { "" } else { " (처음 넣는 영상이 크기를 정함)" })))
            }
            "open_project" => path_arg(a).and_then(|f| {
                let p = headless::open_any(&f)?;
                self.remember();
                self.p = p;
                self.path = f.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)).then_some(f);
                Ok(text(format!("열었습니다: {}", self.summary())))
            }),
            "project_info" => Ok(text(serde_json::to_string_pretty(&describe::project(&self.p)).unwrap_or_default())),
            "probe_media" => path_arg(a).and_then(|f| probe::probe(&f)).map(|m| text(serde_json::to_string_pretty(&describe::media(&m)).unwrap_or_default())),
            "edit" => self.edit(a),
            "undo" => match self.undo.pop() {
                Some(p) => {
                    self.p = p;
                    Ok(text(format!("되돌렸습니다: {}", self.summary())))
                }
                None => Err("되돌릴 것이 없습니다".into()),
            },
            "render_frames" => self.render(a),
            "save_project" => path_arg(a).and_then(|f| {
                folder_exists(&f)?;
                let f = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case(api::EXT)) { f } else { f.with_extension(api::EXT) };
                api::save(&self.p, &f)?;
                let m = format!("저장: {}", f.display());
                self.path = Some(f);
                Ok(text(m))
            }),
            "export_video" => self.export(a),
            "list_fonts" => {
                let q = a.get("query").and_then(Value::as_str).map(str::to_lowercase);
                let mut names: Vec<String> = ["뚝딱체 Bold", "뚝딱체 Black", "맑은 고딕"].map(String::from).to_vec();
                names.extend(fonts::list_now().iter().map(|f| f.name.clone()).filter(|n| q.as_ref().is_none_or(|q| n.to_lowercase().contains(q.as_str()))));
                Ok(text(names.join("\n")))
            }
            _ => return None,
        };
        Some(r.unwrap_or_else(fail))
    }

    fn edit(&mut self, a: &Value) -> Result<Value, String> {
        let steps = a.get("steps").ok_or("steps: [{\"op\": …}, …]가 필요합니다")?;
        // Some clients send the array as a string.
        let steps = match steps {
            Value::String(s) => ops::parse(s)?,
            v => v.clone(),
        };
        let mut p = self.p.clone();
        let base = self.path.as_ref().and_then(|f| f.parent()).map(Path::to_path_buf);
        let done = ops::apply_all(&mut p, &steps, base.as_deref())?;
        self.remember();
        self.p = p;
        let lines: Vec<String> = done.iter().enumerate().map(|(i, d)| format!("{}. {d}", i + 1)).collect();
        Ok(text(format!("{}\n지금: {}", lines.join("\n"), self.summary())))
    }

    fn render(&mut self, a: &Value) -> Result<Value, String> {
        if self.p.duration() <= 0.0 {
            return Err("타임라인이 비어 있습니다".into());
        }
        let times: Vec<f64> = match a.get("times").and_then(Value::as_array) {
            Some(t) if !t.is_empty() => t.iter().filter_map(Value::as_f64).take(60).collect(),
            _ => headless::spread(&self.p, a.get("count").and_then(Value::as_u64).unwrap_or(8).clamp(1, 60) as usize),
        };
        let one = times.len() == 1;
        let w = a.get("width").and_then(Value::as_u64).map(|w| w as u32).unwrap_or(if one { 640 } else { 320 }).clamp(64, 1920);
        let img = if one { headless::frame(&self.p, &mut Decoders::default(), times[0], w) } else { headless::sheet(&self.p, &times, w, 4)? };
        let png = img.encode_png().map_err(|e| e.to_string())?;
        let label = if one { format!("{}초", times[0]) } else { format!("왼쪽 위부터 4장씩: {}초", times.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ")) };
        Ok(json!({"content": [
            {"type": "image", "data": super::base64(&png), "mimeType": "image/png"},
            {"type": "text", "text": label}
        ]}))
    }

    fn export(&mut self, a: &Value) -> Result<Value, String> {
        let f = path_arg(a)?;
        let enc = headless::encoder(a.get("encoder").and_then(Value::as_str).unwrap_or("cpu"))?;
        let q = a.get("quality").and_then(Value::as_u64).unwrap_or(20).min(51) as u8;
        let w = a.get("width").and_then(Value::as_u64).map(|w| w as u32);
        headless::export(&self.p, &f, enc, q, w, |_, _| {}).map(text)
    }
}
