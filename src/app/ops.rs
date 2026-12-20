//! Editing a project with written-down steps (JSON), for the command line
//! (`--edit`) and the MCP server: what someone does with the mouse, as
//! data. Each step is `{"op": "...", …}`; steps are applied in order.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::entities::media::api::probe;
use crate::entities::project::anim::{Anim, Ease, Key};
use crate::entities::project::model::*;
use crate::features::project_settings::model::Shape;
use crate::features::titles::model as titles;
use crate::shared::lib::fonts;

/// The steps, for people and AI tools.
pub const GUIDE: &str = r##"편집 단계는 JSON 배열입니다. 단계마다 {"op": "…", …}이고 차례로 적용됩니다.
시간은 초, 위치·크기는 영상 픽셀입니다. 클립은 번호(clip)로 가리킵니다 (번호는 info에서, add_* 결과에서).
트랙은 "V1"(맨 아래 영상) "V2"… "A1"(첫 소리) … 로 씁니다. 색은 "#rrggbb"나 "#rrggbbaa".

{"op":"project", "shape":"가로|세로|정사각|세로45", "quality":720|1080|2160, "width":1920, "height":1080, "fps":30, "background":"#000000"}
    영상 틀 (shape+quality 또는 width+height). 빈 프로젝트에 처음 넣은 영상이 틀을 정하기도 합니다.
{"op":"add_media", "path":"C:/영상/a.mp4", "at":0, "track":"V1", "from":2, "to":8, "fit":"fill"}
    영상·그림·소리 파일 넣기. at이 없으면 영상·그림은 V1 끝에 이어 붙이고, 소리는 0초.
    from/to: 원본에서 쓸 구간(초). 그림은 기본 5초 (len으로 바꿈).
{"op":"add_title", "text":"제목\n둘째 줄", "at":0, "len":4, "preset":"기본 제목|굵은 제목|자막|노란 강조|테두리 글자",
 "size":96, "color":"#ffffff", "font":"뚝딱체 Bold|뚝딱체 Black|맑은 고딕|설치된 글꼴 이름", "align":"left|center|right",
 "outline":4, "outline_color":"#000000", "shadow":true, "box":"#00000096", "x":0, "y":400}
    글자 클립. x, y는 화면 가운데에서 떨어진 거리 (y가 +면 아래). 자막은 preset "자막", y 약 영상 높이의 0.4배.
{"op":"add_color", "color":"#000000", "at":0, "len":3}          색 화면
{"op":"cut", "clip":5, "at":12.5}                               자르기 (오른쪽 조각의 번호를 돌려줌)
{"op":"cut_all", "at":12.5}                                     그 시점의 모든 클립 자르기
{"op":"delete", "clips":[5,7], "ripple":true}                   지우기 (ripple이면 뒤 클립을 당김)
{"op":"move", "clip":5, "at":10, "track":"V2"}                  옮기기 (놓인 자리의 다른 클립은 잘려 나감)
{"op":"trim", "clip":5, "start":1, "end":6}                     클립의 시작·끝을 타임라인 시간으로 (보이는 장면은 그대로)
{"op":"set", "clip":5, "speed":2, "volume":0.5, "fade_in":0.5, "fade_out":1,
 "fit":"fit|fill", "x":0, "y":0, "scale":1, "rotation":0, "opacity":1,
 "brightness":0, "contrast":0, "saturation":0, "temperature":0,
 "transition":{"kind":"디졸브|검은 화면|흰 화면|닦아내기 ←|닦아내기 →|밀어내기 ←|밀어내기 ↑|확대|원형", "dur":1} 또는 null,
 "enter":{"kind":"fade|left|right|top|bottom|grow|shrink", "dur":0.5} 또는 null, "exit":{…} 또는 null,
 "text":"…", "size":…, "color":"…" (글자·색 클립은 add_title의 항목도)}
    클립 고치기. enter/exit: 들어오기·나가기 (left는 들어올 때 왼쪽에서, 나갈 때 왼쪽으로; grow는 커지며 나타나기·작아지며 사라지기).
    fit: 틀과 비율이 다른 영상을 fit(전체가 보이게, 남는 곳은 띠)·fill(꽉 채우고 가장자리 잘림).
    scale 1은 fit/fill 그대로의 크기, 색 보정은 -1~1, transition은 앞 클립에서 넘어오는 장면 전환.
{"op":"movement", "clip":5, "from":1, "to":3, "start":{"x":-500,"opacity":0}, "end":{"x":0,"opacity":1}, "ease":"smooth"}
    움직임: 클립의 from~to초(클립 시작부터) 동안 start 모습에서 end 모습으로. 안 적은 값은 지금 그대로.
    값 이름은 animate의 property와 같고, 다른 움직임과 겹칠 수 없습니다.
{"op":"animate", "clip":5, "property":"x|y|scale|rotation|opacity|brightness|contrast|saturation|temperature|volume",
 "keys":[[0,0],[1.5,200,"smooth"]]}
    움직임: [클립 시작부터 초, 값, 다음 키까지 넘어가는 방식(smooth 기본|linear|hold)]. keys가 []이면 움직임을 없앰.
    글자가 날아 들어오는 정도라면 set의 enter/exit가 더 간단합니다.
{"op":"detach_audio", "clip":5}                                 영상의 소리를 소리 트랙으로 떼어 내기
{"op":"close_gaps", "track":"V1"}                               빈 곳 당기기 (다른 트랙도 같이 움직임)
{"op":"track", "track":"A1", "volume":0.3, "muted":false, "hidden":false, "locked":false}
{"op":"add_track", "kind":"video|audio"}"##;

