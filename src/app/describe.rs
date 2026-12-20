//! A project as JSON, for a person, a script or an AI tool to read.

use serde_json::{Value, json};

use crate::app::ops::{hex, round};
use crate::entities::project::anim::Anim;
use crate::entities::project::model::*;

pub fn media(m: &Media) -> Value {
    let kind = match m.kind {
        MediaKind::Video => "video",
        MediaKind::Audio => "audio",
        MediaKind::Image => "image",
    };
    let mut v = json!({"id": m.id, "path": m.path, "kind": kind});
    if m.kind != MediaKind::Image {
        v["duration"] = json!(round(m.duration));
    }
    if m.kind != MediaKind::Audio {
        v["size"] = json!(format!("{}x{}", m.width, m.height));
    }
    if m.kind == MediaKind::Video {
        v["fps"] = json!(round(m.fps));
        v["has_audio"] = json!(m.has_audio);
    }
    v
}

/// A value, or its keys when it moves.
fn anim(a: &Anim) -> Value {
    if a.animated() { json!(a.keys.iter().map(|k| json!([round(k.t), k.v, format!("{:?}", k.ease).to_lowercase()])).collect::<Vec<_>>()) } else { json!(a.value) }
}

pub fn clip(p: &Project, c: &Clip) -> Value {
    let mut v = json!({"clip": c.id, "name": c.name, "start": round(c.start), "end": round(c.end()), "len": round(c.len)});
    match &c.source {
        Source::Media(id) => {
            v["media"] = json!(id);
            if let Some(m) = p.media(*id) {
                v["kind"] = json!(match m.kind {
                    MediaKind::Video => "video",
                    MediaKind::Audio => "audio",
                    MediaKind::Image => "image",
                });
            }
            if c.offset > 0.0 {
                v["from"] = json!(round(c.offset));
            }
            if c.speed != 1.0 {
                v["speed"] = json!(c.speed);
            }
            if c.fill {
                v["fit"] = json!("fill");
            }
            if c.audio_detached {
                v["audio_detached"] = json!(true);
            }
        }
        Source::Text(st) => {
            v["kind"] = json!("title");
            v["text"] = json!(st.text);
            v["font"] = json!(st.font.label());
            v["size"] = json!(st.size);
            v["color"] = json!(hex(st.color));
            if st.outline > 0.0 {
                v["outline"] = json!(st.outline);
                v["outline_color"] = json!(hex(st.outline_color));
            }
            if let Some(b) = st.background {
                v["box"] = json!(hex(b));
            }
        }
        Source::Solid(col) => {
            v["kind"] = json!("color");
            v["color"] = json!(hex(*col));
        }
    }
    let t = &c.transform;
    let co = &c.color;
    let named = [
        ("x", &t.x, 0.0),
        ("y", &t.y, 0.0),
        ("scale", &t.scale, 1.0),
        ("rotation", &t.rotation, 0.0),
        ("opacity", &t.opacity, 1.0),
        ("brightness", &co.brightness, 0.0),
        ("contrast", &co.contrast, 0.0),
        ("saturation", &co.saturation, 0.0),
        ("temperature", &co.temperature, 0.0),
        ("volume", &c.volume, 1.0),
    ];
    for (k, a, d) in named {
        if a.animated() || a.value != d {
            v[k] = anim(a);
        }
    }
    let moves = c.moves();
    if !moves.is_empty() {
        v["movements"] = json!(moves.iter().map(|m| json!({"from": round(m.start), "to": round(m.end), "ease": format!("{:?}", m.ease).to_lowercase()})).collect::<Vec<_>>());
    }
    if c.fade_in > 0.0 {
        v["fade_in"] = json!(round(c.fade_in));
    }
    if c.fade_out > 0.0 {
        v["fade_out"] = json!(round(c.fade_out));
    }
    for (k, m) in [("enter", c.enter), ("exit", c.exit)] {
        if let Some(m) = m {
            v[k] = json!({"kind": m.kind.key(), "dur": round(m.dur)});
        }
    }
    if let Some(tr) = c.transition {
        v["transition"] = json!({"kind": tr.kind.label(), "dur": round(tr.dur)});
    }
    v
}

/// The whole project: frame, files, tracks top to bottom and their clips.
pub fn project(p: &Project) -> Value {
    let tracks: Vec<Value> = p
        .tracks
        .iter()
        .map(|t| {
            let mut v = json!({"track": t.name, "kind": if t.kind == TrackKind::Video { "video" } else { "audio" }, "clips": t.clips.iter().map(|c| clip(p, c)).collect::<Vec<_>>()});
            for (k, on) in [("muted", t.muted), ("hidden", t.hidden), ("locked", t.locked)] {
                if on {
                    v[k] = json!(true);
                }
            }
            if t.volume != 1.0 {
                v["volume"] = json!(t.volume);
            }
            v
        })
        .collect();
    json!({
        "width": p.width,
        "height": p.height,
        "fps": p.fps,
        "duration": round(p.duration()),
        "background": hex([p.background[0], p.background[1], p.background[2], 255]),
        "media": p.media.iter().map(media).collect::<Vec<_>>(),
        "tracks": tracks,
        "note": "트랙은 위에서 아래 차례 (위 영상 트랙이 아래 것을 덮음). V1이 맨 아래 영상 트랙",
    })
}