/// Applies the steps in order; stops at the first that fails, saying which.
/// Returns what each step did.
pub fn apply_all(p: &mut Project, steps: &Value, base: Option<&Path>) -> Result<Vec<Value>, String> {
    let list: Vec<&Value> = match steps {
        Value::Array(a) => a.iter().collect(),
        Value::Object(_) => vec![steps],
        _ => return Err("편집 단계는 JSON 배열이어야 합니다".into()),
    };
    let mut out = Vec::new();
    for (i, s) in list.into_iter().enumerate() {
        let op = s.get("op").and_then(Value::as_str).unwrap_or("?");
        out.push(apply(p, s, base).map_err(|e| format!("{}번째 단계({op}): {e}", i + 1))?);
    }
    Ok(out)
}

/// Reads steps from text: a JSON array, or one JSON object per line.
pub fn parse(text: &str) -> Result<Value, String> {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }
    let mut steps = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
            continue;
        }
        steps.push(serde_json::from_str(line).map_err(|e| format!("{}번째 줄: JSON이 아닙니다: {e}", n + 1))?);
    }
    Ok(Value::Array(steps))
}

fn num(s: &Value, k: &str) -> Option<f64> {
    s.get(k).and_then(Value::as_f64)
}

fn need(s: &Value, k: &str) -> Result<f64, String> {
    num(s, k).ok_or_else(|| format!("{k}(숫자)가 필요합니다"))
}

fn clip_id(p: &Project, s: &Value, k: &str) -> Result<Id, String> {
    let id = s.get(k).and_then(Value::as_u64).ok_or_else(|| format!("{k}(클립 번호)가 필요합니다"))?;
    p.clip(id).map(|_| id).ok_or_else(|| format!("{id}번 클립이 없습니다"))
}

/// A track by name ("V1", "A2") or index.
pub fn track(p: &Project, v: &Value) -> Result<usize, String> {
    if let Some(i) = v.as_u64() {
        return if (i as usize) < p.tracks.len() { Ok(i as usize) } else { Err(format!("{i}번 트랙이 없습니다")) };
    }
    let name = v.as_str().ok_or("트랙은 \"V1\" \"A1\"처럼")?.trim();
    p.tracks.iter().position(|t| t.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("{name} 트랙이 없습니다 (있는 트랙: {})", names(p)))
}

fn names(p: &Project) -> String {
    p.tracks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")
}

pub fn color(v: &Value) -> Result<[u8; 4], String> {
    let s = v.as_str().ok_or("색은 \"#rrggbb\"처럼")?.trim().trim_start_matches('#');
    let h = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or(""), 16).map_err(|_| format!("색을 읽지 못했습니다: #{s}"));
    match s.len() {
        6 => Ok([h(0)?, h(2)?, h(4)?, 255]),
        8 => Ok([h(0)?, h(2)?, h(4)?, h(6)?]),
        _ => Err(format!("색은 #rrggbb나 #rrggbbaa: #{s}")),
    }
}

pub fn hex(c: [u8; 4]) -> String {
    if c[3] == 255 { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) }
}

/// A font by the name the program shows, or an installed one.
pub fn font(name: &str) -> Result<TextFont, String> {
    let n = name.trim();
    if let Some(f) = TextFont::BUILT_IN.iter().find(|f| f.label().eq_ignore_ascii_case(n)) {
        return Ok(f.clone());
    }
    let all = fonts::list_now();
    let low = n.to_lowercase();
    let f = all.iter().find(|f| f.name.to_lowercase() == low).or_else(|| all.iter().find(|f| f.name.to_lowercase().starts_with(&low)));
    f.map(|f| TextFont::Installed { name: f.name.clone(), path: f.path.clone(), index: f.index }).ok_or_else(|| format!("'{n}' 글꼴이 없습니다 (list_fonts / --fonts로 이름 확인)"))
}

fn transition_kind(s: &str) -> Result<TransitionKind, String> {
    let n = s.trim();
    TransitionKind::ALL
        .into_iter()
        .find(|k| k.label() == n || format!("{k:?}").eq_ignore_ascii_case(n))
        .ok_or_else(|| format!("장면 전환 '{n}'을 모릅니다 ({})", TransitionKind::ALL.map(|k| k.label()).join(", ")))
}

fn path_of(s: &Value, base: Option<&Path>) -> Result<PathBuf, String> {
    let p = PathBuf::from(s.get("path").and_then(Value::as_str).ok_or("path(파일 경로)가 필요합니다")?);
    Ok(match base {
        Some(b) if p.is_relative() => b.join(p),
        _ => p,
    })
}

/// Text-clip settings present in `s`, put on `st`.
fn text_style(st: &mut TextStyle, s: &Value) -> Result<(), String> {
    if let Some(t) = s.get("text").and_then(Value::as_str) {
        st.text = t.to_string();
    }
    if let Some(v) = num(s, "size") {
        st.size = v.clamp(4.0, 2000.0) as f32;
    }
    if let Some(v) = s.get("color") {
        st.color = color(v)?;
    }
    if let Some(f) = s.get("font").and_then(Value::as_str) {
        st.font = font(f)?;
    }
    if let Some(a) = s.get("align").and_then(Value::as_str) {
        st.align = match a {
            "left" | "왼쪽" => Align::Left,
            "right" | "오른쪽" => Align::Right,
            "center" | "가운데" => Align::Center,
            _ => return Err(format!("align은 left, center, right: {a}")),
        };
    }
    if let Some(v) = num(s, "outline") {
        st.outline = v.max(0.0) as f32;
    }
    if let Some(v) = s.get("outline_color") {
        st.outline_color = color(v)?;
    }
    if let Some(v) = s.get("shadow").and_then(Value::as_bool) {
        st.shadow = v;
    }
    match s.get("box") {
        Some(Value::Null) => st.background = None,
        Some(v) => st.background = Some(color(v)?),
        None => {}
    }
    Ok(())
}

fn anim_of<'a>(c: &'a mut Clip, name: &str) -> Result<&'a mut Anim, String> {
    Ok(match name {
        "x" => &mut c.transform.x,
        "y" => &mut c.transform.y,
        "scale" => &mut c.transform.scale,
        "rotation" => &mut c.transform.rotation,
        "opacity" => &mut c.transform.opacity,
        "brightness" => &mut c.color.brightness,
        "contrast" => &mut c.color.contrast,
        "saturation" => &mut c.color.saturation,
        "temperature" => &mut c.color.temperature,
        "volume" => &mut c.volume,
        _ => return Err(format!("움직일 수 있는 값이 아닙니다: {name}")),
    })
}

const PROPS: [&str; 10] = ["x", "y", "scale", "rotation", "opacity", "brightness", "contrast", "saturation", "temperature", "volume"];

/// The end of the last clip on the bottom video track.
fn v1_end(p: &Project) -> f64 {
    p.tracks.iter().rev().find(|t| t.kind == TrackKind::Video).and_then(|t| t.clips.last()).map(Clip::end).unwrap_or(0.0)
}

fn placed(p: &Project, id: Id) -> Value {
    let c = p.clip(id).unwrap();
    let ti = p.find(id).unwrap().0;
    json!({"clip": id, "track": p.tracks[ti].name, "start": round(c.start), "end": round(c.end())})
}

pub fn round(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

/// One step.
pub fn apply(p: &mut Project, s: &Value, base: Option<&Path>) -> Result<Value, String> {
    let op = s.get("op").and_then(Value::as_str).ok_or("op가 필요합니다")?;
    match op {
        "project" => {
            let before = (p.width, p.height);
            if let Some(sh) = s.get("shape").and_then(Value::as_str) {
                let shape = match sh {
                    "가로" | "wide" | "16:9" => Shape::Wide,
                    "세로" | "tall" | "9:16" => Shape::Tall,
                    "정사각" | "square" | "1:1" => Shape::Square,
                    "세로45" | "portrait" | "4:5" => Shape::Portrait,
                    _ => return Err(format!("shape은 가로, 세로, 정사각, 세로45: {sh}")),
                };
                let q = num(s, "quality").unwrap_or(1080.0) as u32;
                (p.width, p.height) = shape.size(q.clamp(144, 4320));
            }
            if let (Some(w), Some(h)) = (num(s, "width"), num(s, "height")) {
                p.width = (w as u32).clamp(16, 8192) & !1;
                p.height = (h as u32).clamp(16, 8192) & !1;
            }
            if let Some(f) = num(s, "fps") {
                p.fps = f.clamp(1.0, 240.0);
            }
            if let Some(b) = s.get("background") {
                let c = color(b)?;
                p.background = [c[0], c[1], c[2]];
            }
            p.frame_set = true;
            p.follow_frame(before.0, before.1);
            Ok(json!({"width": p.width, "height": p.height, "fps": p.fps}))
        }
        "add_media" => {
            let path = path_of(s, base)?;
            let m = probe::probe(&path)?;
            let kind = m.kind;
            let id = p.add_media(m);
            let track = match s.get("track") {
                Some(t) => Some(track(p, t)?),
                None => None,
            };
            let at = num(s, "at").unwrap_or(if kind == MediaKind::Audio { 0.0 } else { v1_end(p) });
            let track = track.or_else(|| (kind != MediaKind::Audio && num(s, "at").is_none()).then(|| p.tracks.iter().rposition(|t| t.kind == TrackKind::Video)).flatten());
            let c = p.place_media(id, at, track).ok_or("클립을 놓지 못했습니다")?;
            let fd = p.frame_dur();
            let src = p.media(id).map(Media::source_len).unwrap_or(f64::INFINITY);
            let clip = p.clip_mut(c).unwrap();
            let from = num(s, "from").unwrap_or(0.0).clamp(0.0, if src.is_finite() { src - fd } else { f64::MAX });
            let to = num(s, "to").map(|t| t.min(src)).or(num(s, "len").map(|l| from + l)).or(src.is_finite().then_some(src));
            clip.offset = from;
            if let Some(to) = to {
                clip.len = (to - from).max(fd);
            }
            let (ti, _) = p.find(c).unwrap();
            let (cs, ce) = (p.clip(c).unwrap().start, p.clip(c).unwrap().end());
            // Shortened after being put down: what it would have covered stays free.
            if !p.tracks[ti].is_free(cs, ce, Some(c)) {
                p.clear_range(ti, cs, ce, c);
            }
            match s.get("fit").and_then(Value::as_str) {
                Some("fill" | "채우기") => p.clip_mut(c).unwrap().fill = true,
                Some("fit" | "맞추기") | None => {}
                Some(f) => return Err(format!("fit은 fit이나 fill: {f}")),
            }
            let mut r = placed(p, c);
            r["width"] = json!(p.width);
            r["height"] = json!(p.height);
            Ok(r)
        }
        "add_title" => {
            let (w, h) = (p.width as f32, p.height as f32);
            let mut st = match s.get("preset").and_then(Value::as_str) {
                Some(name) => titles::presets(w, h).into_iter().find(|(n, _)| *n == name).map(|(_, st)| st).ok_or_else(|| format!("preset '{name}'이 없습니다"))?,
                None => titles::presets(w, h).remove(0).1,
            };
            text_style(&mut st, s)?;
            let at = num(s, "at").unwrap_or(0.0);
            let id = titles::add_title(p, st, at);
            if let Some(l) = num(s, "len") {
                let start = p.clip(id).unwrap().start;
                p.set_end(id, start + l.max(0.1), true);
            }
            let c = p.clip_mut(id).unwrap();
            if let Some(x) = num(s, "x") {
                c.transform.x.value = x as f32;
            }
            if let Some(y) = num(s, "y") {
                c.transform.y.value = y as f32;
            }
            Ok(placed(p, id))
        }
        "add_color" => {
            let c = color(s.get("color").unwrap_or(&json!("#000000")))?;
            let id = titles::add_solid(p, c, num(s, "at").unwrap_or(0.0));
            if let Some(l) = num(s, "len") {
                let start = p.clip(id).unwrap().start;
                p.set_end(id, start + l.max(0.1), true);
            }
            Ok(placed(p, id))
        }
        "cut" => {
            let id = clip_id(p, s, "clip")?;
            let t = need(s, "at")?;
            let r = p.split(id, p.snap_frame(t)).ok_or("그 시간은 클립 안이 아닙니다 (또는 잠긴 트랙)")?;
            Ok(json!({"left": id, "right": r}))
        }
        "cut_all" => {
            let t = need(s, "at")?;
            let n = p.split_at(p.snap_frame(t), &[]);
            Ok(json!({"cut": n}))
        }
        "delete" => {
            let ids: Vec<Id> = match s.get("clips").or(s.get("clip")) {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).collect(),
                Some(v) => v.as_u64().into_iter().collect(),
                None => return Err("clips(클립 번호 배열)가 필요합니다".into()),
            };
            if let Some(m) = ids.iter().find(|&&i| p.clip(i).is_none()) {
                return Err(format!("{m}번 클립이 없습니다"));
            }
            if s.get("ripple").and_then(Value::as_bool).unwrap_or(false) {
                p.ripple_delete(&ids);
            } else {
                p.delete(&ids);
            }
            let left = ids.iter().filter(|&&i| p.clip(i).is_some()).count();
            if left > 0 {
                return Err("잠긴 트랙의 클립은 지우지 못했습니다".into());
            }
            Ok(json!({"deleted": ids.len()}))
        }
        "move" => {
            let id = clip_id(p, s, "clip")?;
            let (ti, ci) = p.find(id).unwrap();
            let to = match s.get("track") {
                Some(t) => track(p, t)?,
                None => ti,
            };
            let at = num(s, "at").unwrap_or(p.tracks[ti].clips[ci].start);
            if !p.move_clip(id, to, at) {
                return Err("옮기지 못했습니다 (영상은 영상 트랙, 소리는 소리 트랙으로만; 잠긴 트랙은 안 됨)".into());
            }
            Ok(placed(p, id))
        }
        "trim" => {
            let id = clip_id(p, s, "clip")?;
            if let Some(t) = num(s, "start") {
                p.set_start(id, t, true);
            }
            if let Some(t) = num(s, "end") {
                p.set_end(id, t, true);
            }
            Ok(placed(p, id))
        }
        "set" => {
            let id = clip_id(p, s, "clip")?;
            if let Some(v) = num(s, "speed") {
                if p.clip(id).unwrap().media_id().is_none() {
                    return Err("속도는 영상·소리 클립만".into());
                }
                p.set_speed(id, v);
            }
            let c = p.clip_mut(id).unwrap();
            for k in PROPS {
                if let Some(v) = num(s, k) {
                    let a = anim_of(c, k)?;
                    a.value = v as f32;
                    a.keys.clear();
                }
            }
            match s.get("fit").and_then(Value::as_str) {
                Some("fit" | "맞추기") => c.fill = false,
                Some("fill" | "채우기") => c.fill = true,
                Some(f) => return Err(format!("fit은 fit(맞추기, 띠가 생김)이나 fill(채우기, 가장자리 잘림): {f}")),
                None => {}
            }
            if let Some(v) = num(s, "fade_in") {
                c.fade_in = v.clamp(0.0, c.len);
            }
            if let Some(v) = num(s, "fade_out") {
                c.fade_out = v.clamp(0.0, c.len);
            }
            for (k, slot) in [("enter", &mut c.enter), ("exit", &mut c.exit)] {
                match s.get(k) {
                    Some(Value::Null) => *slot = None,
                    Some(m) => {
                        let name = m.get("kind").and_then(Value::as_str).unwrap_or("fade");
                        let kind = MotionKind::ALL.into_iter().find(|x| x.key() == name || x.label(k == "exit") == name).ok_or_else(|| format!("{k}.kind는 fade, left, right, top, bottom, grow, shrink: {name}"))?;
                        let dur = m.get("dur").and_then(Value::as_f64).unwrap_or(0.5).clamp(0.1, c.len);
                        *slot = Some(Motion { kind, dur });
                    }
                    None => {}
                }
            }
            match s.get("transition") {
                Some(Value::Null) => c.transition = None,
                Some(t) => {
                    let kind = transition_kind(t.get("kind").and_then(Value::as_str).unwrap_or("디졸브"))?;
                    let dur = t.get("dur").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.1, c.len);
                    c.transition = Some(Transition { kind, dur });
                }
                None => {}
            }
            match &mut c.source {
                Source::Text(st) => {
                    text_style(st, s)?;
                    c.name = st.text.lines().next().unwrap_or("글자").to_string();
                }
                Source::Solid(col) => {
                    if let Some(v) = s.get("color") {
                        *col = color(v)?;
                    }
                }
                Source::Media(_) => {
                    if s.get("text").is_some() {
                        return Err("text는 글자 클립만".into());
                    }
                }
            }
            Ok(placed(p, id))
        }
        "animate" => {
            let id = clip_id(p, s, "clip")?;
            let prop = s.get("property").and_then(Value::as_str).ok_or("property가 필요합니다")?;
            let keys = s.get("keys").and_then(Value::as_array).ok_or("keys: [[초, 값], …]가 필요합니다")?;
            let mut ks = Vec::new();
            for k in keys {
                let a = k.as_array().ok_or("key는 [초, 값] 또는 [초, 값, \"smooth\"]")?;
                let t = a.first().and_then(Value::as_f64).ok_or("key의 첫째는 초")?;
                let v = a.get(1).and_then(Value::as_f64).ok_or("key의 둘째는 값")?;
                let ease = match a.get(2).and_then(Value::as_str).unwrap_or("smooth") {
                    "linear" | "일정하게" => Ease::Linear,
                    "smooth" | "부드럽게" => Ease::Smooth,
                    "hold" | "멈춤" => Ease::Hold,
                    e => return Err(format!("넘어가는 방식은 linear, smooth, hold: {e}")),
                };
                ks.push(Key { t: t.max(0.0), v: v as f32, ease });
            }
            ks.sort_by(|a, b| a.t.total_cmp(&b.t));
            let c = p.clip_mut(id).unwrap();
            let a = anim_of(c, prop)?;
            if let Some(first) = ks.first() {
                a.value = first.v;
            }
            a.keys = ks;
            Ok(json!({"clip": id, "property": prop, "keys": a.keys.len()}))
        }
        "movement" => {
            let id = clip_id(p, s, "clip")?;
            let (a, b) = (need(s, "from")?, need(s, "to")?);
            let c = p.clip_mut(id).unwrap();
            let m = c.add_move(a, b)?;
            for (side, t) in [("start", m.start), ("end", m.end)] {
                if let Some(o) = s.get(side).and_then(Value::as_object) {
                    for (k, v) in o {
                        let v = v.as_f64().ok_or_else(|| format!("{side}.{k}은 숫자"))? as f32;
                        anim_of(c, k)?.set_key(t, v);
                    }
                }
            }
            if let Some(e) = s.get("ease").and_then(Value::as_str) {
                c.set_ease(m.start, match e {
                    "linear" | "일정하게" => Ease::Linear,
                    "smooth" | "부드럽게" => Ease::Smooth,
                    "hold" | "멈춤" => Ease::Hold,
                    _ => return Err(format!("ease는 smooth, linear, hold: {e}")),
                });
            }
            Ok(json!({"clip": id, "from": round(m.start), "to": round(m.end)}))
        }
        "detach_audio" => {
            let id = clip_id(p, s, "clip")?;
            let a = p.detach_audio(id).ok_or("소리가 있는 영상 트랙 클립만 (이미 떼어 낸 것은 안 됨)")?;
            Ok(placed(p, a))
        }
        "close_gaps" => {
            let ti = match s.get("track") {
                Some(t) => track(p, t)?,
                None => p.tracks.iter().rposition(|t| t.kind == TrackKind::Video).unwrap_or(0),
            };
            let (closed, kept) = p.close_gaps(ti);
            Ok(json!({"closed": closed, "kept": kept}))
        }
        "track" => {
            let ti = track(p, s.get("track").ok_or("track이 필요합니다")?)?;
            let t = &mut p.tracks[ti];
            if let Some(v) = num(s, "volume") {
                t.volume = v.clamp(0.0, 4.0) as f32;
            }
            for (k, f) in [("muted", &mut t.muted), ("hidden", &mut t.hidden), ("locked", &mut t.locked)] {
                if let Some(v) = s.get(k).and_then(Value::as_bool) {
                    *f = v;
                }
            }
            Ok(json!({"track": t.name}))
        }
        "add_track" => {
            let kind = match s.get("kind").and_then(Value::as_str) {
                Some("video" | "영상") => TrackKind::Video,
                Some("audio" | "소리") => TrackKind::Audio,
                _ => return Err("kind는 video나 audio".into()),
            };
            let ti = p.add_track(kind);
            Ok(json!({"track": p.tracks[ti].name, "tracks": names(p)}))
        }
        _ => Err(format!("모르는 op: {op}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(n: &str) -> String {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("samples").join(n).display().to_string()
    }

    #[test]
    fn a_short_video_made_from_steps() {
        let mut p = Project::new();
        let steps = parse(&format!(
            r##"[
            {{"op":"project","shape":"세로","quality":720,"fps":30}},
            {{"op":"add_media","path":{a},"from":1,"to":3}},
            {{"op":"add_media","path":{b},"len":2}},
            {{"op":"add_media","path":{tone},"at":0}},
            {{"op":"add_title","text":"안녕","at":0.5,"len":2,"color":"#ffd640","y":300}}
        ]"##,
            a = json!(sample("testsrc.mp4")),
            b = json!(sample("mandelbrot.mp4")),
            tone = json!(sample("tone.wav"))
        ))
        .unwrap();
        let r = apply_all(&mut p, &steps, None).unwrap();
        assert_eq!((p.width, p.height), (720, 1280));
        // The second clip follows the first on V1.
        assert_eq!(r[1]["start"], 0.0);
        assert_eq!(r[1]["end"], 2.0);
        assert_eq!(r[2]["start"], 2.0);
        assert_eq!(r[2]["track"], "V1");
        assert_eq!(r[3]["track"], "A1");
        let title = r[4]["clip"].as_u64().unwrap();
        assert_eq!(p.clip(title).unwrap().text().unwrap().color, [255, 214, 64, 255]);

        let a = r[1]["clip"].as_u64().unwrap();
        let b = r[2]["clip"].as_u64().unwrap();
        let more = json!([
            {"op":"set","clip":b,"transition":{"kind":"디졸브","dur":0.5},"saturation":-1},
            {"op":"animate","clip":title,"property":"opacity","keys":[[0,0],[0.5,1,"smooth"]]},
            {"op":"cut","clip":a,"at":1},
            {"op":"delete","clips":[a],"ripple":true}
        ]);
        apply_all(&mut p, &more, None).unwrap();
        assert_eq!(p.clip(b).unwrap().start, 1.0);
        assert_eq!(p.clip(title).unwrap().transform.opacity.keys.len(), 2);

        // Errors name the step and leave a message.
        let e = apply_all(&mut p, &json!([{"op":"cut","clip":999,"at":1}]), None).unwrap_err();
        assert!(e.contains("1번째") && e.contains("999"), "{e}");
        assert!(apply_all(&mut p, &json!([{"op":"move","clip":b,"track":"A1"}]), None).is_err());
    }

    #[test]
    fn one_step_per_line_works_too() {
        let v = parse("{\"op\":\"add_color\",\"len\":2}\n// 주석\n{\"op\":\"cut_all\",\"at\":1}\n").unwrap();
        let mut p = Project::new();
        let r = apply_all(&mut p, &v, None).unwrap();
        assert_eq!(r[1]["cut"], 1);
        assert_eq!(color(&json!("#ff000080")).unwrap(), [255, 0, 0, 128]);
        assert_eq!(hex([255, 0, 0, 255]), "#ff0000");
    }
}
